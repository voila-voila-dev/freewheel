//! From bytes to pictures and sounds.

use super::packet::{PACKET_BYTES, SYNC_BYTE, TsPacket};
use super::section::Section;
use super::tables::{first_program, streams};
use super::unit_header::{HeaderRead, MAX_HEADER_BYTES, UnitHeader};
use super::{StreamKind, Unit};

/// A unit longer than this is dropped: about five times the largest keyframe at 50 Mbit/s.
pub const MAX_UNIT_BYTES: usize = 4 * 1024 * 1024;
/// The table of programs is always there.
const PROGRAMS_STREAM_ID: u16 = 0;

/// Reads a stream as it arrives, in pieces of any size. Never fails: what is damaged is marked or
/// left out, and it goes on with the next packet.
///
/// It gives the first stream of pictures and the first of sound. A unit whose header does not say
/// its length is given when the next one of its stream begins.
#[derive(Debug, Default)]
pub struct TsReader {
    /// The start of a packet whose end has not arrived.
    partial: Vec<u8>,
    programs: Table,
    /// Where the streams' table is, once known.
    streams_table_id: Option<u16>,
    streams: Table,
    pictures: Option<Stream>,
    sound: Option<Stream>,
}

impl TsReader {
    /// A reader that knows nothing of the stream yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next bytes; `on_unit` gets each picture and sound they complete.
    pub fn receive(&mut self, bytes: &[u8], on_unit: &mut dyn FnMut(Unit<'_>)) {
        let mut partial = std::mem::take(&mut self.partial);
        partial.extend_from_slice(bytes);
        let mut rest = partial.as_slice();
        while rest.len() >= PACKET_BYTES {
            // A packet starts here if the next one starts right after it, as far as we can see.
            let in_step = rest.first() == Some(&SYNC_BYTE)
                && rest.get(PACKET_BYTES).is_none_or(|next| *next == SYNC_BYTE);
            let Some((packet, after)) = rest.split_at_checked(PACKET_BYTES).filter(|_| in_step)
            else {
                rest = rest.get(1..).unwrap_or_default();
                continue;
            };
            if let Some(packet) = TsPacket::read(packet) {
                self.take(&packet, on_unit);
            }
            rest = after;
        }
        let consumed = partial.len() - rest.len();
        partial.drain(..consumed);
        self.partial = partial;
    }

    /// Bytes are missing before the next ones, says whoever carried them: the units being received
    /// are damaged. The packets' own counters miss a loss of 16 packets of a stream, or 32...
    pub fn lost(&mut self) {
        self.partial.clear();
        self.programs.section.abandon();
        self.streams.section.abandon();
        for stream in [&mut self.pictures, &mut self.sound].into_iter().flatten() {
            stream.lose();
        }
    }

    /// The stream ends: gives the units still waiting for the next one. Nothing can tell whether
    /// the very last picture is whole, if its header does not say its length.
    pub fn finish(&mut self, on_unit: &mut dyn FnMut(Unit<'_>)) {
        for stream in [&mut self.pictures, &mut self.sound].into_iter().flatten() {
            stream.give(on_unit);
        }
        *self = Self::default();
    }

    fn take(&mut self, packet: &TsPacket<'_>, on_unit: &mut dyn FnMut(Unit<'_>)) {
        if packet.stream_id == PROGRAMS_STREAM_ID {
            if let Some(id) = self.programs.receive(packet).and_then(first_program) {
                self.streams_table_id = Some(id);
            }
        } else if Some(packet.stream_id) == self.streams_table_id {
            if let Some(found) = self.streams.receive(packet).and_then(streams) {
                let (mut pictures, mut sound) = (None, None);
                for (id, kind) in found {
                    let slot = if kind.is_picture() {
                        &mut pictures
                    } else {
                        &mut sound
                    };
                    slot.get_or_insert((id, kind));
                }
                keep_or_replace(&mut self.pictures, pictures, on_unit);
                keep_or_replace(&mut self.sound, sound, on_unit);
            }
        } else if let Some(stream) = [&mut self.pictures, &mut self.sound]
            .into_iter()
            .flatten()
            .find(|stream| stream.id == packet.stream_id)
        {
            stream.receive(packet, on_unit);
        }
    }
}

/// The table comes again several times a second: a stream it names as before goes on untouched.
fn keep_or_replace(
    slot: &mut Option<Stream>,
    found: Option<(u16, StreamKind)>,
    on_unit: &mut dyn FnMut(Unit<'_>),
) {
    if slot.as_ref().map(|stream| (stream.id, stream.kind)) == found {
        return;
    }
    if let Some(stream) = slot {
        stream.give(on_unit);
    }
    *slot = found.map(|(id, kind)| Stream::new(id, kind));
}

/// What a packet's counter says of the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Continuity {
    Follows,
    /// The same counter: the format allows a packet to be sent twice.
    Repeated,
    /// Packets are missing.
    Broken,
}

fn continuity(last: &mut Option<u8>, packet: &TsPacket<'_>) -> Continuity {
    let before = last.replace(packet.counter);
    match before {
        Some(before) if packet.announces_jump || packet.counter == (before + 1) & 0x0F => {
            Continuity::Follows
        }
        Some(before) if packet.counter == before => Continuity::Repeated,
        Some(_) => Continuity::Broken,
        None => Continuity::Follows,
    }
}

/// A table and its counter.
#[derive(Debug, Default)]
struct Table {
    last_counter: Option<u8>,
    section: Section,
}

impl Table {
    fn receive(&mut self, packet: &TsPacket<'_>) -> Option<&[u8]> {
        if packet.payload.is_empty() {
            return None;
        }
        match continuity(&mut self.last_counter, packet) {
            Continuity::Repeated => return None,
            Continuity::Broken => self.section.abandon(),
            Continuity::Follows => {}
        }
        self.section.receive(packet.starts_unit, packet.payload)
    }
}

/// What is known of the unit being received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Receiving {
    Nothing,
    Whole,
    Damaged,
}

