//! What the reader gives.

use super::{StreamKind, Timestamp};

/// One picture, or a few frames of sound, still encoded (a PES packet's content).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit<'a> {
    /// What it holds.
    pub kind: StreamKind,
    /// When it is shown or heard.
    pub shown_at: Option<Timestamp>,
    /// When it is decoded: before `shown_at` for pictures sent out of order.
    pub decoded_at: Option<Timestamp>,
    /// Part of it was lost on the way.
    pub damaged: bool,
    /// Something was lost between the unit before and this one, perhaps whole units.
    pub after_loss: bool,
    /// Annex B for pictures, ADTS frames for sound.
    pub bytes: &'a [u8],
}
