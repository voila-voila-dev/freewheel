//! When to try again.

use std::time::Duration;

/// The wait after a first failure: a cut is most often over at once.
const FIRST: Duration = Duration::from_secs(1);
/// The longest wait: Twitch holds a live 90 s, so several tries fit in it.
const LONGEST: Duration = Duration::from_secs(10);

/// How long to wait after this many failures in a row: twice as long each time, to a limit. Never gives
/// up: only a person ends a live.
#[must_use]
pub fn retry_after(failures: u32) -> Duration {
    let doubled = 2u32.saturating_pow(failures.saturating_sub(1));
    FIRST.saturating_mul(doubled).min(LONGEST)
}
