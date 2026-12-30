//! A small show, and what the tests make of it.

#![allow(dead_code, clippy::unwrap_used)] // each test uses its part

use std::path::PathBuf;

use studio::show::Show;

fn layer(source: &str) -> String {
    format!(
        r#"{{"name":"all","source":{source},"placement":{{"x":0,"y":0,"width":160,"height":90,"rotationDegrees":0,
        "crop":{{"left":0,"top":0,"right":0,"bottom":0}}}},"visible":true,"opacity":1,"volume":1}}"#
    )
}

fn scene(id: &str, source: &str) -> String {
    let layer = layer(source);
    format!(
        r#"{{"id":"{id}","name":"{id}","width":160,"height":90,"layers":[{layer}],"music":null}}"#
    )
}

/// One camera with two ways in, `first` and `second`; a white waiting scene; a live ends after 30 s without it.
pub fn show_text() -> String {
    let scenes = [
        scene("camera", r#"{"kind":"camera","camera":"bike"}"#),
        scene("waiting", r##"{"kind":"color","color":"#ffffff"}"##),
        scene("private", r##"{"kind":"color","color":"#000000"}"##),
    ]
    .join(",");
    format!(
        r#"{{"version":1,"picturesPerSecond":30,
        "live":{{"startsWithACamera":true,"endsAfterSecondsWithoutCamera":30}},
        "cameras":[{{"id":"bike","name":"Bike","inputs":["first","second"]}}],
        "values":[],"lists":[],"scenes":[{scenes}],
        "outputs":[{{"id":"stream","name":"Stream","width":160,"height":90,"volume":1,
        "scenes":{{"kind":"own","first":"camera","waiting":"waiting","private":"private"}}}}],
        "events":[],"cues":[]}}"#
    )
}

pub fn show() -> Show {
    Show::parse(&show_text()).unwrap()
}

/// An empty folder for one test.
pub fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
