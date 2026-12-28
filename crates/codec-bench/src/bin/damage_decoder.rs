//! `damage-decoder <decoder> <stream> <reference.yuv> <seed> <clean units>`: decodes a stream whose
//! access units are damaged (`Damage`), all but the last ones, and says what came out. Those last
//! ones start at a keyframe: every picture from there must be the reference's, or the damage lasted.
//!
//! One process per seed: a crash is an exit code the caller sees, a hang a time limit it sets.

use std::process::ExitCode;

use codec_bench::{Damage, access_units, decoders};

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
    let (codec, mut decoder) =
        decoders::open(name).ok_or_else(|| format!("no decoder {name} in this build"))?;

    let units = access_units(&bytes, codec);
    let mut damage = Damage::new(seed);
    let mut errors = 0_u32;
    let mut pictures = 0_u32;
    // The last `clean` pictures given, whatever unit they came from.
    let mut last: std::collections::VecDeque<Vec<u8>> = std::collections::VecDeque::new();
    let mut keep = |picture: &codec_bench::Picture| {
        pictures += 1;
        if last.len() == clean {
            last.pop_front();
        }
        last.push_back(picture.bytes().to_vec());
    };
    let damaged = units.len().saturating_sub(clean);
    for (index, unit) in units.iter().enumerate() {
        let result = if index < damaged {
            decoder.decode(&damage.apply(unit), &mut keep)
        } else {
            decoder.decode(unit, &mut keep)
        };
        errors += u32::from(result.is_err());
    }
    errors += u32::from(decoder.finish(&mut keep).is_err());

    let expected_bytes: usize = last.iter().map(Vec::len).sum();
    let expected = &reference[reference.len().saturating_sub(expected_bytes)..];
    let recovered = last.len() == clean && last.iter().flatten().zip(expected).all(|(a, b)| a == b);
    println!(
        "decoder={name} seed={seed} pictures={pictures} errors={errors} recovered={recovered}"
    );
    Ok(recovered)
}
