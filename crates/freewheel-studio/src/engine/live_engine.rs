//! The engine.

use std::sync::{Arc, MutexGuard};

use studio::programme::{Command, OnAir, Refusal, SavedState, Settings, Studio};
use studio::show::Show;
use studio_composition::{Media, NotDrawnYet, Picture};
use studio_encoding::EncodingSettings;
use studio_input::playback::Player;
use studio_input::video::Videos;

use super::live_sources::LiveSources;
use super::output_line::OutputLine;
use super::{EngineError, EngineOutput, WayIn};

/// What was read before the first moment.
#[derive(Debug)]
pub struct Prepared {
    /// The show.
    pub show: Show,
    /// Its pictures and its sounds.
    pub media: Media,
    /// Its videos.
    pub videos: Videos,
    /// Every way in of its cameras.
    pub ways_in: Vec<WayIn>,
    /// The outputs to make, by their place in the show, and how to encode each.
    pub outputs: Vec<(usize, EncodingSettings)>,
}

/// The studio before a crash or a reboot.
#[derive(Debug, Clone)]
pub struct Earlier {
    /// As it was kept.
    pub state: SavedState,
    /// How long ago.
    pub down_us: u64,
}

/// Makes the live. See the [module](super).
pub struct Engine {
    studio: Studio,
    ways_in: Vec<WayIn>,
    /// For each camera of the show, the place of the way in it was last seen through: the scene that
    /// leaves when the camera does still shows it while it fades.
    seen_through: Vec<Option<usize>>,
    videos: Videos,
    lines: Vec<OutputLine>,
    is_making: bool,
    /// When the cameras were last played.
    played_at_us: Option<u64>,
    /// Without a live, when to look at the cameras again.
    next_look_us: u64,
}

impl Engine {
    /// Ready for a live, or on with the one that was `earlier` interrupted, from the time 0.
    ///
    /// # Errors
    /// [`NotDrawnYet`], or an output does not exist.
    pub fn new(
        prepared: Prepared,
        settings: Settings,
        earlier: Option<&Earlier>,
    ) -> Result<Self, NotDrawnYet> {
        let Prepared {
            show,
            media,
            videos,
            ways_in,
            outputs,
        } = prepared;
        let media = Arc::new(media);
        let lines = outputs
            .into_iter()
            .map(|(index, encoding)| OutputLine::new(&show, index, encoding, &media))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            seen_through: vec![None; show.cameras().len()],
            studio: match earlier {
                Some(Earlier { state, down_us }) => {
                    Studio::resume(show, settings, state, *down_us, 0)
                }
                None => Studio::new(show, settings),
            },
            ways_in,
            videos,
            lines,
            is_making: false,
            played_at_us: None,
            next_look_us: 0,
        })
    }

    /// The studio's brain.
    #[must_use]
    pub const fn studio(&self) -> &Studio {
        &self.studio
    }

    /// Does what somebody asks. What it changes is on air from the next moment on; `now_us` is that moment's time, even
    /// when the engine is late.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn obey(
        &mut self,
        command: Command,
        now_us: u64,
        output: &mut dyn EngineOutput,
    ) -> Result<(), Refusal> {
        self.studio.obey(command, now_us)?;
        // At once: another live may be asked for before the next moment, and must not go on with the
        // encoders of this one.
        if self.studio.on_air() != OnAir::Live {
            self.end(output);
        }
        Ok(())
    }

    /// Gives the picture of each camera that is there, live or not, by its place in the show.
    pub fn look_at_cameras(&self, now_us: u64, mut look: impl FnMut(usize, &Picture)) {
        for (camera, through) in self.studio.cameras_there(now_us).enumerate() {
            let way = through.and_then(|id| self.ways_in.iter().find(|way| way.id == *id));
            if let Some(picture) = way
                .map(WayIn::lock)
                .as_ref()
                .and_then(|player| player.last_played().picture)
            {
                look(camera, picture);
            }
        }
    }

    /// Makes everything that is due, and says when to come back. An engine that was held up makes
    /// what it missed: what it gives always lasts as long as the live.
    ///
    /// # Errors
    /// [`EngineError`]: this engine is of no more use.
    pub fn advance(
        &mut self,
        now_us: u64,
        output: &mut dyn EngineOutput,
    ) -> Result<u64, EngineError> {
        loop {
            let due_us = self.step(now_us, output)?;
            if due_us > now_us {
                return Ok(due_us);
            }
        }
    }

    /// Makes the first thing that is due, if one is, and says when the next is: before `now_us` if the engine was held
    /// up. What people ask is to be obeyed between two steps: *Private* must not wait until all that was missed is made.
    ///
    /// # Errors
    /// [`EngineError`]: this engine is of no more use.
    pub fn step(&mut self, now_us: u64, output: &mut dyn EngineOutput) -> Result<u64, EngineError> {
        let due_us = self.next_due_us(now_us);
        if due_us > now_us {
            return Ok(due_us);
        }
        self.go_through(due_us, output)?;
        Ok(self.next_due_us(now_us))
    }

    fn next_due_us(&self, now_us: u64) -> u64 {
        self.studio
            .next_due_us()
            .unwrap_or_else(|| self.next_look_us.max(now_us))
    }

    /// One moment, or one look at the cameras.
    fn go_through(
        &mut self,
        due_us: u64,
        output: &mut dyn EngineOutput,
    ) -> Result<(), EngineError> {
        let rate = self.studio.show().picture_rate();
        let mut players: Vec<MutexGuard<'_, Player>> =
            self.ways_in.iter().map(WayIn::lock).collect();
        // Already played, if this very moment is the one that made the live start.
        if self.played_at_us != Some(due_us) {
            self.played_at_us = Some(due_us);
            let samples = usize::try_from(rate.samples_per_picture()).unwrap_or(0);
            for (way, player) in self.ways_in.iter().zip(&mut players) {
                if player.play(due_us, samples).is_new {
                    // Every way in is one of the show's: it is not refused.
                    let _ = self.studio.picture(&way.id, due_us);
                }
            }
        }
        if self.studio.on_air() == OnAir::Live && !self.is_making {
            self.is_making = true;
            for line in &mut self.lines {
                line.begin(output)?;
            }
        }
        if self.studio.next_moment(due_us).is_none() {
            self.next_look_us = due_us + rate.time_us(1);
            if self.studio.on_air() != OnAir::Live {
                drop(players);
                self.end(output);
            }
            return Ok(());
        }
        let moment = self.studio.moment();
        for (seen_through, on) in self.seen_through.iter_mut().zip(&moment.cameras) {
            if let Some(on) = on {
                *seen_through = self.ways_in.iter().position(|way| way.id == *on);
            }
        }
        self.videos.prepare(self.studio.show(), moment);
        let sources = LiveSources {
            players: &players,
            on: &self.seen_through,
            videos: &self.videos,
        };
        for line in &mut self.lines {
            line.make(&self.studio, &sources, output)?;
        }
        Ok(())
    }

    /// Ends the live that was being made, if one was.
    fn end(&mut self, output: &mut dyn EngineOutput) {
        if core::mem::take(&mut self.is_making) {
            self.lines.iter_mut().for_each(OutputLine::end);
            output.ended();
        }
    }
}
