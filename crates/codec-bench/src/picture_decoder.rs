//! What every candidate decoder does.

use crate::Picture;

/// Why a decoder refused an access unit. It goes on with the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub String);

/// A decoder fed one access unit at a time, as they arrive from the box.
pub trait PictureDecoder {
    /// Decodes one Annex B access unit; `on_picture` gets each picture that is ready, copied out of
    /// the decoder (the studio needs its own copy, so that copy is part of the cost).
    ///
    /// # Errors
    /// [`DecodeError`] when some of the unit was refused; pictures may have come all the same.
    fn decode(
        &mut self,
        access_unit: &[u8],
        on_picture: &mut dyn FnMut(&Picture),
    ) -> Result<(), DecodeError>;

    /// The end of the stream: gives the pictures still held.
    ///
    /// # Errors
    /// [`DecodeError`] as for [`decode`](Self::decode).
    fn finish(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError>;
}
