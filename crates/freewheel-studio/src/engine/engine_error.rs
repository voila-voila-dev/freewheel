//! What the engine cannot go on after.

use core::fmt;
use std::io;

use studio_encoding::EncodingError;

/// What the engine cannot go on after: the program ends, and the system starts it again.
#[derive(Debug)]
pub enum EngineError {
    /// An encoder refused its settings, or failed.
    Encoding(EncodingError),
    /// The system refuses what the platforms need.
    Output(io::Error),
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encoding(error) => write!(formatter, "encoding: {error}"),
            Self::Output(error) => write!(formatter, "platforms: {error}"),
        }
    }
}

impl core::error::Error for EngineError {}

impl From<EncodingError> for EngineError {
    fn from(error: EncodingError) -> Self {
        Self::Encoding(error)
    }
}

impl From<io::Error> for EngineError {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}
