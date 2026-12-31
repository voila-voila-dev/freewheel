//! The recordings' second copy (M2 step 7, `docs/technical/plans/m2.md`, "Recordings").
//!
//! `freewheel-receiver` keeps what the boxes send on the server's disk. Once a recording is whole there,
//! [`Archiver`] copies it to a separate storage, checks it there by SHA-256 and, some days later, checks it again and
//! asks the receiver to let its own copy go. Whatever fails, and whenever, the server's copy stays until the
//! storage has proved it has the same bytes. Nothing is ever deleted on the storage.

mod archive_proof;
mod archive_settings;
mod archive_storage;
mod archiver;
mod copy_directory;
mod local_copies;
mod local_copy;
mod open_ssh_storage;
mod recording_names;
mod sha256_digest;
mod storage_name;

pub use archive_proof::ArchiveProof;
pub use archive_settings::{
    ArchiveSettings, DEFAULT_KEEP_LOCAL, DEFAULT_PERIOD, DEFAULT_PORT, DEFAULT_SETTLE,
    DEFAULT_STORAGE_DIRECTORY, HOST_VARIABLE, KEEP_LOCAL_VARIABLE, KEY_VARIABLE,
    KNOWN_HOSTS_VARIABLE, NAMES_DIRECTORY_VARIABLE, PERIOD_VARIABLE, PORT_VARIABLE,
    SETTLE_VARIABLE, STORAGE_DIRECTORY_VARIABLE, StorageAccess, USER_VARIABLE,
};
pub use archive_storage::ArchiveStorage;
pub use archiver::{Archiver, PARTIAL_SUFFIX};
pub use copy_directory::CopyDirectory;
pub use local_copies::LocalCopies;
pub use local_copy::LocalCopy;
pub use open_ssh_storage::OpenSshStorage;
pub use recording_names::RecordingNames;
pub use sha256_digest::Sha256Digest;
pub use storage_name::{MOST_SAME_NAMES, StorageName};
