//! What sounds are made of.

#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use studio_composition::{Media, Picture, Sample};
use support::{Run, SOLID, file, id, layer, show};

const WHOLE: [i32; 4] = [0, 0, 1920, 1080];

/// The camera in both scenes, half as loud in the other, which has music.
fn run() -> Run {
    let camera = r#""kind":"camera","camera":"main""#;
    let first = [layer(camera, WHOLE, SOLID)];
    let other = [layer(camera, WHOLE, r#""opacity":1,"volume":0.5"#)];
    Run::new(show(&first, &other, [320, 180]), Picture::black(320, 180))
}

fn near(sample: Sample, wanted: Sample) -> bool {
    sample
        .iter()
        .zip(wanted)
        .all(|(sample, wanted)| (sample - wanted).abs() < 1e-4)
}

/// The largest step from one sample to the next.
fn roughest(samples: &[Sample]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_camera_starts_softly_then_is_as_it_comes() {
    let mut run = run();
    let first = run.sound();
    assert!(roughest(&first) < 0.01 && first[0][0].abs() < 0.01);
    assert!(near(first[300], [0.5, -0.5]));
    assert!(run.sound().iter().all(|sample| near(*sample, [0.5, -0.5])));
}

#[test]
fn private_is_silent_and_mute_too_without_a_click() {
    let mut run = run();
    run.sound();
    run.studio.hide(None, true).unwrap();
    let left = run.sound();
    assert!(roughest(&left) < 0.01, "a click");
    assert!(left[240..].iter().all(|sample| near(*sample, [0.0; 2])));
    assert!(run.sound().iter().all(|sample| near(*sample, [0.0; 2])));
    run.studio.hide(None, false).unwrap();
    for _ in 0..20 {
        run.sound();
    }
    run.studio.mute(None, true).unwrap();
    run.sound();
    assert!(run.sound().iter().all(|sample| near(*sample, [0.0; 2])));
}

#[test]
fn during_a_fade_a_camera_in_both_scenes_goes_straight_from_one_level_to_the_other() {
    let mut run = run();
    run.sound();
    run.studio.choose(&id("out"), &id("other")).unwrap();
    // The right side of the camera is negative, the music is not: together they give the music.
    let mut played = Vec::new();
    for _ in 0..12 {
        played.extend(run.sound());
    }
    let camera: Vec<f32> = played
        .iter()
        .map(|[left, right]| (left - right) / 2.0)
        .collect();
    assert!(camera.windows(2).all(|pair| pair[1] <= pair[0] + 1e-4));
    assert!((camera.last().unwrap() - 0.25).abs() < 1e-3);
}

#[test]
fn music_goes_round_from_the_moment_its_scene_comes() {
    let mut run = run();
    run.sound();
    run.studio.choose(&id("out"), &id("other")).unwrap();
    let played: Vec<Sample> = (0..14).flat_map(|_| run.sound()).collect();
    for (index, [left, right]) in played.into_iter().enumerate().skip(12 * 1600) {
        let level = f32::from(u16::try_from(index % 1000).unwrap() * 10) / 32_768.0;
        let music = left.midpoint(right);
        assert!((music - level * 0.5).abs() < 1e-3, "{index}");
    }
}

#[test]
fn a_cue_s_sound_is_played_once_over_the_rest() {
    let mut run = run();
    run.sound();
    run.studio.event(&id("ding"), &[], run.now_us()).unwrap();
    let played: Vec<Sample> = (0..16).flat_map(|_| run.sound()).collect();
    // 12 000 samples long, a quarter as loud as can be, at half its volume.
    assert!(near(played[6000], [0.625, -0.375]));
    assert!(near(played[11_900], [0.625, -0.375]));
    assert!(near(played[12_100], [0.5, -0.5]));
}

#[test]
fn too_loud_is_cut_never_wrapped() {
    let mut run = run();
    run.live.sound = vec![[3.0, -3.0]; 1600];
    run.sound();
    assert!(run.sound().iter().all(|sample| near(*sample, [1.0, -1.0])));
}

#[test]
fn files_are_read_and_mistakes_are_said_by_name() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    let layers = [layer(r#""kind":"picture","file":"gone.png""#, WHOLE, SOLID)];
    let text = show(&layers, &[], [320, 180])
        .to_text()
        .replace("ding.flac", "tone.flac")
        .replace("music.flac", "wrong-rate.flac");
    let show = studio::show::Show::parse(&text).unwrap();
    let errors: Vec<String> = Media::read(&folder, &show)
        .unwrap_err()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].starts_with("gone.png: cannot be read"));
    assert_eq!(errors[1], "wrong-rate.flac: must be at 48000 Hz, not 44100");

    let good = show
        .to_text()
        .replace("wrong-rate.flac", "tone.flac")
        .replace("gone.png", "../references/half-way.png");
    assert!(studio::show::Show::parse(&good).is_err(), "a path");
    let good = show
        .to_text()
        .replace("wrong-rate.flac", "tone.flac")
        .replace("\"kind\": \"picture\"", "\"kind\": \"video\"");
    let media = Media::read(&folder, &studio::show::Show::parse(&good).unwrap()).unwrap();
    let tone = media.sound(&file("tone.flac")).unwrap();
    assert_eq!(tone.0.len(), 4800);
    assert!(
        tone.0
            .iter()
            .any(|[left, right]| left == right && *left > 2000)
    );
}
