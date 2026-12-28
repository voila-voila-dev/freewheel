//! One scene.

use super::{Layer, MediaFile};
use crate::Id;
use crate::json::{Fields, Json, JsonError};
use crate::show::{read_size, size_to_json};

/// What viewers see and hear at a given moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// Its width and height, in pixels: what its layers are placed in. An output, or the layer it is
    /// inside, shows it whole at its own size.
    pub size: [u32; 2],
    /// From the back to the front.
    pub layers: Vec<Layer>,
    /// Played over and over while the scene is on air.
    pub music: Option<Music>,
}

/// A sound file played in a loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Music {
    /// The file.
    pub file: MediaFile,
    /// How loud, as [`Layer::volume`].
    pub volume: f64,
}

impl Scene {
    pub(crate) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let music = match fields.optional_object("music")? {
            None => None,
            Some(mut music) => {
                let read = Music {
                    file: MediaFile::read(&mut music)?,
                    volume: music.number("volume", 0.0, Layer::LOUDEST)?,
                };
                music.finish()?;
                Some(read)
            }
        };
        let scene = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            size: read_size(&mut fields)?,
            layers: fields
                .list("layers")?
                .into_iter()
                .map(|(path, value)| Layer::read(Fields::of(value, path)?))
                .collect::<Result<_, _>>()?,
            music,
        };
        fields.finish()?;
        Ok(scene)
    }

    pub(crate) fn to_json(&self) -> Json {
        let music = self.music.as_ref().map_or(Json::Null, |music| {
            Json::object([
                ("file", Json::text(music.file.as_str())),
                ("volume", Json::Number(music.volume)),
            ])
        });
        let [width, height] = size_to_json(self.size);
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("width", width),
            ("height", height),
            (
                "layers",
                Json::Array(self.layers.iter().map(Layer::to_json).collect()),
            ),
            ("music", music),
        ])
    }
}
