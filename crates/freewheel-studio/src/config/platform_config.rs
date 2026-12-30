//! A platform an output goes to.

use std::net::IpAddr;
use std::path::Path;

use studio::json::Fields;
use studio_platforms::rtmp::{Address, StreamKey};

use super::ConfigError;
use super::secret_file::read_secret;

/// A platform an output goes to.
#[derive(Debug, Clone)]
pub struct PlatformConfig {
    /// What people call it.
    pub name: String,
    /// Where it takes streams.
    pub address: Address,
    /// To which channel.
    pub key: StreamKey,
}

impl PlatformConfig {
    pub(super) fn read(
        mut fields: Fields,
        folder: &Path,
        file: &Path,
    ) -> Result<Self, ConfigError> {
        let wrong = |error| ConfigError::new(file, error);
        let name = fields.text("name").map_err(wrong)?;
        let address: Address = fields
            .text("address")
            .map_err(wrong)?
            .parse()
            .map_err(|error| wrong(fields.error("address", format!("{error}"))))?;
        let is_here = address.host == "localhost"
            || address
                .host
                .parse()
                .is_ok_and(|ip: IpAddr| ip.is_loopback());
        if !address.encrypted && !is_here {
            return Err(wrong(fields.error(
                "address",
                "must begin with rtmps://: the key would travel in clear",
            )));
        }
        let secret = folder.join(fields.text("keyFile").map_err(wrong)?);
        let key = StreamKey::new(&read_secret(&secret)?)
            .ok_or_else(|| ConfigError::new(&secret, "is not a stream key"))?;
        fields.finish().map_err(wrong)?;
        Ok(Self { name, address, key })
    }
}
