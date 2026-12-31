//! [`LocalCopies`] in the directory of `freewheel-receiver`.

use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use bonding_protocol::freewheel::RecordingId;
use bonding_receiver::recording::{decode_length, encode_length};
use bonding_receiver::server::{
    LEAVING_EXTENSION, MOVED_EXTENSION, WHOLE_EXTENSION, remove_if_there, replace_file,
};

use super::archive_proof::ArchiveProof;
use super::local_copies::LocalCopies;
use super::local_copy::LocalCopy;
use super::sha256_digest::Sha256Digest;

/// A copy's [`ArchiveProof`]. It stays once the copy has left: it says where the recording is.
const PROOF_EXTENSION: &str = "archived";
/// A copy's real name.
const NAME_EXTENSION: &str = "name";
/// Held while an archiver runs: two would write the same files on the storage.
const LOCK_NAME: &str = ".archiver.lock";

/// The copies in `<directory>/<box public key>/`, and beside them the archiver's own files: `<recording id>.archived`,
/// `.name`, and the `.leaving` the receiver answers to.
#[derive(Debug)]
pub struct CopyDirectory {
    directory: PathBuf,
    _lock: File,
}

impl CopyDirectory {
    /// The copies in `directory`, created if needed, for this archiver alone.
    ///
    /// # Errors
    /// Another archiver runs ([`io::ErrorKind::WouldBlock`]), or the directory cannot be written.
    pub fn open(directory: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&directory)?;
        let lock = File::create(directory.join(LOCK_NAME))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                "another archiver works on this directory",
            ),
            TryLockError::Error(error) => error,
        })?;
        Ok(Self {
            directory,
            _lock: lock,
        })
    }

    fn beside(&self, copy: &LocalCopy, extension: &str) -> PathBuf {
        self.directory
            .join(&copy.owner)
            .join(format!("{}.{extension}", copy.id))
    }
}

impl LocalCopies for CopyDirectory {
    fn whole_copies(&mut self) -> io::Result<Vec<LocalCopy>> {
        let mut copies = Vec::new();
        for owner in fs::read_dir(&self.directory)? {
            let owner = owner?;
            let Ok(name) = owner.file_name().into_string() else {
                continue;
            };
            // The receiver's directories: a key, or `plaintext`.
            if name.bytes().all(|byte| byte.is_ascii_alphanumeric()) && owner.path().is_dir() {
                for file in fs::read_dir(owner.path())? {
                    copies.extend(whole_copy(&name, &file?.path()));
                }
            }
        }
        copies.sort_by_key(|copy| (copy.written_at, copy.id));
        Ok(copies)
    }

    fn path(&self, copy: &LocalCopy) -> PathBuf {
        self.beside(copy, WHOLE_EXTENSION)
    }

    fn sha256(&mut self, copy: &LocalCopy) -> io::Result<(Sha256Digest, u64)> {
        Sha256Digest::of_file(&self.path(copy))
    }

    fn name(&mut self, copy: &LocalCopy) -> Option<String> {
        fs::read_to_string(self.beside(copy, NAME_EXTENSION)).ok()
    }

    fn keep_name(&mut self, copy: &LocalCopy, name: &str) -> io::Result<()> {
        replace_file(&self.beside(copy, NAME_EXTENSION), name.as_bytes())
    }

    fn proof(&mut self, copy: &LocalCopy) -> Option<ArchiveProof> {
        ArchiveProof::parse(&fs::read_to_string(self.beside(copy, PROOF_EXTENSION)).ok()?)
    }

    fn keep_proof(&mut self, copy: &LocalCopy, proof: &ArchiveProof) -> io::Result<()> {
        replace_file(
            &self.beside(copy, PROOF_EXTENSION),
            proof.to_string().as_bytes(),
        )
    }

    fn forget_proof(&mut self, copy: &LocalCopy) -> io::Result<()> {
        remove_if_there(&self.beside(copy, PROOF_EXTENSION))
    }

    fn ask_to_leave(&mut self, copy: &LocalCopy) -> io::Result<()> {
        replace_file(
            &self.beside(copy, LEAVING_EXTENSION),
            &encode_length(copy.bytes),
        )
    }
}

/// The copy at `path`, if it is a whole one that nobody asked to leave.
fn whole_copy(owner: &str, path: &Path) -> Option<LocalCopy> {
    if path.extension() != Some(OsStr::new(WHOLE_EXTENSION)) {
        return None;
    }
    let id = RecordingId::from_hex(path.file_stem()?.to_str()?)?;
    // It may change name at any moment: the box sends more of it.
    let metadata = fs::metadata(path).ok()?;
    let bytes = metadata.len();
    let asked = fs::read(path.with_extension(LEAVING_EXTENSION))
        .ok()
        .and_then(|request| decode_length(&request))
        == Some(bytes);
    if asked || path.with_extension(MOVED_EXTENSION).exists() {
        return None;
    }
    Some(LocalCopy {
        owner: owner.to_owned(),
        id,
        bytes,
        written_at: metadata.modified().ok()?,
    })
}
