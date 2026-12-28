//! What a layer shows.

use super::{Color, MediaFile};
use crate::Id;
use crate::json::{Fields, Json, JsonError};

/// What a layer shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A camera's live picture and sound, from whichever way in it is on.
    Camera(Id),
    /// A still picture, from a file.
    Picture(MediaFile),
    /// The still picture whose file a value names; nothing while it names none.
    ValuePicture(Id),
    /// A video, played again from its start when it ends.
    Video(MediaFile),
    /// A text.
    Text {
        /// What it says.
        text: String,
        /// How it looks.
        lettering: Lettering,
    },
    /// A value of the show, kept up to date.
    Value {
        /// Which, and how it is written.
        value: ValueText,
        /// How it looks.
        lettering: Lettering,
    },
    /// One colour.
    Color(Color),
    /// Another scene, as one layer.
    Scene(Id),
}

/// How a value is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueText {
    /// The value.
    pub value: Id,
    /// Written before it.
    pub before: String,
    /// Written after it: a unit, for instance.
    pub after: String,
    /// Digits after a number's decimal point, 0 to [`MOST_DECIMALS`](Self::MOST_DECIMALS).
    pub decimals: u32,
}

/// How a text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lettering {
    /// Height of the letters, in pixels of the scene.
    pub size: f64,
    /// Their colour.
    pub color: Color,
    /// A soft dark shadow around them, to be read on any picture.
    pub shadow: bool,
}

const LARGEST_LETTERS: f64 = 1024.0;
pub(crate) const LONGEST_TEXT_BYTES: usize = 4096;

impl ValueText {
    /// The largest [`decimals`](Self::decimals).
    pub const MOST_DECIMALS: u32 = 3;

    fn read(fields: &mut Fields) -> Result<Self, JsonError> {
        Ok(Self {
            value: Id::read(fields, "value")?,
            before: read_text(fields, "before")?,
            after: read_text(fields, "after")?,
            decimals: fields.whole("decimals", 0, Self::MOST_DECIMALS)?,
        })
    }
}

impl Lettering {
    fn read(fields: &mut Fields) -> Result<Self, JsonError> {
        Ok(Self {
            size: fields.number("size", 1.0, LARGEST_LETTERS)?,
            color: read_color(fields)?,
            shadow: fields.boolean("shadow")?,
        })
    }

    fn to_json(self) -> [(&'static str, Json); 3] {
        [
            ("size", Json::Number(self.size)),
            ("color", Json::Text(self.color.to_string())),
            ("shadow", Json::Boolean(self.shadow)),
        ]
    }
}

fn read_color(fields: &mut Fields) -> Result<Color, JsonError> {
    let text = fields.text("color")?;
    Color::parse(&text).ok_or_else(|| fields.error("color", "must be written #rrggbb"))
}

fn read_text(fields: &mut Fields, name: &str) -> Result<String, JsonError> {
    let text = fields.text(name)?;
    if text.len() > LONGEST_TEXT_BYTES {
        return Err(fields.error(name, "is too long"));
    }
    Ok(text)
}

impl Source {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let kind = fields.text("kind")?;
        let source = match kind.as_str() {
            "camera" => Self::Camera(Id::read(&mut fields, "camera")?),
            "picture" => Self::Picture(MediaFile::read(&mut fields)?),
            "valuePicture" => Self::ValuePicture(Id::read(&mut fields, "value")?),
            "video" => Self::Video(MediaFile::read(&mut fields)?),
            "text" => Self::Text {
                text: read_text(&mut fields, "text")?,
                lettering: Lettering::read(&mut fields)?,
            },
            "value" => Self::Value {
                value: ValueText::read(&mut fields)?,
                lettering: Lettering::read(&mut fields)?,
            },
            "color" => Self::Color(read_color(&mut fields)?),
            "scene" => Self::Scene(Id::read(&mut fields, "scene")?),
            _ => {
                return Err(fields.error(
                    "kind",
                    "must be camera, picture, valuePicture, video, text, value, color or scene",
                ));
            }
        };
        fields.finish()?;
        Ok(source)
    }

    pub(super) fn to_json(&self) -> Json {
        let one = |kind: &str, name: &str, value: &str| {
            Json::object([("kind", Json::text(kind)), (name, Json::text(value))])
        };
        match self {
            Self::Camera(camera) => one("camera", "camera", camera.as_str()),
            Self::Picture(file) => one("picture", "file", file.as_str()),
            Self::ValuePicture(value) => one("valuePicture", "value", value.as_str()),
            Self::Video(file) => one("video", "file", file.as_str()),
            Self::Text { text, lettering } => {
                let [size, color, shadow] = lettering.to_json();
                Json::object([
                    ("kind", Json::text("text")),
                    ("text", Json::text(text)),
                    size,
                    color,
                    shadow,
                ])
            }
            Self::Value { value, lettering } => {
                let [size, color, shadow] = lettering.to_json();
                Json::object([
                    ("kind", Json::text("value")),
                    ("value", Json::text(value.value.as_str())),
                    ("before", Json::text(&value.before)),
                    ("after", Json::text(&value.after)),
                    ("decimals", Json::Number(f64::from(value.decimals))),
                    size,
                    color,
                    shadow,
                ])
            }
            Self::Color(color) => one("color", "color", &color.to_string()),
            Self::Scene(scene) => one("scene", "scene", scene.as_str()),
        }
    }
}
