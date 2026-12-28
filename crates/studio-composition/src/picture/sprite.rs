//! What does not move, made once and laid on every picture.

use studio::scene::{Color, Crop};

use super::area::Area;
use super::axis::{Axis, WEIGHT_BITS};
use super::blend::blend_each;
use super::scaler::axes;
use super::yuv::{to_byte, yuv};
use super::{Picture, RgbaImage};

/// A layer ready to lay: its samples and their opacity, where they go, only where something shows.
#[derive(Debug, Clone, Default)]
pub struct Sprite {
    left: usize,
    top: usize,
    width: usize,
    planes: [Vec<u8>; 3],
    /// One opacity per luma sample, then one per chroma sample.
    opacities: [Vec<u8>; 2],
}

/// Red, green, blue and opacity from 0 to 1, the colours already multiplied by the opacity: the only
/// form in which pixels can be mixed without dark edges.
type Pixel = [f32; 4];

/// How much letters cover each pixel, and their shadow, which can be empty.
pub struct Covered {
    pub letters: Vec<f32>,
    pub shadow: Vec<f32>,
}

/// The visible part of a layer, before it becomes a sprite. Its place and its size are even.
struct Visible {
    left: usize,
    top: usize,
    width: usize,
    pixels: Vec<Pixel>,
}

impl Sprite {
    /// One colour everywhere in `area`.
    pub fn color(color: Color, area: Area, opacity: f64, target: [usize; 2]) -> Self {
        let Color([red, green, blue]) = color;
        let pixel = [[red, green, blue, u8::MAX]];
        RgbaImage::new(1, 1, pixel.to_vec()).map_or_else(Self::default, |image| {
            Self::image(&image, &Crop::default(), area, opacity, target)
        })
    }

    /// A picture, cut and scaled.
    pub fn image(
        image: &RgbaImage,
        crop: &Crop,
        area: Area,
        opacity: f64,
        target: [usize; 2],
    ) -> Self {
        let size = image.size();
        let Some([across, down]) = axes(size, crop, 1.0, area, target) else {
            return Self::default();
        };
        let weight_of = |weight: u16| f32::from(weight) / f32::from(1u16 << WEIGHT_BITS);
        // Across first, only the lines that are used, then down.
        let first_line = down.samples().map(|(start, _)| start).min().unwrap_or(0);
        let last_line = down.samples().map(|(start, _)| start).max().unwrap_or(0) + down.taps();
        let mut lines: Vec<Pixel> = Vec::with_capacity((last_line - first_line) * across.len());
        for line in image.pixels()[first_line * size[0]..last_line * size[0]].chunks_exact(size[0])
        {
            for (start, weights) in across.samples() {
                let mut sum = [0.0; 4];
                for (pixel, weight) in line[start..].iter().zip(weights) {
                    add(&mut sum, premultiplied(*pixel), weight_of(*weight));
                }
                lines.push(sum);
            }
        }
        let mut pixels = vec![[0.0; 4]; across.len() * down.len()];
        for (row, (start, weights)) in pixels.chunks_exact_mut(across.len()).zip(down.samples()) {
            let used = lines.chunks_exact(across.len()).skip(start - first_line);
            for (line, weight) in used.zip(weights) {
                for (sum, pixel) in row.iter_mut().zip(line) {
                    add(sum, *pixel, weight_of(*weight));
                }
            }
        }
        Self::from_visible(&Visible::of(&across, &down, pixels), opacity)
    }

    /// Letters, and their shadow under them if they have one: how much they cover each pixel of the visible
    /// part of `area` is asked for its first column and line, and its width and height.
    pub fn letters(
        color: Color,
        area: Area,
        opacity: f64,
        target: [usize; 2],
        cover: impl FnOnce([usize; 2], [usize; 2]) -> Covered,
    ) -> Self {
        let whole = [1, 1];
        let Some([across, down]) = axes(whole, &Crop::default(), 1.0, area, target) else {
            return Self::default();
        };
        let Color(color) = color;
        let color = color.map(|part| f32::from(part) / 255.0);
        let covered = cover([across.first(), down.first()], [across.len(), down.len()]);
        let shadows = covered.shadow.into_iter().chain(core::iter::repeat(0.0));
        let pixels = covered.letters.into_iter().zip(shadows);
        let pixels = pixels.map(|(letter, shadow)| {
            let letter = letter.clamp(0.0, 1.0);
            let [red, green, blue] = color.map(|part| part * letter);
            [red, green, blue, letter + (1.0 - letter) * shadow]
        });
        Self::from_visible(&Visible::of(&across, &down, pixels.collect()), opacity)
    }

