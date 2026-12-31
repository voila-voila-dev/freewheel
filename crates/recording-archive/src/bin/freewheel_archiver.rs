//! `freewheel-archiver`: copies the recordings `freewheel-receiver` has whole to a separate storage, over SSH, checks
//! them there, and lets the server's copies go some days later.
//!
//! Everything is a `FREEWHEEL_ARCHIVE_*` variable (`recording_archive::ArchiveSettings`), but for
//! `FREEWHEEL_RECORDING_DIR`, the receiver's own. It needs the programs `ssh` and `sftp`. It can be killed at any moment.

use std::process::ExitCode;
use std::thread;
use std::time::SystemTime;

use recording_archive::{ArchiveSettings, Archiver, CopyDirectory, OpenSshStorage, RecordingNames};

fn main() -> ExitCode {
    let settings = match ArchiveSettings::from_environment(|name| std::env::var(name).ok()) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let copies = match CopyDirectory::open(settings.recordings.clone()) {
        Ok(copies) => copies,
        Err(error) => {
            eprintln!("{}: {error}", settings.recordings.display());
            return ExitCode::FAILURE;
        }
    };
    let storage = match OpenSshStorage::new(settings.storage.clone()) {
        Ok(storage) => storage,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    eprintln!(
        "freewheel-archiver: {} to {}:{}, the server's copies stay {} s",
        settings.recordings.display(),
        settings.storage.host,
        settings.storage.directory,
        settings.keep_local.as_secs()
    );
    let mut archiver = Archiver::new(
        copies,
        storage,
        RecordingNames::new(settings.names_directory),
        settings.settle,
        settings.keep_local,
    );
    // The same trouble at every pass is said once.
    let mut said_last_pass: Vec<String> = Vec::new();
    loop {
        let mut said = Vec::new();
        let mut say = |sentence: String| {
            if !said_last_pass.contains(&sentence) {
                eprintln!("archive: {sentence}");
            }
            said.push(sentence);
        };
        if let Err(error) = archiver.pass(SystemTime::now, |sentence| say(sentence.to_owned())) {
            say(format!("tried again later: {error}"));
        }
        said_last_pass = said;
        thread::sleep(settings.period);
    }
}
