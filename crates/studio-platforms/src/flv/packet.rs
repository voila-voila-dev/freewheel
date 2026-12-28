//! One picture or one sound, ready for every platform.

use std::sync::Arc;

use studio_encoding::{Encoded, EncodedKind, sound_config};

use super::annex_b::nal_units;
use super::picture_config::{
    DELIMITER, PICTURE_PARAMETERS, SEQUENCE_PARAMETERS, picture_config, unit_type,
};

/// First byte of a sound: AAC, 44 kHz, 16 bits, stereo, which AAC always says whatever it is.
const AAC: u8 = 0xaf;
/// First byte of a picture: which kind, then H.264.
const KEYFRAME_H264: u8 = 0x17;
const OTHER_H264: u8 = 0x27;
/// Second byte: the configuration, or the picture or sound itself.
const CONFIG: u8 = 0;
const MEDIA: u8 = 1;

/// One picture or one sound, made once and shared by every platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Which of the two.
    pub kind: PacketKind,
    /// When to decode it, in microseconds since the stream began.
    pub decoded_at_us: u64,
    /// The body of its FLV tag.
    pub body: Vec<u8>,
}

/// A picture or a sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacketKind {
    /// A picture that can be decoded without those before it, with the body of the tag that
    /// describes it and those that follow.
    Keyframe(Arc<Vec<u8>>),
    /// Another picture.
    Picture,
    /// A sound.
    Sound,
}

/// Makes packets from what the encoder gives.
#[derive(Debug, Default)]
pub struct PacketMaker {
    config: Arc<Vec<u8>>,
}

impl PacketMaker {
    /// The packet of `encoded`.
    pub fn make(&mut self, encoded: &Encoded) -> Packet {
        let mut body = Vec::with_capacity(encoded.bytes.len() + 64);
        let kind = match encoded.kind {
            EncodedKind::Sound => {
                body.extend_from_slice(&[AAC, MEDIA]);
                body.extend_from_slice(encoded.bytes);
                PacketKind::Sound
            }
            EncodedKind::Picture {
                shown_at_us,
                keyframe,
            } => {
                // Both rounded first, so that what a player adds up is what is meant.
                let later_ms =
                    milliseconds(shown_at_us).saturating_sub(milliseconds(encoded.decoded_at_us));
                let first = if keyframe { KEYFRAME_H264 } else { OTHER_H264 };
                body.extend_from_slice(&[first, MEDIA]);
                body.extend_from_slice(&three_bytes(later_ms));
                write_units(&mut body, encoded.bytes);
                if keyframe {
                    self.describe(encoded.bytes);
                    PacketKind::Keyframe(Arc::clone(&self.config))
                } else {
                    PacketKind::Picture
                }
            }
        };
        Packet {
            kind,
            decoded_at_us: encoded.decoded_at_us,
            body,
        }
    }

    /// Keeps the configuration that comes with a keyframe, when it is a new one.
    fn describe(&mut self, keyframe: &[u8]) {
        let Some(config) = picture_config(keyframe) else {
            return;
        };
        let body = [&[KEYFRAME_H264, CONFIG, 0, 0, 0], config.as_slice()].concat();
        if *self.config != body {
            self.config = Arc::new(body);
        }
    }
}

/// The body of the tag that describes the sound.
pub fn sound_description() -> Vec<u8> {
    [&[AAC, CONFIG], sound_config().as_slice()].concat()
}

pub const fn milliseconds(time_us: u64) -> u64 {
    (time_us + 500) / 1_000
}

/// Each NAL unit after its length, without those said elsewhere.
fn write_units(body: &mut Vec<u8>, stream: &[u8]) {
    let said_elsewhere = [SEQUENCE_PARAMETERS, PICTURE_PARAMETERS, DELIMITER];
    for unit in nal_units(stream).filter(|unit| !said_elsewhere.contains(&unit_type(unit))) {
        // A picture never reaches 4 GB.
        body.extend_from_slice(&u32::try_from(unit.len()).unwrap_or(0).to_be_bytes());
        body.extend_from_slice(unit);
    }
}

fn three_bytes(number: u64) -> [u8; 3] {
    let [_, high, middle, low] = u32::try_from(number).unwrap_or(0).to_be_bytes();
    [high, middle, low]
}
