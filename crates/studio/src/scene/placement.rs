//! Where a layer goes, and how it is turned and cut.

use crate::json::{Fields, Json, JsonError};

/// The farthest a layer goes from the picture's top left corner, and the largest it gets, in pixels.
pub const MOST_PIXELS: f64 = 16_384.0;

/// A layer's place, in the canvas's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// From the left edge to the layer's.
    pub x: f64,
    /// From the top edge to the layer's.
    pub y: f64,
    /// Width shown, whatever the source's.
    pub width: f64,
    /// Height shown, whatever the source's.
    pub height: f64,
    /// Clockwise, around the layer's top left corner, in degrees from -360 to 360.
    pub rotation_degrees: f64,
    /// What is cut from the source before it is given that size.
    pub crop: Crop,
}

/// Pixels of the source left out at each edge.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Crop {
    /// At the left.
    pub left: f64,
    /// At the top.
    pub top: f64,
    /// At the right.
    pub right: f64,
    /// At the bottom.
    pub bottom: f64,
}

impl Placement {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let mut crop = fields.object("crop")?;
        let placement = Self {
            x: fields.number("x", -MOST_PIXELS, MOST_PIXELS)?,
            y: fields.number("y", -MOST_PIXELS, MOST_PIXELS)?,
            width: fields.number("width", 1.0, MOST_PIXELS)?,
            height: fields.number("height", 1.0, MOST_PIXELS)?,
            rotation_degrees: fields.number("rotationDegrees", -360.0, 360.0)?,
            crop: Crop {
                left: crop.number("left", 0.0, MOST_PIXELS)?,
                top: crop.number("top", 0.0, MOST_PIXELS)?,
                right: crop.number("right", 0.0, MOST_PIXELS)?,
                bottom: crop.number("bottom", 0.0, MOST_PIXELS)?,
            },
        };
        crop.finish()?;
        fields.finish()?;
        Ok(placement)
    }

    pub(super) fn to_json(self) -> Json {
        Json::object([
            ("x", Json::Number(self.x)),
            ("y", Json::Number(self.y)),
            ("width", Json::Number(self.width)),
            ("height", Json::Number(self.height)),
            ("rotationDegrees", Json::Number(self.rotation_degrees)),
            (
                "crop",
                Json::object([
                    ("left", Json::Number(self.crop.left)),
                    ("top", Json::Number(self.crop.top)),
                    ("right", Json::Number(self.crop.right)),
                    ("bottom", Json::Number(self.crop.bottom)),
                ]),
            ),
        ])
    }
}
