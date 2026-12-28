//! Why a picture or a sound was not encoded.

use core::fmt;

use h264_encoder::EncoderError;

/// Why a picture or a sound was not encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodingError {
    /// The picture.
    Picture(EncoderError),
    /// The sound.
    Sound(String),
}

impl fmt::Display for EncodingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Picture(error) => write!(formatter, "picture: {error}"),
            Self::Sound(error) => write!(formatter, "sound: {error}"),
        }
    }
}

impl core::error::Error for EncodingError {}

impl From<EncoderError> for EncodingError {
    fn from(error: EncoderError) -> Self {
        Self::Picture(error)
    }
}
