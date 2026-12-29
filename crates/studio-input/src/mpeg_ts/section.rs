//! Puts a table back together from its packets.

use super::crc::crc32;

/// Table id, then a length of 12 bits.
const HEADER_BYTES: usize = 3;
/// The longest table allowed for what we read (ISO/IEC 13818-1, 2.4.4).
const MAX_BYTES: usize = 1024;

/// One table being received.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Section {
    bytes: Vec<u8>,
    receiving: bool,
}

impl Section {
    /// Forgets what was received: a packet is missing.
    pub(super) fn abandon(&mut self) {
        self.bytes.clear();
        self.receiving = false;
    }

    /// Takes a packet's content; gives the table once whole and right. Only the first table of a
    /// packet is read: senders put one per packet.
    pub(super) fn receive(&mut self, starts: bool, payload: &[u8]) -> Option<&[u8]> {
        let content = if starts {
            self.abandon();
            self.receiving = true;
            let skipped = usize::from(*payload.first()?);
            payload.get(1 + skipped..)?
        } else {
            payload
        };
        if !self.receiving {
            return None;
        }
        self.bytes.extend_from_slice(content);
        let [_, high, low, ..] = *self.bytes.as_slice() else {
            return None;
        };
        let length = HEADER_BYTES + usize::from(u16::from_be_bytes([high & 0x0F, low]));
        if length > MAX_BYTES {
            self.abandon();
            return None;
        }
        if self.bytes.len() < length {
            return None;
        }
        self.receiving = false;
        self.bytes.truncate(length);
        (crc32(&self.bytes) == 0).then_some(self.bytes.as_slice())
    }
}
