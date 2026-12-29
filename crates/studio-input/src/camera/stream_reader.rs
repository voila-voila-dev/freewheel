//! From the bytes of a stream to pictures and sounds with their times.

use studio_composition::Picture;

use crate::decoding::{DecodedSound, PictureReader, SoundReader};
use crate::mpeg_ts::{Timestamp, TsReader, Unit};
use crate::srt::SrtEvent;

/// Where a [`StreamReader`] puts what it reads.
pub trait StreamOutput {
    /// A camera arrived: what follows has nothing to do with what came before.
    fn restart(&mut self);

    /// A picture, to be shown at `stamp`: it may be taken, another being left in its place.
    fn picture(&mut self, stamp: Timestamp, picture: &mut Picture);

    /// A sound, heard [`DecodedSound::time_us`] after `stamp`.
    fn sound(&mut self, stamp: Timestamp, sound: &DecodedSound<'_>);
}

/// Reads and decodes a camera's stream, whole or damaged.
#[derive(Default)]
pub struct StreamReader {
    container: TsReader,
    pictures: PictureReader,
    sound: SoundReader,
}

impl StreamReader {
    /// Waits for a camera.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes what the listener heard.
    pub fn receive(&mut self, event: SrtEvent<'_>, output: &mut dyn StreamOutput) {
        let Self {
            container,
            pictures,
            sound,
        } = self;
        let mut on_unit = |unit: Unit<'_>| read(&unit, pictures, sound, output);
        match event {
            SrtEvent::Bytes(bytes) => container.receive(bytes, &mut on_unit),
            SrtEvent::Lost => container.lost(),
            SrtEvent::Left => {
                container.finish(&mut on_unit);
                pictures.finish(&mut |ticks, picture| output.picture(to_stamp(ticks), picture));
            }
            SrtEvent::Arrived => {
                *self = Self::new();
                output.restart();
            }
        }
    }
}

fn read(
    unit: &Unit<'_>,
    pictures: &mut PictureReader,
    sound: &mut SoundReader,
    output: &mut dyn StreamOutput,
) {
    let is_picture = unit.kind.is_picture();
    let mut on_picture = |ticks, picture: &mut Picture| output.picture(to_stamp(ticks), picture);
    // MPEG-TS gives a time to every picture and every sound of a live camera: without one, there is
    // no telling when to play it. The next pictures are built on it: they are lost too.
    let Some(stamp) = unit.shown_at else {
        if is_picture {
            pictures.finish(&mut on_picture);
        }
        return;
    };
    if is_picture {
        pictures.read(unit, stamp.ticks().cast_signed(), &mut on_picture);
    } else {
        sound.read(unit, 0, &mut |sound| output.sound(stamp, &sound));
    }
}

const fn to_stamp(ticks: i64) -> Timestamp {
    Timestamp::from_ticks(ticks.cast_unsigned())
}
