//! Encodes what an output shows and plays, once for all the places it goes to: H.264 with libx264,
//! AAC-LC with `rusty_aac`. Nothing here knows the network.

mod encoded;
mod encoding_error;
mod encoding_settings;
mod output_encoder;
mod sound_encoder;

pub use encoded::{Encoded, EncodedKind};
pub use encoding_error::EncodingError;
pub use encoding_settings::EncodingSettings;
pub use output_encoder::OutputEncoder;
pub use sound_encoder::{SAMPLES_PER_SECOND, sound_config};
