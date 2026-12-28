//! Which recording, of which box.

use bonding_protocol::freewheel::RecordingId;
use freewheel_noise::PublicKey;

/// A recording and the box it belongs to: a box reaches only its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordingKey {
    /// The box's key, which its session proved; `None` in clear, where no box proves anything.
    pub owner: Option<PublicKey>,
    /// The recording's name for good.
    pub id: RecordingId,
}
