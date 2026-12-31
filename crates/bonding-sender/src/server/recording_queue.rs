//! Which recording of the box goes up now.

use std::ffi::{OsStr, OsString};
use std::time::Duration;

use bonding_protocol::freewheel::RecordingId;

use super::file_mark::FileMark;

/// A recording that could not be read is left aside this long, then tried again.
pub const ASIDE_FOR: Duration = Duration::from_secs(30);

/// A recording as the directory shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedRecording {
    /// Which file.
    pub mark: FileMark,
    /// Its name.
    pub name: OsString,
    /// Its length, in bytes.
    pub bytes: u64,
}

/// A recording of the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedRecording {
    /// What the directory shows of it.
    pub listed: ListedRecording,
    /// Its name for good, once it has one.
    pub id: Option<RecordingId>,
    /// Bytes known to be on the server's disk, from its start.
    pub safe_bytes: u64,
    /// The server said it has it whole, at the length of `safe_bytes`.
    pub whole: bool,
    /// The server said what it has of it, since the program started.
    answered: bool,
    /// Its file was written again, or the server knows another recording under its id: it needs a
    /// new one.
    pub another: bool,
    /// Left aside until then, in time since the program started.
    aside_until: Option<Duration>,
}

impl QueuedRecording {
    /// All of it is on the server's disk, as it stands now.
    #[must_use]
    pub const fn safe(&self) -> bool {
        self.whole && self.safe_bytes == self.listed.bytes
    }

    /// It could not be read last time.
    #[must_use]
    pub const fn unreadable(&self) -> bool {
        self.aside_until.is_some()
    }
}

/// The box's recordings, oldest first. One goes up at a time: the first not safe on the server.
/// The one being recorded is the newest, so it comes last and goes up as it grows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecordingQueue {
    recordings: Vec<QueuedRecording>,
    arrived_bytes: u64,
}

impl RecordingQueue {
    /// The directory now holds `listed`, oldest first. What is known of the files still there is
    /// kept; one that got shorter was written again, nothing is known of it.
    pub fn update(&mut self, listed: Vec<ListedRecording>) {
        let known = std::mem::take(&mut self.recordings);
        self.recordings = listed
            .into_iter()
            .map(|listed| {
                let known = known
                    .iter()
                    .find(|recording| recording.listed.mark == listed.mark);
                match known {
                    Some(recording) if recording.listed.bytes <= listed.bytes => QueuedRecording {
                        listed,
                        ..recording.clone()
                    },
                    shorter_or_new => QueuedRecording {
                        listed,
                        id: None,
                        safe_bytes: 0,
                        whole: false,
                        answered: false,
                        another: shorter_or_new.is_some(),
                        aside_until: None,
                    },
                }
            })
            .collect();
    }

    /// The recording to send at `now`, and whether it has finished growing (a newer one exists).
    #[must_use]
    pub fn current(&self, now: Duration) -> Option<(&QueuedRecording, bool)> {
        self.recordings
            .iter()
            .enumerate()
            .find(|(_, recording)| {
                !recording.safe() && recording.aside_until.is_none_or(|until| until <= now)
            })
            .map(|(index, recording)| (recording, index + 1 < self.recordings.len()))
    }

    /// `safe_bytes` of the recording are on the server's disk, which has it `whole` or not.
    pub fn on_safe(&mut self, mark: FileMark, safe_bytes: u64, whole: bool) {
        let Some(recording) = self.find(mark) else {
            return;
        };
        // The first answer says what an earlier run sent.
        let arrived = if recording.answered {
            safe_bytes.saturating_sub(recording.safe_bytes)
        } else {
            0
        };
        recording.answered = true;
        recording.safe_bytes = safe_bytes;
        recording.whole = whole;
        self.arrived_bytes += arrived;
    }

    /// The server knows another recording under this one's id: it needs a new one.
    pub fn on_another_recording(&mut self, mark: FileMark) {
        if let Some(recording) = self.find(mark) {
            recording.id = None;
            recording.safe_bytes = 0;
            recording.whole = false;
            recording.answered = false;
            recording.another = true;
        }
    }

    /// The files without an id yet, those that need a new one aside.
    #[must_use]
    pub fn without_id(&self) -> Vec<FileMark> {
        self.recordings
            .iter()
            .filter(|recording| recording.id.is_none() && !recording.another)
            .map(|recording| recording.listed.mark)
            .collect()
    }

    /// The recording's id is `id`.
    pub fn on_id(&mut self, mark: FileMark, id: RecordingId) {
        if let Some(recording) = self.find(mark) {
            recording.id = Some(id);
        }
    }

    /// The recording is open, under its own id.
    pub fn on_opened(&mut self, mark: FileMark, id: RecordingId) {
        if let Some(recording) = self.find(mark) {
            recording.id = Some(id);
            recording.aside_until = None;
            recording.another = false;
        }
    }

    /// The recording could not be read at `now`: the others go first. Returns its name the first
    /// time, which is worth a log line.
    pub fn on_unreadable(&mut self, mark: FileMark, now: Duration) -> Option<&OsStr> {
        let recording = self.find(mark)?;
        let aside = recording.aside_until.replace(now.saturating_add(ASIDE_FOR));
        aside.is_none().then_some(recording.listed.name.as_os_str())
    }

    /// Bytes that reached the server's disk since the program started.
    #[must_use]
    pub const fn arrived_bytes(&self) -> u64 {
        self.arrived_bytes
    }

    /// Every recording, oldest first.
    #[must_use]
    pub fn recordings(&self) -> &[QueuedRecording] {
        &self.recordings
    }

    fn find(&mut self, mark: FileMark) -> Option<&mut QueuedRecording> {
        self.recordings
            .iter_mut()
            .find(|recording| recording.listed.mark == mark)
    }
}
