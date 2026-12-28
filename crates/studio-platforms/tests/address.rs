//! Addresses and keys: what is taken, what is refused, what is never shown.

#![allow(clippy::unwrap_used)]

use studio_platforms::rtmp::{Address, InvalidAddress, StreamKey};

#[test]
fn addresses_are_read_and_written_back() {
    for (text, encrypted, host, port, application) in [
        (
            "rtmps://a.rtmps.youtube.com/live2",
            true,
            "a.rtmps.youtube.com",
            443,
            "live2",
        ),
        (
            "rtmp://live.twitch.tv/app",
            false,
            "live.twitch.tv",
            1935,
            "app",
        ),
        ("rtmps://host:8443/a/b?c=d", true, "host", 8443, "a/b?c=d"),
        ("rtmp://[::1]:1936/live", false, "::1", 1936, "live"),
        ("rtmp://[::1]/live", false, "::1", 1935, "live"),
    ] {
        let address: Address = text.parse().unwrap();
        let expected = Address {
            encrypted,
            host: host.to_owned(),
            port,
            application: application.to_owned(),
        };
        assert_eq!(address, expected);
        assert_eq!(address.to_string(), text);
    }
    let with_slash: Address = "rtmp://live.twitch.tv/app/".parse().unwrap();
    assert_eq!(with_slash.application, "app");
}

#[test]
fn what_cannot_be_an_address_is_refused() {
    for (text, why) in [
        ("https://a/b", InvalidAddress::Scheme),
        ("a/b", InvalidAddress::Scheme),
        ("rtmp://host", InvalidAddress::Application),
        ("rtmp://host/", InvalidAddress::Application),
        ("rtmp://host/a b", InvalidAddress::Application),
        ("rtmp:///app", InvalidAddress::Host),
        ("rtmp://user@host/app", InvalidAddress::Host),
        ("rtmp://[::1/app", InvalidAddress::Host),
        ("rtmp://[::1]x/app", InvalidAddress::Host),
        ("rtmp://host:0/app", InvalidAddress::Port),
        ("rtmp://host:70000/app", InvalidAddress::Port),
        ("rtmp://host:/app", InvalidAddress::Port),
    ] {
        assert_eq!(text.parse::<Address>(), Err(why), "{text}");
    }
}

#[test]
fn a_key_is_never_shown() {
    let key = StreamKey::new("abcd-1234?x=y").unwrap();
    assert!(!format!("{key:?}").contains("abcd"));
    for impossible in ["", "a b", "abcd\n", "clé"] {
        assert_eq!(StreamKey::new(impossible), None);
    }
}
