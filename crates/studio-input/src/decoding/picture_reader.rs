//! Pictures of a stream that may be damaged.

use studio_composition::Picture;

use super::keyframe::is_keyframe;
use super::{H264Decoder, H265Decoder, PictureDecoder};
use crate::mpeg_ts::{StreamKind, Unit};

/// Gives the pictures of a camera, and only whole ones: each is built on the one before, so after a
/// loss nothing is given until the next keyframe, which needs nothing of the past. A picture that
/// stays still a moment is better than one that smears.
#[derive(Default)]
pub struct PictureReader {
    /// `None` until the next keyframe, which gets a new decoder: after an error, the old one may
    /// refuse everything (CI 52281899880).
    decoder: Option<(StreamKind, Box<dyn PictureDecoder>)>,
}

impl PictureReader {
    /// Waits for a keyframe.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next picture of the stream, to be shown at `time`; `on_picture` as for
    /// [`PictureDecoder::decode`].
    pub fn read(
        &mut self,
        unit: &Unit<'_>,
        time: i64,
        on_picture: &mut dyn FnMut(i64, &mut Picture),
    ) {
        let goes_on = matches!(&self.decoder, Some((kind, _)) if *kind == unit.kind);
        if unit.damaged || unit.after_loss || !goes_on {
            // What came before the hole is whole.
            self.finish(on_picture);
            if unit.damaged {
                return;
            }
        }
        if self.decoder.is_none() && is_keyframe(unit.kind, unit.bytes) {
            self.decoder = open(unit.kind).map(|decoder| (unit.kind, decoder));
        }
        if let Some((_, decoder)) = &mut self.decoder
            && decoder.decode(unit.bytes, time, on_picture).is_err()
        {
            self.decoder = None;
        }
    }

    /// Nothing follows what was read: gives what is left of it, and waits for a keyframe.
    pub fn finish(&mut self, on_picture: &mut dyn FnMut(i64, &mut Picture)) {
        if let Some((_, mut decoder)) = self.decoder.take() {
            // Whatever is wrong with it, it is not used again.
            let _ = decoder.finish(on_picture);
        }
    }
}

fn open(kind: StreamKind) -> Option<Box<dyn PictureDecoder>> {
    match kind {
        StreamKind::H264 => Some(Box::new(H264Decoder::new())),
        StreamKind::H265 => Some(Box::new(H265Decoder::new())),
        StreamKind::Aac => None,
    }
}
