//! What is on air when the camera comes and goes and people take over, on a simulated clock.

#![allow(clippy::unwrap_used)]

mod support;

use studio::programme::{InputId, Moment, OnAir, SavedState, Settings, Studio};
use studio::scene::SceneCollection;
use support::{EVERY_FIELD, MINUTE, SECOND, id, moments, scenes, studio};

use InputId::{Freewheel, Srtla};

const PICTURE: u64 = SECOND / 30;

/// Plays from `from_us` to `to_us`, the camera sending 30 pictures a second through `inputs`.
fn play(studio: &mut Studio, inputs: &[InputId], from_us: u64, to_us: u64) -> Vec<Moment> {
    let mut made = Vec::new();
    let mut now_us = from_us;
    while now_us < to_us {
        for input in inputs {
            studio.picture(*input, now_us);
        }
        made.extend(moments(studio, now_us));
        now_us += PICTURE;
    }
    made
}

fn last_scene(made: &[Moment]) -> &str {
    made.last().unwrap().scene.as_str()
}

#[test]
fn the_first_picture_starts_the_live() {
    let mut studio = studio();
    assert_eq!(studio.next_due_us(), None);
    assert!(moments(&mut studio, MINUTE).is_empty());
    let made = play(&mut studio, &[Freewheel], MINUTE, MINUTE + SECOND);
    assert_eq!(studio.on_air(), OnAir::Live);
    assert_eq!(made[0].number, 0);
    assert_eq!(made[0].scene, id("camera"));
    assert_eq!(made[0].camera, Some(Freewheel));
    assert_eq!(made[29].first_sample(), 29 * 1600);
}

#[test]
fn the_waiting_scene_comes_after_a_second_and_leaves_when_the_camera_is_steady() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, 10 * SECOND);
    assert_eq!(
        last_scene(&play(&mut studio, &[], 10 * SECOND, 10 * SECOND + 900_000)),
        "camera"
    );
    let made = play(&mut studio, &[], 10 * SECOND + 900_000, 20 * SECOND);
    assert_eq!(last_scene(&made), "back-soon");
    let change = made
        .iter()
        .position(|moment| moment.scene == id("back-soon"))
        .unwrap();
    assert!(change <= 4, "after {change} pictures");
    assert_eq!(made[change].fade.as_ref().unwrap().from, id("camera"));
    assert!(made[change + 9].fade.is_none());

    let made = play(&mut studio, &[Freewheel], 20 * SECOND, 21 * SECOND);
    let back = made
        .iter()
        .position(|moment| moment.scene == id("camera"))
        .unwrap();
    assert!((14..=17).contains(&back), "after {back} pictures");
}

#[test]
fn a_camera_that_comes_and_goes_does_not_make_scenes_blink() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    play(&mut studio, &[], SECOND, 5 * SECOND);
    for burst in 0..10 {
        let start = (5 + 2 * burst) * SECOND;
        let mut made = play(&mut studio, &[Freewheel], start, start + 400_000);
        made.extend(play(&mut studio, &[], start + 400_000, start + 2 * SECOND));
        assert!(made.iter().all(|moment| moment.scene == id("back-soon")));
    }
}

#[test]
fn the_other_way_in_takes_over_only_when_the_first_stops() {
    let mut studio = studio();
    play(&mut studio, &[Srtla], 0, SECOND);
    let both = play(&mut studio, &[Freewheel, Srtla], SECOND, 5 * SECOND);
    assert!(both.iter().all(|moment| moment.camera == Some(Srtla)));
    let made = play(&mut studio, &[Freewheel], 5 * SECOND, 8 * SECOND);
    assert_eq!(made.last().unwrap().camera, Some(Freewheel));
    assert!(made.iter().all(|moment| moment.scene == id("camera")));
    let both = play(&mut studio, &[Freewheel, Srtla], 8 * SECOND, 10 * SECOND);
    assert!(both.iter().all(|moment| moment.camera == Some(Freewheel)));
}

#[test]
fn private_is_at_once_without_a_fade_and_nothing_takes_it_off() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    studio.choose(&id("private")).unwrap();
    let mut made = play(&mut studio, &[Freewheel], SECOND, 2 * SECOND);
    made.extend(play(&mut studio, &[], 2 * SECOND, 10 * SECOND));
    made.extend(play(&mut studio, &[Srtla], 10 * SECOND, 12 * SECOND));
    assert!(
        made.iter()
            .all(|moment| moment.scene == id("private") && moment.fade.is_none())
    );

    // The live ends of itself, the camera comes back: still private.
    assert!(!moments(&mut studio, 30 * MINUTE).is_empty());
    assert_eq!(studio.on_air(), OnAir::Ready);
    let made = play(&mut studio, &[Freewheel], 31 * MINUTE, 31 * MINUTE + SECOND);
    assert!(made.iter().all(|moment| moment.scene == id("private")));
}

#[test]
fn a_scene_chosen_while_the_camera_is_away_waits_for_it() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    play(&mut studio, &[], SECOND, 5 * SECOND);
    studio.choose(&id("camera-info")).unwrap();
    assert_eq!(
        last_scene(&play(&mut studio, &[], 5 * SECOND, 6 * SECOND)),
        "back-soon"
    );
    assert_eq!(
        last_scene(&play(&mut studio, &[Freewheel], 6 * SECOND, 8 * SECOND)),
        "camera-info"
    );
    assert!(studio.choose(&id("nowhere")).is_err());
    assert_eq!(studio.chosen(), &id("camera-info"));
}

