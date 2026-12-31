//! What the server writes down once the storage has a recording.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::sha256_digest::Sha256Digest;

/// The first line of the file, with its version.
const HEADER: &str = "freewheel archive 1";

/// The storage had, when it was asked, the same bytes as the server's copy.
///
/// As text, one `name value` per line, for whoever looks for a recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveProof {
    /// The recording's length.
    pub bytes: u64,
    /// The digest both copies had.
    pub sha256: Sha256Digest,
    /// Its file name on the storage.
    pub stored_as: String,
    /// When the storage gave that digest, in seconds since 1970.
    pub verified_at_s: u64,
}

impl ArchiveProof {
    /// How long ago the storage was asked; nothing if the clock went back since.
    #[must_use]
    pub fn age(&self, now: SystemTime) -> Duration {
        let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        now.saturating_sub(Duration::from_secs(self.verified_at_s))
    }

    /// Reads a proof; `None` for anything that is not one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut value = |name: &str| lines.next()?.strip_prefix(name)?.strip_prefix(' ');
        Some(Self {
            bytes: value("bytes")?.parse().ok()?,
            sha256: Sha256Digest::from_hex(value("sha256")?)?,
            stored_as: value("stored_as")
                .filter(|name| !name.is_empty())?
                .to_owned(),
            verified_at_s: value("verified_at_s")?.parse().ok()?,
        })
    }
}

impl fmt::Display for ArchiveProof {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{HEADER}")?;
        writeln!(formatter, "bytes {}", self.bytes)?;
        writeln!(formatter, "sha256 {}", self.sha256)?;
        writeln!(formatter, "stored_as {}", self.stored_as)?;
        writeln!(formatter, "verified_at_s {}", self.verified_at_s)
    }
}
