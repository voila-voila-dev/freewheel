//! noq's transport settings for the live stream: multipath on, datagrams on, everything else
//! as noq ships it (congestion control, path order: option (a), no patch).

use std::sync::Arc;

use noq::{IdleTimeout, TransportConfig};

use crate::settings::{CONNECTION_IDLE_TIMEOUT, TransportSettings};

/// Paths a connection may hold: more than the modems a box has, so a reopened path never waits
/// for an old one to be discarded.
pub const MAX_PATHS: u32 = 16;

/// Datagrams received and not yet read, in bytes: room for a second of the stream at 8 Mbit/s.
pub const RECEIVE_BUFFER_BYTES: usize = 1024 * 1024;

/// The transport both sides use.
#[must_use]
pub fn transport_config(settings: &TransportSettings) -> Arc<TransportConfig> {
    let mut config = TransportConfig::default();
    config
        .max_concurrent_multipath_paths(MAX_PATHS)
        .datagram_receive_buffer_size(Some(RECEIVE_BUFFER_BYTES))
        .datagram_send_buffer_size(settings.send_buffer_bytes)
        .keep_alive_interval(Some(settings.keep_alive))
        .default_path_keep_alive_interval(Some(settings.keep_alive))
        .default_path_max_idle_timeout(Some(settings.path_idle_timeout))
        .max_idle_timeout(IdleTimeout::try_from(CONNECTION_IDLE_TIMEOUT).ok());
    Arc::new(config)
}
