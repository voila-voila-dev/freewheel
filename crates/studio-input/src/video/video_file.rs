//! A video, read and checked before the live.

use core::cell::Cell;

use studio_composition::Picture;

use crate::decoding::{DecodeError, H264Decoder, H265Decoder, PictureDecoder};
use crate::mpeg_ts::{StreamKind, Timestamp, TsReader, Unit};

/// The longest video, in seconds: its file is kept in memory, and read whole before the live.
pub const LONGEST_VIDEO_SECONDS: u64 = 120;
/// How long a video of a single picture lasts.
const ONE_PICTURE_US: u64 = 1_000_000;
const HOW_TO_MAKE_ONE: &str =
    "must be an MPEG-TS file in H.264 or H.265 (ffmpeg -i clip.mp4 -c copy -an clip.ts)";

/// A video, still encoded. Its sound is not played: a scene has its own.
#[derive(Debug)]
pub struct VideoFile {
    is_h265: bool,
    /// In the order they are decoded, each with its rank in the order they are shown.
    units: Vec<(usize, Vec<u8>)>,
    /// When each is shown, in microseconds from the first one, in order.
    times_us: Vec<u64>,
    lasts_us: u64,
    /// The first picture, always ready: a scene comes on air without waiting.
    first: Picture,
}

impl VideoFile {
    /// Reads the content of a file and decodes it once, so that nothing is wrong with it later.
    ///
    /// # Errors
    /// What is wrong with it, in plain words.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut pictures: Vec<(Timestamp, Vec<u8>)> = Vec::new();
        let mut kind = None;
        let mut is_whole = true;
        let mut on_unit = |unit: Unit<'_>| {
            if unit.kind.is_picture() {
                is_whole &= !unit.damaged && !unit.after_loss;
                kind = Some(unit.kind);
                match unit.shown_at {
                    Some(time) => pictures.push((time, unit.bytes.to_vec())),
                    None => is_whole = false,
                }
            }
        };
        let mut reader = TsReader::new();
        reader.receive(bytes, &mut on_unit);
        reader.finish(&mut on_unit);
        let (Some(kind), Some((origin, _))) = (kind, pictures.first()) else {
            return Err(HOW_TO_MAKE_ONE.to_owned());
        };
        if !is_whole {
            return Err("is damaged".to_owned());
        }

        let origin = *origin;
        let mut order: Vec<(i64, usize)> = pictures
            .iter()
            .enumerate()
            .map(|(index, (time, _))| (time.microseconds_since(origin), index))
            .collect();
        order.sort_unstable();
        let start = order.first().map_or(0, |(time, _)| *time);
        let times_us: Vec<u64> = order.iter().map(|(time, _)| time.abs_diff(start)).collect();
        if times_us.windows(2).any(|pair| pair.first() == pair.last()) {
            return Err("has two pictures at the same time".to_owned());
        }
        let final_us = times_us.last().copied().unwrap_or(0);
        let before_us = times_us.iter().rev().nth(1);
        // The last picture stays as long as the one before.
        let lasts_us = before_us.map_or(ONE_PICTURE_US, |before| 2 * final_us - before);
        if lasts_us > LONGEST_VIDEO_SECONDS * 1_000_000 {
            return Err(format!("is longer than {LONGEST_VIDEO_SECONDS} s"));
        }
        let mut units: Vec<(usize, Vec<u8>)> =
            pictures.into_iter().map(|(_, bytes)| (0, bytes)).collect();
        for (rank, (_, index)) in order.iter().enumerate() {
            if let Some(unit) = units.get_mut(*index) {
                unit.0 = rank;
            }
        }
        let mut file = Self {
            is_h265: kind == StreamKind::H265,
            units,
            times_us,
            lasts_us,
            first: Picture::default(),
        };
        file.check()?;
        Ok(file)
    }

    /// The first picture.
    #[must_use]
    pub const fn first(&self) -> &Picture {
        &self.first
    }

    /// How many pictures it has.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.units.len()
    }

    /// It has no picture: never, once read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// The picture due `position_us` after the video began, counted from its first one through all the
    /// times it was played.
    #[must_use]
    pub fn picture_at(&self, position_us: u64) -> u64 {
        let within = position_us % self.lasts_us.max(1);
        let started = self.times_us.partition_point(|time| *time <= within);
        let count = |pictures: usize| u64::try_from(pictures).unwrap_or(u64::MAX);
        position_us / self.lasts_us.max(1) * count(self.len()) + count(started.saturating_sub(1))
    }

    /// Decodes it once, from its first picture to its last. `on_picture` gets each one with its rank,
    /// in the order they are decoded, as [`PictureDecoder::decode`] does, until it returns `false`.
    pub(super) fn decode(
        &self,
        on_picture: &mut dyn FnMut(usize, &mut Picture) -> bool,
    ) -> Result<(), DecodeError> {
        let mut decoder: Box<dyn PictureDecoder> = if self.is_h265 {
            Box::new(H265Decoder::new())
        } else {
            Box::new(H264Decoder::new())
        };
        let goes_on = Cell::new(true);
        let mut give = |rank: i64, picture: &mut Picture| {
            let rank = usize::try_from(rank).unwrap_or(0);
            goes_on.set(goes_on.get() && on_picture(rank, picture));
        };
        for (rank, unit) in &self.units {
            let rank = i64::try_from(*rank).unwrap_or(0);
            decoder.decode(unit, rank, &mut give)?;
            if !goes_on.get() {
                return Ok(());
            }
        }
        decoder.finish(&mut give)
    }

    fn check(&mut self) -> Result<(), String> {
        let mut seen = vec![false; self.len()];
        let mut first = Picture::default();
        let mut size = None;
        let mut same_size = true;
        let decoded = self.decode(&mut |rank, picture| {
            if let Some(seen) = seen.get_mut(rank) {
                *seen = true;
            }
            let this = (picture.width(), picture.height());
            same_size &= *size.get_or_insert(this) == this;
            if rank == 0 {
                first = picture.clone();
            }
            true
        });
        decoded.map_err(|error| format!("cannot be decoded: {error}"))?;
        if !seen.into_iter().all(|seen| seen) {
            return Err("cannot be decoded: pictures are missing".to_owned());
        }
        if !same_size {
            return Err("changes size".to_owned());
        }
        self.first = first;
        Ok(())
    }
}
