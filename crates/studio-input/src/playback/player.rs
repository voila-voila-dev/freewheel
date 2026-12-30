//! What a camera shows and says, moment after moment.

use studio::show::SAMPLES_PER_SECOND;
use studio_composition::{Picture, Sample};

use super::media_clock::MediaClock;
use super::picture_queue::PictureQueue;
use super::sound_queue::SoundQueue;
use crate::decoding::DecodedSound;
use crate::mpeg_ts::Timestamp;

/// Plays what a camera sends, its pictures and its sound together, at the pace of the studio. It has
/// no clock of its own: `now_us` is the studio's, in microseconds from any fixed instant.
#[derive(Debug, Default)]
pub struct Player {
    clock: MediaClock,
    pictures: PictureQueue,
    sound: SoundQueue,
    samples: Vec<Sample>,
    is_new: bool,
    is_heard: bool,
}

/// What a camera gives for one moment.
#[derive(Debug, Clone, Copy)]
pub struct Played<'a> {
    /// Its last picture; `None` before the first one.
    pub picture: Option<&'a Picture>,
    /// That picture was not shown before: the camera is there.
    pub is_new: bool,
    /// Its sound, as long as the moment; `None` when there is none.
    pub sound: Option<&'a [Sample]>,
}

impl Player {
    /// Plays nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The camera is back, after an absence: its times start anywhere.
    pub const fn restart(&mut self) {
        self.clock.forget();
    }

    /// Takes a picture to be shown at `stamp` on the camera's clock, and leaves another in its place,
    /// whose memory can be used again.
    pub fn put_picture(&mut self, now_us: u64, stamp: Timestamp, picture: &mut Picture) {
        let media_us = self.clock.place(stamp, now_us);
        self.pictures.put(media_us, picture);
    }

    /// Takes a sound heard [`DecodedSound::time_us`] after `stamp` on the camera's clock.
    pub fn put_sound(&mut self, now_us: u64, stamp: Timestamp, sound: &DecodedSound<'_>) {
        let media_us = self.clock.place(stamp, now_us) + sound.time_us;
        self.sound.put(media_us, sound);
    }

    /// What is played from `now_us` on, for a moment of `samples` samples at 48 kHz. To be asked for
    /// every moment, one after the other.
    pub fn play(&mut self, now_us: u64, samples: usize) -> Played<'_> {
        self.clock.advance(now_us);
        let media_us = self.clock.media_us();
        let moment_us = samples as u64 * 1_000_000 / SAMPLES_PER_SECOND;
        self.is_new = self
            .pictures
            .show(media_us, i64::try_from(moment_us).unwrap_or(0));
        self.samples.resize(samples, [0.0; 2]);
        self.is_heard = self
            .sound
            .play(media_us, self.clock.is_holding(), &mut self.samples);
        self.last_played()
    }

    /// What [`play`](Self::play) gave last.
    #[must_use]
    pub fn last_played(&self) -> Played<'_> {
        Played {
            picture: self.pictures.shown(),
            is_new: self.is_new,
            sound: self.is_heard.then_some(self.samples.as_slice()),
        }
    }
}
