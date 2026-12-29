//! How a platform is doing.

use super::Problem;

/// How a platform is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinationStatus {
    /// Where things stand.
    pub state: SendingState,
    /// Bytes given to the network since the beginning.
    pub sent_bytes: u64,
    /// Pictures it did not get because it took them too slowly.
    pub lost_pictures: u64,
    /// Times the stream was cut after it had been accepted.
    pub interruptions: u32,
}

/// Where things stand with a platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendingState {
    /// Connecting.
    Connecting,
    /// The platform takes the stream; not a proof that viewers see it.
    Accepted,
    /// It failed, and will be tried again.
    Waiting(Problem),
    /// Ended, by us.
    Ended,
}
