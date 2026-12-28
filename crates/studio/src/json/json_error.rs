//! Why a JSON document was refused.

use core::fmt;

/// What is wrong, and where: `scenes[1].layers[0].opacity: must be from 0 to 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    /// The place: a path to a field, or a byte of the text.
    pub place: String,
    /// What is wrong there.
    pub problem: String,
}

impl JsonError {
    /// `problem`, at `place`.
    #[must_use]
    pub fn new(place: impl Into<String>, problem: impl Into<String>) -> Self {
        Self {
            place: place.into(),
            problem: problem.into(),
        }
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.place, self.problem)
    }
}

impl core::error::Error for JsonError {}