    #[allow(clippy::cast_possible_truncation)] // from 0 to 1
    fn from_visible(visible: &Visible, opacity: f64) -> Self {
        let opacity = opacity as f32;
        let Some(([left, right], [top, bottom])) = visible.bounds() else {
            return Self::default();
        };
        let mut sprite = Self {
            left: visible.left + left,
            top: visible.top + top,
            width: right - left,
            ..Self::default()
        };
        let at = |x: usize, y: usize| visible.pixels[y * visible.width + x];
        for y in top..bottom {
            for x in left..right {
                let (color, covered) = straight(at(x, y));
                sprite.planes[0].push(yuv(color)[0]);
                sprite.opacities[0].push(to_byte(covered * opacity * 255.0));
            }
        }
        for y in (top..bottom).step_by(2) {
            for x in (left..right).step_by(2) {
                let mut sum = [0.0; 4];
                for (x, y) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                    add(&mut sum, at(x, y), 0.25);
                }
                let (color, covered) = straight(sum);
                let [_, cb, cr] = yuv(color);
                sprite.planes[1].push(cb);
                sprite.planes[2].push(cr);
                sprite.opacities[1].push(to_byte(covered * opacity * 255.0));
            }
        }
        sprite
    }

    /// Lays it on a picture of the size it was made for.
    pub fn lay(&self, canvas: &mut Picture) {
        if self.width == 0 {
            return;
        }
        let widths = [0, 1, 2].map(|plane| canvas.plane_size(plane).0);
        let targets = canvas.planes_mut();
        for (plane, (target, canvas_width)) in targets.into_iter().zip(widths).enumerate() {
            let step = if plane == 0 { 1 } else { 2 };
            let (left, width) = (self.left / step, self.width / step);
            let samples = self.planes[plane].chunks_exact(width);
            let opacities = self.opacities[plane.min(1)].chunks_exact(width);
            for ((row, samples), opacities) in target
                .chunks_exact_mut(canvas_width)
                .skip(self.top / step)
                .zip(samples)
                .zip(opacities)
            {
                blend_each(&mut row[left..left + width], samples, opacities);
            }
        }
    }
}

impl Visible {
    fn of(across: &Axis, down: &Axis, pixels: Vec<Pixel>) -> Self {
        Self {
            left: across.first(),
            top: down.first(),
            width: across.len(),
            pixels,
        }
    }

    /// The columns and the lines where something shows, even; `None` when nothing does.
    fn bounds(&self) -> Option<([usize; 2], [usize; 2])> {
        let shows = |pixel: &Pixel| pixel[3] > 0.0;
        let mut columns = [usize::MAX, 0];
        let mut lines = [usize::MAX, 0];
        for (y, line) in self.pixels.chunks_exact(self.width).enumerate() {
            let Some(first) = line.iter().position(shows) else {
                continue;
            };
            let last = line.iter().rposition(shows).unwrap_or(first);
            columns = [columns[0].min(first), columns[1].max(last)];
            lines = [lines[0].min(y), y];
        }
        let even = |[first, last]: [usize; 2]| [first & !1, (last | 1) + 1];
        (columns[0] != usize::MAX).then(|| (even(columns), even(lines)))
    }
}

fn premultiplied([red, green, blue, opacity]: [u8; 4]) -> Pixel {
    let opacity = f32::from(opacity) / 255.0;
    let [red, green, blue] = [red, green, blue].map(|part| f32::from(part) / 255.0 * opacity);
    [red, green, blue, opacity]
}

fn straight([red, green, blue, opacity]: Pixel) -> ([f32; 3], f32) {
    if opacity <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    ([red, green, blue].map(|part| part / opacity), opacity)
}

fn add(sum: &mut Pixel, pixel: Pixel, weight: f32) {
    for (sum, part) in sum.iter_mut().zip(pixel) {
        *sum += part * weight;
    }
}
