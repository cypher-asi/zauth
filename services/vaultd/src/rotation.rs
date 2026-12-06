use super::*;

pub(super) fn unwrap(
    v: &Vault,
    iv: &[u8],
    aad: &[u8],
    blob: &[u8],
    key_id: Option<&[u8]>,
) -> Api<Zeroizing<Vec<u8>>> {
    if iv.len() != 24 {
        return Err(Failure::Unavailable);
    }
    for key in std::iter::once(&v.kek).chain(v.previous_kek.iter()) {
        if key_id.is_some_and(|id| id != digest(key.as_slice())) {
            continue;
        }
        let result = XChaCha20Poly1305::new((&***key).into())
            .decrypt(XNonce::from_slice(iv), Payload { msg: blob, aad });
        if let Ok(data) = result {
            return Ok(Zeroizing::new(data));
        }
    }
    Err(Failure::Unavailable)
}
/// Each small transaction is independently resumable. Upgrade all live servers
/// to read both keys before switching writes. Backups have a separate lifecycle.
pub(super) async fn rewrap(v: &Vault) -> Result<u64, StartupError> {
    let active = digest(v.kek.as_slice());
    let mut total = 0;
    let mut db = v.service.pool.get().await?;
    loop {
        let tx = db.transaction().await?;
        let rows=tx.query("SELECT account_id,root_key,recovery_key,payload,wrap_nonce,wrapping_key_id FROM vault_entries WHERE mode='managed_recovery' AND wrapping_key_id IS DISTINCT FROM $1 ORDER BY account_id LIMIT 64 FOR UPDATE",&[&active.as_slice()]).await?;
        if rows.is_empty() {
            tx.commit().await?;
            return Ok(total);
        }
        for row in rows {
            let id: Uuid = row.get(0);
            let aad = stored_aad(&v.service.audience, &id, row.get(1), row.get(2));
            let plain = unwrap(v, row.get(4), &aad, row.get(3), row.get(5))
                .map_err(|_| "cannot unwrap stored record")?;
            let (iv, ct) = seal(&v.kek, &aad, &plain).map_err(|_| "unable to rewrap")?;
            tx.execute("UPDATE vault_entries SET payload=$1,wrap_nonce=$2,wrapping_key_id=$3 WHERE account_id=$4",&[&ct,&iv,&active.as_slice(),&id]).await?;
            policy::audit(&tx, id, "rewrap")
                .await
                .map_err(|_| "audit write failed")?;
            total += 1;
        }
        tx.commit().await?;
    }
}
