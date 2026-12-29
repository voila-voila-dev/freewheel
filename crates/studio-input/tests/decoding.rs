//! Pictures and sounds out of streams, whole or damaged.

#![allow(clippy::unwrap_used)]

mod support;

use studio_input::decoding::{PictureReader, SoundReader};
use studio_input::mpeg_ts::{Timestamp, TsReader, Unit};
use support::Random;

const STREAMS: [(&str, &[u8], &str); 2] = [
    (
        "h264",
        include_bytes!("fixtures/h264.ts"),
        include_str!("fixtures/h264.pictures.txt"),
    ),
    (
        "h265",
        include_bytes!("fixtures/h265.ts"),
        include_str!("fixtures/h265.pictures.txt"),
    ),
];
const DATAGRAM_BYTES: usize = 7 * 188;
const PICTURE_US: i64 = 33_333;

/// ffmpeg's `framecrc`: Adler-32, from 0.
fn checksum(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (0_u32, 0_u32);
    for byte in bytes {
        low = (low + u32::from(*byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    high << 16 | low
}

fn checksums(text: &str) -> Vec<u32> {
    text.lines()
        .map(|line| u32::from_str_radix(line.trim_start_matches("0x"), 16).unwrap())
        .collect()
}

/// Gives each unit of `stream` with its time, from the first one's; the datagrams `is_lost` names
/// never arrive, and the reader is told.
fn read(stream: &[u8], is_lost: &dyn Fn(usize) -> bool, on_unit: &mut dyn FnMut(&Unit<'_>, i64)) {
    let mut first: Option<Timestamp> = None;
    let mut on_unit = |unit: Unit<'_>| {
        let time = unit.shown_at.unwrap();
        let first = *first.get_or_insert(time);
        on_unit(&unit, time.microseconds_since(first));
    };
    let mut reader = TsReader::new();
    for (index, datagram) in stream.chunks(DATAGRAM_BYTES).enumerate() {
        if is_lost(index) {
            reader.lost();
        } else {
            reader.receive(datagram, &mut on_unit);
        }
    }
    reader.finish(&mut on_unit);
}

/// The pictures given: when they are shown, and their checksums, in the order of time.
fn pictures(stream: &[u8], is_lost: &dyn Fn(usize) -> bool) -> Vec<(i64, u32)> {
    let mut reader = PictureReader::new();
    let mut pictures = Vec::new();
    read(stream, is_lost, &mut |unit, time| {
        if unit.kind.is_picture() {
            reader.read(unit, time, &mut |time, picture| {
                pictures.push((time, checksum(picture.bytes())));
            });
        }
    });
    reader.finish(&mut |time, picture| pictures.push((time, checksum(picture.bytes()))));
    pictures.sort_unstable();
    pictures
}

#[test]
fn every_picture_is_ffmpegs() {
    for (name, stream, expected) in STREAMS {
        let given = pictures(stream, &|_| false);
        let sums: Vec<u32> = given.iter().map(|(_, sum)| *sum).collect();
        assert_eq!(sums, checksums(expected), "{name}");
        for pair in given.windows(2) {
            let apart = pair[1].0 - pair[0].0;
            assert!((apart - PICTURE_US).abs() < 100, "{name}: {apart} us apart");
        }
    }
}

#[test]
fn after_a_loss_only_whole_pictures_at_their_own_time() {
    for (name, stream, _) in STREAMS {
        let all = pictures(stream, &|_| false);
        let datagrams = stream.len().div_ceil(DATAGRAM_BYTES);
        let mut fewest = all.len();
        for seed in 0..150 {
            let mut random = Random(seed);
            // After the tables and the first keyframe.
            let hole = 5 + random.below(datagrams - 6);
            let end = hole + 1 + random.below(3);
            let given = pictures(stream, &|index| (hole..end).contains(&index));
            for picture in &given {
                assert!(all.contains(picture), "{name}, seed {seed}: {picture:?}");
            }
            fewest = fewest.min(given.len());
        }
        // A keyframe every ten pictures: three datagrams spoil the pictures of three at most.
        assert!((3..all.len()).contains(&fewest), "{name}: {fewest}");
    }
}

#[test]
fn the_sound_is_the_tone_that_was_sent() {
    for (name, stream, _) in STREAMS {
        let mut reader = SoundReader::new();
        let mut heard: Vec<[f32; 2]> = Vec::new();
        let mut next_us = None;
        read(stream, &|_| false, &mut |unit, time| {
            if !unit.kind.is_picture() {
                reader.read(unit, time, &mut |sound| {
                    assert_eq!(sound.samples_per_second, 48_000);
                    let expected = next_us.unwrap_or(sound.time_us);
                    assert!((sound.time_us - expected).abs() < 100, "{name}");
                    let count = i64::try_from(sound.samples.len()).unwrap();
                    next_us = Some(sound.time_us + count * 1000 / 48);
                    heard.extend(sound.samples);
                });
            }
        });
        assert!((48_000..=51_000).contains(&heard.len()), "{}", heard.len());
        // 440 Hz crosses zero upwards 440 times a second.
        let middle: Vec<f32> = heard[10_000..34_000].iter().map(|pair| pair[0]).collect();
        let crossings = middle
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        assert!((219..=221).contains(&crossings), "{name}: {crossings}");
        assert!(
            heard
                .iter()
                .all(|[left, right]| left.to_bits() == right.to_bits())
        );
    }
}

#[test]
fn bytes_changed_in_silence_never_panic() {
    for (_, stream, _) in STREAMS {
        for seed in 0..60 {
            let mut random = Random(seed);
            let mut picture_reader = PictureReader::new();
            let mut sound_reader = SoundReader::new();
            read(stream, &|_| false, &mut |unit, time| {
                let mut bytes = unit.bytes.to_vec();
                match random.below(6) {
                    0 => bytes.truncate(random.below(unit.bytes.len())),
                    1 | 2 => {
                        for _ in 0..=random.below(16) {
                            let at = random.below(bytes.len());
                            bytes[at] = random.next().to_le_bytes()[0];
                        }
                    }
                    _ => {}
                }
                let unit = Unit {
                    bytes: &bytes,
                    ..*unit
                };
                if unit.kind.is_picture() {
                    picture_reader.read(&unit, time, &mut |_, _| {});
                } else {
                    sound_reader.read(&unit, time, &mut |sound| {
                        assert!(sound.samples.as_flattened().iter().all(|x| x.abs() <= 1.0));
                    });
                }
            });
        }
    }
}

#[test]
fn after_a_whole_picture_is_lost_nothing_until_a_keyframe() {
    for (name, stream, _) in STREAMS {
        let all = pictures(stream, &|_| false);
        for lost in 1..29 {
            let mut reader = PictureReader::new();
            let mut given = Vec::new();
            let mut number = 0;
            read(stream, &|_| false, &mut |unit, time| {
                if !unit.kind.is_picture() {
                    return;
                }
                number += 1;
                if number - 1 == lost {
                    return;
                }
                let unit = Unit {
                    after_loss: number - 2 == lost,
                    ..*unit
                };
                reader.read(&unit, time, &mut |time, picture| {
                    given.push((time, checksum(picture.bytes())));
                });
            });
            for picture in &given {
                assert!(all.contains(picture), "{name}, without {lost}: {picture:?}");
            }
        }
    }
}
