//! Why a file of the show cannot be used.

use core::fmt;

use studio::scene::MediaFile;

/// Why a file of the show cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaError {
    /// Which.
    pub file: MediaFile,
    /// What is wrong with it.
    pub problem: String,
}

impl fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.file, self.problem)
    }
}

impl core::error::Error for MediaError {}
