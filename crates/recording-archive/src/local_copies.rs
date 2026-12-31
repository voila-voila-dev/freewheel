//! The port between the archiver and the recordings on the server's disk.

use std::io;
use std::path::PathBuf;

use super::archive_proof::ArchiveProof;
use super::local_copy::LocalCopy;
use super::sha256_digest::Sha256Digest;

/// What [`Archiver`](super::Archiver) needs from the server's disk. It only reads the copies: the receiver alone
/// changes and deletes them. What is kept beside a copy is written whole or not at all, and survives a power cut.
pub trait LocalCopies {
    /// The whole copies nobody asked to leave yet, those written first coming first.
    ///
    /// # Errors
    /// The disk cannot be read.
    fn whole_copies(&mut self) -> io::Result<Vec<LocalCopy>>;

    /// Where the copy is, for the storage to read it.
    fn path(&self, copy: &LocalCopy) -> PathBuf;

    /// The digest of what the disk holds of the copy now, and its length now.
    ///
    /// # Errors
    /// It cannot be read whole.
    fn sha256(&mut self, copy: &LocalCopy) -> io::Result<(Sha256Digest, u64)>;

    /// The copy's real name, if one was kept.
    fn name(&mut self, copy: &LocalCopy) -> Option<String>;

    /// Keeps the copy's real name: the box may be out of reach when it is needed.
    ///
    /// # Errors
    /// It may not be kept.
    fn keep_name(&mut self, copy: &LocalCopy, name: &str) -> io::Result<()>;

    /// The proof kept for the copy.
    fn proof(&mut self, copy: &LocalCopy) -> Option<ArchiveProof>;

    /// Keeps the proof that the storage has the copy.
    ///
    /// # Errors
    /// The one before may still be there.
    fn keep_proof(&mut self, copy: &LocalCopy, proof: &ArchiveProof) -> io::Result<()>;

    /// The storage no longer has the copy.
    ///
    /// # Errors
    /// The proof may still be there.
    fn forget_proof(&mut self, copy: &LocalCopy) -> io::Result<()>;

    /// Asks the receiver to let the copy go. It does if the copy is still whole, and that long.
    ///
    /// # Errors
    /// The request may not be there.
    fn ask_to_leave(&mut self, copy: &LocalCopy) -> io::Result<()>;
}
