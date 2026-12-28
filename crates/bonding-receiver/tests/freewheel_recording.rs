//! The freewheel receiver keeps the recording a session uploads (M1b step 6): each chunk at its
//! offset, whatever the order and however many copies, acknowledged by sequence once taken; and
//! without a recording, background data is dropped as before.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;

use bonding_protocol::freewheel::{
    BackgroundPayload, Data, Header, MAX_DATA_PAYLOAD_LEN, MAX_DATAGRAM_LEN,
    MAX_RECORDING_CHUNK_LEN, Packet, RecordingChunk, RecordingId, RecordingOpen, RecordingStatus,
    SequenceRange, TrafficClass,
};
use bonding_receiver::freewheel::{
    ACK_EVERY_PACKETS, GroupHandle, IoFailure, Receiver, ReceiverIo, RecordingSettings,
};
use bonding_receiver::recording::{RecordingKey, StoredRecording};
use bonding_receiver::server::RecordingWriter;

/// A receiver's outside world with the recording in memory.
#[derive(Default)]
struct MemoryIo {
    to_links: Vec<Vec<u8>>,
    to_srt: Vec<Vec<u8>>,
    copy: Vec<u8>,
    writes: usize,
    /// Questions about a recording, with its length once ended.
    questions: Vec<(RecordingKey, Option<u64>)>,
    answers: Vec<StoredRecording>,
    /// Writes refused from now on.
    full: bool,
}

impl ReceiverIo for MemoryIo {
    fn send_to_link(&mut self, _: SocketAddrV4, datagram: &[u8]) -> Result<(), IoFailure> {
        self.to_links.push(datagram.to_vec());
        Ok(())
    }
    fn open_srt(&mut self, _: GroupHandle) -> Result<(), IoFailure> {
        Ok(())
    }
    fn send_to_srt(&mut self, _: GroupHandle, datagram: &[u8]) -> Result<(), IoFailure> {
        self.to_srt.push(datagram.to_vec());
        Ok(())
    }
    fn close_srt(&mut self, _: GroupHandle) {}
    fn fill_random(&mut self, bytes: &mut [u8]) -> Result<(), IoFailure> {
        bytes.fill(1);
        Ok(())
    }
    fn write_recording(
        &mut self,
        key: RecordingKey,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), IoFailure> {
        assert_eq!(key, KEY);
        if self.full {
            return Err(IoFailure);
        }
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let end = start + bytes.len();
        if self.copy.len() < end {
            self.copy.resize(end, 0);
        }
        self.copy[start..end].copy_from_slice(bytes);
        self.writes += 1;
        Ok(())
    }
    fn open_recording(
        &mut self,
        key: RecordingKey,
        ended_bytes: Option<u64>,
    ) -> Result<(), IoFailure> {
        self.questions.push((key, ended_bytes));
        Ok(())
    }
    fn next_stored_recording(&mut self) -> Option<StoredRecording> {
        self.answers.pop()
    }
}

impl MemoryIo {
    /// The ranges of every ACK sent so far, one list per ACK, and forgets them.
    fn take_ack_ranges(&mut self) -> Vec<Vec<SequenceRange>> {
        std::mem::take(&mut self.to_links)
            .iter()
            .filter_map(|datagram| match Packet::decode(datagram) {
                Ok(Packet::Ack(ack)) => Some(ack.ranges.iter().collect()),
                _ => None,
            })
            .collect()
    }
}

const LINK: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(10, 1, 0, 2), 40_000);
const HEADER: Header = Header {
    session_id: 0xC0FF_EE00,
    link_id: 0,
};

const ID: RecordingId = RecordingId::from_bytes([3; RecordingId::LEN]);
const KEY: RecordingKey = RecordingKey {
    owner: None,
    id: ID,
};
/// Sequence of the packet that opens the recording: far from the chunks'.
const OPEN_SEQUENCE: u32 = 1_000_000;

fn open(number: u16, id: RecordingId, ended_bytes: Option<u64>) -> Vec<u8> {
    let mut payload = [0u8; MAX_DATA_PAYLOAD_LEN];
    let len = BackgroundPayload::Open(RecordingOpen {
        number,
        id,
        ended_bytes,
    })
    .encode(&mut payload)
    .unwrap_or(0);
    packet(OPEN_SEQUENCE, TrafficClass::Background, &payload[..len])
}

