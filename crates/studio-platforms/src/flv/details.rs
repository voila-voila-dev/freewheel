//! What a stream says of itself at its beginning (`onMetaData`).

use studio_encoding::{EncodingSettings, SAMPLES_PER_SECOND};

use crate::rtmp::AmfWriter;

const H264: f64 = 7.0;
const AAC: f64 = 10.0;

/// The body of the message that describes the stream, as `YouTube` and Twitch read it.
#[must_use]
pub fn stream_details(settings: &EncodingSettings) -> Vec<u8> {
    let kilobits = |bps: u32| f64::from(bps) / 1_000.0;
    let mut writer = AmfWriter::default();
    writer
        .text("@setDataFrame")
        .text("onMetaData")
        .begin_array(12);
    for (name, value) in [
        ("duration", 0.0),
        ("width", f64::from(settings.width)),
        ("height", f64::from(settings.height)),
        ("videocodecid", H264),
        ("videodatarate", kilobits(settings.picture_bps)),
        ("framerate", f64::from(settings.pictures_per_second)),
        ("audiocodecid", AAC),
        ("audiodatarate", kilobits(settings.sound_bps)),
        ("audiosamplerate", f64::from(SAMPLES_PER_SECOND)),
        ("audiosamplesize", 16.0),
    ] {
        writer.name(name).number(value);
    }
    writer.name("stereo").boolean(true);
    writer.name("encoder").text("freewheel studio");
    writer.end_object();
    writer.into_bytes()
}
