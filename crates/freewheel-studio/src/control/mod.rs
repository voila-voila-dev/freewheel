//! How the studio is held from outside: a Unix socket, for the control room's server and for any program
//! of this machine (`docs/technical/protocol/studio-control.md`).
//!
//! Whoever is connected is told the show, then the state each time it changes, and can ask anything a
//! [`Command`](studio::programme::Command) says. Nothing here makes a picture wait: whoever does not listen is
//! cut, and may call again.

mod control_socket;
mod frame;
mod hub;
mod input_rates;
mod previews;
mod state_message;

pub use control_socket::{Asked, Control};
pub use frame::{Frame, LONGEST_REQUEST_BYTES, read_frame};
pub use input_rates::{InputRate, InputRates};
pub use previews::{PREVIEW_EVERY, Previews, Watched};
pub use state_message::{StateMessage, StateReport};
