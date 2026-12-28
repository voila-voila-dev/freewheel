//! What survives a crash or a reboot.

use super::OnAir;
use crate::json::{Fields, Json, JsonError, parse};
use crate::scene::SceneId;

/// The studio's state, to keep on disk at each change and every few seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedState {
    /// Whether a live was on.
    pub on_air: OnAir,
    /// The scene people had chosen.
    pub chosen: SceneId,
    /// Whether they had muted the live.
    pub muted: bool,
    /// How long the live had lasted.
    pub live_us: u64,
    /// How long the camera had been away.
    pub absent_us: u64,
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
        let on_air = OnAir::ALL
            .into_iter()
            .find(|state| state.name() == name)
            .ok_or_else(|| fields.error("onAir", "must be ready, live or stopped"))?;
        let chosen = fields.text("chosen")?;
        let state = Self {
            on_air,
            chosen: SceneId::new(&chosen)
                .ok_or_else(|| fields.error("chosen", "must be a scene identifier"))?,
            muted: fields.boolean("muted")?,
            live_us: read_duration(&mut fields, "liveMs")?,
            absent_us: read_duration(&mut fields, "absentMs")?,
        };
        fields.finish()?;
        Ok(state)
    }

    /// The file's text. Durations are kept to the millisecond.
    #[must_use]
    pub fn to_text(&self) -> String {
        let json = Json::object([
            ("version", Json::Number(FORMAT_VERSION)),
            ("onAir", Json::text(self.on_air.name())),
            ("chosen", Json::text(self.chosen.as_str())),
            ("muted", Json::Boolean(self.muted)),
            ("liveMs", write_duration(self.live_us)),
            ("absentMs", write_duration(self.absent_us)),
        ]);
        format!("{json}\n")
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
