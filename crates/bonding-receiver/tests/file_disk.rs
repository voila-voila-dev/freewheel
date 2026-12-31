//! The recordings on real files: the reserve kept for the rest of the server, and a copy that leaves (M2 step 7).

use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use bonding_protocol::freewheel::{RecordingId, RecordingStatus};
use bonding_receiver::recording::{RecordingDisk, RecordingKey, RecordingStore, encode_length};
use bonding_receiver::server::{FileDisk, free_bytes};
use freewheel_noise::PublicKey;

type TestResult = Result<(), Box<dyn Error>>;

const ID: RecordingId = RecordingId::from_bytes([0xAB; RecordingId::LEN]);
const KEYS: [RecordingKey; 2] = [
    RecordingKey {
        owner: None,
        id: ID,
    },
    RecordingKey {
        owner: Some(PublicKey::from_bytes([0xCD; 32])),
        id: ID,
    },
];

fn temporary_directory(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let directory =
        std::env::temp_dir().join(format!("freewheel-disk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory)?;
    Ok(directory)
}

fn owner_directory(directory: &std::path::Path, key: &RecordingKey) -> PathBuf {
    directory.join(
        key.owner
            .map_or_else(|| "plaintext".to_owned(), |owner| owner.to_string()),
    )
}

#[test]
fn under_the_reserve_the_box_is_told_the_disk_is_full() -> TestResult {
    let directory = temporary_directory("reserve")?;
    // Twice the room there is: always under it.
    let reserve_bytes = free_bytes(&directory)?.saturating_mul(2);
    let mut store = RecordingStore::new(FileDisk::new(directory.clone(), reserve_bytes)?);
    let [key, _] = KEYS;
    let refused = store.write(0, key, 0, &[1; 100]).map_err(|it| it.kind());
    assert_eq!(refused, Err(ErrorKind::StorageFull));
    assert_eq!(store.open(0, key, None).status, RecordingStatus::DiskFull);
    assert_eq!(store.open(0, key, None).status, RecordingStatus::DiskFull);

    // The same recording, once there is room.
    let mut store = RecordingStore::new(FileDisk::new(directory.clone(), 0)?);
    assert!(store.write(0, key, 0, &[1; 100]).is_ok());
    assert_eq!(store.open(0, key, None).status, RecordingStatus::Partial);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn a_copy_leaves_once_asked_and_only_its_marker_stays() -> TestResult {
    let directory = temporary_directory("leaving")?;
    let mut store = RecordingStore::new(FileDisk::new(directory.clone(), 0)?);
    // Not ours: left alone.
    fs::write(directory.join("notes.txt"), "mine")?;
    fs::create_dir(directory.join("something"))?;
    for key in KEYS {
        assert!(store.write(0, key, 0, &[1; 100]).is_ok());
        let _ = store.open(0, key, Some(100));
        store.sync(0, |key, error| unreachable!("{key:?}: {error}"));
        let owner = owner_directory(&directory, &key);
        assert!(owner.join(format!("{ID}.recording")).exists());

        // A damaged request is not one.
        let request = owner.join(format!("{ID}.leaving"));
        fs::write(&request, [0; 24])?;
        assert_eq!(store.disk_mut().leaving(), []);
        fs::write(&request, encode_length(100))?;
        let mut done = Vec::new();
        store.remove_leaving(0, |key, result| done.push((*key, result.ok())));
        assert_eq!(done, [(key, Some(true))]);
        let left: Vec<_> = fs::read_dir(&owner)?
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(left, [format!("{ID}.moved").as_str()]);
    }
    let mut store = RecordingStore::new(FileDisk::new(directory.clone(), 0)?);
    for key in KEYS {
        let stored = store.open(0, key, Some(100));
        assert_eq!(stored.status, RecordingStatus::Complete);
        assert_eq!(stored.contiguous_bytes, 100);
        // It grows after all.
        assert!(store.write(0, key, 100, &[2; 10]).is_ok());
        store.sync(0, |key, error| unreachable!("{key:?}: {error}"));
        assert_eq!(store.open(0, key, Some(110)).contiguous_bytes, 0);
        assert!(
            !owner_directory(&directory, &key)
                .join(format!("{ID}.moved"))
                .exists()
        );
    }
    fs::remove_dir_all(&directory)?;
    Ok(())
}
