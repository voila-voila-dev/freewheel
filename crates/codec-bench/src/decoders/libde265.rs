//! `libde265`: H.265 in C++, through `shim/de265_shim.c`.

use crate::{DecodeError, Picture, PictureDecoder};

/// One libde265 decoder, on one thread.
#[derive(Debug)]
pub struct Libde265 {
    #[cfg(has_de265)]
    handle: core::ptr::NonNull<core::ffi::c_void>,
    #[cfg(has_de265)]
    picture: Picture,
}

#[cfg(not(has_de265))]
impl Libde265 {
    /// `None`: built without libde265.
    #[must_use]
    pub const fn open() -> Option<Self> {
        None
    }
}

#[cfg(not(has_de265))]
impl PictureDecoder for Libde265 {
    fn decode(&mut self, _: &[u8], _: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        Ok(())
    }

    fn finish(&mut self, _: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        Ok(())
    }
}

#[cfg(has_de265)]
impl Libde265 {
    /// A decoder waiting for its first keyframe; `None` if the library refused.
    #[must_use]
    pub fn open() -> Option<Self> {
        // SAFETY: no argument; returns an owned decoder or null.
        let raw = unsafe { ffi::fw_de265_open() };
        Some(Self {
            handle: core::ptr::NonNull::new(raw)?,
            picture: Picture::default(),
        })
    }

    fn give_pictures(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        let mut refused = false;
        loop {
            let mut found = super::planes::ForeignPlanes::empty();
            // SAFETY: the handle is live; every pointer is to a local of the right size.
            let state = unsafe {
                ffi::fw_de265_next(
                    self.handle.as_ptr(),
                    found.planes.as_mut_ptr(),
                    found.strides.as_mut_ptr(),
                    &raw mut found.width,
                    &raw mut found.height,
                )
            };
            match state {
                // SAFETY: libde265 keeps the picture until the next call.
                1 => {
                    if unsafe { found.copy_into(&mut self.picture) } {
                        on_picture(&self.picture);
                    }
                }
                0 if refused => return Err(DecodeError("libde265 refused a unit".to_owned())),
                0 => return Ok(()),
                _ => refused = true,
            }
        }
    }
}

#[cfg(has_de265)]
impl PictureDecoder for Libde265 {
    fn decode(
        &mut self,
        access_unit: &[u8],
        on_picture: &mut dyn FnMut(&Picture),
    ) -> Result<(), DecodeError> {
        let length = i32::try_from(access_unit.len())
            .map_err(|_| DecodeError("access unit too long".to_owned()))?;
        // SAFETY: the handle is live; libde265 copies the bytes during the call.
        let error =
            unsafe { ffi::fw_de265_push(self.handle.as_ptr(), access_unit.as_ptr(), length) };
        self.give_pictures(on_picture)?;
        if error == 0 {
            Ok(())
        } else {
            Err(DecodeError(format!("libde265 error {error}")))
        }
    }

    fn finish(&mut self, on_picture: &mut dyn FnMut(&Picture)) -> Result<(), DecodeError> {
        // SAFETY: the handle is live.
        unsafe { ffi::fw_de265_flush(self.handle.as_ptr()) };
        self.give_pictures(on_picture)
    }
}

#[cfg(has_de265)]
impl Drop for Libde265 {
    fn drop(&mut self) {
        // SAFETY: the handle came from fw_de265_open and is closed only here, once.
        unsafe { ffi::fw_de265_close(self.handle.as_ptr()) };
    }
}

#[cfg(has_de265)]
mod ffi {
    //! The shim's interface.
    use core::ffi::c_void;

    unsafe extern "C" {
        pub fn fw_de265_open() -> *mut c_void;
        pub fn fw_de265_push(decoder: *mut c_void, data: *const u8, length: i32) -> i32;
        pub fn fw_de265_flush(decoder: *mut c_void) -> i32;
        pub fn fw_de265_next(
            decoder: *mut c_void,
            planes: *mut *const u8,
            strides: *mut i32,
            width: *mut i32,
            height: *mut i32,
        ) -> i32;
        pub fn fw_de265_close(decoder: *mut c_void);
    }
}
