//! Named values, given from outside and shown by layers.

use std::sync::Arc;

use crate::Id;
use crate::json::{Fields, Json, JsonError};
use crate::scene::{FILE_RULE, LONGEST_TEXT_BYTES, MediaFile};

/// The largest number a value holds, and the smallest once negated.
pub const MOST_NUMBER: f64 = 1e12;

/// What a value holds. Copying one allocates nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A text.
    Text(Arc<str>),
    /// A number, from -[`MOST_NUMBER`] to [`MOST_NUMBER`].
    Number(f64),
    /// A picture or a sound of the media folder, or none.
    File(Option<MediaFile>),
}

/// What a value can hold: always the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// [`Value::Text`]
    Text,
    /// [`Value::Number`]
    Number,
    /// [`Value::File`]
    File,
}

/// A value the show has.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueSlot {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// People change it from the control room, not only programs.
    pub by_hand: bool,
    /// What it holds until somebody or something changes it. It also says its kind.
    pub start: Value,
}

impl Value {
    /// A text; `None` when it is too long.
    #[must_use]
    pub fn text(text: &str) -> Option<Self> {
        (text.len() <= LONGEST_TEXT_BYTES).then(|| Self::Text(text.into()))
    }

    /// A number; `None` when it is out of range.
    #[must_use]
    pub fn number(number: f64) -> Option<Self> {
        (-MOST_NUMBER..=MOST_NUMBER)
            .contains(&number)
            .then_some(Self::Number(number))
    }

    /// What it holds.
    #[must_use]
    pub const fn kind(&self) -> ValueKind {
        match self {
            Self::Text(_) => ValueKind::Text,
            Self::Number(_) => ValueKind::Number,
            Self::File(_) => ValueKind::File,
        }
    }

    /// Whether it respects the limits, however it was made.
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            Self::Text(text) => text.len() <= LONGEST_TEXT_BYTES,
            Self::Number(number) => (-MOST_NUMBER..=MOST_NUMBER).contains(number),
            Self::File(_) => true,
        }
    }

    /// Reads what a value of this kind holds.
    pub(crate) fn read(kind: ValueKind, json: Json, place: &str) -> Result<Self, JsonError> {
        let error = |problem| JsonError::new(place, problem);
        match (kind, json) {
            (ValueKind::Text, Json::Text(text)) => {
                Self::text(&text).ok_or_else(|| error("is too long"))
            }
            (ValueKind::Text, _) => Err(error("must be a text")),
            (ValueKind::Number, Json::Number(number)) => {
                Self::number(number).ok_or_else(|| error("is too large"))
            }
            (ValueKind::Number, _) => Err(error("must be a number")),
            (ValueKind::File, Json::Null) => Ok(Self::File(None)),
            (ValueKind::File, Json::Text(name)) => MediaFile::new(&name)
                .map(|file| Self::File(Some(file)))
                .ok_or_else(|| error(FILE_RULE)),
            (ValueKind::File, _) => Err(error("must be the name of a file, or null")),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Text(text) => Json::text(text),
            Self::Number(number) => Json::Number(*number),
            Self::File(None) => Json::Null,
            Self::File(Some(file)) => Json::text(file.as_str()),
        }
    }
}

impl ValueKind {
    const ALL: [(&'static str, Self); 3] = [
        ("text", Self::Text),
        ("number", Self::Number),
        ("file", Self::File),
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::File => "file",
        }
    }
}

impl ValueSlot {
    pub(super) fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let name = fields.text("kind")?;
        let kind = ValueKind::ALL
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, kind)| *kind)
            .ok_or_else(|| fields.error("kind", "must be text, number or file"))?;
        let slot = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            by_hand: fields.boolean("byHand")?,
            start: Value::read(kind, fields.take("start")?, &fields.path("start"))?,
        };
        fields.finish()?;
        Ok(slot)
    }

    pub(super) fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("kind", Json::text(self.start.kind().name())),
            ("byHand", Json::Boolean(self.by_hand)),
            ("start", self.start.to_json()),
        ])
    }
}
