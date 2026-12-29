//! One clock for the pictures and the sound of a camera.

use crate::mpeg_ts::Timestamp;

/// How long before it is played the latest of what a camera sends is wanted here. Long enough for
/// decoding and for a busy machine, short next to the 2 s SRT holds.
const WANTED_AHEAD_US: i64 = 200_000;
/// Closer than this to its time, something may miss it: a moment of 25 pictures a second lasts 40 ms.
const LEAST_AHEAD_US: i64 = 60_000;
/// Later than this, or further ahead, a time says nothing any more: the camera's clock jumped.
const FARTHEST_US: i64 = 1_500_000;
/// What is ahead is looked at over this long, to see the latest of the pictures and of the sound.
const LOOK_EVERY_US: i64 = 2_000_000;
/// The error a clock corrects in this long.
const CORRECT_IN_S: i64 = 20;
/// The fastest correction, in millionths: nobody hears it (a thirtieth of a semitone), and it is far
/// more than two quartz clocks differ by.
const FASTEST_CORRECTION_PPM: i64 = 2_000;
/// The camera's clock is read from a fixed point, moved when it is this far.
const MOVE_ANCHOR_AFTER_US: i64 = 3_600_000_000;

const NANOSECONDS_PER_MICROSECOND: i64 = 1_000;

/// The media time: where the studio is in what the camera filmed, in microseconds. It never goes
/// back, and what a camera sends after it returns comes after what it sent before.
#[derive(Debug, Default)]
pub(super) struct MediaClock {
    media_ns: i64,
    /// The studio's time when `media_ns` was right.
    at_us: u64,
    correction_ppm: i64,
    /// The time still to spend standing still, to wait for what is late.
    hold_us: i64,
    /// A time of the camera, and the media time it is.
    anchor: Option<(Timestamp, i64)>,
    /// The latest media time given.
    furthest_us: i64,
    /// The least that was ahead since the last look, and when that was.
    least_ahead_us: Option<i64>,
    looked_at_us: i64,
}

impl MediaClock {
    /// What comes next has nothing to do with the times before.
    pub(super) const fn forget(&mut self) {
        self.anchor = None;
    }

    /// The media time of what the camera says to play at `stamp`, received and decoded at `now_us`.
    pub(super) fn place(&mut self, stamp: Timestamp, now_us: u64) -> i64 {
        self.advance(now_us);
        let now = self.media_us();
        let expected = self
            .anchor
            .map(|(at, media_us)| media_us + stamp.microseconds_since(at))
            .filter(|media_us| (media_us - now).abs() <= FARTHEST_US);
        let media_us = expected.unwrap_or_else(|| {
            self.least_ahead_us = None;
            self.looked_at_us = now;
            self.hold_us = 0;
            (now + WANTED_AHEAD_US).max(self.furthest_us + 1)
        });
        if expected.is_none()
            || self
                .anchor
                .is_some_and(|(_, at_us)| media_us - at_us > MOVE_ANCHOR_AFTER_US)
        {
            self.anchor = Some((stamp, media_us));
        }
        self.furthest_us = self.furthest_us.max(media_us);
        self.look(media_us - now + self.hold_us, now);
        media_us
    }

    /// Brings the clock to `now_us`.
    pub(super) fn advance(&mut self, now_us: u64) {
        let elapsed = i64::try_from(now_us.saturating_sub(self.at_us)).unwrap_or(0);
        self.at_us = self.at_us.max(now_us);
        let held = self.hold_us.min(elapsed);
        self.hold_us -= held;
        let elapsed = elapsed - held;
        self.media_ns += elapsed * NANOSECONDS_PER_MICROSECOND
            + elapsed * self.correction_ppm / NANOSECONDS_PER_MICROSECOND;
    }

    pub(super) const fn media_us(&self) -> i64 {
        self.media_ns / NANOSECONDS_PER_MICROSECOND
    }

    /// It stands still, waiting for what is late.
    pub(super) const fn is_holding(&self) -> bool {
        self.hold_us > 0
    }

    /// Something came `ahead_us` before its time: waits if that is too late, and otherwise goes a
    /// little faster or slower so that it is as wanted.
    fn look(&mut self, ahead_us: i64, now: i64) {
        if ahead_us < LEAST_AHEAD_US {
            self.hold_us += WANTED_AHEAD_US - ahead_us;
            self.least_ahead_us = None;
            self.looked_at_us = now;
            return;
        }
        let least = self
            .least_ahead_us
            .map_or(ahead_us, |least| least.min(ahead_us));
        self.least_ahead_us = Some(least);
        if now - self.looked_at_us >= LOOK_EVERY_US {
            self.correction_ppm = ((least - WANTED_AHEAD_US) / CORRECT_IN_S)
                .clamp(-FASTEST_CORRECTION_PPM, FASTEST_CORRECTION_PPM);
            self.least_ahead_us = None;
            self.looked_at_us = now;
        }
    }
}
