//! The box's recordings, read where the camera writes them.

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use bonding_protocol::freewheel::RecordingId;

use crate::srtla::{IoFailure, SafeRecording};

use super::file_mark::FileMark;
use super::recording_identity::RecordingIdentities;
use super::recording_queue::{ListedRecording, QueuedRecording, RecordingQueue};
use super::status_file::StatusFile;
use super::upload_status::{Connection, UploadStage};

/// How often the directory is read again, and the new bytes of the recording going up made safe
/// on the box's disk.
pub const FOLDER_PERIOD: Duration = Duration::from_millis(500);
/// Recordings waiting to be read by the transport: it reads them all at every housekeeping.
const UPDATES_WAITING: usize = 4;

/// The recordings of a directory, which may not exist yet: every regular file in it, hidden ones
/// aside, found while running. A thread of its own lists them, gives each its id and makes its
/// bytes safe: the transport never waits for the disk.
#[derive(Debug)]
pub struct RecordingFolder {
    updates: Receiver<Option<OpenedRecording>>,
    news: Sender<News>,
    current: Option<OpenedRecording>,
}

/// What the transport tells the thread, mostly of the recording with this mark.
#[derive(Debug, Clone, Copy)]
enum News {
    Safe {
        mark: FileMark,
        bytes: u64,
        whole: bool,
    },
    NotTheServers(FileMark),
    Unreadable(FileMark),
    Connection(Connection, UploadStage),
}

/// The recording that goes up, open.
#[derive(Debug, Clone)]
struct OpenedRecording {
    mark: FileMark,
    file: Arc<File>,
    safe: SafeRecording,
}

impl RecordingFolder {
    /// Follows the recordings of `directory`, and writes where their upload stands to `status`
    /// every second, if there is one.
    ///
    /// # Errors
    /// The thread cannot start.
    pub fn start(directory: PathBuf, status: Option<PathBuf>) -> io::Result<Self> {
        let (update, updates) = sync_channel(UPDATES_WAITING);
        let (news, told) = channel();
        thread::Builder::new()
            .name("recordings".to_owned())
            .spawn(move || Follower::new(directory, status).run(&update, &told))?;
        Ok(Self {
            updates,
            news,
            current: None,
        })
    }

    /// The recording to send now, if any.
    pub fn current(&mut self) -> Option<SafeRecording> {
        if let Some(latest) = self.updates.try_iter().last() {
            self.current = latest;
        }
        self.current.as_ref().map(|current| current.safe)
    }

    /// `bytes` of the current recording are on the server's disk, which has it `whole` or not:
    /// then the next one comes.
    pub fn on_safe(&self, id: RecordingId, bytes: u64, whole: bool) {
        if let Some(current) = self.current.as_ref().filter(|opened| opened.safe.id == id) {
            let _ = self.news.send(News::Safe {
                mark: current.mark,
                bytes,
                whole,
            });
        }
    }

    /// How the box is connected, and what the upload does, for the status.
    pub fn on_connection(&self, connection: Connection, stage: UploadStage) {
        let _ = self.news.send(News::Connection(connection, stage));
    }

    /// The server knows another recording under the current one's id: it gets a new one.
    pub fn renew_id(&self) {
        if let Some(current) = &self.current {
            let _ = self.news.send(News::NotTheServers(current.mark));
        }
    }

    /// Fills `out` with the current recording's bytes from `offset`. A recording that cannot be
    /// read is left aside for a while.
    ///
    /// # Errors
    /// Nothing is open, or the bytes cannot be read.
    pub fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<(), IoFailure> {
        let current = self.current.as_ref().ok_or(IoFailure)?;
        if current.file.read_exact_at(out, offset).is_ok() {
            return Ok(());
        }
        let _ = self.news.send(News::Unreadable(current.mark));
        self.current = None;
        Err(IoFailure)
    }
}

/// The thread's side.
struct Follower {
    directory: PathBuf,
    identities: RecordingIdentities,
    queue: RecordingQueue,
    opened: Option<OpenedRecording>,
    status: StatusFile,
    started: Instant,
    directory_failure_reported: bool,
}

impl Follower {
    fn new(directory: PathBuf, status: Option<PathBuf>) -> Self {
        Self {
            identities: RecordingIdentities::new(&directory),
            directory,
            queue: RecordingQueue::default(),
            opened: None,
            status: StatusFile::new(status),
            started: Instant::now(),
            directory_failure_reported: false,
        }
    }

