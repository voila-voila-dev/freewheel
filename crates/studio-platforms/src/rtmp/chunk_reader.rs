//! Puts chunks back into messages.

use core::fmt;

use super::chunk_writer::FIRST_CHUNK_SIZE;
use super::message::{Message, MessageKind};

/// Chunk streams a side may use at once: servers use five or so.
const MOST_CHUNK_STREAMS: usize = 32;
const LONG_TIMESTAMP: u32 = 0x00ff_ffff;

/// What came is not RTMP, or would take more memory than any server needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("what came is not RTMP")
    }
}

impl core::error::Error for Malformed {}

/// Puts chunks back into messages, whatever the pieces they come in.
#[derive(Debug)]
pub struct ChunkReader {
    largest_message: usize,
    chunk_size: usize,
    /// Received and not used yet.
    waiting: Vec<u8>,
    streams: Vec<ChunkStream>,
}

/// What the headers of a chunk stream leave out, being as before.
#[derive(Debug, Default)]
struct ChunkStream {
    id: u32,
    timestamp_ms: u32,
    /// Between two messages.
    step_ms: u32,
    /// The time field was too short: 4 more bytes come with each chunk.
    long_timestamp: bool,
    length: usize,
    kind: u8,
    message_stream: u32,
    body: Vec<u8>,
}

/// Reads fields from the start of what waits; `None` when it is not all there.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let taken = self.bytes.get(self.at..self.at.checked_add(length)?)?;
        self.at += length;
        Some(taken)
    }

    /// A number on `length` bytes, the highest first.
    fn number(&mut self, length: usize) -> Option<u32> {
        let bytes = self.take(length)?;
        Some(
            bytes
                .iter()
                .fold(0, |sum, byte| sum << 8 | u32::from(*byte)),
        )
    }
}

impl ChunkReader {
    /// Refuses messages longer than `largest_message` bytes.
    #[must_use]
    pub const fn new(largest_message: usize) -> Self {
        Self {
            largest_message,
            chunk_size: FIRST_CHUNK_SIZE,
            waiting: Vec::new(),
            streams: Vec::new(),
        }
    }

    /// Takes what was received; [`next_message`](Self::next_message) until `None` then gives what it holds.
    pub fn receive(&mut self, bytes: &[u8]) {
        self.waiting.extend_from_slice(bytes);
    }

    /// The next whole message. Those that say how chunks are cut are used here, and given too.
    ///
    /// # Errors
    /// [`Malformed`]: nothing more can be read.
    pub fn next_message(&mut self) -> Result<Option<Message>, Malformed> {
        let mut used = 0;
        let message = loop {
            match self.read_chunk(used)? {
                None => break None,
                Some((next, message)) => {
                    used = next;
                    if message.is_some() {
                        break message;
                    }
                }
            }
        };
        self.waiting.drain(..used);
        if let Some(message) = &message {
            self.obey(message)?;
        }
        Ok(message)
    }

    /// Reads the chunk at `from`: where the next one begins, and the message it ends if it ends one.
    /// `None`, and nothing changed, when it is not all there.
    fn read_chunk(&mut self, from: usize) -> Result<Option<(usize, Option<Message>)>, Malformed> {
        let mut cursor = Cursor {
            bytes: &self.waiting,
            at: from,
        };
        let Some((form, index)) = find_stream(&mut cursor, &mut self.streams)? else {
            return Ok(None);
        };
        let Some(stream) = self.streams.get_mut(index) else {
            return Err(Malformed);
        };
        let Some(header) = Header::read(&mut cursor, form, stream) else {
            return Ok(None);
        };
        if header.length > self.largest_message {
            return Err(Malformed);
        }
        // A new message while another is not whole: what was begun is lost.
        let already = if form == CONTINUED {
            stream.body.len()
        } else {
            0
        };
        let piece_length = self.chunk_size.min(header.length.saturating_sub(already));
        let Some(piece) = cursor.take(piece_length) else {
            return Ok(None);
        };
        if already == 0 {
            stream.body.clear();
            stream.begin(form, &header);
        }
        stream.body.extend_from_slice(piece);
        let message = (stream.body.len() >= stream.length).then(|| Message {
            kind: MessageKind::from_number(stream.kind),
            timestamp_ms: stream.timestamp_ms,
            stream: stream.message_stream,
            body: core::mem::take(&mut stream.body),
        });
        Ok(Some((cursor.at, message)))
    }

