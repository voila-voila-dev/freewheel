//! One way in of a camera.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use studio::Id;
use studio_input::playback::Player;

/// One way in of a camera, and what plays it.
#[derive(Debug)]
pub struct WayIn {
    /// Which, as the show calls it.
    pub id: Id,
    /// What plays it, filled by a thread that decodes.
    pub player: Arc<Mutex<Player>>,
}

impl WayIn {
    /// A decoder that panicked leaves the player as it was between two pictures.
    pub(super) fn lock(&self) -> MutexGuard<'_, Player> {
        self.player.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
