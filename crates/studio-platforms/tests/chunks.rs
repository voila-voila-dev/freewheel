//! Messages cut into chunks and put back.

#![allow(clippy::unwrap_used)]

mod support;

use studio_platforms::rtmp::{ChunkReader, ChunkWriter, Malformed, Message, MessageKind};
use support::Random;

const KINDS: [MessageKind; 4] = [
    MessageKind::Sound,
    MessageKind::Picture,
    MessageKind::Command,
    MessageKind::Details,
];

#[test]
fn any_message_comes_back_whatever_the_pieces() {
    for seed in 0..200 {
        let mut random = Random(seed);
        let mut writer = ChunkWriter::default();
        let mut bytes = Vec::new();
        let mut sent = Vec::new();
        for _ in 0..20 {
            if random.below(5) == 0 {
                let size = u32::try_from(1 + random.below(5000)).unwrap();
                writer.change_chunk_size(size, &mut bytes);
            }
            // Around the times that need the longer form, and around the end of 32 bits.
            let base = [0, 0x00ff_fff0, 0x0100_0000, u32::MAX - 20][random.below(4)];
            let length = random.below(9000);
            let message = Message {
                kind: KINDS[random.below(KINDS.len())],
                timestamp_ms: base + u32::try_from(random.below(20)).unwrap(),
                stream: 1,
                body: random.bytes(length),
            };
            let Message {
                kind,
                timestamp_ms,
                stream,
                body,
            } = &message;
            writer.write(*kind, *timestamp_ms, *stream, body, &mut bytes);
            sent.push(message);
        }
        let mut reader = ChunkReader::new(10_000);
        let mut got = Vec::new();
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            let (piece, after) = rest.split_at((1 + random.below(3000)).min(rest.len()));
            rest = after;
            reader.receive(piece);
            while let Some(message) = reader.next_message().unwrap() {
                got.push(message);
            }
        }
        got.retain(|message| message.kind != MessageKind::ChunkSize);
        assert!(got == sent, "seed {seed}");
    }
}

fn read(bytes: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut reader = ChunkReader::new(1000);
    reader.receive(bytes);
    let mut messages = Vec::new();
    while let Some(message) = reader.next_message().unwrap() {
        assert_eq!((message.kind, message.stream), (MessageKind::Sound, 1));
        messages.push((message.timestamp_ms, message.body));
    }
    messages
}

#[test]
fn the_shorter_headers_servers_use_are_understood() {
    let bytes = [
        &[0x04, 0, 0, 100, 0, 0, 2, 8, 1, 0, 0, 0, 1, 2][..], // whole
        &[0x44, 0, 0, 20, 0, 0, 1, 8, 3],                     // same stream, 20 ms later
        &[0x84, 0, 0, 30, 4],                                 // same length too
        &[0xc4, 5],                                           // same step too
    ]
    .concat();
    let expected = [
        (100, vec![1, 2]),
        (120, vec![3]),
        (150, vec![4]),
        (180, vec![5]),
    ];
    assert_eq!(read(&bytes), expected);
    // Chunk streams numbered on two and three bytes.
    assert_eq!(
        read(&[0, 9, 0, 0, 1, 0, 0, 1, 8, 1, 0, 0, 0, 6]),
        [(1, vec![6])]
    );
    assert_eq!(
        read(&[1, 9, 1, 0, 0, 1, 0, 0, 1, 8, 1, 0, 0, 0, 6]),
        [(1, vec![6])]
    );
}

#[test]
fn what_would_exhaust_us_is_refused() {
    let too_long = [0x04, 0, 0, 0, 0, 4, 0, 8, 1, 0, 0, 0];
    let nothing_before = [0xc4, 0];
    let no_chunks = [0x02, 0, 0, 0, 0, 0, 4, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    for bytes in [&too_long[..], &nothing_before, &no_chunks] {
        let mut reader = ChunkReader::new(1000);
        reader.receive(bytes);
        assert_eq!(reader.next_message(), Err(Malformed), "{bytes:?}");
    }
    let mut reader = ChunkReader::new(1000);
    for id in 2..60 {
        reader.receive(&[id, 0, 0, 0, 0, 0, 1, 8, 1, 0, 0, 0, 0]);
    }
    let refused = (0..60).any(|_| reader.next_message().is_err());
    assert!(refused, "as many chunk streams as they want");
}
