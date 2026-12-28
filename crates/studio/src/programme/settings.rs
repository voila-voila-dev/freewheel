//! What can be adjusted.

/// Pictures the studio makes in a second.
pub const PICTURES_PER_SECOND: u64 = 30;

/// How the studio reacts to the camera's absence, and how it changes scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Without a picture for this long, a way in is silent: the other one takes over, or the waiting
    /// scene comes.
    pub silence_us: u64,
    /// The camera comes back on air once its pictures have flowed for this long without a silence:
    /// a link that comes and goes does not make the scenes blink.
    pub steady_us: u64,
    /// Without a picture for this long, the live ends.
    pub long_absence_us: u64,
    /// Pictures a fade between two scenes takes; 0 for a cut.
    pub fade_pictures: u32,
}

impl Default for Settings {
    /// 1 s, half a second, 15 minutes (Emilien, 2026-12-28) and a third of a second.
    fn default() -> Self {
        Self {
            silence_us: 1_000_000,
            steady_us: 500_000,
            long_absence_us: 15 * 60 * 1_000_000,
            fade_pictures: 10,
        }
    }
}
