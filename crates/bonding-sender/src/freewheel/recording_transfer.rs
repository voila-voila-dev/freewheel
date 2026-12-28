//! What the box and the server tell each other about the recording being uploaded (M1b step 9).

use bonding_protocol::freewheel::{
    RecordingId, RecordingNumber, RecordingOpen, RecordingState, RecordingStatus,
};

use super::recording_settings::RecordingSettings;
use super::recording_upload::{ChunkToSend, RecordingUpload};
use crate::srtla::SafeRecording;

/// A question without an answer is asked again after this.
pub const ASK_RETRY_US: u64 = 500_000;
/// While the recording goes up, the box asks what is on the server's disk this often.
pub const ASK_PERIOD_US: u64 = 5_000_000;
/// A server that takes nothing (disk full, uploads off) is asked again this often.
pub const ASK_REFUSED_US: u64 = 30_000_000;
/// Bytes the server acknowledged and still not on its disk after this were lost there (a failed
/// write): they go again.
pub const UNSAFE_AFTER_US: u64 = 10_000_000;

/// The server's last answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Answer {
    run_id: u64,
    status: RecordingStatus,
    /// On its disk from the start, without a hole.
    safe_bytes: u64,
}

/// What an answer changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerOutcome {
    /// Nothing the box did not expect (or an answer about another recording).
    Nothing,
    /// The upload starts, or starts again, from what is on the server's disk.
    Resumed,
    /// The server has bytes the box does not: this is not the recording it knows. It needs a new
    /// id; until it has one, nothing is sent.
    NotThisRecording,
}

/// One recording on its way to the server's disk.
///
/// The server's disk is the only truth: the box asks what is there, sends the rest
/// ([`RecordingUpload`]), and asks again. Nothing is sent before the first answer. An ACK says a
/// chunk arrived and drives the sending; only an answer says bytes are safe. An answer from
/// another run of the server starts the upload again from what it says, as does one that keeps
/// missing bytes it had acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingTransfer {
    upload: RecordingUpload,
    id: Option<RecordingId>,
    /// The recording's short name in this session, never given to another.
    number: RecordingNumber,
    /// The server knows another recording under this id: waiting for a new one.
    rejected_id: Option<RecordingId>,
    answer: Option<Answer>,
    /// When the bytes on the server's disk last grew.
    safe_grew_at_us: u64,
    answered_at_us: u64,
    /// When to ask, if that does not wait for the last answer to grow old: something changed, or a
    /// question has no answer yet.
    ask_at_us: Option<u64>,
    /// Links are asked in turn: a question lost on one is asked on another.
    asked: usize,
}

impl RecordingTransfer {
    /// A transfer with no recording yet.
    #[must_use]
    pub fn new(settings: &RecordingSettings) -> Self {
        Self {
            upload: RecordingUpload::new(settings),
            id: None,
            number: 0,
            rejected_id: None,
            answer: None,
            safe_grew_at_us: 0,
            answered_at_us: 0,
            ask_at_us: None,
            asked: 0,
        }
    }

    /// The recording to send as it stands on the box; `None`: there is none now.
    pub fn on_recording(&mut self, now_us: u64, recording: Option<SafeRecording>) {
        let Some(recording) = recording else {
            self.forget();
            return;
        };
        if self.rejected_id == Some(recording.id) {
            return;
        }
        if self.id != Some(recording.id) {
            self.forget();
            self.id = Some(recording.id);
            self.rejected_id = None;
            self.ask_at_us = Some(now_us);
        }
        let ended = self.upload.ended();
        self.upload
            .on_recording_bytes(now_us, recording.bytes, recording.finished);
        if self.upload.ended() != ended {
            // The server marks a recording whole once it knows it ended.
            self.ask_at_us = Some(now_us);
        }
    }

    /// Nothing to send any more; the next recording takes the next number.
    fn forget(&mut self) {
        if self.id.take().is_some() {
            self.number = self.number.wrapping_add(1);
            self.answer = None;
            self.upload.forget_recording();
        }
    }

    /// The recording being sent.
    #[must_use]
    pub const fn id(&self) -> Option<RecordingId> {
        self.id
    }

    /// A link (re)opened: the server may have restarted, it is asked at once.
    pub const fn on_connected(&mut self, now_us: u64) {
        self.ask_at_us = Some(now_us);
    }

