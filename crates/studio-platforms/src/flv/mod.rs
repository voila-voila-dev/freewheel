//! How RTMP carries H.264 and AAC: the bodies of the tags of an FLV file.

mod annex_b;
mod details;
mod packet;
mod picture_config;

pub use annex_b::nal_units;
pub use details::stream_details;
pub use packet::{Packet, PacketKind, PacketMaker};
pub(crate) use packet::{milliseconds, sound_description};
pub use picture_config::picture_config;
