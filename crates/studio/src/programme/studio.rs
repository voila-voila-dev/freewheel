//! The studio's brain: its clock, its cameras, and what each output gets.

use super::camera_state::CameraState;
use super::moment::Wanted;
use super::output_state::{OutputState, SceneChoice};
use super::{Moment, Refusal, SavedOutput, SavedState, Settings, Shown};
use crate::Id;
use crate::show::{Output, Show, Value, ValueSlot};

/// Whether viewers get a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnAir {
    /// No live. A camera's first picture starts one, if the show says so.
    Ready,
    /// A live is on: one picture after another on every output, without a hole.
    Live,
    /// Somebody stopped the live. A camera, which may still be sending, does not start another one
    /// before every camera has been away for as long as ends a live; a person can.
    Stopped,
}

impl OnAir {
    pub(super) const ALL: [Self; 3] = [Self::Ready, Self::Live, Self::Stopped];

    /// Its name, in a file or a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Live => "live",
            Self::Stopped => "stopped",
        }
    }
}

/// Decides what each output shows. See the [module](super).
#[derive(Debug, Clone)]
pub struct Studio {
    pub(super) settings: Settings,
    pub(super) show: Show,
    pub(super) on_air: OnAir,
    /// In the show's order, as the outputs and the values.
    cameras: Vec<CameraState>,
    pub(super) outputs: Vec<OutputState>,
    pub(super) values: Vec<Value>,
    /// The last picture of any camera, or when the live started without one.
    last_seen_us: u64,
    /// How long every camera had already been away at `last_seen_us`, before a restart of the studio.
    earlier_absence_us: u64,
    /// The last moment made; before the first one, what it will start from.
    moment: Moment,
    /// When picture 0 was due.
    started_us: u64,
    next_number: u64,
    /// How long the live had lasted before a restart of the studio.
    earlier_us: u64,
    pub(super) next_cue: u64,
}

impl Studio {
    /// A studio without a live.
    #[must_use]
    pub fn new(show: Show, settings: Settings) -> Self {
        let mut studio = Self {
            settings,
            on_air: OnAir::Ready,
            cameras: show.cameras().iter().map(CameraState::new).collect(),
            outputs: show
                .outputs()
                .iter()
                .map(|output| OutputState::new(output, &show))
                .collect(),
            values: show
                .values()
                .iter()
                .map(|slot| slot.start.clone())
                .collect(),
            show,
            last_seen_us: 0,
            earlier_absence_us: 0,
            moment: Moment {
                number: 0,
                cameras: Vec::new(),
                outputs: Vec::new(),
            },
            started_us: 0,
            next_number: 0,
            earlier_us: 0,
            next_cue: 0,
        };
        studio.cut();
        studio
    }

    /// The studio as it was before a crash or a reboot, `down_us` ago. A live goes on at once, on the
    /// waiting scenes until the cameras are back, unless they have now been away for too long.
    #[must_use]
    pub fn resume(
        show: Show,
        settings: Settings,
        saved: &SavedState,
        down_us: u64,
        now_us: u64,
    ) -> Self {
        let mut studio = Self::new(show, settings);
        studio.on_air = saved.on_air;
        studio.restore(saved);
        studio.last_seen_us = now_us;
        studio.earlier_absence_us = saved.absent_us.saturating_add(down_us);
        if studio.is_long_gone(now_us) {
            studio.on_air = OnAir::Ready;
        }
        if studio.on_air == OnAir::Live {
            studio.earlier_us = saved.live_us.saturating_add(down_us);
            studio.begin(now_us);
        }
        studio
    }

    /// What to keep on disk now.
    #[must_use]
    pub fn saved_state(&self, now_us: u64) -> SavedState {
        let outputs = self.show.outputs().iter().zip(&self.outputs);
        let slots = self.show.values().iter();
        SavedState {
            on_air: self.on_air,
            live_us: self.live_us(now_us),
            absent_us: self.absent_us(now_us),
            outputs: outputs
                .map(|(output, state)| SavedOutput {
                    output: output.id.clone(),
                    chosen: state.chosen().cloned(),
                    private: state.private,
                    locked: state.locked,
                    muted: state.muted,
                })
                .collect(),
            values: slots
                .map(|slot| slot.id.clone())
                .zip(self.values.iter().cloned())
                .collect(),
        }
    }

