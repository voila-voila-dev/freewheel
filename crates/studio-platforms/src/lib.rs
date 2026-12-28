//! Sends an output of freewheel studio to the platforms: FLV over RTMP or RTMPS, ours.
//!
//! [`Platforms`] gives each encoded picture and sound to every [`Destination`]. Each has its thread, its
//! queue and its connection: one that is slow, down or refuses never delays another, nor the
//! studio.

pub mod flv;
pub mod rtmp;
mod sending;

pub use sending::{
    Destination, DestinationStatus, PacketQueue, Platforms, Problem, SendingState, Target, Trust,
    retry_after,
};
