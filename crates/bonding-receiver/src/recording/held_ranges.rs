//! Which bytes of a recording the server holds.

use bonding_protocol::freewheel::ByteRange;

/// A set of bytes, as runs in order, none empty, none touching another.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldRanges {
    runs: Vec<ByteRange>,
}

impl HeldRanges {
    /// Adds the bytes of `range`, joining the runs it touches. An empty range adds nothing.
    pub fn insert(&mut self, range: ByteRange) {
        if range.end <= range.start {
            return;
        }
        let first = self.runs.partition_point(|run| run.end < range.start);
        let last = self.runs.partition_point(|run| run.start <= range.end);
        let touched = self.runs.get(first..last).unwrap_or_default();
        let joined = ByteRange {
            start: touched
                .first()
                .map_or(range.start, |run| run.start.min(range.start)),
            end: touched
                .last()
                .map_or(range.end, |run| run.end.max(range.end)),
        };
        self.runs.splice(first..last, [joined]);
    }

    /// Adds every byte of `other`.
    pub fn insert_all(&mut self, other: &Self) {
        for run in &other.runs {
            self.insert(*run);
        }
    }

    /// Every byte of `range` is in the set.
    #[must_use]
    pub fn contains(&self, range: ByteRange) -> bool {
        let index = self.runs.partition_point(|run| run.end < range.end);
        self.runs
            .get(index)
            .is_some_and(|run| run.start <= range.start)
    }

    /// How many bytes it holds from the recording's start, without a hole.
    #[must_use]
    pub fn contiguous_bytes(&self) -> u64 {
        self.runs
            .first()
            .filter(|run| run.start == 0)
            .map_or(0, |run| run.end)
    }

    /// The runs past the [`contiguous`](Self::contiguous_bytes) ones, in order.
    #[must_use]
    pub fn beyond(&self) -> &[ByteRange] {
        let skipped = usize::from(self.contiguous_bytes() > 0);
        self.runs.get(skipped..).unwrap_or_default()
    }

    /// Every run, in order.
    #[must_use]
    pub fn runs(&self) -> &[ByteRange] {
        &self.runs
    }

    /// The offset just past the last byte it holds.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.runs.last().map_or(0, |run| run.end)
    }

    /// It holds nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.runs.clear();
    }
}
