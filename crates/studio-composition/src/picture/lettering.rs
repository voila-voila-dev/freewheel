//! Writes texts.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use studio::scene::Lettering;

use super::area::Area;
use super::sprite::{Covered, Sprite};

/// How far a shadow spreads, for letters of height 1, and how dark it is where it is whole.
const SHADOW_REACH: f64 = 0.05;
const SHADOW_STRENGTH: f32 = 0.7;

/// Titillium Web, semi-bold (SIL Open Font License, beside it): its digits all have the same width, so that
/// a changing number does not shake.
const FONT: &[u8] = include_bytes!("../../assets/TitilliumWeb-SemiBold.ttf");

/// The studio's font, ready to write.
#[derive(Debug, Clone)]
pub struct Letters(Option<FontRef<'static>>);

impl Letters {
    pub fn new() -> Self {
        Self(FontRef::try_from_slice(FONT).ok())
    }

    /// `text` from the top left corner of `area`, one line under another. Lines are as high as the
    /// lettering's size, less when the longest one would not fit; what goes beyond the bottom is cut.
    /// `scale` is the output's pixels for one of the scene's.
    pub fn write(
        &self,
        text: &str,
        lettering: &Lettering,
        scale: f64,
        area: Area,
        opacity: f64,
        target: [usize; 2],
    ) -> Sprite {
        let Some(font) = &self.0 else {
            return Sprite::default();
        };
        let height = lettering.size * scale;
        Sprite::letters(lettering.color, area, opacity, target, |start, size| {
            let letters = cover(font, text, height, area, start, size);
            let shadow = if lettering.shadow {
                shadow(&letters, size[0], height)
            } else {
                Vec::new()
            };
            Covered { letters, shadow }
        })
    }
}

/// The shadow of letters: them, spread all around.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few pixels
fn shadow(letters: &[f32], width: usize, height: f64) -> Vec<f32> {
    let reach = (height * SHADOW_REACH).ceil().max(1.0) as usize;
    let mut spread = letters.to_vec();
    // Twice: soft, without the corners of a square.
    for _ in 0..2 {
        spread = spread_down(&spread_across(&spread, width, reach), width, reach);
    }
    // Spreading thins them: a stroke must still be dark in the middle.
    for amount in &mut spread {
        *amount = (*amount * 2.5).min(1.0) * SHADOW_STRENGTH;
    }
    spread
}

/// The mean of each pixel and its neighbours up to `reach`, along its line.
fn spread_across(pixels: &[f32], width: usize, reach: usize) -> Vec<f32> {
    let lines = pixels.chunks_exact(width);
    let mean = |line: &[f32], x: usize| {
        let near = &line[x.saturating_sub(reach)..(x + reach + 1).min(width)];
        near.iter().sum::<f32>() / count(2 * reach + 1)
    };
    lines
        .flat_map(|line| (0..width).map(move |x| mean(line, x)))
        .collect()
}

/// The same, along its column.
fn spread_down(pixels: &[f32], width: usize, reach: usize) -> Vec<f32> {
    let height = pixels.len() / width;
    let mut spread = vec![0.0; pixels.len()];
    for (y, sums) in spread.chunks_exact_mut(width).enumerate() {
        let near = y.saturating_sub(reach)..(y + reach + 1).min(height);
        for line in pixels[near.start * width..near.end * width].chunks_exact(width) {
            for (sum, pixel) in sums.iter_mut().zip(line) {
                *sum += pixel / count(2 * reach + 1);
            }
        }
    }
    spread
}

#[allow(clippy::cast_precision_loss)] // a few pixels
const fn count(pixels: usize) -> f32 {
    pixels as f32
}

/// How much letters cover each pixel of the visible part of `area`: `size` pixels from `start`.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // sizes of pictures
fn cover(
    font: &FontRef<'_>,
    text: &str,
    line_height: f64,
    area: Area,
    start: [usize; 2],
    size: [usize; 2],
) -> Vec<f32> {
    let mut covered = vec![0.0; size[0] * size[1]];
    let wanted = line_height as f32;
    let longest = text
        .lines()
        .map(|line| write_line(font, line, wanted, |_, _| {}))
        .fold(0.0, f32::max);
    let height = wanted * (area.width as f32 / longest).min(1.0);
    let ascent = font.as_scaled(PxScale::from(height)).ascent();
    for (number, line) in text.lines().enumerate() {
        let baseline = area.top as f32 + ascent + number as f32 * height;
        write_line(font, line, height, |mut glyph, advance| {
            glyph.position = ab_glyph::point(area.left as f32 + advance, baseline);
            let Some(outline) = font.outline_glyph(glyph) else {
                return;
            };
            let corner = outline.px_bounds().min;
            let corner = [corner.x as i64, corner.y as i64];
            outline.draw(|x, y, amount| {
                let place = |corner: i64, offset: u32, start: usize, size: usize| {
                    usize::try_from(corner + i64::from(offset))
                        .ok()?
                        .checked_sub(start)
                        .filter(|place| *place < size)
                };
                let column = place(corner[0], x, start[0], size[0]);
                let row = place(corner[1], y, start[1], size[1]);
                if let (Some(column), Some(row)) = (column, row) {
                    covered[row * size[0] + column] += amount;
                }
            });
        });
    }
    covered
}

/// Gives each letter of a line and how far it is from its start; answers how long the line is. What the
/// font does not have is left out.
fn write_line(
    font: &FontRef<'_>,
    line: &str,
    height: f32,
    mut each: impl FnMut(ab_glyph::Glyph, f32),
) -> f32 {
    let scaled = font.as_scaled(PxScale::from(height));
    let mut advance = 0.0;
    let mut before = None;
    for letter in line.chars() {
        let id = font.glyph_id(letter);
        if id.0 == 0 {
            continue;
        }
        if let Some(before) = before {
            advance += scaled.kern(before, id);
        }
        each(id.with_scale(height), advance);
        advance += scaled.h_advance(id);
        before = Some(id);
    }
    advance
}
