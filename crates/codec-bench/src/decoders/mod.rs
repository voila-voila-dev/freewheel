//! The decoders kept, one per file. The C++ ones they were measured against are in commit `efb9011`.

mod rust_h264;
mod rust_h265;

pub use rust_h264::RustH264;
pub use rust_h265::RustH265;

use crate::{Codec, PictureDecoder};

/// Names [`open`] takes, with the codec each decodes.
pub const NAMES: [(&str, Codec); 2] = [("rusty_h265", Codec::H265), ("rusty_h264", Codec::H264)];

/// Opens a decoder by name; `None` when it is unknown.
#[must_use]
pub fn open(name: &str) -> Option<(Codec, Box<dyn PictureDecoder>)> {
    let codec = NAMES.iter().find(|(known, _)| *known == name)?.1;
    let decoder: Box<dyn PictureDecoder> = match name {
        "rusty_h265" => Box::new(RustH265::new()),
        _ => Box::new(RustH264::new()),
    };
    Some((codec, decoder))
}
