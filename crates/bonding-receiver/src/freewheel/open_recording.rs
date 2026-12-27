//! A recording a box opened in its session.

use bonding_protocol::freewheel::{LinkId, RecordingId, RecordingNumber};

/// Recordings one session keeps open: a box uploads one at a time, so older ones only see late
/// chunks. Beyond, the oldest is forgotten.
pub(crate) const MAX_OPEN_RECORDINGS: usize = 16;

/// A recording's short name in the session, and what it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpenRecording {
    pub(crate) number: RecordingNumber,
    pub(crate) id: RecordingId,
    /// The box asked where it stands, on this link; the disk has not answered yet.
    pub(crate) asked_on: Option<LinkId>,
}
