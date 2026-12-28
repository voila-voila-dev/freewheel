//! Where pictures go.

use crate::Id;
use crate::json::{Fields, Json, JsonError};
use crate::scene::Layer;

/// The largest width and height of a scene or an output, in pixels.
pub const LARGEST_SIDE: u32 = 4096;
const SMALLEST_SIDE: u32 = 16;

/// One picture and its sound going somewhere, with a scene on air of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// Width and height of its picture, in pixels, both even.
    pub size: [u32; 2],
    /// How loud everything is there, as [`Layer::volume`]: 0 for an output without sound.
    pub volume: f64,
    /// What it shows.
    pub scenes: OutputScenes,
}

/// Which scenes an output shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputScenes {
    /// Its own.
    Own {
        /// The scene a live begins with.
        first: Id,
        /// Shown by itself while a camera the scene needs is away.
        waiting: Id,
        /// Shows and plays nothing of any camera, whatever happens.
        private: Id,
    },
    /// Those of another output, at the same instant.
    SameAs(Id),
}

pub(crate) fn read_size(fields: &mut Fields) -> Result<[u32; 2], JsonError> {
    let mut side = |name| {
        let side = fields.whole(name, SMALLEST_SIDE, LARGEST_SIDE)?;
        // Video holds one colour for two pixels each way.
        if side % 2 == 0 {
            Ok(side)
        } else {
            Err(fields.error(name, "must be even"))
        }
    };
    Ok([side("width")?, side("height")?])
}

pub(crate) fn size_to_json(size: [u32; 2]) -> [Json; 2] {
    size.map(|side| Json::Number(f64::from(side)))
}

impl Output {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let output = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            size: read_size(&mut fields)?,
            volume: fields.number("volume", 0.0, Layer::LOUDEST)?,
            scenes: OutputScenes::read(fields.object("scenes")?)?,
        };
        fields.finish()?;
        Ok(output)
    }

    pub(super) fn to_json(&self) -> Json {
        let [width, height] = size_to_json(self.size);
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("width", width),
            ("height", height),
            ("volume", Json::Number(self.volume)),
            ("scenes", self.scenes.to_json()),
        ])
    }
}

impl OutputScenes {
    fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let scenes = match fields.text("kind")?.as_str() {
            "own" => Self::Own {
                first: Id::read(&mut fields, "first")?,
                waiting: Id::read(&mut fields, "waiting")?,
                private: Id::read(&mut fields, "private")?,
            },
            "sameAs" => Self::SameAs(Id::read(&mut fields, "output")?),
            _ => return Err(fields.error("kind", "must be own or sameAs")),
        };
        fields.finish()?;
        Ok(scenes)
    }

    fn to_json(&self) -> Json {
        match self {
            Self::Own {
                first,
                waiting,
                private,
            } => Json::object([
                ("kind", Json::text("own")),
                ("first", Json::text(first.as_str())),
                ("waiting", Json::text(waiting.as_str())),
                ("private", Json::text(private.as_str())),
            ]),
            Self::SameAs(output) => Json::object([
                ("kind", Json::text("sameAs")),
                ("output", Json::text(output.as_str())),
            ]),
        }
    }
}
