//! [`RecordingDisk`] on files.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use crate::recording::{LoadedCopy, RecordingDisk, RecordingKey};

/// Where the copies of boxes that proved no key go (`FREEWHEEL_PLAINTEXT=1`).
const PLAINTEXT_DIRECTORY: &str = "plaintext";
/// A copy still being received.
const PARTIAL_EXTENSION: &str = "partial";
/// A copy that is whole.
const WHOLE_EXTENSION: &str = "recording";
/// A copy's map.
const MAP_EXTENSION: &str = "map";
/// The file written to find out whether a full disk has room again.
const PROBE_NAME: &str = ".room";
/// How much room is enough to go on: a few seconds of upload.
const PROBE_BYTES: usize = 4 * 1024 * 1024;

/// The files of one directory: `<box public key>/<recording id>.partial`, renamed `.recording`
/// once whole, and `.map` beside it.
#[derive(Debug)]
pub struct FileDisk {
    directory: PathBuf,
    open: HashMap<RecordingKey, File>,
}

impl FileDisk {
    /// The files of `directory`, created if needed.
    ///
    /// # Errors
    /// It cannot be created.
    pub fn new(directory: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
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
        let path = self.path(key, MAP_EXTENSION);
        let next = path.with_extension("map.next");
        let mut file = File::create(&next)?;
        file.write_all(map)?;
        file.sync_all()?;
        fs::rename(&next, &path)?;
        // The directory: the map's new name, and the copy's own if it was just created.
        sync_directory(&self.owner_directory(key))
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
        let path = self.directory.join(PROBE_NAME);
        let written = File::create(&path).and_then(|mut file| {
            file.write_all(&vec![0; PROBE_BYTES])?;
            file.sync_all()
        });
        let _ = fs::remove_file(&path);
        written.is_ok()
    }

    fn release(&mut self, key: &RecordingKey) {
        self.open.remove(key);
    }
}

/// Returns once the names in `directory` would survive a power cut.
fn sync_directory(directory: &Path) -> io::Result<()> {
    File::open(directory)?.sync_all()
}
