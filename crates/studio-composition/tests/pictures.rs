//! What pictures are made of.

#![allow(clippy::unwrap_used)]

mod support;

use std::path::PathBuf;

use studio::show::Value;
use studio_composition::Picture;
use support::{Run, SOLID, file, id, layer, show, test_card};

const CAMERA: &str = r#""kind":"camera","camera":"main""#;
const RUNS: u32 = if cfg!(debug_assertions) { 40 } else { 2_000 };
const WHOLE: [i32; 4] = [0, 0, 1920, 1080];
const SMALL: [u32; 2] = [480, 270];

/// Compares with `tests/references/<name>.png`, as people would see it. `UPDATE_REFERENCES=1` writes it
/// again, to look at before committing.
fn assert_like_reference(name: &str, picture: &Picture) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/references")
        .join(format!("{name}.png"));
    let made = picture.to_rgb();
    if std::env::var_os("UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, picture.to_png().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut reference = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut reference).unwrap();
    assert_eq!(made.len(), reference.len(), "{name}: another size");
    let worst = made
        .iter()
        .zip(&reference)
        .map(|(made, wanted)| made.abs_diff(*wanted))
        .max();
    // Processors round letters' edges differently, by one or two levels out of 255.
    assert!(worst <= Some(4), "{name}: {worst:?} levels apart");
}

#[test]
fn a_camera_of_the_output_s_size_is_copied() {
    let card = test_card(1920, 1080);
    let layers = [layer(CAMERA, WHOLE, SOLID)];
    let mut run = Run::new(show(&layers, &[], [1920, 1080]), card.clone());
    assert!(*run.picture() == card);
}

#[test]
fn one_colour_stays_exact_at_any_size() {
    let mut flat = Picture::black(1280, 720);
    for (samples, value) in flat.planes_mut().into_iter().zip([201, 90, 173]) {
        samples.fill(value);
    }
    let layers = [layer(CAMERA, WHOLE, SOLID)];
    for size in [[1920, 1080], [854, 480], [176, 98], [3840, 2160]] {
        let mut run = Run::new(show(&layers, &[], size), flat.clone());
        // Not quite 16:9: thin black bars, above and below or on the sides.
        let picture = run.picture();
        let planes = picture.planes();
        let middle = planes[0].len() / 2 + picture.width() / 2;
        assert_eq!(planes[0][middle], 201, "{size:?}");
        let mut levels: Vec<u8> = planes[1].to_vec();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.iter().all(|level| [90, 128].contains(level)));
    }
}

#[test]
fn half_the_size_is_the_mean_of_four() {
    let mut fine = Picture::black(1920, 1080);
    for (index, sample) in fine.planes_mut()[0].iter_mut().enumerate() {
        *sample = if index % 2 == 0 { 40 } else { 200 };
    }
    let layers = [layer(CAMERA, WHOLE, SOLID)];
    let mut run = Run::new(show(&layers, &[], [960, 540]), fine);
    let picture = run.picture();
    let line = &picture.planes()[0][960..2 * 960];
    assert!(line[1..959].iter().all(|sample| *sample == 120), "{line:?}");
}

