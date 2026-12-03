//! Post-Quantum Hybrid TLS 1.3 (`X25519MLKEM768`) HTTP Agent Builder for Webizen AI Synth.
//!
//! Configures `rustls` with the `aws-lc-rs` cryptographic provider (`X25519MLKEM768` enabled by
//! default in TLS 1.3) and Mozilla `webpki-roots` so outbound BioPortal, Colab, SPARQL/GIS,
//! and GitHub Release requests never downgrade to `ring`'s classical-only X25519 provider.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

static PQ_CLIENT_CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();

/// Shared `Arc<rustls::ClientConfig>` backed by `aws-lc-rs` (`X25519MLKEM768` PQ-hybrid TLS 1.3).
pub fn client_config() -> Arc<rustls::ClientConfig> {
    PQ_CLIENT_CONFIG
        .get_or_init(|| {
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let provider = rustls::crypto::aws_lc_rs::default_provider();
            let cfg = rustls::ClientConfig::builder_with_provider(provider.into())
                .with_safe_default_protocol_versions()
                .expect("aws-lc-rs supports TLS 1.3 and TLS 1.2")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(cfg)
        })
        .clone()
}

/// Build a `ureq::Agent` pinned to the `aws-lc-rs` PQ-hybrid TLS 1.3 `ClientConfig`.
pub fn agent(timeout: Duration, redirects: u32, user_agent: &str) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .tls_config(client_config())
        .timeout(timeout)
        .redirects(redirects)
        .user_agent(user_agent)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pq_tls_provider_advertises_x25519_mlkem768_hybrid_kex() {
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let has_pq = provider
            .kx_groups
            .iter()
            .any(|g| format!("{:?}", g.name()).to_ascii_uppercase().contains("MLKEM768"));
        assert!(has_pq, "aws-lc-rs provider must advertise X25519MLKEM768");
        let _cfg = client_config();
    }
}
