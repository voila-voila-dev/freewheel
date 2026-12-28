//! What viewers can be shown: scenes, each a list of layers, as in OBS Studio.
//!
//! The format is ours. It holds what an OBS scene says of a layer, so that importing one will need no
//! change of format; what the studio does not draw yet is told by
//! [`Show::not_drawn_yet`](crate::show::Show::not_drawn_yet).

mod color;
mod layer;
mod media_file;
mod one_scene;
mod placement;
mod source;

pub use color::Color;
pub use layer::Layer;
pub use media_file::MediaFile;
pub use one_scene::{Music, Scene};
pub use placement::{Crop, MOST_PIXELS, Placement};
pub use source::{Lettering, Source, ValueText};

pub(crate) use media_file::FILE_RULE;
pub(crate) use source::LONGEST_TEXT_BYTES;
