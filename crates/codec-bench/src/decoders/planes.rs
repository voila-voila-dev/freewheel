//! Copies a C library's planes.

use crate::Picture;

/// Where a C library left a picture.
#[derive(Debug)]
#[cfg_attr(not(any(has_de265, has_openh264)), allow(dead_code))]
pub struct ForeignPlanes {
    pub planes: [*const u8; 3],
    pub strides: [i32; 3],
    pub width: i32,
    pub height: i32,
}

#[cfg_attr(not(any(has_de265, has_openh264)), allow(dead_code))]
impl ForeignPlanes {
    pub const fn empty() -> Self {
        Self {
            planes: [core::ptr::null(); 3],
            strides: [0; 3],
            width: 0,
            height: 0,
        }
    }

    /// Copies the planes into `picture`; false if they make no sense.
    ///
    /// # Safety
    /// Each plane must be readable for `stride` × its height bytes (the last row: its width).
    pub unsafe fn copy_into(&self, picture: &mut Picture) -> bool {
        let (Ok(width), Ok(height)) = (usize::try_from(self.width), usize::try_from(self.height))
        else {
            return false;
        };
        picture.resize(width, height);
        for plane in 0..3 {
            let (plane_width, plane_height) = picture.plane_size(plane);
            let Ok(stride) = usize::try_from(self.strides[plane]) else {
                return false;
            };
            if self.planes[plane].is_null() || stride < plane_width || plane_width == 0 {
                return false;
            }
            let rows = picture.planes_mut();
            for (row, target) in rows
                .into_iter()
                .nth(plane)
                .into_iter()
                .flat_map(|bytes| bytes.chunks_exact_mut(plane_width))
                .take(plane_height)
                .enumerate()
            {
                // SAFETY: row < plane_height and plane_width <= stride, within what the caller
                // vouches for.
                let source = unsafe {
                    core::slice::from_raw_parts(self.planes[plane].add(row * stride), plane_width)
                };
                target.copy_from_slice(source);
            }
        }
        true
    }
}