fn packet(sequence: u32, class: TrafficClass, payload: &[u8]) -> Vec<u8> {
    let mut out = [0u8; MAX_DATAGRAM_LEN];
    let len = Packet::Data(Data {
        header: HEADER,
        class,
        sequence,
        sent_at_us: sequence,
        payload,
    })
    .encode(&mut out)
    .unwrap_or(0);
    out[..len].to_vec()
}

fn chunk(sequence: u32, offset: u64, bytes: &[u8]) -> Vec<u8> {
    let mut payload = [0u8; MAX_DATA_PAYLOAD_LEN];
    let len = BackgroundPayload::Chunk(RecordingChunk {
        number: 0,
        offset,
        bytes,
    })
    .encode(&mut payload)
    .unwrap_or(0);
    packet(sequence, TrafficClass::Background, &payload[..len])
}

fn padding(sequence: u32) -> Vec<u8> {
    packet(
        sequence,
        TrafficClass::Background,
        &[0; MAX_DATA_PAYLOAD_LEN],
    )
}

fn joined(recording: bool) -> (Receiver, MemoryIo) {
    let mut receiver = Receiver::new();
    if recording {
        receiver.enable_recording(&RecordingSettings::new(PathBuf::from("/unused")));
    }
    let mut io = MemoryIo::default();
    let mut join = [0u8; MAX_DATAGRAM_LEN];
    let len = Packet::Join(HEADER).encode(&mut join).unwrap_or(0);
    receiver.handle_link_datagram(0, LINK, &join[..len], &mut io);
    if recording {
        receiver.handle_link_datagram(0, LINK, &open(0, ID, None), &mut io);
        // The open's own acknowledgement, so the tests count from their first chunk.
        receiver.housekeeping(1_000_000, &mut io);
    }
    io.to_links.clear();
    (receiver, io)
}

/// 10 000 bytes of a recording that never repeats a byte pattern.
fn recording() -> Vec<u8> {
    (0..10_000_u32)
        .map(|index| ((index * 7 + index / 251) % 256).to_le_bytes()[0])
        .collect()
}

#[test]
fn chunks_out_of_order_and_repeated_rebuild_the_recording() {
    let (mut receiver, mut io) = joined(true);
    let recording = recording();
    let pieces: Vec<(u64, &[u8])> = recording
        .chunks(1_000)
        .enumerate()
        .map(|(index, bytes)| (index as u64 * 1_000, bytes))
        .collect();
    // Odd pieces first, then even, then every piece again.
    let order = (1..10).step_by(2).chain((0..10).step_by(2)).chain(0..10);
    for (sequence, index) in (0..).zip(order) {
        let (offset, bytes) = pieces[index];
        receiver.handle_link_datagram(1, LINK, &chunk(sequence, offset, bytes), &mut io);
    }
    assert_eq!(io.copy, recording);
    assert_eq!(io.writes, 20);
    assert!(io.to_srt.is_empty(), "the recording never reaches SRT");
}

#[test]
fn every_ack_carries_the_latest_chunks_taken() {
    let (mut receiver, mut io) = joined(true);
    for sequence in 0..ACK_EVERY_PACKETS {
        receiver.handle_link_datagram(1, LINK, &chunk(sequence, 0, &[1]), &mut io);
    }
    assert_eq!(
        io.take_ack_ranges(),
        [vec![SequenceRange {
            first: 0,
            last: ACK_EVERY_PACKETS - 1
        }]],
        "one run, the chunk that triggered the ACK included"
    );
    // A live packet in between splits the runs; padding is acknowledged by link only.
    receiver.handle_link_datagram(
        2,
        LINK,
        &packet(10, TrafficClass::Live, &[0x47; 188]),
        &mut io,
    );
    receiver.handle_link_datagram(2, LINK, &chunk(11, 0, &[1]), &mut io);
    receiver.handle_link_datagram(2, LINK, &padding(12), &mut io);
    receiver.handle_link_datagram(2, LINK, &chunk(13, 0, &[1]), &mut io);
    assert_eq!(
        io.take_ack_ranges(),
        [vec![
            SequenceRange {
                first: 0,
                last: ACK_EVERY_PACKETS - 1
            },
            SequenceRange {
                first: 11,
                last: 11
            },
            SequenceRange {
                first: 13,
                last: 13
            },
        ]]
    );
}

