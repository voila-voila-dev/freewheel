//! Where the upload stands, as the box writes it and as people read it (M1b step 9).

use std::time::Duration;

use bonding_protocol::freewheel::RecordingId;
use bonding_sender::server::{
    Connection, RATE_WINDOW, RecordingProgress, UploadRate, UploadStage, UploadStatus,
};

fn recording(name: &str, bytes: u64, safe_bytes: u64) -> RecordingProgress {
    RecordingProgress {
        id: Some(RecordingId::from_bytes([0xA5; RecordingId::LEN])),
        name: name.to_owned(),
        bytes,
        safe_bytes,
        safe: bytes == safe_bytes,
        unreadable: false,
    }
}

fn evening() -> UploadStatus {
    UploadStatus {
        connection: Connection::Connected,
        stage: UploadStage::Uploading,
        rate_bps: 13_000_000,
        recordings: vec![
            recording("morning.ts", 4_000_000_000, 4_000_000_000),
            recording("noon.ts", 8_000_000_000, 2_000_000_000),
            recording("evening.ts", 6_000_000_000, 0),
        ],
    }
}

#[test]
fn one_plain_sentence_then_a_line_per_recording() {
    assert_eq!(
        evening().to_string(),
        "Connected, 1 of 3 recordings safe on the server, 12 GB left, about 2 h 04.\n  \
         morning.ts  4.0 GB  safe\n  \
         noon.ts  8.0 GB  25 %\n  \
         evening.ts  6.0 GB  0 %\n"
    );
    let first_line = |status: &UploadStatus| {
        status
            .to_string()
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let mut status = UploadStatus::default();
    assert_eq!(first_line(&status), "No network, no recording.");
    status.recordings = vec![recording("a.ts", 1_500, 0)];
    status.connection = Connection::Connecting;
    assert_eq!(
        first_line(&status),
        "Looking for the server, 0 of 1 recordings safe on the server, 1.5 kB left, \
         waiting for a connection."
    );
    status.stage = UploadStage::ServerDiskFull;
    status.connection = Connection::Connected;
    assert!(first_line(&status).ends_with("left, the server's disk is full."));
    status.recordings = vec![recording("a.ts", 10, 10)];
    status.stage = UploadStage::AllSafe;
    assert_eq!(
        first_line(&status),
        "Connected, all 1 recordings safe on the server."
    );
}

#[test]
fn what_is_written_is_what_is_read() {
    let mut status = evening();
    status.recordings.push(RecordingProgress {
        id: None,
        unreadable: true,
        ..recording("odd \"name\"\\\n\u{1}é.ts", 0, 0)
    });
    for connection in [
        Connection::NoNetwork,
        Connection::Connecting,
        Connection::Connected,
    ] {
        for stage in [
            UploadStage::Waiting,
            UploadStage::Uploading,
            UploadStage::AllSafe,
            UploadStage::ServerDiskFull,
            UploadStage::ServerRefuses,
        ] {
            (status.connection, status.stage) = (connection, stage);
            let text = status.encode();
            assert_eq!(text.lines().count(), 1, "one line");
            assert_eq!(UploadStatus::decode(&text), Some(status.clone()));
        }
    }
    assert!(evening().encode().starts_with(
        "{\"connection\":\"connected\",\"upload\":\"uploading\",\"safe_recordings\":1,\
         \"total_recordings\":3,\"safe_bytes\":6000000000,\"total_bytes\":18000000000,\
         \"rate_bps\":13000000,\"remaining_s\":7384,\"recordings\":[{\
         \"id\":\"a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5\",\"name\":\"morning.ts\","
    ));
}

#[test]
fn anything_cut_is_refused_and_nothing_panics() {
    let text = evening().encode();
    let text = text.trim_end();
    for len in 0..text.len() {
        assert_eq!(UploadStatus::decode(&text[..len]), None, "cut at {len}");
    }
    let bytes = text.as_bytes();
    for at in 0..bytes.len() {
        for byte in [b'"', b'{', b']', b'9', b'\\', b' '] {
            let mut damaged = bytes.to_vec();
            damaged[at] = byte;
            let _ = UploadStatus::decode(&String::from_utf8_lossy(&damaged));
        }
    }
    assert_eq!(UploadStatus::decode(&"[".repeat(100_000)), None);
}

#[test]
fn the_rate_is_over_the_last_seconds() {
    let mut rate = UploadRate::default();
    assert_eq!(rate.sample(Duration::ZERO, 0), 0);
    let second = |s: u64| Duration::from_secs(s);
    assert_eq!(rate.sample(second(1), 1_000), 8_000);
    for s in 2..=60 {
        assert_eq!(rate.sample(second(s), s * 1_000), 8_000);
    }
    let still = 60 + RATE_WINDOW.as_secs();
    let mut last = 0;
    for s in 61..=still {
        last = rate.sample(second(s), 60_000);
    }
    assert_eq!(last, 0, "nothing arrived for the whole window");
}

/// The agent and the server read the same file with their own schema (`packages/domain`), which refuses a field
/// too many or too few.
#[test]
fn the_sample_shared_with_the_agent_and_the_server_is_what_is_written() {
    let sample = include_str!("../../../packages/domain/fixtures/upload-status.json");
    let keys = |text: &str| {
        text.split('"')
            .map(str::to_owned)
            .filter(|word| word.contains('_'))
            .collect::<Vec<_>>()
    };
    let status = UploadStatus::decode(sample);
    let written = status.as_ref().map(UploadStatus::encode);
    assert_eq!(written.as_deref().map(keys), Some(keys(sample)));
    assert_eq!(written.as_deref().and_then(UploadStatus::decode), status);
}
