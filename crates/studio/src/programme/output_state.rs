//! What people and cues want of one output.

use super::cue_queue::CueQueue;
use super::moment::Wanted;
use super::{Details, SavedOutput};
use crate::Id;
use crate::show::{Output, OutputScenes, Show};

/// The state of one output.
#[derive(Debug, Clone)]
pub(super) struct OutputState {
    /// *Private* is on: nothing but a person takes it off.
    pub private: bool,
    /// The scene a person holds: cues wait.
    pub locked: bool,
    pub muted: bool,
    pub scenes: SceneChoice,
    pub cues: CueQueue,
}

/// Whose scenes an output shows.
#[derive(Debug, Clone)]
pub(super) enum SceneChoice {
    /// Its own.
    Own {
        /// The scene people want. What is shown can be another: a cue's, or the waiting scene.
        chosen: Id,
        first: Id,
        waiting: Id,
        private: Id,
    },
    /// Those of the output at this place.
    SameAs(usize),
}

impl OutputState {
    pub fn new(output: &Output, show: &Show) -> Self {
        let scenes = match &output.scenes {
            OutputScenes::Own {
                first,
                waiting,
                private,
            } => SceneChoice::Own {
                chosen: first.clone(),
                first: first.clone(),
                waiting: waiting.clone(),
                private: private.clone(),
            },
            OutputScenes::SameAs(other) => SceneChoice::SameAs(
                show.outputs()
                    .iter()
                    .position(|known| known.id == *other)
                    .unwrap_or_default(),
            ),
        };
        Self {
            private: false,
            locked: false,
            muted: false,
            scenes,
            cues: CueQueue::default(),
        }
    }

    /// The scene people chose; `None` for an output that shows another's.
    pub const fn chosen(&self) -> Option<&Id> {
        match &self.scenes {
            SceneChoice::Own { chosen, .. } => Some(chosen),
            SceneChoice::SameAs(_) => None,
        }
    }

    /// Takes back what people wanted. If their scene is gone, nobody knows what they would show now: it
    /// is *Private*.
    pub fn restore(&mut self, saved: &SavedOutput, show: &Show) {
        self.private = saved.private;
        self.locked = saved.locked;
        self.muted = saved.muted;
        if let (SceneChoice::Own { chosen, .. }, Some(scene)) = (&mut self.scenes, &saved.chosen) {
            if show.scene(scene).is_some() {
                *chosen = scene.clone();
            } else {
                self.private = true;
            }
        }
    }

    /// As at the start of a live, except that *Private* stays until somebody leaves it.
    pub fn start_new(&mut self) {
        self.locked = false;
        self.muted = false;
        self.cues.clear();
        if let SceneChoice::Own { chosen, first, .. } = &mut self.scenes {
            *chosen = first.clone();
        }
    }

    pub const fn is_held(&self) -> bool {
        self.private || self.locked
    }

    /// What it should show, when it has scenes of its own; `hidden` shows the private scene.
    pub fn wanted(&self, hidden: bool, has_cameras: impl Fn(&Id) -> bool) -> Option<Wanted> {
        let SceneChoice::Own {
            chosen,
            waiting,
            private,
            ..
        } = &self.scenes
        else {
            return None;
        };
        let plain = |scene: &Id| Wanted {
            scene: scene.clone(),
            details: Details::default(),
            cue: None,
            sound: None,
            hides: false,
        };
        if hidden {
            return Some(Wanted {
                hides: true,
                ..plain(private)
            });
        }
        let running = self.cues.running();
        let mut wanted = plain(chosen);
        if let Some((cue, scene)) = running.and_then(|cue| Some((cue, cue.scene.as_ref()?))) {
            wanted.scene = scene.clone();
            wanted.details = cue.details.clone();
            wanted.cue = Some(cue.number);
        }
        if !has_cameras(&wanted.scene) {
            wanted = plain(waiting);
        }
        // Whoever asks for the private scene by its name gets it as fast.
        wanted.hides = wanted.scene == *private;
        wanted.sound = running.and_then(|cue| cue.sound.clone());
        Some(wanted)
    }
}
