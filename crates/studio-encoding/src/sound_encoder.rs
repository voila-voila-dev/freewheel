//! Encodes the sound of an output, in stereo at 48 kHz.

use std::collections::VecDeque;

use rusty_aac::{AacEncoder, AacEncoderConfig};

use crate::EncodingError;

/// Samples per second of everything the studio plays.
pub const SAMPLES_PER_SECOND: u32 = 48_000;
const CHANNELS: u16 = 2;

/// What a player must know before the first sound (MPEG-4's `AudioSpecificConfig`).
#[must_use]
pub fn sound_config() -> Vec<u8> {
    rusty_aac::audio_specific_config_bytes(SAMPLES_PER_SECOND, CHANNELS)
}

/// A piece of sound, and the place of its first sample in what was given to the encoder: before 0
/// for the first one, which plays what an AAC decoder needs to start.
#[derive(Debug)]
pub struct EncodedSound {
    pub first_sample: i64,
    pub bytes: Vec<u8>,
}

pub struct SoundEncoder {
    encoder: AacEncoder,
    ready: VecDeque<EncodedSound>,
}

impl SoundEncoder {
    pub fn new(bitrate_bps: u32) -> Self {
        let mut encoder = AacEncoder::new(AacEncoderConfig {
            bitrate_bps,
            ..AacEncoderConfig::default()
        });
        encoder.set_streaming(true);
        Self {
            encoder,
            ready: VecDeque::new(),
        }
    }

    pub fn encode(&mut self, samples: &[[f32; 2]]) -> Result<(), EncodingError> {
        self.encoder
            .push_pcm(samples.as_flattened(), CHANNELS, SAMPLES_PER_SECOND)
            .map_err(|error| EncodingError::Sound(error.to_string()))?;
        let late = i64::from(self.encoder.priming_samples());
        // An error here only says that nothing more is ready.
        while let Ok(packet) = self.encoder.next_packet() {
            self.ready.push_back(EncodedSound {
                first_sample: packet.pts - late,
                bytes: packet.data,
            });
        }
        Ok(())
    }

    /// The oldest piece not taken yet, if `wanted` takes it.
    pub fn next_if(&mut self, wanted: impl Fn(&EncodedSound) -> bool) -> Option<EncodedSound> {
        self.ready.pop_front_if(|sound| wanted(sound))
    }
}
