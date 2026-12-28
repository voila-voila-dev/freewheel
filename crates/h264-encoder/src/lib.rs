//! H.264 encoding with libx264, through a small C shim (`shim/x264_shim.c`): for the lab, with a
//! bitrate that can change while it runs (M1b step 5), and for what freewheel studio sends to the
//! platforms (M2 step 4). libx264 is GPL-2.0: this crate is never linked into anything on the box,
//! which encodes with Rockchip MPP (`docs/technical/decisions.md`).
//!
//! Without libx264 at build time, [`Encoder::open`] always fails with
//! [`EncoderError::Unavailable`].

mod encoded_picture;
mod encoder;
mod encoder_error;
mod encoder_settings;

pub use encoded_picture::EncodedPicture;
pub use encoder::Encoder;
pub use encoder_error::EncoderError;
pub use encoder_settings::{EncoderSettings, Purpose};
