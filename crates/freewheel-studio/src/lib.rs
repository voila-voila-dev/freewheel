//! freewheel studio, the program (`docs/technical/studio.md`): it joins the studio's crates into one
//! process, from the cameras' streams to the platforms.
//!
//! [`config`] says where everything is. [`engine::Engine`] makes the live, without a clock nor a
//! network of its own. [`on_air::OnAir`] feeds the platforms, [`state_file::StateFile`] keeps what must survive a
//! crash, and [`report::Report`] says what changes. [`control::Control`] is how people and programs hold it.

pub mod config;
pub mod control;
pub mod engine;
pub mod on_air;
pub mod report;
pub mod state_file;
