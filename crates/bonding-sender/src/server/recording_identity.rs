//! What makes a file the same recording after a restart: a random id kept beside it.

use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use bonding_protocol::freewheel::RecordingId;

use super::random_bytes::random_bytes;

/// Beside the recordings: `.upload/<file name>.id`.
const DIRECTORY: &str = ".upload";

/// The id of the file at `path`: the one kept beside it if it was given to this very file (same
/// inode, same creation time), else a new one, kept.
///
/// # Errors
/// The new id could not be drawn or kept.
pub(crate) fn recording_id(path: &Path, metadata: &Metadata) -> io::Result<RecordingId> {
    let kept = fs::read_to_string(identity_path(path)?)
        .ok()
        .and_then(|text| {
            let (id, file) = text.trim_end().split_once(' ')?;
            (file == file_mark(metadata)).then(|| parse_id(id))?
        });
    kept.map_or_else(|| new_recording_id(path, metadata), Ok)
}

/// A new id for the file at `path`, kept in place of any other.
///
/// # Errors
/// It could not be drawn or kept.
pub(crate) fn new_recording_id(path: &Path, metadata: &Metadata) -> io::Result<RecordingId> {
    let id = RecordingId::from_bytes(random_bytes()?);
    let kept = identity_path(path)?;
    let directory = kept.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(directory)?;
    let next = kept.with_extension("next");
    let mut file = File::create(&next)?;
    writeln!(file, "{id} {}", file_mark(metadata))?;
    file.sync_all()?;
    fs::rename(&next, &kept)?;
    File::open(directory)?.sync_all()?;
    Ok(id)
}

fn identity_path(path: &Path) -> io::Result<PathBuf> {
    let mut name: OsString = path
        .file_name()
        .ok_or(io::ErrorKind::InvalidInput)?
        .to_owned();
    name.push(".id");
    Ok(path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(DIRECTORY)
        .join(name))
}

/// Tells a file from another that took its name: its inode, and its creation time (inodes are
/// used again) where the file system has one.
fn file_mark(metadata: &Metadata) -> String {
    let created_ns = metadata
        .created()
        .ok()
        .and_then(|created| created.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    format!("{} {created_ns}", metadata.ino())
}

fn parse_id(text: &str) -> Option<RecordingId> {
    let mut bytes = [0; RecordingId::LEN];
    if text.len() != 2 * bytes.len() || !text.is_ascii() {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(RecordingId::from_bytes(bytes))
}
