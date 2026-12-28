//! What a layer shows.

use super::{Color, SceneId};
use crate::json::{Fields, Json, JsonError};

/// What a layer shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// The live picture, from whichever way in is on air.
    Camera,
    /// A still picture, from a file.
    Picture {
        /// Its name in the studio's media folder.
        file: String,
    },
    /// A video, played again from its start when it ends.
    Video {
        /// Its name in the studio's media folder.
        file: String,
    },
    /// A text.
    Text {
        /// What it says.
        text: String,
        /// How it looks.
        lettering: Lettering,
    },
    /// Live data, kept up to date.
    Info {
        /// Which.
        info: Info,
        /// How it looks.
        lettering: Lettering,
    },
    /// One colour.
    Color(Color),
    /// Another scene, as one layer.
    Scene(SceneId),
}

/// Live data a layer can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Info {
    /// How long the live has lasted.
    Time,
    /// Distance covered.
    Distance,
    /// Current speed.
    Speed,
}

/// How a text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lettering {
    /// Height of the letters, in pixels of the canvas.
    pub size: f64,
    /// Their colour.
    pub color: Color,
}

const LARGEST_LETTERS: f64 = 1024.0;
const LONGEST_TEXT_BYTES: usize = 4096;

impl Info {
    const ALL: [(&'static str, Self); 3] = [
        ("time", Self::Time),
        ("distance", Self::Distance),
        ("speed", Self::Speed),
    ];

    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, info)| *info == self)
            .map_or("", |(name, _)| name)
    }
}

impl Lettering {
    fn read(fields: &mut Fields) -> Result<Self, JsonError> {
        Ok(Self {
            size: fields.number("size", 1.0, LARGEST_LETTERS)?,
            color: read_color(fields)?,
        })
    }
}

fn read_color(fields: &mut Fields) -> Result<Color, JsonError> {
    let text = fields.text("color")?;
    Color::parse(&text).ok_or_else(|| fields.error("color", "must be written #rrggbb"))
}

/// The name of a file in the media folder: never a path, which could lead out of it.
pub(super) fn read_file(fields: &mut Fields) -> Result<String, JsonError> {
    let file = fields.text("file")?;
    let plain = !file.is_empty()
        && !file.starts_with('.')
        && !file.contains(['/', '\\'])
        && !file.contains(char::is_control);
    if plain {
        Ok(file)
    } else {
        Err(fields.error("file", "must be the name of a file in the media folder"))
    }
}

pub(super) fn read_scene_id(fields: &mut Fields, name: &str) -> Result<SceneId, JsonError> {
    let text = fields.text(name)?;
    SceneId::new(&text).ok_or_else(|| {
        fields.error(
            name,
            "must be 1 to 64 lower-case letters, digits and dashes",
        )
    })
}

impl Source {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let kind = fields.text("kind")?;
        let source = match kind.as_str() {
            "camera" => Self::Camera,
            "picture" => Self::Picture {
                file: read_file(&mut fields)?,
            },
            "video" => Self::Video {
                file: read_file(&mut fields)?,
            },
            "text" => {
                let text = fields.text("text")?;
                if text.len() > LONGEST_TEXT_BYTES {
                    return Err(fields.error("text", "is too long"));
                }
                Self::Text {
                    text,
                    lettering: Lettering::read(&mut fields)?,
                }
            }
            "info" => {
                let name = fields.text("info")?;
                let info = Info::ALL
                    .iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, info)| *info)
                    .ok_or_else(|| fields.error("info", "must be time, distance or speed"))?;
                Self::Info {
                    info,
                    lettering: Lettering::read(&mut fields)?,
                }
            }
            "color" => Self::Color(read_color(&mut fields)?),
            "scene" => Self::Scene(read_scene_id(&mut fields, "scene")?),
            _ => {
                return Err(fields.error(
                    "kind",
                    "must be camera, picture, video, text, info, color or scene",
                ));
            }
        };
        fields.finish()?;
        Ok(source)
    }

    pub(super) fn to_json(&self) -> Json {
        let lettered = |kind: &str, (name, value): (&str, &str), lettering: &Lettering| {
            Json::object([
                ("kind", Json::text(kind)),
                (name, Json::text(value)),
                ("size", Json::Number(lettering.size)),
                ("color", Json::Text(lettering.color.to_string())),
            ])
        };
        let one = |kind: &str, name: &str, value: String| {
            Json::object([("kind", Json::text(kind)), (name, Json::Text(value))])
        };
        match self {
            Self::Camera => Json::object([("kind", Json::text("camera"))]),
            Self::Picture { file } => one("picture", "file", file.clone()),
            Self::Video { file } => one("video", "file", file.clone()),
            Self::Text { text, lettering } => lettered("text", ("text", text), lettering),
            Self::Info { info, lettering } => lettered("info", ("info", info.name()), lettering),
            Self::Color(color) => one("color", "color", color.to_string()),
            Self::Scene(scene) => one("scene", "scene", scene.to_string()),
        }
    }
}
