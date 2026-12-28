//! Two shows with nothing in common, played by the same engine: a match and a podcast.

#![allow(clippy::unwrap_used)]

mod support;

use studio::show::Value;
use support::{MATCH, PODCAST, SECOND, id, on, play, scenes_on, studio_of, text};

#[test]
fn a_goal_by_number_10() {
    const CAMERAS: [&str; 3] = ["wide", "close", "bench"];
    const STREAM: usize = 0;
    const GIANT_SCREEN: usize = 1;
    const BAR: usize = 2;
    let mut studio = studio_of(MATCH);
    assert!(play(&mut studio, &CAMERAS, 0, SECOND).is_empty());
    studio.start(SECOND);
    studio
        .set_value(&id("minute"), Value::Number(12.0))
        .unwrap();
    play(&mut studio, &CAMERAS, SECOND, 5 * SECOND);

    studio
        .event(&id("goal"), &[(id("player"), text("10"))], 5 * SECOND)
        .unwrap();
    assert_eq!(studio.value(&id("home-score")), Some(&Value::Number(1.0)));
    let made = play(&mut studio, &CAMERAS, 5 * SECOND, 15 * SECOND);
    assert_eq!(scenes_on(&made, STREAM), ["goal", "wide"]);
    assert_eq!(scenes_on(&made, GIANT_SCREEN), ["player-card", "board"]);
    assert_eq!(on(&made, STREAM), on(&made, BAR));
    for output in [STREAM, GIANT_SCREEN] {
        let shown = &made[100].outputs[output].shown;
        assert_eq!(
            studio.value_in(shown, &id("player-name")),
            Some(&text("Alex Durand"))
        );
    }
    let last = made
        .iter()
        .rposition(|moment| moment.outputs[STREAM].shown.scene == id("goal"));
    assert_eq!(last, Some(8 * 50 - 1), "8 s at 50 pictures a second");
    let sound = made[0].outputs[STREAM].sound.as_ref().unwrap();
    assert_eq!(sound.file.as_str(), "player-10.flac");

    // Number 7 has no sound of his own; the close camera is down: the giant screen does not care.
    studio
        .event(&id("goal"), &[(id("player"), text("7"))], 15 * SECOND)
        .unwrap();
    let made = play(&mut studio, &["wide"], 15 * SECOND, 25 * SECOND);
    assert_eq!(scenes_on(&made, STREAM), ["goal", "back-soon", "wide"]);
    assert_eq!(scenes_on(&made, GIANT_SCREEN), ["player-card", "board"]);
    let sound = made[0].outputs[STREAM].sound.as_ref().unwrap();
    assert_eq!(sound.file.as_str(), "goal.flac");
    assert_eq!(studio.value(&id("home-score")), Some(&Value::Number(2.0)));
}

#[test]
fn a_podcast_follows_who_speaks() {
    const INPUTS: [&str; 3] = ["table", "guest-1", "guest-2"];
    const STREAM: usize = 0;
    const RECORDING: usize = 1;
    let mut studio = studio_of(PODCAST);
    studio.start(0);
    play(&mut studio, &INPUTS, 0, 2 * SECOND);
    let mut made = Vec::new();
    for (event, guest, at) in [("guest-1-speaks", "1", 2), ("guest-2-speaks", "2", 8)] {
        studio
            .event(&id(event), &[(id("guest"), text(guest))], at * SECOND)
            .unwrap();
        made.extend(play(&mut studio, &INPUTS, at * SECOND, (at + 6) * SECOND));
    }
    assert_eq!(
        scenes_on(&made, STREAM),
        ["guest-1", "table", "guest-2", "table"]
    );
    assert_eq!(scenes_on(&made, RECORDING), ["both"]);
    let shown = &made[0].outputs[STREAM].shown;
    assert_eq!(
        studio.value_in(shown, &id("guest-name")),
        Some(&text("Camille"))
    );

    // A new subject: a sound, the scene stays, the text too.
    studio
        .event(
            &id("new-subject"),
            &[(id("subject"), text("Travelling light"))],
            14 * SECOND,
        )
        .unwrap();
    let made = play(&mut studio, &INPUTS, 14 * SECOND, 18 * SECOND);
    assert_eq!(scenes_on(&made, STREAM), ["table"]);
    assert!(made[0].outputs[STREAM].sound.is_some());
    assert!(made.last().unwrap().outputs[STREAM].sound.is_none());
    assert_eq!(
        studio.value(&id("subject")),
        Some(&text("Travelling light"))
    );
}
