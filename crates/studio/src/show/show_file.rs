//! All of a show, checked.

use super::cue::{check_kept, read_seconds, seconds_to_json};
use super::references::{known, must_hold, unique};
use super::{
    Camera, Cue, EventKind, List, Output, OutputScenes, PictureRate, ValueKind, ValueSlot,
};
use crate::Id;
use crate::json::{Fields, Json, JsonError, elements, parse};
use crate::scene::{Scene, Source};

/// The format's version, written in each file.
pub const FORMAT_VERSION: f64 = 1.0;
const MOST_OUTPUTS: usize = 16;

/// A show, checked: identifiers are unique, everything named exists and is of the right kind, no scene
/// contains itself, and no waiting or private scene shows a camera.
#[derive(Debug, Clone, PartialEq)]
pub struct Show {
    picture_rate: PictureRate,
    live: LiveRules,
    cameras: Vec<Camera>,
    values: Vec<ValueSlot>,
    lists: Vec<List>,
    scenes: Vec<Scene>,
    outputs: Vec<Output>,
    events: Vec<EventKind>,
    cues: Vec<Cue>,
    /// For each scene, the cameras it shows, by their place in `cameras`.
    shown_cameras: Vec<Vec<usize>>,
}

/// When a live starts and ends by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveRules {
    /// The first picture of any camera starts a live. Otherwise a person does.
    pub starts_with_a_camera: bool,
    /// Without a picture of any camera for this long, in microseconds, the live ends; `None`: only a
    /// person ends it.
    pub ends_without_camera_us: Option<u64>,
}

impl LiveRules {
    fn read(mut fields: Fields) -> Result<Self, JsonError> {
        let starts_with_a_camera = fields.boolean("startsWithACamera")?;
        let name = "endsAfterSecondsWithoutCamera";
        let ends_without_camera_us = if fields.is_null(name) {
            fields.take(name)?;
            None
        } else {
            Some(read_seconds(&mut fields, name)?)
        };
        fields.finish()?;
        Ok(Self {
            starts_with_a_camera,
            ends_without_camera_us,
        })
    }

    fn to_json(self) -> Json {
        Json::object([
            (
                "startsWithACamera",
                Json::Boolean(self.starts_with_a_camera),
            ),
            (
                "endsAfterSecondsWithoutCamera",
                self.ends_without_camera_us
                    .map_or(Json::Null, seconds_to_json),
            ),
        ])
    }
}

fn read_all<T>(
    fields: &mut Fields,
    name: &str,
    read: impl Fn(Fields) -> Result<T, JsonError>,
) -> Result<Vec<T>, JsonError> {
    elements(fields.take(name)?, &fields.path(name))?
        .into_iter()
        .map(|(path, value)| read(Fields::of(value, path)?))
        .collect()
}

