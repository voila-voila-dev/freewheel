//! The recording's file on the box (M1b step 9): its id outlives the program, not the file.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonding_sender::freewheel::SafeRecording;
use bonding_sender::server::RecordingFile;

fn temporary_directory(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("freewheel-file-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    assert!(fs::create_dir_all(&directory).is_ok());
    directory
}

fn start(path: &Path) -> RecordingFile {
    let Ok(file) = RecordingFile::start(path.to_path_buf()) else {
        unreachable!("a thread can start")
    };
    file
}

/// Waits until `file` says something `wanted` accepts.
fn wait_for(file: &mut RecordingFile, wanted: impl Fn(&SafeRecording) -> bool) -> SafeRecording {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(safe) = file.safe().filter(&wanted) {
            return safe;
        }
        assert!(Instant::now() < deadline, "still {:?}", file.safe());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_file_keeps_its_id_across_restarts_and_growth() {
    let directory = temporary_directory("restart");
    let path = directory.join("ride.ts");
    let mut file = start(&path);
    assert_eq!(file.safe(), None, "no file yet");
    assert!(fs::write(&path, [1; 100]).is_ok());
    let first = wait_for(&mut file, |safe| safe.bytes == 100);
    let mut bytes = [0; 10];
    assert_eq!(file.read_at(90, &mut bytes), Ok(()));
    assert_eq!(bytes, [1; 10]);
    assert!(file.read_at(95, &mut bytes).is_err(), "past its end");
    drop(file);

    let grown = fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, &[2; 50]));
    assert!(grown.is_ok());
    let again = wait_for(&mut start(&path), |safe| safe.bytes == 150);
    assert_eq!(again.id, first.id);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn another_recording_gets_another_id() {
    let directory = temporary_directory("replaced");
    let path = directory.join("ride.ts");
    assert!(fs::write(&path, [1; 100]).is_ok());
    let mut file = start(&path);
    let first = wait_for(&mut file, |safe| safe.bytes == 100);

    // Emptied, then written again.
    assert!(fs::write(&path, [2; 60]).is_ok());
    let emptied = wait_for(&mut file, |safe| safe.id != first.id);

    // Another file takes its name.
    let other = directory.join("other.ts");
    assert!(fs::write(&other, [3; 200]).is_ok());
    assert!(fs::rename(&other, &path).is_ok());
    let replaced = wait_for(&mut file, |safe| safe.bytes == 200);
    assert_ne!(replaced.id, emptied.id);
    let mut byte = [0];
    assert_eq!(file.read_at(0, &mut byte), Ok(()));
    assert_eq!(byte, [3], "read from the new file");

    // The server knows another one under this id.
    file.renew_id();
    let renewed = wait_for(&mut file, |safe| safe.id != replaced.id);
    assert_eq!(renewed.bytes, 200);
    drop(file);
    assert_eq!(wait_for(&mut start(&path), |_| true).id, renewed.id);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_damaged_id_is_a_new_one() {
    let directory = temporary_directory("damaged");
    let path = directory.join("ride.ts");
    assert!(fs::write(&path, [1; 100]).is_ok());
    let first = wait_for(&mut start(&path), |_| true);
    let kept = directory.join(".upload").join("ride.ts.id");
    let text = fs::read_to_string(&kept).unwrap_or_default();
    for damaged in ["", "\n", "zz 1 2\n", &text[..text.len() / 2]] {
        assert!(fs::write(&kept, damaged).is_ok());
        assert_ne!(wait_for(&mut start(&path), |_| true).id, first.id);
    }
    let _ = fs::remove_dir_all(&directory);
}
