use std::sync::Arc;

use rustls::crypto::aws_lc_rs;
use rustls::{ClientConfig, RootCertStore};

/// TLS for a relay's links: the provider's safe versions and suites, the roots of `webpki-roots`,
/// and HTTP/1.1, the WebSocket's protocol. A reader or a writer builds it once, and each of its
/// links shares it, so its roots are parsed once and a link opened again resumes the session the
/// last one held, from the cache the config keeps ([rustls `ClientConfig::resumption`](https://docs.rs/rustls/latest/rustls/client/struct.ClientConfig.html#structfield.resumption)).
#[derive(Debug, Clone)]
pub(crate) struct RelayTls(Arc<ClientConfig>);

impl RelayTls {
    pub(crate) fn new() -> Self {
        let mut config =
            ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("the provider holds the safe versions")
                .with_root_certificates(RootCertStore::from_iter(
                    webpki_roots::TLS_SERVER_ROOTS.iter().cloned(),
                ))
                .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Self(Arc::new(config))
    }

    /// The config a link's TLS starts from.
    pub(crate) fn config(&self) -> Arc<ClientConfig> {
        Arc::clone(&self.0)
    }
}
