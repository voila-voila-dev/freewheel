//! `freewheel-upload-status [FILE]`: says in plain words where the upload of the recordings stands,
//! from the file `freewheel-sender` writes (`FREEWHEEL_UPLOAD_STATUS`, or `FILE`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use bonding_sender::server::{UPLOAD_STATUS_VARIABLE, UploadStatus};

/// It is written every second: older than this, nobody writes it any more.
const STALE_AFTER: Duration = Duration::from_secs(5);

fn main() -> ExitCode {
    let path = std::env::args_os()
        .nth(1)
        .or_else(|| std::env::var_os(UPLOAD_STATUS_VARIABLE))
        .map(PathBuf::from);
    let Some(path) = path else {
        eprintln!("usage: freewheel-upload-status FILE (or {UPLOAD_STATUS_VARIABLE}=FILE)");
        return ExitCode::FAILURE;
    };
    if let Some(status) = read(&path) {
        print!("{status}");
        ExitCode::SUCCESS
    } else {
        println!("The box's sender is not running.");
        ExitCode::FAILURE
    }
}

/// The status, if it is being written.
fn read(path: &Path) -> Option<UploadStatus> {
    let written = std::fs::metadata(path).ok()?.modified().ok()?;
    // A clock set back since is no reason to doubt it.
    let age = SystemTime::now()
        .duration_since(written)
        .unwrap_or_default();
    if age > STALE_AFTER {
        return None;
    }
    UploadStatus::decode(&std::fs::read_to_string(path).ok()?)
}
