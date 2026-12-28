//! What is on air when a camera comes and goes and people take over, on a simulated clock.

#![allow(clippy::unwrap_used)]

mod support;

use studio::programme::{Moment, OnAir, Refusal, SavedState, Settings, Studio};
use studio::show::{PictureRate, Value};
use support::{EVERY_FIELD, MINUTE, SECOND, id, moments, on, play, show, studio, text};

/// The two ways in of the main camera, the preferred one first.
const A: &str = "main-a";
const B: &str = "main-b";
const STREAM: usize = 0;

fn last_scene(made: &[Moment]) -> String {
    made.last().unwrap().outputs[STREAM].shown.scene.to_string()
}

fn choose(studio: &mut Studio, scene: &str) {
    studio.choose(&id("stream"), &id(scene)).unwrap();
}

/// Whether the stream showed only `scene`, and never faded.
fn only(made: &[Moment], scene: &str) -> bool {
    on(made, STREAM)
        .iter()
        .all(|output| output.shown.scene == id(scene) && output.fade.is_none())
}

#[test]
fn the_first_picture_starts_the_live() {
    let mut studio = studio();
    assert_eq!(studio.next_due_us(), None);
    assert!(moments(&mut studio, MINUTE).is_empty());
    let made = play(&mut studio, &[A], MINUTE, MINUTE + SECOND);
    assert_eq!(studio.on_air(), OnAir::Live);
    assert_eq!(made[0].number, 0);
    assert_eq!(made[0].outputs[STREAM].shown.scene, id("camera"));
    assert_eq!(made[0].cameras, [Some(id(A)), None]);
    assert_eq!(made[29].first_sample(PictureRate::P30), 29 * 1600);
}

#[test]
fn the_waiting_scene_comes_after_a_second_and_leaves_when_the_camera_is_steady() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, 10 * SECOND);
    assert_eq!(
        last_scene(&play(&mut studio, &[], 10 * SECOND, 10 * SECOND + 900_000)),
        "camera"
    );
    let made = play(&mut studio, &[], 10 * SECOND + 900_000, 20 * SECOND);
    assert_eq!(last_scene(&made), "back-soon");
    let change = made
        .iter()
        .position(|moment| moment.outputs[STREAM].shown.scene == id("back-soon"))
        .unwrap();
    assert!(change <= 4, "after {change} pictures");
    assert_eq!(
        made[change].outputs[STREAM]
            .fade
            .as_ref()
            .unwrap()
            .from
            .scene,
        id("camera")
    );
    assert!(made[change + 9].outputs[STREAM].fade.is_none());

    let made = play(&mut studio, &[A], 20 * SECOND, 21 * SECOND);
    let back = made
        .iter()
        .position(|moment| moment.outputs[STREAM].shown.scene == id("camera"))
        .unwrap();
    assert!((14..=17).contains(&back), "after {back} pictures");
}

#[test]
fn a_camera_that_comes_and_goes_does_not_make_scenes_blink() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    play(&mut studio, &[], SECOND, 5 * SECOND);
    for burst in 0..10 {
        let start = (5 + 2 * burst) * SECOND;
        let mut made = play(&mut studio, &[A], start, start + 400_000);
        made.extend(play(&mut studio, &[], start + 400_000, start + 2 * SECOND));
        assert!(
            made.iter()
                .all(|moment| moment.outputs[STREAM].shown.scene == id("back-soon"))
        );
    }
}

#[test]
fn the_other_way_in_takes_over_only_when_the_first_stops() {
    let mut studio = studio();
    play(&mut studio, &[B], 0, SECOND);
    let both = play(&mut studio, &[A, B], SECOND, 5 * SECOND);
    assert!(both.iter().all(|moment| moment.cameras[0] == Some(id(B))));
    let made = play(&mut studio, &[A], 5 * SECOND, 8 * SECOND);
    assert_eq!(made.last().unwrap().cameras[0], Some(id(A)));
    assert!(
        made.iter()
            .all(|moment| moment.outputs[STREAM].shown.scene == id("camera"))
    );
    let both = play(&mut studio, &[A, B], 8 * SECOND, 10 * SECOND);
    assert!(both.iter().all(|moment| moment.cameras[0] == Some(id(A))));
}

