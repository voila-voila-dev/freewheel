//! What the sender tells its logs.

use std::net::{Ipv4Addr, SocketAddrV4};

/// One line of the sender's log. Links are named by their source address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SenderEvent {
    /// A source address joined the list.
    LinkAdded {
        /// Its address.
        source: Ipv4Addr,
    },
    /// A source address left the list; its socket is closed.
    LinkRemoved {
        /// Its address.
        source: Ipv4Addr,
    },
    /// At start, a link's socket could not be bound (retried quietly every second).
    LinkNotOpened {
        /// Its address.
        source: Ipv4Addr,
    },
    /// The receiver answered our REG1: the group id is complete, REG2 goes out on every link.
    GroupRegistered {
        /// The link that carried the REG1.
        source: Ipv4Addr,
    },
    /// A REG2 answer whose first half is not ours: ignored.
    GroupIdMismatch {
        /// The link it came on.
        source: Ipv4Addr,
    },
    /// A REG3: the receiver registered this link.
    LinkEstablished {
        /// Its address.
        source: Ipv4Addr,
    },
    /// A link heard nothing for too long (or a send failed): reset, registered again.
    LinkFailed {
        /// Its address.
        source: Ipv4Addr,
    },
    /// A datagram could not be sent on a link, which stops carrying data at once.
    SendFailed {
        /// Its address.
        source: Ipv4Addr,
    },
    /// No link can carry data (logged every second once the sender has been connected).
    NoLinkAvailable,
    /// Nothing worked on the receiver's address: trying the next one it resolved to.
    TryingReceiver {
        /// The next address.
        receiver: SocketAddrV4,
    },
    /// Every link failed for too long: the sender stops.
    GaveUp {
        /// It had been connected once (upstream: "failed to re-establish").
        had_connected: bool,
    },
    /// The recording to upload has stopped growing: its last bytes go.
    RecordingEnded {
        /// Its length.
        bytes: u64,
    },
    /// The server said what it has of the recording: the rest goes.
    RecordingResumed {
        /// Bytes on its disk from the recording's start.
        safe_bytes: u64,
    },
    /// The server has more of this recording than the box: it is another one, sent whole under a
    /// new id.
    RecordingReplaced,
    /// The server takes no recording for now; it is asked again.
    RecordingRefused {
        /// Its disk is full (else its uploads are off).
        disk_full: bool,
    },
    /// The whole recording is on the server's disk.
    RecordingDelivered {
        /// Its length.
        bytes: u64,
        /// Chunks sent, resends included.
        sent_chunks: u64,
        /// Chunk copies lost on the way.
        lost_chunks: u64,
    },
}
