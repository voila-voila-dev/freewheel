//! `rusty_h265`: H.265 in Rust.

use rusty_h265::{Decoder, Frame};

use crate::{DecodeError, Picture, PictureDecoder};

/// `rusty_h265`'s decoder. It keeps samples on 16 bits: narrowing them is part of its cost.
#[derive(Default)]
pub struct RustH265 {
    decoder: Decoder,
    picture: Picture,
}

/// The largest picture accepted: 4K, far under the library's own limit.
const MAX_LUMA_SAMPLES: u64 = 3840 * 2176;

impl RustH265 {
    /// A decoder waiting for its first keyframe.
    #[must_use]
    pub fn new() -> Self {
        let mut decoder = Decoder::new();
        decoder.max_luma_samples = MAX_LUMA_SAMPLES;
        Self {
            decoder,
            picture: Picture::default(),
        }
    }

    fn give_pictures(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        while let Ok(frame) = self.decoder.next_frame() {
            if !copy(&frame, &mut self.picture) {
                return Err(DecodeError("not an 8-bit 4:2:0 picture".to_owned()));
            }
            on_picture(&self.picture);
        }
        Ok(())
    }
}

/// Copies the visible part of a frame, 16 bits to 8; false if it is not 8-bit 4:2:0.
fn copy(frame: &Frame, picture: &mut Picture) -> bool {
    let source = &frame.picture;
    if source.chroma_format_idc != 1 || source.bit_depth_luma != 8 || source.bit_depth_chroma != 8 {
        return false;
    }
    let (left, top, width, height) = source.crop;
    picture.resize(width, height);
    let row_width = picture.width();
    for (index, target) in picture.planes_mut().into_iter().enumerate() {
        let divisor = if index == 0 { 1 } else { 2 };
        let plane = &source.planes[index];
        for (row, bytes) in target.chunks_exact_mut(row_width / divisor).enumerate() {
            let start = (top / divisor + row) * plane.stride + left / divisor;
            let Some(samples) = plane.data.get(start..start + bytes.len()) else {
                return false;
            };
            for (byte, sample) in bytes.iter_mut().zip(samples) {
                *byte = sample.to_le_bytes()[0];
            }
        }
    }
    true
}

impl PictureDecoder for RustH265 {
    fn decode(
        &mut self,
        access_unit: &[u8],
        on_picture: &mut dyn FnMut(&Picture),
    ) -> Result<(), DecodeError> {
        let pushed = self.decoder.push_annexb(access_unit, None);
        self.give_pictures(on_picture)?;
        pushed.map_err(|error| DecodeError(error.to_string()))
    }

    fn finish(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        self.decoder.flush();
        self.give_pictures(on_picture)
    }
}