#[test]
fn a_long_absence_ends_the_live_and_the_next_picture_starts_another() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    studio.choose(&id("camera-info")).unwrap();
    studio.mute(true);
    let made = moments(&mut studio, 15 * MINUTE);
    assert_eq!(studio.on_air(), OnAir::Live);
    assert_eq!(last_scene(&made), "back-soon");
    moments(&mut studio, 15 * MINUTE + 2 * SECOND);
    assert_eq!(studio.on_air(), OnAir::Ready);
    assert_eq!(studio.next_due_us(), None);
    let made = play(&mut studio, &[Freewheel], 60 * MINUTE, 60 * MINUTE + SECOND);
    assert_eq!(
        (made[0].number, made[0].scene.as_str(), made[0].muted),
        (0, "camera", false)
    );
}

#[test]
fn a_live_stopped_by_hand_stays_stopped_while_the_camera_sends() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    studio.stop();
    assert!(play(&mut studio, &[Freewheel], SECOND, 20 * MINUTE).is_empty());
    // A person can start again, camera or not.
    studio.start(20 * MINUTE);
    assert_eq!(
        play(&mut studio, &[], 20 * MINUTE, 20 * MINUTE + SECOND).len(),
        30
    );
    studio.stop();
    // Or the camera, once it has been away for long: the next morning.
    assert!(
        !play(
            &mut studio,
            &[Freewheel],
            600 * MINUTE,
            600 * MINUTE + SECOND
        )
        .is_empty()
    );
}

#[test]
fn after_a_crash_the_live_goes_on_at_once() {
    let mut before = studio();
    play(&mut before, &[Freewheel], 0, 10 * SECOND);
    before.choose(&id("camera-info")).unwrap();
    before.mute(true);
    let text = before.saved_state(10 * SECOND).to_text();
    let saved = SavedState::parse(&text).unwrap();
    // The machine rebooted: its clock starts again from almost nothing.
    let now = 3 * SECOND;
    let mut studio = Studio::resume(scenes(), Settings::default(), &saved, 90 * SECOND, now);
    let made = moments(&mut studio, now);
    assert_eq!(
        (made.len(), made[0].scene.as_str(), made[0].muted),
        (1, "back-soon", true)
    );
    assert_eq!(studio.live_us(now), 100 * SECOND);
    assert_eq!(
        last_scene(&play(&mut studio, &[Freewheel], now, now + 2 * SECOND)),
        "camera-info"
    );
}

#[test]
fn a_crash_does_not_make_the_absence_start_again() {
    let mut before = studio();
    play(&mut before, &[Freewheel], 0, SECOND);
    moments(&mut before, 10 * MINUTE);
    let saved = before.saved_state(10 * MINUTE);
    let resume = |down_us| Studio::resume(scenes(), Settings::default(), &saved, down_us, SECOND);
    let mut studio = resume(MINUTE);
    moments(&mut studio, 5 * MINUTE);
    assert_eq!(studio.on_air(), OnAir::Ready);
    assert_eq!(resume(6 * MINUTE).on_air(), OnAir::Ready);
}

#[test]
fn a_chosen_scene_that_no_longer_exists_becomes_private() {
    let mut saved = studio().saved_state(0);
    saved.chosen = id("gone");
    let studio = Studio::resume(scenes(), Settings::default(), &saved, 0, 0);
    assert_eq!(studio.chosen(), &id("private"));
}

#[test]
fn a_damaged_saved_state_is_refused() {
    let text = studio().saved_state(0).to_text();
    assert!(SavedState::parse(&text).is_ok());
    for length in 0..text.trim_end().len() {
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
    play(&mut studio, &[Freewheel], 0, SECOND);
    studio.choose(&id("private")).unwrap();
    // The scene called "private" becomes one with the camera; "hidden" takes its role.
    let changed = EVERY_FIELD
        .replace("\"id\": \"private\"", "\"id\": \"hidden\"")
        .replace("\"private\": \"private\"", "\"private\": \"hidden\"")
        .replace("\"id\": \"picture-in-picture\"", "\"id\": \"private\"");
    studio.replace_scenes(SceneCollection::parse(&changed).unwrap());
    let made = play(&mut studio, &[Freewheel], SECOND, 2 * SECOND);
    assert!(
        made.iter()
            .all(|moment| moment.scene == id("hidden") && moment.fade.is_none())
    );
}

#[test]
fn a_scene_on_air_that_is_gone_is_left_at_once() {
    let mut studio = studio();
    play(&mut studio, &[Freewheel], 0, SECOND);
    studio.choose(&id("camera-info")).unwrap();
    play(&mut studio, &[Freewheel], SECOND, 2 * SECOND);
    let changed = EVERY_FIELD.replace("camera-info", "renamed");
    studio.replace_scenes(SceneCollection::parse(&changed).unwrap());
    let made = play(&mut studio, &[Freewheel], 2 * SECOND, 3 * SECOND);
    assert!(
        made.iter()
            .all(|moment| moment.scene == id("private") && moment.fade.is_none())
    );
}
