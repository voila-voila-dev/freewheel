//! What each output shows, picture after picture.
//!
//! [`Studio`] is told when the cameras' pictures arrive, what happens and what people ask for; it
//! answers, at each instant a picture is due, which one to make for each output. During a live it never
//! misses one: whoever watches sees a stream without a hole. It has no clock: time is given to it, in
//! microseconds of one that never goes back.
//!
//! On each output the first of these that wants something has it: *Private*, a person, a cue. What
//! happens to one output changes nothing on another.

mod camera_state;
mod command;
mod cue_queue;
mod details;
mod moment;
mod output_state;
mod refusal;
mod saved_state;
mod settings;
mod studio;
mod studio_people;

pub use command::Command;
pub use cue_queue::MOST_WAITING;
pub use details::Details;
pub use moment::{Fade, Moment, OutputMoment, PlayedSound, Shown};
pub use refusal::Refusal;
pub use saved_state::{SavedOutput, SavedState};
pub use settings::Settings;
pub use studio::{OnAir, Studio};
