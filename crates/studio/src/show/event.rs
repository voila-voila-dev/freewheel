//! What can happen during a show.

use super::references::{kind_of, known, unique};
use super::{List, ValueKind, ValueSlot};
use crate::Id;
use crate::json::{Fields, Json, JsonError};

/// Something that can happen, said by a button or by a program: the studio does not care which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventKind {
    /// What programs call it.
    pub id: Id,
    /// What people call it: the button's text.
    pub name: String,
    /// What must be said with it.
    pub details: Vec<Detail>,
}

/// One thing to say with an event. For its cues, it replaces the value of the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    /// The value it replaces.
    pub value: Id,
    /// The list it must be an entry of, whose values it brings too; `None` for anything.
    pub list: Option<Id>,
}

impl EventKind {
    pub(super) fn read(
        mut fields: Fields,
        slots: &[ValueSlot],
        lists: &[List],
    ) -> Result<Self, JsonError> {
        let details = fields
            .list("details")?
            .into_iter()
            .map(|(path, value)| Detail::read(Fields::of(value, path)?, slots, lists))
            .collect::<Result<Vec<_>, _>>()?;
        unique(
            details.iter().map(|detail| &detail.value),
            &fields.path("details"),
            "value",
        )?;
        let event = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            details,
        };
        fields.finish()?;
        Ok(event)
    }

    pub(super) fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            (
                "details",
                Json::Array(self.details.iter().map(Detail::to_json).collect()),
            ),
        ])
    }
}

impl Detail {
    fn read(mut fields: Fields, slots: &[ValueSlot], lists: &[List]) -> Result<Self, JsonError> {
        let value = Id::read(&mut fields, "value")?;
        let kind = kind_of(slots, &value, &fields.path("value"))?;
        let list = match fields.take("list")? {
            Json::Null => None,
            Json::Text(text) => {
                let list = Id::read_text(&text, &fields.path("list"))?;
                let ids = lists.iter().map(|list| &list.id);
                known(ids, &list, "list", &fields.path("list"))?;
                if kind != ValueKind::Text {
                    return Err(fields.error("value", "must be a text, to name an entry of a list"));
                }
                Some(list)
            }
            _ => return Err(fields.error("list", "must be a text, or null")),
        };
        fields.finish()?;
        Ok(Self { value, list })
    }

    fn to_json(&self) -> Json {
        let list = self
            .list
            .as_ref()
            .map_or(Json::Null, |list| Json::text(list.as_str()));
        Json::object([("value", Json::text(self.value.as_str())), ("list", list)])
    }
}
