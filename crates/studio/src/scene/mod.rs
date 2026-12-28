//! What viewers can be shown: scenes, each a list of layers, as in OBS Studio.
//!
//! The format is ours. It holds what an OBS scene says of a layer, so that importing one will need no
//! change of format; what the studio does not draw yet is told by [`SceneCollection::not_drawn_yet`].
//! Its schema for TypeScript is `packages/domain/src/studio/`; both read
//! `packages/domain/fixtures/scenes-every-field.json`.

mod color;
mod layer;
mod placement;
mod scene_collection;
mod scene_id;
mod single_scene;
mod source;

pub use color::Color;
pub use layer::Layer;
pub use placement::{Crop, MOST_PIXELS, Placement};
pub use scene_collection::{FORMAT_VERSION, SceneCollection};
pub use scene_id::SceneId;
pub use single_scene::{Music, Scene};
pub use source::{Info, Lettering, Source};
