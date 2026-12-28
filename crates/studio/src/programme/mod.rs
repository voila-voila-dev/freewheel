//! What is on air, picture after picture.
//!
//! [`Studio`] is told when the camera's pictures arrive and what people ask for; it answers, at each
//! instant a picture is due, which one to make. During a live it never misses one: the platforms
//! see a stream without a hole, whatever happens to the box. It has no clock: time is given to it, in
//! microseconds of one that never goes back.

mod input;
mod moment;
mod saved_state;
mod settings;
mod studio;

pub use input::{INPUTS, InputId};
pub use moment::{Fade, Moment, SAMPLES_PER_PICTURE};
pub use saved_state::SavedState;
pub use settings::{PICTURES_PER_SECOND, Settings};
pub use studio::{OnAir, Studio, UnknownScene};

pub(crate) const MICROSECONDS_PER_SECOND: u64 = 1_000_000;
