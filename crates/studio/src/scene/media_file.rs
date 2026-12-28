//! A file of the show.

use core::fmt;
use std::sync::Arc;

use crate::json::{Fields, JsonError};

/// The name of a file in the studio's media folder: never a path, which could lead out of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaFile(Arc<str>);

pub(crate) const FILE_RULE: &str = "must be the name of a file in the media folder";

impl MediaFile {
    /// `None` if `name` is not the plain name of a file.
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        let plain = !name.is_empty()
            && !name.starts_with('.')
            && !name.contains(['/', '\\'])
            && !name.contains(char::is_control);
        plain.then(|| Self(name.into()))
    }

    /// The file's name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn read(fields: &mut Fields) -> Result<Self, JsonError> {
        let name = fields.text("file")?;
        Self::new(&name).ok_or_else(|| fields.error("file", FILE_RULE))
    }
}

impl fmt::Display for MediaFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
