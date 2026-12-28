//! The scene format.

#![allow(clippy::unwrap_used)]

mod support;

use studio::scene::{Info, SceneCollection, Source};
use support::{EVERY_FIELD, id, scenes};

/// The message for the shared file with `from` replaced by `to`, once.
fn refusal(from: &str, to: &str) -> String {
    assert!(EVERY_FIELD.contains(from), "{from}");
    let changed = EVERY_FIELD.replacen(from, to, 1);
    SceneCollection::parse(&changed).unwrap_err().to_string()
}

#[test]
fn every_field_survives_a_round_trip() {
    let read = scenes();
    assert_eq!(SceneCollection::parse(&read.to_text()), Ok(read));
}

#[test]
fn fields_hold_what_the_file_says() {
    let scenes = scenes();
    let scene = scenes.get(&id("camera-info")).unwrap();
    assert_eq!(scene.layers[0].source, Source::Camera);
    assert!((scene.layers[0].placement.crop.right - 12.5).abs() < f64::EPSILON);
    assert!((scene.layers[0].volume - 0.8).abs() < f64::EPSILON);
    assert!((scene.layers[1].opacity - 0.75).abs() < f64::EPSILON);
    assert!(matches!(
        scene.layers[4].source,
        Source::Info {
            info: Info::Speed,
            ..
        }
    ));
    let sentence = &scene.layers[5];
    assert!(!sentence.visible);
    assert!((sentence.placement.rotation_degrees + 7.5).abs() < f64::EPSILON);
    assert!((sentence.placement.x + 20.0).abs() < f64::EPSILON);
    assert_eq!(
        scenes
            .get(&id("back-soon"))
            .unwrap()
            .music
            .as_ref()
            .unwrap()
            .file,
        "waiting.flac"
    );
}

#[test]
fn what_is_not_drawn_yet_is_said() {
    assert_eq!(
        scenes().not_drawn_yet(),
        [
            "camera-info, layer \"Sentence\": a rotated layer",
            "picture-in-picture, layer \"Camera + info\": a scene inside a scene",
        ]
    );
}

#[test]
fn a_mistake_is_said_with_its_place() {
    for (from, to, message) in [
        (
            "\"opacity\": 0.75",
            "\"opacity\": 2",
            "scenes[1].layers[1].opacity: must be from 0 to 1",
        ),
        (
            "\"opacity\"",
            "\"opacty\"",
            "scenes[0].layers[0].opacity: is missing",
        ),
        (
            "\"version\": 1",
            "\"version\": 2",
            "version: must be from 1 to 1",
        ),
        (
            "\"version\": 1",
            "\"version\": 1, \"extra\": 0",
            "extra: is not a known field",
        ),
        (
            "\"logo.png\"",
            "\"../secret\"",
            "scenes[1].layers[1].source.file: must be the name of a file in the media folder",
        ),
        (
            "\"#ffcc00\"",
            "\"yellow\"",
            "scenes[1].layers[4].source.color: must be written #rrggbb",
        ),
        (
            "\"scene\": \"camera-info\"",
            "\"scene\": \"nowhere\"",
            "scenes[2].layers[1].source.scene: there is no scene nowhere",
        ),
        (
            "\"scene\": \"camera-info\"",
            "\"scene\": \"picture-in-picture\"",
            "scenes: picture-in-picture ends up inside itself",
        ),
        (
            "\"id\": \"private\"",
            "\"id\": \"camera\"",
            "scenes[4].id: camera is used twice",
        ),
        (
            "\"first\": \"camera\"",
            "\"first\": \"nowhere\"",
            "first: there is no scene nowhere",
        ),
        (
            "\"private\": \"private\"",
            "\"private\": \"camera\"",
            "private: must not show the camera",
        ),
        (
            "\"waiting\": \"back-soon\"",
            "\"waiting\": \"picture-in-picture\"",
            "waiting: must not show the camera",
        ),
    ] {
        assert_eq!(refusal(from, to), message);
    }
}

#[test]
fn the_camera_is_found_inside_scenes_however_tangled() {
    assert!(scenes().shows_camera(&id("picture-in-picture")));
    assert!(!scenes().shows_camera(&id("back-soon")));
    // Each scene holds the one before it twice: 2^200 paths, 200 scenes.
    let placement = r#""placement":{"x":0,"y":0,"width":1,"height":1,"rotationDegrees":0,"crop":{"left":0,"top":0,"right":0,"bottom":0}},"visible":true,"opacity":1,"volume":1"#;
    let list: Vec<String> = (0..200)
        .map(|number: u32| {
            let layer = number.checked_sub(1).map_or_else(String::new, |before| {
                format!(
                    r#"{{"name":"","source":{{"kind":"scene","scene":"s{before}"}},{placement}}}"#
                )
            });
            let layers = if layer.is_empty() {
                layer
            } else {
                format!("{layer},{layer}")
            };
            format!(r#"{{"id":"s{number}","name":"","music":null,"layers":[{layers}]}}"#)
        })
        .collect();
    let text = format!(
        r#"{{"version":1,"first":"s199","waiting":"s199","private":"s0","scenes":[{}]}}"#,
        list.join(",")
    );
    assert!(
        !SceneCollection::parse(&text)
            .unwrap()
            .shows_camera(&id("s199"))
    );
}
