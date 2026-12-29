//! Who may prove a platform's name.

use std::sync::Arc;

use rustls::pki_types::CertificateDer;
use rustls::{ClientConfig, RootCertStore};

/// Who may prove that a server is the platform it says.
#[derive(Debug, Clone)]
pub struct Trust(Arc<ClientConfig>);

impl Trust {
    /// The authorities browsers trust, as Mozilla lists them.
    ///
    /// # Errors
    /// When the TLS library cannot be set up.
    pub fn public() -> Result<Self, rustls::Error> {
        Self::roots(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect())
    }

    /// This certificate only (DER), for a server of one's own.
    ///
    /// # Errors
    /// When it cannot be read.
    pub fn only(certificate: Vec<u8>) -> Result<Self, rustls::Error> {
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(certificate))?;
        Self::roots(roots)
    }

    // Deprecated for having no post-quantum key exchange; the other provider needs a C toolchain.
    #[allow(deprecated)]
    fn roots(roots: RootCertStore) -> Result<Self, rustls::Error> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Self(Arc::new(config)))
    }

    pub(super) fn config(&self) -> Arc<ClientConfig> {
        Arc::clone(&self.0)
    }
}
