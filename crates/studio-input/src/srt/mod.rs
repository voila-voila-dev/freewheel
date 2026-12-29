//! SRT, the protocol the box's stream arrives with: the listening side.
//!
//! The protocol itself is `srt-runtime`'s; who is listened to, and when, is ours.

mod caller;
mod clock;
mod door;
mod guard;
mod listener;
mod passphrase;
mod secret;
mod serve;
mod settings;
mod srt_event;

pub use listener::{SILENT_CALLER, SrtListener};
pub use passphrase::Passphrase;
pub use secret::Secret;
pub use serve::serve;
pub use settings::{SrtSettings, USUAL_LATENCY};
pub use srt_event::{SrtEvent, SrtOutput};
