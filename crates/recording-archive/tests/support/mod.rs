//! A storage in memory that fails as told, and a server that can die between any two operations.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use recording_archive::{ArchiveProof, ArchiveStorage, LocalCopies, LocalCopy, Sha256Digest};

/// Operations left before the server dies, shared by all it does; `None`: it does not.
pub type OperationsLeft = Rc<Cell<Option<usize>>>;

/// Counts one operation; fails once the server is dead.
fn operate(left: &OperationsLeft) -> io::Result<()> {
    match left.get() {
        Some(0) => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "the server died",
        )),
        Some(operations) => {
            left.set(Some(operations - 1));
            Ok(())
        }
        None => Ok(()),
    }
}

/// What the storage holds, and what goes wrong with it.
#[derive(Default)]
pub struct MemoryStorage {
    /// Every file, by its path.
    pub files: BTreeMap<String, Vec<u8>>,
    /// It cannot be reached.
    pub down: bool,
    /// Each of the next this many uploads is cut half way, the connection lost.
    pub cut_uploads: usize,
    /// Each of the next this many uploads has a byte changed on its way.
    pub damaged_uploads: usize,
    /// Uploads that began.
    pub uploads: usize,
    /// Bytes that were sent.
    pub bytes_sent: usize,
}

impl MemoryStorage {
    fn reach(&self) -> io::Result<()> {
        if self.down {
            Err(io::Error::new(io::ErrorKind::NotConnected, "down"))
        } else {
            Ok(())
        }
    }

    fn write(&mut self, local: &Path, path: &str, from: usize) -> io::Result<()> {
        self.reach()?;
        self.uploads += 1;
        assert!(
            path.ends_with(".partial"),
            "{path} has its final name: never written again"
        );
        let bytes = std::fs::read(local)?;
        let file = self.files.entry(path.to_owned()).or_default();
        file.truncate(from);
        let mut sent = bytes.get(from..).unwrap_or_default().to_vec();
        if self.cut_uploads > 0 {
            self.cut_uploads -= 1;
            sent.truncate(sent.len() / 2);
            self.bytes_sent += sent.len();
            file.extend(sent);
            return Err(io::Error::new(io::ErrorKind::NotConnected, "cut"));
        }
        if self.damaged_uploads > 0 {
            self.damaged_uploads -= 1;
            if let Some(byte) = sent.last_mut() {
                *byte ^= 1;
            }
        }
        self.bytes_sent += sent.len();
        file.extend(sent);
        Ok(())
    }
}

impl ArchiveStorage for MemoryStorage {
    fn length(&mut self, path: &str) -> io::Result<Option<u64>> {
        self.reach()?;
        Ok(self.files.get(path).map(|file| file.len() as u64))
    }

    fn sha256(&mut self, path: &str) -> io::Result<Sha256Digest> {
        self.reach()?;
        let file = self.files.get(path).ok_or(io::ErrorKind::NotFound)?;
        Ok(Sha256Digest::of(file))
    }

    fn upload(&mut self, local: &Path, path: &str) -> io::Result<()> {
        self.write(local, path, 0)
    }

    fn resume(&mut self, local: &Path, path: &str) -> io::Result<()> {
        let there = self.files.get(path).map_or(0, Vec::len);
        self.write(local, path, there)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.reach()?;
        assert!(!self.files.contains_key(to), "{to} is taken");
        let file = self.files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        self.files.insert(to.to_owned(), file);
        Ok(())
    }
}

/// The storage and the disk of a server that dies once `left` is over. Before its last operation is done, or after:
/// dying between two operations covers both, each being whole or not at all, uploads aside, which
/// [`MemoryStorage::cut_uploads`] cuts.
pub struct Dying<T> {
    pub inner: T,
    pub left: OperationsLeft,
}

impl<S: ArchiveStorage> ArchiveStorage for Dying<S> {
    fn length(&mut self, path: &str) -> io::Result<Option<u64>> {
        operate(&self.left)?;
        self.inner.length(path)
    }

    fn sha256(&mut self, path: &str) -> io::Result<Sha256Digest> {
        operate(&self.left)?;
        self.inner.sha256(path)
    }

    fn upload(&mut self, local: &Path, path: &str) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.upload(local, path)
    }

    fn resume(&mut self, local: &Path, path: &str) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.resume(local, path)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.rename(from, to)
    }
}

impl<L: LocalCopies> LocalCopies for Dying<L> {
    fn whole_copies(&mut self) -> io::Result<Vec<LocalCopy>> {
        self.inner.whole_copies()
    }

    fn path(&self, copy: &LocalCopy) -> PathBuf {
        self.inner.path(copy)
    }

    fn sha256(&mut self, copy: &LocalCopy) -> io::Result<(Sha256Digest, u64)> {
        self.inner.sha256(copy)
    }

    fn name(&mut self, copy: &LocalCopy) -> Option<String> {
        self.inner.name(copy)
    }

    fn keep_name(&mut self, copy: &LocalCopy, name: &str) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.keep_name(copy, name)
    }

    fn proof(&mut self, copy: &LocalCopy) -> Option<ArchiveProof> {
        self.inner.proof(copy)
    }

    fn keep_proof(&mut self, copy: &LocalCopy, proof: &ArchiveProof) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.keep_proof(copy, proof)
    }

    fn forget_proof(&mut self, copy: &LocalCopy) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.forget_proof(copy)
    }

    fn ask_to_leave(&mut self, copy: &LocalCopy) -> io::Result<()> {
        operate(&self.left)?;
        self.inner.ask_to_leave(copy)
    }
}
