use super::{Auth, verify_device_certificate};
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use uuid::Uuid;
use zero_auth_common::{Api, Failure, consume, decode, nonce, transcript, verify_root};
use zid::IdentityVerifyingKey;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Replacement {
    account_id: Uuid,
    machine_key: String,
    certificate: String,
    challenge: String,
    signature: String,
}

/// Restore access with the original root. Success invalidates every existing
/// device and session for this account in the same database transaction.
pub(super) async fn replace(State(a): State<Auth>, Json(r): Json<Replacement>) -> Api<StatusCode> {
    let challenge = nonce(&r.challenge)?;
    let machine = decode(&r.machine_key)?;
    let certificate = decode(&r.certificate)?;
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &challenge, "replace-device").await?;
    let row = tx
        .query_opt(
            "SELECT identity_id,root_key FROM accounts WHERE id=$1 FOR UPDATE",
            &[&r.account_id],
        )
        .await?
        .ok_or(Failure::Unauthorized)?;
    let root = IdentityVerifyingKey::from_bytes(row.get(1))?;
    let cert = verify_device_certificate(&root, &machine, &certificate)?;
    if cert.identity_id().as_bytes() != row.get::<_, Uuid>(0).as_bytes() {
        return Err(Failure::Unauthorized);
    }
    let msg = transcript(
        &a.service.audience,
        "replace-device",
        &[&challenge, r.account_id.as_bytes(), &machine, &certificate],
    );
    verify_root(&root, "replace-device", &msg, &r.signature)?;
    tx.execute("DELETE FROM sessions WHERE account_id=$1", &[&r.account_id])
        .await?;
    tx.execute("DELETE FROM devices WHERE account_id=$1", &[&r.account_id])
        .await?;
    let device_id = Uuid::from_bytes(*cert.machine_id().as_bytes());
    tx.execute(
        "INSERT INTO devices(account_id,id,public_key,certificate) VALUES($1,$2,$3,$4)",
        &[&r.account_id, &device_id, &machine, &certificate],
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
