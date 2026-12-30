//! Makes the live, moment after moment: what the cameras play, what the studio decides, the pictures,
//! the sound, their encoding. It has neither clock, network nor disk: the time is given, and what it
//! makes goes to an [`EngineOutput`].

mod engine_error;
mod engine_output;
mod live_engine;
mod live_sources;
mod output_line;
mod way_in;

pub use engine_error::EngineError;
pub use engine_output::EngineOutput;
pub use live_engine::{Earlier, Engine, Prepared};
pub use way_in::WayIn;
