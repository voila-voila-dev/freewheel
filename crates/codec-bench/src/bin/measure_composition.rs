//! `measure-composition [--gate]`: the CPU the studio takes to make 1080p pictures of four layers (the
//! camera, a picture, a line of text, a number that changes), once with a 1080p camera, once with a 720p
//! one to enlarge, once during a fade, and their sound. `--gate` fails when half the pictures of a line take
//! more than [`MOST_MS`].

use std::hint::black_box;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use codec_bench::{Picture, Timings};
use studio::Id;
use studio::programme::{Settings, Studio};
use studio::scene::MediaFile;
use studio::show::{Show, Value};
use studio_composition::{
    Compositor, LivePictures, LiveSounds, Media, Mixer, RgbaImage, Sample, Sound,
};

const SHOW: &str = include_str!("measure_composition.json");
const PICTURES: u32 = 300;
const PICTURES_PER_SECOND: f64 = 30.0;
/// A third of the time there is for a picture at 30 a second: the rest is for decoding and encoding.
const MOST_MS: f64 = 11.0;

struct Live {
    picture: Picture,
    sound: Vec<Sample>,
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

fn camera(width: usize, height: usize) -> Picture {
    let mut picture = Picture::black(width, height);
    for (index, byte) in picture.bytes_mut().iter_mut().enumerate() {
        *byte = index.to_le_bytes()[0];
    }
    picture
}

fn media() -> Option<Media> {
    let mut media = Media::default();
    // Opacities as a logo with soft edges has: they vary from pixel to pixel.
    let pixels = (0..480 * 270).map(|index: usize| [200, 60, 20, index.to_le_bytes()[0]]);
    let logo = RgbaImage::new(480, 270, pixels.collect())?;
    media.add_picture(MediaFile::new("logo.png")?, logo);
    let music = Sound(vec![[1000, -1000]; 480_000]);
    media.add_sound(MediaFile::new("music.flac")?, music);
    Some(media)
}

/// Pictures and sound of a live, its scene changed all the time if `fading`.
fn measure(show: &Show, live: &Live, fading: bool) -> Option<[Timings; 2]> {
    let media = Arc::new(media()?);
    let mut compositor = Compositor::new(show, 0, Arc::clone(&media)).ok()?;
    let mut mixer = Mixer::new(0, media);
    let mut studio = Studio::new(show.clone(), Settings::default());
    let [camera, output, count] = [Id::new("main")?, Id::new("out")?, Id::new("count")?];
    let scenes = [Id::new("one")?, Id::new("two")?];
    let mut samples = vec![[0.0; 2]; 1600];
    let mut timings = [Timings::default(), Timings::default()];
    studio.picture(&camera, 0).ok()?;
    for number in 0..PICTURES {
        if number % 10 == 0 {
            studio
                .set_value(&count, Value::Number(f64::from(number)))
                .ok()?;
        }
        if fading && number % 9 == 0 {
            let scene = &scenes[usize::from(number % 2 == 0)];
            studio.choose(&output, scene).ok()?;
        }
        let now_us = studio.next_due_us()?;
        studio.picture(&camera, now_us).ok()?;
        let moment = studio.next_moment(now_us)?.clone();
        let started = Instant::now();
        black_box(compositor.compose(&studio, moment.number, &moment.outputs[0], black_box(live)));
        timings[0].push(started.elapsed());
        let started = Instant::now();
        mixer.mix(
            show,
            moment.number,
            &moment.outputs[0],
            live,
            black_box(&mut samples),
        );
        timings[1].push(started.elapsed());
    }
    Some(timings)
}

fn main() -> ExitCode {
    let gate = std::env::args().any(|argument| argument == "--gate");
    let show = match Show::parse(SHOW) {
        Ok(show) => show,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut passed = true;
    for (name, [width, height], fading) in [
        ("1920x1080", [1920, 1080], false),
        ("1280x720", [1280, 720], false),
        ("1280x720,fading", [1280, 720], true),
    ] {
        let live = Live {
            picture: camera(width, height),
            sound: vec![[0.1; 2]; 1600],
        };
        let Some([pictures, sounds]) = measure(&show, &live, fading) else {
            eprintln!("the show does not play");
            return ExitCode::FAILURE;
        };
        let lines = [
            (name.to_owned(), pictures),
            (format!("{name},sound"), sounds),
        ];
        for (name, timings) in lines {
            let half = timings.percentile_ms(50);
            println!(
                "camera={name} cpu_ms_per_s={:.0} p50_ms={half:.2} p99_ms={:.2}",
                timings.total().as_secs_f64() * 1000.0 * PICTURES_PER_SECOND / f64::from(PICTURES),
                timings.percentile_ms(99),
            );
            if half > MOST_MS {
                eprintln!("{name}: {half:.2} ms, more than {MOST_MS} ms");
                passed = false;
            }
        }
    }
    if passed || !gate {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
