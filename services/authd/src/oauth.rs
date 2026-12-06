use super::{Auth, session, token_hash};
use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ml_dsa::{MlDsa87, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;
use uuid::Uuid;
use zero_auth_common::{Api, Failure, digest, random32};

pub(super) struct IssuerKey {
    key: SigningKey<MlDsa87>,
    jwk: Value,
    previous: Vec<Value>,
}
impl IssuerKey {
    pub(super) fn from_seed(seed: &[u8; 32]) -> Self {
        let key = SigningKey::<MlDsa87>::from_seed(seed.into());
        let vk: &VerifyingKey<MlDsa87> = key.as_ref();
        let mut jwk = json!({"alg":"ML-DSA-87","kty":"AKP","pub":B64.encode(vk.encode())});
        jwk["kid"] = json!(B64.encode(digest(jwk.to_string().as_bytes())));
        jwk["use"] = json!("sig");
        Self {
            key,
            jwk,
            previous: Vec::new(),
        }
    }
    pub(super) fn load_previous(
        &mut self,
        path: &std::path::Path,
    ) -> Result<(), zero_auth_common::StartupError> {
        let data = std::fs::read(path)?;
        let keys: Vec<String> = serde_json::from_slice(&data)?;
        if keys.len() > 4 {
            return Err("at most four previous OIDC public keys".into());
        }
        for public in keys {
            let bytes = B64.decode(&public)?;
            if bytes.len() != 2592 {
                return Err("invalid previous ML-DSA-87 public key".into());
            }
            let mut jwk = json!({"alg":"ML-DSA-87","kty":"AKP","pub":public});
            jwk["kid"] = json!(B64.encode(digest(jwk.to_string().as_bytes())));
            jwk["use"] = json!("sig");
            if jwk != self.jwk && !self.previous.contains(&jwk) {
                self.previous.push(jwk);
            }
        }
        Ok(())
    }
    fn sign(&self, claims: Value) -> Api<String> {
        let header = json!({"alg":"ML-DSA-87","kid":self.jwk["kid"],"typ":"JWT"});
        let message = format!(
            "{}.{}",
            B64.encode(header.to_string()),
            B64.encode(claims.to_string())
        );
        let sig = self
            .key
            .expanded_key()
            .sign_randomized(message.as_bytes(), b"", &mut getrandom::SysRng)
            .map_err(|_| Failure::Unavailable)?;
        Ok(format!("{message}.{}", B64.encode(sig.encode())))
    }
}
pub(super) fn routes() -> Router<Auth> {
    let public = Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/oauth/jwks", get(keys))
        .route("/oauth/token", post(exchange))
        .route(
            "/oauth/userinfo",
            get(userinfo).options(|| async { StatusCode::NO_CONTENT }),
        )
        .route("/oauth/revoke", post(revoke))
        .layer(axum::middleware::map_response(
            |mut r: Response| async move {
                let headers = r.headers_mut();
                headers.insert("access-control-allow-origin", "*".parse().unwrap());
                headers.insert(
                    "access-control-allow-headers",
                    "Authorization, Content-Type".parse().unwrap(),
                );
                headers.insert(
                    "access-control-allow-methods",
                    "GET, POST, OPTIONS".parse().unwrap(),
                );
                r
            },
        ));
    public
        .route("/v1/me/clients", post(register).get(clients))
        .route("/v1/me/clients/{id}", delete(remove))
        .route("/oauth/request", get(preview))
        .route("/oauth/decision", post(decide))
        .route("/v1/integrations/zos/establish", post(zos_establish))
}
async fn discovery(State(a): State<Auth>) -> Json<Value> {
    let i = &a.service.audience;
    Json(
        json!({"issuer":i,"authorization_endpoint":format!("{i}/oauth/authorize"),"token_endpoint":format!("{i}/oauth/token"),"userinfo_endpoint":format!("{i}/oauth/userinfo"),"revocation_endpoint":format!("{i}/oauth/revoke"),"jwks_uri":format!("{i}/oauth/jwks"),"scopes_supported":["openid"],"response_types_supported":["code"],"grant_types_supported":["authorization_code"],"subject_types_supported":["public"],"id_token_signing_alg_values_supported":["ML-DSA-87"],"token_endpoint_auth_methods_supported":["none"],"code_challenge_methods_supported":["S256"],"claims_supported":["iss","sub","aud","iat","exp","nonce"]}),
    )
}
async fn keys(State(a): State<Auth>) -> Json<Value> {
    Json(json!({"keys":std::iter::once(&a.oidc.jwk).chain(&a.oidc.previous).collect::<Vec<_>>()}))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    name: String,
    redirect_uri: String,
}
fn https_uri(s: &str) -> bool {
    let Ok(u) = Url::parse(s) else { return false };
    u.scheme() == "https"
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none()
        && u.fragment().is_none()
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
        && !s.contains('\\')
        && s.len() <= 2048
        && !u
            .query_pairs()
            .any(|(k, _)| matches!(k.as_ref(), "code" | "error" | "state" | "iss"))
}
async fn register(
    State(a): State<Auth>,
    h: HeaderMap,
    Json(r): Json<Registration>,
) -> Api<(StatusCode, Json<Value>)> {
    if r.name.trim() != r.name
        || r.name.is_empty()
        || r.name.len() > 100
        || r.name.chars().any(char::is_control)
        || !https_uri(&r.redirect_uri)
    {
        return Err(Failure::Invalid);
    }
    let (mut db, owner) = session(&a, &h).await?;
    let tx = db.transaction().await?;
    tx.query_one("SELECT id FROM accounts WHERE id=$1 FOR UPDATE", &[&owner])
        .await?;
    let count: i64 = tx
        .query_one(
            "SELECT count(*) FROM developer_clients WHERE owner_id=$1",
            &[&owner],
        )
        .await?
        .get(0);
    if count >= 64 {
        return Err(Failure::Conflict);
    }
    let id = Uuid::new_v4();
    tx.execute(
        "INSERT INTO developer_clients(id,owner_id,name,redirect_uri) VALUES($1,$2,$3,$4)",
        &[&id, &owner, &r.name, &r.redirect_uri],
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"client_id":id,"redirect_uri":r.redirect_uri})),
    ))
}
async fn clients(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Vec<Value>>> {
    let (db, id) = session(&a, &h).await?;
    Ok(Json(db.query("SELECT id,name,redirect_uri FROM developer_clients WHERE owner_id=$1 ORDER BY created_at",&[&id]).await?.iter().map(|r|json!({"client_id":r.get::<_,Uuid>(0),"name":r.get::<_,&str>(1),"redirect_uri":r.get::<_,&str>(2)})).collect()))
}
async fn remove(State(a): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Api<StatusCode> {
    let (db, owner) = session(&a, &h).await?;
    if db
        .execute(
            "DELETE FROM developer_clients WHERE id=$1 AND owner_id=$2",
            &[&id, &owner],
        )
        .await?
        == 0
    {
        return Err(Failure::Missing);
    }
    Ok(StatusCode::NO_CONTENT)
}
#[derive(Deserialize, Serialize)]
struct Request {
    client_id: Uuid,
    redirect_uri: String,
    response_type: String,
    scope: String,
    state: String,
    nonce: String,
    code_challenge: String,
    code_challenge_method: String,
}
impl Request {
    async fn client(&self, a: &Auth) -> Api<String> {
        let valid =
            |s: &str| (1..=256).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic());
        if self.response_type != "code"
            || self.scope != "openid"
            || self.code_challenge_method != "S256"
            || !valid(&self.nonce)
            || !valid(&self.state)
            || B64
                .decode(&self.code_challenge)
                .map_or(true, |v| v.len() != 32)
        {
            return Err(Failure::Invalid);
        }
        let row = a
            .service
            .db()
            .await?
            .query_opt(
                "SELECT name FROM developer_clients WHERE id=$1 AND redirect_uri=$2",
                &[&self.client_id, &self.redirect_uri],
            )
            .await?
            .ok_or(Failure::Invalid)?;
        Ok(row.get(0))
    }
}
async fn preview(State(a): State<Auth>, Query(r): Query<Request>) -> Api<Json<Value>> {
    Ok(Json(
        json!({"name":r.client(&a).await?,"redirect_uri":r.redirect_uri,"scope":r.scope}),
    ))
}
#[derive(Deserialize)]
struct Decision {
    request: Request,
    approve: bool,
}
async fn decide(State(a): State<Auth>, h: HeaderMap, Json(d): Json<Decision>) -> Api<Json<Value>> {
    let r = d.request;
    r.client(&a).await?;
    let (db, _) = session(&a, &h).await?;
    let mut next = Url::parse(&r.redirect_uri).map_err(|_| Failure::Invalid)?;
    if d.approve {
        let code = B64.encode(random32()?);
        db.execute(
            "DELETE FROM authorization_codes WHERE expires_at<=now()",
            &[],
        )
        .await?;
        db.execute("INSERT INTO authorization_codes SELECT $1,$2,token_hash,$3,$4,$5,now()+interval '90 seconds' FROM sessions WHERE token_hash=$6 AND expires_at>now()",&[&digest(code.as_bytes()).as_slice(),&r.client_id,&r.code_challenge,&r.nonce,&r.redirect_uri,&token_hash(&h)?.as_slice()]).await?.eq(&1).then_some(()).ok_or(Failure::Unauthorized)?;
        next.query_pairs_mut().append_pair("code", &code);
    } else {
        next.query_pairs_mut().append_pair("error", "access_denied");
    }
    next.query_pairs_mut()
        .append_pair("state", &r.state)
        .append_pair("iss", &a.service.audience);
    Ok(Json(json!({"redirect":next.as_str()})))
}
#[derive(Deserialize)]
struct Exchange {
    client_id: Uuid,
    grant_type: String,
    redirect_uri: String,
    code: String,
    code_verifier: String,
}
enum TokenError {
    Grant,
    Unsupported,
    Service,
}
impl IntoResponse for TokenError {
    fn into_response(self) -> Response {
        let (s, e) = match self {
            Self::Grant => (StatusCode::BAD_REQUEST, "invalid_grant"),
            Self::Unsupported => (StatusCode::BAD_REQUEST, "unsupported_grant_type"),
            Self::Service => (StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable"),
        };
        (s, Json(json!({"error":e}))).into_response()
    }
}
impl From<tokio_postgres::Error> for TokenError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Service
    }
}
impl From<Failure> for TokenError {
    fn from(_: Failure) -> Self {
        Self::Service
    }
}
async fn exchange(
    State(a): State<Auth>,
    Form(e): Form<Exchange>,
) -> Result<Json<Value>, TokenError> {
    if e.grant_type != "authorization_code" {
        return Err(TokenError::Unsupported);
    }
    if !(43..=128).contains(&e.code_verifier.len())
        || !e
            .code_verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
    {
        return Err(TokenError::Grant);
    }
    let mut db = a.service.db().await?;
    let tx = db.transaction().await?;
    let row=tx.query_opt("DELETE FROM authorization_codes c USING sessions s WHERE c.session_hash=s.token_hash AND s.expires_at>now() AND c.digest=$1 AND c.client_id=$2 AND c.redirect_uri=$3 AND c.challenge=$4 AND c.expires_at>now() RETURNING s.account_id,c.nonce,c.session_hash,LEAST(300,FLOOR(EXTRACT(EPOCH FROM s.expires_at-now()))::int)",&[&digest(e.code.as_bytes()).as_slice(),&e.client_id,&e.redirect_uri,&B64.encode(digest(e.code_verifier.as_bytes()))]).await?.ok_or(TokenError::Grant)?;
    let ttl: i32 = row.get(3);
    if ttl <= 0 {
        return Err(TokenError::Grant);
    }
    let access = B64.encode(random32()?);
    tx.execute("DELETE FROM developer_tokens WHERE expires_at<=now()", &[])
        .await?;
    tx.execute(
        "INSERT INTO developer_tokens VALUES($1,$2,$3, now()+$4::integer * interval '1 second')",
        &[
            &digest(access.as_bytes()).as_slice(),
            &e.client_id,
            &row.get::<_, Vec<u8>>(2),
            &ttl,
        ],
    )
    .await?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| TokenError::Service)?
        .as_secs();
    let token=a.oidc.sign(json!({"iss":a.service.audience,"sub":row.get::<_,Uuid>(0),"aud":e.client_id,"iat":now,"exp":now+ttl as u64,"nonce":row.get::<_,String>(1)}))?;
    tx.commit().await?;
    Ok(Json(
        json!({"access_token":access,"token_type":"Bearer","expires_in":ttl,"id_token":token,"scope":"openid"}),
    ))
}
async fn userinfo(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Value>> {
    let access = h
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Failure::Unauthorized)?;
    let row=a.service.db().await?.query_opt("SELECT s.account_id FROM sessions s JOIN developer_tokens t ON t.session_hash=s.token_hash WHERE t.digest=$1 AND t.expires_at>now() AND s.expires_at>now()",&[&digest(access.as_bytes()).as_slice()]).await?.ok_or(Failure::Unauthorized)?;
    Ok(Json(json!({"sub":row.get::<_,Uuid>(0)})))
}
// Exchange a zOS-audience token exactly once. Only the reconciled legacy row
// can identify the user of the existing application.
async fn zos_establish(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Value>> {
    let client = a.zos_client.ok_or(Failure::Missing)?;
    let access = h
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(Failure::Unauthorized)?;
    let row=a.service.db().await?.query_opt("DELETE FROM developer_tokens t USING sessions s, legacy_bindings b WHERE t.digest=$1 AND t.client_id=$2 AND t.session_hash=s.token_hash AND t.expires_at>now() AND s.expires_at>now() AND b.account_id=s.account_id AND b.source='zos' RETURNING b.legacy_id,s.account_id",&[&digest(access.as_bytes()).as_slice(),&client]).await?.ok_or(Failure::Unauthorized)?;
    Ok(Json(
        json!({"legacy_user_id":row.get::<_,String>(0),"sub":row.get::<_,Uuid>(1)}),
    ))
}
#[derive(Deserialize)]
struct Revoke {
    token: String,
    client_id: Uuid,
}
async fn revoke(State(a): State<Auth>, Form(r): Form<Revoke>) -> Api<StatusCode> {
    a.service
        .db()
        .await?
        .execute(
            "DELETE FROM developer_tokens WHERE digest=$1 AND client_id=$2",
            &[&digest(r.token.as_bytes()).as_slice(), &r.client_id],
        )
        .await?;
    Ok(StatusCode::OK)
}
