//! What the log says when a request ends without an email: the purpose, the
//! reason and the recipient's domain, never the address.

use std::sync::{Arc, Mutex};

use super::email_test_support::*;
use crate::email_token::EmailTokenPurpose;

/// Log output written while the test runs.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut out) = self.0.lock() {
            out.extend_from_slice(buf);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    /// Route this thread's logs here until the guard drops.
    fn install(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .finish();
        tracing::subscriber::set_default(subscriber)
    }

    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

fn assert_no_address(logged: &str, email: &str) {
    let local_part = email.split('@').next().unwrap();
    assert!(!logged.contains(local_part), "address logged: {logged}");
}

#[tokio::test]
async fn reset_without_a_password_sends_a_notice_and_logs_no_address() {
    let (service, _) = memory_service();
    let logs = Captured::default();
    let _guard = logs.install();
    let email = "stranger.reset@example.com";

    let notice = service.request_password_reset(email).await.unwrap();

    assert_eq!(
        notice.map(|n| n.purpose),
        Some(EmailTokenPurpose::NoPasswordNotice)
    );
    let logged = logs.text();
    assert!(logged.contains("without a password"), "{logged}");
    assert_no_address(&logged, email);
}

#[tokio::test]
async fn second_reset_within_the_cooldown_logs_why_no_email_went_out() {
    let (service, _) = memory_service();
    let email = "cooling.down@example.com";
    verified_sign_up(&service, email, "first password 1").await;
    let logs = Captured::default();
    let _guard = logs.install();

    assert!(service
        .request_password_reset(email)
        .await
        .unwrap()
        .is_some());
    assert!(service
        .request_password_reset(email)
        .await
        .unwrap()
        .is_none());

    let logged = logs.text();
    assert!(logged.contains("No email sent"), "{logged}");
    assert!(logged.contains("purpose=\"reset_password\""), "{logged}");
    assert!(logged.contains("reason=\"cooldown\""), "{logged}");
    assert!(
        logged.contains("recipient_domain=\"example.com\""),
        "{logged}"
    );
    assert_no_address(&logged, email);
}

#[tokio::test]
async fn verification_resend_logs_verified_and_unknown_addresses() {
    let (service, _) = memory_service();
    let verified = "already.done@example.com";
    verified_sign_up(&service, verified, "first password 1").await;
    let logs = Captured::default();
    let _guard = logs.install();

    let resent = service.resend_email_verification(verified).await.unwrap();
    assert!(resent.is_none());
    let unknown = service
        .resend_email_verification("never.seen@example.org")
        .await
        .unwrap();
    assert!(unknown.is_none());

    let logged = logs.text();
    assert!(logged.contains("reason=\"already_verified\""), "{logged}");
    assert!(
        logged.contains("reason=\"no_password_sign_in\""),
        "{logged}"
    );
    assert!(
        logged.contains("recipient_domain=\"example.org\""),
        "{logged}"
    );
    assert_no_address(&logged, verified);
    assert_no_address(&logged, "never.seen@example.org");
}
