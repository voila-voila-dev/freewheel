//! What freewheel studio could decode with, and what composing a picture costs, measured before
//! anything is chosen (`docs/technical/plans/m2.md`, step 1). `labs/codecs/bench.sh` runs it. A lab
//! tool: the studio never links it.

mod access_units;
mod composition;
mod cpu_time;
mod damage;
pub mod decoders;
mod picture;
mod picture_decoder;
mod timings;

pub use access_units::{Codec, access_units};
pub use composition::{Composition, Overlay};
pub use cpu_time::cpu_time;
pub use damage::Damage;
pub use picture::Picture;
pub use picture_decoder::{DecodeError, PictureDecoder};
pub use timings::Timings;
