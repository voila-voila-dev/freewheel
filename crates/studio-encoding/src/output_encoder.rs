//! Encodes one output.

use h264_encoder::{Encoder, EncoderSettings, Purpose};

use crate::sound_encoder::SoundEncoder;
use crate::{Encoded, EncodedKind, EncodingError, EncodingSettings, SAMPLES_PER_SECOND};

const US_PER_SECOND: i64 = 1_000_000;
/// The first pictures are decoded up to two before the time they are shown, and the first sound plays
/// 21 ms early: the stream begins two pictures late, so that no time is before 0.
const START_PICTURES: i64 = 2;

/// Encodes one output: its picture and its sound in, both out in the order of time.
pub struct OutputEncoder {
    settings: EncodingSettings,
    pictures: Encoder,
    sounds: SoundEncoder,
    /// Pictures given so far.
    given: i64,
    bytes: Vec<u8>,
}

impl OutputEncoder {
    /// Opens it.
    ///
    /// # Errors
    /// When libx264 refuses the settings, or is not there.
    pub fn open(settings: EncodingSettings) -> Result<Self, EncodingError> {
        let picture_settings = EncoderSettings {
            purpose: Purpose::Platforms,
            width: settings.width,
            height: settings.height,
            fps: settings.pictures_per_second,
            keyint: settings.pictures_per_second * EncodingSettings::KEYFRAME_SECONDS,
            bitrate_bps: settings.picture_bps,
        };
        Ok(Self {
            settings,
            pictures: Encoder::open(picture_settings)?,
            sounds: SoundEncoder::new(settings.sound_bps),
            given: 0,
            // An encoded picture larger than the raw one would be a bug.
            bytes: vec![0; picture_settings.frame_bytes()],
        })
    }

    /// Encodes one picture (I420) and the sound that goes with it, and gives `take` what is ready: it
    /// comes some pictures late, the encoder looking ahead.
    ///
    /// # Errors
    /// When the picture has the wrong size, or an encoder fails.
    pub fn encode(
        &mut self,
        picture: &[u8],
        samples: &[[f32; 2]],
        mut take: impl FnMut(Encoded),
    ) -> Result<(), EncodingError> {
        self.sounds.encode(samples)?;
        let encoded = self.pictures.encode(picture, self.given, &mut self.bytes)?;
        self.given += 1;
        let Some(encoded) = encoded else {
            return Ok(());
        };
        let rate = self.settings.pictures_per_second;
        let start_us = time_us(START_PICTURES, rate);
        let picture_at_us = |number| positive(time_us(START_PICTURES + number, rate));
        let decoded_at_us = picture_at_us(encoded.decoded_at);
        let sound_at_us =
            |first_sample| positive(start_us + time_us(first_sample, SAMPLES_PER_SECOND));
        while let Some(sound) = self
            .sounds
            .next_if(|sound| sound_at_us(sound.first_sample) <= decoded_at_us)
        {
            take(Encoded {
                kind: EncodedKind::Sound,
                decoded_at_us: sound_at_us(sound.first_sample),
                bytes: &sound.bytes,
            });
        }
        take(Encoded {
            kind: EncodedKind::Picture {
                shown_at_us: picture_at_us(encoded.shown_at),
                keyframe: encoded.keyframe,
            },
            decoded_at_us,
            bytes: self.bytes.get(..encoded.bytes).unwrap_or_default(),
        });
        Ok(())
    }
}

/// The time of the `number`th of what comes `per_second` times a second.
fn time_us(number: i64, per_second: u32) -> i64 {
    number * US_PER_SECOND / i64::from(per_second)
}

fn positive(time_us: i64) -> u64 {
    u64::try_from(time_us).unwrap_or(0)
}
