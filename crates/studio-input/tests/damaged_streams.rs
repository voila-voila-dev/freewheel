//! Whatever arrives, nothing panics, memory stays small, and a damaged picture says so.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use studio_input::mpeg_ts::{MAX_UNIT_BYTES, PACKET_BYTES, TsReader};

const STREAMS: [&[u8]; 2] = [
    include_bytes!("fixtures/h264.ts"),
    include_bytes!("fixtures/h265.ts"),
];
/// Seven packets, as in each SRT packet of the box.
const DATAGRAM_BYTES: usize = 7 * PACKET_BYTES;

/// Xorshift: the same numbers for the same seed.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit.max(1) as u64).unwrap()
    }
}

/// The content of every unit of a stream, and whether it is marked damaged.
fn units(pieces: &[&[u8]]) -> Vec<(bool, Vec<u8>)> {
    let mut reader = TsReader::new();
    let mut units = Vec::new();
    for piece in pieces {
        reader.receive(piece, &mut |unit| {
            units.push((unit.damaged, unit.bytes.to_vec()));
        });
    }
    reader.finish(&mut |unit| units.push((unit.damaged, unit.bytes.to_vec())));
    units
}

#[test]
fn lost_datagrams_never_pass_for_whole_units() {
    for stream in STREAMS {
        let sent: HashSet<Vec<u8>> = units(&[stream])
            .into_iter()
            .map(|(_, bytes)| bytes)
            .collect();
        for seed in 0..500 {
            let mut random = Random::new(seed);
            let mut reader = TsReader::new();
            let mut whole = 0;
            let mut check = |damaged: bool, bytes: &[u8]| {
                if !damaged {
                    assert!(
                        sent.contains(bytes),
                        "seed {seed}: not a unit that was sent"
                    );
                    whole += 1;
                }
            };
            for datagram in stream.chunks(DATAGRAM_BYTES) {
                if random.below(10) == 0 {
                    reader.lost();
                } else {
                    reader.receive(datagram, &mut |unit| check(unit.damaged, unit.bytes));
                }
            }
            reader.finish(&mut |unit| check(unit.damaged, unit.bytes));
            assert!(whole > 0, "seed {seed}: nothing left");
        }
    }
}

#[test]
fn a_loss_nobody_tells_is_seen_by_the_counters() {
    let stream = STREAMS[0];
    let sent: HashSet<Vec<u8>> = units(&[stream])
        .into_iter()
        .map(|(_, bytes)| bytes)
        .collect();
    let packets: Vec<&[u8]> = stream.chunks(PACKET_BYTES).collect();
    let id = |packet: &[u8]| (packet[1] & 0x1F, packet[2]);
    for at in 0..packets.len() {
        // Nothing follows the last packet of a stream: nobody can miss it.
        if packets[at + 1..]
            .iter()
            .all(|later| id(later) != id(packets[at]))
        {
            continue;
        }
        let mut left = packets.clone();
        left.remove(at);
        for (damaged, bytes) in units(&left) {
            assert!(
                damaged || sent.contains(&bytes),
                "packet {at} lost in silence"
            );
        }
    }
}

#[test]
fn a_packet_sent_twice_counts_once() {
    let stream = STREAMS[1];
    let twice: Vec<&[u8]> = stream
        .chunks(PACKET_BYTES)
        .flat_map(|packet| [packet, packet])
        .collect();
    assert_eq!(units(&twice), units(&[stream]));
}

#[test]
fn damaged_bytes_never_panic() {
    for seed in 0..4000 {
        let mut random = Random::new(seed);
        let mut bytes = STREAMS[random.below(2)].to_vec();
        for _ in 0..=random.below(200) {
            let at = random.below(bytes.len());
            match random.below(12) {
                0 => {
                    let end = (at + random.below(400)).min(bytes.len());
                    bytes.drain(at..end);
                }
                1 => bytes.insert(at, 0x47),
                _ => bytes[at] ^= 1 << random.below(8),
            }
        }
        let mut reader = TsReader::new();
        let mut given_bytes = 0;
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            let (piece, after) = rest.split_at((1 + random.below(3000)).min(rest.len()));
            reader.receive(piece, &mut |unit| given_bytes += unit.bytes.len());
            rest = after;
        }
        reader.finish(&mut |unit| given_bytes += unit.bytes.len());
        assert!(given_bytes <= bytes.len(), "seed {seed}");
    }
}

#[test]
fn bytes_without_meaning() {
    for seed in 0..2000 {
        let mut random = Random::new(seed);
        // Every packet well framed, so that what is inside gets read.
        let bytes: Vec<u8> = (0..PACKET_BYTES * 40)
            .map(|at| match at % PACKET_BYTES {
                0 => 0x47,
                1 => u8::try_from(random.below(2) * 0x40).unwrap(),
                2 => u8::try_from(random.below(3)).unwrap(),
                _ => u8::try_from(random.below(256)).unwrap(),
            })
            .collect();
        units(&[&bytes]);
    }
}

#[test]
fn goes_on_after_garbage_between_packets() {
    let stream = STREAMS[0];
    let (before, after) = stream.split_at(60 * PACKET_BYTES);
    let garbage = [0x47, 1, 2, 3, 0x47, 5].repeat(50);
    let whole = |units: Vec<(bool, Vec<u8>)>| units.iter().filter(|(damaged, _)| !damaged).count();
    let all = whole(units(&[stream]));
    assert!(whole(units(&[before, &garbage, after])) >= all - 3);
}

#[test]
fn a_unit_without_end_is_dropped() {
    let stream = STREAMS[0];
    let mut reader = TsReader::new();
    reader.receive(stream, &mut |_| {});
    // The last packet of pictures, again and again: the unit never ends.
    let mut packet = stream
        .chunks(PACKET_BYTES)
        .rfind(|packet| packet[1] == 0x01 && packet[2] == 0 && packet[3] & 0x30 == 0x10)
        .unwrap()
        .to_vec();
    let mut longest = 0;
    for _ in 0..2 * MAX_UNIT_BYTES / PACKET_BYTES {
        packet[3] = packet[3] & 0xF0 | (packet[3] + 1) & 0x0F;
        reader.receive(&packet, &mut |unit| longest = longest.max(unit.bytes.len()));
    }
    reader.finish(&mut |unit| longest = longest.max(unit.bytes.len()));
    assert!(longest <= MAX_UNIT_BYTES);
}

#[test]
fn whole_pictures_lost_are_told() {
    // Small pictures whose headers say their length: a datagram holds several of them.
    let stream: &[u8] = include_bytes!("fixtures/flash-h264.ts");
    let datagrams = stream.len().div_ceil(DATAGRAM_BYTES);
    let mut holes = 0;
    for lost in 1..datagrams {
        let mut reader = TsReader::new();
        let mut before = None;
        let mut check = |unit: studio_input::mpeg_ts::Unit<'_>| {
            if !unit.kind.is_picture() {
                return;
            }
            let time = unit.shown_at.unwrap();
            let apart_us = before
                .replace(time)
                .map_or(0, |before| time.microseconds_since(before));
            if apart_us > 40_000 {
                holes += 1;
                assert!(unit.after_loss, "datagram {lost}: {apart_us} us in silence");
            }
        };
        for (index, datagram) in stream.chunks(DATAGRAM_BYTES).enumerate() {
            if index == lost {
                reader.lost();
            } else {
                reader.receive(datagram, &mut check);
            }
        }
        reader.finish(&mut check);
    }
    assert!(holes > 5, "{holes}");
}
