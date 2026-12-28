//! CPU time of this process, all threads.

use std::time::Duration;

/// Linux counts in ticks of 1/100 s (`USER_HZ`, the same on every architecture we use).
const MILLISECONDS_PER_TICK: u64 = 10;
/// Position of `utime` after the command name in `/proc/self/stat`; `stime` follows.
const USER_TIME_FIELD: usize = 11;

/// User and system time spent so far, to 10 ms; `None` where `/proc` does not say.
#[must_use]
pub fn cpu_time() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let after_name = stat.rsplit_once(')')?.1;
    let mut fields = after_name.split_whitespace().skip(USER_TIME_FIELD);
    let user: u64 = fields.next()?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(Duration::from_millis(
        (user + system) * MILLISECONDS_PER_TICK,
    ))
}
