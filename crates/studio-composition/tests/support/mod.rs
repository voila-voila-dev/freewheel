//! What these tests share.
#![allow(dead_code)] // each test file uses its part

use std::sync::Arc;

use studio::Id;
use studio::programme::{Moment, Settings, Studio};
use studio::scene::MediaFile;
use studio::show::Show;
use studio_composition::{
    Compositor, LivePictures, LiveSounds, Media, Mixer, Picture, RgbaImage, Sample, Sound,
};

pub const SECOND: u64 = 1_000_000;

pub fn id(text: &str) -> Id {
    Id::new(text).unwrap()
}

pub fn file(name: &str) -> MediaFile {
    MediaFile::new(name).unwrap()
}

/// A layer of a show file.
pub fn layer(source: &str, [x, y, width, height]: [i32; 4], more: &str) -> String {
    format!(
        r#"{{"name":"","source":{{{source}}},"placement":{{"x":{x},"y":{y},"width":{width},"height":{height},"rotationDegrees":0,"crop":{{"left":0,"top":0,"right":0,"bottom":0}}}},"visible":true,{more}}}"#
    )
}

pub const SOLID: &str = r#""opacity":1,"volume":1"#;

/// A show with one camera and one output, showing "first" first; "other" is there to change to.
pub fn show(first: &[String], other: &[String], [width, height]: [u32; 2]) -> Show {
    let scene = |id: &str, layers: &[String], music: &str| {
        format!(
            r#"{{"id":"{id}","name":"","width":1920,"height":1080,"layers":[{}],"music":{music}}}"#,
            layers.join(",")
        )
    };
    let black = [layer(
        r##""kind":"color","color":"#000000""##,
        [0, 0, 1920, 1080],
        SOLID,
    )];
    let text = format!(
        r#"{{"version":1,"picturesPerSecond":30,"live":{{"startsWithACamera":true,"endsAfterSecondsWithoutCamera":null}},
        "cameras":[{{"id":"main","name":"","inputs":["main"]}}],
        "values":[{{"id":"count","name":"","kind":"number","byHand":false,"start":0}},{{"id":"photo","name":"","kind":"file","byHand":false,"start":null}}],
        "lists":[],"scenes":[{},{},{}],
        "outputs":[{{"id":"out","name":"","width":{width},"height":{height},"volume":1,"scenes":{{"kind":"own","first":"first","waiting":"private","private":"private"}}}}],
        "events":[{{"id":"ding","name":"","details":[]}}],
        "cues":[{{"id":"ding","name":"","event":"ding","priority":0,"lastsSeconds":0.5,"tooLateAfterSeconds":1,"changes":[],"views":[{{"output":"out","scene":null,"sound":{{"value":null,"file":"ding.flac","volume":0.5}}}}]}}]}}"#,
        scene("first", first, "null"),
        scene("other", other, r#"{"file":"music.flac","volume":0.5}"#),
        scene("private", &black, "null"),
    );
    Show::parse(&text).unwrap()
}

/// A camera whose picture has fine lines, flat colours and slopes.
#[allow(clippy::cast_possible_truncation)]
pub fn test_card(width: usize, height: usize) -> Picture {
    let mut picture = Picture::black(width, height);
    for (plane, samples) in picture.planes_mut().into_iter().enumerate() {
        let step = if plane == 0 { 1 } else { 2 };
        let line = width / step;
        for (index, sample) in samples.iter_mut().enumerate() {
            let (x, y) = (index % line * step, index / line * step);
            let slope = 40 + (x * 160 / width) as u8;
            *sample = match (plane, y * 4 / height) {
                (0, 0) | (1, 3) => slope,
                (0, 1) => 16 + 219 * u8::from((x * 40 / width).is_multiple_of(2)),
                (0, 2) => 16 + 219 * u8::from((x * 20 / width + y * 40 / height).is_multiple_of(2)),
                (0, _) => 120,
                (2, 3) => 240 - slope,
                _ => 128,
            };
        }
    }
    picture
}

/// A round picture, red with a see-through edge.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn disc(size: u16) -> RgbaImage {
    let radius = f32::from(size) / 2.0;
    let pixels = (0..size)
        .flat_map(|y| (0..size).map(move |x| (f32::from(x) + 0.5, f32::from(y) + 0.5)))
        .map(|(x, y)| {
            let far = (x - radius).hypot(y - radius) / radius;
            let there = ((1.0 - far) * 4.0).clamp(0.0, 1.0);
            [230, 40, 60, (there * 255.0) as u8]
        })
        .collect();
    RgbaImage::new(size.into(), size.into(), pixels).unwrap()
}

/// One camera, always there: its last picture and its sound.
pub struct Live {
    pub picture: Picture,
    pub sound: Vec<Sample>,
}

impl LivePictures for Live {
    fn camera(&self, _: usize) -> Option<&Picture> {
        Some(&self.picture)
    }

    fn video(&self, _: &MediaFile, _: u64) -> Option<&Picture> {
        None
    }
}

impl LiveSounds for Live {
    fn camera(&self, _: usize) -> Option<&[Sample]> {
        Some(&self.sound)
    }
}

/// A studio on air, and what makes the only output's pictures and sound.
pub struct Run {
    pub studio: Studio,
    pub compositor: Compositor,
    pub mixer: Mixer,
    pub live: Live,
    now_us: u64,
}

impl Run {
    pub fn new(show: Show, picture: Picture) -> Self {
        let mut media = Media::default();
        media.add_picture(file("disc.png"), disc(200));
        media.add_sound(file("ding.flac"), Sound(vec![[8192, 8192]; 12_000]));
        // Its level says where it is: 1000 samples, from 0 to 9990.
        let slope = (0..1000).map(|index| [index * 10, index * 10]).collect();
        media.add_sound(file("music.flac"), Sound(slope));
        let media = Arc::new(media);
        Self {
            compositor: Compositor::new(&show, 0, Arc::clone(&media)).unwrap(),
            mixer: Mixer::new(0, media),
            studio: Studio::new(show, Settings::default()),
            live: Live {
                picture,
                sound: vec![[0.5, -0.5]; 1600],
            },
            now_us: 0,
        }
    }

    /// The next moment, the camera sending all along.
    pub fn next(&mut self) -> Moment {
        self.studio.picture(&id("main"), self.now_us).unwrap();
        self.now_us = self.studio.next_due_us().unwrap();
        self.studio.next_moment(self.now_us).unwrap().clone()
    }

    pub fn picture(&mut self) -> &Picture {
        let moment = self.next();
        self.compose(&moment)
    }

    pub fn compose(&mut self, moment: &Moment) -> &Picture {
        let output = &moment.outputs[0];
        self.compositor
            .compose(&self.studio, moment.number, output, &self.live)
    }

    pub fn sound(&mut self) -> Vec<Sample> {
        let moment = self.next();
        let mut mixed = vec![[9.0; 2]; 1600];
        self.mix(&moment, &mut mixed);
        mixed
    }

    pub fn mix(&mut self, moment: &Moment, mixed: &mut [Sample]) {
        let (show, output) = (self.studio.show(), &moment.outputs[0]);
        self.mixer
            .mix(show, moment.number, output, &self.live, mixed);
    }

    pub fn now_us(&self) -> u64 {
        self.now_us
    }
}
