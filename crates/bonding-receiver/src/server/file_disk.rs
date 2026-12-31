//! [`RecordingDisk`] on files.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;

use bonding_protocol::freewheel::RecordingId;
use freewheel_noise::PublicKey;

use crate::recording::{LoadedCopy, RecordingDisk, RecordingKey, decode_length, encode_length};

use super::free_bytes::free_bytes;
use super::safe_file::{remove_if_there, replace_file, sync_directory};

/// Where the copies of boxes that proved no key go (`FREEWHEEL_PLAINTEXT=1`).
pub const PLAINTEXT_DIRECTORY: &str = "plaintext";
/// A copy still being received.
pub const PARTIAL_EXTENSION: &str = "partial";
/// A copy that is whole.
pub const WHOLE_EXTENSION: &str = "recording";
/// A copy's map.
const MAP_EXTENSION: &str = "map";
/// What stays of a copy that moved to the archive: its length ([`encode_length`]).
pub const MOVED_EXTENSION: &str = "moved";
/// The archive has the copy, of the length written in it, and asks that it leaves.
pub const LEAVING_EXTENSION: &str = "leaving";
/// The file written to find out whether a full disk has room again.
const PROBE_NAME: &str = ".room";
/// How much room is enough to go on: a few seconds of upload.
const PROBE_BYTES: u32 = 4 * 1024 * 1024;
/// The room is measured again after this much was written: what others write meanwhile is seen late by that much.
const ROOM_MEASURED_EVERY_BYTES: u64 = 16 * 1024 * 1024;

/// The files of one directory: `<box public key>/<recording id>.partial`, renamed `.recording`
/// once whole, and `.map` beside it. Once the archive has it, `.moved` alone.
#[derive(Debug)]
pub struct FileDisk {
    directory: PathBuf,
    /// Room always left to the rest of the server.
    reserve_bytes: u64,
    /// What may still be written before the room is measured again.
    room_bytes: u64,
    open: HashMap<RecordingKey, File>,
}

impl FileDisk {
    /// The files of `directory`, created if needed. The disk counts as full once only `reserve_bytes` are free.
    ///
    /// # Errors
    /// It cannot be created.
    pub fn new(directory: PathBuf, reserve_bytes: u64) -> io::Result<Self> {
        fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            reserve_bytes,
            room_bytes: 0,
            open: HashMap::new(),
        })
    }

    fn owner_directory(&self, key: &RecordingKey) -> PathBuf {
        self.directory.join(
            key.owner
                .map_or_else(|| PLAINTEXT_DIRECTORY.to_owned(), |owner| owner.to_string()),
        )
    }

    fn path(&self, key: &RecordingKey, extension: &str) -> PathBuf {
        self.owner_directory(key)
            .join(format!("{}.{extension}", key.id))
    }

    /// Counts `bytes` about to be written.
    ///
    /// # Errors
    /// [`io::ErrorKind::StorageFull`]: they would eat into the reserve.
    fn take_room(&mut self, bytes: u64) -> io::Result<()> {
        if self.room_bytes < bytes {
            self.room_bytes = free_bytes(&self.directory)?
                .saturating_sub(self.reserve_bytes)
                .min(ROOM_MEASURED_EVERY_BYTES.max(bytes));
        }
        self.room_bytes = self
            .room_bytes
            .checked_sub(bytes)
            .ok_or(io::ErrorKind::StorageFull)?;
        Ok(())
    }

    /// The copy, opened (and created, partial) if it is not yet.
    fn copy(&mut self, key: &RecordingKey) -> io::Result<&File> {
        if !self.open.contains_key(key) {
            let owner = self.owner_directory(key);
            if !owner.is_dir() {
                fs::create_dir_all(&owner)?;
                sync_directory(&self.directory)?;
            }
            let whole = self.path(key, WHOLE_EXTENSION);
            let path = if whole.exists() {
                whole
            } else {
                self.path(key, PARTIAL_EXTENSION)
            };
            // Never truncated: what an earlier run of the receiver wrote stays where it is.
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)?;
            self.open.insert(*key, file);
        }
        self.open
            .get(key)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
}

impl RecordingDisk for FileDisk {
    fn load(&mut self, key: &RecordingKey) -> Option<LoadedCopy> {
        let whole = fs::metadata(self.path(key, WHOLE_EXTENSION)).ok();
        let copy_bytes = whole.as_ref().map(fs::Metadata::len).or_else(|| {
            fs::metadata(self.path(key, PARTIAL_EXTENSION))
                .ok()
                .map(|metadata| metadata.len())
        })?;
        Some(LoadedCopy {
            map: fs::read(self.path(key, MAP_EXTENSION)).unwrap_or_default(),
            copy_bytes,
            whole: whole.is_some(),
        })
    }

