//! What decoding costs freewheel studio, and what composing a picture does, measured
//! apart (`docs/technical/plans/m2.md`, step 1). `labs/codecs/bench.sh` runs it. A lab
//! tool: the studio never links it.

mod access_units;
mod cpu_time;
mod damage;
pub mod decoders;
mod picture_decoder;
mod timings;

pub use access_units::{Codec, access_units};
pub use cpu_time::cpu_time;
pub use damage::Damage;
pub use picture_decoder::{DecodeError, PictureDecoder};
pub use studio_composition::Picture;
pub use timings::Timings;
