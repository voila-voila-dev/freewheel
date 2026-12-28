//! One layer of a scene.

use super::{Placement, Source};
use crate::json::{Fields, Json, JsonError};

/// One layer: something to show, somewhere, more or less see-through, more or less loud.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// What people call it.
    pub name: String,
    /// What it shows.
    pub source: Source,
    /// Where.
    pub placement: Placement,
    /// A hidden layer is neither seen nor heard.
    pub visible: bool,
    /// From 0, invisible, to 1, solid.
    pub opacity: f64,
    /// How loud its sound is, if it has one: 0 silent, 1 as it comes, [`LOUDEST`](Self::LOUDEST) at most.
    pub volume: f64,
}

impl Layer {
    /// The largest [`volume`](Self::volume): about +12 dB.
    pub const LOUDEST: f64 = 4.0;

    pub(crate) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let layer = Self {
            name: fields.text("name")?,
            source: Source::read(fields.object("source")?)?,
            placement: Placement::read(fields.object("placement")?)?,
            visible: fields.boolean("visible")?,
            opacity: fields.number("opacity", 0.0, 1.0)?,
            volume: fields.number("volume", 0.0, Self::LOUDEST)?,
        };
        fields.finish()?;
        Ok(layer)
    }

    pub(crate) fn to_json(&self) -> Json {
        Json::object([
            ("name", Json::text(&self.name)),
            ("source", self.source.to_json()),
            ("placement", self.placement.to_json()),
            ("visible", Json::Boolean(self.visible)),
            ("opacity", Json::Number(self.opacity)),
            ("volume", Json::Number(self.volume)),
        ])
    }
}
