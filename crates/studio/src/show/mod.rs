//! A show: one file with all that makes one kind of live. Its cameras, values, lists, scenes, outputs,
//! events, and the cues they set off.
//!
//! Changing kind of live is changing show, never the engine. The schema for TypeScript is
//! `packages/domain/src/studio/`; both read `packages/domain/fixtures/show-*.json`.

mod camera;
mod cue;
mod event;
mod lookup_list;
mod output;
mod picture_rate;
mod references;
mod show_file;
mod value;

pub use camera::Camera;
pub use cue::{Change, Cue, CueSound, CueView};
pub use event::{Detail, EventKind};
pub use lookup_list::{Entry, List};
pub use output::{LARGEST_SIDE, Output, OutputScenes};
pub use picture_rate::{PictureRate, SAMPLES_PER_SECOND};
pub use show_file::{FORMAT_VERSION, LiveRules, Show};
pub use value::{MOST_NUMBER, Value, ValueKind, ValueSlot};

pub(crate) use output::{read_size, size_to_json};
