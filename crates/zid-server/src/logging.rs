//! Default log filter of the server.
//!
//! zauth's own crates log at info; dependencies only at warn. Every zauth
//! crate is listed, because a target missing from the filter is silenced
//! entirely: until this filter, production ran with `zid_server` alone, so
//! nothing `zid_methods` logged (why an email was not sent, among others)
//! ever reached the logs. `Dockerfile.vercel` sets `RUST_LOG` to the same
//! string; a test keeps the two equal. None of these crates logs an email
//! or IP address at info or above (see `log_privacy`).

/// Filter used when `RUST_LOG` is unset, and the image's `RUST_LOG`.
pub const DEFAULT_LOG_FILTER: &str = "warn,zid_server=info,zid_methods=info,\
zid_sessions=info,zid_storage=info,zid_policy=info,zid_identity_core=info,\
zid_integrations=info,tower_http=info";

#[cfg(test)]
mod tests {
    use super::DEFAULT_LOG_FILTER;
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::layer::SubscriberExt;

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

    #[test]
    fn zauth_crates_log_at_info_and_dependencies_only_warn() {
        let logs = Captured::default();
        let writer = logs.clone();
        let filter = tracing_subscriber::EnvFilter::new(DEFAULT_LOG_FILTER);
        let fmt = tracing_subscriber::fmt::layer()
            .with_writer(move || writer.clone())
            .with_ansi(false);
        let subscriber = tracing_subscriber::registry().with(filter).with(fmt);
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "zid_methods::service::email_skip", "methods-info");
            tracing::info!(target: "zid_server::email", "server-info");
            tracing::debug!(target: "zid_methods::service", "methods-debug");
            tracing::info!(target: "sqlx::query", "dependency-info");
            tracing::warn!(target: "sqlx::pool", "dependency-warn");
        });
        let logged = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("methods-info"), "{logged}");
        assert!(logged.contains("server-info"), "{logged}");
        assert!(logged.contains("dependency-warn"), "{logged}");
        assert!(!logged.contains("methods-debug"), "{logged}");
        assert!(!logged.contains("dependency-info"), "{logged}");
    }

    #[test]
    fn hosted_image_uses_the_default_filter() {
        let dockerfile = include_str!("../../../Dockerfile.vercel");
        let rust_log = dockerfile
            .lines()
            .find_map(|line| line.trim().strip_prefix("RUST_LOG="))
            .expect("Dockerfile.vercel sets RUST_LOG");
        let value = rust_log.trim_end_matches('\\').trim();
        assert_eq!(value, DEFAULT_LOG_FILTER);
    }
}
