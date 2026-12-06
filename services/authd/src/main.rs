mod identifiers;
mod replacement;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;
use zero_auth_common::{
    self as common, Api, Custody, Failure, Service, StartupError, consume, decode, digest,
    env_value, grant_message, nonce, random32, transcript, verify_root,
};
use zid::{
    IdentitySigningKey, IdentityVerifyingKey, MachineCertificate, MachineKeyCapabilities,
    MachinePublicKey, Signature, SigningContext,
};

#[derive(Clone)]
struct Auth {
    service: Service,
    signer: Arc<IdentitySigningKey>,
    vault_audience: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Enrollment {
    root_key: String,
    machine_key: String,
    certificate: String,
    custody: Custody,
    challenge: String,
    signature: String,
}

async fn challenge(State(a): State<Auth>, Path(action): Path<String>) -> Api<Json<Value>> {
    match action.as_str() {
        "enroll" | "login" | "replace-device" => a.service.challenge(&action).await,
        _ => Err(Failure::Invalid),
    }
}
struct Device {
    identity_id: Uuid,
    machine_id: Uuid,
    root: Vec<u8>,
    machine: Vec<u8>,
    certificate: Vec<u8>,
}

fn verify_device_certificate(
    key: &IdentityVerifyingKey,
    machine: &[u8],
    certificate: &[u8],
) -> Api<MachineCertificate> {
    let cert = MachineCertificate::from_bytes(certificate)?;
    cert.verify(key, &MachinePublicKey::from_bytes(machine)?)?;
    if !cert
        .capabilities()
        .contains(MachineKeyCapabilities::AUTHENTICATE | MachineKeyCapabilities::SIGN)
    {
        return Err(Failure::Unauthorized);
    }
    Ok(cert)
}

fn verify_enrollment(audience: &str, e: &Enrollment, challenge: &[u8; 32]) -> Api<Device> {
    let root = decode(&e.root_key)?;
    let machine = decode(&e.machine_key)?;
    let certificate = decode(&e.certificate)?;
    let key = IdentityVerifyingKey::from_bytes(&root)?;
    let cert = verify_device_certificate(&key, &machine, &certificate)?;
    let msg = transcript(
        audience,
        "enroll",
        &[
            challenge,
            &root,
            &machine,
            &certificate,
            e.custody.label().as_bytes(),
        ],
    );
    verify_root(&key, "enroll", &msg, &e.signature)?;
    Ok(Device {
        identity_id: Uuid::from_bytes(*cert.identity_id().as_bytes()),
        machine_id: Uuid::from_bytes(*cert.machine_id().as_bytes()),
        root,
        machine,
        certificate,
    })
}

async fn enroll(
    State(a): State<Auth>,
    Json(e): Json<Enrollment>,
) -> Api<(StatusCode, Json<Value>)> {
    let n = nonce(&e.challenge)?;
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "enroll").await?;
    let d = verify_enrollment(&a.service.audience, &e, &n)?;
    let account_id = Uuid::new_v4();
    tx.execute(
        "INSERT INTO accounts(id,identity_id,root_key,custody) VALUES ($1,$2,$3,$4)",
        &[&account_id, &d.identity_id, &d.root, &e.custody.label()],
    )
    .await?;
    tx.execute(
        "INSERT INTO devices VALUES($1,$2,$3,$4)",
        &[&account_id, &d.machine_id, &d.machine, &d.certificate],
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(
            json!({"account_id":account_id,"identity_id":d.identity_id,"device_id":d.machine_id,"custody":e.custody}),
        ),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    account_id: Uuid,
    device_id: Uuid,
    challenge: String,
    signature: String,
}
async fn login(State(a): State<Auth>, Json(l): Json<Login>) -> Api<Json<Value>> {
    let n = nonce(&l.challenge)?;
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "login").await?;
    // A replacement holds this account lock exclusively while retiring old devices.
    tx.query_opt(
        "SELECT id FROM accounts WHERE id=$1 FOR SHARE",
        &[&l.account_id],
    )
    .await?
    .ok_or(Failure::Unauthorized)?;
    let row = tx
        .query_opt(
            "SELECT public_key FROM devices WHERE account_id=$1 AND id=$2",
            &[&l.account_id, &l.device_id],
        )
        .await?
        .ok_or(Failure::Unauthorized)?;
    let machine = MachinePublicKey::from_bytes(row.get(0))?;
    let msg = transcript(
        &a.service.audience,
        "login",
        &[&n, l.account_id.as_bytes(), l.device_id.as_bytes()],
    );
    machine.verify(
        &SigningContext::machine("login")?,
        &msg,
        &Signature::from_bytes(&decode(&l.signature)?)?,
    )?;
    let token = random32()?;
    tx.execute("DELETE FROM sessions WHERE expires_at <= now()", &[])
        .await?;
    tx.execute(
        "INSERT INTO sessions VALUES ($1,$2,now()+interval '15 minutes')",
        &[&digest(&token).as_slice(), &l.account_id],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"access_token":hex::encode(token),"token_type":"Bearer","expires_in":900}),
    ))
}
fn token_hash(headers: &HeaderMap) -> Api<[u8; 32]> {
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Failure::Unauthorized)?;
    Ok(digest(&nonce(bearer).map_err(|_| Failure::Unauthorized)?))
}
async fn session(a: &Auth, h: &HeaderMap) -> Api<(common::Db, Uuid)> {
    let db = a.service.db().await?;
    let row = db
        .query_opt(
            "SELECT account_id FROM sessions WHERE token_hash=$1 AND expires_at>now()",
            &[&token_hash(h)?.as_slice()],
        )
        .await?
        .ok_or(Failure::Unauthorized)?;
    Ok((db, row.get(0)))
}
async fn logout(State(a): State<Auth>, h: HeaderMap) -> Api<StatusCode> {
    let db = a.service.db().await?;
    db.execute(
        "DELETE FROM sessions WHERE token_hash=$1",
        &[&token_hash(&h)?.as_slice()],
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn me(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Value>> {
    let (db, id) = session(&a, &h).await?;
    let row = db
        .query_one("SELECT custody,root_key FROM accounts WHERE id=$1", &[&id])
        .await?;
    Ok(Json(
        json!({"account_id":id,"did":IdentityVerifyingKey::from_bytes(row.get(1))?.did(),"custody":row.get::<_,String>(0)}),
    ))
}
async fn grant(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Value>> {
    let (db, id) = session(&a, &h).await?;
    let row = db
        .query_one(
            "SELECT root_key,custody,identity_id FROM accounts WHERE id=$1",
            &[&id],
        )
        .await?;
    let choice = match row.get::<_, &str>(1) {
        "encrypted_backup" => Custody::EncryptedBackup,
        "managed_recovery" => Custody::ManagedRecovery,
        _ => return Err(Failure::Unauthorized),
    };
    let msg = grant_message(
        &a.vault_audience,
        &a.service.audience,
        id.as_bytes(),
        row.get(0),
        choice,
    );
    let sig = a
        .signer
        .sign(&SigningContext::identity("custody-grant")?, &msg)?;
    Ok(Json(
        json!({"grant":hex::encode(sig.to_bytes()),"identity_id":row.get::<_,Uuid>(2),"custody":choice,"vault_audience":a.vault_audience}),
    ))
}
#[tokio::main]
async fn main() -> Result<(), StartupError> {
    let signer =
        IdentitySigningKey::from_seed(&*common::read_secret("ZERO_AUTH_SIGNING_SEED_FILE")?);
    if std::env::args().nth(1).as_deref() == Some("public-key") {
        println!("{}", hex::encode(signer.verifying_key().to_bytes()));
        return Ok(());
    }
    let a = Auth {
        service: Service {
            pool: common::pool(
                "ZERO_AUTH_DATABASE_URL",
                "auth",
                include_str!("../migrations/0001.sql"),
            )
            .await?,
            audience: env_value("ZERO_AUTH_AUDIENCE")?,
        },
        signer: Arc::new(signer),
        vault_audience: env_value("ZERO_VAULT_AUDIENCE")?,
    };
    let app = Router::new()
        .route("/v1/challenges/{action}", post(challenge))
        .route("/v1/accounts", post(enroll))
        .route("/v1/login", post(login))
        .route("/v1/devices/replace", post(replacement::replace))
        .route("/v1/logout", post(logout))
        .route("/v1/me", get(me))
        .route("/v1/custody-grant", post(grant))
        .merge(identifiers::routes())
        .layer(DefaultBodyLimit::max(80 * 1024))
        .with_state(a);
    common::serve(&common::private_path("ZERO_AUTH_SOCKET")?, app).await
}

#[cfg(test)]
mod tests;
