//! The port between the sender and the outside world.

use std::net::{Ipv4Addr, SocketAddrV4};

use bonding_protocol::freewheel::RecordingId;

use super::link_handle::LinkHandle;
use super::safe_recording::SafeRecording;
use super::sender_event::SenderEvent;

/// An I/O operation that did not complete (a short send counts as a failure).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoFailure;

/// Everything [`Sender`](super::Sender) needs from outside. The server implements it with UDP
/// sockets; tests with a recording fake.
pub trait SenderIo {
    /// Opens the link's socket, bound to `source` so it leaves through that modem.
    ///
    /// # Errors
    /// The socket could not be created or bound (e.g. the modem has no such address yet).
    fn open_link(&mut self, link: LinkHandle, source: Ipv4Addr) -> Result<(), IoFailure>;

    /// Closes the link's socket, when the link is removed from the list.
    fn close_link(&mut self, link: LinkHandle);

    /// Sends a datagram to the receiver on that link's socket.
    ///
    /// # Errors
    /// The datagram did not leave whole (including a full socket buffer).
    fn send_on_link(
        &mut self,
        link: LinkHandle,
        receiver: SocketAddrV4,
        datagram: &[u8],
    ) -> Result<(), IoFailure>;

    /// Sends a datagram back to the SRT caller. Failures are ignored, as upstream does.
    ///
    /// # Errors
    /// The datagram did not leave whole.
    fn send_to_srt(&mut self, caller: SocketAddrV4, datagram: &[u8]) -> Result<(), IoFailure>;

    /// The recording to upload as it stands now (the freewheel transport's background class);
    /// `None` while there is none to read. Only called with a recording enabled, and never waits
    /// for the disk; the default has none.
    fn recording(&mut self) -> Option<SafeRecording> {
        None
    }

    /// `bytes` of the recording `id` are on the server's disk, from its start; `whole`: it ended
    /// there, another one may take its place.
    fn on_recording_safe(&mut self, id: RecordingId, bytes: u64, whole: bool) {
        let _ = (id, bytes, whole);
    }

    /// The server knows another recording under this one's id: gives it a new one, which
    /// [`recording`](Self::recording) says once it is ready.
    fn renew_recording_id(&mut self) {}

    /// Fills `out` with the recording's bytes from `offset`.
    ///
    /// # Errors
    /// Those bytes cannot be read (yet).
    fn read_recording(&mut self, offset: u64, out: &mut [u8]) -> Result<(), IoFailure> {
        let _ = (offset, out);
        Err(IoFailure)
    }

    /// Something worth a log line happened. Never called per packet, except for failed sends.
    fn report(&mut self, event: SenderEvent) {
        let _ = event;
    }
}