#[test]
fn an_ack_keeps_only_the_latest_ranges() {
    let (mut receiver, mut io) = joined(true);
    let limit = RecordingSettings::new(PathBuf::new()).acknowledged_ranges;
    let chunks = u32::try_from(limit).unwrap_or(0) + 4;
    for index in 0..chunks {
        receiver.handle_link_datagram(1, LINK, &chunk(index * 2, 0, &[1]), &mut io);
    }
    let acks = io.take_ack_ranges();
    let last = acks.last().cloned().unwrap_or_default();
    assert_eq!(last.len(), limit);
    assert_eq!(
        last.last().copied(),
        Some(SequenceRange {
            first: (chunks - 1) * 2,
            last: (chunks - 1) * 2
        })
    );
}

#[test]
fn a_chunk_the_disk_cannot_take_is_not_acknowledged() {
    let (mut receiver, mut io) = joined(true);
    io.full = true;
    for sequence in 0..ACK_EVERY_PACKETS {
        receiver.handle_link_datagram(1, LINK, &chunk(sequence, 0, &[1]), &mut io);
    }
    receiver.handle_link_datagram(
        1,
        LINK,
        &packet(9, TrafficClass::Live, &[0x47; 188]),
        &mut io,
    );
    assert_eq!(io.take_ack_ranges(), [Vec::<SequenceRange>::new()]);
    assert_eq!(io.to_srt.len(), 1, "the live stream goes on");
}

#[test]
fn without_a_recording_background_data_is_dropped_as_before() {
    let (mut receiver, mut io) = joined(false);
    for sequence in 0..ACK_EVERY_PACKETS * 2 {
        receiver.handle_link_datagram(1, LINK, &chunk(sequence, 0, &[1, 2, 3]), &mut io);
    }
    assert_eq!(io.writes, 0);
    assert_eq!(
        io.take_ack_ranges(),
        [Vec::<SequenceRange>::new(), Vec::new()],
        "acknowledged by link, never by range"
    );
}

#[test]
fn malformed_background_data_is_counted_and_nothing_else() {
    let (mut receiver, mut io) = joined(true);
    for (sequence, payload) in [[0x04, 0, 0], [0x00, 1, 0], [0x01, 0, 0], [0x00, 0, 0]]
        .iter()
        .enumerate()
    {
        let sequence = u32::try_from(sequence).unwrap_or(0);
        receiver.handle_link_datagram(
            1,
            LINK,
            &packet(sequence, TrafficClass::Background, payload),
            &mut io,
        );
    }
    assert_eq!(io.writes, 0);
    assert_eq!(io.take_ack_ranges(), [Vec::<SequenceRange>::new()]);
}