    fn write(&mut self, key: &RecordingKey, offset: u64, bytes: &[u8]) -> io::Result<()> {
        self.take_room(bytes.len() as u64)?;
        self.copy(key)?.write_all_at(bytes, offset)
    }

    fn sync(&mut self, key: &RecordingKey) -> io::Result<()> {
        let result = self.copy(key)?.sync_data();
        if result.is_err() {
            // The file is opened again for what the box sends again.
            self.open.remove(key);
        }
        result
    }

    fn replace_map(&mut self, key: &RecordingKey, map: &[u8]) -> io::Result<()> {
        // The directory is made safe too, and with it the copy's own name if it was just created.
        replace_file(&self.path(key, MAP_EXTENSION), map)
    }

    fn set_whole(&mut self, key: &RecordingKey, whole: bool) -> io::Result<()> {
        // An empty recording is whole without a byte written: its copy must exist.
        self.copy(key)?;
        let (partial, finished) = (
            self.path(key, PARTIAL_EXTENSION),
            self.path(key, WHOLE_EXTENSION),
        );
        let (from, to) = if whole {
            (partial, finished)
        } else {
            (finished, partial)
        };
        if from.exists() {
            fs::rename(from, to)?;
        }
        sync_directory(&self.owner_directory(key))
    }

    fn has_room(&mut self) -> bool {
        self.room_bytes = 0;
        if self.take_room(u64::from(PROBE_BYTES)).is_err() {
            return false;
        }
        let path = self.directory.join(PROBE_NAME);
        let written = File::create(&path).and_then(|mut file| {
            file.write_all(&vec![0; PROBE_BYTES as usize])?;
            file.sync_all()
        });
        let _ = fs::remove_file(&path);
        written.is_ok()
    }

    fn moved_bytes(&mut self, key: &RecordingKey) -> Option<u64> {
        decode_length(&fs::read(self.path(key, MOVED_EXTENSION)).ok()?)
    }

    fn mark_moved(&mut self, key: &RecordingKey, bytes: u64) -> io::Result<()> {
        replace_file(&self.path(key, MOVED_EXTENSION), &encode_length(bytes))
    }

    fn unmark_moved(&mut self, key: &RecordingKey) -> io::Result<()> {
        remove_if_there(&self.path(key, MOVED_EXTENSION))
    }

    fn remove_copy(&mut self, key: &RecordingKey) -> io::Result<()> {
        self.open.remove(key);
        for extension in [MAP_EXTENSION, PARTIAL_EXTENSION, WHOLE_EXTENSION] {
            remove_if_there(&self.path(key, extension))?;
        }
        Ok(())
    }

    fn leaving(&mut self) -> Vec<(RecordingKey, u64)> {
        let mut leaving = Vec::new();
        for owner in fs::read_dir(&self.directory)
            .into_iter()
            .flatten()
            .flatten()
        {
            let Some(owner_key) = owner_of(&owner.file_name()) else {
                continue;
            };
            for file in fs::read_dir(owner.path()).into_iter().flatten().flatten() {
                let path = file.path();
                let id = path
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .and_then(RecordingId::from_hex);
                // A damaged request is not one: the archive writes it again.
                if path.extension() == Some(OsStr::new(LEAVING_EXTENSION))
                    && let Some(id) = id
                    && let Some(bytes) = fs::read(&path).ok().and_then(|file| decode_length(&file))
                {
                    leaving.push((
                        RecordingKey {
                            owner: owner_key,
                            id,
                        },
                        bytes,
                    ));
                }
            }
        }
        leaving
    }

    fn forget_leaving(&mut self, key: &RecordingKey) -> io::Result<()> {
        remove_if_there(&self.path(key, LEAVING_EXTENSION))
    }

    fn release(&mut self, key: &RecordingKey) {
        self.open.remove(key);
    }
}

/// Whose recordings the directory `name` holds; `None` if it is not one of ours.
#[allow(clippy::option_option)] // `None` inside: boxes that proved no key
fn owner_of(name: &OsStr) -> Option<Option<PublicKey>> {
    let name = name.to_str()?;
    if name == PLAINTEXT_DIRECTORY {
        Some(None)
    } else {
        PublicKey::from_hex(name).map(Some)
    }
}
