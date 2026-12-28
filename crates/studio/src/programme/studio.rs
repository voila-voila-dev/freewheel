//! The studio's brain.

use core::fmt;

use super::input::Input;
use super::{
    Fade, INPUTS, InputId, MICROSECONDS_PER_SECOND, Moment, PICTURES_PER_SECOND, SavedState,
    Settings,
};
use crate::scene::{SceneCollection, SceneId};

/// Whether viewers get a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnAir {
    /// No live. The camera's first picture starts one.
    Ready,
    /// A live is on: one picture after another, without a hole.
    Live,
    /// Somebody stopped the live. The camera, which may still be sending, does not start another one
    /// before it has been away for [`Settings::long_absence_us`]; a person can.
    Stopped,
}

impl OnAir {
    pub(super) const ALL: [Self; 3] = [Self::Ready, Self::Live, Self::Stopped];

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Live => "live",
            Self::Stopped => "stopped",
        }
    }
}

/// A scene was asked for that the collection does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownScene(pub SceneId);

impl fmt::Display for UnknownScene {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "there is no scene {}", self.0)
    }
}

impl core::error::Error for UnknownScene {}

/// Decides what is on air. See the [module](super).
#[derive(Debug, Clone)]
pub struct Studio {
    settings: Settings,
    scenes: SceneCollection,
    on_air: OnAir,
    /// The scene people want. What is shown can be the waiting scene instead.
    chosen: SceneId,
    muted: bool,
    inputs: [Input; INPUTS],
    /// The way in on air.
    camera: Option<InputId>,
    /// The last picture of any way in, or when the live started without one.
    last_seen_us: u64,
    /// How long the camera had already been away at `last_seen_us`, before a restart of the studio.
    earlier_absence_us: u64,
    /// The scene of the last moment, and the fade that led to it.
    shown: SceneId,
    fade: Option<Fade>,
    /// When picture 0 was due.
    started_us: u64,
    next_number: u64,
    /// How long the live had lasted before a restart of the studio.
    earlier_us: u64,
}

impl Studio {
    /// A studio without a live, waiting for the camera.
    #[must_use]
    pub fn new(scenes: SceneCollection, settings: Settings) -> Self {
        let first = scenes.first().clone();
        Self {
            settings,
            scenes,
            on_air: OnAir::Ready,
            chosen: first.clone(),
            muted: false,
            inputs: [Input::default(); INPUTS],
            camera: None,
            last_seen_us: 0,
            earlier_absence_us: 0,
            shown: first,
            fade: None,
            started_us: 0,
            next_number: 0,
            earlier_us: 0,
        }
    }

    /// The studio as it was before a crash or a reboot, `down_us` ago. A live goes on at once, on the
    /// waiting scene until the camera is back, unless it has now been away for too long.
    #[must_use]
    pub fn resume(
        scenes: SceneCollection,
        settings: Settings,
        saved: &SavedState,
        down_us: u64,
        now_us: u64,
    ) -> Self {
        let mut studio = Self::new(scenes, settings);
        studio.on_air = saved.on_air;
        studio.muted = saved.muted;
        studio.choose_or_private(&saved.chosen);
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
        SavedState {
            on_air: self.on_air,
            chosen: self.chosen.clone(),
            muted: self.muted,
            live_us: self.live_us(now_us),
            absent_us: self.absent_us(now_us),
        }
    }

    /// Whether viewers get a stream.
    #[must_use]
    pub const fn on_air(&self) -> OnAir {
        self.on_air
    }

    /// The scene people chose, which comes back when the camera does.
    #[must_use]
    pub const fn chosen(&self) -> &SceneId {
        &self.chosen
    }

