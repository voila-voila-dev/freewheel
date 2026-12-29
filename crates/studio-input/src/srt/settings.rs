//! How to listen.

use core::time::Duration;

use super::Passphrase;

/// What the lab and the box use: time enough to send again what a cellular link lost.
pub const USUAL_LATENCY: Duration = Duration::from_secs(2);

/// How to listen for one camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrtSettings {
    /// Without one, anybody who reaches the port is let in: only behind our own transport, which
    /// knows its boxes.
    pub passphrase: Option<Passphrase>,
    /// How long bytes are held, for the lost ones to be sent again. The caller may ask for more.
    pub latency: Duration,
}
