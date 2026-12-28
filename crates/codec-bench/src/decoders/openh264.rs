//! `openh264`: H.264 in C++, through `shim/openh264_shim.c`.

use crate::{DecodeError, Picture, PictureDecoder};

/// Most pictures H.264 lets a decoder hold back (ITU-T H.264, `MaxDpbFrames`).
#[cfg(has_openh264)]
const MOST_HELD: usize = 16;

/// One openh264 decoder.
#[derive(Debug)]
pub struct Openh264 {
    #[cfg(has_openh264)]
    handle: core::ptr::NonNull<core::ffi::c_void>,
    #[cfg(has_openh264)]
    picture: Picture,
}

#[cfg(not(has_openh264))]
impl Openh264 {
    /// `None`: built without openh264.
    #[must_use]
    pub const fn open() -> Option<Self> {
        None
    }
}

#[cfg(not(has_openh264))]
impl PictureDecoder for Openh264 {
    fn decode(&mut self, _: &[u8], _: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        Ok(())
    }

    fn finish(&mut self, _: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        Ok(())
    }
}

#[cfg(has_openh264)]
impl Openh264 {
    /// A decoder waiting for its first keyframe; `None` if the library refused.
    #[must_use]
    pub fn open() -> Option<Self> {
        // SAFETY: no argument; returns an owned decoder or null.
        let raw = unsafe { ffi::fw_openh264_open() };
        Some(Self {
            handle: core::ptr::NonNull::new(raw)?,
            picture: Picture::default(),
        })
    }
}

#[cfg(has_openh264)]
impl PictureDecoder for Openh264 {
    fn decode(
        &mut self,
        access_unit: &[u8],
        on_picture: &mut dyn FnMut(&Picture),
    ) -> Result<(), DecodeError> {
        let length = i32::try_from(access_unit.len())
            .map_err(|_| DecodeError("access unit too long".to_owned()))?;
        let mut found = super::planes::ForeignPlanes::empty();
        // SAFETY: the handle is live; the bytes are only read during the call; every other pointer
        // is to a local of the right size.
        let state = unsafe {
            ffi::fw_openh264_decode(
                self.handle.as_ptr(),
                access_unit.as_ptr(),
                length,
                found.planes.as_mut_ptr(),
                found.strides.as_mut_ptr(),
                &raw mut found.width,
                &raw mut found.height,
            )
        };
        match state {
            // SAFETY: openh264 keeps the picture until the next call.
            1 => {
                if unsafe { found.copy_into(&mut self.picture) } {
                    on_picture(&self.picture);
                }
                Ok(())
            }
            0 => Ok(()),
            _ => Err(DecodeError("openh264 refused a unit".to_owned())),
        }
    }

    fn finish(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        // The count of pictures held goes down at each call; this bound is for a broken one.
        for _ in 0..MOST_HELD {
            let mut found = super::planes::ForeignPlanes::empty();
            // SAFETY: the handle is live; every pointer is to a local of the right size.
            let state = unsafe {
                ffi::fw_openh264_flush(
                    self.handle.as_ptr(),
                    found.planes.as_mut_ptr(),
                    found.strides.as_mut_ptr(),
                    &raw mut found.width,
                    &raw mut found.height,
                )
            };
            if state != 1 {
                break;
            }
            // SAFETY: openh264 keeps the picture until the next call.
            if unsafe { found.copy_into(&mut self.picture) } {
                on_picture(&self.picture);
            }
        }
        Ok(())
    }
}

#[cfg(has_openh264)]
impl Drop for Openh264 {
    fn drop(&mut self) {
        // SAFETY: the handle came from fw_openh264_open and is closed only here, once.
        unsafe { ffi::fw_openh264_close(self.handle.as_ptr()) };
    }
}

#[cfg(has_openh264)]
mod ffi {
    //! The shim's interface.
    use core::ffi::c_void;

    unsafe extern "C" {
        pub fn fw_openh264_open() -> *mut c_void;
        pub fn fw_openh264_decode(
            decoder: *mut c_void,
            data: *const u8,
            length: i32,
            planes: *mut *const u8,
            strides: *mut i32,
            width: *mut i32,
            height: *mut i32,
        ) -> i32;
        pub fn fw_openh264_flush(
            decoder: *mut c_void,
            planes: *mut *const u8,
            strides: *mut i32,
            width: *mut i32,
            height: *mut i32,
        ) -> i32;
        pub fn fw_openh264_close(decoder: *mut c_void);
    }
}
