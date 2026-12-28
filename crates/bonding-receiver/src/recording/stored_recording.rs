//! What the server says of a recording it keeps.

use bonding_protocol::freewheel::{ByteRange, RecordingStatus};

use super::recording_key::RecordingKey;

/// Where a recording stands on the server's disk: only what would survive a power cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRecording {
    /// Which recording.
    pub key: RecordingKey,
    /// Whether the server takes it, and has it whole.
    pub status: RecordingStatus,
    /// Every byte before this offset is on disk.
    pub contiguous_bytes: u64,
    /// The first runs on disk beyond, as many as one answer carries.
    pub ranges: Vec<ByteRange>,
}
