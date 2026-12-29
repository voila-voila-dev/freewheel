//! A panic of the SRT library costs what it was doing, never the studio.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// `None` if `work` panicked: whatever it was changing must then be dropped.
pub(super) fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}
