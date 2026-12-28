//! JSON is read strictly, written so that it reads back the same, and never brings the studio down.

#![allow(clippy::unwrap_used)]

mod support;

use studio::json::{Json, MAX_DEPTH, parse};
use support::{EVERY_FIELD, Random};

#[test]
fn reads_every_kind_of_value() {
    let value = parse(r#" { "a" : [ null , true , false , -1.5e2 , "x\n\u00e9\ud83d\udeb2/" ] } "#);
    let expected = Json::object([(
        "a",
        Json::Array(vec![
            Json::Null,
            Json::Boolean(true),
            Json::Boolean(false),
            Json::Number(-150.0),
            Json::text("x\né🚲/"),
        ]),
    )]);
    assert_eq!(value, Ok(expected));
}

#[test]
fn refuses_what_is_not_json() {
    for text in [
        "",
        " ",
        "{",
        "[",
        "[1,]",
        "{\"a\":1,}",
        "{a:1}",
        "{\"a\" 1}",
        "01",
        "-",
        "1.",
        "1e",
        "+1",
        ".5",
        "NaN",
        "1e999",
        "tru",
        "\"",
        "\"\\",
        "\"\\x\"",
        "\"\\u12\"",
        "\"\\ud83d\"",
        "\"\\udeb2\"",
        "\"\\ud83d\\u0041\"",
        "\"\n\"",
        "1 2",
        "{\"a\":1,\"a\":2}",
        "'a'",
        "[1}",
    ] {
        assert!(parse(text).is_err(), "{text:?} was read");
    }
}

#[test]
fn refuses_too_many_levels() {
    let nested = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
    assert!(parse(&nested(MAX_DEPTH + 1)).is_ok());
    assert!(parse(&nested(MAX_DEPTH + 2)).is_err());
    assert!(parse(&"[".repeat(1_000_000)).is_err());
}

#[test]
fn damaged_text_never_panics_and_what_reads_reads_back_the_same() {
    let mut random = Random(5);
    let tries = if cfg!(debug_assertions) {
        20_000
    } else {
        500_000
    };
    let pieces = [
        "{", "}", "[", "]", ",", ":", "\"", "\\", "\\u", "d83d", "0", "-", "e", ".", "null", "é",
        "🚲", " ",
    ];
    let start = EVERY_FIELD.find("\"camera-info\"").unwrap();
    let sample: Vec<char> = EVERY_FIELD[start..].chars().take(400).collect();
    let mut read = 0;
    for _ in 0..tries {
        let mut text: Vec<char> = "{\"x\":[{\"id\":".chars().chain(sample.clone()).collect();
        // Some cuts close well, most do not.
        text.truncate(usize::try_from(random.below(412)).unwrap());
        for _ in 0..random.below(4) {
            let at = usize::try_from(random.below(text.len() as u64 + 1)).unwrap();
            let piece = pieces[usize::try_from(random.below(pieces.len() as u64)).unwrap()];
            text.splice(at..at, piece.chars());
        }
        let text: String = text.into_iter().collect();
        for candidate in [text.clone(), format!("[\"{text}\"]")] {
            if let Ok(value) = parse(&candidate) {
                read += 1;
                assert_eq!(parse(&value.to_string()), Ok(value), "{candidate}");
            }
        }
    }
    assert!(read > 0);
}
