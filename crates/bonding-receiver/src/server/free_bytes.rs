//! How much room a disk has left.

use std::io;
use std::path::Path;

/// Bytes a program without privileges may still write on the disk that holds `path`.
///
/// # Errors
/// The system does not say.
pub fn free_bytes(path: &Path) -> io::Result<u64> {
    let disk = rustix::fs::statvfs(path)?;
    Ok(disk.f_bavail.saturating_mul(disk.f_frsize))
}
