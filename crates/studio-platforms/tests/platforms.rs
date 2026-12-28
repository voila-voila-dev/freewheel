//! Real connections, on this machine, to platforms that fail in every way.

#![allow(clippy::unwrap_used)]

mod support;

use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use studio_platforms::rtmp::{Message, MessageKind};
use studio_platforms::{Destination, Platforms, Problem, SendingState};
use support::{Behaviour, KEY, Platform, moment, target, until};

/// Sends a stream in real time from a thread, until told to stop.
struct Stream {
    number: u64,
    platforms: Platforms,
    /// How long each picture and sound took to give.
    gives: Vec<Duration>,
}

impl Stream {
    fn to(places: &[std::net::SocketAddr]) -> Self {
        let mut platforms = Platforms::default();
        for place in places {
            platforms.add(Destination::start(target(*place)).unwrap());
        }
        Self {
            number: 0,
            platforms,
            gives: Vec::new(),
        }
    }

    /// The next picture, a little faster than in real life.
    fn next(&mut self, picture_bytes: usize) {
        moment(self.number, picture_bytes, |encoded| {
            let start = Instant::now();
            self.platforms.send(encoded);
            self.gives.push(start.elapsed());
        });
        self.number += 1;
        thread::sleep(Duration::from_millis(5));
    }

    /// Not a little each time, nor once for as long as a platform can keep us (5 s and more). A
    /// busy machine alone can hold a test for a tenth of a second.
    fn assert_never_waited(&mut self) {
        self.gives.sort_unstable();
        let usual = self.gives[self.gives.len() / 2];
        let slowest = self.gives[self.gives.len() - 1];
        assert!(usual < Duration::from_millis(1), "usually {usual:?}");
        assert!(slowest < Duration::from_secs(2), "once {slowest:?}");
    }

    fn state(&self, index: usize) -> SendingState {
        self.platforms.destinations()[index].status().state
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(30), "never: {what}");
            self.next(1000);
        }
    }
}

fn media(messages: &[Message]) -> Vec<&Message> {
    let wanted = [MessageKind::Picture, MessageKind::Sound];
    messages
        .iter()
        .filter(|one| wanted.contains(&one.kind))
        .collect()
}

/// A stream a player can read from its first byte.
fn assert_readable(messages: &[Message]) {
    let details = messages
        .iter()
        .position(|one| one.kind == MessageKind::Details);
    let first = messages
        .iter()
        .position(|one| one.kind == MessageKind::Sound);
    assert!(details.unwrap() < first.unwrap());
    let media = media(messages);
    // Both descriptions, then a keyframe, all at 0.
    assert_eq!(media[0].body[..2], [0xaf, 0]);
    assert_eq!(media[1].body[..2], [0x17, 0]);
    assert_eq!(media[2].body[..2], [0x17, 1]);
    assert!(media[..3].iter().all(|one| one.timestamp_ms == 0));
    assert!(media.is_sorted_by_key(|one| one.timestamp_ms));
}

#[test]
fn a_platform_gets_a_whole_stream_then_its_end() {
    let platform = Platform::start("127.0.0.1:0", Behaviour::Takes);
    let mut stream = Stream::to(&[platform.place]);
    stream.until("accepted", |stream| {
        stream.state(0) == SendingState::Accepted
    });
    let from = stream.number;
    for _ in 0..90 {
        stream.next(20_000);
    }
    let status = stream.platforms.destinations()[0].status();
    assert_eq!((status.lost_pictures, status.interruptions), (0, 0));
    stream.platforms.end();
    until("the end", || {
        let messages = platform.messages(0);
        messages.last().is_some_and(|last| {
            last.kind == MessageKind::Command
                && last
                    .body
                    .windows(12)
                    .any(|window| window == b"deleteStream")
        })
    });
    let messages = platform.messages(0);
    assert_readable(&messages);
    // Nothing is missing from the first keyframe on.
    let first = from.next_multiple_of(30);
    let pictures = media(&messages)
        .iter()
        .filter(|one| one.body[..2] != [0x17, 0])
        .count();
    let expected = 2 * usize::try_from(from + 90 - first).unwrap();
    assert!(pictures >= expected, "{pictures} of {expected}");
    platform.stop();
}

