//! The pictures of one output.

use core::fmt;
use std::sync::Arc;

use studio::Id;
use studio::programme::{OutputMoment, Shown, Studio};
use studio::scene::{Layer, MediaFile, Source};
use studio::show::{Show, Value};

use super::Picture;
use super::area::{Area, Fit};
use super::blend::blend_all;
use super::lettering::Letters;
use super::scaler::Scaler;
use super::sprite::Sprite;
use super::sprite_cache::{Content, SpriteCache};
use super::value_text::write_value;
use super::yuv::to_byte;
use crate::Media;

/// Where the pictures that move come from.
pub trait LivePictures {
    /// The last picture of the camera at this place in the show; `None` while there is none.
    fn camera(&self, index: usize) -> Option<&Picture>;

    /// The picture of a video, `position` pictures after it came on air.
    fn video(&self, file: &MediaFile, position: u64) -> Option<&Picture>;
}

/// What a show asks for that the studio does not draw yet, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotDrawnYet(pub Vec<String>);

impl fmt::Display for NotDrawnYet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "not drawn yet: {}", self.0.join("; "))
    }
}

impl core::error::Error for NotDrawnYet {}

/// Makes the pictures of one output.
#[derive(Debug)]
pub struct Compositor {
    output: usize,
    /// The output's width and height.
    size: [usize; 2],
    media: Arc<Media>,
    letters: Letters,
    canvas: Picture,
    /// The scene leaving, during a fade.
    leaving: Picture,
    sprites: SpriteCache,
    /// One for each layer that moves, with its scene and its place there.
    scalers: Vec<([usize; 2], Scaler)>,
    text: String,
    made: u64,
}

/// What a scene is drawn from.
struct Drawing<'a, L> {
    studio: &'a Studio,
    live: &'a L,
    shown: &'a Shown,
    /// The number of the moment.
    number: u64,
}

impl Compositor {
    /// For the output at `output` in the show. Everything that does not change is prepared now, for every
    /// scene, so that none is late when it comes on air.
    ///
    /// # Errors
    /// [`NotDrawnYet`], or the output does not exist.
    pub fn new(show: &Show, output: usize, media: Arc<Media>) -> Result<Self, NotDrawnYet> {
        let not_drawn = show.not_drawn_yet();
        if !not_drawn.is_empty() {
            return Err(NotDrawnYet(not_drawn));
        }
        let Some(size) = show.outputs().get(output).map(|output| output.size) else {
            return Err(NotDrawnYet(vec![format!("there is no output {output}")]));
        };
        let [width, height] = size.map(|side| usize::try_from(side).unwrap_or(0));
        let mut compositor = Self {
            output,
            size: [width, height],
            media,
            letters: Letters::new(),
            canvas: Picture::black(width, height),
            leaving: Picture::black(width, height),
            sprites: SpriteCache::default(),
            scalers: Vec::new(),
            text: String::new(),
            made: 0,
        };
        for (index, scene) in show.scenes().iter().enumerate() {
            let fit = Fit::new(scene.size, size);
            for (number, layer) in scene.layers.iter().enumerate() {
                let at = [index, number];
                match &layer.source {
                    Source::Camera(_) | Source::Video(_) => {
                        compositor.scalers.push((at, Scaler::default()));
                    }
                    Source::Color(_) | Source::Picture(_) | Source::Text { .. } => {
                        compositor.fixed(at, layer, &fit);
                    }
                    Source::ValuePicture(_) | Source::Value { .. } | Source::Scene(_) => {}
                }
            }
        }
        Ok(compositor)
    }

    /// The picture of this output for the moment `number`, `moment` being what the output gets then.
    pub fn compose(
        &mut self,
        studio: &Studio,
        number: u64,
        moment: &OutputMoment,
        live: &impl LivePictures,
    ) -> &Picture {
        self.made += 1;
        let drawing = |shown| Drawing {
            studio,
            live,
            shown,
            number,
        };
        let mut canvas = core::mem::take(&mut self.canvas);
        self.draw(&drawing(&moment.shown), &mut canvas);
        if let Some(fade) = &moment.fade {
            let mut leaving = core::mem::take(&mut self.leaving);
            self.draw(&drawing(&fade.from), &mut leaving);
            blend_all(
                canvas.bytes_mut(),
                leaving.bytes(),
                still_there(fade.step, fade.steps),
            );
            self.leaving = leaving;
        }
        self.canvas = canvas;
        &self.canvas
    }

