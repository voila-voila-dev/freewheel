//! H.265, by `rusty_h265`.

use rusty_h265::{Decoder, Frame};
use studio_composition::Picture;

use super::{DecodeError, PictureDecoder};

/// The largest picture accepted: 4K, far under the library's own limit.
const MAX_LUMA_SAMPLES: u64 = 3840 * 2176;

/// Decodes H.265. A picture comes out when the next one goes in. Samples are on 16 bits in the
/// library: narrowing them is part of the cost.
pub struct H265Decoder {
    decoder: Decoder,
    picture: Picture,
}

impl Default for H265Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl H265Decoder {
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

    fn give_pictures(
        &mut self,
        on_picture: &mut dyn FnMut(i64, &mut Picture),
    ) -> Result<(), DecodeError> {
        while let Ok(frame) = self.decoder.next_frame() {
            if !copy(&frame, &mut self.picture) {
                return Err(DecodeError("not an 8-bit 4:2:0 picture".to_owned()));
            }
            if let Some(time) = frame.pts {
                on_picture(time, &mut self.picture);
            }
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
    if row_width == 0 {
        return false;
    }
    for (index, target) in picture.planes_mut().into_iter().enumerate() {
        let divisor = if index == 0 { 1 } else { 2 };
        let Some(plane) = source.planes.get(index) else {
            return false;
        };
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

impl PictureDecoder for H265Decoder {
    fn decode(
        &mut self,
        unit: &[u8],
        time: i64,
        on_picture: &mut dyn FnMut(i64, &mut Picture),
    ) -> Result<(), DecodeError> {
        let pushed = self.decoder.push_annexb(unit, Some(time));
        self.give_pictures(on_picture)?;
        pushed.map_err(|error| DecodeError(error.to_string()))
    }

    fn finish(&mut self, on_picture: &mut dyn FnMut(i64, &mut Picture)) -> Result<(), DecodeError> {
        self.decoder.flush();
        self.give_pictures(on_picture)
    }
}
