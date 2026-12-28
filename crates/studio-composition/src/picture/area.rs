//! Where a layer falls on an output's picture.

use studio::scene::Placement;

/// A rectangle of whole pixels, all even: video holds one colour for two pixels each way. It can go
/// beyond the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: i64,
    pub top: i64,
    pub width: i64,
    pub height: i64,
}

/// How a scene is laid on an output: whole, as large as possible, in the middle.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub scale: f64,
    left: f64,
    top: f64,
}

impl Fit {
    pub fn new(scene: [u32; 2], output: [u32; 2]) -> Self {
        let [scene_width, scene_height] = scene.map(f64::from);
        let [width, height] = output.map(f64::from);
        let scale = (width / scene_width).min(height / scene_height);
        Self {
            scale,
            left: (width - scene_width * scale) / 2.0,
            top: (height - scene_height * scale) / 2.0,
        }
    }

    pub fn area(&self, placement: &Placement) -> Area {
        let edges = |start: f64, offset: f64, length: f64| {
            let first = even(offset + start * self.scale);
            let last = even(offset + (start + length) * self.scale);
            // A thin line stays visible.
            (first, (last - first).max(2))
        };
        let (left, width) = edges(placement.x, self.left, placement.width);
        let (top, height) = edges(placement.y, self.top, placement.height);
        Area {
            left,
            top,
            width,
            height,
        }
    }
}

#[allow(clippy::cast_possible_truncation)] // a show's sizes and places are small
fn even(position: f64) -> i64 {
    (position / 2.0).round() as i64 * 2
}

impl Area {
    /// Its place on the planes that hold one colour for two pixels.
    pub const fn halved(self) -> Self {
        Self {
            left: self.left / 2,
            top: self.top / 2,
            width: self.width / 2,
            height: self.height / 2,
        }
    }
}
