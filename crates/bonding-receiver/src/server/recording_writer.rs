//! Keeps the recordings the boxes upload, on a thread of its own, so the disk never holds up the
//! live stream.

use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bonding_protocol::freewheel::MAX_RECORDING_CHUNK_LEN;

use crate::freewheel::{MAX_SESSIONS, RecordingSettings};
use crate::recording::{RecordingKey, RecordingStore, StoredRecording};
use crate::srtla::IoFailure;

use super::file_disk::FileDisk;

/// How often what was written is made safe: what a power cut can cost, sent again.
pub const SYNC_PERIOD: Duration = Duration::from_secs(1);
/// How often the copies the archive asked to leave are let go.
pub const LEAVING_PERIOD: Duration = Duration::from_secs(10);
/// Answers waiting for the receiver's thread at most: a box asks for one recording at a time.
const ANSWERS_WAITING: usize = 4 * MAX_SESSIONS;

/// What the receiver's thread asks of the writing one, copied out of the datagram it came in.
// A chunk is most of them: the queue's slots are sized for it, once.
#[allow(clippy::large_enum_variant)]
enum Request {
    Write {
        key: RecordingKey,
        offset: u64,
        len: usize,
        bytes: [u8; MAX_RECORDING_CHUNK_LEN],
    },
    Open {
        key: RecordingKey,
        ended_bytes: Option<u64>,
    },
}

/// A bounded queue of chunks and questions, and the thread that keeps the copies
/// ([`RecordingStore`] on files). The queue is allocated once: taking a chunk allocates nothing.
#[derive(Debug)]
pub struct RecordingWriter {
    requests: SyncSender<Request>,
    answers: Receiver<StoredRecording>,
    thread: JoinHandle<()>,
}

impl RecordingWriter {
    /// Creates `settings.directory` if needed and starts the writing thread, with room for
    /// `settings.writer_queue_chunks` chunks.
    ///
    /// # Errors
    /// The directory cannot be created, or the thread cannot start.
    pub fn start(settings: &RecordingSettings) -> io::Result<Self> {
        let store = RecordingStore::new(FileDisk::new(
            settings.directory.clone(),
            settings.reserve_bytes,
        )?);
        let (requests, received) = sync_channel(settings.writer_queue_chunks);
        let (answer, answers) = sync_channel(ANSWERS_WAITING);
        let thread = thread::Builder::new()
            .name("recording-writer".to_owned())
            .spawn(move || keep_until_closed(store, &received, &answer))?;
        Ok(Self {
            requests,
            answers,
            thread,
        })
    }

    /// Writes what is queued, makes it safe, then stops the thread.
    pub fn finish(self) {
        drop(self.requests);
        let _ = self.thread.join();
    }

    /// Queues `bytes` for `offset` in `key`'s copy; fails at once, without waiting, when the queue
    /// is full or the thread has stopped (the box sends the bytes again).
    ///
    /// # Errors
    /// The bytes were not queued.
    pub fn write(&self, key: RecordingKey, offset: u64, bytes: &[u8]) -> Result<(), IoFailure> {
        let len = bytes.len();
        let mut copied = [0; MAX_RECORDING_CHUNK_LEN];
        copied
            .get_mut(..len)
            .ok_or(IoFailure)?
            .copy_from_slice(bytes);
        self.queue(Request::Write {
            key,
            offset,
            len,
            bytes: copied,
        })
    }

    /// Asks where `key` stands, after everything queued before; the answer comes by
    /// [`next_answer`](Self::next_answer).
    ///
    /// # Errors
    /// Not asked: the queue is full or the thread has stopped (the box asks again).
    pub fn open(&self, key: RecordingKey, ended_bytes: Option<u64>) -> Result<(), IoFailure> {
        self.queue(Request::Open { key, ended_bytes })
    }

    /// An answer that is ready, if any.
    #[must_use]
    pub fn next_answer(&self) -> Option<StoredRecording> {
        self.answers.try_recv().ok()
    }

    fn queue(&self, request: Request) -> Result<(), IoFailure> {
        self.requests
            .try_send(request)
            .map_err(|error| match error {
                TrySendError::Full(_) | TrySendError::Disconnected(_) => IoFailure,
            })
    }
}

/// The writing thread, until the queue's sender is dropped.
fn keep_until_closed(
    mut store: RecordingStore<FileDisk>,
    requests: &Receiver<Request>,
    answers: &SyncSender<StoredRecording>,
) {
    let started = Instant::now();
    let now_us = || u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    let mut next_sync = Instant::now() + SYNC_PERIOD;
    let mut next_leaving = Instant::now();
    // A disk that fails fails for every chunk: one line per sync period says it.
    let mut write_error_reported = false;
    loop {
        let wait = next_sync.saturating_duration_since(Instant::now());
        let request = requests.recv_timeout(wait);
        let closed = matches!(request, Err(RecvTimeoutError::Disconnected));
        match request {
            Ok(Request::Write {
                key,
                offset,
                len,
                bytes,
            }) => {
                let bytes = bytes.get(..len).unwrap_or_default();
                if let Err(error) = store.write(now_us(), key, offset, bytes)
                    && !write_error_reported
                {
                    write_error_reported = true;
                    eprintln!("recording: cannot write {}: {error}", key.id);
                }
            }
            Ok(Request::Open { key, ended_bytes }) => {
                // Not taken: the box asks again.
                let _ = answers.try_send(store.open(now_us(), key, ended_bytes));
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
        if closed || Instant::now() >= next_sync {
            store.sync(now_us(), |key, error| {
                eprintln!("recording: cannot save {}: {error}", key.id);
            });
            write_error_reported = false;
            next_sync = Instant::now() + SYNC_PERIOD;
        }
        if Instant::now() >= next_leaving {
            store.remove_leaving(now_us(), |key, result| match result {
                Ok(true) => eprintln!("recording: {} moved to the archive", key.id),
                Ok(false) => eprintln!("recording: {} changed since it was archived", key.id),
                Err(error) => eprintln!("recording: cannot let {} go: {error}", key.id),
            });
            next_leaving = Instant::now() + LEAVING_PERIOD;
        }
        if closed {
            return;
        }
    }
}
