//! From encoded units to pictures and samples. The decoders are libraries, in Rust; what is done
//! when the stream is damaged is ours.

mod h264_decoder;
mod h265_decoder;
mod keyframe;
mod picture_decoder;
mod picture_reader;
mod sound_reader;

pub use h264_decoder::H264Decoder;
pub use h265_decoder::H265Decoder;
pub use picture_decoder::{DecodeError, PictureDecoder};
pub use picture_reader::PictureReader;
pub use sound_reader::{DecodedSound, SoundReader};
