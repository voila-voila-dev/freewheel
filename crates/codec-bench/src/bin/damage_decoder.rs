//! `damage-decoder <decoder> <stream> <reference.yuv> <seed> <clean units>`: reads, as the studio does, a stream whose
//! access units are damaged (`Damage`), all but the last ones, and says what came out. Those last
//! ones start at a keyframe: every picture from there must be the reference's, or the damage lasted.
//!
//! One process per seed: a crash is an exit code the caller sees, a hang a time limit it sets.

use std::process::ExitCode;

use codec_bench::{Codec, Damage, access_units, decoders};
use studio_input::decoding::PictureReader;
use studio_input::mpeg_ts::{StreamKind, Unit};

const USAGE: &str = "usage: damage-decoder <decoder> <stream> <reference.yuv> <seed> <clean units>";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("damage-decoder: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [name, stream, reference, seed, clean] = arguments.as_slice() else {
        return Err(USAGE.to_owned());
    };
    let seed: u64 = seed.parse().map_err(|_| USAGE.to_owned())?;
    let clean: usize = clean.parse().map_err(|_| USAGE.to_owned())?;
    let read = |path: &str| std::fs::read(path).map_err(|error| format!("{path}: {error}"));
    let bytes = read(stream)?;
    let reference = read(reference)?;
    let (_, codec) = decoders::NAMES
        .into_iter()
        .find(|(known, _)| known == name)
        .ok_or_else(|| format!("no decoder {name} in this build"))?;
    let kind = match codec {
        Codec::H264 => StreamKind::H264,
        Codec::H265 => StreamKind::H265,
    };
    let mut reader = PictureReader::new();

    let units = access_units(&bytes, codec);
    let mut damage = Damage::new(seed);
    let mut pictures = 0_u32;
    // The last `clean` pictures given, whatever unit they came from.
    let mut last: std::collections::VecDeque<Vec<u8>> = std::collections::VecDeque::new();
    let mut keep = |_: i64, picture: &mut codec_bench::Picture| {
        pictures += 1;
        if last.len() == clean {
            last.pop_front();
        }
        last.push_back(picture.bytes().to_vec());
    };
    let damaged = units.len().saturating_sub(clean);
    for (index, unit) in units.iter().enumerate() {
        let arrived = if index < damaged {
            damage.apply(unit)
        } else {
            unit.to_vec()
        };
        // Nobody tells the reader about the damage: the worst case.
        let unit = Unit {
            kind,
            shown_at: None,
            decoded_at: None,
            damaged: false,
            after_loss: false,
            bytes: &arrived,
        };
        reader.read(&unit, 0, &mut keep);
    }
    reader.finish(&mut keep);

    let expected_bytes: usize = last.iter().map(Vec::len).sum();
    let expected = &reference[reference.len().saturating_sub(expected_bytes)..];
    let recovered = last.len() == clean && last.iter().flatten().zip(expected).all(|(a, b)| a == b);
    println!("decoder={name} seed={seed} pictures={pictures} recovered={recovered}");
    Ok(recovered)
}
