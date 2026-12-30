//! What moves in a scene, at one moment.

use std::sync::MutexGuard;

use studio::scene::MediaFile;
use studio_composition::{LivePictures, LiveSounds, Picture, Sample};
use studio_input::playback::{Played, Player};
use studio_input::video::Videos;

/// The cameras and the videos, as they are played at one moment.
pub(super) struct LiveSources<'a> {
    /// What each way in plays.
    pub players: &'a [MutexGuard<'a, Player>],
    /// For each camera of the show, the place of its way in.
    pub on: &'a [Option<usize>],
    pub videos: &'a Videos,
}

impl LiveSources<'_> {
    fn played(&self, camera: usize) -> Option<Played<'_>> {
        let way = self.on.get(camera).copied().flatten()?;
        self.players.get(way).map(|player| player.last_played())
    }
}

impl LivePictures for LiveSources<'_> {
    fn camera(&self, index: usize) -> Option<&Picture> {
        self.played(index)?.picture
    }

    fn video(&self, file: &MediaFile, position: u64) -> Option<&Picture> {
        self.videos.picture(file, position)
    }
}

impl LiveSounds for LiveSources<'_> {
    fn camera(&self, index: usize) -> Option<&[Sample]> {
        self.played(index)?.sound
    }
}
