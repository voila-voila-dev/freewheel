//! A file that holds one secret.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::ConfigError;

/// Reading or writing by the group or by anybody.
const OTHERS: u32 = 0o077;

/// What the file holds, without the end of its line. It must be for its owner only; no error says
/// what is in it.
pub(super) fn read_secret(file: &Path) -> Result<String, ConfigError> {
    let wrong = |error| ConfigError::new(file, format!("cannot be read: {error}"));
    let mode = std::fs::metadata(file).map_err(wrong)?.permissions().mode();
    if mode & OTHERS != 0 {
        return Err(ConfigError::new(
            file,
            "can be read by others: it holds a secret (chmod 600)",
        ));
    }
    let text = std::fs::read_to_string(file).map_err(wrong)?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}
