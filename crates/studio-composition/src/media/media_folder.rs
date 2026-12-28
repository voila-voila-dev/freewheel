//! The pictures and the sounds a show can use.

use std::collections::HashMap;
use std::path::Path;

use studio::scene::{MediaFile, Source};
use studio::show::{Change, Show, Value};

use super::MediaError;
use super::flac::{Sound, read_flac};
use super::png_file::read_png;
use crate::RgbaImage;

/// The pictures and the sounds of a show, read and ready. Videos are not among them: they are decoded
/// as they play.
#[derive(Debug, Default)]
pub struct Media {
    pictures: HashMap<MediaFile, RgbaImage>,
    sounds: HashMap<MediaFile, Sound>,
}

impl Media {
    /// Reads every PNG picture and FLAC sound `show` names, from `folder`.
    ///
    /// # Errors
    /// A [`MediaError`] for each file that is missing or cannot be used.
    pub fn read(folder: &Path, show: &Show) -> Result<Self, Vec<MediaError>> {
        let mut media = Self::default();
        let mut errors = Vec::new();
        for file in files_of(show) {
            if let Err(problem) = media.read_file(folder, file) {
                errors.push(MediaError {
                    file: file.clone(),
                    problem,
                });
            }
        }
        if errors.is_empty() {
            Ok(media)
        } else {
            Err(errors)
        }
    }

    /// Adds a picture, or replaces it.
    pub fn add_picture(&mut self, file: MediaFile, picture: RgbaImage) {
        self.pictures.insert(file, picture);
    }

    /// Adds a sound, or replaces it.
    pub fn add_sound(&mut self, file: MediaFile, sound: Sound) {
        self.sounds.insert(file, sound);
    }

    /// The picture of a file.
    #[must_use]
    pub fn picture(&self, file: &MediaFile) -> Option<&RgbaImage> {
        self.pictures.get(file)
    }

    /// The sound of a file.
    #[must_use]
    pub fn sound(&self, file: &MediaFile) -> Option<&Sound> {
        self.sounds.get(file)
    }

    fn read_file(&mut self, folder: &Path, file: &MediaFile) -> Result<(), String> {
        let read = || {
            let bytes = std::fs::read(folder.join(file.as_str()));
            bytes.map_err(|error| format!("cannot be read: {error}"))
        };
        let extension = Path::new(file.as_str()).extension();
        match extension.and_then(|extension| extension.to_str()) {
            Some("png") => self.add_picture(file.clone(), read_png(&read()?)?),
            Some("flac") => self.add_sound(file.clone(), read_flac(&read()?)?),
            _ => return Err("must be a .png picture or a .flac sound".to_owned()),
        }
        Ok(())
    }
}

/// Every picture and sound a show names, each once.
fn files_of(show: &Show) -> Vec<&MediaFile> {
    let layers = show.scenes().iter().flat_map(|scene| &scene.layers);
    let pictures = layers.filter_map(|layer| match &layer.source {
        Source::Picture(file) => Some(file),
        _ => None,
    });
    let music = show
        .scenes()
        .iter()
        .filter_map(|scene| scene.music.as_ref());
    let entries = show.lists().iter().flat_map(|list| &list.entries);
    let changes = show.cues().iter().flat_map(|cue| &cue.changes);
    let values = show
        .values()
        .iter()
        .map(|slot| &slot.start)
        .chain(entries.flat_map(|entry| entry.values.iter().map(|(_, value)| value)))
        .chain(changes.filter_map(|change| match change {
            Change::Set { to, .. } => Some(to),
            _ => None,
        }))
        .filter_map(|value| match value {
            Value::File(file) => file.as_ref(),
            _ => None,
        });
    let views = show.cues().iter().flat_map(|cue| &cue.views);
    let sounds = views.filter_map(|view| view.sound.as_ref()?.file.as_ref());
    let mut files: Vec<_> = pictures
        .chain(music.map(|music| &music.file))
        .chain(values)
        .chain(sounds)
        .collect();
    files.sort_unstable_by_key(|file| file.as_str());
    files.dedup();
    files
}
