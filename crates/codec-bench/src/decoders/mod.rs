//! The candidates, one per file.

mod libde265;
mod openh264;
mod planes;
mod rust_h264;
mod rust_h265;

pub use libde265::Libde265;
pub use openh264::Openh264;
pub use rust_h264::RustH264;
pub use rust_h265::RustH265;

use crate::{Codec, PictureDecoder};

/// Names [`open`] takes, with the codec each decodes.
pub const NAMES: [(&str, Codec); 4] = [
    ("rusty_h265", Codec::H265),
    ("libde265", Codec::H265),
    ("rusty_h264", Codec::H264),
    ("openh264", Codec::H264),
];

/// Opens a candidate by name; `None` when it is unknown or its library was not there at build
/// time.
#[must_use]
pub fn open(name: &str) -> Option<(Codec, Box<dyn PictureDecoder>)> {
    let codec = NAMES.iter().find(|(known, _)| *known == name)?.1;
    let decoder: Box<dyn PictureDecoder> = match name {
        "rusty_h265" => Box::new(RustH265::new()),
        "libde265" => Box::new(Libde265::open()?),
        "rusty_h264" => Box::new(RustH264::new()),
        _ => Box::new(Openh264::open()?),
    };
    Some((codec, decoder))
}
