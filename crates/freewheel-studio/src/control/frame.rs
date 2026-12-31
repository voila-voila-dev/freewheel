//! What travels on the control socket: a kind, a length, bytes.

use std::io::{self, Read};
use std::sync::Arc;

/// The longest thing somebody may ask: an event with its texts.
pub const LONGEST_REQUEST_BYTES: usize = 64 * 1024;

const JSON: u8 = b'j';
const PREVIEW: u8 = b'p';

/// One message, ready for every connection.
#[derive(Debug, Clone)]
pub struct Frame(Arc<[u8]>);

impl Frame {
    /// A JSON document.
    #[must_use]
    pub fn json(text: &str) -> Self {
        Self::new(JSON, &[text.as_bytes()])
    }

    /// The preview of what `name` says, `outputs/<id>` or `cameras/<id>`: the length of the name on one byte,
    /// the name, a JPEG file.
    #[must_use]
    pub fn preview(name: &str, jpeg: &[u8]) -> Self {
        let length = u8::try_from(name.len()).unwrap_or(u8::MAX);
        let name = name.as_bytes().get(..usize::from(length));
        Self::new(PREVIEW, &[&[length], name.unwrap_or_default(), jpeg])
    }

    /// As it travels.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn new(kind: u8, parts: &[&[u8]]) -> Self {
        let length: usize = parts.iter().map(|part| part.len()).sum();
        let length = u32::try_from(length).unwrap_or(u32::MAX).to_be_bytes();
        let mut bytes = vec![kind];
        bytes.extend_from_slice(&length);
        for part in parts {
            bytes.extend_from_slice(part);
        }
        Self(bytes.into())
    }
}

/// The next JSON document asked; `None` when the caller left.
///
/// # Errors
/// The connection broke, or what comes is not a request.
pub fn read_frame(from: &mut impl Read) -> io::Result<Option<String>> {
    let mut head = [0; 5];
    match from.read_exact(&mut head) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        read => read?,
    }
    let wrong = |problem| io::Error::new(io::ErrorKind::InvalidData, problem);
    let [kind, length @ ..] = head;
    let length = usize::try_from(u32::from_be_bytes(length)).unwrap_or(usize::MAX);
    if kind != JSON || length > LONGEST_REQUEST_BYTES {
        return Err(wrong("not a request"));
    }
    let mut text = vec![0; length];
    from.read_exact(&mut text)?;
    String::from_utf8(text)
        .map(Some)
        .map_err(|_| wrong("not a text"))
}
