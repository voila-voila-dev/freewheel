//! What a background data packet carries: padding, a chunk of a recording, or what the box and
//! the server say about a recording.

use super::background_decode_error::BackgroundDecodeError;
use super::encode_error::EncodeError;
use super::lengths::{
    MAX_DATA_PAYLOAD_LEN, MAX_RECORDING_CHUNK_LEN, MAX_SEALED_DATA_PAYLOAD_LEN,
    RECORDING_CHUNK_HEADER_LEN, RECORDING_OPEN_ENDED_LEN, RECORDING_OPEN_LEN,
    RECORDING_STATE_HEADER_LEN,
};
use super::read::{u16_at, u64_at};
use super::recording_chunk::RecordingChunk;
use super::recording_id::RecordingId;
use super::recording_open::RecordingOpen;
use super::recording_state::{ByteRanges, RecordingState};
use super::recording_status::RecordingStatus;

/// First byte of padding.
const PADDING_KIND: u8 = 0x00;
/// First byte of a recording chunk.
const CHUNK_KIND: u8 = 0x01;
/// First byte of a recording open.
const OPEN_KIND: u8 = 0x02;
/// First byte of a recording state.
const STATE_KIND: u8 = 0x03;
const KIND_LEN: usize = 1;
/// Where the fields after the recording's number start, in every payload about a recording.
const AFTER_NUMBER: usize = KIND_LEN + 2;
/// Where the fields after the recording's id start, in an open and a state.
const AFTER_ID: usize = AFTER_NUMBER + RecordingId::LEN;
const STATE_STATUS: usize = AFTER_ID + 8;
const STATE_CONTIGUOUS: usize = STATE_STATUS + 1;
const ZERO: u8 = 0;

/// The payload of a data packet of the background class
/// (`docs/technical/protocol/freewheel.md`, "Background payload").
///
/// Decoding then encoding gives back the same bytes, and anything the format does not define is
/// refused: an unknown kind, padding that is not all zero, a chunk without bytes, a length that
/// fits no layout, ranges out of order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundPayload<'a> {
    /// Capacity probing's filler: the kind byte, then `zeros` zero bytes. Nothing to keep.
    Padding {
        /// Zero bytes after the kind byte.
        zeros: usize,
    },
    /// Bytes of a recording (box to server).
    Chunk(RecordingChunk<'a>),
    /// The box opens a recording, or asks where it stands.
    Open(RecordingOpen),
    /// The server says what it has of a recording.
    State(RecordingState<'a>),
}

impl<'a> BackgroundPayload<'a> {
    /// Reads the payload of a background data packet.
    ///
    /// # Errors
    /// See [`BackgroundDecodeError`].
    pub fn decode(payload: &'a [u8]) -> Result<Self, BackgroundDecodeError> {
        let len = payload.len();
        if len > MAX_DATA_PAYLOAD_LEN {
            return Err(BackgroundDecodeError::TooLong { len });
        }
        let Some((&kind, rest)) = payload.split_first() else {
            return Err(BackgroundDecodeError::Empty);
        };
        match kind {
            PADDING_KIND => {
                if rest.iter().any(|byte| *byte != ZERO) {
                    return Err(BackgroundDecodeError::PaddingNotZero);
                }
                Ok(Self::Padding { zeros: rest.len() })
            }
            CHUNK_KIND => decode_chunk(payload).map(Self::Chunk),
            OPEN_KIND => decode_open(payload).map(Self::Open),
            STATE_KIND => decode_state(payload).map(Self::State),
            raw => Err(BackgroundDecodeError::UnknownKind { raw }),
        }
    }

    /// Length of its encoding, in bytes.
    #[must_use]
    pub const fn encoded_len(&self) -> usize {
        match self {
            Self::Padding { zeros } => KIND_LEN + *zeros,
            Self::Chunk(chunk) => RECORDING_CHUNK_HEADER_LEN + chunk.bytes.len(),
            Self::Open(open) => match open.ended_bytes {
                None => RECORDING_OPEN_LEN,
                Some(_) => RECORDING_OPEN_ENDED_LEN,
            },
            Self::State(state) => state.encoded_len(),
        }
    }

    /// Writes the payload at the start of `out` and returns its length.
    ///
    /// # Errors
    /// `out` too small, more than one data packet carries (sealed, for a state), or a chunk
    /// without bytes ([`EncodeError::EmptyChunk`]).
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        let len = self.encoded_len();
        let longest = match self {
            Self::State(_) => MAX_SEALED_DATA_PAYLOAD_LEN,
            Self::Padding { .. } | Self::Chunk(_) | Self::Open(_) => MAX_DATA_PAYLOAD_LEN,
        };
        if len > longest {
            return Err(EncodeError::TooLong { len });
        }
        if let Self::Chunk(chunk) = self
            && chunk.bytes.is_empty()
        {
            return Err(EncodeError::EmptyChunk);
        }
        let out = out
            .get_mut(..len)
            .ok_or(EncodeError::BufferTooSmall { needed: len })?;
        match self {
            Self::Padding { .. } => {
                let (kind, rest) = out.split_at_mut(KIND_LEN);
                kind.copy_from_slice(&[PADDING_KIND]);
                rest.fill(ZERO);
            }
            Self::Chunk(chunk) => {
                let rest = put(out, &[CHUNK_KIND]);
                let rest = put(rest, &chunk.number.to_be_bytes());
                let rest = put(rest, &chunk.offset.to_be_bytes());
                put(rest, chunk.bytes);
            }
            Self::Open(open) => {
                let rest = put(out, &[OPEN_KIND]);
                let rest = put(rest, &open.number.to_be_bytes());
                let rest = put(rest, open.id.bytes());
                if let Some(ended_bytes) = open.ended_bytes {
                    put(rest, &ended_bytes.to_be_bytes());
                }
            }
            Self::State(state) => {
                let rest = put(out, &[STATE_KIND]);
                let rest = put(rest, &state.number.to_be_bytes());
                let rest = put(rest, state.id.bytes());
                let rest = put(rest, &state.run_id.to_be_bytes());
                let rest = put(rest, &[state.status.raw()]);
                let rest = put(rest, &state.contiguous_bytes.to_be_bytes());
                put(rest, state.ranges.bytes());
            }
        }
        Ok(len)
    }
}

