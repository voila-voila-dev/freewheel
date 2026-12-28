//! Cuts an Annex B stream into access units.

/// The two codecs a box may send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// H.264 / AVC.
    H264,
    /// H.265 / HEVC.
    H265,
}

/// H.264's access unit delimiter (ITU-T H.264, table 7-1).
const H264_DELIMITER: u8 = 9;
/// H.265's access unit delimiter (ITU-T H.265, table 7-1).
const H265_DELIMITER: u8 = 35;
const START_CODE: [u8; 3] = [0, 0, 1];

impl Codec {
    /// Whether the NAL unit starting with `first_byte` is an access unit delimiter.
    const fn is_delimiter(self, first_byte: u8) -> bool {
        match self {
            Self::H264 => first_byte & 0x1f == H264_DELIMITER,
            Self::H265 => (first_byte >> 1) & 0x3f == H265_DELIMITER,
        }
    }
}

/// The access units of `stream`, one per picture. The stream must carry delimiters, as MPEG-TS
/// asks for; the lab's encoders are told to write them.
#[must_use]
pub fn access_units(stream: &[u8], codec: Codec) -> Vec<&[u8]> {
    let mut starts: Vec<usize> = stream
        .windows(START_CODE.len() + 1)
        .enumerate()
        .filter(|(_, bytes)| bytes.starts_with(&START_CODE) && codec.is_delimiter(bytes[3]))
        // A four-byte start code begins with one more zero.
        .map(|(at, _)| {
            if at > 0 && stream[at - 1] == 0 {
                at - 1
            } else {
                at
            }
        })
        .collect();
    starts.push(stream.len());
    starts
        .windows(2)
        .map(|bounds| &stream[bounds[0]..bounds[1]])
        .collect()
}
