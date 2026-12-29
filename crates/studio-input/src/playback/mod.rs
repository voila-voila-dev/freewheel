//! When the pictures and the sounds of a camera are played.
//!
//! The camera's clock is not the studio's: it starts anywhere, starts again when the box does, and
//! runs a little faster or slower. One clock, [`media_clock`], follows it for the pictures and the
//! sound together: whatever happens to it happens to both, which keeps them together.

mod interpolator;
mod media_clock;
mod picture_queue;
mod player;
mod sound_queue;

pub use player::{Played, Player};