fn decode_chunk(payload: &[u8]) -> Result<RecordingChunk<'_>, BackgroundDecodeError> {
    let (Some(number), Some(offset), Some(bytes)) = (
        u16_at(payload, KIND_LEN),
        u64_at(payload, AFTER_NUMBER),
        payload.get(RECORDING_CHUNK_HEADER_LEN..),
    ) else {
        return Err(BackgroundDecodeError::ChunkTooShort { len: payload.len() });
    };
    if bytes.is_empty() {
        return Err(BackgroundDecodeError::EmptyChunk);
    }
    Ok(RecordingChunk {
        number,
        offset,
        bytes,
    })
}

fn decode_open(payload: &[u8]) -> Result<RecordingOpen, BackgroundDecodeError> {
    let len = payload.len();
    let wrong_length = BackgroundDecodeError::OpenWrongLength { len };
    if len != RECORDING_OPEN_LEN && len != RECORDING_OPEN_ENDED_LEN {
        return Err(wrong_length);
    }
    let (Some(number), Some(id)) = (u16_at(payload, KIND_LEN), id_at(payload)) else {
        return Err(wrong_length);
    };
    Ok(RecordingOpen {
        number,
        id,
        ended_bytes: u64_at(payload, AFTER_ID),
    })
}

fn decode_state(payload: &[u8]) -> Result<RecordingState<'_>, BackgroundDecodeError> {
    let len = payload.len();
    let wrong_length = BackgroundDecodeError::StateWrongLength { len };
    if len > MAX_SEALED_DATA_PAYLOAD_LEN {
        return Err(wrong_length);
    }
    let (Some(number), Some(id), Some(run_id), Some(&raw), Some(contiguous_bytes), Some(ranges)) = (
        u16_at(payload, KIND_LEN),
        id_at(payload),
        u64_at(payload, AFTER_ID),
        payload.get(STATE_STATUS),
        u64_at(payload, STATE_CONTIGUOUS),
        payload.get(RECORDING_STATE_HEADER_LEN..),
    ) else {
        return Err(wrong_length);
    };
    Ok(RecordingState {
        number,
        id,
        run_id,
        status: RecordingStatus::from_raw(raw)
            .ok_or(BackgroundDecodeError::UnknownStatus { raw })?,
        contiguous_bytes,
        ranges: ByteRanges::parse(ranges, contiguous_bytes)
            .ok_or(BackgroundDecodeError::BadRanges)?,
    })
}

fn id_at(payload: &[u8]) -> Option<RecordingId> {
    let bytes = payload.get(AFTER_NUMBER..AFTER_ID)?;
    Some(RecordingId::from_bytes(bytes.try_into().ok()?))
}

/// Copies `field` at the start of `out` and returns what follows. `out` is sized from
/// `encoded_len`: every field fits.
fn put<'b>(out: &'b mut [u8], field: &[u8]) -> &'b mut [u8] {
    let (slot, rest) = out.split_at_mut(field.len());
    slot.copy_from_slice(field);
    rest
}

// A full chunk fills a data packet exactly.
const _: () = assert!(RECORDING_CHUNK_HEADER_LEN + MAX_RECORDING_CHUNK_LEN == MAX_DATA_PAYLOAD_LEN);
// The layouts above end where the lengths say.
const _: () = assert!(RECORDING_OPEN_LEN == AFTER_ID);
const _: () = assert!(RECORDING_STATE_HEADER_LEN == STATE_CONTIGUOUS + 8);
