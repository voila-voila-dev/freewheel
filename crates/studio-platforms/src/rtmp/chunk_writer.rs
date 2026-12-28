//! Cuts messages into chunks.

use super::message::MessageKind;

/// The size of a chunk until a side says otherwise.
pub const FIRST_CHUNK_SIZE: usize = 128;
/// From here on, a time goes after the header, on 4 bytes: after 4 h 39 min of live.
const LONG_TIMESTAMP: u32 = 0x00ff_ffff;
/// First two bits of a chunk that goes on with the message before.
const CONTINUED: u8 = 0b1100_0000;

/// Cuts messages into chunks, each with its whole header: a few bytes more than the shortest way,
/// and nothing to remember.
#[derive(Debug, Clone)]
pub struct ChunkWriter {
    chunk_size: usize,
}

impl Default for ChunkWriter {
    fn default() -> Self {
        Self {
            chunk_size: FIRST_CHUNK_SIZE,
        }
    }
}

impl ChunkWriter {
    /// Writes the message that changes the size of our chunks, then uses it.
    pub fn change_chunk_size(&mut self, size: u32, out: &mut Vec<u8>) {
        self.write(MessageKind::ChunkSize, 0, 0, &size.to_be_bytes(), out);
        self.chunk_size = usize::try_from(size).unwrap_or(usize::MAX).max(1);
    }

    /// Writes one message at the end of `out`.
    pub fn write(
        &self,
        kind: MessageKind,
        timestamp_ms: u32,
        stream: u32,
        body: &[u8],
        out: &mut Vec<u8>,
    ) {
        let chunk_stream = kind.chunk_stream();
        let long = (timestamp_ms >= LONG_TIMESTAMP).then(|| timestamp_ms.to_be_bytes());
        let [_, time @ ..] = timestamp_ms.min(LONG_TIMESTAMP).to_be_bytes();
        // No message of ours reaches 16 MB.
        let [_, length @ ..] = u32::try_from(body.len()).unwrap_or(0).to_be_bytes();
        out.push(chunk_stream);
        out.extend_from_slice(&time);
        out.extend_from_slice(&length);
        out.push(kind.number());
        out.extend_from_slice(&stream.to_le_bytes());
        out.extend(long.iter().flatten());
        for (index, piece) in body.chunks(self.chunk_size).enumerate() {
            if index > 0 {
                out.push(CONTINUED | chunk_stream);
                out.extend(long.iter().flatten());
            }
            out.extend_from_slice(piece);
        }
    }
}
