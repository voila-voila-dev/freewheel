//! `rusty_h264`: H.264 in Rust.

use rusty_h264_decoder::{Decoder, au_is_idr};

use crate::{DecodeError, Picture, PictureDecoder};

/// `rusty_h264`'s decoder. It gives pictures in decoding order: right for a stream without
/// B-frames, which is what a live encoder sends.
///
/// After damage, it can refuse everything that follows, later keyframes included (CI
/// 52281899880: 40 damaged streams of 200). A keyframe needs nothing of the past, so the first one
/// after an error gets a new decoder.
#[derive(Default)]
pub struct RustH264 {
    decoder: Decoder,
    picture: Picture,
    damaged: bool,
}

impl RustH264 {
    /// A decoder waiting for its first keyframe.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl PictureDecoder for RustH264 {
    fn decode(
        &mut self,
        access_unit: &[u8],
        on_picture: &mut dyn FnMut(&Picture),
    ) -> Result<(), DecodeError> {
        if self.damaged && au_is_idr(access_unit) {
            self.decoder = Decoder::new();
            self.damaged = false;
        }
        let frame = self.decoder.decode(access_unit).map_err(|error| {
            self.damaged = true;
            DecodeError(format!("{error:?}"))
        })?;
        let Some(frame) = frame else {
            return Ok(());
        };
        self.picture.resize(frame.width, frame.height);
        for (target, source) in self
            .picture
            .planes_mut()
            .into_iter()
            .zip([&frame.y, &frame.u, &frame.v])
        {
            if target.len() != source.len() {
                return Err(DecodeError("not a 4:2:0 picture".to_owned()));
            }
            target.copy_from_slice(source);
        }
        self.decoder.recycle_frame(frame);
        on_picture(&self.picture);
        Ok(())
    }

    fn finish(&mut self, _: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        Ok(())
    }
}
