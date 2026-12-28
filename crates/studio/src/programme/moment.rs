//! One picture to make for each output, and its sound.

use super::Details;
use crate::Id;
use crate::scene::MediaFile;
use crate::show::PictureRate;

/// What to make for one instant of the live: for each output, one picture and the
/// [`samples_per_picture`](PictureRate::samples_per_picture) sound samples that go with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// Its number, from 0, one more each time: both the picture's time and the sound's follow.
    pub number: u64,
    /// For each camera of the show, in its order, the way in whose pictures and sound are the camera;
    /// `None` while there is none.
    pub cameras: Vec<Option<Id>>,
    /// For each output of the show, in its order, what it gets.
    pub outputs: Vec<OutputMoment>,
}

/// What one output gets.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputMoment {
    /// The scene on air.
    pub shown: Shown,
    /// The scene leaving, while a fade lasts.
    pub fade: Option<Fade>,
    /// The sound of the cue under way, over the scene's.
    pub sound: Option<PlayedSound>,
    /// Somebody muted this output.
    pub muted: bool,
}

/// A scene, as one output shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// The scene.
    pub scene: Id,
    /// What the event of its cue says, before the show's own values.
    pub details: Details,
    /// The number of the moment it came on air: its videos and its music start there.
    pub since: u64,
    /// The cue that shows it, by its number since the studio started.
    pub(super) cue: Option<u64>,
}

/// A fade under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Fade {
    /// The scene leaving.
    pub from: Shown,
    /// How far it is, from 1 to `steps` - 1.
    pub step: u64,
    /// Pictures the whole fade takes.
    pub steps: u64,
}

/// The sound of a cue, played once.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayedSound {
    /// The file.
    pub file: MediaFile,
    /// How loud, as [`Layer::volume`](crate::scene::Layer::volume).
    pub volume: f64,
    /// The number of the moment it starts at.
    pub since: u64,
}

impl Moment {
    /// The first sound sample of this instant.
    #[must_use]
    pub const fn first_sample(&self, rate: PictureRate) -> u64 {
        self.number * rate.samples_per_picture()
    }
}

/// What an output should show now.
#[derive(Debug, Clone)]
pub(super) struct Wanted {
    pub scene: Id,
    pub details: Details,
    pub cue: Option<u64>,
    pub sound: Option<PlayedSound>,
    /// It must come at once: a fade would show what it is there to hide.
    pub hides: bool,
}

impl Wanted {
    pub fn into_moment(self, number: u64, muted: bool) -> OutputMoment {
        OutputMoment {
            shown: Shown {
                scene: self.scene,
                details: self.details,
                since: number,
                cue: self.cue,
            },
            fade: None,
            sound: self.sound,
            muted,
        }
    }
}

impl OutputMoment {
    /// A scene alone, with the show's own values: a preview, a thumbnail.
    #[must_use]
    pub fn still(scene: Id) -> Self {
        Self {
            shown: Shown {
                scene,
                details: Details::default(),
                since: 0,
                cue: None,
            },
            fade: None,
            sound: None,
            muted: false,
        }
    }

    /// Goes on to moment `number`, with a fade of `steps` pictures if the scene changes.
    pub(super) fn follow(&mut self, wanted: Wanted, number: u64, steps: u64, muted: bool) {
        self.muted = muted;
        if wanted.scene != self.shown.scene || wanted.cue != self.shown.cue {
            let fades = steps > 1 && !wanted.hides;
            let before = core::mem::replace(self, wanted.into_moment(number, muted));
            self.fade = fades.then_some(Fade {
                from: before.shown,
                step: 1,
                steps,
            });
            return;
        }
        self.sound = wanted.sound;
        self.fade = self.fade.take().and_then(|fade| {
            let step = fade.step + 1;
            (step < fade.steps && !wanted.hides).then_some(Fade { step, ..fade })
        });
    }
}
