//! An output that is made.

use std::path::Path;

use studio::json::Fields;
use studio::show::Show;
use studio_encoding::EncodingSettings;

use super::{ConfigError, PlatformConfig};

const LEAST_PICTURE_BPS: u32 = 100_000;
const MOST_PICTURE_BPS: u32 = 100_000_000;
const LEAST_SOUND_BPS: u32 = 32_000;
const MOST_SOUND_BPS: u32 = 320_000;

/// How one output of the show is encoded, and where it goes.
#[derive(Debug)]
pub struct OutputConfig {
    /// Its place in the show.
    pub index: usize,
    /// How it is encoded.
    pub encoding: EncodingSettings,
    /// Where it goes.
    pub platforms: Vec<PlatformConfig>,
}

impl OutputConfig {
    pub(super) fn read(
        mut fields: Fields,
        show: &Show,
        folder: &Path,
        file: &Path,
    ) -> Result<Self, ConfigError> {
        let wrong = |error| ConfigError::new(file, error);
        let id = fields.text("id").map_err(wrong)?;
        let mut outputs = show.outputs().iter().enumerate();
        let (index, output) = outputs
            .find(|(_, output)| output.id.as_str() == id)
            .ok_or_else(|| wrong(fields.error("id", "is not an output of the show")))?;
        let [width, height] = output.size;
        let encoding = EncodingSettings {
            width,
            height,
            pictures_per_second: u32::try_from(show.picture_rate().per_second())
                .unwrap_or(u32::MAX),
            picture_bps: fields
                .whole("pictureBps", LEAST_PICTURE_BPS, MOST_PICTURE_BPS)
                .map_err(wrong)?,
            sound_bps: fields
                .whole("soundBps", LEAST_SOUND_BPS, MOST_SOUND_BPS)
                .map_err(wrong)?,
        };
        let mut platforms = Vec::new();
        for (place, platform) in fields.list("platforms").map_err(wrong)? {
            let fields = Fields::of(platform, place).map_err(wrong)?;
            platforms.push(PlatformConfig::read(fields, folder, file)?);
        }
        fields.finish().map_err(wrong)?;
        Ok(Self {
            index,
            encoding,
            platforms,
        })
    }
}
