use super::{Auth, session};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zero_auth_common::{Api, Failure};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExternalId {
    provider: String,
    issuer: String,
    subject: String,
}
impl ExternalId {
    fn validate(&self) -> Api<()> {
        if self.provider.is_empty()
            || self.provider.len() > 64
            || !self
                .provider
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        {
            return Err(Failure::Invalid);
        }
        for value in [&self.issuer, &self.subject] {
            if value.is_empty()
                || value.len() > 512
                || value.trim() != value
                || value.chars().any(char::is_control)
            {
                return Err(Failure::Invalid);
            }
        }
        Ok(())
    }
}
#[derive(Serialize)]
struct Link {
    id: Uuid,
    #[serde(flatten)]
    external: ExternalId,
    verified: bool,
}
pub(super) fn routes() -> Router<Auth> {
    Router::new()
        .route("/v1/me/identifiers", get(list).post(add))
        .route("/v1/me/identifiers/{id}", delete(remove))
}
async fn add(
    State(a): State<Auth>,
    h: HeaderMap,
    Json(e): Json<ExternalId>,
) -> Api<(StatusCode, Json<Link>)> {
    let (db, account) = session(&a, &h).await?;
    e.validate()?;
    let id = Uuid::new_v4();
    db.execute("INSERT INTO connected_identifiers (id,account_id,provider,issuer,subject) VALUES ($1,$2,$3,$4,$5)",&[&id,&account,&e.provider,&e.issuer,&e.subject]).await?;
    Ok((
        StatusCode::CREATED,
        Json(Link {
            id,
            external: e,
            verified: false,
        }),
    ))
}
async fn list(State(a): State<Auth>, h: HeaderMap) -> Api<Json<Vec<Link>>> {
    let (db, account) = session(&a, &h).await?;
    let rows=db.query("SELECT id,provider,issuer,subject,verified_at IS NOT NULL FROM connected_identifiers WHERE account_id=$1 ORDER BY created_at,id",&[&account]).await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| Link {
                id: r.get(0),
                external: ExternalId {
                    provider: r.get(1),
                    issuer: r.get(2),
                    subject: r.get(3),
                },
                verified: r.get(4),
            })
            .collect(),
    ))
}
async fn remove(State(a): State<Auth>, h: HeaderMap, Path(id): Path<Uuid>) -> Api<StatusCode> {
    let (db, account) = session(&a, &h).await?;
    if db
        .execute(
            "DELETE FROM connected_identifiers WHERE account_id=$1 AND id=$2",
            &[&account, &id],
        )
        .await?
        == 0
    {
        return Err(Failure::Missing);
    }
    Ok(StatusCode::NO_CONTENT)
}