    fn draw<L: LivePictures>(&mut self, drawing: &Drawing<'_, L>, canvas: &mut Picture) {
        canvas.blacken();
        let show = drawing.studio.show();
        let scenes = &mut show.scenes().iter().enumerate();
        let Some((index, scene)) = scenes.find(|(_, scene)| scene.id == drawing.shown.scene) else {
            return;
        };
        let Some(output) = show.outputs().get(self.output) else {
            return;
        };
        let fit = Fit::new(scene.size, output.size);
        for (number, layer) in scene.layers.iter().enumerate() {
            if layer.visible && layer.opacity > 0.0 {
                self.draw_layer(drawing, [index, number], layer, &fit, canvas);
            }
        }
    }

    fn draw_layer<L: LivePictures>(
        &mut self,
        drawing: &Drawing<'_, L>,
        at: [usize; 2],
        layer: &Layer,
        fit: &Fit,
        canvas: &mut Picture,
    ) {
        let value = |id: &Id| drawing.studio.value_in(drawing.shown, id);
        let target = self.size;
        match &layer.source {
            Source::Camera(camera) => {
                let mut cameras = drawing.studio.show().cameras().iter();
                let index = cameras.position(|known| known.id == *camera);
                let picture = index.and_then(|index| drawing.live.camera(index));
                self.lay_live(at, layer, fit, picture, canvas);
            }
            Source::Video(file) => {
                let position = drawing.number.saturating_sub(drawing.shown.since);
                self.lay_live(at, layer, fit, drawing.live.video(file, position), canvas);
            }
            Source::Color(_) | Source::Picture(_) | Source::Text { .. } => {
                self.fixed(at, layer, fit).lay(canvas);
            }
            Source::ValuePicture(id) => {
                let Some(Value::File(Some(file))) = value(id) else {
                    return;
                };
                let media = &self.media;
                let area = fit.area(&layer.placement);
                self.sprites
                    .get(at, &Content::File(file), self.made, || {
                        image(media, file, layer, area, target)
                    })
                    .lay(canvas);
            }
            Source::Value {
                value: how,
                lettering,
            } => {
                self.text.clear();
                write_value(how, value(&how.value), &mut self.text);
                let (letters, text) = (&self.letters, self.text.as_str());
                let area = fit.area(&layer.placement);
                self.sprites
                    .get(at, &Content::Text(text), self.made, || {
                        letters.write(text, lettering, fit.scale, area, layer.opacity, target)
                    })
                    .lay(canvas);
            }
            // `new` refuses them.
            Source::Scene(_) => {}
        }
    }

    fn lay_live(
        &mut self,
        at: [usize; 2],
        layer: &Layer,
        fit: &Fit,
        picture: Option<&Picture>,
        canvas: &mut Picture,
    ) {
        let area = fit.area(&layer.placement);
        let scaler = self.scalers.iter_mut().find(|(known, _)| *known == at);
        if let (Some(picture), Some((_, scaler))) = (picture, scaler) {
            let opacity = opacity_byte(layer.opacity);
            scaler.lay(picture, &layer.placement.crop, area, opacity, canvas);
        }
    }

    /// The sprite of a layer that never changes.
    fn fixed(&mut self, at: [usize; 2], layer: &Layer, fit: &Fit) -> &Sprite {
        let target = self.size;
        let (media, letters) = (&self.media, &self.letters);
        self.sprites.get(at, &Content::Fixed, self.made, || {
            let area = fit.area(&layer.placement);
            match &layer.source {
                Source::Color(color) => Sprite::color(*color, area, layer.opacity, target),
                Source::Picture(file) => image(media, file, layer, area, target),
                Source::Text { text, lettering } => {
                    letters.write(text, lettering, fit.scale, area, layer.opacity, target)
                }
                _ => Sprite::default(),
            }
        })
    }
}

fn image(media: &Media, file: &MediaFile, layer: &Layer, area: Area, target: [usize; 2]) -> Sprite {
    media.picture(file).map_or_else(Sprite::default, |image| {
        Sprite::image(image, &layer.placement.crop, area, layer.opacity, target)
    })
}

#[allow(clippy::cast_possible_truncation)] // from 0 to 1
fn opacity_byte(opacity: f64) -> u8 {
    to_byte(opacity as f32 * 255.0)
}

/// How much is left of a scene at `step` of `steps`.
#[allow(clippy::cast_precision_loss)] // a few pictures
fn still_there(step: u64, steps: u64) -> u8 {
    to_byte(255.0 * (1.0 - step as f32 / steps as f32))
}