/// The pictures or the sound, one unit being received.
#[derive(Debug)]
struct Stream {
    id: u16,
    kind: StreamKind,
    last_counter: Option<u8>,
    /// The unit so far, header included.
    bytes: Vec<u8>,
    receiving: Receiving,
    /// Something was lost before the unit being received.
    after_loss: bool,
    /// Something was lost since that unit began.
    loss: bool,
}

impl Stream {
    const fn new(id: u16, kind: StreamKind) -> Self {
        Self {
            id,
            kind,
            last_counter: None,
            bytes: Vec::new(),
            receiving: Receiving::Nothing,
            after_loss: false,
            loss: false,
        }
    }

    fn lose(&mut self) {
        if self.receiving == Receiving::Whole {
            self.receiving = Receiving::Damaged;
        }
        self.loss = true;
    }

    fn receive(&mut self, packet: &TsPacket<'_>, on_unit: &mut dyn FnMut(Unit<'_>)) {
        if packet.payload.is_empty() {
            return;
        }
        match continuity(&mut self.last_counter, packet) {
            Continuity::Repeated if self.bytes.ends_with(packet.payload) => return,
            // The same counter on another packet: 15 are missing between the two.
            Continuity::Repeated | Continuity::Broken => self.lose(),
            Continuity::Follows => {}
        }
        if packet.starts_unit {
            // Whatever is missing is missing from the unit before: this one begins here.
            self.give(on_unit);
            self.bytes.clear();
            self.receiving = Receiving::Whole;
            self.after_loss = std::mem::take(&mut self.loss);
        }
        if self.receiving == Receiving::Nothing {
            return;
        }
        if self.bytes.len() + packet.payload.len() > MAX_UNIT_BYTES {
            self.loss = true;
            self.end_unit();
            return;
        }
        self.bytes.extend_from_slice(packet.payload);
        if let HeaderRead::Whole(header) = UnitHeader::read(&self.bytes)
            && header
                .total_bytes
                .is_some_and(|total| self.bytes.len() >= total)
        {
            self.give(on_unit);
        }
    }

    /// Gives the unit received so far, if it is one.
    fn give(&mut self, on_unit: &mut dyn FnMut(Unit<'_>)) {
        if self.receiving != Receiving::Nothing
            && let HeaderRead::Whole(header) = UnitHeader::read(&self.bytes)
        {
            debug_assert!(header.header_bytes <= MAX_HEADER_BYTES);
            let end = header.total_bytes.unwrap_or(self.bytes.len());
            let cut_short = end > self.bytes.len();
            let content = self
                .bytes
                .get(header.header_bytes..end.min(self.bytes.len()))
                .unwrap_or_default();
            if !content.is_empty() {
                on_unit(Unit {
                    kind: self.kind,
                    shown_at: header.shown_at,
                    decoded_at: header.decoded_at,
                    damaged: self.receiving == Receiving::Damaged || cut_short,
                    after_loss: self.after_loss,
                    bytes: content,
                });
            }
        }
        self.end_unit();
    }

    /// Its bytes stay until the next one begins, to know its last packet if it comes twice.
    fn end_unit(&mut self) {
        self.receiving = Receiving::Nothing;
    }
}
