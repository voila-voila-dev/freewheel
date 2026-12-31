//! One picture, as decoders give it and encoders take it.

use studio::scene::Crop;

use super::area::Area;
use super::sprite::Sprite;
use super::yuv::rgb;
use crate::media::read_png;

/// An 8-bit 4:2:0 picture, its three planes one after the other, without padding (I420): what a
/// raw `.yuv` file holds and what the encoder reads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    width: usize,
    height: usize,
    bytes: Vec<u8>,
}

impl Picture {
    /// A black picture. Odd sizes are rounded down to even ones.
    #[must_use]
    pub fn black(width: usize, height: usize) -> Self {
        let mut picture = Self::default();
        picture.resize(width, height);
        picture.blacken();
        picture
    }

    /// Makes it all black.
    pub fn blacken(&mut self) {
        let (luma, chroma) = self.bytes.split_at_mut(self.width * self.height);
        luma.fill(16);
        chroma.fill(128);
    }

    /// Bytes of a `width` × `height` picture.
    #[must_use]
    pub const fn byte_count(width: usize, height: usize) -> usize {
        width * height + 2 * ((width / 2) * (height / 2))
    }

    /// Changes the size, keeping the buffer when it is the same.
    pub fn resize(&mut self, width: usize, height: usize) {
        self.width = width & !1;
        self.height = height & !1;
        self.bytes
            .resize(Self::byte_count(self.width, self.height), 0);
    }

    /// Width, in pixels.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Height, in pixels.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// All three planes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// All three planes, to write.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }

    /// Width and height of a plane (0: luma, 1 and 2: chroma).
    #[must_use]
    pub const fn plane_size(&self, plane: usize) -> (usize, usize) {
        if plane == 0 {
            (self.width, self.height)
        } else {
            (self.width / 2, self.height / 2)
        }
    }

    /// The three planes.
    #[must_use]
    pub fn planes(&self) -> [&[u8]; 3] {
        let (luma, chroma) = self.bytes.split_at(self.width * self.height);
        let (cb, cr) = chroma.split_at(chroma.len() / 2);
        [luma, cb, cr]
    }

    /// The three planes, to write.
    pub fn planes_mut(&mut self) -> [&mut [u8]; 3] {
        let (luma, chroma) = self.bytes.split_at_mut(self.width * self.height);
        let half = chroma.len() / 2;
        let (cb, cr) = chroma.split_at_mut(half);
        [luma, cb, cr]
    }

    /// Red, green and blue of each pixel, line after line.
    #[must_use]
    pub fn to_rgb(&self) -> Vec<u8> {
        let [luma, cb, cr] = self.planes();
        let chroma_width = self.width / 2;
        luma.iter()
            .enumerate()
            .flat_map(|(index, luma)| {
                let (x, y) = (index % self.width, index / self.width);
                let chroma = y / 2 * chroma_width + x / 2;
                rgb([*luma, cb[chroma], cr[chroma]])
            })
            .collect()
    }

    /// The picture of a PNG file, on black where it is see-through. An odd last column or line is left out.
    ///
    /// # Errors
    /// What is wrong with the file.
    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let image = read_png(bytes)?;
        let [width, height] = image.size();
        let mut picture = Self::black(width, height);
        let area = Area {
            left: 0,
            top: 0,
            width: i64::try_from(width & !1).unwrap_or(0),
            height: i64::try_from(height & !1).unwrap_or(0),
        };
        let target = [picture.width, picture.height];
        Sprite::image(&image, &Crop::default(), area, 1.0, target).lay(&mut picture);
        Ok(picture)
    }

    /// The same picture in `small`, `times` smaller each way: every pixel is the mean of those it stands
    /// for. What is left over on the right and at the bottom is cut.
    pub fn shrink_into(&self, times: usize, small: &mut Self) {
        let times = times.max(1);
        small.resize(self.width / times, self.height / times);
        let sizes = [0, 1, 2].map(|plane| (self.plane_size(plane).0, small.plane_size(plane)));
        let planes = self.planes().into_iter().zip(small.planes_mut());
        for ((from, to), (from_width, (width, height))) in planes.zip(sizes) {
            if width == 0 || height == 0 {
                continue;
            }
            for (row, line) in to.chunks_exact_mut(width).enumerate() {
                for (column, pixel) in line.iter_mut().enumerate() {
                    *pixel = mean(from, from_width, [column * times, row * times], times);
                }
            }
        }
    }

    /// The picture as a JPEG file, `quality` from 1 to 100: a preview, light enough for a phone.
    ///
    /// # Errors
    /// When the picture is empty, or wider than JPEG allows.
    pub fn to_jpeg(&self, quality: u8) -> Result<Vec<u8>, jpeg_encoder::EncodingError> {
        let side = |side: usize| u16::try_from(side).unwrap_or(u16::MAX);
        let mut file = Vec::new();
        jpeg_encoder::Encoder::new(&mut file, quality).encode(
            &self.to_rgb(),
            side(self.width),
            side(self.height),
            jpeg_encoder::ColorType::Rgb,
        )?;
        Ok(file)
    }

    /// The picture as a PNG file: a preview, a thumbnail.
    ///
    /// # Errors
    /// When the picture is empty.
    pub fn to_png(&self) -> Result<Vec<u8>, png::EncodingError> {
        let side = |side: usize| u32::try_from(side).unwrap_or(u32::MAX);
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, side(self.width), side(self.height));
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.to_rgb())?;
        writer.finish()?;
        Ok(file)
    }
}

/// The mean of the square of `side` pixels at `corner`, in a plane `width` wide.
#[allow(clippy::cast_possible_truncation)] // a mean of bytes is one
fn mean(plane: &[u8], width: usize, [left, top]: [usize; 2], side: usize) -> u8 {
    let lines = (top..top + side).map(|row| &plane[row * width + left..][..side]);
    let sum: usize = lines.flatten().map(|pixel| usize::from(*pixel)).sum();
    (sum / (side * side)) as u8
}
