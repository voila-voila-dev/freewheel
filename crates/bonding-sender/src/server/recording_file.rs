//! The recording to upload, read where the camera writes it.

use std::fs::{self, File, Metadata};
use std::io;
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::Duration;

use bonding_protocol::freewheel::RecordingId;

use crate::srtla::{IoFailure, SafeRecording};

use super::recording_identity::{new_recording_id, recording_id};

/// How often the recording's new bytes are made safe on the box's disk, then may go up.
pub const SAFE_LENGTH_PERIOD: Duration = Duration::from_millis(500);
/// Lengths waiting to be read by the transport: it reads them all at every housekeeping.
const LENGTHS_WAITING: usize = 4;

/// The recording file, which may not exist yet and may still be growing. A thread of its own
/// finds it, gives it its id and makes its bytes safe: the transport never waits for the disk.
#[derive(Debug)]
pub struct RecordingFile {
    updates: Receiver<OpenedRecording>,
    renewals: Sender<()>,
    current: Option<OpenedRecording>,
}

/// A recording as the thread last saw it.
#[derive(Debug, Clone)]
struct OpenedRecording {
    file: Arc<File>,
    safe: SafeRecording,
}

impl RecordingFile {
    /// Follows the recording at `path`, which may not exist yet.
    ///
    /// # Errors
    /// The thread cannot start.
    pub fn start(path: PathBuf) -> io::Result<Self> {
        let (update, updates) = sync_channel(LENGTHS_WAITING);
        let (renewals, renewed) = channel();
        thread::Builder::new()
            .name("recording-file".to_owned())
            .spawn(move || follow(&path, &update, &renewed))?;
        Ok(Self {
            updates,
            renewals,
            current: None,
        })
    }

    /// The recording and its safe length now; `None` while it does not exist.
    pub fn safe(&mut self) -> Option<SafeRecording> {
        if let Some(latest) = self.updates.try_iter().last() {
            self.current = Some(latest);
        }
        self.current.as_ref().map(|current| current.safe)
    }

    /// Asks for a new id: [`safe`](Self::safe) says it once it is kept.
    pub fn renew_id(&self) {
        let _ = self.renewals.send(());
    }

    /// Fills `out` with its bytes from `offset`.
    ///
    /// # Errors
    /// Not open yet, or shorter than asked.
    pub fn read_at(&self, offset: u64, out: &mut [u8]) -> Result<(), IoFailure> {
        self.current
            .as_ref()
            .ok_or(IoFailure)?
            .file
            .read_exact_at(out, offset)
            .map_err(|_| IoFailure)
    }
}

/// The thread, until the [`RecordingFile`] is dropped. A failure is said once, then tried again
/// every period.
fn follow(path: &Path, updates: &SyncSender<OpenedRecording>, renewals: &Receiver<()>) {
    let mut current: Option<OpenedRecording> = None;
    let mut renew = false;
    let mut failure_reported = false;
    loop {
        match advance(path, current.as_ref(), renew) {
            Ok(Some(next)) => {
                renew = false;
                failure_reported = false;
                current = Some(next.clone());
                if updates.send(next).is_err() {
                    return;
                }
            }
            Ok(None) => failure_reported = false,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                if !failure_reported {
                    eprintln!("recording: {}: {error}", path.display());
                }
                failure_reported = true;
            }
        }
        match renewals.recv_timeout(SAFE_LENGTH_PERIOD) {
            Ok(()) => renew = true,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Looks at the recording again: what is new of it, if anything. Its bytes are safe, and its id
/// kept, before it is returned.
fn advance(
    path: &Path,
    current: Option<&OpenedRecording>,
    renew: bool,
) -> io::Result<Option<OpenedRecording>> {
    let replaced = |known: &OpenedRecording, found: &Metadata| {
        known
            .file
            .metadata()
            .map(|metadata| (metadata.dev(), metadata.ino()) != (found.dev(), found.ino()))
    };
    let known = match (current, fs::metadata(path)) {
        (Some(known), Ok(found)) if replaced(known, &found)? => None,
        // Its name is gone, not its bytes: it is still open.
        (known, _) => known,
    };
    let Some(known) = known else {
        let file = File::open(path)?;
        let id = recording_id(path, &file.metadata()?)?;
        return safe_recording(Arc::new(file), id).map(Some);
    };
    let metadata = known.file.metadata()?;
    // Shorter than it was: emptied and written again, it is another recording.
    if renew || metadata.len() < known.safe.bytes {
        let id = new_recording_id(path, &metadata)?;
        return safe_recording(Arc::clone(&known.file), id).map(Some);
    }
    if metadata.len() == known.safe.bytes {
        return Ok(None);
    }
    safe_recording(Arc::clone(&known.file), known.safe.id).map(Some)
}

/// `file` once all it holds now would survive a power cut.
fn safe_recording(file: Arc<File>, id: RecordingId) -> io::Result<OpenedRecording> {
    let bytes = file.metadata()?.len();
    file.sync_data()?;
    Ok(OpenedRecording {
        file,
        safe: SafeRecording { id, bytes },
    })
}
