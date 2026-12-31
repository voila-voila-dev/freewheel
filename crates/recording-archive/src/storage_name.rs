//! What a recording is called on the storage.

use bonding_protocol::freewheel::RecordingId;

/// Files of one recording under one name at most: more than that is a storage that damages all it is given.
pub const MOST_SAME_NAMES: usize = 20;
/// Characters kept of a name, its extension aside: any file system takes the whole.
const STEM_CHARACTERS: usize = 100;
/// Characters of an extension at most; longer, it is part of the name.
const EXTENSION_CHARACTERS: usize = 10;
/// Digits of the id in the name: enough to find the recording, and to tell apart two that a camera gave one name.
const ID_DIGITS: usize = 8;
/// What a recording whose real name is not known ends with.
const NAMELESS_EXTENSION: &str = "recording";

/// The file names a recording may have on the storage: its real one with the beginning of its id
/// (`ride.3f2a9c01.ts`), then the same with a number, should the first be taken by other bytes (`ride.3f2a9c01-2.ts`).
///
/// Only letters, digits, `.`, `_` and `-`: whatever a box says, a name is never read as an option, a path or a
/// command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageName {
    stem: String,
    extension: String,
}

impl StorageName {
    /// The names of `id`, called `real_name` on the box; its whole id when that is not known.
    #[must_use]
    pub fn new(id: RecordingId, real_name: Option<&str>) -> Self {
        let id = id.to_string();
        let Some(real_name) = real_name else {
            return Self {
                stem: id,
                extension: NAMELESS_EXTENSION.to_owned(),
            };
        };
        let (stem, extension) = real_name
            .rsplit_once('.')
            .filter(|(_, extension)| {
                (1..=EXTENSION_CHARACTERS).contains(&extension.len())
                    && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
            .unwrap_or((real_name, NAMELESS_EXTENSION));
        let stem: String = stem
            .chars()
            .map(|character| match character {
                'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '_' | '-' => character,
                _ => '-',
            })
            .skip_while(|character| matches!(character, '.' | '-'))
            .take(STEM_CHARACTERS)
            .collect();
        let separator = if stem.is_empty() { "" } else { "." };
        Self {
            stem: format!("{stem}{separator}{}", id.get(..ID_DIGITS).unwrap_or(&id)),
            extension: extension.to_owned(),
        }
    }

    /// The names to try, in order.
    pub fn candidates(&self) -> impl Iterator<Item = String> + '_ {
        let Self { stem, extension } = self;
        (1..=MOST_SAME_NAMES).map(move |number| {
            if number == 1 {
                format!("{stem}.{extension}")
            } else {
                format!("{stem}-{number}.{extension}")
            }
        })
    }

    /// `file_name` is one of them.
    #[must_use]
    pub fn includes(&self, file_name: &str) -> bool {
        self.candidates().any(|candidate| candidate == file_name)
    }
}