#[test]
fn private_is_at_once_without_a_fade_and_nothing_takes_it_off() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "private");
    let mut made = play(&mut studio, &[A], SECOND, 2 * SECOND);
    made.extend(play(&mut studio, &[], 2 * SECOND, 10 * SECOND));
    made.extend(play(&mut studio, &[B], 10 * SECOND, 12 * SECOND));
    assert!(only(&made, "private"));

    // The live ends of itself, the camera comes back: still private.
    assert!(!moments(&mut studio, 30 * MINUTE).is_empty());
    assert_eq!(studio.on_air(), OnAir::Ready);
    let made = play(&mut studio, &[A], 31 * MINUTE, 31 * MINUTE + SECOND);
    assert!(
        made.iter()
            .all(|moment| moment.outputs[STREAM].shown.scene == id("private"))
    );
}

#[test]
fn a_scene_chosen_while_the_camera_is_away_waits_for_it() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    play(&mut studio, &[], SECOND, 5 * SECOND);
    choose(&mut studio, "camera-info");
    assert_eq!(
        last_scene(&play(&mut studio, &[], 5 * SECOND, 6 * SECOND)),
        "back-soon"
    );
    assert_eq!(
        last_scene(&play(&mut studio, &[A], 6 * SECOND, 8 * SECOND)),
        "camera-info"
    );
    assert!(studio.choose(&id("stream"), &id("nowhere")).is_err());
    assert_eq!(studio.chosen(&id("stream")), Some(&id("camera-info")));
}

#[test]
fn a_long_absence_ends_the_live_and_the_next_picture_starts_another() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "camera-info");
    studio.mute(None, true).unwrap();
    let made = moments(&mut studio, 15 * MINUTE);
    assert_eq!(studio.on_air(), OnAir::Live);
    assert_eq!(last_scene(&made), "back-soon");
    moments(&mut studio, 15 * MINUTE + 2 * SECOND);
    assert_eq!(studio.on_air(), OnAir::Ready);
    assert_eq!(studio.next_due_us(), None);
    let made = play(&mut studio, &[A], 60 * MINUTE, 60 * MINUTE + SECOND);
    assert_eq!(
        (
            made[0].number,
            made[0].outputs[STREAM].shown.scene.as_str(),
            made[0].outputs[STREAM].muted
        ),
        (0, "camera", false)
    );
}

#[test]
fn a_live_stopped_by_hand_stays_stopped_while_the_camera_sends() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    studio.stop();
    assert!(play(&mut studio, &[A], SECOND, 20 * MINUTE).is_empty());
    // A person can start again, camera or not.
    studio.start(20 * MINUTE);
    assert_eq!(
        play(&mut studio, &[], 20 * MINUTE, 20 * MINUTE + SECOND).len(),
        30
    );
    studio.stop();
    // Or the camera, once it has been away for long: the next morning.
    assert!(!play(&mut studio, &[A], 600 * MINUTE, 600 * MINUTE + SECOND).is_empty());
}

#[test]
fn after_a_crash_the_live_goes_on_at_once() {
    let mut before = studio();
    play(&mut before, &[A], 0, 10 * SECOND);
    choose(&mut before, "camera-info");
    before.mute(None, true).unwrap();
    let text = before.saved_state(10 * SECOND).to_text();
    let saved = SavedState::parse(&text).unwrap();
    // The machine rebooted: its clock starts again from almost nothing.
    let now = 3 * SECOND;
    let mut studio = Studio::resume(
        show(EVERY_FIELD),
        Settings::default(),
        &saved,
        90 * SECOND,
        now,
    );
    let made = moments(&mut studio, now);
    assert_eq!(
        (
            made.len(),
            made[0].outputs[STREAM].shown.scene.as_str(),
            made[0].outputs[STREAM].muted
        ),
        (1, "back-soon", true)
    );
    assert_eq!(studio.live_us(now), 100 * SECOND);
    assert_eq!(
        last_scene(&play(&mut studio, &[A], now, now + 2 * SECOND)),
        "camera-info"
    );
}

#[test]
fn a_crash_does_not_make_the_absence_start_again() {
    let mut before = studio();
    play(&mut before, &[A], 0, SECOND);
    moments(&mut before, 10 * MINUTE);
    let saved = before.saved_state(10 * MINUTE);
    let resume = |down_us| {
        Studio::resume(
            show(EVERY_FIELD),
            Settings::default(),
            &saved,
            down_us,
            SECOND,
        )
    };
    let mut studio = resume(MINUTE);
    moments(&mut studio, 5 * MINUTE);
    assert_eq!(studio.on_air(), OnAir::Ready);
    assert_eq!(resume(6 * MINUTE).on_air(), OnAir::Ready);
}

