//! What becomes of a recording once the server has it whole.

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::archive_proof::ArchiveProof;
use super::archive_storage::ArchiveStorage;
use super::local_copies::LocalCopies;
use super::local_copy::LocalCopy;
use super::recording_names::RecordingNames;
use super::sha256_digest::Sha256Digest;
use super::storage_name::StorageName;

/// After the name of a file the storage does not have whole, or not checked yet. Such a file is the only one ever
/// written again.
pub const PARTIAL_SUFFIX: &str = ".partial";

/// Archives the recordings of a disk ([`LocalCopies`]) on a storage ([`ArchiveStorage`]), one at a time.
///
/// Nothing is remembered from one [`pass`](Self::pass) to the next but what is on the disk and on the storage: a crash
/// at any moment is a pass that ended early. Two rules hold at all times. A file has its final name on the storage
/// only once its digest there is the server's copy's; a file with its final name is never written again. The server's copy
/// is asked to leave only just after the storage gave that digest again.
#[derive(Debug)]
pub struct Archiver<L, S> {
    copies: L,
    storage: S,
    names: RecordingNames,
    settle: Duration,
    keep_local: Duration,
}

impl<L: LocalCopies, S: ArchiveStorage> Archiver<L, S> {
    /// Archives `copies` on `storage` under the names in `names`: each one when nothing was written to it for `settle`,
    /// then keeps the server's copy for `keep_local`.
    pub const fn new(
        copies: L,
        storage: S,
        names: RecordingNames,
        settle: Duration,
        keep_local: Duration,
    ) -> Self {
        Self {
            copies,
            storage,
            names,
            settle,
            keep_local,
        }
    }