    /// Whether viewers get a stream.
    #[must_use]
    pub const fn on_air(&self) -> OnAir {
        self.on_air
    }

    /// The show in use.
    #[must_use]
    pub const fn show(&self) -> &Show {
        &self.show
    }

    /// How long the live has lasted, restarts of the studio included; 0 without a live.
    #[must_use]
    pub fn live_us(&self, now_us: u64) -> u64 {
        if self.on_air == OnAir::Live {
            self.earlier_us + now_us.saturating_sub(self.started_us)
        } else {
            0
        }
    }

    /// For each camera of the show, in its order, the way in that gives pictures now, live or not.
    pub fn cameras_there(&self, now_us: u64) -> impl Iterator<Item = Option<&Id>> {
        self.cameras
            .iter()
            .map(move |camera| camera.flowing(now_us, &self.settings))
    }

    /// What the value `id` is in a scene on air, or leaving.
    #[must_use]
    pub fn value_in<'a>(&'a self, shown: &'a Shown, id: &Id) -> Option<&'a Value> {
        shown.details.get(id).or_else(|| self.value(id))
    }

    /// A camera gave a picture, decoded, through its way in `input`.
    ///
    /// # Errors
    /// [`Refusal::UnknownInput`]
    pub fn picture(&mut self, input: &Id, now_us: u64) -> Result<(), Refusal> {
        let settings = &self.settings;
        if !self
            .cameras
            .iter_mut()
            .any(|camera| camera.picture(input, now_us, settings))
        {
            return Err(Refusal::UnknownInput(input.clone()));
        }
        if self.on_air == OnAir::Stopped && self.is_long_gone(now_us) {
            self.on_air = OnAir::Ready;
        }
        self.seen(now_us);
        if self.on_air == OnAir::Ready && self.show.live().starts_with_a_camera {
            self.start_new(now_us);
        }
        Ok(())
    }

    /// Somebody starts a live, the cameras there or not. Nothing changes if one is on.
    pub fn start(&mut self, now_us: u64) {
        if self.on_air != OnAir::Live {
            self.seen(now_us);
            self.start_new(now_us);
        }
    }

    /// Somebody ends the live.
    pub const fn stop(&mut self) {
        self.on_air = OnAir::Stopped;
    }

    /// The show file changed. What people wanted stays: an output whose chosen scene is gone becomes
    /// private. Values keep what they hold if they are still of the same kind. Cues end.
    ///
    /// # Errors
    /// [`Refusal::LiveNeedsSameOutputs`]
    pub fn replace_show(&mut self, show: Show, now_us: u64) -> Result<(), Refusal> {
        let shape = |output: &Output| (output.id.clone(), output.size);
        let same_outputs = self
            .show
            .outputs()
            .iter()
            .map(shape)
            .eq(show.outputs().iter().map(shape));
        let same = same_outputs && self.show.picture_rate() == show.picture_rate();
        if self.on_air == OnAir::Live && !same {
            return Err(Refusal::LiveNeedsSameOutputs);
        }
        let saved = self.saved_state(now_us);
        let mut cameras: Vec<_> = show.cameras().iter().map(CameraState::new).collect();
        for camera in &mut cameras {
            camera.remember(&self.cameras);
            camera.begin(now_us, &self.settings);
        }
        self.cameras = cameras;
        self.outputs = show
            .outputs()
            .iter()
            .map(|output| OutputState::new(output, &show))
            .collect();
        self.values = show
            .values()
            .iter()
            .map(|slot| slot.start.clone())
            .collect();
        self.show = show;
        self.restore(&saved);
        // No fade: the scene to leave may be gone, or be another one under the same name.
        self.cut();
        Ok(())
    }

    /// When the next moment is due; `None` without a live.
    #[must_use]
    pub fn next_due_us(&self) -> Option<u64> {
        (self.on_air == OnAir::Live)
            .then(|| self.started_us + self.show.picture_rate().time_us(self.next_number))
    }

