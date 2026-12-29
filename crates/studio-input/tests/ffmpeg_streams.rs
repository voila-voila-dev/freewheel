//! Streams made by ffmpeg, read as ffprobe reads them.

#![allow(clippy::unwrap_used)]

use studio_input::mpeg_ts::{StreamKind, Timestamp, TsReader, Unit};

const H264: (&[u8], &str) = (
    include_bytes!("fixtures/h264.ts"),
    include_str!("fixtures/h264.packets.csv"),
);
const H265: (&[u8], &str) = (
    include_bytes!("fixtures/h265.ts"),
    include_str!("fixtures/h265.packets.csv"),
);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Read {
    kind: StreamKind,
    shown_at: Option<Timestamp>,
    decoded_at: Option<Timestamp>,
    damaged: bool,
    bytes: Vec<u8>,
}

impl From<Unit<'_>> for Read {
    fn from(unit: Unit<'_>) -> Self {
        Self {
            kind: unit.kind,
            shown_at: unit.shown_at,
            decoded_at: unit.decoded_at,
            damaged: unit.damaged,
            bytes: unit.bytes.to_vec(),
        }
    }
}

fn read(stream: &[u8], piece_bytes: usize) -> Vec<Read> {
    let mut reader = TsReader::new();
    let mut units = Vec::new();
    for piece in stream.chunks(piece_bytes) {
        reader.receive(piece, &mut |unit| units.push(Read::from(unit)));
    }
    reader.finish(&mut |unit| units.push(Read::from(unit)));
    units
}

/// ffprobe's lines for `kind`: shown at, decoded at, bytes.
fn expected(probe: &str, kind: &str) -> Vec<(Timestamp, Timestamp, usize)> {
    let time = |text: &str| {
        let ticks: i64 = text.parse().unwrap();
        // ffprobe may count on past the wrap, or below 0 before it.
        Timestamp::from_ticks(ticks.rem_euclid(1 << 33).unsigned_abs())
    };
    probe
        .lines()
        .map(|line| line.split(',').collect::<Vec<_>>())
        .filter(|fields| fields[0] == kind)
        .map(|fields| (time(fields[1]), time(fields[2]), fields[3].parse().unwrap()))
        .collect()
}

#[test]
fn every_picture_with_its_times_and_its_bytes() {
    for ((stream, probe), kind) in [(H264, StreamKind::H264), (H265, StreamKind::H265)] {
        let pictures: Vec<_> = read(stream, 1316)
            .into_iter()
            .filter(|unit| unit.kind == kind)
            .map(|unit| {
                assert!(!unit.damaged && unit.bytes.starts_with(&[0, 0, 0, 1]));
                (
                    unit.shown_at.unwrap(),
                    unit.decoded_at.unwrap(),
                    unit.bytes.len(),
                )
            })
            .collect();
        assert_eq!(pictures.len(), 30);
        assert_eq!(pictures, expected(probe, "video"), "{kind:?}");
    }
}

#[test]
fn all_the_sound() {
    for (stream, probe) in [H264, H265] {
        let expected = expected(probe, "audio");
        let sound: Vec<_> = read(stream, 1316)
            .into_iter()
            .filter(|unit| unit.kind == StreamKind::Aac)
            .collect();
        // A unit holds several frames; ffprobe gives them one by one.
        assert_eq!(sound[0].shown_at, Some(expected[0].0));
        for unit in &sound {
            assert!(!unit.damaged && unit.bytes[0] == 0xFF && unit.bytes[1] & 0xF0 == 0xF0);
            assert!(
                expected
                    .iter()
                    .any(|(shown_at, ..)| Some(*shown_at) == unit.shown_at)
            );
        }
        assert_eq!(
            sound.iter().map(|unit| unit.bytes.len()).sum::<usize>(),
            expected.iter().map(|(.., bytes)| bytes).sum::<usize>()
        );
    }
}

#[test]
fn the_same_whatever_the_size_of_the_pieces() {
    let whole = read(H265.0, H265.0.len());
    for piece_bytes in [1, 7, 187, 188, 189, 1000, 1316] {
        assert_eq!(read(H265.0, piece_bytes), whole, "{piece_bytes}");
    }
}

#[test]
fn times_go_on_across_the_wrap() {
    let pictures = expected(H264.1, "video");
    let (first, last) = (pictures[0].1, pictures[29].1);
    assert!(last.ticks() < first.ticks(), "the clock wraps in this one");
    assert_eq!(last.microseconds_since(first), 29 * 1_000_000 / 30);
    assert_eq!(first.microseconds_since(last), -29 * 1_000_000 / 30);
}