    /// Does what can be done now for every recording, `clock` giving the time of day. Calls `report` with a sentence for whatever happened, and for
    /// whatever failed: it is tried again at the next pass, and does not hold the other recordings, unless the
    /// storage cannot be reached.
    ///
    /// # Errors
    /// The server's disk cannot be read, or the storage cannot be reached ([`io::ErrorKind::NotConnected`]).
    pub fn pass(
        &mut self,
        clock: impl Fn() -> SystemTime,
        mut report: impl FnMut(&str),
    ) -> io::Result<()> {
        for copy in self.copies.whole_copies()? {
            match self.tend(&copy, &clock, &mut report) {
                Err(error) if error.kind() == io::ErrorKind::NotConnected => return Err(error),
                Err(error) => report(&format!("{}: {error}", copy.id)),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    fn tend(
        &mut self,
        copy: &LocalCopy,
        clock: &impl Fn() -> SystemTime,
        report: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        if clock().duration_since(copy.written_at).unwrap_or_default() < self.settle {
            return Ok(());
        }
        let name = self.name(copy)?;
        let names = StorageName::new(copy.id, name.as_deref());
        // A proof for another length is one for what the recording was before it grew.
        let proof = self
            .copies
            .proof(copy)
            .filter(|proof| proof.bytes == copy.bytes);
        let Some(proof) = proof else {
            return self.archive(copy, &names, clock, report);
        };
        if name.is_some() && !names.includes(&proof.stored_as) {
            // Its real name came, or changed.
            let stored_as = self.store(copy, proof.sha256, &names, Some(&proof.stored_as))?;
            report(&format!(
                "{}: {} is now {stored_as} on the storage",
                copy.id, proof.stored_as
            ));
            let renamed = ArchiveProof { stored_as, ..proof };
            return self.copies.keep_proof(copy, &renamed);
        }
        if proof.age(clock()) >= self.keep_local {
            return self.let_go(copy, &proof, report);
        }
        Ok(())
    }

    /// What the box calls the copy: what it says now, else what it said last.
    fn name(&mut self, copy: &LocalCopy) -> io::Result<Option<String>> {
        let kept = self.copies.name(copy);
        let Some(said) = self.names.get(&copy.owner, copy.id) else {
            return Ok(kept);
        };
        if kept.as_ref() != Some(&said) {
            self.copies.keep_name(copy, &said)?;
        }
        Ok(Some(said))
    }

    /// Puts the copy on the storage, and keeps the proof once it is there.
    fn archive(
        &mut self,
        copy: &LocalCopy,
        names: &StorageName,
        clock: &impl Fn() -> SystemTime,
        report: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        let (sha256, bytes) = self.copies.sha256(copy)?;
        if bytes != copy.bytes {
            // The box sends more of it: the next pass sees it as it is then.
            return Ok(());
        }
        let stored_as = self.store(copy, sha256, names, None)?;
        let proof = ArchiveProof {
            bytes,
            sha256,
            stored_as,
            verified_at_s: clock()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };
        self.copies.keep_proof(copy, &proof)?;
        report(&format!(
            "{}: on the storage as {}, {bytes} bytes, checked",
            copy.id, proof.stored_as
        ));
        Ok(())
    }

    /// The first of `names` that holds the copy's bytes on the storage, or is free and then does. The bytes come from
    /// the file named `previous`, if it is still there, else from the server's copy.
    fn store(
        &mut self,
        copy: &LocalCopy,
        sha256: Sha256Digest,
        names: &StorageName,
        previous: Option<&str>,
    ) -> io::Result<String> {
        for name in names.candidates() {
            let path = format!("{}/{name}", copy.owner);
            match self.storage.length(&path)? {
                // An earlier pass ended before it could write it down.
                Some(bytes) if bytes == copy.bytes && self.storage.sha256(&path)? == sha256 => {
                    return Ok(name);
                }
                // Other bytes, once checked: what the recording was before it grew, or a copy that rotted since. They stay.
                Some(_) => {}
                None => {
                    let from = match previous {
                        Some(previous) => format!("{}/{previous}", copy.owner),
                        None => String::new(),
                    };
                    let from =
                        if previous.is_some() && self.storage.length(&from)? == Some(copy.bytes) {
                            from
                        } else {
                            let partial = format!("{path}{PARTIAL_SUFFIX}");
                            self.upload(copy, sha256, &partial)?;
                            partial
                        };
                    self.storage.rename(&from, &path)?;
                    return if self.storage.length(&path)? == Some(copy.bytes) {
                        Ok(name)
                    } else {
                        Err(io::Error::other(format!(
                            "the storage does not have {name} after renaming it"
                        )))
                    };
                }
            }
        }
        Err(io::Error::other(
            "every name it could have on the storage is taken by other bytes",
        ))
    }

    /// Fills the file at `partial` with the copy's bytes, going on from what is there, and checks it there.
    fn upload(&mut self, copy: &LocalCopy, sha256: Sha256Digest, partial: &str) -> io::Result<()> {
        let local = self.copies.path(copy);
        let there = self.storage.length(partial)?;
        match there {
            Some(bytes) if bytes == copy.bytes => {}
            Some(bytes) if bytes < copy.bytes => self.storage.resume(&local, partial)?,
            _ => self.storage.upload(&local, partial)?,
        }
        if self.storage.sha256(partial)? == sha256 {
            return Ok(());
        }
        if there.is_some() {
            // What was there was not the beginning of this copy.
            self.storage.upload(&local, partial)?;
            if self.storage.sha256(partial)? == sha256 {
                return Ok(());
            }
        }
        Err(io::Error::other(
            "damaged on its way to the storage, or there: it goes again",
        ))
    }

    /// The copy has been here long enough: it may leave if the storage still has it.
    fn let_go(
        &mut self,
        copy: &LocalCopy,
        proof: &ArchiveProof,
        report: &mut impl FnMut(&str),
    ) -> io::Result<()> {
        let path = format!("{}/{}", copy.owner, proof.stored_as);
        if self.storage.length(&path)? == Some(copy.bytes)
            && self.storage.sha256(&path)? == proof.sha256
        {
            self.copies.ask_to_leave(copy)?;
            report(&format!(
                "{}: checked again on the storage as {}, the server's copy may go",
                copy.id, proof.stored_as
            ));
        } else {
            self.copies.forget_proof(copy)?;
            report(&format!(
                "{}: {} is damaged or gone on the storage, the server's copy goes there again",
                copy.id, proof.stored_as
            ));
        }
        Ok(())
    }

    /// The storage.
    pub const fn storage_mut(&mut self) -> &mut S {
        &mut self.storage
    }
}
