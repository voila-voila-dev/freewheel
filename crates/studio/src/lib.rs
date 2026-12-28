//! freewheel studio (`docs/technical/studio.md`): a live studio without a screen, for any live. What is
//! particular to one is in its show file, never here.
//!
//! What is here is pure, without I/O nor clock (M2 steps 2 and 2b): [`scene`], what viewers can be
//! shown; [`show`], the file that says everything about one kind of live; [`programme`], what each output
//! gets at each instant, whatever happens to the cameras.

mod id;
pub mod json;
pub mod programme;
pub mod scene;
pub mod show;

pub use id::Id;
