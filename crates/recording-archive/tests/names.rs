//! What a recording is called on the storage, whatever a box calls it.

use std::error::Error;
use std::fs;

use bonding_protocol::freewheel::RecordingId;
use bonding_sender::server::{RecordingProgress, UploadStatus};
use recording_archive::{ArchiveProof, RecordingNames, Sha256Digest, StorageName};

const ID: RecordingId = RecordingId::from_bytes([0xA5; RecordingId::LEN]);

fn first(real_name: Option<&str>) -> String {
    StorageName::new(ID, real_name)
        .candidates()
        .next()
        .unwrap_or_default()
}

#[test]
fn the_real_name_then_the_id() {
    assert_eq!(first(Some("ride-1.ts")), "ride-1.a5a5a5a5.ts");
    assert_eq!(
        first(Some("2027.05.01 col.MP4")),
        "2027.05.01-col.a5a5a5a5.MP4"
    );
    assert_eq!(first(Some("noextension")), "noextension.a5a5a5a5.recording");
    assert_eq!(first(None), format!("{ID}.recording"));
    let name = StorageName::new(ID, Some("ride-1.ts"));
    assert_eq!(
        name.candidates().nth(1).as_deref(),
        Some("ride-1.a5a5a5a5-2.ts")
    );
    assert!(name.includes("ride-1.a5a5a5a5-2.ts"));
    assert!(!name.includes("ride-1.ts"));
}

#[test]
fn nothing_a_box_says_is_a_path_an_option_or_a_command() {
    let long = "x".repeat(5_000);
    for real_name in [
        "",
        ".",
        "..",
        "../../etc/passwd",
        "-rf",
        "a b\nrm c.ts",
        "\"; rm *.ts",
        "$(x).ts",
        "étape 3.ts",
        "\u{0}.ts",
        "a.t/s",
        &long,
    ] {
        for name in StorageName::new(ID, Some(real_name)).candidates() {
            assert!(
                name.bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)),
                "{real_name:?} is {name}"
            );
            assert!(!name.starts_with(['-', '.']), "{real_name:?} is {name}");
            assert!(name.len() < 200 && name.contains("a5a5a5a5"));
        }
    }
}

#[test]
fn a_box_names_its_own_recordings() -> Result<(), Box<dyn Error>> {
    let directory = std::env::temp_dir().join(format!("freewheel-names-{}", std::process::id()));
    fs::create_dir_all(&directory)?;
    let mut status = UploadStatus::default();
    status.recordings.push(RecordingProgress {
        id: Some(ID),
        name: "ride-1.ts".to_owned(),
        bytes: 1,
        safe_bytes: 1,
        safe: true,
        unreadable: false,
    });
    fs::write(directory.join("box1.json"), status.encode())?;
    fs::write(directory.join("box2.json"), "{")?;
    let names = RecordingNames::new(Some(directory.clone()));
    assert_eq!(names.get("box1", ID).as_deref(), Some("ride-1.ts"));
    assert_eq!(names.get("box1", RecordingId::default()), None);
    assert_eq!(names.get("box2", ID), None, "damaged");
    assert_eq!(names.get("box3", ID), None);
    assert_eq!(RecordingNames::new(None).get("box1", ID), None);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn a_proof_is_read_as_it_was_written_or_not_at_all() {
    let proof = ArchiveProof {
        bytes: 3,
        sha256: Sha256Digest::of(b"abc"),
        stored_as: "ride-1.a5a5a5a5.ts".to_owned(),
        verified_at_s: 1_798_700_000,
    };
    let text = proof.to_string();
    assert!(
        text.contains("sha256 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"),
        "the standard's own example: {text}"
    );
    assert_eq!(ArchiveProof::parse(&text), Some(proof));
    for lines in 0..text.lines().count() {
        let cut: String = text.split_inclusive('\n').take(lines).collect();
        assert_eq!(ArchiveProof::parse(&cut), None, "{lines} lines");
    }
}
