//! Service sessions after sign-in: refresh, introspection, revocation,
//! unregistering and disabling, and the cleanup sweep.

use super::*;

#[tokio::test]
async fn refresh_keeps_the_service_audience_and_rotates() {
    let f = fixture().await;
    let first = f.service_session().await;
    let second = f.refresh(&first, f.gateway.1).await.unwrap();
    assert_eq!(second.session_id, first.session_id);
    assert_eq!(second.expires_in, 900);
    assert_ne!(second.refresh_token, first.refresh_token);
    assert_service_claims(&second.access_token, f.gateway, first.session_id);
    assert!(f.any_audience_active(&second.access_token).await);

    let third = f.refresh(&second, f.gateway.1).await.unwrap();
    assert_service_claims(&third.access_token, f.gateway, first.session_id);

    // Reusing a spent refresh token is detected and ends the family.
    let reuse = f.refresh(&first, f.gateway.1).await;
    assert!(matches!(reuse, Err(SessionError::RefreshTokenReuse { .. })));
    let after_reuse = f.refresh(&third, f.gateway.1).await;
    assert!(after_reuse.is_err());
}

#[tokio::test]
async fn introspection_accepts_service_tokens_only_where_any_audience_is() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    let result = f
        .service
        .introspect_token_any_audience(tokens.access_token.clone())
        .await
        .unwrap();
    assert!(result.active);
    assert_eq!(result.identity_id, f.gateway.0);
    assert_eq!(result.session_id, tokens.session_id);
    assert_eq!(result.aud, Some(vec![AUDIENCE.to_string()]));
    assert!(result.capabilities.is_empty());

    // The default verification behind every other route refuses it.
    assert!(!f.default_active(&tokens.access_token).await);
    // So does a check for another audience.
    let other = f
        .service
        .introspect_token(
            tokens.access_token.clone(),
            Some(DEFAULT_AUDIENCE.to_string()),
        )
        .await
        .unwrap();
    assert!(!other.active);
}

#[tokio::test]
async fn revoking_the_session_ends_service_tokens_and_refresh() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    f.service.revoke_session(tokens.session_id).await.unwrap();
    assert!(!f.any_audience_active(&tokens.access_token).await);
    assert!(f.refresh(&tokens, f.gateway.1).await.is_err());
}

#[tokio::test]
async fn revoking_the_machine_ends_service_tokens_and_refresh() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    let (gateway, machine, _) = f.gateway;
    f.identity_core
        .revoke_machine_key(
            machine,
            gateway,
            machine,
            "key rotated".to_string(),
            "127.0.0.1".to_string(),
            "test".to_string(),
        )
        .await
        .unwrap();
    assert!(!f.any_audience_active(&tokens.access_token).await);
    assert!(matches!(
        f.refresh(&tokens, machine).await,
        Err(SessionError::MachineRevoked)
    ));
}

#[tokio::test]
async fn unregistering_the_service_cuts_it_off() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    assert!(f.any_audience_active(&tokens.access_token).await);

    // Same storage and keys, the service removed from SERVICE_CLIENTS.
    let without = service_with(&f.storage, &f.identity_core, Vec::new());
    without.initialize().await.unwrap();
    let inactive = without
        .introspect_token_any_audience(tokens.access_token.clone())
        .await
        .unwrap();
    assert!(!inactive.active);
    let refused = without
        .refresh_session(tokens.refresh_token.clone(), tokens.session_id, f.gateway.1)
        .await;
    assert!(matches!(refused, Err(SessionError::NotServiceClient)));
}

#[tokio::test]
async fn disabling_the_service_cuts_it_off_and_keeps_it_a_service() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    let mut disabled = grant(f.gateway.0);
    disabled.disabled = true;
    let service = service_with(&f.storage, &f.identity_core, vec![disabled]);
    service.initialize().await.unwrap();
    assert!(service.is_service_identity(f.gateway.0));

    let inactive = service
        .introspect_token_any_audience(tokens.access_token.clone())
        .await
        .unwrap();
    assert!(!inactive.active);
    let refused = service
        .refresh_session(tokens.refresh_token.clone(), tokens.session_id, f.gateway.1)
        .await;
    assert!(matches!(refused, Err(SessionError::NotServiceClient)));
    let (identity, machine, ns) = f.gateway;
    let no_new = service
        .create_service_session(identity, machine, ns, AUDIENCE)
        .await;
    assert!(matches!(no_new, Err(SessionError::NotServiceClient)));
    let no_person = service
        .create_session(identity, machine, ns, Vec::new(), Vec::new())
        .await;
    assert!(matches!(no_person, Err(SessionError::ServiceIdentity)));
}

