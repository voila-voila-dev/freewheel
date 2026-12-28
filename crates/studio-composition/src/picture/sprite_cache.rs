//! The sprites of an output, kept as long as what they show stays the same.

use studio::scene::MediaFile;

use super::sprite::Sprite;

/// What a sprite shows, besides what its layer says once for all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content<'a> {
    /// Nothing else.
    Fixed,
    /// A picture a value names.
    File(&'a MediaFile),
    /// A text.
    Text(&'a str),
}

#[derive(Debug)]
enum Kept {
    Fixed,
    File(MediaFile),
    Text(String),
}

#[derive(Debug)]
struct Entry {
    /// A scene and a layer of it, by their places.
    layer: [usize; 2],
    kept: Kept,
    /// The last picture it was laid on.
    used: u64,
    sprite: Sprite,
}

/// While a scene leaves and the same one comes with other values, each layer has two contents.
#[derive(Debug, Default)]
pub struct SpriteCache {
    entries: Vec<Entry>,
}

impl Kept {
    fn is(&self, content: &Content<'_>) -> bool {
        match (self, content) {
            (Self::Fixed, Content::Fixed) => true,
            (Self::File(kept), Content::File(file)) => kept == *file,
            (Self::Text(kept), Content::Text(text)) => kept == text,
            _ => false,
        }
    }
}

impl SpriteCache {
    /// The sprite of a layer with this content, made if it is not there. `now` is the picture's number,
    /// here only.
    pub fn get(
        &mut self,
        layer: [usize; 2],
        content: &Content<'_>,
        now: u64,
        make: impl FnOnce() -> Sprite,
    ) -> &Sprite {
        let own = |entry: &Entry| entry.layer == layer;
        let ready = self
            .entries
            .iter()
            .position(|entry| own(entry) && entry.kept.is(content));
        let index = ready.unwrap_or_else(|| {
            let entry = Entry {
                layer,
                kept: match content {
                    Content::Fixed => Kept::Fixed,
                    Content::File(file) => Kept::File((*file).clone()),
                    Content::Text(text) => Kept::Text((*text).to_owned()),
                },
                used: now,
                sprite: make(),
            };
            // One that this picture nor the one before showed gives its place.
            let old = self
                .entries
                .iter()
                .position(|entry| own(entry) && entry.used + 1 < now);
            if let Some(old) = old {
                self.entries[old] = entry;
                old
            } else {
                self.entries.push(entry);
                self.entries.len() - 1
            }
        });
        let entry = &mut self.entries[index];
        entry.used = now;
        &entry.sprite
    }
}