impl Show {
    /// Reads a show file.
    ///
    /// # Errors
    /// [`JsonError`] saying what is wrong, and where.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        let mut fields = Fields::of(parse(text)?, "")?;
        fields.number("version", FORMAT_VERSION, FORMAT_VERSION)?;
        // Values first: what the others say of one is read by its kind.
        let values = read_all(&mut fields, "values", ValueSlot::read)?;
        let lists = read_all(&mut fields, "lists", |list| List::read(list, &values))?;
        let events = read_all(&mut fields, "events", |event| {
            EventKind::read(event, &values, &lists)
        })?;
        let cues = read_all(&mut fields, "cues", |cue| Cue::read(cue, &values))?;
        let mut show = Self {
            picture_rate: PictureRate::read(&mut fields)?,
            live: LiveRules::read(fields.object("live")?)?,
            cameras: read_all(&mut fields, "cameras", Camera::read)?,
            scenes: read_all(&mut fields, "scenes", Scene::read)?,
            outputs: read_all(&mut fields, "outputs", Output::read)?,
            values,
            lists,
            events,
            cues,
            shown_cameras: Vec::new(),
        };
        fields.finish()?;
        show.check_unique()?;
        show.check_layers()?;
        show.check_no_loop()?;
        show.shown_cameras = show
            .scenes
            .iter()
            .map(|scene| show.find_cameras(&scene.id))
            .collect();
        show.check_outputs()?;
        show.check_cues()?;
        Ok(show)
    }

    /// The file's text, which [`parse`](Self::parse) reads back as the same show.
    #[must_use]
    pub fn to_text(&self) -> String {
        fn all<T>(items: &[T], write: impl Fn(&T) -> Json) -> Json {
            Json::Array(items.iter().map(write).collect())
        }
        let json = Json::object([
            ("version", Json::Number(FORMAT_VERSION)),
            ("picturesPerSecond", self.picture_rate.to_json()),
            ("live", self.live.to_json()),
            ("cameras", all(&self.cameras, Camera::to_json)),
            ("values", all(&self.values, ValueSlot::to_json)),
            ("lists", all(&self.lists, List::to_json)),
            ("scenes", all(&self.scenes, Scene::to_json)),
            ("outputs", all(&self.outputs, Output::to_json)),
            ("events", all(&self.events, EventKind::to_json)),
            ("cues", all(&self.cues, Cue::to_json)),
        ]);
        format!("{json}\n")
    }

    /// Pictures the studio makes in a second.
    #[must_use]
    pub const fn picture_rate(&self) -> PictureRate {
        self.picture_rate
    }

    /// When a live starts and ends by itself.
    #[must_use]
    pub const fn live(&self) -> LiveRules {
        self.live
    }

    /// Every camera, in the file's order, as everything below.
    #[must_use]
    pub fn cameras(&self) -> &[Camera] {
        &self.cameras
    }

    /// Every value.
    #[must_use]
    pub fn values(&self) -> &[ValueSlot] {
        &self.values
    }

    /// Every list.
    #[must_use]
    pub fn lists(&self) -> &[List] {
        &self.lists
    }

    /// Every scene.
    #[must_use]
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// Every output: at least one.
    #[must_use]
    pub fn outputs(&self) -> &[Output] {
        &self.outputs
    }

    /// Every event.
    #[must_use]
    pub fn events(&self) -> &[EventKind] {
        &self.events
    }

    /// Every cue.
    #[must_use]
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// A scene by its identifier.
    #[must_use]
    pub fn scene(&self, id: &Id) -> Option<&Scene> {
        self.scenes.iter().find(|scene| scene.id == *id)
    }

    /// The cameras a scene shows, in its layers or in scenes inside it, by their place in
    /// [`cameras`](Self::cameras). Hidden layers count: showing one again must not surprise anybody.
    #[must_use]
    pub fn cameras_shown(&self, scene: &Id) -> &[usize] {
        self.scenes
            .iter()
            .position(|known| known.id == *scene)
            .and_then(|index| self.shown_cameras.get(index))
            .map_or(&[], Vec::as_slice)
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

    fn find_cameras(&self, id: &Id) -> Vec<usize> {
        // Each scene is looked at once, however many times it is used.
        let mut seen = vec![id];
        let mut next = 0;
        let mut cameras = Vec::new();
        while let Some(scene) = seen.get(next).map(|id| self.scene(id)) {
            next += 1;
            for layer in scene.iter().flat_map(|scene| &scene.layers) {
                match &layer.source {
                    Source::Camera(camera) => cameras.extend(
                        self.cameras
                            .iter()
                            .position(|known| known.id == *camera)
                            .filter(|index| !cameras.contains(index)),
                    ),
                    Source::Scene(inside) if !seen.contains(&inside) => seen.push(inside),
                    _ => {}
                }
            }
        }
        cameras
    }

    fn check_unique(&self) -> Result<(), JsonError> {
        unique(self.cameras.iter().map(|one| &one.id), "cameras", "id")?;
        unique(self.values.iter().map(|one| &one.id), "values", "id")?;
        unique(self.lists.iter().map(|one| &one.id), "lists", "id")?;
        for (index, list) in self.lists.iter().enumerate() {
            let place = format!("lists[{index}].entries");
            unique(list.entries.iter().map(|entry| &entry.id), &place, "id")?;
        }
        unique(self.scenes.iter().map(|one| &one.id), "scenes", "id")?;
        unique(self.outputs.iter().map(|one| &one.id), "outputs", "id")?;
        unique(self.events.iter().map(|one| &one.id), "events", "id")?;
        unique(self.cues.iter().map(|one| &one.id), "cues", "id")?;
        let mut inputs: Vec<&Id> = Vec::new();
        for (index, camera) in self.cameras.iter().enumerate() {
            for (number, input) in camera.inputs.iter().enumerate() {
                if inputs.contains(&input) {
                    let place = format!("cameras[{index}].inputs[{number}]");
                    return Err(JsonError::new(place, format!("{input} is used twice")));
                }
                inputs.push(input);
            }
        }
        Ok(())
    }

    fn check_scene(&self, id: &Id, place: &str) -> Result<(), JsonError> {
        known(self.scenes.iter().map(|one| &one.id), id, "scene", place)
    }

    fn check_layers(&self) -> Result<(), JsonError> {
        for (index, scene) in self.scenes.iter().enumerate() {
            for (number, layer) in scene.layers.iter().enumerate() {
                let place = |field| format!("scenes[{index}].layers[{number}].source.{field}");
                match &layer.source {
                    Source::Scene(inside) => self.check_scene(inside, &place("scene"))?,
                    Source::Camera(camera) => {
                        let ids = self.cameras.iter().map(|one| &one.id);
                        known(ids, camera, "camera", &place("camera"))?;
                    }
                    Source::ValuePicture(value) => {
                        must_hold(&self.values, value, ValueKind::File, &place("value"))?;
                    }
                    Source::Value { value, .. } => {
                        let ids = self.values.iter().map(|one| &one.id);
                        known(ids, &value.value, "value", &place("value"))?;
                    }
                    Source::Picture(_)
                    | Source::Video(_)
                    | Source::Text { .. }
                    | Source::Color(_) => {}
                }
            }
        }
        Ok(())
    }

    fn check_outputs(&self) -> Result<(), JsonError> {
        if self.outputs.is_empty() || self.outputs.len() > MOST_OUTPUTS {
            let problem = format!("must have from 1 to {MOST_OUTPUTS}");
            return Err(JsonError::new("outputs", problem));
        }
        for (index, output) in self.outputs.iter().enumerate() {
            let place = |field| format!("outputs[{index}].scenes.{field}");
            match &output.scenes {
                OutputScenes::Own {
                    first,
                    waiting,
                    private,
                } => {
                    self.check_scene(first, &place("first"))?;
                    for (role, scene) in [("waiting", waiting), ("private", private)] {
                        self.check_scene(scene, &place(role))?;
                        if !self.cameras_shown(scene).is_empty() {
                            return Err(JsonError::new(place(role), "must not show a camera"));
                        }
                    }
                }
                OutputScenes::SameAs(other) => self.check_own(other, &place("output"))?,
            }
        }
        Ok(())
    }

    /// Refuses an output that does not exist or has no scenes of its own.
    fn check_own(&self, id: &Id, place: &str) -> Result<(), JsonError> {
        known(self.outputs.iter().map(|one| &one.id), id, "output", place)?;
        let own = |output: &&Output| matches!(output.scenes, OutputScenes::Own { .. });
        if self.outputs.iter().filter(own).any(|one| one.id == *id) {
            Ok(())
        } else {
            let problem = format!("{id} has no scenes of its own");
            Err(JsonError::new(place, problem))
        }
    }

    fn check_cues(&self) -> Result<(), JsonError> {
        for (index, cue) in self.cues.iter().enumerate() {
            let place = format!("cues[{index}]");
            let Some(event) = self.events.iter().find(|event| event.id == cue.event) else {
                let problem = format!("there is no event {}", cue.event);
                return Err(JsonError::new(format!("{place}.event"), problem));
            };
            check_kept(cue, event, &place)?;
            unique(
                cue.views.iter().map(|view| &view.output),
                &format!("{place}.views"),
                "output",
            )?;
            for (number, view) in cue.views.iter().enumerate() {
                self.check_own(&view.output, &format!("{place}.views[{number}].output"))?;
                if let Some(scene) = &view.scene {
                    self.check_scene(scene, &format!("{place}.views[{number}].scene"))?;
                }
            }
        }
        Ok(())
    }

    /// Takes away the scenes whose inner scenes are all gone already, until none is left; those that
    /// stay contain themselves.
    fn check_no_loop(&self) -> Result<(), JsonError> {
        let mut left: Vec<&Scene> = self.scenes.iter().collect();
        loop {
            let ids: Vec<&Id> = left.iter().map(|scene| &scene.id).collect();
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
