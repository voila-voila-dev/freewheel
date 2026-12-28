//! freewheel studio (`docs/technical/studio.md`): a live studio without a screen. This crate knows
//! nothing of the box, the server or the bike.
//!
//! What is here is pure, without I/O nor clock (M2 step 2): [`scene`], what viewers can be shown;
//! [`programme`], what is on air at each instant, whatever happens to the camera.

pub mod json;
pub mod programme;
pub mod scene;