    fn obey(&mut self, message: &Message) -> Result<(), Malformed> {
        let number = || {
            let bytes = message.body.first_chunk().ok_or(Malformed)?;
            Ok(u32::from_be_bytes(*bytes))
        };
        match message.kind {
            MessageKind::ChunkSize => {
                self.chunk_size = usize::try_from(number()?).map_err(|_| Malformed)?;
                if self.chunk_size == 0 {
                    return Err(Malformed);
                }
            }
            MessageKind::Abort => {
                let id = number()?;
                if let Some(stream) = self.streams.iter_mut().find(|stream| stream.id == id) {
                    stream.body.clear();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The form of a header that says nothing: all as before, or the message goes on.
const CONTINUED: u8 = 3;

/// The form of the header, and the place of its chunk stream; `None` when it is not all there.
fn find_stream(
    cursor: &mut Cursor,
    streams: &mut Vec<ChunkStream>,
) -> Result<Option<(u8, usize)>, Malformed> {
    let Some(first) = cursor.number(1) else {
        return Ok(None);
    };
    let id = match first & 0x3f {
        // The number is on one or two more bytes, the lowest first, after the 64 short ones.
        0 => cursor.number(1).map(|number| 64 + number),
        1 => cursor
            .number(2)
            .map(|number| 64 + u32::from(u16::try_from(number).unwrap_or(0).swap_bytes())),
        id => Some(id),
    };
    let Some(id) = id else {
        return Ok(None);
    };
    let form = u8::try_from(first >> 6).unwrap_or(CONTINUED);
    if let Some(index) = streams.iter().position(|stream| stream.id == id) {
        return Ok(Some((form, index)));
    }
    // Nothing came before on this one: only a whole header can begin it.
    if form != 0 || streams.len() == MOST_CHUNK_STREAMS {
        return Err(Malformed);
    }
    streams.push(ChunkStream {
        id,
        ..ChunkStream::default()
    });
    Ok(Some((form, streams.len() - 1)))
}

/// What a chunk says, once filled with what came before.
struct Header {
    /// The time itself in a whole header, the step in the others.
    time: u32,
    long_timestamp: bool,
    length: usize,
    kind: u8,
    message_stream: u32,
}

impl Header {
    fn read(cursor: &mut Cursor, form: u8, before: &ChunkStream) -> Option<Self> {
        let mut header = Self {
            time: before.step_ms,
            long_timestamp: before.long_timestamp,
            length: before.length,
            kind: before.kind,
            message_stream: before.message_stream,
        };
        if form < CONTINUED {
            header.time = cursor.number(3)?;
            header.long_timestamp = header.time == LONG_TIMESTAMP;
        }
        if form < 2 {
            header.length = usize::try_from(cursor.number(3)?).ok()?;
            header.kind = u8::try_from(cursor.number(1)?).ok()?;
        }
        if form == 0 {
            header.message_stream = cursor.number(4)?.swap_bytes();
        }
        if header.long_timestamp {
            let time = cursor.number(4)?;
            if form < CONTINUED {
                header.time = time;
            }
        }
        Some(header)
    }
}

impl ChunkStream {
    /// A new message begins.
    fn begin(&mut self, form: u8, header: &Header) {
        if form == 0 {
            self.timestamp_ms = header.time;
            // A message without a header after this one would repeat the time as a step (5.3.1.2.4).
            self.step_ms = header.time;
        } else {
            self.step_ms = header.time;
            self.timestamp_ms = self.timestamp_ms.wrapping_add(self.step_ms);
        }
        self.long_timestamp = header.long_timestamp;
        self.length = header.length;
        self.kind = header.kind;
        self.message_stream = header.message_stream;
    }
}
