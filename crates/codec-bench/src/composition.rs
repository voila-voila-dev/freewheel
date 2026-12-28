//! A first composition of a scene, to know what it costs. Step 3 writes the studio's own.

use crate::Picture;

/// A picture with transparency, laid at an even position.
#[derive(Debug, Clone)]
pub struct Overlay {
    picture: Picture,
    /// One opacity per luma sample, then one per chroma sample.
    opacity: [Vec<u8>; 2],
    left: usize,
    top: usize,
}

impl Overlay {
    /// `picture` laid with its top left corner at `left`, `top` (rounded down to even), each
    /// pixel's opacity (0 to 255) given by `opacity(x, y)`.
    #[must_use]
    pub fn new(
        picture: Picture,
        left: usize,
        top: usize,
        opacity: impl Fn(usize, usize) -> u8,
    ) -> Self {
        let sample = |plane: usize, step: usize| {
            let (width, height) = picture.plane_size(plane);
            (0..height)
                .flat_map(|y| (0..width).map(move |x| (x * step, y * step)))
                .map(|(x, y)| opacity(x, y))
                .collect()
        };
        Self {
            opacity: [sample(0, 1), sample(1, 2)],
            left: left & !1,
            top: top & !1,
            picture,
        }
    }
}

/// Composes scenes of one size: the camera, scaled, then overlays.
#[derive(Debug, Clone)]
pub struct Composition {
    canvas: Picture,
}

/// Fixed-point positions: 8 bits of fraction, the weight of the next sample.
const FRACTION_BITS: usize = 8;
const ONE: usize = 1 << FRACTION_BITS;

impl Composition {
    /// A black canvas.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            canvas: Picture::black(width, height),
        }
    }

    /// Lays `camera` over the whole canvas, scaled if it has another size, then each overlay.
    pub fn compose(&mut self, camera: &Picture, overlays: &[Overlay]) -> &Picture {
        for plane in 0..3 {
            let source_size = camera.plane_size(plane);
            let size = self.canvas.plane_size(plane);
            let source = camera.planes()[plane];
            let planes = self.canvas.planes_mut();
            let target = &mut *planes[plane];
            if source_size == size {
                target.copy_from_slice(source);
            } else {
                scale(source, source_size, target, size);
            }
        }
        for overlay in overlays {
            self.lay(overlay);
        }
        &self.canvas
    }

    fn lay(&mut self, overlay: &Overlay) {
        for plane in 0..3 {
            let divisor = if plane == 0 { 1 } else { 2 };
            let (width, _) = overlay.picture.plane_size(plane);
            let (canvas_width, _) = self.canvas.plane_size(plane);
            let left = overlay.left / divisor;
            if width == 0 || left >= canvas_width {
                continue;
            }
            let opacity = &overlay.opacity[plane.min(1)];
            let source = overlay.picture.planes()[plane];
            let planes = self.canvas.planes_mut();
            for ((row, samples), opacities) in planes[plane]
                .chunks_exact_mut(canvas_width)
                .skip(overlay.top / divisor)
                .zip(source.chunks_exact(width))
                .zip(opacity.chunks_exact(width))
            {
                for ((under, over), opacity) in row[left..].iter_mut().zip(samples).zip(opacities) {
                    *under = blend(*under, *over, *opacity);
                }
            }
        }
    }
}

/// `over` at `opacity` / 255 on `under`, rounded.
fn blend(under: u8, over: u8, opacity: u8) -> u8 {
    let sum =
        u16::from(over) * u16::from(opacity) + u16::from(under) * u16::from(255 - opacity) + 128;
    // Exact division by 255 of a 16-bit product.
    ((sum + (sum >> 8)) >> 8).to_le_bytes()[0]
}

/// Bilinear scaling of one plane.
fn scale(
    source: &[u8],
    (source_width, source_height): (usize, usize),
    target: &mut [u8],
    (width, height): (usize, usize),
) {
    if source_width == 0 || source_height == 0 || width == 0 {
        return;
    }
    let weigh = |a: usize, b: usize, weight: usize| a * (ONE - weight) + b * weight;
    for (y, row) in target.chunks_exact_mut(width).enumerate() {
        let position = y * source_height * ONE / height;
        let line = |at: usize| {
            let start = at.min(source_height - 1) * source_width;
            &source[start..start + source_width]
        };
        let (above, below) = (
            line(position >> FRACTION_BITS),
            line((position >> FRACTION_BITS) + 1),
        );
        let down = position % ONE;
        for (x, sample) in row.iter_mut().enumerate() {
            let position = x * source_width * ONE / width;
            let (at, right) = (position >> FRACTION_BITS, position % ONE);
            let next = (at + 1).min(source_width - 1);
            let top = weigh(above[at].into(), above[next].into(), right);
            let bottom = weigh(below[at].into(), below[next].into(), right);
            let mixed = (weigh(top, bottom, down) + ONE * ONE / 2) >> (2 * FRACTION_BITS);
            *sample = mixed.to_le_bytes()[0];
        }
    }
}
