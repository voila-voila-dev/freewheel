//! The show format.

#![allow(clippy::unwrap_used)]

mod support;

use studio::scene::Source;
use studio::show::Show;
use support::{BIKE, EVERY_FIELD, MATCH, PODCAST, id, show};

/// The message for the shared file with `from` replaced by `to`, once.
fn refusal(from: &str, to: &str) -> String {
    assert!(EVERY_FIELD.contains(from), "{from}");
    let changed = EVERY_FIELD.replacen(from, to, 1);
    Show::parse(&changed).unwrap_err().to_string()
}

#[test]
fn every_field_survives_a_round_trip() {
    for text in [EVERY_FIELD, BIKE, MATCH, PODCAST] {
        let read = show(text);
        assert_eq!(Show::parse(&read.to_text()), Ok(read));
    }
}

#[test]
fn fields_hold_what_the_file_says() {
    let show = show(EVERY_FIELD);
    let scene = show.scene(&id("camera-info")).unwrap();
    assert_eq!(scene.layers[0].source, Source::Camera(id("main")));
    assert!((scene.layers[0].placement.crop.right - 12.5).abs() < f64::EPSILON);
    assert!((scene.layers[0].volume - 0.8).abs() < f64::EPSILON);
    assert!((scene.layers[1].opacity - 0.75).abs() < f64::EPSILON);
    let Source::Value { value, .. } = &scene.layers[3].source else {
        unreachable!("the fourth layer shows a value");
    };
    assert_eq!((value.after.as_str(), value.decimals), (" pts", 1));
    let sentence = &scene.layers[4];
    assert!(!sentence.visible);
    assert!((sentence.placement.rotation_degrees + 7.5).abs() < f64::EPSILON);
    assert!((sentence.placement.x + 20.0).abs() < f64::EPSILON);
    assert_eq!(
        show.scene(&id("back-soon"))
            .unwrap()
            .music
            .as_ref()
            .unwrap()
            .file
            .as_str(),
        "waiting.flac"
    );
}

#[test]
fn what_is_not_drawn_yet_is_said() {
    assert_eq!(
        show(EVERY_FIELD).not_drawn_yet(),
        [
            "camera-info, layer \"Sentence\": a rotated layer",
            "two-at-once, layer \"Camera + info\": a scene inside a scene",
        ]
    );
}

#[test]
fn the_example_shows_can_all_be_drawn() {
    for text in [BIKE, MATCH, PODCAST] {
        assert!(show(text).not_drawn_yet().is_empty());
    }
}

#[test]
#[allow(clippy::too_many_lines)] // a list of examples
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
            "scenes[1].layers[3].source.color: must be written #rrggbb",
        ),
        (
            "\"scene\": \"camera-info\"",
            "\"scene\": \"nowhere\"",
            "scenes[2].layers[2].source.scene: there is no scene nowhere",
        ),
        (
            "\"scene\": \"camera-info\"",
            "\"scene\": \"two-at-once\"",
            "scenes: two-at-once ends up inside itself",
        ),
        (
            "\"id\": \"private\"",
            "\"id\": \"camera\"",
            "scenes[4].id: camera is used twice",
        ),
        (
            "\"first\": \"camera\"",
            "\"first\": \"nowhere\"",
            "outputs[0].scenes.first: there is no scene nowhere",
        ),
        (
            "\"private\": \"private\"",
            "\"private\": \"camera\"",
            "outputs[0].scenes.private: must not show a camera",
        ),
        (
            "\"waiting\": \"back-soon\"",
            "\"waiting\": \"two-at-once\"",
            "outputs[0].scenes.waiting: must not show a camera",
        ),
        (
            "\"picturesPerSecond\": 30",
            "\"picturesPerSecond\": 29",
            "picturesPerSecond: must be 25, 30, 50 or 60",
        ),
        (
            "\"main-b\"",
            "\"side-a\"",
            "cameras[1].inputs[0]: side-a is used twice",
        ),
        (
            "\"camera\": \"side\"",
            "\"camera\": \"gone\"",
            "scenes[2].layers[1].source.camera: there is no camera gone",
        ),
        (
            "\"value\": \"photo\"",
            "\"value\": \"label\"",
            "scenes[1].layers[2].source.value: must be a value that holds a file",
        ),
        (
            "\"start\": -1.5",
            "\"start\": \"none\"",
            "values[0].start: must be a number",
        ),
        (
            "\"photo\": \"ada.png\"",
            "\"photo\": \"../ada.png\"",
            "lists[0].entries[0].values.photo: must be the name of a file in the media folder",
        ),
        (
            "\"photo\": \"ada.png\"",
            "\"picture\": \"ada.png\"",
            "lists[0].entries[0].values.picture: there is no value picture",
        ),
        (
            "\"width\": 1280",
            "\"width\": 1281",
            "outputs[1].width: must be even",
        ),
        (
            "\"output\": \"stream\"\n",
            "\"output\": \"hall\"\n",
            "outputs[2].scenes.output: hall has no scenes of its own",
        ),
        (
            "\"list\": \"people\"",
            "\"list\": \"animals\"",
            "events[0].details[0].list: there is no list animals",
        ),
        (
            "\"event\": \"hello\"",
            "\"event\": \"bye\"",
            "cues[0].event: there is no event bye",
        ),
        (
            "\"output\": \"wall\"",
            "\"output\": \"hall\"",
            "cues[0].views[1].output: hall has no scenes of its own",
        ),
        (
            "\"value\": \"count\",\n\t\t\t\t\t\"number\"",
            "\"value\": \"label\",\n\t\t\t\t\t\"number\"",
            "cues[0].changes[0].value: must be a value that holds a number",
        ),
        (
            "\"kind\": \"keep\",\n\t\t\t\t\t\"value\": \"label\"",
            "\"kind\": \"keep\",\n\t\t\t\t\t\"value\": \"count\"",
            "cues[2].changes[0].value: the event rename does not say count",
        ),
        (
            "\"lastsSeconds\": 2.5",
            "\"lastsSeconds\": 0",
            "cues[0].lastsSeconds: must be from 0.1 to 86400",
        ),
    ] {
        assert_eq!(refusal(from, to), message);
    }
}