    /// Until the [`RecordingFolder`] is dropped.
    fn run(mut self, updates: &SyncSender<Option<OpenedRecording>>, news: &Receiver<News>) {
        let mut next_listing = Instant::now();
        loop {
            if Instant::now() >= next_listing {
                self.list();
                next_listing = Instant::now() + FOLDER_PERIOD;
            }
            if self.advance() && updates.send(self.opened.clone()).is_err() {
                return;
            }
            self.status
                .write_if_due(self.started.elapsed(), &self.queue);
            match news.recv_timeout(next_listing.saturating_duration_since(Instant::now())) {
                Ok(first) => {
                    self.hear(first);
                    for next in news.try_iter() {
                        self.hear(next);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Safe { mark, bytes, whole } => self.queue.on_safe(mark, bytes, whole),
            News::NotTheServers(mark) => self.queue.on_another_recording(mark),
            News::Connection(connection, stage) => {
                self.status.connection = connection;
                self.status.stage = stage;
            }
            News::Unreadable(mark) => {
                self.set_aside(mark, &io::ErrorKind::UnexpectedEof.into());
            }
        }
    }

    /// Reads the directory again.
    fn list(&mut self) {
        match list_recordings(&self.directory) {
            Ok(Listing { recordings, all }) => {
                self.directory_failure_reported = false;
                let changed = recordings.len() != self.queue.recordings().len()
                    || recordings
                        .iter()
                        .zip(self.queue.recordings())
                        .any(|(listed, queued)| listed.mark != queued.listed.mark);
                if changed && all {
                    self.identities
                        .keep_only(recordings.iter().map(|recording| recording.mark));
                }
                self.queue.update(recordings);
                // Each one gets its id now, not when its turn comes: the status names them all.
                for mark in self.queue.without_id() {
                    if let Ok(id) = self.identities.get(mark) {
                        self.queue.on_id(mark, id);
                    }
                }
            }
            // What is known stays: a disk that comes back is read again.
            Err(error) => {
                if !self.directory_failure_reported {
                    eprintln!("recordings: {}: {error}", self.directory.display());
                }
                self.directory_failure_reported = true;
            }
        }
    }

    /// Opens the recording to send, or makes its new bytes safe. Returns `true` if the transport
    /// must know.
    fn advance(&mut self) -> bool {
        loop {
            let Some((recording, finished)) = self.queue.current(self.started.elapsed()) else {
                return self.opened.take().is_some();
            };
            let mark = recording.listed.mark;
            match self.opened_as(recording, finished) {
                Ok(None) => return false,
                Ok(Some(opened)) => {
                    self.queue.on_opened(mark, opened.safe.id);
                    self.opened = Some(opened);
                    return true;
                }
                Err(error) => self.set_aside(mark, &error),
            }
        }
    }

    /// `recording`, open and safe on this disk as far as it goes; `None` if it already is.
    fn opened_as(
        &self,
        recording: &QueuedRecording,
        finished: bool,
    ) -> io::Result<Option<OpenedRecording>> {
        let ListedRecording { mark, bytes, .. } = recording.listed;
        let opened = self
            .opened
            .as_ref()
            .filter(|opened| opened.mark == mark && !recording.another);
        if let Some(opened) = opened {
            if opened.safe.finished == finished && opened.safe.bytes >= bytes {
                return Ok(None);
            }
            return safe_recording(mark, Arc::clone(&opened.file), opened.safe.id, finished)
                .map(Some);
        }
        let file = File::open(self.directory.join(&recording.listed.name))?;
        if FileMark::of(&file.metadata()?) != mark {
            // Another file took its name since the listing: the next one shows it.
            return Err(io::ErrorKind::NotFound.into());
        }
        let id = if recording.another {
            self.identities.renew(mark)?
        } else {
            self.identities.get(mark)?
        };
        let opened = safe_recording(mark, Arc::new(file), id, finished)?;
        eprintln!(
            "recording: {} goes up ({} bytes)",
            recording.listed.name.display(),
            opened.safe.bytes
        );
        Ok(Some(opened))
    }

    fn set_aside(&mut self, mark: FileMark, error: &io::Error) {
        if self
            .opened
            .as_ref()
            .is_some_and(|opened| opened.mark == mark)
        {
            self.opened = None;
        }
        if let Some(name) = self.queue.on_unreadable(mark, self.started.elapsed()) {
            eprintln!(
                "recording: {} cannot be read, left aside: {error}",
                name.display()
            );
        }
    }
}

/// The recordings of a directory, oldest first.
struct Listing {
    recordings: Vec<ListedRecording>,
    /// Every entry could be looked at.
    all: bool,
}

fn list_recordings(directory: &Path) -> io::Result<Listing> {
    let mut all = true;
    let mut dated = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            all = false;
            continue;
        };
        if metadata.is_file() {
            // Without a creation time, the last write: the one being recorded still comes last.
            let date = metadata
                .created()
                .or_else(|_| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let listed = ListedRecording {
                mark: FileMark::of(&metadata),
                name: name.clone(),
                bytes: metadata.len(),
            };
            dated.push((date, name, listed));
        }
    }
    dated.sort_by(|(date, name, _), (other_date, other_name, _)| {
        (date, name).cmp(&(other_date, other_name))
    });
    Ok(Listing {
        recordings: dated.into_iter().map(|(_, _, listed)| listed).collect(),
        all,
    })
}

/// `file` once all it holds now would survive a power cut.
fn safe_recording(
    mark: FileMark,
    file: Arc<File>,
    id: RecordingId,
    finished: bool,
) -> io::Result<OpenedRecording> {
    let bytes = file.metadata()?.len();
    file.sync_data()?;
    Ok(OpenedRecording {
        mark,
        file,
        safe: SafeRecording {
            id,
            bytes,
            finished,
        },
    })
}
