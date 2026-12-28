//! The background class's payload on the wire: its exact layout, round trips, and every
//! payload it refuses (`freewheel.md`, "Background payload").

mod support;

use bonding_protocol::freewheel::*;
use support::Random;
use support::freewheel::{encode, encode_background};

const NUMBER: RecordingNumber = 0x0A0B;
const ID: RecordingId = RecordingId::from_bytes([
    0xF0, 0xF1, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD, 0xFE, 0xFF,
]);
const RUN_ID: u64 = 0x1112_1314_1516_1718;

#[test]
fn chunk_layout_is_kind_number_offset_then_bytes() {
    let chunk = BackgroundPayload::Chunk(RecordingChunk {
        number: NUMBER,
        offset: 0x0102_0304_0506_0708,
        bytes: &[0xAA, 0xBB, 0xCC],
    });
    assert_eq!(
        encode_background(&chunk),
        [0x01, 0x0A, 0x0B, 1, 2, 3, 4, 5, 6, 7, 8, 0xAA, 0xBB, 0xCC]
    );
}

#[test]
fn padding_layout_is_kind_then_zeros() {
    assert_eq!(
        encode_background(&BackgroundPayload::Padding { zeros: 3 }),
        [0, 0, 0, 0]
    );
    assert_eq!(
        encode_background(&BackgroundPayload::Padding { zeros: 0 }),
        [0]
    );
}

#[test]
fn step_5s_padding_is_padding() {
    // Capacity probing has padded with full datagrams of zeros since step 5.
    assert_eq!(
        BackgroundPayload::decode(&[0; MAX_DATA_PAYLOAD_LEN]),
        Ok(BackgroundPayload::Padding {
            zeros: MAX_DATA_PAYLOAD_LEN - 1
        })
    );
}

#[test]
fn a_full_chunk_fills_a_data_packet() {
    let bytes = [0x5A; MAX_RECORDING_CHUNK_LEN];
    let payload = encode_background(&BackgroundPayload::Chunk(RecordingChunk {
        number: NUMBER,
        offset: u64::MAX - 1,
        bytes: &bytes,
    }));
    assert_eq!(payload.len(), MAX_DATA_PAYLOAD_LEN);
    let packet = encode(&Packet::Data(Data {
        header: Header::default(),
        class: TrafficClass::Background,
        sequence: 1,
        sent_at_us: 2,
        payload: &payload,
    }));
    assert_eq!(packet.len(), MAX_DATAGRAM_LEN);
    let Ok(Packet::Data(data)) = Packet::decode(&packet) else {
        unreachable!("a data packet")
    };
    assert_eq!(
        BackgroundPayload::decode(data.payload),
        Ok(BackgroundPayload::Chunk(RecordingChunk {
            number: NUMBER,
            offset: u64::MAX - 1,
            bytes: &bytes
        }))
    );
}

#[test]
fn random_payloads_round_trip() {
    let mut random = Random::new(61);
    let mut bytes = vec![0u8; MAX_RECORDING_CHUNK_LEN];
    for _ in 0..10_000 {
        let len = 1 + random.below(MAX_RECORDING_CHUNK_LEN);
        random.fill(&mut bytes[..len]);
        let payload = if random.below(4) == 0 {
            BackgroundPayload::Padding {
                zeros: random.below(MAX_DATA_PAYLOAD_LEN),
            }
        } else {
            BackgroundPayload::Chunk(RecordingChunk {
                number: NUMBER,
                offset: random.next_u64(),
                bytes: &bytes[..len],
            })
        };
        let encoded = encode_background(&payload);
        assert_eq!(BackgroundPayload::decode(&encoded), Ok(payload));
    }
}

