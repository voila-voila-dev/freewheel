//! The name programs use for a thing of a show.

use core::fmt;
use std::sync::Arc;

use crate::json::{Fields, JsonError};

/// An identifier: 1 to 64 lower-case letters, digits and dashes. What people read is a name apart,
/// which can change. Copying one allocates nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Id(Arc<str>);

const LONGEST: usize = 64;
const RULE: &str = "must be 1 to 64 lower-case letters, digits and dashes";

impl Id {
    /// `None` if `text` is not an identifier.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
        ((1..=LONGEST).contains(&text.len()) && text.bytes().all(allowed))
            .then(|| Self(text.into()))
    }

    /// The identifier's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn read(fields: &mut Fields, name: &str) -> Result<Self, JsonError> {
        let text = fields.text(name)?;
        Self::new(&text).ok_or_else(|| fields.error(name, RULE))
    }

    /// Reads one that is not a field's value: the name of a field, an element of a list.
    pub(crate) fn read_text(text: &str, place: &str) -> Result<Self, JsonError> {
        Self::new(text).ok_or_else(|| JsonError::new(place, RULE))
    }
}

impl fmt::Display for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
