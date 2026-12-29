//! The secret that lets anybody stream to a channel.

use core::fmt;

/// The secret that lets anybody stream to a channel: never shown, not even while debugging.
#[derive(Clone, PartialEq, Eq)]
pub struct StreamKey(String);

const HIDDEN: &str = "(hidden key)";

impl StreamKey {
    /// `None` when it cannot be one: empty, or holding a space or something that is not printed.
    #[must_use]
    pub fn new(key: &str) -> Option<Self> {
        let possible = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_graphic());
        possible.then(|| Self(key.to_owned()))
    }

    pub(super) fn secret(&self) -> &str {
        &self.0
    }

    /// `text`, said by a server, without the key it may repeat.
    pub(super) fn hide_in(&self, text: &str) -> String {
        text.replace(&self.0, HIDDEN)
    }
}

impl fmt::Debug for StreamKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(HIDDEN)
    }
}
