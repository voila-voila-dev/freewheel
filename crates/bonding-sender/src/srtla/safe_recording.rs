//! What the outside says of the recording to upload.

use bonding_protocol::freewheel::RecordingId;

/// The recording, and how much of it may go up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeRecording {
    /// Its name for good. Another one: another recording took its place.
    pub id: RecordingId,
    /// Its length, counting only bytes that would survive a power cut on the box: the server must
    /// never hold bytes the box may come back without.
    pub bytes: u64,
}
