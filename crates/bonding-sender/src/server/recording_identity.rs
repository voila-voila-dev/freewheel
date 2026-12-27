//! What makes a file the same recording after a restart: a random id kept beside it, in
//! `.upload/<file mark>.id`.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use bonding_protocol::freewheel::RecordingId;

use super::file_mark::FileMark;
use super::random_bytes::random_bytes;

const DIRECTORY: &str = ".upload";
const EXTENSION: &str = "id";

/// The ids of the recordings of one directory.
#[derive(Debug)]
pub(crate) struct RecordingIdentities {
    directory: PathBuf,
}

impl RecordingIdentities {
    /// The ids kept in `recordings`, created when the first one is.
    pub(crate) fn new(recordings: &Path) -> Self {
        Self {
            directory: recordings.join(DIRECTORY),
        }
    }

    /// The id kept for `file`, else a new one, kept. A damaged one is a new one.
    ///
    /// # Errors
    /// The new id could not be drawn or kept.
    pub(crate) fn get(&self, file: FileMark) -> io::Result<RecordingId> {
        fs::read_to_string(self.path(file))
            .ok()
            .and_then(|text| parse_id(text.trim_end()))
            .map_or_else(|| self.renew(file), Ok)
    }

    /// A new id for `file`, kept in place of any other.
    ///
    /// # Errors
    /// It could not be drawn or kept.
    pub(crate) fn renew(&self, file: FileMark) -> io::Result<RecordingId> {
        let id = RecordingId::from_bytes(random_bytes()?);
        fs::create_dir_all(&self.directory)?;
        let kept = self.path(file);
        let next = kept.with_extension("next");
        let mut out = File::create(&next)?;
        writeln!(out, "{id}")?;
        out.sync_all()?;
        fs::rename(&next, &kept)?;
        File::open(&self.directory)?.sync_all()?;
        Ok(id)
    }

    /// Forgets the ids of files that are gone, `files` being all there are: where the file system
    /// has no creation time, another file may get the same mark one day.
    pub(crate) fn keep_only(&self, files: impl Iterator<Item = FileMark>) {
        let kept: HashSet<OsString> = files
            .map(|file| format!("{file}.{EXTENSION}").into())
            .collect();
        let Ok(entries) = fs::read_dir(&self.directory) else {
            return;
        };
        for entry in entries.flatten() {
            if !kept.contains(&entry.file_name()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn path(&self, file: FileMark) -> PathBuf {
        self.directory.join(format!("{file}.{EXTENSION}"))
    }
}

fn parse_id(text: &str) -> Option<RecordingId> {
    let mut bytes = [0; RecordingId::LEN];
    if text.len() != 2 * bytes.len() || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(RecordingId::from_bytes(bytes))
}
