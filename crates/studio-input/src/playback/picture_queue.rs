//! Pictures waiting for their time.

use std::collections::VecDeque;

use studio_composition::Picture;

/// The memory pictures may take while they wait: over two seconds of 1080p30, far more than the
/// clock asks for.
const MOST_BYTES: usize = 256 * 1024 * 1024;

/// Pictures waiting for their time, and the one shown.
#[derive(Debug, Default)]
pub(super) struct PictureQueue {
    /// By time: B-frames come in another order.
    waiting: VecDeque<(i64, Picture)>,
    shown: Option<(i64, Picture)>,
    /// Pictures already used, whose memory is used again.
    spare: Vec<Picture>,
}

impl PictureQueue {
    /// Takes a picture and leaves another in its place, whatever it holds.
    pub(super) fn put(&mut self, media_us: i64, picture: &mut Picture) {
        let is_late = |shown: &(i64, Picture)| shown.0 >= media_us;
        if self.shown.as_ref().is_some_and(is_late) {
            return;
        }
        let spare = self.spare.pop().unwrap_or_default();
        let taken = std::mem::replace(picture, spare);
        let most = MOST_BYTES / taken.bytes().len().max(1);
        let at = self.waiting.partition_point(|(at, _)| *at <= media_us);
        self.waiting.insert(at, (media_us, taken));
        while self.waiting.len() > most.max(1) {
            self.drop_first();
        }
    }

    /// Shows what is due at `media_us`, for `moment_us`; whether it is a new picture.
    ///
    /// The camera makes about as many pictures as the studio, never exactly at the same time. One is
    /// shown up to half a moment early, and left out only once the next is due too: they follow one
    /// another evenly, where the last one due would now stay twice, now be skipped.
    pub(super) fn show(&mut self, media_us: i64, moment_us: i64) -> bool {
        while let Some((_, second)) = self.waiting.front().zip(self.waiting.get(1))
            && second.0 <= media_us
        {
            self.drop_first();
        }
        let is_due = |(at, _): &(i64, Picture)| *at <= media_us + moment_us / 2;
        if !self.waiting.front().is_some_and(is_due) {
            return false;
        }
        if let Some((_, before)) = std::mem::replace(&mut self.shown, self.waiting.pop_front()) {
            self.spare.push(before);
        }
        true
    }

    pub(super) fn shown(&self) -> Option<&Picture> {
        self.shown.as_ref().map(|(_, picture)| picture)
    }

    fn drop_first(&mut self) {
        if let Some((_, picture)) = self.waiting.pop_front() {
            self.spare.push(picture);
        }
    }
}