#[tokio::test]
async fn a_session_opened_before_registration_is_never_active() {
    let f = fixture().await;
    // A person session of an identity that is registered afterwards.
    let unregistered = service_with(&f.storage, &f.identity_core, Vec::new());
    unregistered.initialize().await.unwrap();
    let (identity, machine, ns) = f.gateway;
    let old = unregistered
        .create_session(
            identity,
            machine,
            ns,
            vec!["AUTHENTICATE".to_string()],
            vec!["default".to_string()],
        )
        .await
        .unwrap();
    assert!(
        unregistered
            .introspect_token(old.access_token.clone(), None)
            .await
            .unwrap()
            .active
    );

    assert!(!f.default_active(&old.access_token).await);
    assert!(!f.any_audience_active(&old.access_token).await);
    assert!(matches!(
        f.refresh(&old, machine).await,
        Err(SessionError::ServiceIdentity)
    ));
}

#[tokio::test]
async fn people_and_existing_audiences_are_unchanged() {
    let f = fixture().await;
    let tokens = f.person_session().await;
    let c = claims(&tokens.access_token);
    assert_eq!(c["aud"], serde_json::json!([DEFAULT_AUDIENCE]));
    assert_eq!(c["capabilities"], serde_json::json!(["AUTHENTICATE"]));
    assert!(f.default_active(&tokens.access_token).await);
    assert!(f.any_audience_active(&tokens.access_token).await);
    assert!(!f
        .storage
        .exists(CF_SERVICE_SESSIONS, tokens.session_id.as_bytes())
        .await
        .unwrap());

    let refreshed = f.refresh(&tokens, f.person.1).await.unwrap();
    let c = claims(&refreshed.access_token);
    assert_eq!(c["aud"], serde_json::json!([DEFAULT_AUDIENCE]));
    assert!(c["capabilities"]
        .as_array()
        .is_some_and(|caps| !caps.is_empty()));
    assert!(f.default_active(&refreshed.access_token).await);

    // A registered OAuth client's code flow still works for people.
    let code = f
        .service
        .create_authorization_code(NewAuthorizationCode {
            client_id: "zpay-operator".to_string(),
            redirect_uri: "https://zpay.zero.tech/operator/api/sign-in/callback".to_string(),
            code_challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM".to_string(),
            audience: OPERATOR_AUDIENCE.to_string(),
            session_id: tokens.session_id,
        })
        .await
        .unwrap();
    let issued = f
        .service
        .redeem_authorization_code(CodeExchange {
            code: &code,
            client_id: "zpay-operator",
            redirect_uri: "https://zpay.zero.tech/operator/api/sign-in/callback",
            code_verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        })
        .await
        .unwrap();
    assert!(f.any_audience_active(&issued.access_token).await);
    assert!(!f.default_active(&issued.access_token).await);
}

#[tokio::test]
async fn expired_service_records_are_swept() {
    let f = fixture().await;
    let live = f.service_session().await;
    let stale = f.service_session().await;
    let mut record: ServiceSessionRecord = f
        .storage
        .get(CF_SERVICE_SESSIONS, stale.session_id.as_bytes())
        .await
        .unwrap()
        .unwrap();
    record.expires_at = current_timestamp() - 1;
    f.storage
        .put(CF_SERVICE_SESSIONS, stale.session_id.as_bytes(), &record)
        .await
        .unwrap();

    let stats = f
        .service
        .cleanup_expired(
            current_timestamp(),
            Instant::now() + Duration::from_secs(30),
            0,
        )
        .await
        .unwrap();
    assert_eq!(stats.service_sessions_removed, 1);
    assert!(stats.complete);
    assert!(f
        .storage
        .exists(CF_SERVICE_SESSIONS, live.session_id.as_bytes())
        .await
        .unwrap());
    assert!(!f
        .storage
        .exists(CF_SERVICE_SESSIONS, stale.session_id.as_bytes())
        .await
        .unwrap());
}
