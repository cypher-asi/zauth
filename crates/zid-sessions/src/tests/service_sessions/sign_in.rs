//! Service sign-in: the token's claims, its lifetime cap, and who may get
//! a service session.

use super::*;

#[tokio::test]
async fn service_sign_in_issues_a_token_of_its_audience_alone() {
    let f = fixture().await;
    let tokens = f.service_session().await;
    assert_service_claims(&tokens.access_token, f.gateway, tokens.session_id);
    assert_eq!(tokens.expires_in, 900);
    assert!(!tokens.refresh_token.is_empty());

    let record: ServiceSessionRecord = f
        .storage
        .get(CF_SERVICE_SESSIONS, tokens.session_id.as_bytes())
        .await
        .unwrap()
        .expect("the session is marked as a service session");
    assert_eq!(record.identity_id, f.gateway.0);
    assert_eq!(record.audience, AUDIENCE);
    let session = f.service.get_session(tokens.session_id).await.unwrap();
    assert_eq!(record.expires_at, session.expires_at);
}

#[tokio::test]
async fn service_token_lifetime_is_capped_at_900_seconds() {
    let (storage, _dir) = create_test_storage();
    let identity_core = create_test_identity_service(Arc::clone(&storage));
    let gateway = create_test_identity_with_machine(&identity_core).await;
    let service = SessionService::with_event_publisher(
        Arc::clone(&storage),
        Arc::clone(&identity_core),
        Arc::new(NoOpEventPublisher),
        [42u8; 32],
        "zid.test".to_string(),
        vec![DEFAULT_AUDIENCE.to_string()],
        3600,
        2_592_000,
    )
    .with_service_clients(vec![grant(gateway.0)]);
    service.initialize().await.unwrap();
    let tokens = service
        .create_service_session(gateway.0, gateway.1, gateway.2, AUDIENCE)
        .await
        .unwrap();
    assert_eq!(tokens.expires_in, MAX_CLIENT_TOKEN_TTL_SECS);
    assert_service_claims(&tokens.access_token, gateway, tokens.session_id);
}

#[tokio::test]
async fn only_a_registered_identity_and_audience_get_a_service_session() {
    let f = fixture().await;
    let (person, person_machine, person_ns) = f.person;
    let unregistered = f
        .service
        .create_service_session(person, person_machine, person_ns, AUDIENCE)
        .await;
    assert!(matches!(unregistered, Err(SessionError::NotServiceClient)));

    let (gateway, machine, ns) = f.gateway;
    for audience in [OPERATOR_AUDIENCE, DEFAULT_AUDIENCE, "z-other"] {
        let wrong = f
            .service
            .create_service_session(gateway, machine, ns, audience)
            .await;
        assert!(
            matches!(wrong, Err(SessionError::NotServiceClient)),
            "{audience}"
        );
    }

    // The machine must be the service's own.
    let foreign_machine = f
        .service
        .create_service_session(gateway, person_machine, ns, AUDIENCE)
        .await;
    assert!(matches!(
        foreign_machine,
        Err(SessionError::MachineNotOwned { .. })
    ));
}

#[tokio::test]
async fn a_service_identity_never_gets_a_default_audience_session() {
    let f = fixture().await;
    let (gateway, machine, ns) = f.gateway;
    let refused = f
        .service
        .create_session(
            gateway,
            machine,
            ns,
            vec!["AUTHENTICATE".to_string()],
            vec!["default".to_string()],
        )
        .await;
    assert!(matches!(refused, Err(SessionError::ServiceIdentity)));
}

#[tokio::test]
async fn a_grant_for_the_default_audience_is_dropped() {
    let f = fixture().await;
    let service = service_with(
        &f.storage,
        &f.identity_core,
        vec![ServiceClientGrant {
            identity_id: f.gateway.0,
            audience: DEFAULT_AUDIENCE.to_string(),
            disabled: false,
        }],
    );
    assert!(!service.is_service_identity(f.gateway.0));
    let (gateway, machine, ns) = f.gateway;
    let refused = service
        .create_service_session(gateway, machine, ns, DEFAULT_AUDIENCE)
        .await;
    assert!(matches!(refused, Err(SessionError::NotServiceClient)));
}
