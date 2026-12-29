//! What waits for a platform: never long, and always something it can decode.

#![allow(clippy::unwrap_used)]

mod support;

use std::sync::Arc;

use studio_platforms::flv::{Packet, PacketKind, PacketMaker};
use studio_platforms::{PacketQueue, retry_after};
use support::{Random, moment};

const LONGEST_US: u64 = 2_000_000;

fn packets(moments: core::ops::Range<u64>) -> Vec<Arc<Packet>> {
    let mut maker = PacketMaker::default();
    let mut packets = Vec::new();
    for number in moments {
        moment(number, 10, |encoded| {
            packets.push(Arc::new(maker.make(encoded)));
        });
    }
    packets
}

#[test]
fn a_stream_begins_with_a_keyframe() {
    let mut queue = PacketQueue::new(LONGEST_US);
    for packet in packets(0..40) {
        queue.push(&packet);
    }
    assert!(!queue.has_some(), "closed");
    queue.open();
    for packet in packets(40..70) {
        queue.push(&packet);
    }
    let first = queue.pop().unwrap();
    assert!(matches!(first.kind, PacketKind::Keyframe(_)));
    assert_eq!(first.decoded_at_us, 2_000_000);
    assert_eq!(queue.lost_pictures(), 0);
    queue.close();
    assert!(!queue.has_some());
}

#[test]
fn too_slow_it_gives_up_pictures_and_keeps_the_sound() {
    let mut queue = PacketQueue::new(LONGEST_US);
    queue.open();
    // 2 s fit; the 62nd picture is too much, and those after wait for the keyframe at 90.
    for packet in packets(0..89) {
        queue.push(&packet);
    }
    let waiting: Vec<_> = core::iter::from_fn(|| queue.pop()).collect();
    assert!(
        waiting
            .iter()
            .all(|packet| packet.kind == PacketKind::Sound)
    );
    assert!(waiting.len() > 50, "{}", waiting.len());
    assert_eq!(queue.lost_pictures(), 89);
    for packet in packets(89..92) {
        queue.push(&packet);
    }
    queue.pop().unwrap();
    assert!(matches!(queue.pop().unwrap().kind, PacketKind::Keyframe(_)));
}

#[test]
fn whatever_the_speed_it_stays_short_and_decodable() {
    for seed in 0..50 {
        let mut random = Random(seed);
        let mut queue = PacketQueue::new(LONGEST_US);
        queue.open();
        let (mut taken, mut pictures) = (Vec::new(), 0);
        for packet in packets(0..900) {
            pictures += u64::from(packet.kind != PacketKind::Sound);
            queue.push(&packet);
            // Sometimes fast, sometimes not at all.
            if random.below(300) < usize::try_from(seed).unwrap() * 6 {
                for _ in 0..random.below(4) {
                    taken.extend(queue.pop());
                }
            }
            let oldest = taken
                .last()
                .map_or(0, |last: &Arc<Packet>| last.decoded_at_us);
            assert!(oldest <= packet.decoded_at_us);
        }
        let mut last = 0;
        let waiting: Vec<_> = core::iter::from_fn(|| queue.pop()).collect();
        if let (Some(first), Some(end)) = (waiting.first(), waiting.last()) {
            assert!(end.decoded_at_us - first.decoded_at_us <= LONGEST_US);
        }
        taken.extend(waiting);
        // Each picture needs the one just before it, unless it is a keyframe.
        let mut kept = 0;
        for packet in taken
            .iter()
            .filter(|packet| packet.kind != PacketKind::Sound)
        {
            kept += 1;
            if packet.kind == PacketKind::Picture {
                assert!(packet.decoded_at_us - last <= 33_334, "seed {seed}");
            }
            last = packet.decoded_at_us;
        }
        assert_eq!(kept + queue.lost_pictures(), pictures, "seed {seed}");
    }
}

#[test]
fn it_tries_again_soon_then_less_often() {
    let waits: Vec<_> = (1..7)
        .map(|failures| retry_after(failures).as_secs())
        .collect();
    assert_eq!(waits, [1, 2, 4, 8, 10, 10]);
    assert_eq!(retry_after(u32::MAX).as_secs(), 10);
}
