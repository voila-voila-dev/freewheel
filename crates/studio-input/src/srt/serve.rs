//! The listener on a real socket.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::{SrtEvent, SrtListener, SrtOutput};

/// The longest datagram there is.
const MAX_DATAGRAM_BYTES: usize = 65_535;

struct Io<'a> {
    socket: &'a UdpSocket,
    on_event: &'a mut dyn FnMut(SrtEvent<'_>),
}

impl SrtOutput for Io<'_> {
    fn send(&mut self, datagram: &[u8], to: SocketAddr) {
        // Lost here or on the way, SRT asks again.
        let _ = self.socket.send_to(datagram, to);
    }

    fn tell(&mut self, event: SrtEvent<'_>) {
        (self.on_event)(event);
    }
}

/// Listens until `stop` is set, looked at every second at least. `on_event` must be quick: what
/// arrives waits for it.
///
/// # Errors
/// When the socket is of no more use.
pub fn serve(
    socket: &UdpSocket,
    listener: &mut SrtListener,
    stop: &AtomicBool,
    on_event: &mut dyn FnMut(SrtEvent<'_>),
) -> io::Result<()> {
    let mut io = Io { socket, on_event };
    let mut buffer = vec![0; MAX_DATAGRAM_BYTES];
    while !stop.load(Ordering::Relaxed) {
        let wait = listener.wake(Instant::now(), &mut io);
        socket.set_read_timeout(Some(wait))?;
        match socket.recv_from(&mut buffer) {
            Ok((length, from)) => {
                let datagram = buffer.get(..length).unwrap_or_default();
                listener.receive(Instant::now(), from, datagram, &mut io);
            }
            Err(error) if passes(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Nothing came, or the answer to an earlier datagram: a caller that is gone.
fn passes(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock
            | io::ErrorKind::TimedOut
            | io::ErrorKind::Interrupted
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
    )
}
