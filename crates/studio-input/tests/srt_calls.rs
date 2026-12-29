//! Who is let in, and what is heard of them, on a simulated network.

#![allow(clippy::unwrap_used)]

mod support;

use std::time::Duration;

use studio_input::srt::SILENT_CALLER;
use support::{LATENCY, Random, TestCaller, Told, World, payload};

const SECRET: Option<&str> = Some("a long secret");
const SECOND: Duration = Duration::from_secs(1);

/// `caller` sends datagrams `numbers`, one every 2 ms (5 Mbit/s).
fn stream(world: &mut World, caller: &mut TestCaller, numbers: core::ops::Range<u32>) {
    for number in numbers {
        caller.send(world.now, &payload(number));
        world.pass(Duration::from_millis(2), &mut [caller]);
    }
}

fn payloads(numbers: core::ops::Range<u32>) -> Vec<Vec<u8>> {
    numbers.map(payload).collect()
}

#[test]
fn everything_comes_whole_and_in_order_over_a_bad_network() {
    for (port, passphrase, loss_percent) in [
        (4000, None, 0),
        (4001, SECRET, 0),
        (4002, SECRET, 10),
        (4003, SECRET, 30),
    ] {
        let mut world = World::new(passphrase);
        let mut caller = TestCaller::new(port, passphrase, loss_percent);
        caller.call(world.now);
        world.pass(3 * SECOND, &mut [&mut caller]);
        assert!(caller.is_in(), "{loss_percent} %");
        stream(&mut world, &mut caller, 0..3000);
        world.pass(2 * SECOND, &mut [&mut caller]);
        assert_eq!(world.events(), [Told::Arrived], "{loss_percent} %");
        assert!(world.bytes() == payloads(0..3000), "{loss_percent} %");
    }
}

#[test]
fn only_who_knows_the_passphrase_comes_in() {
    for (port, wanted, given) in [
        (4010, SECRET, Some("another secret")),
        (4011, SECRET, None),
        (4012, None, SECRET),
    ] {
        let mut world = World::new(wanted);
        let mut caller = TestCaller::new(port, given, 0);
        caller.call(world.now);
        world.pass(3 * SECOND, &mut [&mut caller]);
        assert!(!caller.is_in());
        assert_eq!(world.heard.told, [], "{given:?} for {wanted:?}");
    }
}

#[test]
fn a_caller_whose_answers_were_lost_comes_in_all_the_same() {
    let mut world = World::new(SECRET);
    let mut caller = TestCaller::new(4020, SECRET, 0);
    caller.call(world.now);
    while world.events().is_empty() {
        world.step(&mut [&mut caller]);
    }
    // It is in, but the answer that says so is still on its way: it never arrives.
    caller.deaf = true;
    world.pass(Duration::from_millis(50), &mut [&mut caller]);
    caller.deaf = false;
    assert!(!caller.is_in());
    world.pass(SECOND, &mut [&mut caller]);
    assert!(caller.is_in());
    stream(&mut world, &mut caller, 0..100);
    world.pass(SECOND, &mut [&mut caller]);
    assert_eq!(world.events(), [Told::Arrived]);
    assert_eq!(world.bytes(), payloads(0..100));
}

#[test]
fn nobody_takes_the_place_of_a_caller_that_is_there() {
    let mut world = World::new(SECRET);
    let mut first = TestCaller::new(4030, SECRET, 0);
    let mut second = TestCaller::new(4031, SECRET, 0);
    first.call(world.now);
    world.pass(SECOND, &mut [&mut first]);
    second.call(world.now);
    // It sends nothing, but it is there.
    world.pass(5 * SECOND, &mut [&mut first, &mut second]);
    assert!(!second.is_in());
    assert_eq!(world.events(), [Told::Arrived]);
}

#[test]
fn a_box_that_restarts_is_heard_again() {
    let mut world = World::new(SECRET);
    let mut before = TestCaller::new(4040, SECRET, 0);
    before.call(world.now);
    world.pass(SECOND, &mut [&mut before]);
    stream(&mut world, &mut before, 0..100);
    before.cut = true;
    let mut after = TestCaller::new(4041, SECRET, 0);
    after.call(world.now);
    let latest = world.now + SILENT_CALLER + SECOND;
    while !after.is_in() {
        world.step(&mut [&mut before, &mut after]);
        assert!(world.now < latest);
    }
    stream(&mut world, &mut after, 100..200);
    world.pass(SECOND, &mut [&mut after]);
    assert_eq!(world.events(), [Told::Arrived, Told::Left, Told::Arrived]);
    assert_eq!(world.bytes(), payloads(0..200));
}

