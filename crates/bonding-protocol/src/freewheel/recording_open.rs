//! The box's question: "here is recording X, what do you have of it?"

use super::recording_id::{RecordingId, RecordingNumber};

/// Opens a recording in the session, or asks again where it stands. The server answers with a
/// [`RecordingState`](super::RecordingState); no chunk of the recording leaves before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingOpen {
    /// Its short name for the rest of the session.
    pub number: RecordingNumber,
    /// Its name for good.
    pub id: RecordingId,
    /// Its whole length in bytes once it has ended; `None` while it may still grow.
    pub ended_bytes: Option<u64>,
}
