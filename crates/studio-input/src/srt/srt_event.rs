//! What the listener tells, and what it asks for.

use std::net::SocketAddr;

/// What happens to the camera's stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrtEvent<'a> {
    /// A caller was let in: a new stream begins.
    Arrived,
    /// The next bytes, in order, once their time has come.
    Bytes(&'a [u8]),
    /// Bytes are missing before the next ones: they could not be sent again in time.
    Lost,
    /// The stream is over: the caller said so, went silent, or was replaced by another.
    Left,
}

/// Where the listener's datagrams and events go.
pub trait SrtOutput {
    /// Sends a datagram. One that cannot be sent is lost, like any other.
    fn send(&mut self, datagram: &[u8], to: SocketAddr);
    /// Tells what happened.
    fn tell(&mut self, event: SrtEvent<'_>);
}
