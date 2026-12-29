//! From decoding to playing.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use studio_composition::Picture;

use super::StreamOutput;
use crate::decoding::DecodedSound;
use crate::mpeg_ts::Timestamp;
use crate::playback::Player;

/// Puts what is decoded in the player, with the time it is.
pub(super) struct PlayerOutput {
    pub(super) player: Arc<Mutex<Player>>,
    /// Where the studio's time starts.
    pub(super) began: Instant,
}

impl PlayerOutput {
    fn with_player(&self, work: impl FnOnce(&mut Player, u64)) {
        let mut player = lock(&self.player);
        let now_us = u64::try_from(self.began.elapsed().as_micros()).unwrap_or(u64::MAX);
        work(&mut player, now_us);
    }
}

impl StreamOutput for PlayerOutput {
    fn restart(&mut self) {
        self.with_player(|player, _| player.restart());
    }

    fn picture(&mut self, stamp: Timestamp, picture: &mut Picture) {
        self.with_player(|player, now_us| player.put_picture(now_us, stamp, picture));
    }

    fn sound(&mut self, stamp: Timestamp, sound: &DecodedSound<'_>) {
        self.with_player(|player, now_us| player.put_sound(now_us, stamp, sound));
    }
}

/// A panic elsewhere leaves the player as it was between two pictures.
pub(super) fn lock(player: &Mutex<Player>) -> MutexGuard<'_, Player> {
    player.lock().unwrap_or_else(PoisonError::into_inner)
}
