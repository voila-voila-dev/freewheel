//! A camera's way in.

use std::net::SocketAddr;
use std::path::Path;

use studio::Id;
use studio::json::Fields;
use studio_input::srt::{Passphrase, SrtSettings, USUAL_LATENCY};

use super::ConfigError;
use super::secret_file::read_secret;

/// Where one way in of a camera listens.
#[derive(Debug)]
pub struct InputConfig {
    /// Which, as the show calls it.
    pub id: Id,
    /// Where it listens for SRT.
    pub listen: SocketAddr,
    /// Who it lets in.
    pub srt: SrtSettings,
}

impl InputConfig {
    pub(super) fn read(
        mut fields: Fields,
        folder: &Path,
        file: &Path,
    ) -> Result<Self, ConfigError> {
        let wrong = |error| ConfigError::new(file, error);
        let id = fields.text("id").map_err(wrong)?;
        let id = Id::new(&id).ok_or_else(|| wrong(fields.error("id", "is not a way in")))?;
        let listen: SocketAddr = fields
            .text("listen")
            .map_err(wrong)?
            .parse()
            .map_err(|_| wrong(fields.error("listen", "must be an address and a port")))?;
        let passphrase =
            if fields.is_null("passphraseFile") {
                // Taken, so that it is not said to be unknown.
                fields.take("passphraseFile").map_err(wrong)?;
                if !listen.ip().is_loopback() {
                    return Err(wrong(fields.error(
                        "passphraseFile",
                        "is needed: this address can be reached from other machines",
                    )));
                }
                None
            } else {
                let secret = folder.join(fields.text("passphraseFile").map_err(wrong)?);
                let passphrase = Passphrase::new(&read_secret(&secret)?);
                Some(passphrase.ok_or_else(|| {
                    ConfigError::new(&secret, "a passphrase has 10 to 79 characters")
                })?)
            };
        fields.finish().map_err(wrong)?;
        Ok(Self {
            id,
            listen,
            srt: SrtSettings {
                passphrase,
                latency: USUAL_LATENCY,
            },
        })
    }
}
