//! What people and programs ask, as they say it.

use super::{Refusal, Studio};
use crate::Id;
use crate::json::{Fields, Json, JsonError};
use crate::show::{Show, Value, ValueKind};

/// One thing asked of the studio, by a page, a button or a program: they all say it the same way. Each
/// is a method of [`Studio`], which says what it does.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// [`Studio::start`]
    Start,
    /// [`Studio::stop`]
    Stop,
    /// [`Studio::choose`]
    Choose {
        /// Of which output.
        output: Id,
        /// The scene.
        scene: Id,
    },
    /// [`Studio::lock`]
    Lock {
        /// Which output.
        output: Id,
        /// Held, or let go.
        locked: bool,
    },
    /// [`Studio::hide`]
    Hide {
        /// Which output; `None` for every one.
        output: Option<Id>,
        /// *Private*, or no longer.
        private: bool,
    },
    /// [`Studio::mute`]
    Mute {
        /// Which output; `None` for every one.
        output: Option<Id>,
        /// Without sound, or with it again.
        muted: bool,
    },
    /// [`Studio::set_value`]
    Set {
        /// Which value.
        value: Id,
        /// What it holds from now on.
        to: Value,
    },
    /// [`Studio::event`]
    Event {
        /// What happened.
        event: Id,
        /// What is said with it.
        said: Vec<(Id, Value)>,
    },
}

impl Command {
    /// Reads a command, for this show: it says if a value holds a text or the name of a file.
    ///
    /// # Errors
    /// [`JsonError`] when it is not one. What it names may still be unknown to the show:
    /// [`Studio::obey`] says so.
    pub fn read(json: Json, show: &Show) -> Result<Self, JsonError> {
        let mut fields = Fields::of(json, "")?;
        let command = match fields.text("do")?.as_str() {
            "start" => Self::Start,
            "stop" => Self::Stop,
            "choose" => Self::Choose {
                output: Id::read(&mut fields, "output")?,
                scene: Id::read(&mut fields, "scene")?,
            },
            "lock" => Self::Lock {
                output: Id::read(&mut fields, "output")?,
                locked: fields.boolean("locked")?,
            },
            "hide" => Self::Hide {
                output: read_output(&mut fields)?,
                private: fields.boolean("private")?,
            },
            "mute" => Self::Mute {
                output: read_output(&mut fields)?,
                muted: fields.boolean("muted")?,
            },
            "set" => {
                let value = Id::read(&mut fields, "value")?;
                let to = read_value(show, &value, fields.take("to")?, "to")?;
                Self::Set { value, to }
            }
            "event" => Self::Event {
                event: Id::read(&mut fields, "event")?,
                said: fields
                    .object("said")?
                    .into_entries()
                    .into_iter()
                    .map(|(name, place, json)| {
                        let id = Id::read_text(&name, &place)?;
                        let value = read_value(show, &id, json, &place)?;
                        Ok((id, value))
                    })
                    .collect::<Result<_, _>>()?,
            },
            _ => return Err(fields.error("do", "is not a command")),
        };
        fields.finish()?;
        Ok(command)
    }
}

impl Studio {
    /// Does what a command asks.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn obey(&mut self, command: Command, now_us: u64) -> Result<(), Refusal> {
        match command {
            Command::Start => self.start(now_us),
            Command::Stop => self.stop(),
            Command::Choose { output, scene } => self.choose(&output, &scene)?,
            Command::Lock { output, locked } => self.lock(&output, locked)?,
            Command::Hide { output, private } => self.hide(output.as_ref(), private)?,
            Command::Mute { output, muted } => self.mute(output.as_ref(), muted)?,
            Command::Set { value, to } => self.set_value(&value, to)?,
            Command::Event { event, said } => self.event(&event, &said, now_us)?,
        }
        Ok(())
    }
}

/// `null` for every output.
fn read_output(fields: &mut Fields) -> Result<Option<Id>, JsonError> {
    if fields.is_null("output") {
        fields.take("output")?;
        return Ok(None);
    }
    Id::read(fields, "output").map(Some)
}

/// A value the show does not have is read by what it looks like, then refused by its name.
fn read_value(show: &Show, id: &Id, json: Json, place: &str) -> Result<Value, JsonError> {
    let slot = show.values().iter().find(|slot| slot.id == *id);
    let kind = slot.map_or(
        match json {
            Json::Number(_) => ValueKind::Number,
            Json::Null => ValueKind::File,
            _ => ValueKind::Text,
        },
        |slot| slot.start.kind(),
    );
    Value::read(kind, json, place)
}
