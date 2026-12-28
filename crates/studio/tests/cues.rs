//! What events set off, and who wins, on a simulated clock.

#![allow(clippy::unwrap_used)]

mod support;

use studio::programme::{MOST_WAITING, Moment, Refusal, Studio};
use studio::show::Value;
use support::{EVERY_FIELD, SECOND, id, moments, on, play, scenes_on, studio, studio_of, text};

const STREAM: usize = 0;
const WALL: usize = 1;
const CAMERA: &str = "main-a";

/// A live on for a second.
fn live() -> Studio {
    let mut studio = studio();
    play(&mut studio, &[CAMERA], 0, SECOND);
    studio
}

fn hello(studio: &mut Studio, who: &str, now_us: u64) {
    studio
        .event(&id("hello"), &[(id("who"), text(who))], now_us)
        .unwrap();
}

/// Plays `seconds` more, from `from` seconds.
fn seconds(studio: &mut Studio, from: u64, seconds: u64) -> Vec<Moment> {
    play(studio, &[CAMERA], from * SECOND, (from + seconds) * SECOND)
}

#[test]
fn a_cue_shows_its_scene_with_what_the_event_says_then_gives_back_what_was_on_air() {
    let mut studio = live();
    hello(&mut studio, "a", SECOND);
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(-0.5)));
    let made = seconds(&mut studio, 1, 4);
    assert_eq!(scenes_on(&made, STREAM), ["camera-info", "camera"]);
    let stream = on(&made, STREAM);
    let lasted = stream
        .iter()
        .take_while(|output| output.shown.scene == id("camera-info"))
        .count();
    assert_eq!(lasted, 75, "2.5 s");

    let shown = &stream[10].shown;
    assert_eq!(studio.value_in(shown, &id("label")), Some(&text("Ada")));
    // Not said by the event nor its list: the show's own.
    assert_eq!(
        studio.value_in(&stream[80].shown, &id("label")),
        studio.value(&id("label"))
    );
    let sound = stream[10].sound.clone().unwrap();
    assert_eq!((sound.file.as_str(), sound.since), ("ada.flac", 30));
    assert!(stream[lasted..].iter().all(|output| output.sound.is_none()));
    // The scene leaving keeps what its event said.
    let fade = stream[lasted + 3].fade.as_ref().unwrap();
    assert_eq!(
        studio.value_in(&fade.from, &id("label")),
        Some(&text("Ada"))
    );
}

#[test]
fn a_sound_comes_from_the_event_else_from_the_show() {
    let mut studio = live();
    hello(&mut studio, "b", SECOND);
    let made = seconds(&mut studio, 1, 1);
    let file = |studio: &[Moment]| {
        let output = &studio.last().unwrap().outputs[STREAM];
        output.sound.as_ref().unwrap().file.to_string()
    };
    assert_eq!(file(&made), "default.flac");
    studio.set_value(&id("jingle"), Value::File(None)).unwrap();
    hello(&mut studio, "b", 2 * SECOND);
    assert_eq!(file(&seconds(&mut studio, 2, 3)), "hello.flac");
}

#[test]
fn cues_wait_for_their_turn_each_with_its_own_details() {
    let mut studio = live();
    hello(&mut studio, "a", SECOND);
    hello(&mut studio, "b", SECOND);
    let made = seconds(&mut studio, 1, 8);
    let names: Vec<_> = on(&made, STREAM)
        .iter()
        .map(|output| studio.value_in(&output.shown, &id("label")).cloned())
        .fold(Vec::new(), |mut names, name| {
            if names.last() != Some(&name) {
                names.push(name);
            }
            names
        });
    let own = studio.value(&id("label")).cloned();
    assert_eq!(names, [Some(text("Ada")), Some(text("Bo")), own]);
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(0.5)));
}

#[test]
fn a_more_important_cue_goes_first_and_a_late_one_is_dropped() {
    let mut studio = live();
    // On the wall, "music-only" waits half a second at most, behind "hello-everywhere".
    hello(&mut studio, "a", SECOND);
    let wall = on(&seconds(&mut studio, 1, 6), WALL);
    assert!(wall[0].shown.scene == id("card") && wall[0].sound.is_none());
    assert!(wall.iter().all(|output| output.sound.is_none()));

    let patient = EVERY_FIELD.replace("\"tooLateAfterSeconds\": 0.5", "\"tooLateAfterSeconds\": 5");
    let mut studio = studio_of(&patient);
    play(&mut studio, &[CAMERA], 0, SECOND);
    hello(&mut studio, "a", SECOND);
    let wall = on(&seconds(&mut studio, 1, 6), WALL);
    let heard = wall.iter().filter(|output| output.sound.is_some()).count();
    assert_eq!(heard, 30, "1 s");
    assert!(wall[74].sound.is_none() && wall[76].sound.is_some());
}

#[test]
fn a_person_takes_over_from_a_cue_at_once() {
    let mut studio = live();
    hello(&mut studio, "a", SECOND);
    seconds(&mut studio, 1, 1);
    studio.choose(&id("stream"), &id("back-soon")).unwrap();
    let made = seconds(&mut studio, 2, 1);
    assert_eq!(scenes_on(&made, STREAM), ["back-soon"]);
    assert!(made[0].outputs[STREAM].sound.is_none());
    // The other output is not concerned.
    assert_eq!(made[0].outputs[WALL].shown.scene, id("card"));
}

