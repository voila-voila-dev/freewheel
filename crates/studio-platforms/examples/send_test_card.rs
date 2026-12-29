//! Sends a test card in real time, for `labs/platforms/run.sh`:
//! `send_test_card <seconds> [--jump-s <seconds>] [--certificate <DER file>]`.
//!
//! Each line of its standard input is a platform: its address, a space, its key. The picture turns white for a tenth
//! of a second, with a beep, every second: both must be seen and heard together. With `--jump-s`, the time leaps
//! by that much after 2 s, as if the live had been going on. Says on its standard output what
//! becomes of each platform.

use std::error::Error;
use std::io::{BufRead, stdin};
use std::time::{Duration, Instant};

use studio_encoding::{Encoded, EncodedKind, EncodingSettings, OutputEncoder, SAMPLES_PER_SECOND};
use studio_platforms::flv::stream_details;
use studio_platforms::rtmp::StreamKey;
use studio_platforms::{Destination, Platforms, SendingState, Target, Trust};

const SETTINGS: EncodingSettings = EncodingSettings {
    width: 1280,
    height: 720,
    pictures_per_second: 30,
    picture_bps: 3_000_000,
    sound_bps: EncodingSettings::SOUND_BPS,
};
const RATE: usize = SETTINGS.pictures_per_second as usize;
const SAMPLES: usize = SAMPLES_PER_SECOND as usize / RATE;
/// Pictures of a flash and of its beep.
const FLASH: usize = 3;
const WHITE: u8 = 235;
const JUMP_AFTER_US: u64 = 2_000_000;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let seconds: usize = arguments.next().ok_or("how many seconds?")?.parse()?;
    let mut jump_us = 0;
    let mut trust = Trust::public()?;
    while let Some(name) = arguments.next() {
        let value = arguments.next().ok_or("an option without its value")?;
        match name.as_str() {
            "--jump-s" => jump_us = value.parse::<u64>()? * 1_000_000,
            "--certificate" => trust = Trust::only(std::fs::read(value)?)?,
            _ => return Err(format!("unknown option {name}").into()),
        }
    }
    let mut platforms = Platforms::default();
    for line in stdin().lock().lines() {
        let line = line?;
        let (address, key) = line
            .split_once(' ')
            .ok_or("a line is an address and a key")?;
        platforms.add(Destination::start(Target {
            address: address.parse()?,
            key: StreamKey::new(key).ok_or("not a key")?,
            trust: trust.clone(),
            details: stream_details(&SETTINGS),
        })?);
    }
    send(seconds, jump_us, platforms)
}

fn send(seconds: usize, jump_us: u64, mut platforms: Platforms) -> Result<(), Box<dyn Error>> {
    let mut encoder = OutputEncoder::open(SETTINGS)?;
    let mut known: Vec<Option<SendingState>> = vec![None; platforms.destinations().len()];
    let mut picture = Vec::new();
    let mut gives = Vec::new();
    let start = Instant::now();
    for number in 0..seconds * RATE {
        let flash = number % RATE < FLASH;
        draw(number, flash, &mut picture);
        encoder.encode(&picture, &sound(number, flash), |encoded| {
            let leaped = leap(encoded, jump_us);
            let before = Instant::now();
            platforms.send(&leaped);
            gives.push(before.elapsed());
        })?;
        for (index, destination) in platforms.destinations().iter().enumerate() {
            let state = destination.status().state;
            if known[index].as_ref() != Some(&state) {
                println!(
                    "{:.1} platform {index} {state:?}",
                    start.elapsed().as_secs_f64()
                );
                known[index] = Some(state);
            }
        }
        let due = Duration::from_secs(1) * u32::try_from(number + 1)? / u32::try_from(RATE)?;
        std::thread::sleep(due.saturating_sub(start.elapsed()));
    }
    for (index, destination) in platforms.destinations().iter().enumerate() {
        let status = destination.status();
        println!(
            "platform {index} sent={} lost={} interruptions={}",
            status.sent_bytes, status.lost_pictures, status.interruptions
        );
    }
    gives.sort_unstable();
    let slowest = |rank: usize| gives.iter().rev().nth(rank).map_or(0, Duration::as_micros);
    println!(
        "gives={} slowest_us={} p99_us={}",
        gives.len(),
        slowest(0),
        slowest(gives.len() / 100)
    );
    platforms.end();
    Ok(())
}

fn leap(encoded: Encoded, by_us: u64) -> Encoded {
    if encoded.decoded_at_us < JUMP_AFTER_US {
        return encoded;
    }
    let kind = match encoded.kind {
        EncodedKind::Picture {
            shown_at_us,
            keyframe,
        } => EncodedKind::Picture {
            shown_at_us: shown_at_us + by_us,
            keyframe,
        },
        EncodedKind::Sound => EncodedKind::Sound,
    };
    Encoded {
        kind,
        decoded_at_us: encoded.decoded_at_us + by_us,
        ..encoded
    }
}

/// Moving grey bars, or all white.
fn draw(number: usize, flash: bool, picture: &mut Vec<u8>) {
    let [width, height] = [SETTINGS.width as usize, SETTINGS.height as usize];
    picture.clear();
    let line = (0..width).map(|x| {
        let bar = u8::try_from((x + number * 4) / 40 % 8).unwrap_or(0);
        if flash { WHITE } else { 16 + bar * 8 }
    });
    let line: Vec<u8> = line.collect();
    for _ in 0..height {
        picture.extend_from_slice(&line);
    }
    picture.resize(width * height * 3 / 2, 128);
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // a tone
fn sound(number: usize, beep: bool) -> Vec<[f32; 2]> {
    let turn = std::f64::consts::TAU * 1_000.0 / f64::from(SAMPLES_PER_SECOND);
    let first = number * SAMPLES;
    (first..first + SAMPLES)
        .map(|at| {
            if beep {
                (at as f64 * turn).sin() * 0.5
            } else {
                0.0
            }
        })
        .map(|level| [level as f32; 2])
        .collect()
}
