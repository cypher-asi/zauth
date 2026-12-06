use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::post,
};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;
use zero_auth_common::{
    self as common, Api, Custody, Failure, Service, StartupError, consume, decode, digest,
    env_value, grant_message, nonce, random32, transcript, verify_root,
};
use zeroize::{Zeroize, Zeroizing};
use zid::{
    IdentityId, IdentityVerifyingKey, MachinePublicKey, NeuralKey, derive_identity_signing_key,
};

#[derive(Clone)]
struct Vault {
    service: Service,
    issuer: String,
    auth_key: Arc<IdentityVerifyingKey>,
    kek: Arc<Zeroizing<[u8; 32]>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account_id: Uuid,
    identity_id: Uuid,
    root_key: String,
    recovery_key: String,
    custody: Custody,
    data: String,
    grant: String,
    challenge: String,
    signature: String,
}
impl Drop for Entry {
    fn drop(&mut self) {
        self.data.zeroize()
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recover {
    account_id: Uuid,
    recipient: String,
    challenge: String,
    signature: String,
}

async fn challenge(State(v): State<Vault>, Path(action): Path<String>) -> Api<Json<Value>> {
    match action.as_str() {
        "vault-enroll" | "vault-recover" => v.service.challenge(&action).await,
        _ => Err(Failure::Invalid),
    }
}
fn seal(key: &[u8; 32], aad: &[u8], data: &[u8]) -> Api<(Vec<u8>, Vec<u8>)> {
    let random = random32()?;
    let nonce = &random[..24];
    let encrypted = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(nonce), Payload { msg: data, aad })
        .map_err(|_| Failure::Unavailable)?;
    Ok((nonce.to_vec(), encrypted))
}
fn stored_aad(audience: &str, id: &Uuid, root: &[u8], guardian: &[u8]) -> Vec<u8> {
    transcript(
        audience,
        "vault-wrap",
        &[id.as_bytes(), root, guardian, b"managed_recovery"],
    )
}
fn stored_payload(
    v: &Vault,
    e: &Entry,
    root: &[u8],
    recovery: &[u8],
    data: &[u8],
) -> Api<(Option<Vec<u8>>, Vec<u8>)> {
    match e.custody {
        Custody::EncryptedBackup if (40..=65536).contains(&data.len()) => Ok((None, data.to_vec())),
        Custody::ManagedRecovery => {
            let seed = NeuralKey::from_bytes(data.try_into().map_err(|_| Failure::Invalid)?);
            seed.validate_entropy()?;
            let identity =
                derive_identity_signing_key(&seed, IdentityId::new(*e.identity_id.as_bytes()))?;
            if identity.verifying_key().to_bytes() != root {
                return Err(Failure::Invalid);
            }
            // Recovery must return the derivation ID together with the seed.
            let mut recovery_payload = Zeroizing::new(Vec::with_capacity(48));
            recovery_payload.extend_from_slice(e.identity_id.as_bytes());
            recovery_payload.extend_from_slice(data);
            let (nonce, ciphertext) = seal(
                &v.kek,
                &stored_aad(&v.service.audience, &e.account_id, root, recovery),
                &recovery_payload,
            )?;
            Ok((Some(nonce), ciphertext))
        }
        _ => Err(Failure::Invalid),
    }
}
async fn enroll(State(v): State<Vault>, Json(e): Json<Entry>) -> Api<StatusCode> {
    if e.custody == Custody::SelfCustody {
        return Err(Failure::Invalid);
    }
    let n = nonce(&e.challenge)?;
    let root = decode(&e.root_key)?;
    let recovery = decode(&e.recovery_key)?;
    if recovery == root {
        return Err(Failure::Invalid);
    }
    let owner_key = IdentityVerifyingKey::from_bytes(&root)?;
    IdentityVerifyingKey::from_bytes(&recovery)?;
    let data = Zeroizing::new(decode(&e.data)?);
    let mut db = v.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "vault-enroll").await?;
    let grant = grant_message(
        &v.service.audience,
        &v.issuer,
        e.account_id.as_bytes(),
        &root,
        e.custody,
    );
    let (expiry, sig) = e.grant.split_once('.').ok_or(Failure::Unauthorized)?;
    let expires = expiry.parse::<u64>().map_err(|_| Failure::Unauthorized)?;
    let now = common::unix_time()?;
    if expires <= now || expires > now + 330 {
        return Err(Failure::Unauthorized);
    }
    verify_root(
        &v.auth_key,
        "custody-grant",
        &common::timed_grant(&v.service.audience, &grant, expires),
        sig,
    )?;
    let msg = transcript(
        &v.service.audience,
        "vault-enroll",
        &[
            &n,
            e.account_id.as_bytes(),
            e.identity_id.as_bytes(),
            &root,
            &recovery,
            e.custody.label().as_bytes(),
            &digest(&data),
        ],
    );
    verify_root(&owner_key, "vault-enroll", &msg, &e.signature)?;
    let (wrap_nonce, stored) = stored_payload(&v, &e, &root, &recovery, &data)?;
    let inserted=tx.execute("INSERT INTO vault_entries(account_id,root_key,recovery_key,mode,payload,wrap_nonce) VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT(account_id) DO NOTHING",&[&e.account_id,&root,&recovery,&e.custody.label(),&stored,&wrap_nonce]).await?;
    if inserted == 0 {
        tx.query_opt("SELECT account_id FROM vault_entries WHERE account_id=$1 AND root_key=$2 AND recovery_key=$3 AND mode=$4 AND (mode='managed_recovery' OR payload=$5)",&[&e.account_id,&root,&recovery,&e.custody.label(),&stored]).await?.ok_or(Failure::Conflict)?;
    }
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}
async fn recover(State(v): State<Vault>, Json(r): Json<Recover>) -> Api<Json<Value>> {
    let n = nonce(&r.challenge)?;
    let recipient = decode(&r.recipient)?;
    let target = MachinePublicKey::from_bytes(&recipient)?;
    let mut db = v.service.db().await?;
    let tx = db.transaction().await?;
    consume(&tx, &n, "vault-recover").await?;
    let row=tx.query_opt("SELECT root_key,recovery_key,mode,payload,wrap_nonce FROM vault_entries WHERE account_id=$1",&[&r.account_id]).await?.ok_or(Failure::Unauthorized)?;
    let guardian: &[u8] = row.get(1);
    let msg = transcript(
        &v.service.audience,
        "vault-recover",
        &[&n, r.account_id.as_bytes(), &recipient],
    );
    verify_root(
        &IdentityVerifyingKey::from_bytes(guardian)?,
        "vault-recover",
        &msg,
        &r.signature,
    )?;
    let blob: &[u8] = row.get(3);
    let mode: &str = row.get(2);
    let data = Zeroizing::new(match mode {
        "encrypted_backup" => blob.to_vec(),
        "managed_recovery" => {
            let nonce: &[u8] = row.get(4);
            if nonce.len() != 24 {
                return Err(Failure::Unavailable);
            }
            XChaCha20Poly1305::new((&**v.kek).into())
                .decrypt(
                    XNonce::from_slice(nonce),
                    Payload {
                        aad: &stored_aad(&v.service.audience, &r.account_id, row.get(0), guardian),
                        msg: blob,
                    },
                )
                .map_err(|_| Failure::Unavailable)?
        }
        _ => return Err(Failure::Unavailable),
    });
    let (shared, bundle) = target.encapsulate()?;
    let key = shared.derive_key::<32>("vault-delivery", &target, &bundle)?;
    let (iv, ciphertext) = seal(&key, &msg, &data)?;
    tx.commit().await?;
    Ok(Json(
        json!({"custody":mode,"kem_bundle":hex::encode(bundle.to_bytes()),"nonce":hex::encode(iv),"ciphertext":hex::encode(ciphertext)}),
    ))
}
#[tokio::main]
async fn main() -> Result<(), StartupError> {
    let auth_key_hex = std::fs::read_to_string(env_value("ZERO_VAULT_AUTH_PUBLIC_KEY_FILE")?)?;
    let v = Vault {
        service: Service {
            pool: common::pool(
                "ZERO_VAULT_DATABASE_URL",
                "vault",
                &[include_str!("../migrations/0001.sql")],
            )
            .await?,
            audience: env_value("ZERO_VAULT_AUDIENCE")?,
        },
        issuer: env_value("ZERO_AUTH_AUDIENCE")?,
        auth_key: Arc::new(IdentityVerifyingKey::from_bytes(&hex::decode(
            auth_key_hex.trim(),
        )?)?),
        kek: Arc::new(common::read_secret("ZERO_VAULT_KEK_FILE")?),
    };
    let app = Router::new()
        .route("/v1/challenges/{action}", post(challenge))
        .route("/v1/entries", post(enroll))
        .route("/v1/recover", post(recover))
        .layer(DefaultBodyLimit::max(192 * 1024))
        .with_state(v);
    common::serve(&common::socket_path("ZERO_VAULT_SOCKET")?, app).await
}

#[cfg(test)]
mod tests;
