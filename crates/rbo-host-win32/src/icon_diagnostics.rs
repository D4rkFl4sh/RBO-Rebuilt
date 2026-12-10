//! Own native icon diagnostics for fidelity tests; no resource payload is logged.
use rbo_runtime::{image::digest, Result};
use std::{mem::size_of, ptr};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{GetIconInfo, ICONINFO},
};

pub(crate) fn fingerprint(pointer: usize) -> Result<(u32, u32, String, String)> {
    let mut info = ICONINFO::default();
    // SAFETY: a typed live icon from the host registry; output native layout.
    if unsafe { GetIconInfo(pointer as _, &mut info) } == 0 {
        return Err("GetIconInfo failed".into());
    }
    struct Bitmaps(ICONINFO);
    impl Drop for Bitmaps {
        fn drop(&mut self) {
            unsafe {
                if !self.0.hbmColor.is_null() {
                    DeleteObject(self.0.hbmColor);
                }
                if !self.0.hbmMask.is_null() {
                    DeleteObject(self.0.hbmMask);
                }
            }
        }
    }
    let bitmaps = Bitmaps(info);
    let mut bitmap = BITMAP::default();
    if bitmaps.0.hbmColor.is_null()
        || unsafe {
            GetObjectW(
                bitmaps.0.hbmColor,
                size_of::<BITMAP>() as i32,
                (&mut bitmap as *mut BITMAP).cast(),
            )
        } == 0
    {
        return Err("Icon diagnostic requires a color bitmap".into());
    }
    let (width, height) = (bitmap.bmWidth, bitmap.bmHeight);
    if width <= 0 || height <= 0 || width > 256 || height > 256 {
        return Err("Icon diagnostic size outside contract".into());
    }
    let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    if dc.is_null() {
        return Err("CreateCompatibleDC failed".into());
    }
    struct Dc(HDC);
    impl Drop for Dc {
        fn drop(&mut self) {
            unsafe {
                DeleteDC(self.0);
            }
        }
    }
    let dc = Dc(dc);
    let read = |handle| -> Result<Vec<u8>> {
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let mut dib = BITMAPINFO::default();
        dib.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        // SAFETY: owned unselected bitmap, sized top-down BGRA buffer and native
        // header. GetIconInfo bitmap copies and DC are released on every exit.
        let rows = unsafe {
            GetDIBits(
                dc.0,
                handle,
                0,
                height as u32,
                pixels.as_mut_ptr().cast(),
                &mut dib,
                DIB_RGB_COLORS,
            )
        };
        if rows != height {
            return Err("GetDIBits failed/short icon raster".into());
        }
        Ok(pixels)
    };
    Ok((
        width as u32,
        height as u32,
        digest(&read(bitmaps.0.hbmColor)?),
        digest(&read(bitmaps.0.hbmMask)?),
    ))
}
