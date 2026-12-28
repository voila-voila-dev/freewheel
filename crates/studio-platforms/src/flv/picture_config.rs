//! What a player must know before the first picture.

use super::annex_b::nal_units;

pub const SEQUENCE_PARAMETERS: u8 = 7;
pub const PICTURE_PARAMETERS: u8 = 8;
pub const DELIMITER: u8 = 9;
/// From this profile on (High), the configuration says how colours are held.
const HIGH_PROFILE: u8 = 100;

/// What a NAL unit holds.
pub fn unit_type(unit: &[u8]) -> u8 {
    unit.first().map_or(0, |header| header & 0x1f)
}

/// The `AVCDecoderConfigurationRecord` (ISO/IEC 14496-15) of a keyframe that comes with its
/// parameters, as our encoder's do; `None` without them.
#[must_use]
pub fn picture_config(keyframe: &[u8]) -> Option<Vec<u8>> {
    let find = |wanted| nal_units(keyframe).find(|unit| unit_type(unit) == wanted);
    let sequence = find(SEQUENCE_PARAMETERS)?;
    let picture = find(PICTURE_PARAMETERS)?;
    let &[_, profile, compatibility, level, ..] = sequence else {
        return None;
    };
    // Version 1; lengths on 4 bytes (3, after six bits set); one set of each (after three bits set).
    let mut config = vec![1, profile, compatibility, level, 0xff, 0xe1];
    config.extend_from_slice(&u16::try_from(sequence.len()).ok()?.to_be_bytes());
    config.extend_from_slice(sequence);
    config.push(1);
    config.extend_from_slice(&u16::try_from(picture.len()).ok()?.to_be_bytes());
    config.extend_from_slice(picture);
    if profile >= HIGH_PROFILE {
        // 4:2:0, 8 bits for luma and chroma, what our encoder makes; no extension.
        config.extend_from_slice(&[0xfc | 1, 0xf8, 0xf8, 0]);
    }
    Some(config)
}
