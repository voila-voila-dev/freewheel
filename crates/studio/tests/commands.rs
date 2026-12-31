//! What a page or a program can ask, as `packages/domain` writes it, and what is refused.

#![allow(clippy::unwrap_used)]

mod support;

use studio::json::{elements, parse};
use studio::programme::{Command, OnAir, Refusal, Studio};
use studio::show::Value;
use support::{MATCH, SECOND, id, play, studio_of, text};

/// Every command, for the show of the match, that TypeScript's tests read too.
const COMMANDS: &str = include_str!("../../../packages/domain/fixtures/studio-commands.json");

fn read(studio: &Studio, command: &str) -> Result<Command, String> {
    let json = parse(command).unwrap();
    Command::read(json, studio.show()).map_err(|error| error.to_string())
}

fn ask(studio: &mut Studio, command: &str) -> Result<(), Refusal> {
    let command = read(studio, command).unwrap();
    studio.obey(command, SECOND)
}

#[test]
fn every_command_is_obeyed() {
    let mut studio = studio_of(MATCH);
    let commands = elements(parse(COMMANDS).unwrap(), "").unwrap();
    assert_eq!(commands.len(), 11);
    for (_, command) in commands {
        let command = Command::read(command, studio.show()).unwrap();
        studio.obey(command, 0).unwrap();
    }
}

#[test]
fn a_command_does_what_it_says() {
    let mut studio = studio_of(MATCH);
    ask(&mut studio, r#"{"do":"start"}"#).unwrap();
    assert_eq!(studio.on_air(), OnAir::Live);
    ask(
        &mut studio,
        r#"{"do":"choose","output":"stream","scene":"close"}"#,
    )
    .unwrap();
    assert_eq!(studio.chosen(&id("stream")), Some(&id("close")));
    ask(&mut studio, r#"{"do":"hide","output":null,"private":true}"#).unwrap();
    assert!(studio.is_private(&id("stream")) && studio.is_private(&id("giant-screen")));
    ask(
        &mut studio,
        r#"{"do":"lock","output":"stream","locked":true}"#,
    )
    .unwrap();
    assert!(studio.is_locked(&id("stream")));
    ask(&mut studio, r#"{"do":"set","value":"minute","to":12}"#).unwrap();
    assert_eq!(studio.value(&id("minute")), Some(&Value::Number(12.0)));
    ask(
        &mut studio,
        r#"{"do":"event","event":"goal","said":{"player":"10"}}"#,
    )
    .unwrap();
    assert_eq!(studio.value(&id("home-score")), Some(&Value::Number(1.0)));
    ask(&mut studio, r#"{"do":"stop"}"#).unwrap();
    assert_eq!(studio.on_air(), OnAir::Stopped);
}

#[test]
fn what_is_not_a_command_is_refused_with_its_place() {
    let studio = studio_of(MATCH);
    for (command, place) in [
        ("[]", "object"),
        ("{}", "do"),
        (r#"{"do":"dance"}"#, "do"),
        (r#"{"do":"start","now":true}"#, "now"),
        (r#"{"do":"choose","output":"stream"}"#, "scene"),
        (
            r#"{"do":"choose","output":"stream","scene":"../x"}"#,
            "scene",
        ),
        (r#"{"do":"hide","private":true}"#, "output"),
        (r#"{"do":"mute","output":null,"muted":"yes"}"#, "muted"),
        (r#"{"do":"set","value":"minute","to":"twelve"}"#, "to"),
        (r#"{"do":"set","value":"player-photo","to":"../key"}"#, "to"),
        (
            r#"{"do":"event","event":"goal","said":{"player":10}}"#,
            "said.player",
        ),
    ] {
        let refused = read(&studio, command).unwrap_err();
        assert!(refused.contains(place), "{command}: {refused}");
    }
}

#[test]
fn what_the_show_does_not_have_is_refused_by_its_name() {
    let mut studio = studio_of(MATCH);
    for (command, refusal) in [
        (
            r#"{"do":"choose","output":"stream","scene":"moon"}"#,
            Refusal::UnknownScene(id("moon")),
        ),
        (
            r#"{"do":"lock","output":"moon","locked":true}"#,
            Refusal::UnknownOutput(id("moon")),
        ),
        (
            r#"{"do":"set","value":"moon","to":null}"#,
            Refusal::UnknownValue(id("moon")),
        ),
        (
            r#"{"do":"event","event":"goal","said":{}}"#,
            Refusal::MissingDetail(id("player")),
        ),
    ] {
        assert_eq!(ask(&mut studio, command), Err(refusal));
    }
}

#[test]
fn a_camera_is_said_to_be_there_live_or_not() {
    let mut studio = studio_of(MATCH);
    play(&mut studio, &["close"], 0, SECOND);
    assert_ne!(studio.on_air(), OnAir::Live);
    let there = |studio: &Studio, now_us| -> Vec<bool> {
        let cameras = studio.cameras_there(now_us);
        cameras.map(|through| through.is_some()).collect()
    };
    assert_eq!(there(&studio, SECOND), [false, true, false]);
    assert_eq!(there(&studio, 3 * SECOND), [false, false, false]);
    assert!(studio.set_value(&id("player"), text("7")).is_ok());
}
