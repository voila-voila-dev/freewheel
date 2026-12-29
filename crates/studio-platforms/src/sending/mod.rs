//! Keeps each platform fed, whatever happens to it.

mod connection;
mod destination;
mod packet_queue;
mod platforms;
mod problem;
mod retry;
mod session;
mod status;
mod trust;

pub use destination::{Destination, Target};
pub use packet_queue::PacketQueue;
pub use platforms::Platforms;
pub use problem::Problem;
pub use retry::retry_after;
pub use status::{DestinationStatus, SendingState};
pub use trust::Trust;
