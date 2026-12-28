//! What an event sets off.

use super::references::{kind_of, must_hold};
use super::{EventKind, Value, ValueKind, ValueSlot};
use crate::Id;
use crate::json::{Fields, Json, JsonError};
use crate::scene::{Layer, MediaFile};

/// What an event sets off: values that change at once and for good, then, for a while, a scene or a
/// sound on some outputs.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    /// What programs call it.
    pub id: Id,
    /// What people call it.
    pub name: String,
    /// The event that sets it off.
    pub event: Id,
    /// Among cues that wait on an output, the highest goes first, then the oldest.
    pub priority: u32,
    /// How long it lasts on an output, in microseconds.
    pub lasts_us: u64,
    /// An output it has waited for longer than this, in microseconds, does without it.
    pub too_late_us: u64,
    /// The values it changes, at the event, whatever the outputs do.
    pub changes: Vec<Change>,
    /// What it does on each output it acts on.
    pub views: Vec<CueView>,
}

/// One value a cue changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Adds to a number.
    Add {
        /// The value.
        value: Id,
        /// How much, negative to take away.
        number: f64,
    },
    /// Gives it something else.
    Set {
        /// The value.
        value: Id,
        /// What it holds from now on.
        to: Value,
    },
    /// Keeps what the event says of it, which otherwise holds only while the cue lasts.
    Keep {
        /// The value.
        value: Id,
    },
}

/// What a cue does on one output.
#[derive(Debug, Clone, PartialEq)]
pub struct CueView {
    /// The output.
    pub output: Id,
    /// The scene to show; `None` leaves the one on air.
    pub scene: Option<Id>,
    /// The sound to play, once, over the scene's own.
    pub sound: Option<CueSound>,
}

/// The sound of a cue.
#[derive(Debug, Clone, PartialEq)]
pub struct CueSound {
    /// A value that can name the file, for a sound that depends on the event.
    pub value: Option<Id>,
    /// The file when no value names one.
    pub file: Option<MediaFile>,
    /// How loud, as [`Layer::volume`].
    pub volume: f64,
}

const SHORTEST_SECONDS: f64 = 0.1;
const LONGEST_SECONDS: f64 = 86_400.0;
const HIGHEST_PRIORITY: u32 = 100;
const MICROSECONDS_PER_SECOND: f64 = 1e6;

/// A duration, written in seconds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to be in range
pub(super) fn read_seconds(fields: &mut Fields, name: &str) -> Result<u64, JsonError> {
    let seconds = fields.number(name, SHORTEST_SECONDS, LONGEST_SECONDS)?;
    Ok((seconds * MICROSECONDS_PER_SECOND).round() as u64)
}

#[allow(clippy::cast_precision_loss)] // exact up to LONGEST_SECONDS
pub(super) fn seconds_to_json(duration_us: u64) -> Json {
    Json::Number(duration_us as f64 / MICROSECONDS_PER_SECOND)
}

fn read_optional_id(fields: &mut Fields, name: &str) -> Result<Option<Id>, JsonError> {
    match fields.take(name)? {
        Json::Null => Ok(None),
        Json::Text(text) => Id::read_text(&text, &fields.path(name)).map(Some),
        _ => Err(fields.error(name, "must be a text, or null")),
    }
}

fn optional_id(id: Option<&Id>) -> Json {
    id.map_or(Json::Null, |id| Json::text(id.as_str()))
}

impl Cue {
    /// Reads a cue. Its event, scenes and outputs are checked by the show.
    pub(super) fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let cue = Self {
            id: Id::read(&mut fields, "id")?,
            name: fields.text("name")?,
            event: Id::read(&mut fields, "event")?,
            priority: fields.whole("priority", 0, HIGHEST_PRIORITY)?,
            lasts_us: read_seconds(&mut fields, "lastsSeconds")?,
            too_late_us: read_seconds(&mut fields, "tooLateAfterSeconds")?,
            changes: fields
                .list("changes")?
                .into_iter()
                .map(|(path, value)| Change::read(Fields::of(value, path)?, slots))
                .collect::<Result<_, _>>()?,
            views: fields
                .list("views")?
                .into_iter()
                .map(|(path, value)| CueView::read(Fields::of(value, path)?, slots))
                .collect::<Result<_, _>>()?,
        };
        fields.finish()?;
        Ok(cue)
    }

    pub(super) fn to_json(&self) -> Json {
        Json::object([
            ("id", Json::text(self.id.as_str())),
            ("name", Json::text(&self.name)),
            ("event", Json::text(self.event.as_str())),
            ("priority", Json::Number(f64::from(self.priority))),
            ("lastsSeconds", seconds_to_json(self.lasts_us)),
            ("tooLateAfterSeconds", seconds_to_json(self.too_late_us)),
            (
                "changes",
                Json::Array(self.changes.iter().map(Change::to_json).collect()),
            ),
            (
                "views",
                Json::Array(self.views.iter().map(CueView::to_json).collect()),
            ),
        ])
    }
}