    /// The question to ask at `now_us`, if one is due, and how many were asked before.
    #[must_use]
    pub fn question(&self, now_us: u64) -> Option<(RecordingOpen, usize)> {
        let id = self
            .id
            .filter(|_| self.ask_due_us().is_some_and(|due_us| now_us >= due_us))?;
        Some((
            RecordingOpen {
                number: self.number,
                id,
                ended_bytes: self.upload.ended().then(|| self.upload.recording_bytes()),
            },
            self.asked,
        ))
    }

    /// The question left.
    pub const fn on_asked(&mut self, now_us: u64) {
        self.asked = self.asked.wrapping_add(1);
        self.ask_at_us = Some(now_us.saturating_add(ASK_RETRY_US));
    }

    /// The server's answer.
    pub fn on_answer(&mut self, now_us: u64, state: &RecordingState<'_>) -> AnswerOutcome {
        if self.id != Some(state.id) || self.number != state.number {
            return AnswerOutcome::Nothing;
        }
        let held_end = state
            .ranges
            .iter()
            .map(|range| range.end)
            .fold(state.contiguous_bytes, u64::max);
        if held_end > self.upload.recording_bytes() {
            self.rejected_id = self.id;
            self.forget();
            return AnswerOutcome::NotThisRecording;
        }
        let previous = self.answer.replace(Answer {
            run_id: state.run_id,
            status: state.status,
            safe_bytes: state.contiguous_bytes,
        });
        let same_run = previous.is_some_and(|previous| previous.run_id == state.run_id);
        let grew = previous.is_none_or(|previous| state.contiguous_bytes > previous.safe_bytes);
        let caught_up = self.upload.contiguous_bytes() <= state.contiguous_bytes;
        if !same_run || grew || caught_up {
            self.safe_grew_at_us = now_us;
        }
        self.ask_at_us = None;
        self.answered_at_us = now_us;
        let lost_there = now_us.saturating_sub(self.safe_grew_at_us) >= UNSAFE_AFTER_US;
        if same_run && !lost_there {
            return AnswerOutcome::Nothing;
        }
        self.safe_grew_at_us = now_us;
        self.upload
            .resume_from(state.contiguous_bytes, state.ranges.iter());
        AnswerOutcome::Resumed
    }

    /// The next bytes to send, if any: none before the server has answered, nor while it takes
    /// nothing.
    pub fn next_chunk(&mut self) -> Option<ChunkToSend> {
        if self.accepted() {
            self.upload.next_chunk()
        } else {
            None
        }
    }

    /// The recording's short name in this session.
    #[must_use]
    pub const fn number(&self) -> RecordingNumber {
        self.number
    }

    /// What was sent and acknowledged.
    #[must_use]
    pub const fn upload(&self) -> &RecordingUpload {
        &self.upload
    }

    /// What was sent and acknowledged, to be told of what happens to it.
    pub const fn upload_mut(&mut self) -> &mut RecordingUpload {
        &mut self.upload
    }

    /// Bytes known to be on the server's disk, from the recording's start.
    #[must_use]
    pub fn safe_bytes(&self) -> u64 {
        self.answer.map_or(0, |answer| answer.safe_bytes)
    }

    /// The server's last word on whether it takes the recording; `None` before its first.
    #[must_use]
    pub fn status(&self) -> Option<RecordingStatus> {
        self.answer.map(|answer| answer.status)
    }

    /// The recording has ended and all of it is on the server's disk.
    #[must_use]
    pub fn safe(&self) -> bool {
        self.upload.ended()
            && self.answer.is_some_and(|answer| {
                answer.status == RecordingStatus::Complete
                    && answer.safe_bytes == self.upload.recording_bytes()
            })
    }

    /// There is something to send now: the links' spare room stays filled, which measures them as
    /// a probe run would.
    #[must_use]
    pub fn has_backlog(&self) -> bool {
        self.accepted() && self.upload.has_backlog()
    }

    /// The server takes the recording.
    fn accepted(&self) -> bool {
        matches!(
            self.status(),
            Some(RecordingStatus::Partial | RecordingStatus::Complete)
        )
    }

    /// When the next question is due; `None` once all of it is safe (a link that reopens or a
    /// recording that grows asks again).
    fn ask_due_us(&self) -> Option<u64> {
        if self.ask_at_us.is_some() {
            return self.ask_at_us;
        }
        if self.safe() {
            return None;
        }
        let period_us = if !self.accepted() {
            ASK_REFUSED_US
        } else if self.upload.all_acknowledged() {
            // Everything arrived: only the server's disk is waited for.
            ASK_RETRY_US
        } else {
            ASK_PERIOD_US
        };
        Some(self.answered_at_us.saturating_add(period_us))
    }
}
