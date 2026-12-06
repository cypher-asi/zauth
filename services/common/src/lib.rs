use axum::{
    Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use deadpool_postgres::{Manager, Pool};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env,
    error::Error,
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio_postgres::{Config, NoTls, config::Host};
use zid::{IdentityVerifyingKey, Signature, SigningContext};

pub type StartupError = Box<dyn Error + Send + Sync>;
pub type Db = deadpool_postgres::Object;
pub type Api<T> = Result<T, Failure>;

#[derive(Debug)]
pub enum Failure {
    Invalid,
    Unauthorized,
    Missing,
    Conflict,
    Unavailable,
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "invalid request"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "invalid proof or session"),
            Self::Missing => (StatusCode::NOT_FOUND, "not found"),
            Self::Conflict => (StatusCode::CONFLICT, "already exists"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "service unavailable"),
        };
        (status, Json(json!({"error":msg}))).into_response()
    }
}
impl From<tokio_postgres::Error> for Failure {
    fn from(e: tokio_postgres::Error) -> Self {
        if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
            Self::Conflict
        } else {
            Self::Unavailable
        }
    }
}
impl From<zid::CryptoError> for Failure {
    fn from(_: zid::CryptoError) -> Self {
        Self::Unauthorized
    }
}
pub fn env_value(name: &str) -> Result<String, StartupError> {
    let value = env::var(name)?;
    if value.trim().is_empty() {
        return Err(format!("{name} is empty").into());
    }
    Ok(value)
}
pub async fn pool(name: &str, service: &str, migrations: &[&str]) -> Result<Pool, StartupError> {
    let cfg: Config = env_value(name)?.parse()?;
    if cfg.get_hosts().is_empty()
        || cfg
            .get_hosts()
            .iter()
            .any(|h| !matches!(h,Host::Unix(p) if p.is_absolute()))
        || !cfg.get_hostaddrs().is_empty()
    {
        return Err("PostgreSQL requires an explicit absolute Unix socket directory".into());
    }
    let pool = Pool::builder(Manager::new(cfg, NoTls))
        .max_size(12)
        .build()?;
    let mut db = pool.get().await?;
    let tx = db.transaction().await?;
    tx.batch_execute("SELECT pg_advisory_xact_lock(1947047271);
        CREATE TABLE IF NOT EXISTS zero_service_version (singleton BOOLEAN PRIMARY KEY CHECK(singleton), service TEXT NOT NULL, version INTEGER NOT NULL)").await?;
    let current = match tx
        .query_opt(
            "SELECT service, version FROM zero_service_version WHERE singleton",
            &[],
        )
        .await?
    {
        Some(row) => {
            let version: i32 = row.get(1);
            if row.get::<_, String>(0) != service
                || version < 1
                || version as usize > migrations.len()
            {
                return Err("database belongs to another service or schema version".into());
            }
            version as usize
        }
        None => {
            tx.batch_execute("CREATE TABLE proof_challenges (nonce BYTEA PRIMARY KEY, purpose TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL);
            CREATE INDEX ON proof_challenges(expires_at)").await?;
            0
        }
    };
    for (index, migration) in migrations.iter().enumerate().skip(current) {
        tx.batch_execute(migration).await?;
        tx.execute("INSERT INTO zero_service_version VALUES(true,$1,$2) ON CONFLICT(singleton) DO UPDATE SET version=EXCLUDED.version",&[&service,&((index+1) as i32)]).await?;
    }
    tx.commit().await?;
    Ok(pool)
}
#[derive(Clone)]
pub struct Service {
    pub pool: Pool,
    pub audience: String,
}
impl Service {
    pub async fn db(&self) -> Api<Db> {
        self.pool.get().await.map_err(|_| Failure::Unavailable)
    }
    pub async fn challenge(&self, purpose: &str) -> Api<Json<serde_json::Value>> {
        let nonce = random32()?;
        let mut db = self.db().await?;
        let tx = db.transaction().await?;
        tx.execute("SELECT pg_advisory_xact_lock(1947047272)", &[])
            .await?;
        tx.execute(
            "DELETE FROM proof_challenges WHERE expires_at <= now()",
            &[],
        )
        .await?;
        let active: i64 = tx
            .query_one("SELECT COUNT(*) FROM proof_challenges", &[])
            .await?
            .get(0);
        if active >= 4096 {
            return Err(Failure::Unavailable);
        }
        tx.execute(
            "INSERT INTO proof_challenges VALUES($1,$2,now()+ interval '2 minutes')",
            &[&nonce.as_slice(), &purpose],
        )
        .await?;
        tx.commit().await?;
        Ok(Json(
            json!({"challenge": hex::encode(nonce), "audience":self.audience,"purpose":purpose,"expires_in":120}),
        ))
    }
}
pub async fn consume(tx: &tokio_postgres::Transaction<'_>, nonce: &[u8], purpose: &str) -> Api<()> {
    let n = tx.execute("DELETE FROM proof_challenges WHERE nonce=$1 AND purpose=$2 AND expires_at > clock_timestamp()", &[&nonce,&purpose]).await?;
    if n == 1 {
        Ok(())
    } else {
        Err(Failure::Unauthorized)
    }
}
pub fn random32() -> Api<[u8; 32]> {
    let mut buf = [0; 32];
    getrandom::fill(&mut buf).map_err(|_| Failure::Unavailable)?;
    Ok(buf)
}
pub fn decode(s: &str) -> Api<Vec<u8>> {
    hex::decode(s).map_err(|_| Failure::Invalid)
}
pub fn nonce(s: &str) -> Api<[u8; 32]> {
    decode(s)?.try_into().map_err(|_| Failure::Invalid)
}
pub fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
mod frame;
pub use frame::transcript;
pub fn verify_root(key: &IdentityVerifyingKey, purpose: &str, msg: &[u8], sig: &str) -> Api<()> {
    key.verify(
        &SigningContext::identity(purpose)?,
        msg,
        &Signature::from_bytes(&decode(sig)?)?,
    )?;
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Custody {
    SelfCustody,
    EncryptedBackup,
    ManagedRecovery,
}
impl Custody {
    pub fn label(self) -> &'static str {
        match self {
            Self::SelfCustody => "self_custody",
            Self::EncryptedBackup => "encrypted_backup",
            Self::ManagedRecovery => "managed_recovery",
        }
    }
}
/// Auth issuer grants the owner permission to enroll in this vault under the signup choice.
pub fn grant_message(
    vault: &str,
    issuer: &str,
    id: &[u8],
    root: &[u8],
    choice: Custody,
) -> Vec<u8> {
    transcript(
        vault,
        "custody-grant",
        &[issuer.as_bytes(), id, root, choice.label().as_bytes()],
    )
}
pub use frame::receipt_message;
pub fn unix_time() -> Api<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_secs())
        .map_err(|_| Failure::Unavailable)
}
pub fn timed_grant(audience: &str, base: &[u8], generation: i64, expires: u64) -> Vec<u8> {
    transcript(
        audience,
        "custody-grant-expiry",
        &[base, &generation.to_be_bytes(), &expires.to_be_bytes()],
    )
}
pub fn socket_path(name: &str) -> Result<PathBuf, StartupError> {
    let p = PathBuf::from(env_value(name)?);
    let m = fs::symlink_metadata(p.parent().ok_or("missing socket parent")?)?;
    let mode = m.mode() & 0o7777;
    if !p.is_absolute() || !m.is_dir() || !(mode == 0o700 || mode == 0o2710) {
        return Err(
            "socket parent must be private (0700) or dedicated setgid traversal-only (2710)".into(),
        );
    }
    Ok(p)
}
pub fn private_path(name: &str) -> Result<PathBuf, StartupError> {
    let p = PathBuf::from(env_value(name)?);
    let parent = p.parent().ok_or("missing parent directory")?;
    let meta = fs::symlink_metadata(parent)?;
    if !p.is_absolute() || !meta.is_dir() || meta.mode() & 0o077 != 0 {
        return Err(format!("{name} needs an absolute path in a private directory").into());
    }
    Ok(p)
}
pub fn read_secret(name: &str) -> Result<zeroize::Zeroizing<[u8; 32]>, StartupError> {
    let p = private_path(name)?;
    let meta = fs::symlink_metadata(&p)?;
    if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.len() != 32 {
        return Err(format!("{name} requires a private 32-byte regular file").into());
    }
    use std::io::Read;
    let mut key = zeroize::Zeroizing::new([0; 32]);
    fs::File::open(p)?.read_exact(&mut *key)?;
    Ok(key)
}
pub async fn serve(path: &Path, app: Router) -> Result<(), StartupError> {
    let listener = tokio::net::UnixListener::bind(path)?;
    let shared =
        fs::metadata(path.parent().ok_or("missing socket parent")?)?.mode() & 0o7777 == 0o2710;
    fs::set_permissions(
        path,
        fs::Permissions::from_mode(if shared { 0o660 } else { 0o600 }),
    )?;
    axum::serve(
        listener,
        app.layer(axum::middleware::map_response(
            |mut r: Response| async move {
                r.headers_mut()
                    .insert("cache-control", "no-store".parse().unwrap());
                r
            },
        )),
    )
    .with_graceful_shutdown(async {
        let term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate());
        if let Ok(mut term) = term {
            tokio::select! { _ = term.recv() => (), _ = tokio::signal::ctrl_c() => () }
        } else {
            let _ = tokio::signal::ctrl_c().await;
        }
    })
    .await?;
    fs::remove_file(path)?;
    Ok(())
}
