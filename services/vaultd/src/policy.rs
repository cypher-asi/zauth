use super::*;
use zid::SigningContext;

pub(super) fn verify_grant(
    v: &Vault,
    account: Uuid,
    root: &[u8],
    mode: Custody,
    grant: &str,
) -> Api<i64> {
    let mut fields = grant.splitn(3, '.');
    let version: i64 = fields
        .next()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .ok_or(Failure::Unauthorized)?;
    let expires: u64 = fields
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or(Failure::Unauthorized)?;
    let sig = fields.next().ok_or(Failure::Unauthorized)?;
    let now = common::unix_time()?;
    if expires <= now || expires > now + 330 {
        return Err(Failure::Unauthorized);
    }
    let base = grant_message(
        &v.service.audience,
        &v.issuer,
        account.as_bytes(),
        root,
        mode,
    );
    verify_root(
        &v.auth_key,
        "custody-grant",
        &common::timed_grant(&v.service.audience, &base, version, expires),
        sig,
    )?;
    Ok(version)
}
pub(super) async fn lock(tx: &tokio_postgres::Transaction<'_>, id: Uuid) -> Api<()> {
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,31427))",
        &[&id.to_string()],
    )
    .await?;
    Ok(())
}
pub(super) async fn audit(tx: &tokio_postgres::Transaction<'_>, id: Uuid, op: &str) -> Api<()> {
    tx.execute(
        "INSERT INTO vault_events(account_hash,operation) VALUES($1,$2)",
        &[&digest(id.as_bytes()).as_slice(), &op],
    )
    .await?;
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Forget {
    account_id: Uuid,
    root_key: String,
    custody: Custody,
    grant: String,
    challenge: String,
    auth_challenge: String,
    target: String,
    signature: String,
}
pub(super) async fn forget(State(v): State<Vault>, Json(f): Json<Forget>) -> Api<Json<Value>> {
    if !matches!(
        f.target.as_str(),
        "delete" | "self_custody" | "encrypted_backup" | "managed_recovery"
    ) {
        return Err(Failure::Invalid);
    }
    let signer = v.receipt_signer.as_ref().ok_or(Failure::Unavailable)?;
    let root = decode(&f.root_key)?;
    let n = nonce(&f.challenge)?;
    let auth_nonce = nonce(&f.auth_challenge)?;
    let gen_id = verify_grant(&v, f.account_id, &root, f.custody, &f.grant)?;
    let receipt = common::receipt_message(
        &v.issuer,
        &v.service.audience,
        f.account_id.as_bytes(),
        &root,
        gen_id,
        &auth_nonce,
        &f.target,
    );
    let msg = transcript(&v.service.audience, "vault-forget", &[&n, &receipt]);
    verify_root(
        &IdentityVerifyingKey::from_bytes(&root)?,
        "vault-forget",
        &msg,
        &f.signature,
    )?;
    let mut db = v.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "vault-forget").await?;
    lock(&tx, f.account_id).await?;
    if tx.query_opt("SELECT account_id FROM vault_entries WHERE account_id=$1 AND (root_key!=$2 OR generation>$3)",&[&f.account_id,&root,&gen_id]).await?.is_some(){return Err(Failure::Conflict)}
    tx.execute(
        "DELETE FROM vault_entries WHERE account_id=$1 AND generation<=$2",
        &[&f.account_id, &gen_id],
    )
    .await?;
    tx.execute("INSERT INTO vault_withdrawals VALUES($1,$2) ON CONFLICT(account_hash) DO UPDATE SET revoked_through=greatest(vault_withdrawals.revoked_through,excluded.revoked_through)",&[&digest(f.account_id.as_bytes()).as_slice(),&gen_id]).await?;
    audit(&tx, f.account_id, "withdraw").await?;
    let sig = signer.sign(&SigningContext::identity("vault-erased")?, &receipt)?;
    tx.commit().await?;
    Ok(Json(json!({"receipt":hex::encode(sig.to_bytes())})))
}
