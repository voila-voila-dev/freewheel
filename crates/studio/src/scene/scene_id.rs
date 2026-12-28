//! The name programs use for a scene.

use core::fmt;

/// A scene's identifier: 1 to 64 lower-case letters, digits and dashes. Its name can change, not this.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SceneId(String);

const LONGEST: usize = 64;

impl SceneId {
    /// `None` if `text` is not an identifier.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
        ((1..=LONGEST).contains(&text.len()) && text.bytes().all(allowed))
            .then(|| Self(text.to_owned()))
    }

    /// The identifier's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SceneId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