#[test]
fn a_chosen_scene_that_no_longer_exists_becomes_private() {
    let mut saved = studio().saved_state(0);
    saved.outputs[STREAM].chosen = Some(id("gone"));
    let studio = Studio::resume(show(EVERY_FIELD), Settings::default(), &saved, 0, 0);
    assert!(studio.is_private(&id("stream")));
    assert!(!studio.is_private(&id("wall")));
}

#[test]
fn a_damaged_saved_state_is_refused() {
    let text = studio().saved_state(0).to_text();
    assert!(SavedState::parse(&text).is_ok());
    let whole = text.trim_end().len();
    for length in (0..whole).filter(|length| text.is_char_boundary(*length)) {
        assert!(SavedState::parse(&text[..length]).is_err(), "{length}");
    }
    assert!(SavedState::parse(&text.replace("ready", "on")).is_err());
}

#[test]
fn a_studio_held_up_makes_the_pictures_it_missed() {
    let mut studio = studio();
    studio.start(0);
    let made = moments(&mut studio, 10 * SECOND);
    assert_eq!(made.len(), 301);
    assert!(
        made.iter()
            .zip(0..)
            .all(|(moment, number)| moment.number == number)
    );
}

#[test]
fn new_scenes_never_show_what_was_private() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "private");
    // The scene called "private" becomes one with the camera; "hidden" takes its role.
    let changed = EVERY_FIELD
        .replace("\"id\": \"private\"", "\"id\": \"hidden\"")
        .replace("\"private\": \"private\"", "\"private\": \"hidden\"")
        .replace("\"id\": \"two-at-once\"", "\"id\": \"private\"");
    studio.replace_show(show(&changed), SECOND).unwrap();
    let made = play(&mut studio, &[A], SECOND, 2 * SECOND);
    assert!(only(&made, "hidden"));
}

#[test]
fn a_scene_on_air_that_is_gone_is_left_at_once() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "camera-info");
    play(&mut studio, &[A], SECOND, 2 * SECOND);
    let changed = EVERY_FIELD.replace("camera-info", "renamed");
    studio.replace_show(show(&changed), SECOND).unwrap();
    let made = play(&mut studio, &[A], 2 * SECOND, 3 * SECOND);
    assert!(only(&made, "private"));
}

#[test]
fn private_is_left_by_hand_only_even_when_another_scene_is_chosen() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    studio.hide(None, true).unwrap();
    choose(&mut studio, "camera-info");
    let made = play(&mut studio, &[A], SECOND, 2 * SECOND);
    assert!(only(&made, "private"));
    assert!(
        on(&made, 1)
            .iter()
            .all(|wall| wall.shown.scene == id("private"))
    );
    studio.hide(None, false).unwrap();
    let made = play(&mut studio, &[A], 2 * SECOND, 3 * SECOND);
    assert_eq!(last_scene(&made), "camera-info");
}

#[test]
fn one_output_can_be_private_or_mute_alone_even_one_that_shows_another() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    studio.hide(Some(&id("hall")), true).unwrap();
    studio.mute(Some(&id("hall")), true).unwrap();
    let last = play(&mut studio, &[A], SECOND, 2 * SECOND).pop().unwrap();
    let shown: Vec<_> = last
        .outputs
        .iter()
        .map(|output| (output.shown.scene.as_str(), output.muted))
        .collect();
    assert_eq!(
        shown,
        [("camera", false), ("card", false), ("private", true)]
    );
    // What hides an output hides those that show it.
    studio.hide(Some(&id("hall")), false).unwrap();
    studio.hide(Some(&id("stream")), true).unwrap();
    let last = play(&mut studio, &[A], 2 * SECOND, 3 * SECOND)
        .pop()
        .unwrap();
    assert_eq!(last.outputs[2].shown.scene, id("private"));
    assert_eq!(last.outputs[1].shown.scene, id("card"));
}

#[test]
fn an_output_that_shows_another_changes_with_it() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "camera-info");
    let made = play(&mut studio, &[A], SECOND, 2 * SECOND);
    assert_eq!(on(&made, 0), on(&made, 2));
    let refusal = studio.choose(&id("hall"), &id("camera")).unwrap_err();
    assert_eq!(refusal, Refusal::ShowsAnother(id("hall")));
    assert!(studio.lock(&id("hall"), true).is_err());
}

