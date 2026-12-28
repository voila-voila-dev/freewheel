//! One camera.

use crate::Id;
use crate::json::{Fields, Json, JsonError};

/// A camera, and the ways its stream can come in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// Its ways in, the preferred one first. Each belongs to one camera only.
    pub inputs: Vec<Id>,
}

impl Camera {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let camera = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            inputs: fields
                .list("inputs")?
                .into_iter()
                .map(|(path, value)| match value {
                    Json::Text(text) => Id::read_text(&text, &path),
                    _ => Err(JsonError::new(path, "must be a text")),
                })
                .collect::<Result<_, _>>()?,
        };
        if camera.inputs.is_empty() {
            return Err(fields.error("inputs", "must have at least one"));
        }
        fields.finish()?;
        Ok(camera)
    }

    pub(super) fn to_json(&self) -> Json {
        let inputs = self.inputs.iter().map(|input| Json::text(input.as_str()));
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("inputs", Json::Array(inputs.collect())),
        ])
    }
}
