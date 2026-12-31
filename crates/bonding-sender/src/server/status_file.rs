//! The file that says where the upload of the recordings stands.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use super::recording_queue::RecordingQueue;
use super::upload_rate::UploadRate;
use super::upload_status::{Connection, RecordingProgress, UploadStage, UploadStatus};

/// Where `freewheel-sender` writes the status, and `freewheel-upload-status` reads it: a path, best
/// in memory (`/run`), since it is written every second. Unset or empty: no status.
pub const UPLOAD_STATUS_VARIABLE: &str = "FREEWHEEL_UPLOAD_STATUS";
/// How often it is written.
pub const STATUS_PERIOD: Duration = Duration::from_secs(1);

/// Writes the status every [`STATUS_PERIOD`], replacing the file whole: a reader never sees half
/// of it.
#[derive(Debug)]
pub(crate) struct StatusFile {
    path: Option<PathBuf>,
    pub(crate) connection: Connection,
    pub(crate) stage: UploadStage,
    rate: UploadRate,
    next_write: Duration,
    failure_reported: bool,
}

impl StatusFile {
    /// Written to `path`, or nowhere.
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            connection: Connection::default(),
            stage: UploadStage::default(),
            rate: UploadRate::default(),
            next_write: Duration::ZERO,
            failure_reported: false,
        }
    }

    /// Writes how `queue` stands at `now`, if a period passed.
    pub(crate) fn write_if_due(&mut self, now: Duration, queue: &RecordingQueue) {
        let Some(path) = &self.path else {
            return;
        };
        if now < self.next_write {
            return;
        }
        self.next_write = now + STATUS_PERIOD;
        let status = UploadStatus {
            connection: self.connection,
            stage: stage(self.stage, queue),
            rate_bps: self.rate.sample(now, queue.arrived_bytes()),
            recordings: queue
                .recordings()
                .iter()
                .map(|recording| RecordingProgress {
                    id: recording.id,
                    name: recording.listed.name.to_string_lossy().into_owned(),
                    bytes: recording.listed.bytes,
                    safe_bytes: recording.safe_bytes,
                    safe: recording.safe(),
                    unreadable: recording.unreadable(),
                })
                .collect(),
        };
        let next = path.with_extension("next");
        let written: io::Result<()> =
            fs::write(&next, status.encode()).and_then(|()| fs::rename(&next, path));
        if let Err(error) = &written
            && !self.failure_reported
        {
            eprintln!("cannot write {}: {error}", path.display());
        }
        self.failure_reported = written.is_err();
    }
}

/// What the upload does: `transport` as the transport sees it, unless all is safe.
fn stage(transport: UploadStage, queue: &RecordingQueue) -> UploadStage {
    if queue.recordings().iter().all(super::QueuedRecording::safe) {
        UploadStage::AllSafe
    } else {
        transport
    }
}
