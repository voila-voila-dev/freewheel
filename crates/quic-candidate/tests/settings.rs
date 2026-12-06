//! Settings from the environment.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use quic_candidate::settings::{
    DEFAULT_KEEP_ALIVE, DEFAULT_PATH_IDLE_TIMEOUT, DEFAULT_SEND_BUFFER_BYTES, SenderKeys,
    TransportSettings, queue_bytes_at,
};

fn from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn defaults_without_variables() {
    let settings = TransportSettings::from_environment(from(&[])).unwrap();
    assert_eq!(settings.send_buffer_bytes, DEFAULT_SEND_BUFFER_BYTES);
    assert_eq!(settings.keep_alive, DEFAULT_KEEP_ALIVE);
    assert_eq!(settings.path_idle_timeout, DEFAULT_PATH_IDLE_TIMEOUT);
}

#[test]
fn send_buffer_is_half_a_second_of_the_ceiling() {
    let settings = TransportSettings::from_environment(from(&[
        ("FREEWHEEL_MAX_VIDEO_BPS", "6000000"),
        ("FREEWHEEL_AUDIO_BPS", "128000"),
    ]))
    .unwrap();
    assert_eq!(settings.send_buffer_bytes, 383_000);
    assert_eq!(queue_bytes_at(8_000), 500);
}

#[test]
fn explicit_values_win() {
    let settings = TransportSettings::from_environment(from(&[
        ("FREEWHEEL_MAX_VIDEO_BPS", "6000000"),
        ("QUIC_SEND_BUFFER_BYTES", "1000"),
        ("QUIC_KEEP_ALIVE_MS", "100"),
        ("QUIC_PATH_IDLE_TIMEOUT_MS", "2000"),
    ]))
    .unwrap();
    assert_eq!(settings.send_buffer_bytes, 1000);
    assert_eq!(settings.keep_alive, Duration::from_millis(100));
    assert_eq!(settings.path_idle_timeout, Duration::from_secs(2));
}

#[test]
fn a_bad_number_is_refused() {
    assert!(TransportSettings::from_environment(from(&[("QUIC_KEEP_ALIVE_MS", "soon")])).is_err());
}

#[test]
fn keys_are_required() {
    assert!(SenderKeys::from_environment(from(&[("QUIC_PRIVATE_KEY", "a")])).is_err());
    assert!(
        SenderKeys::from_environment(from(&[
            ("QUIC_PRIVATE_KEY", "a"),
            ("QUIC_SERVER_PUBLIC_KEY", "b")
        ]))
        .is_ok()
    );
}
