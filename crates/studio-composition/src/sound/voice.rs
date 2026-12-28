//! One sound among those an output plays.

use studio::scene::MediaFile;

/// Where a sound comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The camera at this place in the show.
    Camera(usize),
    /// A file, played over and over, from the moment it came on air.
    Music(MediaFile, u64),
    /// A file played once, from the moment it was set off.
    Once(MediaFile, u64),
}

/// A sound, and how loud it is.
#[derive(Debug)]
pub struct Voice {
    pub origin: Origin,
    /// At the end of the moment before.
    pub before: f32,
    /// At the end of this one.
    pub wanted: f32,
}

impl Voice {
    /// The gain of each sample of a moment, the change done over the first `ramp` ones: a gain that
    /// jumps is heard as a click.
    #[allow(clippy::cast_precision_loss)] // under a second of samples
    pub fn gains(&self, ramp: usize) -> impl Iterator<Item = f32> + use<> {
        let (before, wanted) = (self.before, self.wanted);
        let step = (wanted - before) / ramp.max(1) as f32;
        (1usize..).map(move |index| {
            if index >= ramp {
                wanted
            } else {
                before + step * index as f32
            }
        })
    }
}