    /// The scenes in use.
    #[must_use]
    pub const fn scenes(&self) -> &SceneCollection {
        &self.scenes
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

    /// The camera gave a picture, decoded, through `input`.
    pub fn picture(&mut self, input: InputId, now_us: u64) {
        if self.on_air == OnAir::Stopped && self.is_long_gone(now_us) {
            self.on_air = OnAir::Ready;
        }
        self.inputs[input.index()].picture(now_us, &self.settings);
        self.seen(now_us);
        if self.on_air == OnAir::Ready {
            self.start_new(now_us);
        }
    }

    /// Somebody starts a live, the camera there or not. Nothing changes if one is on.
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

    /// Somebody chooses a scene. While the camera is away, one that shows it waits for its return.
    ///
    /// # Errors
    /// [`UnknownScene`]; nothing changes then.
    pub fn choose(&mut self, scene: &SceneId) -> Result<(), UnknownScene> {
        if self.scenes.get(scene).is_none() {
            return Err(UnknownScene(scene.clone()));
        }
        self.chosen = scene.clone();
        Ok(())
    }

    /// Somebody mutes the live, or gives its sound back.
    pub const fn mute(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// The scene file changed. *Private* stays private, whichever scene that is now; a chosen scene that
    /// is gone gives way to it.
    pub fn replace_scenes(&mut self, scenes: SceneCollection) {
        let was_private = self.chosen == *self.scenes.private();
        self.scenes = scenes;
        let chosen = if was_private {
            self.scenes.private().clone()
        } else {
            self.chosen.clone()
        };
        self.choose_or_private(&chosen);
        // No fade: the scene to leave may be gone, or be another one under the same name.
        self.shown = self.wanted().clone();
        self.fade = None;
    }

    /// When the next picture is due; `None` without a live.
    #[must_use]
    pub fn next_due_us(&self) -> Option<u64> {
        (self.on_air == OnAir::Live).then(|| {
            let seconds = self.next_number / PICTURES_PER_SECOND;
            let pictures = self.next_number % PICTURES_PER_SECOND;
            self.started_us
                + seconds * MICROSECONDS_PER_SECOND
                + pictures * MICROSECONDS_PER_SECOND / PICTURES_PER_SECOND
        })
    }

    /// The next picture to make, if it is due. To call until it answers `None`: a studio that was held
    /// up makes the pictures it missed, so that their count always follows the clock.
    pub fn next_moment(&mut self, now_us: u64) -> Option<Moment> {
        let due_us = self.next_due_us().filter(|due_us| *due_us <= now_us)?;
        if self.is_long_gone(due_us) {
            self.on_air = OnAir::Ready;
            return None;
        }
        self.follow_camera(due_us);
        self.follow_scene();
        let moment = Moment {
            number: self.next_number,
            scene: self.shown.clone(),
            fade: self.fade.clone(),
            camera: self.camera,
            muted: self.muted,
        };
        self.next_number += 1;
        Some(moment)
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

    const fn is_long_gone(&self, now_us: u64) -> bool {
        self.absent_us(now_us) >= self.settings.long_absence_us
    }

    fn choose_or_private(&mut self, scene: &SceneId) {
        let known = self.scenes.get(scene).is_some();
        self.chosen = if known { scene } else { self.scenes.private() }.clone();
    }

    /// A live that is not the rest of another one. It begins with the first scene and its sound, except
    /// that *Private* stays until somebody leaves it.
    fn start_new(&mut self, now_us: u64) {
        if self.chosen != *self.scenes.private() {
            self.chosen = self.scenes.first().clone();
        }
        self.muted = false;
        self.earlier_us = 0;
        self.begin(now_us);
    }

    fn begin(&mut self, now_us: u64) {
        self.on_air = OnAir::Live;
        self.started_us = now_us;
        self.next_number = 0;
        // At the start of a live there is no scene to blink from: no need to wait for a steady camera.
        self.camera = self.flowing(now_us);
        self.shown = self.wanted().clone();
        self.fade = None;
    }

    fn flowing(&self, now_us: u64) -> Option<InputId> {
        InputId::ALL
            .into_iter()
            .find(|input| self.inputs[input.index()].is_flowing(now_us, &self.settings))
    }

    fn follow_camera(&mut self, now_us: u64) {
        self.camera = match self.camera {
            Some(input) if self.inputs[input.index()].is_flowing(now_us, &self.settings) => {
                Some(input)
            }
            Some(_) => self.flowing(now_us),
            None => InputId::ALL
                .into_iter()
                .find(|input| self.inputs[input.index()].is_steady(now_us, &self.settings)),
        };
    }

    /// The scene to show now.
    fn wanted(&self) -> &SceneId {
        if self.camera.is_none() && self.scenes.shows_camera(&self.chosen) {
            self.scenes.waiting()
        } else {
            &self.chosen
        }
    }

    fn follow_scene(&mut self) {
        let wanted = self.wanted().clone();
        if wanted != self.shown {
            // *Private* hides at once: a fade would show what it is there to hide.
            let steps = self.settings.fade_pictures;
            let fades = steps > 1 && wanted != *self.scenes.private();
            let from = core::mem::replace(&mut self.shown, wanted);
            self.fade = fades.then_some(Fade {
                from,
                step: 1,
                steps,
            });
            return;
        }
        self.fade = self.fade.take().and_then(|fade| {
            let step = fade.step + 1;
            (step < fade.steps).then_some(Fade { step, ..fade })
        });
    }
}
