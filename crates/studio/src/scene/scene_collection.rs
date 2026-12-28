//! All the scenes of a studio, and the three that have a role.

use super::source::read_scene_id;
use super::{Scene, SceneId, Source};
use crate::json::{Fields, Json, JsonError, parse};

/// The format's version, written in each file.
pub const FORMAT_VERSION: f64 = 1.0;

/// The scenes, checked: identifiers are unique, every scene named exists, no scene contains itself,
/// and neither the waiting scene nor the private one shows the camera.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCollection {
    scenes: Vec<Scene>,
    first: SceneId,
    waiting: SceneId,
    private: SceneId,
}

impl SceneCollection {
    /// Reads a scene file.
    ///
    /// # Errors
    /// [`JsonError`] saying what is wrong, and where.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        let mut fields = Fields::of(parse(text)?, "")?;
        fields.number("version", FORMAT_VERSION, FORMAT_VERSION)?;
        let scenes = fields
            .list("scenes")?
            .into_iter()
            .map(|(path, value)| Scene::read(Fields::of(value, path)?))
            .collect::<Result<_, _>>()?;
        let collection = Self {
            scenes,
            first: read_scene_id(&mut fields, "first")?,
            waiting: read_scene_id(&mut fields, "waiting")?,
            private: read_scene_id(&mut fields, "private")?,
        };
        fields.finish()?;
        collection.check()?;
        Ok(collection)
    }

    /// The file's text, which [`parse`](Self::parse) reads back as the same scenes.
    #[must_use]
    pub fn to_text(&self) -> String {
        let json = Json::object([
            ("version", Json::Number(FORMAT_VERSION)),
            ("first", Json::text(self.first.as_str())),
            ("waiting", Json::text(self.waiting.as_str())),
            ("private", Json::text(self.private.as_str())),
            (
                "scenes",
                Json::Array(self.scenes.iter().map(Scene::to_json).collect()),
            ),
        ]);
        format!("{json}\n")
    }

    /// Every scene, in the file's order.
    #[must_use]
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// The scene a live begins with.
    #[must_use]
    pub const fn first(&self) -> &SceneId {
        &self.first
    }

    /// The scene shown by itself while the camera is away.
    #[must_use]
    pub const fn waiting(&self) -> &SceneId {
        &self.waiting
    }

    /// The scene that shows and plays nothing of the camera, whatever happens.
    #[must_use]
    pub const fn private(&self) -> &SceneId {
        &self.private
    }

    /// A scene by its identifier.
    #[must_use]
    pub fn get(&self, id: &SceneId) -> Option<&Scene> {
        self.scenes.iter().find(|scene| scene.id == *id)
    }

    /// Whether the scene shows the camera, in one of its layers or in a scene inside it. Hidden layers
    /// count: showing one again must not surprise anybody.
    #[must_use]
    pub fn shows_camera(&self, id: &SceneId) -> bool {
        // Each scene is looked at once, however many times it is used.
        let mut seen = vec![id];
        let mut next = 0;
        while let Some(scene) = seen.get(next).map(|id| self.get(id)) {
            next += 1;
            for layer in scene.iter().flat_map(|scene| &scene.layers) {
                match &layer.source {
                    Source::Camera => return true,
                    Source::Scene(inside) if !seen.contains(&inside) => seen.push(inside),
                    _ => {}
                }
            }
        }
        false
    }

    /// What the studio reads but does not draw yet, in plain words; empty when it draws it all.
    #[must_use]
    pub fn not_drawn_yet(&self) -> Vec<String> {
        self.scenes
            .iter()
            .flat_map(|scene| scene.layers.iter().map(move |layer| (scene, layer)))
            .flat_map(|(scene, layer)| {
                let place = format!("{}, layer \"{}\"", scene.id, layer.name);
                let turned = (layer.placement.rotation_degrees % 360.0 != 0.0)
                    .then(|| format!("{place}: a rotated layer"));
                let nested = matches!(layer.source, Source::Scene(_))
                    .then(|| format!("{place}: a scene inside a scene"));
                turned.into_iter().chain(nested)
            })
            .collect()
    }

    fn check(&self) -> Result<(), JsonError> {
        for (index, scene) in self.scenes.iter().enumerate() {
            if self.scenes[..index]
                .iter()
                .any(|other| other.id == scene.id)
            {
                let place = format!("scenes[{index}].id");
                return Err(JsonError::new(place, format!("{} is used twice", scene.id)));
            }
            for (number, layer) in scene.layers.iter().enumerate() {
                let Source::Scene(inside) = &layer.source else {
                    continue;
                };
                if self.get(inside).is_none() {
                    let place = format!("scenes[{index}].layers[{number}].source.scene");
                    return Err(JsonError::new(place, format!("there is no scene {inside}")));
                }
            }
        }
        self.check_no_loop()?;
        for (role, id, without_camera) in [
            ("first", &self.first, false),
            ("waiting", &self.waiting, true),
            ("private", &self.private, true),
        ] {
            if self.get(id).is_none() {
                return Err(JsonError::new(role, format!("there is no scene {id}")));
            }
            if without_camera && self.shows_camera(id) {
                return Err(JsonError::new(role, "must not show the camera"));
            }
        }
        Ok(())
    }

    /// Takes away the scenes whose inner scenes are all gone already, until none is left; those that
    /// stay contain themselves.
    fn check_no_loop(&self) -> Result<(), JsonError> {
        let mut left: Vec<&Scene> = self.scenes.iter().collect();
        loop {
            let ids: Vec<&SceneId> = left.iter().map(|scene| &scene.id).collect();
            let before = left.len();
            left.retain(|scene| {
                scene.layers.iter().any(
                    |layer| matches!(&layer.source, Source::Scene(inside) if ids.contains(&inside)),
                )
            });
            match left.first() {
                None => return Ok(()),
                Some(scene) if left.len() == before => {
                    return Err(JsonError::new(
                        "scenes",
                        format!("{} ends up inside itself", scene.id),
                    ));
                }
                Some(_) => {}
            }
        }
    }
}
