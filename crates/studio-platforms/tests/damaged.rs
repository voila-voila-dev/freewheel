//! Whatever comes from the network, nothing panics and memory stays small.

#![allow(clippy::unwrap_used)]

mod support;

use studio_platforms::flv::{nal_units, picture_config};
use studio_platforms::rtmp::{AmfReader, ChunkReader, Publisher, StreamKey};
use support::{Behaviour, KEY, Random, Server};

const SEEDS: u64 = 3000;

fn damage(random: &mut Random, bytes: &mut Vec<u8>) {
    for _ in 0..=random.below(8) {
        let at = random.below(bytes.len());
        match random.below(4) {
            0 => bytes.truncate(at),
            1 => {
                let length = random.below(20);
                let extra = random.bytes(length);
                bytes.splice(at..at, extra);
            }
            _ => {
                if let Some(byte) = bytes.get_mut(at) {
                    *byte ^= 1 << random.below(8);
                }
            }
        }
    }
}

#[test]
fn a_server_that_says_anything() {
    for seed in 0..SEEDS {
        let mut random = Random(seed);
        let address = "rtmp://platform.example/live".parse().unwrap();
        let mut publisher = Publisher::new(address, StreamKey::new(KEY).unwrap());
        let mut server = Server::default();
        // Right until some point, then damaged.
        let right = random.below(5);
        for step in 0..12 {
            let said = publisher.outgoing().to_vec();
            publisher.sent(said.len());
            // The server stays in step with what we say, never damaged.
            let mut answer = server.receive(&said, Behaviour::Takes);
            if step >= right {
                server.was_damaged = true;
                damage(&mut random, &mut answer);
            }
            if publisher.receive(&answer).is_err() {
                break;
            }
            assert!(publisher.outgoing().len() < 100_000, "seed {seed}");
        }
    }
}

#[test]
fn bytes_without_meaning() {
    for seed in 0..SEEDS {
        let mut random = Random(seed);
        let length = random.below(2000);
        let bytes = random.bytes(length);
        assert!(AmfReader::new(&bytes).count() <= bytes.len());
        let units: usize = nal_units(&bytes).map(<[u8]>::len).sum();
        assert!(units <= bytes.len());
        let _ = picture_config(&bytes);
        let mut reader = ChunkReader::new(1000);
        for piece in bytes.chunks(50) {
            reader.receive(piece);
            while let Ok(Some(message)) = reader.next_message() {
                assert!(message.body.len() <= 1000);
            }
        }
    }
}

#[test]
fn objects_inside_objects_without_end() {
    // An object whose field "a" is an object whose field "a"...
    let deep = [3, 0, 1, b'a'].repeat(100_000);
    assert_eq!(AmfReader::new(&deep).count(), 0);
}
