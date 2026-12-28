//! Reads FLAC sounds.

use std::io::Cursor;

use claxon::FlacReader;
use studio::show::SAMPLES_PER_SECOND;

/// The longest sound, in seconds: read whole, it takes 115 MB.
pub const LONGEST_SOUND_SECONDS: u64 = 600;

/// A sound, at 48 kHz: for each instant, its left and right samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound(pub Vec<[i16; 2]>);

/// The sound in a FLAC file, or what is wrong.
pub fn read_flac(bytes: &[u8]) -> Result<Sound, String> {
    let said = |error: claxon::Error| format!("is not a FLAC sound the studio reads: {error}");
    let mut reader = FlacReader::new(Cursor::new(bytes)).map_err(said)?;
    let info = reader.streaminfo();
    if u64::from(info.sample_rate) != SAMPLES_PER_SECOND {
        return Err(format!("must be at 48000 Hz, not {}", info.sample_rate));
    }
    if !(1..=2).contains(&info.channels) {
        return Err(format!("must have 1 or 2 channels, not {}", info.channels));
    }
    if !(8..=24).contains(&info.bits_per_sample) {
        let bits = info.bits_per_sample;
        return Err(format!("must have from 8 to 24 bits a sample, not {bits}"));
    }
    let most = LONGEST_SOUND_SECONDS * SAMPLES_PER_SECOND;
    let to_16_bits = |sample: i32| {
        let sample = i64::from(sample) << 16 >> info.bits_per_sample;
        i16::try_from(sample).unwrap_or(if sample < 0 { i16::MIN } else { i16::MAX })
    };
    let mut samples: Vec<[i16; 2]> = Vec::new();
    let mut blocks = reader.blocks();
    let mut buffer = Vec::new();
    // The length the file declares can be a lie: what is really read is counted.
    while let Some(block) = blocks.read_next_or_eof(buffer).map_err(said)? {
        for index in 0..block.duration() {
            let left = to_16_bits(block.sample(0, index));
            let right = if info.channels == 2 {
                to_16_bits(block.sample(1, index))
            } else {
                left
            };
            samples.push([left, right]);
        }
        if u64::try_from(samples.len()).unwrap_or(u64::MAX) > most {
            return Err(format!("is longer than {LONGEST_SOUND_SECONDS} s"));
        }
        buffer = block.into_buffer();
    }
    if samples.is_empty() {
        return Err("is empty".to_owned());
    }
    Ok(Sound(samples))
}