#[test]
fn refuses_what_v0_does_not_define() {
    assert_eq!(
        BackgroundPayload::decode(&[]),
        Err(BackgroundDecodeError::Empty)
    );
    assert_eq!(
        BackgroundPayload::decode(&[0x04, 0, 0]),
        Err(BackgroundDecodeError::UnknownKind { raw: 0x04 })
    );
    assert_eq!(
        BackgroundPayload::decode(&[0x00, 0, 1, 0]),
        Err(BackgroundDecodeError::PaddingNotZero)
    );
    assert_eq!(
        BackgroundPayload::decode(&[0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(BackgroundDecodeError::ChunkTooShort { len: 10 })
    );
    assert_eq!(
        BackgroundPayload::decode(&[0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7]),
        Err(BackgroundDecodeError::EmptyChunk)
    );
    assert_eq!(
        BackgroundPayload::decode(&[0; MAX_DATA_PAYLOAD_LEN + 1]),
        Err(BackgroundDecodeError::TooLong {
            len: MAX_DATA_PAYLOAD_LEN + 1
        })
    );
}

#[test]
fn will_not_write_what_it_would_refuse() {
    let mut out = [0u8; MAX_DATAGRAM_LEN];
    assert_eq!(
        BackgroundPayload::Chunk(RecordingChunk {
            number: NUMBER,
            offset: 0,
            bytes: &[]
        })
        .encode(&mut out),
        Err(EncodeError::EmptyChunk)
    );
    let too_long = [0u8; MAX_RECORDING_CHUNK_LEN + 1];
    assert_eq!(
        BackgroundPayload::Chunk(RecordingChunk {
            number: NUMBER,
            offset: 0,
            bytes: &too_long
        })
        .encode(&mut out),
        Err(EncodeError::TooLong {
            len: MAX_DATA_PAYLOAD_LEN + 1
        })
    );
    assert_eq!(
        BackgroundPayload::Padding { zeros: 10 }.encode(&mut out[..5]),
        Err(EncodeError::BufferTooSmall { needed: 11 })
    );
}

#[test]
fn a_chunk_ends_past_its_last_byte() {
    let chunk = RecordingChunk {
        number: NUMBER,
        offset: 1_000,
        bytes: &[1, 2, 3],
    };
    assert_eq!(chunk.end(), 1_003);
}

#[test]
fn open_layout_is_kind_number_id_then_the_length_once_ended() {
    let mut expected = vec![0x02, 0x0A, 0x0B];
    expected.extend(ID.bytes());
    let growing = RecordingOpen {
        number: NUMBER,
        id: ID,
        ended_bytes: None,
    };
    assert_eq!(
        encode_background(&BackgroundPayload::Open(growing)),
        expected
    );
    expected.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    let ended = RecordingOpen {
        ended_bytes: Some(0x0102_0304_0506_0708),
        ..growing
    };
    assert_eq!(encode_background(&BackgroundPayload::Open(ended)), expected);
    for open in [growing, ended] {
        let payload = BackgroundPayload::Open(open);
        assert_eq!(
            BackgroundPayload::decode(&encode_background(&payload)),
            Ok(payload)
        );
    }
}

#[test]
fn an_open_of_any_other_length_is_refused() {
    for len in (1..=40).filter(|len| ![RECORDING_OPEN_LEN, RECORDING_OPEN_ENDED_LEN].contains(len))
    {
        let mut payload = vec![7u8; len];
        payload[0] = 0x02;
        assert_eq!(
            BackgroundPayload::decode(&payload),
            Err(BackgroundDecodeError::OpenWrongLength { len })
        );
    }
}

fn state(contiguous_bytes: u64) -> RecordingState<'static> {
    RecordingState::new(
        NUMBER,
        ID,
        RUN_ID,
        RecordingStatus::Partial,
        contiguous_bytes,
    )
}

#[test]
fn state_layout_is_its_fixed_fields_then_the_ranges() {
    let mut buffer = [0u8; 64];
    let ranges = [
        ByteRange { start: 6, end: 8 },
        ByteRange { start: 9, end: 256 },
    ];
    let Ok(state) = state(5).with_ranges(&ranges, &mut buffer) else {
        unreachable!("ranges in order")
    };
    let mut expected = vec![0x03, 0x0A, 0x0B];
    expected.extend(ID.bytes());
    expected.extend([0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x00]);
    for word in [5u64, 6, 8, 9, 256] {
        expected.extend(word.to_be_bytes());
    }
    let encoded = encode_background(&BackgroundPayload::State(state));
    assert_eq!(encoded, expected);
    let Ok(BackgroundPayload::State(decoded)) = BackgroundPayload::decode(&encoded) else {
        unreachable!("a state")
    };
    assert_eq!(decoded, state);
    assert!(decoded.ranges.iter().eq(ranges));
}

#[test]
fn every_status_round_trips_and_no_other() {
    for raw in 0..=u8::MAX {
        let mut payload = encode_background(&BackgroundPayload::State(state(1)));
        payload[27] = raw;
        match RecordingStatus::from_raw(raw) {
            Some(status) => {
                let Ok(BackgroundPayload::State(decoded)) = BackgroundPayload::decode(&payload)
                else {
                    unreachable!("a state")
                };
                assert_eq!((decoded.status, status.raw()), (status, raw));
            }
            None => assert_eq!(
                BackgroundPayload::decode(&payload),
                Err(BackgroundDecodeError::UnknownStatus { raw })
            ),
        }
    }
}

#[test]
fn ranges_must_be_in_order_and_apart() {
    let range = |start, end| ByteRange { start, end };
    for bad in [
        vec![range(9, 12)],
        vec![range(10, 12)],
        vec![range(11, 11)],
        vec![range(12, 11)],
        vec![range(11, 13), range(13, 14)],
        vec![range(20, 30), range(12, 14)],
        vec![range(11, u64::MAX), range(11, 12)],
    ] {
        let mut buffer = [0u8; 64];
        assert_eq!(
            state(10).with_ranges(&bad, &mut buffer),
            Err(EncodeError::BadRanges),
            "{bad:?}"
        );
        let mut payload = encode_background(&BackgroundPayload::State(state(10)));
        for range in &bad {
            payload.extend(range.start.to_be_bytes());
            payload.extend(range.end.to_be_bytes());
        }
        assert_eq!(
            BackgroundPayload::decode(&payload),
            Err(BackgroundDecodeError::BadRanges),
            "{bad:?}"
        );
    }
}

#[test]
fn a_state_with_every_range_fits_a_sealed_packet_and_not_one_more() {
    let ranges: Vec<ByteRange> = (1..=MAX_STATE_RANGES as u64 + 1)
        .map(|index| ByteRange {
            start: index * 10,
            end: index * 10 + 5,
        })
        .collect();
    let mut buffer = [0u8; MAX_DATAGRAM_LEN];
    let mut out = [0u8; MAX_DATAGRAM_LEN];
    let Ok(full) = state(0).with_ranges(&ranges[..MAX_STATE_RANGES], &mut buffer) else {
        unreachable!("ranges in order")
    };
    let encoded = encode_background(&BackgroundPayload::State(full));
    assert!(encoded.len() <= MAX_SEALED_DATA_PAYLOAD_LEN);
    assert_eq!(
        BackgroundPayload::decode(&encoded),
        Ok(BackgroundPayload::State(full))
    );
    let mut buffer = [0u8; MAX_DATAGRAM_LEN];
    let Ok(over) = state(0).with_ranges(&ranges, &mut buffer) else {
        unreachable!("ranges in order")
    };
    assert!(matches!(
        BackgroundPayload::State(over).encode(&mut out),
        Err(EncodeError::TooLong { .. })
    ));
}

#[test]
fn a_cut_state_is_refused() {
    let whole = encode_background(&BackgroundPayload::State(state(10)));
    for len in 1..whole.len() {
        assert_eq!(
            BackgroundPayload::decode(&whole[..len]),
            Err(BackgroundDecodeError::StateWrongLength { len })
        );
    }
    let mut cut_range = whole;
    cut_range.extend([0; 15]);
    assert_eq!(
        BackgroundPayload::decode(&cut_range),
        Err(BackgroundDecodeError::BadRanges)
    );
}
