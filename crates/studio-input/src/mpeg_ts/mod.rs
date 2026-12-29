//! MPEG-TS, the container of the box's stream (ISO/IEC 13818-1): ours.

mod crc;
mod packet;
mod reader;
mod section;
mod stream_kind;
mod tables;
mod timestamp;
mod unit;
mod unit_header;

pub use packet::{PACKET_BYTES, TsPacket};
pub use reader::{MAX_UNIT_BYTES, TsReader};
pub use stream_kind::StreamKind;
pub use timestamp::Timestamp;
pub use unit::Unit;
