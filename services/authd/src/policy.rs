use super::Auth;
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use uuid::Uuid;
use zero_auth_common::{Api, Failure, consume, nonce, receipt_message, transcript, verify_root};
use zid::IdentityVerifyingKey;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    account_id: Uuid,
    target: String,
    challenge: String,
    signature: String,
    receipt: Option<String>,
}
pub(super) async fn change(State(a): State<Auth>, Json(c): Json<Change>) -> Api<StatusCode> {
    if !matches!(
        c.target.as_str(),
        "delete" | "self_custody" | "encrypted_backup" | "managed_recovery"
    ) {
        return Err(Failure::Invalid);
    }
    let n = nonce(&c.challenge)?;
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "account-policy").await?;
    let row = tx
        .query_opt(
            "SELECT root_key,custody,custody_generation FROM accounts WHERE id=$1 FOR UPDATE",
            &[&c.account_id],
        )
        .await?
        .ok_or(Failure::Unauthorized)?;
    let root: &[u8] = row.get(0);
    let generation: i64 = row.get(2);
    let msg = transcript(
        &a.service.audience,
        "account-policy",
        &[
            &n,
            c.account_id.as_bytes(),
            c.target.as_bytes(),
            &generation.to_be_bytes(),
        ],
    );
    verify_root(
        &IdentityVerifyingKey::from_bytes(root)?,
        "account-policy",
        &msg,
        &c.signature,
    )?;
    if row.get::<_, &str>(1) != "self_custody" {
        let receipt = receipt_message(
            &a.service.audience,
            &a.vault_audience,
            c.account_id.as_bytes(),
            root,
            generation,
            &n,
            &c.target,
        );
        verify_root(
            a.vault_receipt_key.as_ref().ok_or(Failure::Unavailable)?,
            "vault-erased",
            &receipt,
            c.receipt.as_deref().ok_or(Failure::Unauthorized)?,
        )?;
    }
    if c.target == "delete" {
        let token = zero_auth_common::digest(&zero_auth_common::decode(&c.signature)?);
        tx.execute("DELETE FROM deletion_receipts WHERE expires_at<=now()", &[])
            .await?;
        tx.execute(
            "INSERT INTO deletion_receipts VALUES($1,now()+interval '7 days')",
            &[&zero_auth_common::digest(&token).as_slice()],
        )
        .await?;

        tx.execute("DELETE FROM accounts WHERE id=$1", &[&c.account_id])
            .await?;
    } else {
        tx.execute(
            "UPDATE accounts SET custody=$2,custody_generation=custody_generation+1 WHERE id=$1",
            &[&c.account_id, &c.target],
        )
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct DeletionCheck {
    token: String,
}
pub(super) async fn deleted(
    State(a): State<Auth>,
    Json(c): Json<DeletionCheck>,
) -> Api<Json<serde_json::Value>> {
    let token = nonce(&c.token)?;
    let deleted = a
        .service
        .db()
        .await?
        .query_opt(
            "SELECT 1 FROM deletion_receipts WHERE token_hash=$1 AND expires_at>now()",
            &[&zero_auth_common::digest(&token).as_slice()],
        )
        .await?
        .is_some();
    Ok(Json(serde_json::json!({"deleted":deleted})))
}
