//! Mixes the sound of one output.

use std::sync::Arc;

use studio::Id;
use studio::programme::OutputMoment;
use studio::scene::Source;
use studio::show::Show;

use super::voice::{Origin, Voice};
use crate::Media;

/// The left and right samples of one instant, from -1 to 1.
pub type Sample = [f32; 2];

/// Where the sound of the cameras comes from.
pub trait LiveSounds {
    /// The samples of the camera at this place in the show for this moment, as many as the moment has;
    /// `None` while there are none.
    fn camera(&self, index: usize) -> Option<&[Sample]>;
}

/// Over how many samples a sound that starts, stops or changes does so, without a fade: 5 ms.
const RAMP: usize = 240;
/// Sounds at once before a list has to grow.
const USUAL_VOICES: usize = 16;

/// Mixes the sound of one output.
#[derive(Debug)]
pub struct Mixer {
    output: usize,
    media: Arc<Media>,
    voices: Vec<Voice>,
}

impl Mixer {
    /// For the output at `output` in the show.
    #[must_use]
    pub fn new(output: usize, media: Arc<Media>) -> Self {
        Self {
            output,
            media,
            voices: Vec::with_capacity(USUAL_VOICES),
        }
    }

    /// Fills `mixed`, the samples of the moment `number`, `moment` being what the output gets then.
    /// Louder than what a file or a platform can hold is cut there.
    pub fn mix(
        &mut self,
        show: &Show,
        number: u64,
        moment: &OutputMoment,
        live: &impl LiveSounds,
        mixed: &mut [Sample],
    ) {
        for voice in &mut self.voices {
            voice.before = voice.wanted;
            voice.wanted = 0.0;
        }
        // One that ended is taken away after a moment of silence.
        self.voices.retain(|voice| voice.before > 0.0);
        let volume = show
            .outputs()
            .get(self.output)
            .map_or(0.0, |output| output.volume);
        if !moment.muted && volume > 0.0 {
            self.want(show, moment, volume);
        }
        let ramp = if moment.fade.is_some() {
            mixed.len()
        } else {
            RAMP.min(mixed.len())
        };
        mixed.fill([0.0; 2]);
        let samples = u64::try_from(mixed.len()).unwrap_or(0);
        let start = |since: u64| {
            usize::try_from(number.saturating_sub(since) * samples).unwrap_or(usize::MAX)
        };
        for voice in &self.voices {
            let gains = voice.gains(ramp);
            let sound = |file| self.media.sound(file).map(|sound| sound.0.as_slice());
            match &voice.origin {
                Origin::Camera(index) => {
                    if let Some(samples) = live.camera(*index) {
                        add(mixed, samples.iter().copied(), gains);
                    }
                }
                Origin::Music(file, since) => {
                    if let Some(samples) = sound(file).filter(|samples| !samples.is_empty()) {
                        let first = start(*since) % samples.len();
                        let played = samples[first..].iter().chain(samples.iter().cycle());
                        add(mixed, played.copied().map(to_float), gains);
                    }
                }
                Origin::Once(file, since) => {
                    let left = sound(file).and_then(|samples| samples.get(start(*since)..));
                    if let Some(samples) = left {
                        add(mixed, samples.iter().copied().map(to_float), gains);
                    }
                }
            }
        }
        for sample in mixed.iter_mut().flatten() {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }

    /// Says how loud everything is at the end of this moment.
    #[allow(clippy::cast_precision_loss)] // a few pictures
    fn want(&mut self, show: &Show, moment: &OutputMoment, volume: f64) {
        let come = moment
            .fade
            .as_ref()
            .map_or(1.0, |fade| fade.step as f64 / fade.steps as f64);
        self.want_scene(show, &moment.shown.scene, moment.shown.since, volume * come);
        if let Some(fade) = &moment.fade {
            let left = volume * (1.0 - come);
            self.want_scene(show, &fade.from.scene, fade.from.since, left);
        }
        if let Some(sound) = &moment.sound {
            let origin = Origin::Once(sound.file.clone(), sound.since);
            self.add(origin, volume * sound.volume);
        }
    }

    fn want_scene(&mut self, show: &Show, id: &Id, since: u64, volume: f64) {
        let Some(scene) = show.scene(id) else {
            return;
        };
        for layer in scene.layers.iter().filter(|layer| layer.visible) {
            if let Source::Camera(camera) = &layer.source {
                let index = show.cameras().iter().position(|known| known.id == *camera);
                if let Some(index) = index {
                    self.add(Origin::Camera(index), volume * layer.volume);
                }
            }
        }
        if let Some(music) = &scene.music {
            let origin = Origin::Music(music.file.clone(), since);
            self.add(origin, volume * music.volume);
        }
    }

    #[allow(clippy::cast_possible_truncation)] // a volume
    fn add(&mut self, origin: Origin, volume: f64) {
        let volume = volume as f32;
        if let Some(voice) = self.voices.iter_mut().find(|voice| voice.origin == origin) {
            voice.wanted += volume;
        } else if volume > 0.0 {
            self.voices.push(Voice {
                origin,
                before: 0.0,
                wanted: volume,
            });
        }
    }
}

fn add(
    mixed: &mut [Sample],
    samples: impl Iterator<Item = Sample>,
    gains: impl Iterator<Item = f32>,
) {
    for ((mixed, sample), gain) in mixed.iter_mut().zip(samples).zip(gains) {
        mixed[0] += sample[0] * gain;
        mixed[1] += sample[1] * gain;
    }
}

fn to_float([left, right]: [i16; 2]) -> Sample {
    [left, right].map(|sample| f32::from(sample) / 32_768.0)
}
