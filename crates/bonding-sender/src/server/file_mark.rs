//! What tells a file from another, whatever its name.

use std::fmt;
use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;
use std::time::UNIX_EPOCH;

/// A file's inode, and its creation time (inodes are used again) where the file system has one.
/// Renaming the file keeps it; another file that takes its name has another. As text,
/// `<inode>-<creation time in nanoseconds>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileMark {
    inode: u64,
    created_ns: u128,
}

impl FileMark {
    /// The mark of the file `metadata` describes.
    #[must_use]
    pub fn of(metadata: &Metadata) -> Self {
        Self {
            inode: metadata.ino(),
            created_ns: metadata
                .created()
                .ok()
                .and_then(|created| created.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_nanos()),
        }
    }
}

impl fmt::Display for FileMark {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{}", self.inode, self.created_ns)
    }
}
