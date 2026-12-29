//! H.264, by `rusty_h264`.

use rusty_h264_decoder::Decoder;
use studio_composition::Picture;

use super::{DecodeError, PictureDecoder};

/// Decodes H.264. Pictures come in the order they are sent, each with its time: those of a stream
/// with B-frames are to be put back in order by time.
#[derive(Default)]
pub struct H264Decoder {
    decoder: Decoder,
    picture: Picture,
}

impl H264Decoder {
    /// A decoder waiting for its first keyframe.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl PictureDecoder for H264Decoder {
    fn decode(
        &mut self,
        unit: &[u8],
        time: i64,
        on_picture: &mut dyn FnMut(i64, &mut Picture),
    ) -> Result<(), DecodeError> {
        let frame = self
            .decoder
            .decode(unit)
            .map_err(|error| DecodeError(format!("{error:?}")))?;
        let Some(frame) = frame else {
            return Ok(());
        };
        self.picture.resize(frame.width, frame.height);
        let planes = [&frame.y, &frame.u, &frame.v];
        for (target, source) in self.picture.planes_mut().into_iter().zip(planes) {
            if target.len() != source.len() {
                return Err(DecodeError("not a 4:2:0 picture".to_owned()));
            }
            target.copy_from_slice(source);
        }
        self.decoder.recycle_frame(frame);
        on_picture(time, &mut self.picture);
        Ok(())
    }

    fn finish(&mut self, _: &mut dyn FnMut(i64, &mut Picture)) -> Result<(), DecodeError> {
        Ok(())
    }
}
