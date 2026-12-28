//! Makes what each output of freewheel studio gets: its picture ([`Compositor`]) and its sound
//! ([`Mixer`]), from what [`studio::programme`] decided. Nothing here knows the time nor the network.
//!
//! Once a scene is on air, making a picture or its sound allocates nothing.

mod media;
mod picture;
mod sound;

pub use media::{LONGEST_SOUND_SECONDS, Media, MediaError, Sound};
pub use picture::{Compositor, LivePictures, NotDrawnYet, Picture, RgbaImage};
pub use sound::{LiveSounds, Mixer, Sample};
