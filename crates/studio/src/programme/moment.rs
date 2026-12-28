//! One picture to make, and its sound.

use super::{InputId, PICTURES_PER_SECOND};
use crate::scene::SceneId;

const SAMPLES_PER_SECOND: u64 = 48_000;
/// Sound samples that go with each picture, per channel, at 48 kHz.
pub const SAMPLES_PER_PICTURE: u64 = SAMPLES_PER_SECOND / PICTURES_PER_SECOND;

/// What to make for one picture of the live and the [`SAMPLES_PER_PICTURE`] sound samples with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// Its number, from 0, one more each time: both the picture's time and the sound's follow.
    pub number: u64,
    /// The scene on air.
    pub scene: SceneId,
    /// The scene leaving, while a fade lasts.
    pub fade: Option<Fade>,
    /// The way in whose pictures and sound are the camera; `None` while there is none.
    pub camera: Option<InputId>,
    /// Somebody muted the live.
    pub muted: bool,
}

/// A fade under way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fade {
    /// The scene leaving.
    pub from: SceneId,
    /// How far it is, from 1 to `steps` - 1.
    pub step: u32,
    /// Pictures the whole fade takes.
    pub steps: u32,
}

impl Moment {
    /// The first sound sample of this picture.
    #[must_use]
    pub const fn first_sample(&self) -> u64 {
        self.number * SAMPLES_PER_PICTURE
    }
}
