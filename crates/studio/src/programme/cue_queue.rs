//! The cues of one output: one under way, the others waiting for their turn.

use super::{Details, PlayedSound};
use crate::Id;
use crate::scene::MediaFile;

/// Cues that can wait on one output; one more takes the place of the one that would go last.
pub const MOST_WAITING: usize = 32;

/// What a cue does on this output, everything looked up already.
#[derive(Debug, Clone)]
pub(super) struct AskedCue {
    /// Its number since the studio started: the lower, the older.
    pub number: u64,
    pub priority: u32,
    pub asked_us: u64,
    pub lasts_us: u64,
    pub too_late_us: u64,
    pub scene: Option<Id>,
    pub sound: Option<(MediaFile, f64)>,
    pub details: Details,
}

/// The cue under way.
#[derive(Debug, Clone)]
pub(super) struct RunningCue {
    pub number: u64,
    pub scene: Option<Id>,
    pub sound: Option<PlayedSound>,
    pub details: Details,
    until_us: u64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct CueQueue {
    running: Option<RunningCue>,
    waiting: Vec<AskedCue>,
}

impl CueQueue {
    pub const fn running(&self) -> Option<&RunningCue> {
        self.running.as_ref()
    }

    pub fn ask(&mut self, cue: AskedCue) {
        self.waiting.push(cue);
        if self.waiting.len() > MOST_WAITING {
            let last = (0..self.waiting.len()).max_by_key(|index| self.turn(*index));
            if let Some(last) = last {
                self.waiting.remove(last);
            }
        }
    }

    /// Ends the cue under way. Those that wait keep waiting.
    pub fn end(&mut self) {
        self.running = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Goes on to moment `number`, due at `due_us`. While `held`, a person has the output: none starts.
    pub fn follow(&mut self, due_us: u64, number: u64, held: bool) {
        if self
            .running
            .as_ref()
            .is_some_and(|cue| cue.until_us <= due_us)
        {
            self.running = None;
        }
        self.waiting
            .retain(|cue| due_us.saturating_sub(cue.asked_us) <= cue.too_late_us);
        if held || self.running.is_some() {
            return;
        }
        let Some(next) = (0..self.waiting.len()).min_by_key(|index| self.turn(*index)) else {
            return;
        };
        let cue = self.waiting.remove(next);
        self.running = Some(RunningCue {
            number: cue.number,
            scene: cue.scene,
            sound: cue.sound.map(|(file, volume)| PlayedSound {
                file,
                volume,
                since: number,
            }),
            details: cue.details,
            until_us: due_us.saturating_add(cue.lasts_us),
        });
    }

    /// The most important first, then the oldest.
    fn turn(&self, index: usize) -> Option<(core::cmp::Reverse<u32>, u64)> {
        self.waiting
            .get(index)
            .map(|cue| (core::cmp::Reverse(cue.priority), cue.number))
    }
}
