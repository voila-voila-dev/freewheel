//! Every video of a show.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use studio::programme::{Moment, Shown};
use studio::scene::{MediaFile, Source};
use studio::show::Show;
use studio_composition::{MediaError, Picture};

use super::VideoFile;
use super::playing_video::PlayingVideo;

/// The videos of a show: read and checked before the live, then decoded as they play. Each time a
/// scene comes on air its videos start from their beginning; the same one can play in two places, each
/// where it is.
#[derive(Debug, Default)]
pub struct Videos {
    files: HashMap<MediaFile, Arc<VideoFile>>,
    playing: Vec<OnAir>,
    /// The moment made ready.
    number: u64,
}

#[derive(Debug)]
struct OnAir {
    file: MediaFile,
    /// The number of the moment it started at.
    since: u64,
    video: PlayingVideo,
    is_wanted: bool,
}

impl Videos {
    /// Reads every video `show` names, from `folder`.
    ///
    /// # Errors
    /// A [`MediaError`] for each file that is missing or cannot be used.
    pub fn read(folder: &Path, show: &Show) -> Result<Self, Vec<MediaError>> {
        let mut videos = Self::default();
        let mut errors = Vec::new();
        for scene in show.scenes() {
            for file in files_of(show, &scene.id) {
                if videos.files.contains_key(file)
                    || errors.iter().any(|error: &MediaError| error.file == *file)
                {
                    continue;
                }
                let read = std::fs::read(folder.join(file.as_str()))
                    .map_err(|error| format!("cannot be read: {error}"))
                    .and_then(|bytes| VideoFile::read(&bytes));
                match read {
                    Ok(video) => videos.add(file.clone(), video),
                    Err(problem) => errors.push(MediaError {
                        file: file.clone(),
                        problem,
                    }),
                }
            }
        }
        if errors.is_empty() {
            Ok(videos)
        } else {
            Err(errors)
        }
    }

    /// Adds a video, or replaces it for the next time it starts.
    pub fn add(&mut self, file: MediaFile, video: VideoFile) {
        self.files.insert(file, Arc::new(video));
    }

    /// Makes ready the videos of every output for this moment. Those that left the air stop.
    pub fn prepare(&mut self, show: &Show, moment: &Moment) {
        self.number = moment.number;
        for playing in &mut self.playing {
            playing.is_wanted = false;
        }
        for output in &moment.outputs {
            self.want(show, &output.shown);
            if let Some(fade) = &output.fade {
                self.want(show, &fade.from);
            }
        }
        self.playing.retain(|playing| playing.is_wanted);
        for playing in &mut self.playing {
            let position = moment.number.saturating_sub(playing.since);
            playing.video.go_to(show.picture_rate().time_us(position));
        }
    }

    /// The picture of a video, `position` pictures after it came on air, at the moment made ready.
    #[must_use]
    pub fn picture(&self, file: &MediaFile, position: u64) -> Option<&Picture> {
        let since = self.number.saturating_sub(position);
        let mut playing = self.playing.iter();
        playing
            .find(|playing| playing.since == since && playing.file == *file)
            .map(|playing| playing.video.shown())
            .or_else(|| self.files.get(file).map(|file| file.first()))
    }

    fn want(&mut self, show: &Show, shown: &Shown) {
        for file in files_of(show, &shown.scene) {
            let mut playing = self.playing.iter_mut();
            if let Some(playing) =
                playing.find(|playing| playing.since == shown.since && playing.file == *file)
            {
                playing.is_wanted = true;
            } else if let Some(video) = self.files.get(file)
                // Without a thread now, its first picture stays, and there may be one next time.
                && let Ok(video) = PlayingVideo::start(Arc::clone(video))
            {
                self.playing.push(OnAir {
                    file: file.clone(),
                    since: shown.since,
                    video,
                    is_wanted: true,
                });
            }
        }
    }
}

/// The videos of a scene.
fn files_of<'a>(show: &'a Show, scene: &'a studio::Id) -> impl Iterator<Item = &'a MediaFile> {
    let scenes = show.scenes().iter().filter(move |known| known.id == *scene);
    let layers = scenes.flat_map(|scene| &scene.layers);
    layers.filter_map(|layer| match &layer.source {
        Source::Video(file) => Some(file),
        _ => None,
    })
}