#[test]
fn the_cameras_are_found_inside_scenes_however_tangled() {
    let every_field = show(EVERY_FIELD);
    let mut shown = every_field.cameras_shown(&id("two-at-once")).to_vec();
    shown.sort_unstable();
    assert_eq!(shown, [0, 1]);
    assert!(every_field.cameras_shown(&id("back-soon")).is_empty());
    // Each scene holds the one before it twice: 2^200 paths, 200 scenes.
    let placement = r#""placement":{"x":0,"y":0,"width":1,"height":1,"rotationDegrees":0,"crop":{"left":0,"top":0,"right":0,"bottom":0}},"visible":true,"opacity":1,"volume":1"#;
    let list: Vec<String> = (0..200)
        .map(|number: u32| {
            let layers = number.checked_sub(1).map_or_else(String::new, |before| {
                let layer = format!(
                    r#"{{"name":"","source":{{"kind":"scene","scene":"s{before}"}},{placement}}}"#
                );
                format!("{layer},{layer}")
            });
            format!(
                r#"{{"id":"s{number}","name":"","width":16,"height":16,"music":null,"layers":[{layers}]}}"#
            )
        })
        .collect();
    let text = format!(
        r#"{{"version":1,"picturesPerSecond":30,"live":{{"startsWithACamera":false,"endsAfterSecondsWithoutCamera":null}},"cameras":[],"values":[],"lists":[],"scenes":[{}],"outputs":[{{"id":"o","name":"","width":16,"height":16,"volume":1,"scenes":{{"kind":"own","first":"s199","waiting":"s199","private":"s0"}}}}],"events":[],"cues":[]}}"#,
        list.join(",")
    );
    assert!(show(&text).cameras_shown(&id("s199")).is_empty());
}

/// What is particular to one kind of live is in its show file, never in the engine.
#[test]
fn the_engine_knows_no_kind_of_live() {
    const WORDS: [&str; 16] = [
        "bike",
        "cycl",
        "ride",
        "speed",
        "distance",
        "srtla",
        "football",
        "goal",
        "player",
        "score",
        "stadium",
        "podcast",
        "guest",
        "scoreboard",
        "km/h",
        "box",
    ];
    let mut folders = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src"
    ))];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            files += 1;
            let code = std::fs::read_to_string(&path).unwrap().to_lowercase();
            for word in code.split(|letter: char| !letter.is_alphanumeric() && letter != '/') {
                assert!(
                    !WORDS.iter().any(|known| word.starts_with(known)),
                    "{word} in {}",
                    path.display()
                );
            }
        }
    }
    assert!(files > 20, "{files} files read");
}
