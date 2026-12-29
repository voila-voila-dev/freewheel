//! `measure-decoder <decoder> <stream> <reference.yuv> <fps>`: decodes an Annex B stream on its own,
//! prints on one line what it cost, then decodes it again and compares each picture with the
//! reference, byte for byte. Exits 1 if one differs or is missing.

use std::fs::File;
use std::io::{BufReader, Read};
use std::process::ExitCode;
use std::time::Instant;

use codec_bench::{Picture, Timings, access_units, cpu_time, decoders};

const USAGE: &str = "usage: measure-decoder <decoder> <stream> <reference.yuv> <fps>";

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("measure-decoder: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [name, stream, reference, fps] = arguments.as_slice() else {
        return Err(USAGE.to_owned());
    };
    let fps: f64 = fps.parse().map_err(|_| USAGE.to_owned())?;
    let bytes = std::fs::read(stream).map_err(|error| format!("{stream}: {error}"))?;
    let missing = || format!("no decoder {name} in this build");

    let (codec, mut decoder) = decoders::open(name).ok_or_else(missing)?;
    let units = access_units(&bytes, codec);
    let mut timings = Timings::default();
    let mut pictures = 0_u32;
    let mut errors = 0_u32;
    let cpu_before = cpu_time();
    for unit in &units {
        let started = Instant::now();
        errors += u32::from(decoder.decode(unit, 0, &mut |_, _| pictures += 1).is_err());
        timings.push(started.elapsed());
    }
    let started = Instant::now();
    errors += u32::from(decoder.finish(&mut |_, _| pictures += 1).is_err());
    timings.push(started.elapsed());
    let cpu = match (cpu_before, cpu_time()) {
        (Some(before), Some(after)) => after.saturating_sub(before),
        // One thread: the time it took is close enough where /proc is missing.
        _ => timings.total(),
    };

    let (_, mut decoder) = decoders::open(name).ok_or_else(missing)?;
    let file = File::open(reference).map_err(|error| format!("{reference}: {error}"))?;
    let mut reference = Reference {
        file: BufReader::new(file),
        expected: Vec::new(),
        compared: 0,
        different: 0,
    };
    for unit in &units {
        // Errors are already counted above.
        let _ = decoder.decode(unit, 0, &mut |_, picture| reference.compare(picture));
    }
    let _ = decoder.finish(&mut |_, picture| reference.compare(picture));
    let missing_pictures = reference.left_over();

    let seconds = f64::from(pictures) / fps;
    println!(
        "decoder={name} pictures={pictures} errors={errors} cpu_ms_per_s={:.0} p50_ms={:.1} p99_ms={:.1} max_ms={:.1} different={} missing={missing_pictures}",
        cpu.as_secs_f64() * 1000.0 / seconds.max(f64::EPSILON),
        timings.percentile_ms(50),
        timings.percentile_ms(99),
        timings.percentile_ms(100),
        reference.different,
    );
    Ok(pictures > 0 && errors == 0 && reference.different == 0 && missing_pictures == 0)
}

/// The pictures ffmpeg decoded from the same stream, read as they are compared.
struct Reference {
    file: BufReader<File>,
    expected: Vec<u8>,
    compared: usize,
    different: usize,
}

impl Reference {
    fn compare(&mut self, picture: &Picture) {
        self.expected.resize(picture.bytes().len(), 0);
        let same =
            self.file.read_exact(&mut self.expected).is_ok() && self.expected == picture.bytes();
        self.compared += 1;
        self.different += usize::from(!same);
    }

    /// Pictures of the reference the decoder never gave.
    fn left_over(&mut self) -> usize {
        let mut left = 0;
        while !self.expected.is_empty() && self.file.read_exact(&mut self.expected).is_ok() {
            left += 1;
        }
        left
    }
}