#[test]
fn what_was_sent_before_hanging_up_is_given() {
    let mut world = World::new(SECRET);
    let mut caller = TestCaller::new(4050, SECRET, 0);
    caller.call(world.now);
    world.pass(SECOND, &mut [&mut caller]);
    stream(&mut world, &mut caller, 0..300);
    caller.hang_up(world.now);
    caller.cut = true;
    world.pass(LATENCY + SECOND, &mut [&mut caller]);
    assert_eq!(world.events(), [Told::Arrived, Told::Left]);
    assert_eq!(world.heard.told.last(), Some(&Told::Left));
    assert_eq!(world.bytes(), payloads(0..300));
}

#[test]
fn a_hole_is_told_where_it_is() {
    let mut world = World::new(SECRET);
    let mut caller = TestCaller::new(4060, SECRET, 0);
    caller.call(world.now);
    world.pass(SECOND, &mut [&mut caller]);
    stream(&mut world, &mut caller, 0..200);
    // A tunnel, longer than what is held.
    caller.cut = true;
    stream(&mut world, &mut caller, 200..700);
    caller.cut = false;
    stream(&mut world, &mut caller, 700..1000);
    world.pass(SECOND, &mut [&mut caller]);

    let lost_at = world.heard.told.iter().position(|told| *told == Told::Lost);
    let lost_at = lost_at.unwrap();
    let next = &world.heard.told[lost_at..];
    let next = next.iter().find(|told| **told != Told::Lost).unwrap();
    // Arrived comes first: the 200 datagrams before the tunnel are all there.
    assert_eq!(lost_at, 201);
    let number = |told: &Told| match told {
        Told::Bytes(bytes) => u32::from_be_bytes(bytes[..4].try_into().unwrap()),
        _ => u32::MAX,
    };
    let next = number(next);
    assert!((201..=700).contains(&next), "{next}");
    assert_eq!(world.bytes().last(), Some(&payload(999)));
}

#[test]
fn a_caller_that_vanished_is_said_to_have_left() {
    let mut world = World::new(SECRET);
    let mut caller = TestCaller::new(4070, SECRET, 0);
    caller.call(world.now);
    world.pass(SECOND, &mut [&mut caller]);
    caller.cut = true;
    world.pass(10 * SECOND, &mut [&mut caller]);
    assert_eq!(world.events(), [Told::Arrived, Told::Left]);
}

#[test]
fn garbage_lets_nobody_in_and_disturbs_nobody() {
    let mut world = World::new(SECRET);
    let mut caller = TestCaller::new(4080, SECRET, 0);
    let mut random = Random(1);
    // Real datagrams of a stranger, to damage.
    let mut stranger_world = World::new(SECRET);
    let mut stranger = TestCaller::new(4081, SECRET, 0);
    let mut samples = Vec::new();
    stranger.call(stranger_world.now);
    for number in 0..400 {
        stranger_world.step(&mut [&mut stranger]);
        samples.extend(stranger.on_the_way());
        if stranger.is_in() {
            stranger.send(stranger_world.now, &payload(number));
        }
    }
    assert!(samples.len() > 300);

    caller.call(world.now);
    world.pass(SECOND, &mut [&mut caller]);
    for number in 0..2000 {
        caller.send(world.now, &payload(number));
        for _ in 0..5 {
            let mut datagram = samples[random.below(samples.len())].clone();
            match random.below(3) {
                0 => datagram.truncate(random.below(datagram.len())),
                1 => {
                    let length = 1 + random.below(100);
                    datagram = random.bytes(length);
                }
                _ => {
                    for _ in 0..=random.below(4) {
                        let at = random.below(datagram.len().min(80));
                        datagram[at] = random.next().to_le_bytes()[0];
                    }
                }
            }
            world.receive(stranger.address, &datagram);
        }
        world.pass(Duration::from_millis(2), &mut [&mut caller]);
    }
    world.pass(SECOND, &mut [&mut caller]);
    assert_eq!(world.events(), [Told::Arrived]);
    assert!(world.bytes() == payloads(0..2000));

    // And from the caller's own address: anything may be heard, but nothing breaks.
    for _ in 0..20_000 {
        let mut datagram = samples[random.below(samples.len())].clone();
        for _ in 0..=random.below(6) {
            let at = random.below(datagram.len().min(80));
            datagram[at] = random.next().to_le_bytes()[0];
        }
        world.receive(caller.address, &datagram);
        world.pass(Duration::from_millis(1), &mut []);
    }
    // The listener still listens.
    world.pass(20 * SECOND, &mut []);
    let mut next = TestCaller::new(4082, SECRET, 0);
    next.call(world.now);
    world.pass(3 * SECOND, &mut [&mut next]);
    assert!(next.is_in());
}
