//! Lists an event looks things up in.

use super::references::kind_of;
use super::{Value, ValueSlot};
use crate::Id;
use crate::json::{Fields, Json, JsonError};

/// Things of the same sort, each with what the values become when an event names it.
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// What is in it.
    pub entries: Vec<Entry>,
}

/// One thing of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What an event calls it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// What each of these values is, for the cues of an event that names this entry.
    pub values: Vec<(Id, Value)>,
}

impl List {
    pub(super) fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let list = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            entries: fields
                .list("entries")?
                .into_iter()
                .map(|(path, value)| Entry::read(Fields::of(value, path)?, slots))
                .collect::<Result<_, _>>()?,
        };
        fields.finish()?;
        Ok(list)
    }

    pub(super) fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            (
                "entries",
                Json::Array(self.entries.iter().map(Entry::to_json).collect()),
            ),
        ])
    }
}

impl Entry {
    fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let values = fields
            .object("values")?
            .into_entries()
            .into_iter()
            .map(|(name, place, json)| {
                let id = Id::read_text(&name, &place)?;
                let value = Value::read(kind_of(slots, &id, &place)?, json, &place)?;
                Ok((id, value))
            })
            .collect::<Result<_, _>>()?;
        let entry = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            values,
        };
        fields.finish()?;
        Ok(entry)
    }

    fn to_json(&self) -> Json {
        let values = self
            .values
            .iter()
            .map(|(id, value)| (id.as_str().to_owned(), value.to_json()))
            .collect();
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("values", Json::Object(values)),
        ])
    }
}
