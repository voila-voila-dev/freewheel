//! What comes out is in order, whole, and the sound is where it was put (skipped without libx264).

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use rusty_aac::{AacDecoder, parse_audio_specific_config};
use studio_encoding::{
    EncodedKind, EncodingError, EncodingSettings, OutputEncoder, SAMPLES_PER_SECOND, sound_config,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;

struct Kept {
    kind: EncodedKind,
    decoded_at_us: u64,
    bytes: Vec<u8>,
}

/// Encodes `seconds` of grey, with one loud sample `click_at`.
fn encode(rate: u32, seconds: u32, click_at: usize) -> Option<Vec<Kept>> {
    let opened = OutputEncoder::open(EncodingSettings {
        width: WIDTH,
        height: HEIGHT,
        pictures_per_second: rate,
        picture_bps: 500_000,
        sound_bps: EncodingSettings::SOUND_BPS,
    });
    let mut encoder = match opened {
        Err(EncodingError::Picture(h264_encoder::EncoderError::Unavailable)) => return None,
        opened => opened.unwrap(),
    };
    let picture = vec![128; (WIDTH * HEIGHT * 3 / 2) as usize];
    let per_picture = (SAMPLES_PER_SECOND / rate) as usize;
    let mut kept = Vec::new();
    for number in 0..(rate * seconds) as usize {
        let mut samples = vec![[0.0; 2]; per_picture];
        if number == click_at / per_picture {
            samples[click_at % per_picture] = [0.9; 2];
        }
        encoder
            .encode(&picture, &samples, |encoded| {
                kept.push(Kept {
                    kind: encoded.kind,
                    decoded_at_us: encoded.decoded_at_us,
                    bytes: encoded.bytes.to_vec(),
                });
            })
            .unwrap();
    }
    Some(kept)
}

#[test]
fn time_never_goes_back_and_nothing_is_missing() {
    for rate in [25, 30, 50, 60] {
        let Some(kept) = encode(rate, 4, 0) else {
            return;
        };
        assert!(kept.is_sorted_by_key(|one| one.decoded_at_us), "{rate}");
        let mut shown: Vec<_> = kept
            .iter()
            .filter_map(|one| match one.kind {
                EncodedKind::Picture { shown_at_us, .. } => Some(shown_at_us),
                EncodedKind::Sound => None,
            })
            .collect();
        shown.sort_unstable();
        // The stream is cut: the last pictures out may be shown after some still in the encoder.
        shown.truncate(shown.len() - 2);
        let pictures: Vec<_> = (2..)
            .take(shown.len())
            .map(|number: u64| number * 1_000_000 / u64::from(rate))
            .collect();
        assert_eq!(shown, pictures, "{rate} pictures a second");
        // At most a second and a half is still in the encoder.
        assert!(shown.len() >= rate as usize * 5 / 2, "{}", shown.len());
        let sounds: Vec<_> = kept
            .iter()
            .filter(|one| one.kind == EncodedKind::Sound)
            .map(|one| one.decoded_at_us)
            .collect();
        for pair in sounds.windows(2) {
            // 1024 samples at 48 kHz.
            assert!((21_333..=21_334).contains(&(pair[1] - pair[0])), "{pair:?}");
        }
    }
}

#[test]
fn a_sound_comes_out_with_the_picture_it_went_in_with() {
    let click_at = 60_000;
    let Some(kept) = encode(30, 4, click_at) else {
        return;
    };
    let config = parse_audio_specific_config(&sound_config()).unwrap();
    let mut decoder = AacDecoder::with_config(config);
    let mut loudest = (0.0, 0.0);
    for sound in kept.iter().filter(|one| one.kind == EncodedKind::Sound) {
        let played = decoder.decode(&sound.bytes, None).unwrap();
        for (index, sample) in played.samples.iter().step_by(2).enumerate() {
            if sample.abs() > loudest.0 {
                let into_us = index as f64 * 1e6 / f64::from(SAMPLES_PER_SECOND);
                loudest = (sample.abs(), sound.decoded_at_us as f64 + into_us);
            }
        }
    }
    // Pictures begin two pictures late: the sound too.
    let expected_us = click_at as f64 * 1e6 / 48_000.0 + 2.0 * 1e6 / 30.0;
    let off_us = (loudest.1 - expected_us).abs();
    assert!(off_us < 1_000.0, "{off_us} us away, loudness {}", loudest.0);
}

#[test]
fn a_picture_of_the_wrong_size_is_refused() {
    let settings = EncodingSettings {
        width: WIDTH,
        height: HEIGHT,
        pictures_per_second: 30,
        picture_bps: 500_000,
        sound_bps: EncodingSettings::SOUND_BPS,
    };
    let Ok(mut encoder) = OutputEncoder::open(settings) else {
        return;
    };
    assert!(encoder.encode(&[0; 10], &[], |_| {}).is_err());
}
