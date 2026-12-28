//! Whether the server takes a recording, and has it whole.

/// Where a recording stands on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RecordingStatus {
    /// Some of it is missing, and the server takes it.
    Partial = 0x00,
    /// The recording has ended and all of it is on the server's disk.
    Complete = 0x01,
    /// The server's disk is full: ask again later.
    DiskFull = 0x02,
    /// The server keeps no recording.
    Refused = 0x03,
}

impl RecordingStatus {
    /// Maps a raw byte to a status; `None` for bytes the format does not define.
    #[must_use]
    pub const fn from_raw(raw: u8) -> Option<Self> {
        Some(match raw {
            0x00 => Self::Partial,
            0x01 => Self::Complete,
            0x02 => Self::DiskFull,
            0x03 => Self::Refused,
            _ => return None,
        })
    }

    /// The raw byte on the wire.
    #[must_use]
    pub const fn raw(self) -> u8 {
        self as u8
    }
}
