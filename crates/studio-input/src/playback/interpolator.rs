//! Sound between two samples.

use core::f64::consts::PI;

use studio_composition::Sample;

/// Samples looked at on each side.
pub(super) const REACH: usize = 16;
const TAPS: usize = 2 * REACH;
/// Places between two samples a filter is ready for; between two of these, a straight line.
const PHASES: usize = 256;
/// The shape of the window (Kaiser's beta): 80 dB of what must go is gone.
const WINDOW_SHAPE: f64 = 8.0;

/// Gives the sound at any place between its samples (a windowed sinc): for a camera whose sound has
/// another rate than the studio's, or a clock that runs a little differently.
#[derive(Debug)]
pub(super) struct Interpolator {
    /// One filter for each phase, and one more for the line after the last.
    filters: Vec<[f32; TAPS]>,
}

impl Interpolator {
    /// For sound going from one rate to another.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // small numbers, then a gain
    pub(super) fn new(from_hz: u32, to_hz: u32) -> Self {
        // Beyond what the lower rate can hold, a sound would come back as another.
        let kept = (f64::from(to_hz) / f64::from(from_hz.max(1))).min(1.0);
        let filters = (0..=PHASES).map(|phase| {
            let offset = phase as f64 / PHASES as f64;
            let gains: [f64; TAPS] = core::array::from_fn(|tap| {
                let distance = tap as f64 - (REACH as f64 - 1.0) - offset;
                kept * sinc(distance * kept) * window(distance / REACH as f64)
            });
            let sum: f64 = gains.iter().sum();
            gains.map(|gain| (gain / sum) as f32)
        });
        Self {
            filters: filters.collect(),
        }
    }

    /// The sound `offset` (from 0 to 1) after the sample in the middle of `around`, its place
    /// `REACH - 1`; `around` has [`REACH`] samples on each side.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )] // from 0 to 256
    pub(super) fn at(&self, around: &[Sample], offset: f64) -> Sample {
        let place = offset.clamp(0.0, 1.0) * PHASES as f64;
        let phase = (place as usize).min(PHASES - 1);
        let between = (place - phase as f64) as f32;
        let (Some(before), Some(after)) = (self.filters.get(phase), self.filters.get(phase + 1))
        else {
            return [0.0; 2];
        };
        let mut sound = [0.0; 2];
        for ((sample, before), after) in around.iter().zip(before).zip(after) {
            let gain = before + (after - before) * between;
            sound[0] += sample[0] * gain;
            sound[1] += sample[1] * gain;
        }
        sound
    }
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Kaiser's window, from -1 to 1.
fn window(x: f64) -> f64 {
    if x.abs() >= 1.0 {
        return 0.0;
    }
    bessel(WINDOW_SHAPE * (1.0 - x * x).sqrt()) / bessel(WINDOW_SHAPE)
}

/// The modified Bessel function of order 0, by its series.
fn bessel(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for order in 1..32 {
        term *= quarter / f64::from(order * order);
        sum += term;
    }
    sum
}
