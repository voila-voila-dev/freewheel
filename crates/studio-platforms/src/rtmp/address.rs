//! Where a platform takes streams.

use core::fmt;
use core::str::FromStr;

const RTMP_PORT: u16 = 1935;
const RTMPS_PORT: u16 = 443;

/// Where a platform takes streams, `rtmps://host[:port]/application`; the key is apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// Encrypted (`rtmps`) or not (`rtmp`).
    pub encrypted: bool,
    /// A name or an IP address, without brackets.
    pub host: String,
    /// 443 for `rtmps` and 1935 for `rtmp`, unless said.
    pub port: u16,
    /// What the platform calls the place: `live2`, `app`.
    pub application: String,
}

/// What is wrong with an address. It never repeats it: a key may have been written in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidAddress {
    /// Neither `rtmp://` nor `rtmps://`.
    Scheme,
    /// No host, or one that cannot be.
    Host,
    /// Not a number from 1 to 65535.
    Port,
    /// Nothing after the host, or something that is not printed.
    Application,
}

impl fmt::Display for InvalidAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Scheme => "the address must begin with rtmps:// or rtmp://",
            Self::Host => "the address has no valid host",
            Self::Port => "the port must be from 1 to 65535",
            Self::Application => {
                "the address must end with the application, as in rtmps://host/live2"
            }
        })
    }
}

impl core::error::Error for InvalidAddress {}

impl FromStr for Address {
    type Err = InvalidAddress;

    fn from_str(text: &str) -> Result<Self, InvalidAddress> {
        let (encrypted, rest) = match text.split_once("://") {
            Some(("rtmps", rest)) => (true, rest),
            Some(("rtmp", rest)) => (false, rest),
            _ => return Err(InvalidAddress::Scheme),
        };
        let (place, application) = rest.split_once('/').ok_or(InvalidAddress::Application)?;
        let application = application.trim_end_matches('/');
        if application.is_empty() || !application.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(InvalidAddress::Application);
        }
        let (host, port) = match place.strip_prefix('[') {
            // An IPv6 address, whose own colons are not the port's.
            Some(place) => {
                let (host, after) = place.split_once(']').ok_or(InvalidAddress::Host)?;
                match after.strip_prefix(':') {
                    Some(port) => (host, Some(port)),
                    None if after.is_empty() => (host, None),
                    None => return Err(InvalidAddress::Host),
                }
            }
            None => match place.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (place, None),
            },
        };
        let possible = |byte: u8| byte.is_ascii_alphanumeric() || b".-_:".contains(&byte);
        if host.is_empty() || !host.bytes().all(possible) {
            return Err(InvalidAddress::Host);
        }
        let port = match port {
            Some(port) => port.parse().ok().filter(|port| *port > 0),
            None if encrypted => Some(RTMPS_PORT),
            None => Some(RTMP_PORT),
        };
        Ok(Self {
            encrypted,
            host: host.to_owned(),
            port: port.ok_or(InvalidAddress::Port)?,
            application: application.to_owned(),
        })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (scheme, usual_port) = if self.encrypted {
            ("rtmps", RTMPS_PORT)
        } else {
            ("rtmp", RTMP_PORT)
        };
        write!(formatter, "{scheme}://")?;
        if self.host.contains(':') {
            write!(formatter, "[{}]", self.host)?;
        } else {
            formatter.write_str(&self.host)?;
        }
        if self.port != usual_port {
            write!(formatter, ":{}", self.port)?;
        }
        write!(formatter, "/{}", self.application)
    }
}
