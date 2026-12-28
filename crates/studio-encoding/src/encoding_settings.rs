//! How an output is encoded.

/// How an output is encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodingSettings {
    /// Width of the picture, in pixels (even).
    pub width: u32,
    /// Height of the picture, in pixels (even).
    pub height: u32,
    /// Pictures per second.
    pub pictures_per_second: u32,
    /// Bitrate of the pictures, in bit/s.
    pub picture_bps: u32,
    /// Bitrate of the sound, in bit/s.
    pub sound_bps: u32,
}

impl EncodingSettings {
    /// What the pictures of a 1080p30 stream take (`plans/m2.md`): `YouTube` asks for 5 Mbit/s at least.
    pub const PICTURE_BPS: u32 = 6_000_000;
    /// What `YouTube` recommends for stereo sound; Twitch takes 160 kbit/s.
    pub const SOUND_BPS: u32 = 128_000;
    /// A keyframe every this many seconds: Twitch asks for 2, `YouTube` for 4 at most.
    pub const KEYFRAME_SECONDS: u32 = 2;
}
