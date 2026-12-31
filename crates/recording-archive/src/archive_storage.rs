//! The port between the archiver and the separate storage.

use std::io;
use std::path::Path;

use super::sha256_digest::Sha256Digest;

/// What [`Archiver`](super::Archiver) needs from the storage. A path is `<owner>/<file name>`, of letters, digits,
/// `.`, `_` and `-`. Nothing here deletes.
///
/// Any call may fail, or leave its work half done. A failure of kind [`io::ErrorKind::NotConnected`] says the storage
/// cannot be reached at all: no use asking it anything else for now.
pub trait ArchiveStorage {
    /// The length of the file at `path`; `None` only if the storage says there is none.
    ///
    /// # Errors
    /// The storage did not say.
    fn length(&mut self, path: &str) -> io::Result<Option<u64>>;

    /// The digest of the file at `path`, computed there from what the storage holds, never from what was sent.
    ///
    /// # Errors
    /// The storage did not say.
    fn sha256(&mut self, path: &str) -> io::Result<Sha256Digest>;

    /// Writes the file `local` at `path`, in place of an unfinished one.
    ///
    /// # Errors
    /// The file at `path` may be missing, or unfinished.
    fn upload(&mut self, local: &Path, path: &str) -> io::Result<()>;

    /// Writes what the unfinished file at `path` misses of `local`.
    ///
    /// # Errors
    /// The file at `path` may still be unfinished.
    fn resume(&mut self, local: &Path, path: &str) -> io::Result<()>;

    /// Gives the file at `from` the path `to`, which must be free.
    ///
    /// # Errors
    /// The file has one path or the other.
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
}
