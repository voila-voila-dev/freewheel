//! One platform, fed by a thread of its own.

use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{DestinationStatus, PacketQueue, SendingState, Trust, retry_after, session};
use crate::flv::Packet;
use crate::rtmp::{Address, StreamKey};

/// The most a platform may be late before pictures are given up: a slow moment passes unseen, and
/// viewers never fall far behind.
const LONGEST_QUEUE_US: u64 = 4_000_000;
/// A connection that held this long was a good one: the next failure is a first one again.
const GOOD_CONNECTION: Duration = Duration::from_secs(30);

/// Where a stream goes, and how.
#[derive(Debug, Clone)]
pub struct Target {
    /// Where.
    pub address: Address,
    /// To which channel.
    pub key: StreamKey,
    /// Who may prove its name.
    pub trust: Trust,
    /// What the stream says of itself ([`crate::flv::stream_details`]).
    pub details: Vec<u8>,
}

/// One platform, kept fed by a thread of its own until it is dropped or [ended](Self::end).
#[derive(Debug)]
pub struct Destination {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// What the studio and the platform's thread both touch, each for an instant.
#[derive(Debug)]
pub struct Shared {
    inside: Mutex<Inside>,
    changed: Condvar,
}

#[derive(Debug)]
struct Inside {
    queue: PacketQueue,
    status: DestinationStatus,
    must_end: bool,
}

impl Shared {
    /// A thread that panicked leaves counters and a queue, all still usable.
    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn must_end(&self) -> bool {
        self.inside().must_end
    }

    pub fn update(&self, change: impl FnOnce(&mut DestinationStatus)) {
        change(&mut self.inside().status);
    }

    pub fn queue(&self) -> impl core::ops::DerefMut<Target = PacketQueue> {
        QueueGuard(self.inside())
    }

    /// Waits `longest`, less if it is time to end or, `for_packets`, if one comes.
    pub fn wait(&self, longest: Duration, for_packets: bool) {
        let nothing =
            |inside: &mut Inside| !(inside.must_end || for_packets && inside.queue.has_some());
        let guard = self.inside();
        drop(self.changed.wait_timeout_while(guard, longest, nothing));
    }
}

struct QueueGuard<'a>(MutexGuard<'a, Inside>);

impl core::ops::Deref for QueueGuard<'_> {
    type Target = PacketQueue;

    fn deref(&self) -> &PacketQueue {
        &self.0.queue
    }
}

impl core::ops::DerefMut for QueueGuard<'_> {
    fn deref_mut(&mut self) -> &mut PacketQueue {
        &mut self.0.queue
    }
}

impl Destination {
    /// Begins to connect.
    ///
    /// # Errors
    /// When the system refuses a thread.
    pub fn start(target: Target) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            inside: Mutex::new(Inside {
                queue: PacketQueue::new(LONGEST_QUEUE_US),
                status: DestinationStatus {
                    state: SendingState::Connecting,
                    sent_bytes: 0,
                    lost_pictures: 0,
                    interruptions: 0,
                },
                must_end: false,
            }),
            changed: Condvar::new(),
        });
        let thread = thread::Builder::new().name("platform".to_owned()).spawn({
            let shared = Arc::clone(&shared);
            move || keep_feeding(&target, &shared)
        })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Gives it a packet, at once whatever state it is in.
    pub fn give(&self, packet: &Arc<Packet>) {
        self.shared.inside().queue.push(packet);
        self.shared.changed.notify_one();
    }

    /// How it is doing.
    #[must_use]
    pub fn status(&self) -> DestinationStatus {
        let inside = self.shared.inside();
        DestinationStatus {
            lost_pictures: inside.queue.lost_pictures(),
            ..inside.status.clone()
        }
    }

    /// Tells the platform that the stream is over, and waits until it is done: a few seconds at most,
    /// unless the address is being looked for.
    pub fn end(mut self) {
        self.ask_to_end();
        if let Some(thread) = self.thread.take() {
            // A panic there ended the stream too.
            let _ = thread.join();
        }
    }

    pub(super) fn ask_to_end(&self) {
        self.shared.inside().must_end = true;
        self.shared.changed.notify_one();
    }
}

impl Drop for Destination {
    fn drop(&mut self) {
        self.ask_to_end();
    }
}

fn keep_feeding(target: &Target, shared: &Shared) {
    let mut failures = 0;
    while !shared.must_end() {
        shared.update(|status| status.state = SendingState::Connecting);
        let began = Instant::now();
        let Err(problem) = session::run(target, shared) else {
            break;
        };
        if began.elapsed() > GOOD_CONNECTION {
            failures = 0;
        }
        failures += 1;
        shared.update(|status| {
            if status.state == SendingState::Accepted {
                status.interruptions += 1;
            }
            status.state = SendingState::Waiting(problem);
        });
        shared.wait(retry_after(failures), false);
    }
    shared.update(|status| status.state = SendingState::Ended);
}
