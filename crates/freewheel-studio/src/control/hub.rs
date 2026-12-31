//! Everybody who listens.

use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::Frame;

/// Connections at once: the control room's server has one, a few programs may have theirs.
const MOST_LISTENERS: usize = 16;
/// Messages that wait for a listener, some seconds of them. One more, and it is cut.
const MOST_WAITING: usize = 64;
/// Whoever wants previews says so again within this long.
const WATCHED_FOR: Duration = Duration::from_secs(3);

/// Everybody who listens.
#[derive(Debug, Default)]
pub(super) struct Hub {
    listeners: Mutex<Vec<Listener>>,
    has_newcomer: AtomicBool,
    watched_at: Mutex<Option<Instant>>,
}

/// One of them. Forgotten, its connection ends: it knows it must call again.
#[derive(Debug)]
struct Listener {
    frames: SyncSender<Frame>,
    stream: UnixStream,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Hub {
    /// One more, who gets `hello` first; `None` when there are too many.
    pub fn join(
        &self,
        stream: &UnixStream,
        hello: Frame,
    ) -> io::Result<Option<(SyncSender<Frame>, Receiver<Frame>)>> {
        let mut listeners = lock(&self.listeners);
        if listeners.len() >= MOST_LISTENERS {
            return Ok(None);
        }
        let (sender, frames) = sync_channel(MOST_WAITING);
        // There is room: it is the first.
        let _ = sender.try_send(hello);
        listeners.push(Listener {
            frames: sender.clone(),
            stream: stream.try_clone()?,
        });
        self.has_newcomer.store(true, Ordering::Release);
        Ok(Some((sender, frames)))
    }

    /// Whether somebody joined since this was last asked.
    pub fn take_newcomer(&self) -> bool {
        self.has_newcomer.swap(false, Ordering::Acquire)
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.listeners).is_empty()
    }

    /// Tells everybody. Whoever left, or does not listen any more, is forgotten.
    pub fn tell(&self, frame: &Frame) {
        lock(&self.listeners).retain(|listener| listener.frames.try_send(frame.clone()).is_ok());
    }

    /// Somebody looks at the previews.
    pub fn watch(&self) {
        *lock(&self.watched_at) = Some(Instant::now());
    }

    pub fn is_watched(&self) -> bool {
        lock(&self.watched_at).is_some_and(|at| at.elapsed() < WATCHED_FOR)
    }
}

/// A thread that panicked leaves these as they were.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
