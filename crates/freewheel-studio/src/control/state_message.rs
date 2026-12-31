//! What everybody is told of the studio.

use studio::json::Json;
use studio::programme::Studio;
use studio::show::Value;
use studio_platforms::SendingState;

use super::{Control, Frame, InputRate};
use crate::on_air::PlatformStatus;

/// Told again after this long, changed or not: whoever hears nothing for longer knows the studio is gone.
const AT_LEAST_EVERY_US: u64 = 1_000_000;

/// Where the studio stands, to tell.
#[derive(Debug)]
pub struct StateReport<'a> {
    /// The studio.
    pub studio: &'a Studio,
    /// Now, on its clock.
    pub now_us: u64,
    /// How much comes through each way in.
    pub inputs: &'a [InputRate],
    /// How each platform is doing.
    pub platforms: Vec<PlatformStatus<'a>>,
    /// How long after its time the last picture was made.
    pub late_us: u64,
}

/// Tells everybody where the studio stands, as soon as it changes.
#[derive(Debug, Default)]
pub struct StateMessage {
    told: Option<Json>,
    told_us: u64,
    latest_us: u64,
}

impl StateMessage {
    /// Looks at what changed. Figures that never stop moving do not count: they are told once a second.
    pub fn follow(&mut self, control: &Control, report: &StateReport<'_>) {
        let hub = control.hub();
        self.latest_us = self.latest_us.max(report.late_us);
        if hub.is_empty() {
            return;
        }
        let state = state(report);
        let is_old = report.now_us.saturating_sub(self.told_us) >= AT_LEAST_EVERY_US;
        if !hub.take_newcomer() && !is_old && self.told.as_ref() == Some(&state) {
            return;
        }
        let message = Json::object([
            ("state", state.clone()),
            ("figures", figures(report, self.latest_us)),
        ]);
        hub.tell(&Frame::json(&message.to_string()));
        self.told = Some(state);
        self.told_us = report.now_us;
        self.latest_us = 0;
    }
}

fn state(report: &StateReport<'_>) -> Json {
    let studio = report.studio;
    let show = studio.show();
    let cameras = show
        .cameras()
        .iter()
        .zip(studio.cameras_there(report.now_us));
    let outputs = show.outputs().iter().zip(&studio.moment().outputs);
    let values = show.values().iter().filter_map(|slot| {
        let json = match studio.value(&slot.id)? {
            Value::Text(text) => Json::text(text),
            Value::Number(number) => Json::Number(*number),
            Value::File(file) => file
                .as_ref()
                .map_or(Json::Null, |file| Json::text(file.as_str())),
        };
        Some((slot.id.to_string(), json))
    });
    Json::object([
        ("onAir", Json::text(studio.on_air().name())),
        (
            "cameras",
            Json::Array(
                cameras
                    .map(|(camera, through)| {
                        Json::object([
                            ("id", Json::text(camera.id.as_str())),
                            (
                                "through",
                                through.map_or(Json::Null, |input| Json::text(input.as_str())),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "outputs",
            Json::Array(
                outputs
                    .map(|(output, moment)| {
                        let id = &output.id;
                        let chosen = studio.chosen(id);
                        Json::object([
                            ("id", Json::text(id.as_str())),
                            ("shown", Json::text(moment.shown.scene.as_str())),
                            (
                                "chosen",
                                chosen.map_or(Json::Null, |scene| Json::text(scene.as_str())),
                            ),
                            ("private", Json::Boolean(studio.is_private(id))),
                            ("locked", Json::Boolean(studio.is_locked(id))),
                            ("muted", Json::Boolean(studio.is_muted(id))),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("values", Json::Object(values.collect())),
        (
            "platforms",
            Json::Array(
                report
                    .platforms
                    .iter()
                    .map(|platform| platform_json(platform, studio))
                    .collect(),
            ),
        ),
    ])
}

fn platform_json(platform: &PlatformStatus<'_>, studio: &Studio) -> Json {
    let output = studio.show().outputs().get(platform.output);
    let (state, problem) = match platform.status.as_ref().map(|status| &status.state) {
        None => ("idle", None),
        Some(SendingState::Connecting) => ("connecting", None),
        Some(SendingState::Accepted) => ("accepted", None),
        Some(SendingState::Waiting(problem)) => ("waiting", Some(problem.to_string())),
        Some(SendingState::Ended) => ("ended", None),
    };
    Json::object([
        (
            "output",
            Json::text(output.map_or("", |output| output.id.as_str())),
        ),
        ("name", Json::text(platform.name)),
        ("state", Json::text(state)),
        (
            "problem",
            problem.map_or(Json::Null, |problem| Json::text(&problem)),
        ),
    ])
}

fn figures(report: &StateReport<'_>, late_us: u64) -> Json {
    let inputs = report.inputs.iter().map(|rate| {
        Json::object([
            ("id", Json::text(rate.input.as_str())),
            ("bps", whole(rate.bps)),
        ])
    });
    Json::object([
        ("liveMs", whole(report.studio.live_us(report.now_us) / 1000)),
        ("lateMs", whole(late_us / 1000)),
        ("inputs", Json::Array(inputs.collect())),
    ])
}

#[allow(clippy::cast_precision_loss)] // exact up to 2^53, thousands of years in milliseconds
const fn whole(number: u64) -> Json {
    Json::Number(number as f64)
}
