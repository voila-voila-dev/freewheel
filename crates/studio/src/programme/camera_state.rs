//! Whether a camera is there, and through which way in.

use super::Settings;
use crate::Id;
use crate::show::Camera;

/// One camera's ways in, and the one that is on.
#[derive(Debug, Clone)]
pub(super) struct CameraState {
    /// The preferred one first.
    inputs: Vec<(Id, Input)>,
    /// The way in on air, by its place.
    on: Option<usize>,
}

/// When one way in gave pictures.
#[derive(Debug, Clone, Copy, Default)]
struct Input {
    last_picture_us: Option<u64>,
    /// The first picture since its last silence.
    flowing_since_us: u64,
}

impl Input {
    fn is_flowing(&self, now_us: u64, settings: &Settings) -> bool {
        self.last_picture_us
            .is_some_and(|last| now_us.saturating_sub(last) < settings.silence_us)
    }

    /// Pictures from one end of [`Settings::steady_us`] to the other, not one stray picture.
    fn is_steady(&self, now_us: u64, settings: &Settings) -> bool {
        self.is_flowing(now_us, settings)
            && self.last_picture_us.is_some_and(|last| {
                last.saturating_sub(self.flowing_since_us) >= settings.steady_us
            })
    }
}

impl CameraState {
    pub fn new(camera: &Camera) -> Self {
        Self {
            inputs: camera
                .inputs
                .iter()
                .map(|input| (input.clone(), Input::default()))
                .collect(),
            on: None,
        }
    }

    /// Keeps what is known of the ways in that `earlier` cameras had too.
    pub fn remember(&mut self, earlier: &[Self]) {
        for (id, input) in &mut self.inputs {
            let known = earlier
                .iter()
                .flat_map(|camera| &camera.inputs)
                .find(|(known, _)| known == id);
            if let Some((_, known)) = known {
                *input = *known;
            }
        }
    }

    /// A picture came through `input`; `false` if it is not one of this camera's.
    pub fn picture(&mut self, input: &Id, now_us: u64, settings: &Settings) -> bool {
        let Some((_, input)) = self.inputs.iter_mut().find(|(id, _)| id == input) else {
            return false;
        };
        if !input.is_flowing(now_us, settings) {
            input.flowing_since_us = now_us;
        }
        input.last_picture_us = Some(now_us);
        true
    }

    /// The way in on air; `None` while the camera is away.
    pub fn on(&self) -> Option<&Id> {
        self.on
            .and_then(|index| self.inputs.get(index))
            .map(|(id, _)| id)
    }

    /// The way in that gives pictures, whether a live shows them or not.
    pub fn flowing(&self, now_us: u64, settings: &Settings) -> Option<&Id> {
        let on = self.on.and_then(|index| self.inputs.get(index));
        on.into_iter()
            .chain(&self.inputs)
            .find(|(_, input)| input.is_flowing(now_us, settings))
            .map(|(id, _)| id)
    }

    /// Takes the camera as it is, steady or not: at the start of a live there is no scene to blink from.
    pub fn begin(&mut self, now_us: u64, settings: &Settings) {
        self.on = self.first(|input| input.is_flowing(now_us, settings));
    }

    /// The way in on air stays while it flows; another takes over when it stops.
    pub fn follow(&mut self, now_us: u64, settings: &Settings) {
        let flows = |index: usize| {
            self.inputs
                .get(index)
                .is_some_and(|(_, input)| input.is_flowing(now_us, settings))
        };
        self.on = match self.on {
            Some(index) if flows(index) => Some(index),
            Some(_) => self.first(|input| input.is_flowing(now_us, settings)),
            None => self.first(|input| input.is_steady(now_us, settings)),
        };
    }

    fn first(&self, wanted: impl Fn(&Input) -> bool) -> Option<usize> {
        self.inputs.iter().position(|(_, input)| wanted(input))
    }
}