#[test]
fn a_held_scene_stays_and_cues_wait() {
    let mut studio = live();
    studio.lock(&id("stream"), true).unwrap();
    hello(&mut studio, "a", SECOND);
    assert_eq!(scenes_on(&seconds(&mut studio, 1, 5), STREAM), ["camera"]);
    studio.lock(&id("stream"), false).unwrap();
    let made = seconds(&mut studio, 6, 4);
    assert_eq!(scenes_on(&made, STREAM), ["camera-info", "camera"]);
    // 20 s of patience, no more.
    studio.lock(&id("stream"), true).unwrap();
    hello(&mut studio, "a", 10 * SECOND);
    seconds(&mut studio, 10, 21);
    studio.lock(&id("stream"), false).unwrap();
    assert_eq!(scenes_on(&seconds(&mut studio, 31, 2), STREAM), ["camera"]);
}

#[test]
fn private_silences_a_cue_and_no_cue_breaks_it() {
    let mut studio = live();
    hello(&mut studio, "a", SECOND);
    seconds(&mut studio, 1, 1);
    studio.hide(None, true).unwrap();
    hello(&mut studio, "b", 2 * SECOND);
    for index in [STREAM, WALL] {
        let made = on(&seconds(&mut studio, 2, 1), index);
        assert!(made.iter().all(|output| {
            output.shown.scene == id("private") && output.sound.is_none() && output.fade.is_none()
        }));
    }
}

#[test]
fn a_cue_whose_camera_is_away_shows_the_waiting_scene_and_still_ends() {
    let mut studio = live();
    let made = play(&mut studio, &[], SECOND, 5 * SECOND);
    assert_eq!(scenes_on(&made, STREAM), ["camera", "back-soon"]);
    hello(&mut studio, "a", 5 * SECOND);
    let made = play(&mut studio, &[], 5 * SECOND, 6 * SECOND);
    assert_eq!(scenes_on(&made, STREAM), ["back-soon"]);
    let made = play(&mut studio, &[CAMERA], 6 * SECOND, 10 * SECOND);
    assert_eq!(
        scenes_on(&made, STREAM),
        ["back-soon", "camera-info", "camera"]
    );
}

#[test]
fn a_wrong_event_is_refused_and_changes_nothing() {
    let mut studio = live();
    let who = |value| (id("who"), value);
    let long = Value::Text("x".repeat(5000).into());
    for (event, said, refusal) in [
        ("bye", vec![], Refusal::UnknownEvent(id("bye"))),
        ("hello", vec![], Refusal::MissingDetail(id("who"))),
        (
            "hello",
            vec![who(text("a")), who(text("b"))],
            Refusal::UnexpectedDetail(id("who")),
        ),
        (
            "hello",
            vec![who(text("a")), (id("count"), Value::Number(1.0))],
            Refusal::UnexpectedDetail(id("count")),
        ),
        (
            "hello",
            vec![who(Value::Number(1.0))],
            Refusal::WrongValue(id("who")),
        ),
        (
            "hello",
            vec![who(text("z"))],
            Refusal::UnknownEntry {
                list: id("people"),
                entry: "z".to_owned(),
            },
        ),
        (
            "rename",
            vec![(id("label"), long)],
            Refusal::WrongValue(id("label")),
        ),
    ] {
        assert_eq!(studio.event(&id(event), &said, SECOND), Err(refusal));
    }
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(-1.5)));
    assert_eq!(scenes_on(&seconds(&mut studio, 1, 1), STREAM), ["camera"]);
}

#[test]
fn without_a_live_an_event_changes_values_only() {
    let mut studio = studio();
    hello(&mut studio, "a", 0);
    studio
        .event(&id("rename"), &[(id("label"), text("New"))], 0)
        .unwrap();
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(-0.5)));
    assert_eq!(studio.value(&id("label")), Some(&text("New")));
    let made = seconds(&mut studio, 0, 1);
    assert_eq!(scenes_on(&made, STREAM), ["camera"]);
}

#[test]
fn a_flood_of_events_keeps_the_oldest_and_ends() {
    let mut studio = live();
    for _ in 0..10_000 {
        hello(&mut studio, "a", SECOND);
    }
    // One under way at a time, 2.5 s each, 20 s of patience: the flood is over within 23 s.
    let made = moments(&mut studio, 30 * SECOND);
    const { assert!(MOST_WAITING >= 9) };
    assert_eq!(made.last().unwrap().outputs[WALL].shown.scene, id("card"));
    assert!(made.last().unwrap().outputs[WALL].sound.is_none());
    let cues = on(&made, STREAM)
        .iter()
        .filter_map(|output| output.sound.as_ref().map(|sound| sound.since))
        .fold(Vec::new(), |mut starts, start| {
            if starts.last() != Some(&start) {
                starts.push(start);
            }
            starts
        });
    assert!((8..=9).contains(&cues.len()), "{cues:?}");
}
