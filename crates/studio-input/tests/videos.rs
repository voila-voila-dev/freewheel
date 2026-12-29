//! Videos of a show, played again and again.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::time::{Duration, Instant};

use studio::Id;
use studio::programme::{Moment, Settings, Studio};
use studio::scene::MediaFile;
use studio::show::Show;
use studio_input::video::{VideoFile, Videos};

const H264: &[u8] = include_bytes!("fixtures/h264.ts");
const H265: &[u8] = include_bytes!("fixtures/h265.ts");

/// ffmpeg's checksums, and its way of making them (`tests/fixtures/README.md`).
fn checksums(text: &str) -> Vec<u32> {
    text.lines()
        .map(|line| u32::from_str_radix(line.trim_start_matches("0x"), 16).unwrap())
        .collect()
}

fn checksum(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (0_u32, 0_u32);
    for byte in bytes {
        low = (low + u32::from(*byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    high << 16 | low
}

fn show(pictures_per_second: u32, video: &str) -> Show {
    let layer = |source: &str| {
        format!(
            r#"{{"name":"","source":{{{source}}},"placement":{{"x":0,"y":0,"width":160,"height":90,"rotationDegrees":0,"crop":{{"left":0,"top":0,"right":0,"bottom":0}}}},"visible":true,"opacity":1,"volume":1}}"#
        )
    };
    let scene = |id: &str, source: &str| {
        let layer = layer(source);
        format!(
            r#"{{"id":"{id}","name":"","width":160,"height":90,"layers":[{layer}],"music":null}}"#
        )
    };
    let video = format!(r#""kind":"video","file":"{video}""#);
    let text = format!(
        r#"{{"version":1,"picturesPerSecond":{pictures_per_second},"live":{{"startsWithACamera":false,"endsAfterSecondsWithoutCamera":null}},
        "cameras":[],"values":[],"lists":[],"scenes":[{},{},{}],
        "outputs":[{{"id":"out","name":"","width":160,"height":90,"volume":1,"scenes":{{"kind":"own","first":"loop","waiting":"loop","private":"private"}}}}],
        "events":[],"cues":[]}}"#,
        scene("loop", &video),
        scene("again", &video),
        scene("private", r##""kind":"color","color":"#000000""##),
    );
    Show::parse(&text).unwrap()
}

fn file(name: &str) -> MediaFile {
    MediaFile::new(name).unwrap()
}

/// The next moment of a live.
fn next(studio: &mut Studio, number: u64) -> Moment {
    let now_us = studio.show().picture_rate().time_us(number);
    let moment = studio.next_moment(now_us + 1).unwrap().clone();
    assert_eq!(moment.number, number);
    moment
}

/// The checksum of the video of scene `loop`, once it is `expected`: decoding has its own pace.
fn seen(videos: &mut Videos, show: &Show, moment: &Moment, since: u64, expected: u32) -> u32 {
    let began = Instant::now();
    loop {
        videos.prepare(show, moment);
        let picture = videos.picture(&file("loop.ts"), moment.number - since);
        let sum = checksum(picture.unwrap().bytes());
        if sum == expected || began.elapsed() > Duration::from_secs(2) {
            return sum;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn every_picture_in_its_time_again_and_again() {
    for (bytes, expected) in [
        (H264, include_str!("fixtures/h264.pictures.txt")),
        (H265, include_str!("fixtures/h265.pictures.txt")),
    ] {
        let expected = checksums(expected);
        for pictures_per_second in [25, 30, 60] {
            let show = show(pictures_per_second, "loop.ts");
            let mut videos = Videos::default();
            videos.add(file("loop.ts"), VideoFile::read(bytes).unwrap());
            let mut studio = Studio::new(show.clone(), Settings::default());
            studio.start(0);
            // Three times and a half.
            for number in 0..u64::from(pictures_per_second) * 7 / 2 {
                let moment = next(&mut studio, number);
                // The video has 30 pictures a second, and its times are rounded to 1/90000 s.
                let due = number * 30 / u64::from(pictures_per_second);
                let expected = expected[usize::try_from(due % 30).unwrap()];
                let sum = seen(&mut videos, &show, &moment, 0, expected);
                assert_eq!(sum, expected, "{number} at {pictures_per_second} a second");
            }
        }
    }
}

#[test]
fn the_same_video_in_two_scenes_is_in_two_places() {
    let expected = checksums(include_str!("fixtures/h264.pictures.txt"));
    let show = show(30, "loop.ts");
    let mut videos = Videos::default();
    videos.add(file("loop.ts"), VideoFile::read(H264).unwrap());
    let mut studio = Studio::new(show.clone(), Settings::default());
    studio.start(0);
    for number in 0..20 {
        let moment = next(&mut studio, number);
        seen(
            &mut videos,
            &show,
            &moment,
            0,
            expected[usize::try_from(number).unwrap()],
        );
    }
    studio
        .choose(&Id::new("out").unwrap(), &Id::new("again").unwrap())
        .unwrap();
    let mut faded = 0;
    for number in 20..35 {
        let moment = next(&mut studio, number);
        let output = &moment.outputs[0];
        assert_eq!(output.shown.since, 20);
        let new = expected[usize::try_from(number - 20).unwrap()];
        assert_eq!(seen(&mut videos, &show, &moment, 20, new), new, "{number}");
        if output.fade.is_some() {
            faded += 1;
            let leaving = expected[usize::try_from(number % 30).unwrap()];
            assert_eq!(
                seen(&mut videos, &show, &moment, 0, leaving),
                leaving,
                "{number}"
            );
        }
    }
    assert!(faded > 3, "{faded}");
}

#[test]
fn what_is_wrong_with_a_file_is_said_before_the_live() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    assert!(Videos::read(&folder, &show(30, "h264.ts")).is_ok());
    for (name, problem) in [
        ("missing.ts", "missing.ts: cannot be read"),
        ("README.md", "README.md: must be an MPEG-TS file"),
    ] {
        let errors = Videos::read(&folder, &show(30, name)).unwrap_err();
        assert_eq!(errors.len(), 1);
        let said = errors[0].to_string();
        assert!(said.starts_with(problem), "{said}");
    }

    let mut hole = H264.to_vec();
    hole.drain(188 * 60..188 * 63);
    assert_eq!(VideoFile::read(&hole).unwrap_err(), "is damaged");
    // Without its first keyframe.
    let late = &H264[188 * 40..];
    assert!(VideoFile::read(late).is_err());
}
