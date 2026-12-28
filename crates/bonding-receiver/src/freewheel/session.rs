//! One sender's session: its links and its SRT socket.

use bonding_protocol::freewheel::{LinkId, RecordingId, SessionId};

use super::limits::MAX_LINKS_PER_SESSION;
use super::link::Link;
use super::open_recording::OpenRecording;
use super::recent_chunks::RecentChunks;
use super::session_security::SessionSecurity;
use crate::recording::RecordingKey;
use crate::srtla::GroupHandle;

/// One sender's stream and the links carrying it.
#[derive(Debug)]
pub struct Session {
    pub(crate) id: SessionId,
    pub(crate) handle: GroupHandle,
    pub(crate) links: Vec<Link>,
    pub(crate) srt_open: bool,
    /// The link that delivered last: SRT's answers go back through it.
    pub(crate) return_link: Option<LinkId>,
    /// Sequence of the next data packet towards the sender.
    pub(crate) next_sequence: u32,
    /// Since when it has had no link (or when it was created).
    pub(crate) empty_since_us: u64,
    /// The recording chunks it received last, for its ACKs (empty without a recording).
    pub(crate) recent_chunks: RecentChunks,
    /// The recordings the box opened, latest last.
    pub(crate) recordings: Vec<OpenRecording>,
    /// Encrypted: its handshake and keys (`None` in clear).
    pub(crate) security: Option<Box<SessionSecurity>>,
}

impl Session {
    /// A session with no link yet; its ACKs carry at most `acknowledged_ranges` ranges of
    /// recording chunks.
    pub(crate) fn new(
        id: SessionId,
        handle: GroupHandle,
        now_us: u64,
        acknowledged_ranges: usize,
    ) -> Self {
        Self {
            id,
            handle,
            links: Vec::with_capacity(MAX_LINKS_PER_SESSION),
            srt_open: false,
            return_link: None,
            next_sequence: 0,
            empty_since_us: now_us,
            recent_chunks: RecentChunks::new(acknowledged_ranges),
            recordings: Vec::new(),
            security: None,
        }
    }

    /// Where the copy of its recording `id` is kept: under the box's key, once proven.
    pub(crate) fn recording_key(&self, id: RecordingId) -> RecordingKey {
        RecordingKey {
            owner: self.security.as_ref().map(|security| security.box_key),
            id,
        }
    }

    pub(crate) fn link_mut(&mut self, id: LinkId) -> Option<&mut Link> {
        self.links.iter_mut().find(|link| link.id == id)
    }
}
