//! One decoded picture, as the studio wants it.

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
        let luma = picture.width * picture.height;
        picture.bytes[..luma].fill(16);
        picture.bytes[luma..].fill(128);
        picture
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
}