#[test]
fn a_scene_waits_for_every_camera_it_needs() {
    let mut studio = studio();
    play(&mut studio, &[A], 0, SECOND);
    choose(&mut studio, "two-at-once");
    let made = play(&mut studio, &[A], SECOND, 2 * SECOND);
    assert_eq!(last_scene(&made), "back-soon");
    let made = play(&mut studio, &[A, "side-a"], 2 * SECOND, 4 * SECOND);
    assert_eq!(last_scene(&made), "two-at-once");
    assert_eq!(
        studio.picture(&id("nowhere"), 4 * SECOND),
        Err(Refusal::UnknownInput(id("nowhere")))
    );
}

#[test]
fn a_show_can_leave_the_start_and_the_end_to_people() {
    let by_hand = EVERY_FIELD
        .replace(
            "\"startsWithACamera\": true",
            "\"startsWithACamera\": false",
        )
        .replace(
            "\"endsAfterSecondsWithoutCamera\": 900",
            "\"endsAfterSecondsWithoutCamera\": null",
        );
    let mut studio = Studio::new(show(&by_hand), Settings::default());
    assert!(play(&mut studio, &[A], 0, SECOND).is_empty());
    studio.start(SECOND);
    assert!(!moments(&mut studio, 60 * MINUTE).is_empty());
    assert_eq!(studio.on_air(), OnAir::Live);
    studio.stop();
    assert!(play(&mut studio, &[A], 200 * MINUTE, 201 * MINUTE).is_empty());
}

#[test]
fn every_rate_follows_the_clock_exactly() {
    for rate in PictureRate::ALL {
        let per_second = rate.per_second();
        let changed = EVERY_FIELD.replace(
            "\"picturesPerSecond\": 30",
            &format!("\"picturesPerSecond\": {per_second}"),
        );
        let mut studio = Studio::new(show(&changed), Settings::default());
        studio.start(0);
        let made = moments(&mut studio, 3600 * SECOND / 60);
        assert_eq!(made.len() as u64, 60 * per_second + 1);
        assert_eq!(made.last().unwrap().first_sample(rate), 60 * 48_000);
    }
}

#[test]
fn during_a_live_the_outputs_stay_the_same() {
    let mut studio = studio();
    let faster = EVERY_FIELD.replace("\"picturesPerSecond\": 30", "\"picturesPerSecond\": 60");
    let larger = EVERY_FIELD.replace("\"width\": 1280", "\"width\": 1920");
    assert_ne!(larger, EVERY_FIELD);
    studio.start(0);
    for changed in [&faster, &larger] {
        assert_eq!(
            studio.replace_show(show(changed), 0),
            Err(Refusal::LiveNeedsSameOutputs)
        );
    }
    studio.stop();
    studio.replace_show(show(&faster), 0).unwrap();
    assert_eq!(studio.show().picture_rate(), PictureRate::P60);
}

#[test]
fn values_survive_a_crash_and_a_new_show() {
    let mut before = studio();
    let photo = show(EVERY_FIELD).lists()[0].entries[0].values[1].clone();
    before.set_value(&id("count"), Value::Number(3.25)).unwrap();
    before.set_value(&id("label"), text("Zoé")).unwrap();
    before.set_value(&photo.0, photo.1.clone()).unwrap();
    let wrong = before.set_value(&id("count"), text("3"));
    assert_eq!(wrong, Err(Refusal::WrongValue(id("count"))));
    let too_large = before.set_value(&id("count"), Value::Number(f64::INFINITY));
    assert_eq!(too_large, Err(Refusal::WrongValue(id("count"))));

    let saved = SavedState::parse(&before.saved_state(0).to_text()).unwrap();
    assert_eq!(saved, before.saved_state(0));
    let mut studio = Studio::resume(show(EVERY_FIELD), Settings::default(), &saved, 0, 0);
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(3.25)));
    assert_eq!(studio.value(&photo.0), Some(&photo.1));
    let changed = EVERY_FIELD.replace("-1.5", "8");
    studio.replace_show(show(&changed), 0).unwrap();
    assert_eq!(studio.value(&id("count")), Some(&Value::Number(3.25)));
    assert_eq!(studio.value(&id("label")), Some(&text("Zoé")));
}