#[test]
fn a_platform_that_goes_down_comes_back_alone_and_the_other_sees_nothing() {
    let steady = Platform::start("127.0.0.1:0", Behaviour::Takes);
    let failing = Platform::start("127.0.0.1:0", Behaviour::Takes);
    let place = failing.place;
    let mut stream = Stream::to(&[steady.place, place]);
    stream.until("both accepted", |stream| {
        (0..2).all(|index| stream.state(index) == SendingState::Accepted)
    });
    failing.stop();
    stream.until("seen down", |stream| {
        matches!(stream.state(1), SendingState::Waiting(_))
    });
    for _ in 0..200 {
        stream.next(1000);
    }
    assert_ne!(stream.state(1), SendingState::Accepted);
    let back = Platform::start(&place.to_string(), Behaviour::Takes);
    stream.until("accepted again", |stream| {
        stream.state(1) == SendingState::Accepted && media(&back.messages(0)).len() > 20
    });
    assert_readable(&back.messages(0));
    let status = |index: usize| stream.platforms.destinations()[index].status();
    assert_eq!(status(1).interruptions, 1);
    assert_eq!((status(0).interruptions, status(0).lost_pictures), (0, 0));
    assert_eq!(steady.got.lock().unwrap().len(), 1, "one connection only");
    stream.assert_never_waited();
    stream.platforms.end();
    steady.stop();
    back.stop();
}

#[test]
fn a_platform_that_takes_nothing_is_left_then_tried_again() {
    let steady = Platform::start("127.0.0.1:0", Behaviour::Takes);
    let stuck = Platform::start("127.0.0.1:0", Behaviour::StopsReading);
    let mut stream = Stream::to(&[steady.place, stuck.place]);
    stream.until("both accepted", |stream| {
        (0..2).all(|index| stream.state(index) == SendingState::Accepted)
    });
    let start = Instant::now();
    while stream.state(1) == SendingState::Accepted {
        assert!(start.elapsed() < Duration::from_secs(40), "never left");
        stream.next(100_000);
    }
    assert_eq!(stream.state(1), SendingState::Waiting(Problem::Silent));
    let status = |index: usize| stream.platforms.destinations()[index].status();
    assert!(status(1).lost_pictures > 0);
    assert_eq!((status(0).lost_pictures, status(0).interruptions), (0, 0));
    stream.assert_never_waited();
    stream.until("tried again", |_| stuck.got.lock().unwrap().len() > 1);
    stream.platforms.end();
    steady.stop();
    stuck.stop();
}

#[test]
fn a_refusal_says_why_without_the_key() {
    let platform = Platform::start("127.0.0.1:0", Behaviour::Refuses);
    let destination = Destination::start(target(platform.place)).unwrap();
    until("refused", || {
        matches!(destination.status().state, SendingState::Waiting(_))
    });
    let SendingState::Waiting(problem) = destination.status().state else {
        unreachable!("it waits a second at least");
    };
    let said = problem.to_string();
    assert!(said.contains("BadName") && !said.contains(KEY), "{said}");
    assert_eq!(destination.status().interruptions, 0);
    destination.end();
    platform.stop();
}

#[test]
fn a_platform_that_is_not_there_does_not_hold_the_end() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = listener.local_addr().unwrap();
    drop(listener);
    let destination = Destination::start(target(place)).unwrap();
    until("waiting", || {
        matches!(
            destination.status().state,
            SendingState::Waiting(Problem::Unreachable(_))
        )
    });
    let start = Instant::now();
    destination.end();
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn an_encrypted_address_never_falls_back_to_clear() {
    let platform = Platform::start("127.0.0.1:0", Behaviour::Takes);
    let mut target = target(platform.place);
    target.address.encrypted = true;
    let destination = Destination::start(target).unwrap();
    // This platform waits for a clear hello and gets a TLS one: nothing is ever accepted.
    thread::sleep(Duration::from_millis(500));
    assert_ne!(destination.status().state, SendingState::Accepted);
    let said: Vec<u8> = platform
        .messages(0)
        .into_iter()
        .flat_map(|one| one.body)
        .collect();
    assert!(said.is_empty());
    destination.end();
    platform.stop();
}
