//! One packet of 188 bytes.

/// Length of every MPEG-TS packet.
pub const PACKET_BYTES: usize = 188;
/// First byte of every packet.
pub(super) const SYNC_BYTE: u8 = 0x47;
const HEADER_BYTES: usize = 4;

/// What a packet's header says, and what it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsPacket<'a> {
    /// Which stream or table it belongs to (its PID).
    pub stream_id: u16,
    /// A picture, a sound or a table begins in it.
    pub starts_unit: bool,
    /// Goes from 0 to 15 and round again, over the packets of one stream that carry something.
    pub counter: u8,
    /// The sender says the counter may jump here.
    pub announces_jump: bool,
    /// What it carries; empty when it only holds a clock or stuffing.
    pub payload: &'a [u8],
}

impl<'a> TsPacket<'a> {
    /// Reads one packet; `None` if it is not one, is marked damaged or is scrambled.
    #[must_use]
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let [sync, high, low, flags, rest @ ..] = bytes else {
            return None;
        };
        let damaged = high & 0x80 != 0;
        let scrambled = flags & 0xC0 != 0;
        if *sync != SYNC_BYTE || bytes.len() != PACKET_BYTES || damaged || scrambled {
            return None;
        }
        let (has_adaptation, has_payload) = (flags & 0x20 != 0, flags & 0x10 != 0);
        let (adaptation, payload) = if has_adaptation {
            let length = usize::from(*rest.first()?);
            (rest.get(1..=length)?, rest.get(1 + length..)?)
        } else {
            (&[][..], rest)
        };
        debug_assert!(payload.len() <= PACKET_BYTES - HEADER_BYTES);
        Some(Self {
            stream_id: u16::from(high & 0x1F) << 8 | u16::from(*low),
            starts_unit: high & 0x40 != 0,
            counter: flags & 0x0F,
            announces_jump: adaptation.first().is_some_and(|flags| flags & 0x80 != 0),
            payload: if has_payload { payload } else { &[] },
        })
    }
}
