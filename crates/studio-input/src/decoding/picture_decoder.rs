//! What every decoder of pictures does.

use core::fmt;

use studio_composition::Picture;

/// Why a decoder refused a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl core::error::Error for DecodeError {}

/// A decoder given one encoded picture at a time.
pub trait PictureDecoder: Send {
    /// Decodes one picture, in Annex B, to be shown at `time` (any unit). `on_picture` gets each
    /// picture that is ready, with its own time: it may take it, and leave another in its place, whose
    /// memory is used again.
    ///
    /// # Errors
    /// [`DecodeError`] when some of it was refused; pictures may have come all the same.
    fn decode(
        &mut self,
        unit: &[u8],
        time: i64,
        on_picture: &mut dyn FnMut(i64, &mut Picture),
    ) -> Result<(), DecodeError>;

    /// The end of the stream: gives the pictures still held.
    ///
    /// # Errors
    /// [`DecodeError`] as for [`decode`](Self::decode).
    fn finish(&mut self, on_picture: &mut dyn FnMut(i64, &mut Picture)) -> Result<(), DecodeError>;
}
