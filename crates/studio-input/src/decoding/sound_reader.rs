//! Sound of a stream that may be damaged.

use rusty_aac::{AacDecoder, parse_adts};
use studio_composition::Sample;

use crate::mpeg_ts::Unit;

/// The shortest header of a frame (ISO/IEC 14496-3, 1.A.2).
const SHORTEST_HEADER_BYTES: usize = 7;
const MICROSECONDS_PER_SECOND: i64 = 1_000_000;

/// A piece of sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodedSound<'a> {
    /// When its first sample is heard, in microseconds, on the clock of the unit it came in.
    pub time_us: i64,
    /// The camera's own rate.
    pub samples_per_second: u32,
    /// Left and right.
    pub samples: &'a [Sample],
}

/// Gives the sound of a camera, in stereo: a single channel goes to both sides, those beyond two
/// are left out. A damaged frame is left out, and heard as a silence by whoever looks at the times.
#[derive(Default)]
pub struct SoundReader {
    decoder: AacDecoder,
    samples: Vec<Sample>,
}

impl SoundReader {
    /// Ready for a new stream.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next unit, a few frames, the first one heard at `time_us`.
    pub fn read(
        &mut self,
        unit: &Unit<'_>,
        time_us: i64,
        on_sound: &mut dyn FnMut(DecodedSound<'_>),
    ) {
        // Nothing says which of its frames are whole: the hole can be anywhere.
        if unit.damaged {
            return;
        }
        let mut time_us = time_us;
        let mut rest = unit.bytes;
        while rest.len() >= SHORTEST_HEADER_BYTES
            && let Ok(header) = parse_adts(rest)
            && let Some((frame, after)) = rest.split_at_checked(header.frame_length)
            && !frame.is_empty()
        {
            rest = after;
            let Ok(sound) = self.decoder.decode(frame, None) else {
                // The frames after it are out of place, unless their time comes from the next unit.
                return;
            };
            let channels = usize::from(sound.channels.max(1));
            self.samples.clear();
            self.samples
                .extend(sound.samples.chunks_exact(channels).map(to_stereo));
            on_sound(DecodedSound {
                time_us,
                samples_per_second: sound.sample_rate,
                samples: &self.samples,
            });
            let count = i64::try_from(self.samples.len()).unwrap_or(0);
            time_us += count * MICROSECONDS_PER_SECOND / i64::from(sound.sample_rate.max(1));
        }
    }
}

/// A sample that is not a number, or far too loud, would stay in every sum after it.
fn to_stereo(channels: &[f32]) -> Sample {
    let whole = |sample: f32| {
        if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    let left = channels.first().copied().map_or(0.0, whole);
    let right = channels.get(1).copied().map_or(left, whole);
    [left, right]
}