#[test]
fn a_scene_of_every_kind_of_layer() {
    let cropped = layer(CAMERA, [1300, 60, 560, 315], SOLID)
        .replace(r#""left":0,"top":0"#, r#""left":320,"top":180"#);
    let layers = [
        layer(CAMERA, WHOLE, SOLID),
        layer(
            r##""kind":"color","color":"#0b3d91""##,
            [0, 800, 1920, 280],
            r#""opacity":0.8,"volume":1"#,
        ),
        layer(
            r#""kind":"picture","file":"disc.png""#,
            [60, 760, 260, 260],
            SOLID,
        ),
        layer(
            r#""kind":"valuePicture","value":"photo""#,
            [340, 760, 130, 260],
            SOLID,
        ),
        layer(
            r##""kind":"text","text":"Élan, 10 € – Žofia\nSecond line","size":110,"color":"#ffffff","shadow":false"##,
            [520, 820, 1300, 240],
            SOLID,
        ),
        layer(
            r##""kind":"value","value":"count","before":"","after":" km/h","decimals":1,"size":120,"color":"#ffcc00","shadow":false"##,
            [60, 60, 700, 140],
            SOLID,
        ),
        // Too long for its place: smaller. Beyond the edges: cut.
        layer(
            r##""kind":"text","text":"A line far too long for its place","size":120,"color":"#ffffff","shadow":true"##,
            [60, 300, 500, 140],
            SOLID,
        ),
        layer(
            r##""kind":"color","color":"#ffcc00""##,
            [-100, 500, 200, 100],
            SOLID,
        ),
        cropped,
    ];
    let mut run = Run::new(show(&layers, &[], SMALL), test_card(1280, 720));
    run.studio
        .set_value(&id("count"), Value::Number(23.46))
        .unwrap();
    run.studio
        .set_value(&id("photo"), Value::File(Some(file("disc.png"))))
        .unwrap();
    assert_like_reference("every-layer", run.picture());
    run.studio
        .set_value(&id("count"), Value::Number(-0.04))
        .unwrap();
    run.studio
        .set_value(&id("photo"), Value::File(None))
        .unwrap();
    assert_like_reference("other-values", run.picture());
}

#[test]
fn a_fade_goes_from_one_scene_to_the_other() {
    let first = [layer(CAMERA, WHOLE, SOLID)];
    let other = [layer(r##""kind":"color","color":"#ff0000""##, WHOLE, SOLID)];
    let mut run = Run::new(show(&first, &other, SMALL), test_card(1920, 1080));
    let before = run.picture().clone();
    run.studio.choose(&id("out"), &id("other")).unwrap();
    let far = |a: &Picture, b: &Picture| {
        let pairs = a.bytes().iter().zip(b.bytes());
        pairs.map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>()
    };
    let made: Vec<Picture> = (0..12).map(|_| run.picture().clone()).collect();
    let after = made.last().unwrap();
    for pair in made[..10].windows(2) {
        assert!(far(&pair[0], after) > far(&pair[1], after));
        assert!(far(&pair[0], &before) < far(&pair[1], &before));
    }
    assert!(made[9] == *after, "ten pictures");
    assert_like_reference("half-way", &made[4]);
}

#[test]
fn a_number_that_changes_is_written_again_and_only_there() {
    let layers = [
        layer(CAMERA, WHOLE, SOLID),
        layer(
            r##""kind":"value","value":"count","before":"","after":"","decimals":0,"size":200,"color":"#ffffff","shadow":false"##,
            [0, 0, 960, 200],
            SOLID,
        ),
    ];
    let mut run = Run::new(show(&layers, &[], [1920, 1080]), Picture::black(1920, 1080));
    let zero = run.picture().clone();
    run.studio
        .set_value(&id("count"), Value::Number(8.0))
        .unwrap();
    let eight = run.picture().clone();
    let lines = |picture: &Picture| {
        picture.planes()[0]
            .chunks(1920)
            .map(<[u8]>::to_vec)
            .collect::<Vec<_>>()
    };
    let changed = lines(&zero)
        .iter()
        .zip(lines(&eight))
        .rposition(|(zero, eight)| *zero != eight);
    assert!((50..200).contains(&changed.unwrap()));
    run.studio
        .set_value(&id("count"), Value::Number(0.0))
        .unwrap();
    assert!(*run.picture() == zero);
}

#[test]
fn what_is_not_drawn_yet_is_refused_by_name() {
    let turned =
        layer(CAMERA, WHOLE, SOLID).replace(r#""rotationDegrees":0"#, r#""rotationDegrees":90"#);
    let show = show(&[turned], &[], [1920, 1080]);
    let error =
        studio_composition::Compositor::new(&show, 0, std::sync::Arc::default()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "not drawn yet: first, layer \"\": a rotated layer"
    );
}

/// Any place, any size, any cut: never a crash, never a sample outside its place.
#[test]
fn layers_can_be_anywhere() {
    let mut state = 7u64;
    let mut below = |limit: i32| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        i32::try_from((state >> 33) % u64::try_from(limit).unwrap()).unwrap()
    };
    for _ in 0..RUNS {
        let place = [
            below(4000) - 2000,
            below(3000) - 1500,
            below(3000) + 1,
            below(2000) + 1,
        ];
        let crop = [below(700), below(400), below(700), below(400)];
        let layers: Vec<String> = [
            CAMERA,
            r#""kind":"picture","file":"disc.png""#,
            r##""kind":"text","text":"Any\nplace","size":300,"color":"#ffffff","shadow":false"##,
        ]
        .iter()
        .map(|source| {
            let crop = if source.contains("text") {
                [0; 4]
            } else {
                crop
            };
            layer(source, place, r#""opacity":0.5,"volume":1"#).replace(
                r#""left":0,"top":0,"right":0,"bottom":0"#,
                &format!(
                    r#""left":{},"top":{},"right":{},"bottom":{}"#,
                    crop[0], crop[1], crop[2], crop[3]
                ),
            )
        })
        .collect();
        let mut run = Run::new(show(&layers, &[], [320, 180]), test_card(640, 360));
        let picture = run.picture();
        let [x, y, width, height] = place.map(|side| side / 6);
        for (row, line) in picture.planes()[0].chunks(320).enumerate() {
            for (column, sample) in line.iter().enumerate() {
                let (row, column) = (i32::try_from(row).unwrap(), i32::try_from(column).unwrap());
                let inside = (x - 3..=x + width + 4).contains(&column)
                    && (y - 3..=y + height + 4).contains(&row);
                assert!(
                    inside || *sample == 16,
                    "{place:?} {crop:?} at {column}, {row}"
                );
            }
        }
    }
}

#[test]
fn a_preview_is_the_same_picture_smaller() {
    let mut picture = Picture::black(1920, 1080);
    let half = 1920 * 540;
    picture.planes_mut()[0][..half].fill(235);
    let mut small = Picture::default();
    picture.shrink_into(4, &mut small);
    assert_eq!((small.width(), small.height()), (480, 270));
    let luma = small.planes()[0];
    assert_eq!((luma[0], luma[luma.len() - 1]), (235, 16));
    assert!(small.planes()[1].iter().all(|sample| *sample == 128));
    let jpeg = small.to_jpeg(60).unwrap();
    assert!(jpeg.starts_with(&[0xff, 0xd8]) && jpeg.ends_with(&[0xff, 0xd9]));

    // Sizes that do not divide, and nothing at all.
    Picture::black(642, 358).shrink_into(4, &mut small);
    assert_eq!((small.width(), small.height()), (160, 88));
    Picture::black(2, 2).shrink_into(4, &mut small);
    assert!(small.to_jpeg(60).is_err());
}
