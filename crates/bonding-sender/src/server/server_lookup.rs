//! Finds the server's address, with no network yet, or once it moved.

use std::io;
use std::net::SocketAddrV4;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use super::arguments::ServerName;

/// A name that cannot be resolved is tried again after this, then twice as long each time.
pub const FIRST_RETRY: Duration = Duration::from_secs(1);
/// Longest wait between two tries.
pub const LONGEST_RETRY: Duration = Duration::from_secs(10);

/// Looks the server's name up on a thread of its own: a resolver without a network can hold its
/// caller for long.
#[derive(Debug)]
pub struct ServerLookup {
    found: Receiver<Vec<SocketAddrV4>>,
    requests: Sender<()>,
}

impl ServerLookup {
    /// Looks `server` up, until it is found.
    ///
    /// # Errors
    /// The thread cannot start.
    pub fn start(server: ServerName) -> io::Result<Self> {
        let (find, found) = channel();
        let (requests, requested) = channel();
        thread::Builder::new()
            .name("server-lookup".to_owned())
            .spawn(move || {
                loop {
                    if find.send(resolve_until_found(&server)).is_err() || requested.recv().is_err()
                    {
                        return;
                    }
                }
            })?;
        Ok(Self { found, requests })
    }

    /// Looks it up again: it may have moved.
    pub fn look_again(&self) {
        let _ = self.requests.send(());
    }

    /// Every address of the last lookup, if one ended since the last call.
    #[must_use]
    pub fn found(&self) -> Option<Vec<SocketAddrV4>> {
        self.found.try_iter().last()
    }

    /// Waits for the first address.
    #[must_use]
    pub fn wait(&self) -> Option<SocketAddrV4> {
        self.found.recv().ok()?.first().copied()
    }
}

/// Of the addresses `found`, the one to try after `current` gave no answer: the next one, back to
/// the first after the last. `None`: there is no other.
#[must_use]
pub fn next_address(current: SocketAddrV4, found: &[SocketAddrV4]) -> Option<SocketAddrV4> {
    let next = found
        .iter()
        .position(|address| *address == current)
        .map_or(0, |index| (index + 1) % found.len().max(1));
    found
        .get(next)
        .copied()
        .filter(|address| *address != current)
}

fn resolve_until_found(server: &ServerName) -> Vec<SocketAddrV4> {
    let mut retry = FIRST_RETRY;
    loop {
        let addresses = server.resolve();
        if !addresses.is_empty() {
            return addresses;
        }
        if retry == FIRST_RETRY {
            eprintln!("no address for {} yet, trying again", server.host);
        }
        thread::sleep(retry);
        retry = (retry * 2).min(LONGEST_RETRY);
    }
}
