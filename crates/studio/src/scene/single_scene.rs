//! One scene.

use super::source::{read_file, read_scene_id};
use super::{Layer, SceneId};
use crate::json::{Fields, Json, JsonError};

/// What viewers see and hear at a given moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// What programs call it.
    pub id: SceneId,
    /// What people call it.
    pub name: String,
    /// From the back to the front.
    pub layers: Vec<Layer>,
    /// Played over and over while the scene is on air.
    pub music: Option<Music>,
}

/// A sound file played in a loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Music {
    /// Its name in the studio's media folder.
    pub file: String,
    /// How loud, as [`Layer::volume`].
    pub volume: f64,
}

impl Scene {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let layers = fields.list("layers")?;
        let music = match fields.take("music")? {
            Json::Null => None,
            value => {
                let mut music = Fields::of(value, fields.path("music"))?;
                let read = Music {
                    file: read_file(&mut music)?,
                    volume: music.number("volume", 0.0, Layer::LOUDEST)?,
                };
                music.finish()?;
                Some(read)
            }
        };
        let scene = Self {
            id: read_scene_id(&mut fields, "id")?,
            name: fields.text("name")?,
            layers: layers
                .into_iter()
                .map(|(path, value)| Layer::read(Fields::of(value, path)?))
                .collect::<Result<_, _>>()?,
            music,
        };
        fields.finish()?;
        Ok(scene)
    }

    pub(super) fn to_json(&self) -> Json {
        let music = self.music.as_ref().map_or(Json::Null, |music| {
            Json::object([
                ("file", Json::text(&music.file)),
                ("volume", Json::Number(music.volume)),
            ])
        });
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            (
                "layers",
                Json::Array(self.layers.iter().map(Layer::to_json).collect()),
            ),
            ("music", music),
        ])
    }
}
