//! RTMP, the protocol platforms take streams with, on the publishing side. No I/O here: bytes in,
//! bytes out.

mod address;
mod amf_reader;
mod amf_writer;
mod chunk_reader;
mod chunk_writer;
mod handshake;
mod message;
mod publisher;
mod stream_key;

pub use address::{Address, InvalidAddress};
pub use amf_reader::{AmfReader, AmfValue};
pub use amf_writer::AmfWriter;
pub use chunk_reader::{ChunkReader, Malformed};
pub use chunk_writer::ChunkWriter;
pub use handshake::{HANDSHAKE_BYTES, RTMP_VERSION};
pub use message::{Message, MessageKind};
pub use publisher::{PublishError, Publisher};
pub use stream_key::StreamKey;
