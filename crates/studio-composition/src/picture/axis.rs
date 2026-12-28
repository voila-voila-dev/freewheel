//! Which samples of the source make each sample of the target, along one axis.

/// Fraction bits of a weight.
pub const WEIGHT_BITS: u32 = 14;
const ONE: f64 = (1 << WEIGHT_BITS) as f64;

/// The part of a source line to show, and where it goes on a target line, which it can go beyond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// Samples in the source line.
    pub source: usize,
    /// Where the part shown starts and ends, in samples of the source.
    pub from: f64,
    pub to: f64,
    /// Where it goes.
    pub start: i64,
    pub length: i64,
    /// Samples in the target line.
    pub target: usize,
}

/// For each visible sample of the target, in order: the first source sample it takes, and the weights
/// of that one and the next. Enlarging mixes the two nearest; reducing mixes all those it covers, so
/// that thin lines do not flicker.
#[derive(Debug, Clone)]
pub struct Axis {
    span: Span,
    first: usize,
    taps: usize,
    starts: Vec<usize>,
    /// `taps` for each visible sample, whose sum is exactly one.
    weights: Vec<u16>,
}

impl Axis {
    /// `None` when nothing is visible.
    #[allow(clippy::cast_precision_loss)] // sizes of pictures
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the source
    pub fn new(span: Span) -> Option<Self> {
        let from = span.from.max(0.0);
        let to = span.to.min(span.source as f64);
        let end = (span.start + span.length).clamp(0, i64::try_from(span.target).ok()?);
        let first = span.start.max(0);
        if to <= from || end <= first {
            return None;
        }
        let ratio = (to - from) / span.length as f64;
        let reach = ratio.max(1.0);
        // The samples the part shown touches: those beyond are cut, none of them must show.
        let lowest = from.floor() as usize;
        let highest = (to.ceil() as usize).min(span.source) - 1;
        let taps = ((2.0 * reach).ceil() as usize).min(highest - lowest + 1);
        let mut starts = Vec::new();
        let mut weights = Vec::new();
        let mut exact = vec![0.0; taps];
        for position in first..end {
            let center = from + ((position - span.start) as f64 + 0.5) * ratio;
            let nearest = (center - reach - 0.5).floor() as i64 + 1;
            let start = (nearest.max(0) as usize).clamp(lowest, highest + 1 - taps);
            exact.fill(0.0);
            for sample in nearest..=(center + reach).ceil() as i64 {
                let weight = 1.0 - (sample as f64 + 0.5 - center).abs() / reach;
                if weight > 0.0 {
                    let sample = (sample.max(0) as usize).clamp(start, start + taps - 1);
                    exact[sample - start] += weight;
                }
            }
            starts.push(start);
            push_whole(&exact, &mut weights);
        }
        Some(Self {
            span,
            first: usize::try_from(first).ok()?,
            taps,
            starts,
            weights,
        })
    }

    pub const fn span(&self) -> &Span {
        &self.span
    }

    /// The first visible sample of the target.
    pub const fn first(&self) -> usize {
        self.first
    }

    /// Visible samples of the target.
    pub fn len(&self) -> usize {
        self.starts.len()
    }

    /// Source samples each target sample is made of.
    pub const fn taps(&self) -> usize {
        self.taps
    }

    /// For each visible sample, its first source sample and its weights.
    pub fn samples(&self) -> impl Iterator<Item = (usize, &[u16])> {
        let weights = self.weights.chunks_exact(self.taps);
        self.starts.iter().copied().zip(weights)
    }

    /// The same as [`samples`](Self::samples), when each is made of two.
    pub fn pairs(&self) -> Option<impl Iterator<Item = (usize, &[u16; 2])>> {
        let (pairs, _) = self.weights.as_chunks::<2>();
        (self.taps == 2).then(|| self.starts.iter().copied().zip(pairs))
    }

    /// Whether source samples are taken one for one, without mixing.
    pub fn is_copy(&self) -> bool {
        self.samples()
            .all(|(_, weights)| weights.iter().any(|weight| f64::from(*weight) == ONE))
    }

    /// For a [copy](Self::is_copy), the source sample of the first visible one.
    pub fn copy_start(&self) -> usize {
        self.samples().next().map_or(0, |(start, weights)| {
            let own = weights.iter().position(|weight| *weight > 0);
            start + own.unwrap_or(0)
        })
    }
}

/// Weights as whole numbers, whose rounding is put on the heaviest.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // from 0 to ONE
fn push_whole(exact: &[f64], weights: &mut Vec<u16>) {
    let total: f64 = exact.iter().sum();
    let base = weights.len();
    weights.extend(
        exact
            .iter()
            .map(|weight| (weight / total * ONE).round() as u16),
    );
    let own = &mut weights[base..];
    let sum: i32 = own.iter().map(|weight| i32::from(*weight)).sum();
    if let Some(heaviest) = own.iter_mut().max_by_key(|weight| **weight) {
        *heaviest = heaviest.wrapping_add_signed((ONE as i32 - sum) as i16);
    }
}
