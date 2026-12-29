//! Sound waiting for its time.

use studio::show::SAMPLES_PER_SECOND;
use studio_composition::Sample;

use super::interpolator::{Interpolator, REACH};
use crate::decoding::DecodedSound;

/// The studio's samples a sound takes to come or go, 5 ms: at once, it would click.
const RAMP: f32 = 240.0;
/// Closer than this, two pieces of sound follow each other: the times of a stream are rounded.
const FOLLOWS_WITHIN_S: f64 = 0.02;
/// Further than this from where it should be, the sound jumps there; closer, it goes there slowly.
const JUMPS_BEYOND_S: f64 = 0.03;
/// How long it takes to go there.
const CATCHES_UP_IN_S: f64 = 0.5;
/// But never faster than this, a twelfth of a semitone: nobody hears it.
const FASTEST_CATCH_UP: f64 = 0.005;
/// A hole longer than this is not filled with silence: the sound starts afresh.
const LONGEST_HOLE_S: f64 = 2.0;
/// Sound held at most.
const MOST_S: f64 = 10.0;

const MICROSECONDS_PER_SECOND: f64 = 1_000_000.0;

/// Sound waiting for its time, at the camera's rate, played at the studio's.
///
/// Places are counted in the camera's samples from the first one held.
#[derive(Debug, Default)]
pub(super) struct SoundQueue {
    samples: Vec<Sample>,
    rate_hz: f64,
    interpolator: Option<Interpolator>,
    /// A place, and its media time, by the last piece of sound received.
    known: (f64, i64),
    /// Where the sound is played; `None` before it starts.
    playing: Option<f64>,
    /// How loud, from 0 to 1.
    gain: f32,
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)] // places in a few seconds of sound
impl SoundQueue {
    pub(super) fn put(&mut self, media_us: i64, sound: &DecodedSound<'_>) {
        let rate_hz = f64::from(sound.samples_per_second.max(1));
        if self.interpolator.is_none() || (rate_hz - self.rate_hz).abs() > 0.5 {
            let to_hz = u32::try_from(SAMPLES_PER_SECOND).unwrap_or(u32::MAX);
            self.interpolator = Some(Interpolator::new(sound.samples_per_second, to_hz));
            self.rate_hz = rate_hz;
            self.start_afresh();
        }
        let hole_s = if self.samples.is_empty() {
            0.0
        } else {
            (self.place(media_us) - self.samples.len() as f64) / rate_hz
        };
        let mut new = sound.samples;
        if hole_s > LONGEST_HOLE_S {
            self.start_afresh();
        } else if hole_s > FOLLOWS_WITHIN_S {
            fade_out(&mut self.samples);
            let silent = (hole_s * rate_hz) as usize;
            self.samples.resize(self.samples.len() + silent, [0.0; 2]);
        } else if hole_s < -FOLLOWS_WITHIN_S {
            // Already heard, or about to be.
            new = new.get((-hole_s * rate_hz) as usize..).unwrap_or_default();
            if new.is_empty() {
                return;
            }
        }
        let first = self.samples.len();
        self.samples.extend_from_slice(new);
        if hole_s > FOLLOWS_WITHIN_S {
            fade_in(self.samples.get_mut(first..).unwrap_or_default());
        }
        let skipped = sound.samples.len() - new.len();
        self.known = (first as f64 - skipped as f64, media_us);
        let most = (MOST_S * rate_hz) as usize;
        self.drop_first(self.samples.len().saturating_sub(most));
    }

    /// Fills `played` with the sound from `media_us` on, silence where there is none; whether there is
    /// any. The sound stops while `is_holding`.
    pub(super) fn play(&mut self, media_us: i64, is_holding: bool, played: &mut [Sample]) -> bool {
        played.fill([0.0; 2]);
        let wanted = self.place(media_us);
        let Some(interpolator) = &self.interpolator else {
            return false;
        };
        let end = self.samples.len() as f64 - REACH as f64;
        let step = self.rate_hz / SAMPLES_PER_SECOND as f64;
        let late_s = self
            .playing
            .map_or(f64::INFINITY, |at| (wanted - at) / self.rate_hz);
        let mut must_jump = late_s.abs() > JUMPS_BEYOND_S;
        let pace = 1.0 + (late_s / CATCHES_UP_IN_S).clamp(-FASTEST_CATCH_UP, FASTEST_CATCH_UP);
        let mut is_heard = false;
        for (index, played) in played.iter_mut().enumerate() {
            if self.gain <= 0.0 && must_jump {
                let start = wanted + index as f64 * step;
                self.playing = Some(start).filter(|start| *start >= 0.0 && !is_holding);
                must_jump = self.playing.is_none();
            }
            let Some(at) = &mut self.playing else {
                continue;
            };
            let goes_on = !is_holding && !must_jump && end - *at > f64::from(RAMP) * step;
            let change = if goes_on { 1.0 } else { -1.0 } / RAMP;
            self.gain = (self.gain + change).clamp(0.0, 1.0);
            if self.gain <= 0.0 {
                continue;
            }
            is_heard = true;
            let whole = at.floor();
            let around = around(&self.samples, whole as usize);
            let sound = interpolator.at(&around, *at - whole);
            *played = sound.map(|sample| sample * self.gain);
            *at += step * pace;
        }
        if let Some(at) = self.playing {
            // What is behind, but for what the next sample looks at.
            self.drop_first((at as usize).saturating_sub(REACH).min(self.samples.len()));
        }
        is_heard
    }

    /// The place played at `media_us`.
    fn place(&self, media_us: i64) -> f64 {
        let (place, at_us) = self.known;
        place + (media_us - at_us) as f64 * self.rate_hz / MICROSECONDS_PER_SECOND
    }

    fn start_afresh(&mut self) {
        self.samples.clear();
        self.playing = None;
        self.gain = 0.0;
    }

    fn drop_first(&mut self, count: usize) {
        self.samples.drain(..count);
        self.known.0 -= count as f64;
        if let Some(at) = &mut self.playing {
            *at -= count as f64;
        }
    }
}

/// The samples around a place, silence beyond the ends.
fn around(samples: &[Sample], place: usize) -> [Sample; 2 * REACH] {
    let first = place.checked_sub(REACH - 1);
    if let Some(around) = first
        .and_then(|first| samples.get(first..first + 2 * REACH))
        .and_then(|around| around.try_into().ok())
    {
        return around;
    }
    core::array::from_fn(|index| {
        (place + index)
            .checked_sub(REACH - 1)
            .and_then(|at| samples.get(at).copied())
            .unwrap_or_default()
    })
}

fn fade_out(samples: &mut [Sample]) {
    ramp(samples.iter_mut().rev());
}

fn fade_in(samples: &mut [Sample]) {
    ramp(samples.iter_mut());
}

fn ramp<'a>(samples: impl Iterator<Item = &'a mut Sample>) {
    let mut gain = 0.0;
    for sample in samples {
        *sample = sample.map(|side| side * gain);
        gain += 1.0 / RAMP;
        if gain >= 1.0 {
            return;
        }
    }
}
