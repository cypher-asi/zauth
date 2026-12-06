use super::{Auth, Login, email::email_address, issue_session, verify_login};
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;
use zero_auth_common::{Api, Failure, random32};

pub(super) fn routes() -> Router<Auth> {
    Router::new()
        .route("/v1/email-login/start", post(start))
        .route("/v1/email-login/approve", post(approve))
        .route("/v1/email-login/finish", post(finish))
}
#[derive(Deserialize)]
struct Start {
    email: String,
    method: String,
    proof: Login,
}
async fn start(State(a): State<Auth>, Json(r): Json<Start>) -> Api<Json<Value>> {
    let mailer = a.mailer.as_ref().ok_or(Failure::Unavailable)?;
    let address = email_address(&r.email)?;
    let id = Uuid::new_v4();
    let bytes = random32()?;
    let (secret, message) = match r.method.as_str() {
        "code" => {
            let code = format!(
                "{:08}",
                u64::from_be_bytes(bytes[..8].try_into().unwrap()) % 100_000_000
            );
            let message =
                json!({"to":address,"purpose":"signin_code","code":code,"expires_in":600});
            (code, message)
        }
        "link" => {
            let token = hex::encode(bytes);
            let link = format!("{}/#email-login={id}.{token}", a.service.audience);
            (
                token,
                json!({"to":address,"purpose":"signin_link","link":link,"expires_in":600}),
            )
        }
        _ => return Err(Failure::Invalid),
    };
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    let binding = format!("{}:{}", r.method, r.email);
    verify_login(&a, &tx, &r.proof, "email-start", &[binding.as_bytes()]).await?;
    let linked=tx.query_opt("SELECT id FROM connected_identifiers WHERE account_id=$1 AND provider='email' AND issuer='mailto' AND subject=$2 AND verified_at IS NOT NULL FOR SHARE",&[&r.proof.account_id,&address]).await?.ok_or(Failure::Unauthorized)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,487))",
        &[&r.proof.account_id.to_string()],
    )
    .await?;
    tx.execute(
        "DELETE FROM email_logins WHERE created_at < now()-interval '1 hour'",
        &[],
    )
    .await?;
    let sent: i64 = tx
        .query_one(
            "SELECT count(*) FROM email_logins WHERE account_id=$1",
            &[&r.proof.account_id],
        )
        .await?
        .get(0);
    if sent >= 5 {
        return Err(Failure::Conflict);
    }
    tx.execute("INSERT INTO email_logins(id,account_id,device_id,identifier_id,method,tag) VALUES($1,$2,$3,$4,$5,$6)",&[&id,&r.proof.account_id,&r.proof.device_id,&linked.get::<_,Uuid>(0),&r.method,&mailer.tag(id,&secret)]).await?;
    tx.commit().await?;
    mailer.send(message).await?;
    Ok(Json(json!({"id":id,"expires_in":600})))
}

#[derive(Deserialize)]
struct Approval {
    id: Uuid,
    method: String,
    secret: String,
}
async fn approve(State(a): State<Auth>, Json(r): Json<Approval>) -> Api<StatusCode> {
    let mailer = a.mailer.as_ref().ok_or(Failure::Unavailable)?;
    match r.method.as_str() {
        "code" if r.secret.len() == 8 && r.secret.bytes().all(|b| b.is_ascii_digit()) => {}
        "link" if r.secret.len() == 64 && r.secret.bytes().all(|b| b.is_ascii_hexdigit()) => {}
        _ => return Err(Failure::Invalid),
    }
    let db = a.service.db().await?;
    let row=db.query_opt("UPDATE email_logins SET attempts=attempts+1,approved=(tag=$3) WHERE id=$1 AND method=$2 AND NOT approved AND NOT consumed AND attempts<5 AND created_at>now()-interval '10 minutes' RETURNING approved",&[&r.id,&r.method,&mailer.tag(r.id,&r.secret)]).await?;
    if !row.is_some_and(|row| row.get(0)) {
        return Err(Failure::Unauthorized);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Finish {
    id: Uuid,
    proof: Login,
}
async fn finish(State(a): State<Auth>, Json(r): Json<Finish>) -> Api<Json<Value>> {
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    verify_login(
        &a,
        &tx,
        &r.proof,
        "email-finish",
        &[r.id.to_string().as_bytes()],
    )
    .await?;
    let consumed=tx.execute("UPDATE email_logins l SET consumed=true FROM connected_identifiers i WHERE l.id=$1 AND l.account_id=$2 AND l.device_id=$3 AND l.approved AND NOT l.consumed AND l.created_at>now()-interval '10 minutes' AND i.id=l.identifier_id AND i.account_id=l.account_id AND i.verified_at IS NOT NULL",&[&r.id,&r.proof.account_id,&r.proof.device_id]).await?;
    if consumed != 1 {
        return Err(Failure::Unauthorized);
    }
    let session = issue_session(&tx, r.proof.account_id).await?;
    tx.commit().await?;
    Ok(session)
}