impl Change {
    fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let kind = fields.text("kind")?;
        let value = Id::read(&mut fields, "value")?;
        let place = fields.path("value");
        let holds = kind_of(slots, &value, &place)?;
        let change = match kind.as_str() {
            "add" => {
                must_hold(slots, &value, ValueKind::Number, &place)?;
                let number = fields.number("number", -super::MOST_NUMBER, super::MOST_NUMBER)?;
                Self::Add { value, number }
            }
            "set" => {
                let to = Value::read(holds, fields.take("to")?, &fields.path("to"))?;
                Self::Set { value, to }
            }
            "keep" => Self::Keep { value },
            _ => return Err(fields.error("kind", "must be add, set or keep")),
        };
        fields.finish()?;
        Ok(change)
    }

    /// The value it changes, which [`Self::Keep`] needs the event to say.
    pub(super) const fn needs_from_event(&self) -> Option<&Id> {
        match self {
            Self::Keep { value } => Some(value),
            Self::Add { .. } | Self::Set { .. } => None,
        }
    }

    fn to_json(&self) -> Json {
        match self {
            Self::Add { value, number } => Json::object([
                ("kind", Json::text("add")),
                ("value", Json::text(value.as_str())),
                ("number", Json::Number(*number)),
            ]),
            Self::Set { value, to } => Json::object([
                ("kind", Json::text("set")),
                ("value", Json::text(value.as_str())),
                ("to", to.to_json()),
            ]),
            Self::Keep { value } => Json::object([
                ("kind", Json::text("keep")),
                ("value", Json::text(value.as_str())),
            ]),
        }
    }
}

impl CueView {
    fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let sound = match fields.optional_object("sound")? {
            None => None,
            Some(sound) => Some(CueSound::read(sound, slots)?),
        };
        let view = Self {
            output: Id::read(&mut fields, "output")?,
            scene: read_optional_id(&mut fields, "scene")?,
            sound,
        };
        fields.finish()?;
        Ok(view)
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("output", Json::text(self.output.as_str())),
            ("scene", optional_id(self.scene.as_ref())),
            (
                "sound",
                self.sound.as_ref().map_or(Json::Null, CueSound::to_json),
            ),
        ])
    }
}

impl CueSound {
    fn read(mut fields: Fields, slots: &[ValueSlot]) -> Result<Self, JsonError> {
        let value = read_optional_id(&mut fields, "value")?;
        if let Some(value) = &value {
            must_hold(slots, value, ValueKind::File, &fields.path("value"))?;
        }
        let place = fields.path("file");
        let Value::File(file) = Value::read(ValueKind::File, fields.take("file")?, &place)? else {
            return Err(JsonError::new(place, "must be a file"));
        };
        let sound = Self {
            value,
            file,
            volume: fields.number("volume", 0.0, Layer::LOUDEST)?,
        };
        fields.finish()?;
        Ok(sound)
    }

    fn to_json(&self) -> Json {
        Json::object([
            ("value", optional_id(self.value.as_ref())),
            ("file", Value::File(self.file.clone()).to_json()),
            ("volume", Json::Number(self.volume)),
        ])
    }
}

/// Refuses a cue that keeps something its event does not say.
pub(super) fn check_kept(cue: &Cue, event: &EventKind, place: &str) -> Result<(), JsonError> {
    for (index, change) in cue.changes.iter().enumerate() {
        let missing = change
            .needs_from_event()
            .filter(|value| !event.details.iter().any(|detail| detail.value == **value));
        if let Some(value) = missing {
            return Err(JsonError::new(
                format!("{place}.changes[{index}].value"),
                format!("the event {} does not say {value}", event.id),
            ));
        }
    }
    Ok(())
}
