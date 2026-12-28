//! Live pictures, laid at any size: the work done on every picture of the live.

use studio::scene::Crop;

use super::Picture;
use super::area::Area;
use super::axis::{Axis, Span, WEIGHT_BITS};
use super::blend::blend_all;

/// Bits kept of a sample between the two passes, over its 8.
const EXTRA_BITS: u32 = 6;

/// Lays pictures of one size in one place. What it computes is kept until one of them changes.
#[derive(Debug, Default)]
pub struct Scaler {
    /// Luma, then chroma: across, then down.
    axes: [Option<[Axis; 2]>; 2],
    asked: Option<([usize; 2], Crop, Area)>,
    /// Source lines already scaled across, the line `n` in the slot `n % taps`.
    lines: Vec<u16>,
    held: Vec<Option<usize>>,
    row: Vec<u8>,
}

impl Scaler {
    /// Lays `source`, cut by `crop` and scaled to `area`, on `canvas`.
    pub fn lay(
        &mut self,
        source: &Picture,
        crop: &Crop,
        area: Area,
        opacity: u8,
        canvas: &mut Picture,
    ) {
        let size = [source.width(), source.height()];
        let asked = (size, *crop, area);
        if self.asked != Some(asked) {
            let target = [canvas.width(), canvas.height()];
            self.axes = [
                axes(size, crop, 1.0, area, target),
                axes(
                    size.map(|side| side / 2),
                    crop,
                    2.0,
                    area.halved(),
                    target.map(|side| side / 2),
                ),
            ];
            self.asked = Some(asked);
        }
        let sources = source.planes();
        let targets = canvas.planes_mut();
        for ((plane, source), target) in (0..).zip(sources).zip(targets) {
            let axes = usize::from(plane > 0);
            if let Some([across, down]) = &self.axes[axes] {
                if across.is_copy() && down.is_copy() {
                    copy(source, target, across, down, opacity);
                } else {
                    let work = (&mut self.lines, &mut self.held, &mut self.row);
                    scale(source, target, across, down, opacity, work);
                }
            }
        }
    }
}

/// The two axes of a plane, on which `step` pixels make one sample.
#[allow(clippy::cast_precision_loss)] // sizes of pictures
pub fn axes(
    source: [usize; 2],
    crop: &Crop,
    step: f64,
    area: Area,
    target: [usize; 2],
) -> Option<[Axis; 2]> {
    let across = Axis::new(Span {
        source: source[0],
        from: crop.left / step,
        to: source[0] as f64 - crop.right / step,
        start: area.left,
        length: area.width,
        target: target[0],
    })?;
    let down = Axis::new(Span {
        source: source[1],
        from: crop.top / step,
        to: source[1] as f64 - crop.bottom / step,
        start: area.top,
        length: area.height,
        target: target[1],
    })?;
    Some([across, down])
}

/// The visible part of each target line, from the first visible one.
fn rows<'a>(
    target: &'a mut [u8],
    across: &'a Axis,
    down: &Axis,
) -> impl Iterator<Item = &'a mut [u8]> {
    let width = across.span().target;
    let visible = across.first()..across.first() + across.len();
    target
        .chunks_exact_mut(width)
        .skip(down.first())
        .take(down.len())
        .map(move |row| &mut row[visible.clone()])
}

fn copy(source: &[u8], target: &mut [u8], across: &Axis, down: &Axis, opacity: u8) {
    let width = across.span().source;
    let lines = source.chunks_exact(width).skip(down.copy_start());
    let left = across.copy_start();
    for (row, line) in rows(target, across, down).zip(lines) {
        let line = &line[left..left + row.len()];
        if opacity == u8::MAX {
            row.copy_from_slice(line);
        } else {
            blend_all(row, line, opacity);
        }
    }
}

type Work<'a> = (
    &'a mut Vec<u16>,
    &'a mut Vec<Option<usize>>,
    &'a mut Vec<u8>,
);

fn scale(
    source: &[u8],
    target: &mut [u8],
    across: &Axis,
    down: &Axis,
    opacity: u8,
    (lines, held, made): Work<'_>,
) {
    let (width, taps) = (across.len(), down.taps());
    lines.resize(lines.len().max(width * taps), 0);
    held.clear();
    held.resize(taps, None);
    made.resize(made.len().max(width), 0);
    for ((start, weights), row) in down.samples().zip(rows(target, across, down)) {
        for number in start..start + taps {
            let slot = number % taps;
            if held[slot] != Some(number) {
                let line = &source[number * across.span().source..][..across.span().source];
                scale_across(line, across, &mut lines[slot * width..][..width]);
                held[slot] = Some(number);
            }
        }
        let line = |tap: usize| &lines[(start + tap) % taps * width..][..width];
        if opacity == u8::MAX {
            scale_down(line, weights, row);
        } else {
            let made = &mut made[..width];
            scale_down(line, weights, made);
            blend_all(row, made, opacity);
        }
    }
}

/// Two samples at a time is by far the most frequent: knowing it, the compiler checks and counts nothing
/// inside the loop.
fn scale_across(line: &[u8], across: &Axis, scaled: &mut [u16]) {
    const SHIFT: u32 = WEIGHT_BITS - EXTRA_BITS;
    const HALF: u32 = 1 << (SHIFT - 1);
    if let Some(pairs) = across.pairs() {
        for (sample, (start, [first, second])) in scaled.iter_mut().zip(pairs) {
            let [left, right] = line
                .get(start..)
                .and_then(<[u8]>::first_chunk)
                .copied()
                .unwrap_or_default();
            let sum = u32::from(left) * u32::from(*first) + u32::from(right) * u32::from(*second);
            *sample = low_half((sum + HALF) >> SHIFT);
        }
        return;
    }
    for (sample, (start, weights)) in scaled.iter_mut().zip(across.samples()) {
        let sum: u32 = line[start..start + weights.len()]
            .iter()
            .zip(weights)
            .map(|(sample, weight)| u32::from(*sample) * u32::from(*weight))
            .sum();
        *sample = low_half((sum + HALF) >> SHIFT);
    }
}

/// Mixes scaled lines. Two at a time is by far the most frequent, and what a processor does best;
/// more are summed sample by sample.
fn scale_down<'a>(line: impl Fn(usize) -> &'a [u16], weights: &[u16], row: &mut [u8]) {
    const SHIFT: u32 = WEIGHT_BITS + EXTRA_BITS;
    const HALF: u32 = 1 << (SHIFT - 1);
    // Sixteen samples at once: the sums stay in registers.
    const TOGETHER: usize = 16;
    if let [above, below] = weights {
        let (above, below) = (u32::from(*above), u32::from(*below));
        for ((sample, upper), lower) in row.iter_mut().zip(line(0)).zip(line(1)) {
            let sum = u32::from(*upper) * above + u32::from(*lower) * below;
            *sample = ((sum + HALF) >> SHIFT).to_le_bytes()[0];
        }
        return;
    }
    for (block, samples) in row.chunks_mut(TOGETHER).enumerate() {
        let mut sums = [HALF; TOGETHER];
        for (tap, weight) in weights.iter().enumerate() {
            let scaled = &line(tap)[block * TOGETHER..][..samples.len()];
            for (sum, sample) in sums.iter_mut().zip(scaled) {
                *sum += u32::from(*sample) * u32::from(*weight);
            }
        }
        for (sample, sum) in samples.iter_mut().zip(sums) {
            *sample = (sum >> SHIFT).to_le_bytes()[0];
        }
    }
}

const fn low_half(value: u32) -> u16 {
    let [low, high, ..] = value.to_le_bytes();
    u16::from_le_bytes([low, high])
}
