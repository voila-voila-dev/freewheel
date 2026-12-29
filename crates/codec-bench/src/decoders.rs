//! The studio's decoders, by name. Those they were measured against are in commit `efb9011`.

use studio_input::decoding::{H264Decoder, H265Decoder, PictureDecoder};

use crate::Codec;

/// Names [`open`] takes, with the codec each decodes.
pub const NAMES: [(&str, Codec); 2] = [("rusty_h265", Codec::H265), ("rusty_h264", Codec::H264)];

/// Opens a decoder by name; `None` when it is unknown.
#[must_use]
pub fn open(name: &str) -> Option<(Codec, Box<dyn PictureDecoder>)> {
    let codec = NAMES.iter().find(|(known, _)| *known == name)?.1;
    let decoder: Box<dyn PictureDecoder> = match codec {
        Codec::H265 => Box::new(H265Decoder::new()),
        Codec::H264 => Box::new(H264Decoder::new()),
    };
    Some((codec, decoder))
}
