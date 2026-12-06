use super::{Auth, session};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;
use zero_auth_common::{Api, Failure, digest, random32};
use zeroize::Zeroizing;

pub(super) struct Mailer {
    pub command: PathBuf,
    pub key: Zeroizing<[u8; 32]>,
}
impl Mailer {
    pub(super) fn tag(&self, id: Uuid, code: &str) -> Vec<u8> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&*self.key).expect("valid key");
        mac.update(id.as_bytes());
        mac.update(code.as_bytes());
        mac.finalize().into_bytes().to_vec()
    }
    pub(super) async fn send(&self, message: Value) -> Api<()> {
        let mut child = tokio::process::Command::new(&self.command)
            .kill_on_drop(true)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failure::Unavailable)?;
        let body = message.to_string();
        tokio::time::timeout(Duration::from_secs(10), async {
            let mut stdin = child.stdin.take().ok_or(Failure::Unavailable)?;
            stdin
                .write_all(body.as_bytes())
                .await
                .map_err(|_| Failure::Unavailable)?;
            drop(stdin);
            if child
                .wait()
                .await
                .map_err(|_| Failure::Unavailable)?
                .success()
            {
                Ok(())
            } else {
                Err(Failure::Unavailable)
            }
        })
        .await
        .map_err(|_| Failure::Unavailable)?
    }
}
pub(super) fn routes() -> Router<Auth> {
    Router::new()
        .route("/v1/me/email/start", post(start))
        .route("/v1/me/email/complete", post(complete))
}
#[derive(Deserialize)]
struct Start {
    email: String,
}
pub(super) fn email_address(s: &str) -> Api<String> {
    let (user, domain) = s.split_once('@').ok_or(Failure::Invalid)?;
    if user.is_empty()
        || user.len() > 64
        || s.len() > 254
        || user.starts_with('.')
        || user.ends_with('.')
        || user.contains("..")
        || !user
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_{}`|~".contains(&v))
        || !domain.contains('.')
        || !domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(Failure::Invalid);
    }
    Ok(format!("{user}@{}", domain.to_ascii_lowercase()))
}
async fn start(State(a): State<Auth>, h: HeaderMap, Json(r): Json<Start>) -> Api<Json<Value>> {
    let mailer = a.mailer.as_ref().ok_or(Failure::Unavailable)?;
    let email = email_address(&r.email)?;
    let (mut db, owner) = session(&a, &h).await?;
    let id = Uuid::new_v4();
    let random = random32()?;
    let code = format!(
        "{:08}",
        u64::from_be_bytes(random[..8].try_into().unwrap()) % 100_000_000
    );
    let tx = db.transaction().await?;
    tx.query_one("SELECT pg_advisory_xact_lock(1947047274)", &[])
        .await?;
    tx.execute(
        "DELETE FROM email_challenges WHERE created_at < now()-interval '1 hour'",
        &[],
    )
    .await?;
    let address_key = digest(email.to_ascii_lowercase().as_bytes());
    let count: i64 = tx
        .query_one(
            "SELECT count(*) FROM email_challenges WHERE owner_id=$1 OR address_hash=$2",
            &[&owner, &address_key.as_slice()],
        )
        .await?
        .get(0);
    if count >= 5 {
        return Err(Failure::Conflict);
    }
    tx.execute(
        "INSERT INTO email_challenges(id,owner_id,address_hash,email,tag) VALUES($1,$2,$3,$4,$5)",
        &[
            &id,
            &owner,
            &address_key.as_slice(),
            &email,
            &mailer.tag(id, &code),
        ],
    )
    .await?;
    tx.commit().await?;
    mailer
        .send(json!({"to":email,"purpose":"verify_contact","code":code,"expires_in":600}))
        .await?;
    Ok(Json(json!({"id":id,"expires_in":600})))
}
#[derive(Deserialize)]
struct Proof {
    id: Uuid,
    code: String,
}
async fn complete(State(a): State<Auth>, h: HeaderMap, Json(r): Json<Proof>) -> Api<StatusCode> {
    let mailer = a.mailer.as_ref().ok_or(Failure::Unavailable)?;
    if r.code.len() != 8 || !r.code.bytes().all(|v| v.is_ascii_digit()) {
        return Err(Failure::Invalid);
    }
    let (mut db, owner) = session(&a, &h).await?;
    let tx = db.transaction().await?;
    let row=tx.query_opt("UPDATE email_challenges SET attempts=attempts+1 WHERE id=$1 AND owner_id=$2 AND attempts<5 AND created_at>now()-interval '10 minutes' RETURNING email,tag=$3",&[&r.id,&owner,&mailer.tag(r.id,&r.code)]).await?.ok_or(Failure::Unauthorized)?;
    if !row.get::<_, bool>(1) {
        tx.commit().await?;
        return Err(Failure::Unauthorized);
    }
    tx.execute(
        "UPDATE email_challenges SET attempts=5 WHERE id=$1",
        &[&r.id],
    )
    .await?;
    tx.execute("INSERT INTO connected_identifiers(id,account_id,provider,issuer,subject,verified_at,verification_method) VALUES($1,$2,'email','mailto',$3,now(),'email-code') ON CONFLICT(account_id,provider,issuer,subject) DO UPDATE SET verified_at=now(),verification_method='email-code'",&[&Uuid::new_v4(),&owner,&row.get::<_,String>(0)]).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