    /// The next moment to make, if it is due. To call until it answers `None`: a studio that was held
    /// up makes the pictures it missed, so that their count always follows the clock.
    pub fn next_moment(&mut self, now_us: u64) -> Option<&Moment> {
        let due_us = self.next_due_us().filter(|due_us| *due_us <= now_us)?;
        if self.is_long_gone(due_us) {
            self.on_air = OnAir::Ready;
            return None;
        }
        let number = self.next_number;
        for (camera, on) in self.cameras.iter_mut().zip(&mut self.moment.cameras) {
            camera.follow(due_us, &self.settings);
            if on.as_ref() != camera.on() {
                *on = camera.on().cloned();
            }
        }
        for output in &mut self.outputs {
            let held = output.is_held();
            output.cues.follow(due_us, number, held);
        }
        let steps = self.show.picture_rate().pictures_in(self.settings.fade_us);
        for index in 0..self.outputs.len() {
            let Some((wanted, muted)) = self.wanted(index) else {
                continue;
            };
            if let Some(output) = self.moment.outputs.get_mut(index) {
                output.follow(wanted, number, steps, muted);
            }
        }
        self.moment.number = number;
        self.next_number += 1;
        Some(&self.moment)
    }

    /// The last moment made; before the first one of a live, what it starts from.
    #[must_use]
    pub const fn moment(&self) -> &Moment {
        &self.moment
    }

    /// The place of the value `id`, and what is said of it in the show.
    pub(super) fn slot(&self, id: &Id) -> Option<(usize, &ValueSlot)> {
        let mut slots = self.show.values().iter().enumerate();
        slots.find(|(_, slot)| slot.id == *id)
    }

    const fn seen(&mut self, now_us: u64) {
        self.last_seen_us = now_us;
        self.earlier_absence_us = 0;
    }

    const fn absent_us(&self, now_us: u64) -> u64 {
        now_us
            .saturating_sub(self.last_seen_us)
            .saturating_add(self.earlier_absence_us)
    }

    fn is_long_gone(&self, now_us: u64) -> bool {
        self.show
            .live()
            .ends_without_camera_us
            .is_some_and(|most_us| self.absent_us(now_us) >= most_us)
    }

    fn restore(&mut self, saved: &SavedState) {
        for (output, state) in self.show.outputs().iter().zip(&mut self.outputs) {
            if let Some(saved) = saved.outputs.iter().find(|one| one.output == output.id) {
                state.restore(saved, &self.show);
            }
        }
        for (slot, value) in self.show.values().iter().zip(&mut self.values) {
            let held = saved.values.iter().find(|(id, _)| *id == slot.id);
            if let Some((_, held)) = held.filter(|(_, held)| held.kind() == value.kind()) {
                *value = held.clone();
            }
        }
    }

    /// A live that is not the rest of another one.
    fn start_new(&mut self, now_us: u64) {
        for output in &mut self.outputs {
            output.start_new();
        }
        self.earlier_us = 0;
        self.begin(now_us);
    }

    fn begin(&mut self, now_us: u64) {
        self.on_air = OnAir::Live;
        self.started_us = now_us;
        self.next_number = 0;
        for camera in &mut self.cameras {
            camera.begin(now_us, &self.settings);
        }
        self.cut();
    }

    /// Every output shows what it should at the next moment, without a fade.
    fn cut(&mut self) {
        self.moment.cameras = self
            .cameras
            .iter()
            .map(|camera| camera.on().cloned())
            .collect();
        self.moment.outputs = (0..self.outputs.len())
            .filter_map(|index| self.wanted(index))
            .map(|(wanted, muted)| wanted.into_moment(self.next_number, muted))
            .collect();
    }

    /// What the output at `index` should show now, and whether it is muted.
    fn wanted(&self, index: usize) -> Option<(Wanted, bool)> {
        let output = self.outputs.get(index)?;
        let shown = match output.scenes {
            SceneChoice::Own { .. } => output,
            SceneChoice::SameAs(other) => self.outputs.get(other)?,
        };
        let hidden = output.private || shown.private;
        let has_cameras = |scene: &Id| {
            let mut needed = self.show.cameras_shown(scene).iter();
            needed.all(|camera| {
                self.cameras
                    .get(*camera)
                    .is_some_and(|one| one.on().is_some())
            })
        };
        Some((shown.wanted(hidden, has_cameras)?, output.muted))
    }
}
