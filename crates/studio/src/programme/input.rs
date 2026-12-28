//! The ways the camera's stream comes in.

use super::Settings;

/// How many ways in there are: our transport and SRTLA.
pub const INPUTS: usize = 2;

/// One way in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputId {
    /// freewheel's own transport.
    Freewheel,
    /// SRTLA, for other senders.
    Srtla,
}

impl InputId {
    /// Every way in.
    pub const ALL: [Self; INPUTS] = [Self::Freewheel, Self::Srtla];

    pub(super) const fn index(self) -> usize {
        self as usize
    }
}

/// When one way in gave pictures.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Input {
    last_picture_us: Option<u64>,
    /// The first picture since its last silence.
    flowing_since_us: u64,
}

impl Input {
    pub fn picture(&mut self, now_us: u64, settings: &Settings) {
        if !self.is_flowing(now_us, settings) {
            self.flowing_since_us = now_us;
        }
        self.last_picture_us = Some(now_us);
    }

    pub fn is_flowing(&self, now_us: u64, settings: &Settings) -> bool {
        self.last_picture_us
            .is_some_and(|last| now_us.saturating_sub(last) < settings.silence_us)
    }

    /// Pictures from one end of [`Settings::steady_us`] to the other, not one stray picture.
    pub fn is_steady(&self, now_us: u64, settings: &Settings) -> bool {
        self.is_flowing(now_us, settings)
            && self.last_picture_us.is_some_and(|last| {
                last.saturating_sub(self.flowing_since_us) >= settings.steady_us
            })
    }
}