/// The recording states the receiver sent so far, as (number, contiguous bytes, status).
fn states(io: &MemoryIo) -> Vec<(u16, u64, RecordingStatus)> {
    io.to_links
        .iter()
        .filter_map(|datagram| match Packet::decode(datagram) {
            Ok(Packet::Data(data)) if data.class == TrafficClass::Background => {
                match BackgroundPayload::decode(data.payload) {
                    Ok(BackgroundPayload::State(state)) => {
                        Some((state.number, state.contiguous_bytes, state.status))
                    }
                    _ => None,
                }
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_box_that_asks_is_told_what_the_disk_answered() {
    let (mut receiver, mut io) = joined(true);
    io.questions.clear();
    receiver.handle_link_datagram(1_000_000, LINK, &open(0, ID, Some(50)), &mut io);
    assert_eq!(io.questions, [(KEY, Some(50))]);
    assert!(states(&io).is_empty(), "the disk has not answered");
    let answer = StoredRecording {
        key: KEY,
        status: RecordingStatus::Partial,
        contiguous_bytes: 40,
        ranges: Vec::new(),
    };
    io.answers.push(answer.clone());
    receiver.housekeeping(1_000_001, &mut io);
    assert_eq!(states(&io), [(0, 40, RecordingStatus::Partial)]);
    io.answers.push(answer);
    receiver.housekeeping(1_000_002, &mut io);
    assert_eq!(states(&io).len(), 1, "one answer per question");
}

#[test]
fn a_server_without_recordings_refuses_them() {
    let (mut receiver, mut io) = joined(false);
    receiver.handle_link_datagram(1, LINK, &open(4, ID, None), &mut io);
    assert_eq!(states(&io), [(4, 0, RecordingStatus::Refused)]);
}

#[test]
fn a_chunk_of_nothing_open_goes_nowhere() {
    let (mut receiver, mut io) = joined(true);
    let mut payload = [0u8; MAX_DATA_PAYLOAD_LEN];
    let len = BackgroundPayload::Chunk(RecordingChunk {
        number: 1,
        offset: 0,
        bytes: &[1],
    })
    .encode(&mut payload)
    .unwrap_or(0);
    let datagram = packet(1, TrafficClass::Background, &payload[..len]);
    receiver.handle_link_datagram(1_000_000, LINK, &datagram, &mut io);
    assert_eq!(io.writes, 0);
}

#[test]
fn a_number_never_changes_recording() {
    let (mut receiver, mut io) = joined(true);
    let other = RecordingId::from_bytes([4; RecordingId::LEN]);
    receiver.handle_link_datagram(1_000_000, LINK, &open(0, other, None), &mut io);
    // `write_recording` checks the chunk still goes to the first recording.
    receiver.handle_link_datagram(1_000_000, LINK, &chunk(1, 0, &[1]), &mut io);
    assert_eq!(io.writes, 1);
}

fn temporary_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("freewheel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

fn start(settings: &RecordingSettings) -> RecordingWriter {
    let Ok(writer) = RecordingWriter::start(settings) else {
        unreachable!("a temporary directory can be created")
    };
    writer
}

/// Asks `writer` where the recording stands until it answers.
fn ask(writer: &RecordingWriter, ended_bytes: Option<u64>) -> StoredRecording {
    assert_eq!(writer.open(KEY, ended_bytes), Ok(()));
    loop {
        if let Some(answer) = writer.next_answer() {
            return answer;
        }
        std::thread::yield_now();
    }
}

#[test]
fn the_files_are_found_again_after_a_restart_then_named_whole() {
    let directory = temporary_directory("recording");
    let settings = RecordingSettings::new(directory.clone());
    let recording = recording();
    let ended = Some(recording.len() as u64);
    let half = 3 * MAX_RECORDING_CHUNK_LEN;
    let name = directory.join("plaintext").join(ID.to_string());
    let send = |writer: &RecordingWriter, from: usize, to: usize| {
        let pieces: Vec<(usize, &[u8])> = recording[from..to]
            .chunks(MAX_RECORDING_CHUNK_LEN)
            .enumerate()
            .collect();
        for (index, bytes) in pieces.iter().rev().chain(pieces.iter()) {
            let offset = (from + index * MAX_RECORDING_CHUNK_LEN) as u64;
            assert_eq!(writer.write(KEY, offset, bytes), Ok(()));
        }
    };
    let writer = start(&settings);
    send(&writer, 0, half);
    writer.finish();
    assert!(name.with_extension("partial").exists());

    let writer = start(&settings);
    let stored = ask(&writer, ended);
    assert_eq!(
        (stored.contiguous_bytes, stored.status),
        (half as u64, RecordingStatus::Partial)
    );
    send(&writer, half, recording.len());
    writer.finish();
    let copy = std::fs::read(name.with_extension("recording")).unwrap_or_default();
    assert_eq!(copy, recording);
    assert!(!name.with_extension("partial").exists());

    let writer = start(&settings);
    assert_eq!(ask(&writer, ended).status, RecordingStatus::Complete);
    writer.finish();
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_full_writer_refuses_at_once() {
    let directory = temporary_directory("recording-full");
    let settings = RecordingSettings {
        writer_queue_chunks: 1,
        ..RecordingSettings::new(directory.clone())
    };
    let writer = start(&settings);
    // The thread drains the queue meanwhile: some writes may be taken, but never all of
    // 10 000 at once into a queue of one, and none blocks.
    let refused = (0..10_000_u64)
        .filter(|offset| writer.write(KEY, *offset, &[1]).is_err())
        .count();
    writer.finish();
    let _ = std::fs::remove_dir_all(&directory);
    assert!(refused > 0);
}
