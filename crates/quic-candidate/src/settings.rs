//! The candidate's settings, from `QUIC_*` variables (and the encoder's ceiling, as
//! `freewheel-sender` reads it), with tests.

use std::path::PathBuf;
use std::time::Duration;

/// How long video may wait at the box before it is dropped: the same 500 ms cap as our
/// transport's sends past the window (`decisions.md`, 2026-11-17).
pub const QUEUE_LIMIT: Duration = Duration::from_millis(500);

/// Datagram send buffer when the encoder's ceiling is unknown: noq's own default (1 MiB).
pub const DEFAULT_SEND_BUFFER_BYTES: usize = 1024 * 1024;

/// Keep-alive on each path: often enough to notice a dead modem within the idle timeout.
pub const DEFAULT_KEEP_ALIVE: Duration = Duration::from_millis(250);

/// A path silent this long is abandoned (and reopened when its modem answers). noq sets none
/// (a dead path would stay forever); 1 s abandoned a bursty link over and over in the lab
/// (`real-ride`, 2026-12-06), each reopen starting from a small window, so 3 s.
pub const DEFAULT_PATH_IDLE_TIMEOUT: Duration = Duration::from_secs(3);

/// The whole connection gives up only after this long with no path at all.
pub const CONNECTION_IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// What the transport needs, both sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportSettings {
    /// Bytes of datagrams queued at most; older ones go first when full.
    pub send_buffer_bytes: usize,
    /// Keep-alive on each path.
    pub keep_alive: Duration,
    /// Idle time before a path is abandoned.
    pub path_idle_timeout: Duration,
}

impl TransportSettings {
    /// From `QUIC_SEND_BUFFER_BYTES`, `QUIC_KEEP_ALIVE_MS`, `QUIC_PATH_IDLE_TIMEOUT_MS`, and,
    /// without the first, `FREEWHEEL_MAX_VIDEO_BPS` (+ `FREEWHEEL_AUDIO_BPS`): [`QUEUE_LIMIT`]
    /// of the stream at its ceiling.
    ///
    /// # Errors
    /// A value that is not a number.
    pub fn from_environment(read: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let number = |name: &str| -> Result<Option<u64>, String> {
            read(name)
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .trim()
                        .parse::<u64>()
                        .map_err(|_| format!("{name}={value}: not a number"))
                })
                .transpose()
        };
        let ceiling_bps = number("FREEWHEEL_MAX_VIDEO_BPS")?
            .map(|video| video + number("FREEWHEEL_AUDIO_BPS").ok().flatten().unwrap_or(0));
        let send_buffer_bytes = match number("QUIC_SEND_BUFFER_BYTES")? {
            Some(bytes) => {
                usize::try_from(bytes).map_err(|_| "QUIC_SEND_BUFFER_BYTES too large")?
            }
            None => ceiling_bps.map_or(DEFAULT_SEND_BUFFER_BYTES, queue_bytes_at),
        };
        Ok(Self {
            send_buffer_bytes,
            keep_alive: number("QUIC_KEEP_ALIVE_MS")?
                .map_or(DEFAULT_KEEP_ALIVE, Duration::from_millis),
            path_idle_timeout: number("QUIC_PATH_IDLE_TIMEOUT_MS")?
                .map_or(DEFAULT_PATH_IDLE_TIMEOUT, Duration::from_millis),
        })
    }
}

/// Bytes the stream sends in [`QUEUE_LIMIT`] at `bps`.
#[must_use]
pub fn queue_bytes_at(bps: u64) -> usize {
    let bytes = u128::from(bps) * QUEUE_LIMIT.as_millis() / 8 / 1000;
    usize::try_from(bytes).unwrap_or(usize::MAX)
}

/// The box's key files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenderKeys {
    /// `QUIC_PRIVATE_KEY`: the box's key.
    pub private_key: PathBuf,
    /// `QUIC_SERVER_PUBLIC_KEY`: the server's public key (hex, first word).
    pub server_public_key: PathBuf,
}

/// The server's key files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverKeys {
    /// `QUIC_PRIVATE_KEY`: the server's key.
    pub private_key: PathBuf,
    /// `QUIC_AUTHORIZED_KEYS`: the boxes' public keys, one per line.
    pub authorized_keys: PathBuf,
}

fn required(read: &impl Fn(&str) -> Option<String>, name: &str) -> Result<PathBuf, String> {
    read(name)
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{name} is required (quic-keygen makes the keys)"))
}

impl SenderKeys {
    /// From `QUIC_PRIVATE_KEY` and `QUIC_SERVER_PUBLIC_KEY`.
    ///
    /// # Errors
    /// One is missing.
    pub fn from_environment(read: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        Ok(Self {
            private_key: required(&read, "QUIC_PRIVATE_KEY")?,
            server_public_key: required(&read, "QUIC_SERVER_PUBLIC_KEY")?,
        })
    }
}

impl ReceiverKeys {
    /// From `QUIC_PRIVATE_KEY` and `QUIC_AUTHORIZED_KEYS`.
    ///
    /// # Errors
    /// One is missing.
    pub fn from_environment(read: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        Ok(Self {
            private_key: required(&read, "QUIC_PRIVATE_KEY")?,
            authorized_keys: required(&read, "QUIC_AUTHORIZED_KEYS")?,
        })
    }
}
