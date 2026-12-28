//! What survives a crash or a reboot.

use super::OnAir;
use crate::Id;
use crate::json::{Fields, Json, JsonError, parse};
use crate::show::{Value, ValueKind};

/// The studio's state, to keep on disk at each change and every few seconds. Cues are not in it: a crash
/// ends them.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedState {
    /// Whether a live was on.
    pub on_air: OnAir,
    /// How long the live had lasted.
    pub live_us: u64,
    /// How long every camera had been away.
    pub absent_us: u64,
    /// What people wanted of each output.
    pub outputs: Vec<SavedOutput>,
    /// What each value held.
    pub values: Vec<(Id, Value)>,
}

/// What people wanted of one output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedOutput {
    /// Which.
    pub output: Id,
    /// The scene they had chosen; `None` for an output that shows another's.
    pub chosen: Option<Id>,
    /// Whether it was private.
    pub private: bool,
    /// Whether they held the scene.
    pub locked: bool,
    /// Whether they had muted it.
    pub muted: bool,
}

const FORMAT_VERSION: f64 = 1.0;
const MICROSECONDS_PER_MILLISECOND: u64 = 1000;
/// About 30 years: every whole number of milliseconds up to there is exact.
const MOST_MILLISECONDS: f64 = 1e12;

impl SavedState {
    /// Reads a saved state.
    ///
    /// # Errors
    /// [`JsonError`] when the file is damaged.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        let mut fields = Fields::of(parse(text)?, "")?;
        fields.number("version", FORMAT_VERSION, FORMAT_VERSION)?;
        let name = fields.text("onAir")?;
        let state = Self {
            on_air: OnAir::ALL
                .into_iter()
                .find(|state| state.name() == name)
                .ok_or_else(|| fields.error("onAir", "must be ready, live or stopped"))?,
            live_us: read_duration(&mut fields, "liveMs")?,
            absent_us: read_duration(&mut fields, "absentMs")?,
            outputs: fields
                .list("outputs")?
                .into_iter()
                .map(|(path, output)| SavedOutput::read(Fields::of(output, path)?))
                .collect::<Result<_, _>>()?,
            values: fields
                .object("values")?
                .into_entries()
                .into_iter()
                .map(|(name, place, json)| {
                    // What was written says its kind; the show decides if it still wants it.
                    let kind = match json {
                        Json::Object(_) => ValueKind::File,
                        Json::Number(_) => ValueKind::Number,
                        _ => ValueKind::Text,
                    };
                    let json = match json {
                        Json::Object(_) => Fields::of(json, place.as_str())?.take("file")?,
                        other => other,
                    };
                    let id = Id::read_text(&name, &place)?;
                    Ok((id, Value::read(kind, json, &place)?))
                })
                .collect::<Result<_, _>>()?,
        };
        fields.finish()?;
        Ok(state)
    }

    /// The file's text. Durations are kept to the millisecond.
    #[must_use]
    pub fn to_text(&self) -> String {
        let values = self
            .values
            .iter()
            .map(|(id, value)| {
                let json = match value {
                    Value::File(_) => Json::object([("file", value.to_json())]),
                    Value::Text(_) | Value::Number(_) => value.to_json(),
                };
                (id.as_str().to_owned(), json)
            })
            .collect();
        let json = Json::object([
            ("version", Json::Number(FORMAT_VERSION)),
            ("onAir", Json::text(self.on_air.name())),
            ("liveMs", write_duration(self.live_us)),
            ("absentMs", write_duration(self.absent_us)),
            (
                "outputs",
                Json::Array(self.outputs.iter().map(SavedOutput::to_json).collect()),
            ),
            ("values", Json::Object(values)),
        ]);
        format!("{json}\n")
    }
}

impl SavedOutput {
    fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let chosen = if fields.is_null("chosen") {
            fields.take("chosen")?;
            None
        } else {
            Some(Id::read(&mut fields, "chosen")?)
        };
        let output = Self {
            output: Id::read(&mut fields, "output")?,
            chosen,
            private: fields.boolean("private")?,
            locked: fields.boolean("locked")?,
            muted: fields.boolean("muted")?,
        };
        fields.finish()?;
        Ok(output)
    }

    fn to_json(&self) -> Json {
        let chosen = self
            .chosen
            .as_ref()
            .map_or(Json::Null, |scene| Json::text(scene.as_str()));
        Json::object([
            ("output", Json::text(self.output.as_str())),
            ("chosen", chosen),
            ("private", Json::Boolean(self.private)),
            ("locked", Json::Boolean(self.locked)),
            ("muted", Json::Boolean(self.muted)),
        ])
    }
}

#[allow(clippy::cast_precision_loss)] // exact up to MOST_MILLISECONDS
fn write_duration(microseconds: u64) -> Json {
    let milliseconds = (microseconds / MICROSECONDS_PER_MILLISECOND) as f64;
    Json::Number(milliseconds.min(MOST_MILLISECONDS))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to be in range
fn read_duration(fields: &mut Fields, name: &str) -> Result<u64, JsonError> {
    let milliseconds = fields.number(name, 0.0, MOST_MILLISECONDS)?;
    Ok(milliseconds as u64 * MICROSECONDS_PER_MILLISECOND)
}
