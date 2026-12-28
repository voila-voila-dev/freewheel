//! What can be adjusted.

/// How the studio reacts to a camera's absence, and how it changes scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Without a picture for this long, a way in is silent: another one takes over, or the waiting
    /// scene comes.
    pub silence_us: u64,
    /// A camera comes back on air once its pictures have flowed for this long without a silence: a
    /// link that comes and goes does not make the scenes blink.
    pub steady_us: u64,
    /// How long a fade between two scenes takes; 0 for a cut.
    pub fade_us: u64,
}

impl Default for Settings {
    /// 1 s, half a second, a third of a second.
    fn default() -> Self {
        Self {
            silence_us: 1_000_000,
            steady_us: 500_000,
            fade_us: 333_333,
        }
    }
}
