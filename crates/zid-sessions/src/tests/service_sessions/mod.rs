//! Sessions of registered service identities (`SERVICE_CLIENTS`): tokens
//! of the service's audience alone at sign-in and on refresh, accepted only
//! where any audience is, revocable, cut off when the service is no longer
//! registered, and no change for people's sessions and audiences.

mod lifecycle;
mod sign_in;

use super::helpers::*;
use crate::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;
use zid_identity_core::IdentityCore;
use zid_storage::{column_families::CF_SERVICE_SESSIONS, EncryptedStorage, Storage};

const DEFAULT_AUDIENCE: &str = "zero-vault.test";
const AUDIENCE: &str = "z-billing";
const OPERATOR_AUDIENCE: &str = "z-operator";

type Service = SessionService<EncryptedStorage, TestIdentityService, NoOpEventPublisher>;

struct Fixture {
    storage: Arc<EncryptedStorage>,
    identity_core: Arc<TestIdentityService>,
    service: Service,
    /// The registered service identity (aura-gateway) and its machine.
    gateway: (Uuid, Uuid, Uuid),
    /// A person's identity, not registered.
    person: (Uuid, Uuid, Uuid),
}

fn service_with(
    storage: &Arc<EncryptedStorage>,
    identity_core: &Arc<TestIdentityService>,
    grants: Vec<ServiceClientGrant>,
) -> Service {
    SessionService::new(
        Arc::clone(storage),
        Arc::clone(identity_core),
        [42u8; 32],
        "zid.test".to_string(),
        vec![DEFAULT_AUDIENCE.to_string()],
    )
    .with_client_audiences(vec![OPERATOR_AUDIENCE.to_string()])
    .with_service_clients(grants)
}

fn grant(identity_id: Uuid) -> ServiceClientGrant {
    ServiceClientGrant {
        identity_id,
        audience: AUDIENCE.to_string(),
        disabled: false,
    }
}

async fn fixture() -> Fixture {
    let (storage, _dir) = create_test_storage();
    let identity_core = create_test_identity_service(Arc::clone(&storage));
    let gateway = create_test_identity_with_machine(&identity_core).await;
    let person = create_test_identity_with_machine(&identity_core).await;
    let service = service_with(&storage, &identity_core, vec![grant(gateway.0)]);
    service.initialize().await.unwrap();
    Fixture {
        storage,
        identity_core,
        service,
        gateway,
        person,
    }
}

impl Fixture {
    async fn service_session(&self) -> SessionTokens {
        let (identity_id, machine_id, namespace_id) = self.gateway;
        self.service
            .create_service_session(identity_id, machine_id, namespace_id, AUDIENCE)
            .await
            .unwrap()
    }

    async fn person_session(&self) -> SessionTokens {
        let (identity_id, machine_id, namespace_id) = self.person;
        self.service
            .create_session(
                identity_id,
                machine_id,
                namespace_id,
                vec!["AUTHENTICATE".to_string()],
                vec!["default".to_string()],
            )
            .await
            .unwrap()
    }

    async fn refresh(&self, tokens: &SessionTokens, machine_id: Uuid) -> Result<SessionTokens> {
        self.service
            .refresh_session(tokens.refresh_token.clone(), tokens.session_id, machine_id)
            .await
    }

    /// Whether `/v1/auth/introspect`'s check reports the token active.
    async fn any_audience_active(&self, token: &str) -> bool {
        self.service
            .introspect_token_any_audience(token.to_string())
            .await
            .unwrap()
            .active
    }

    /// Whether the default check (every other route) reports it active.
    async fn default_active(&self, token: &str) -> bool {
        self.service
            .introspect_token(token.to_string(), None)
            .await
            .unwrap()
            .active
    }
}

fn claims(token: &str) -> serde_json::Value {
    let payload = token.split('.').nth(1).unwrap();
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap()
}

/// The claims zpay checks: its audience alone, the service identity, every
/// zauth claim, `iat` = `nbf`, at most 900 s.
fn assert_service_claims(token: &str, gateway: (Uuid, Uuid, Uuid), session_id: Uuid) {
    let c = claims(token);
    assert_eq!(c["aud"], serde_json::json!([AUDIENCE]));
    assert_eq!(c["iss"], "zid.test");
    assert_eq!(c["sub"], gateway.0.to_string());
    assert_eq!(c["machine_id"], gateway.1.to_string());
    assert_eq!(c["namespace_id"], gateway.2.to_string());
    assert_eq!(c["session_id"], session_id.to_string());
    assert_eq!(c["capabilities"], serde_json::json!([]));
    assert_eq!(c["scope"], serde_json::json!([]));
    assert!(c["jti"].as_str().is_some_and(|jti| !jti.is_empty()));
    assert!(c["revocation_epoch"].is_u64());
    assert_eq!(c["iat"], c["nbf"]);
    let lifetime = c["exp"].as_u64().unwrap() - c["iat"].as_u64().unwrap();
    assert!(lifetime > 0 && lifetime <= MAX_CLIENT_TOKEN_TTL_SECS);
}
