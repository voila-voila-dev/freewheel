//! What makes one output.

use std::sync::Arc;

use studio::programme::Studio;
use studio::show::Show;
use studio_composition::{Compositor, Media, Mixer, NotDrawnYet, Sample};
use studio_encoding::{EncodingError, EncodingSettings, OutputEncoder};

use super::live_sources::LiveSources;
use super::{EngineError, EngineOutput};

/// What makes one output: its picture, its sound, both encoded.
pub(super) struct OutputLine {
    /// Its place in the show.
    index: usize,
    encoding: EncodingSettings,
    media: Arc<Media>,
    compositor: Compositor,
    mixer: Mixer,
    mixed: Vec<Sample>,
    /// One for each live.
    encoder: Option<OutputEncoder>,
}

impl OutputLine {
    pub fn new(
        show: &Show,
        index: usize,
        encoding: EncodingSettings,
        media: &Arc<Media>,
    ) -> Result<Self, NotDrawnYet> {
        let samples = usize::try_from(show.picture_rate().samples_per_picture()).unwrap_or(0);
        Ok(Self {
            index,
            encoding,
            media: Arc::clone(media),
            compositor: Compositor::new(show, index, Arc::clone(media))?,
            mixer: Mixer::new(index, Arc::clone(media)),
            mixed: vec![[0.0; 2]; samples],
            encoder: None,
        })
    }

    pub fn begin(&mut self, output: &mut dyn EngineOutput) -> Result<(), EngineError> {
        self.mixer = Mixer::new(self.index, Arc::clone(&self.media));
        self.encoder = Some(OutputEncoder::open(self.encoding)?);
        output.began(self.index, &self.encoding)?;
        Ok(())
    }

    pub fn end(&mut self) {
        self.encoder = None;
    }

    /// Makes the studio's last moment.
    pub fn make(
        &mut self,
        studio: &Studio,
        sources: &LiveSources<'_>,
        output: &mut dyn EngineOutput,
    ) -> Result<(), EncodingError> {
        let moment = studio.moment();
        let (Some(wanted), Some(encoder)) = (moment.outputs.get(self.index), &mut self.encoder)
        else {
            return Ok(());
        };
        let number = moment.number;
        self.mixer
            .mix(studio.show(), number, wanted, sources, &mut self.mixed);
        let picture = self.compositor.compose(studio, number, wanted, sources);
        output.made(self.index, picture);
        encoder.encode(picture.bytes(), &self.mixed, |encoded| {
            output.encoded(self.index, &encoded);
        })
    }
}
