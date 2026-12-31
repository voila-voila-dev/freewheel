//! Says what changes, a line each.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use studio::Id;
use studio::programme::{OnAir, Studio};
use studio_platforms::SendingState;

use crate::on_air::PlatformStatus;

/// Later than this, a picture is told late.
const LATE: Duration = Duration::from_millis(500);
/// The next late one is told after this long.
const LATE_AGAIN_AFTER: Duration = Duration::from_secs(10);

/// Says what changes, a line each, with the time: whether a live is on, through what each camera
/// comes, what each output shows, how each platform is doing.
#[derive(Debug, Default)]
pub struct Report {
    on_air: Option<OnAir>,
    cameras: Vec<Option<Id>>,
    scenes: Vec<Id>,
    platforms: Vec<SendingState>,
    late_at: Option<SystemTime>,
}

impl Report {
    /// Looks at what changed.
    pub fn follow<'a>(
        &mut self,
        studio: &Studio,
        platforms: impl Iterator<Item = PlatformStatus<'a>>,
    ) {
        if self.on_air != Some(studio.on_air()) {
            self.on_air = Some(studio.on_air());
            self.scenes.clear();
            self.platforms.clear();
            say(&format!("studio {:?}", studio.on_air()).to_lowercase());
        }
        let moment = studio.moment();
        if self.cameras != moment.cameras {
            for (camera, on) in studio.show().cameras().iter().zip(&moment.cameras) {
                match on {
                    Some(input) => say(&format!("camera {} through {input}", camera.id)),
                    None => say(&format!("camera {} away", camera.id)),
                }
            }
            self.cameras.clone_from(&moment.cameras);
        }
        if studio.on_air() != OnAir::Live {
            return;
        }
        let scenes = moment.outputs.iter().map(|output| &output.shown.scene);
        if !self.scenes.iter().eq(scenes.clone()) {
            for (output, scene) in studio.show().outputs().iter().zip(scenes.clone()) {
                say(&format!("output {} shows {scene}", output.id));
            }
            self.scenes = scenes.cloned().collect();
        }
        let platforms = platforms.filter_map(|platform| Some((platform.name, platform.status?)));
        for (index, (name, status)) in platforms.enumerate() {
            if self.platforms.get(index) == Some(&status.state) {
                continue;
            }
            let told = match &status.state {
                SendingState::Connecting => "connecting".to_owned(),
                SendingState::Accepted => "accepted".to_owned(),
                SendingState::Waiting(problem) => format!("waiting: {problem}"),
                SendingState::Ended => "ended".to_owned(),
            };
            say(&format!(
                "platform {name} {told} (sent {} bytes, lost {} pictures, cut {} times)",
                status.sent_bytes, status.lost_pictures, status.interruptions
            ));
            if let Some(known) = self.platforms.get_mut(index) {
                *known = status.state;
            } else {
                self.platforms.push(status.state);
            }
        }
    }

    /// The pictures are made this long after their time.
    pub fn late(&mut self, by: Duration) {
        let now = SystemTime::now();
        let is_told = self
            .late_at
            .is_some_and(|at| now.duration_since(at).unwrap_or_default() < LATE_AGAIN_AFTER);
        if by > LATE && !is_told {
            self.late_at = Some(now);
            say(&format!("studio late by {} ms", by.as_millis()));
        }
    }
}

/// A line on the standard error, with the microseconds since 1970.
pub fn say(line: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    eprintln!("{} {line}", now.as_micros());
}
