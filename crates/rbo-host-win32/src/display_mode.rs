//! Own native window/display modes. Guest screen coordinates remain640x480.
use rbo_runtime::Result;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Windowed,
    Fullscreen,
    Borderless,
}
impl Mode {
    pub(crate) fn parse(s: &str) -> Result<Self> {
        match s.trim() {
            "windowed" => Ok(Self::Windowed),
            "fullscreen" => Ok(Self::Fullscreen),
            "borderless" => Ok(Self::Borderless),
            _ => Err("Invalid window mode".into()),
        }
    }
}
pub(crate) struct PixelCoordinates(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);
impl Drop for PixelCoordinates {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(self.0);
        }
    }
}
pub(crate) fn pixel_coordinates() -> Option<PixelCoordinates> {
    let old = unsafe {
        windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };
    (!old.is_null()).then(|| PixelCoordinates(old))
}
pub(crate) struct Display {
    device: [u16; 32],
    original: Option<DEVMODEW>,
    pub rect: RECT,
}
impl Drop for Display {
    fn drop(&mut self) {
        if let Some(mut original) = self.original.take() {
            let result = unsafe {
                ChangeDisplaySettingsExW(
                    self.device.as_ptr(),
                    &mut original,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                )
            };
            eprintln!("RBO_DISPLAY restore result={result}");
        }
    }
}
pub(crate) fn apply(hwnd: HWND, mode: Mode, size: [u32; 2]) -> Result<Display> {
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info as *mut _ as *mut MONITORINFO) } == 0 {
        return Err("Cannot query game monitor".into());
    }
    let mut display = Display {
        device: info.szDevice,
        original: None,
        rect: info.monitorInfo.rcMonitor,
    };
    if mode == Mode::Fullscreen {
        let mut current: DEVMODEW = unsafe { std::mem::zeroed() };
        current.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe {
            EnumDisplaySettingsW(display.device.as_ptr(), ENUM_CURRENT_SETTINGS, &mut current)
        } == 0
        {
            return Err("Cannot read current monitor mode".into());
        }
        let mut chosen = None;
        let mut index = 0;
        loop {
            let mut candidate: DEVMODEW = unsafe { std::mem::zeroed() };
            candidate.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if unsafe { EnumDisplaySettingsW(display.device.as_ptr(), index, &mut candidate) } == 0
            {
                break;
            }
            index += 1;
            if candidate.dmPelsWidth == size[0]
                && candidate.dmPelsHeight == size[1]
                && candidate.dmBitsPerPel == 32
                && chosen.as_ref().is_none_or(|old: &DEVMODEW| {
                    candidate
                        .dmDisplayFrequency
                        .abs_diff(current.dmDisplayFrequency)
                        < old.dmDisplayFrequency.abs_diff(current.dmDisplayFrequency)
                })
            {
                chosen = Some(candidate);
            }
        }
        let mut selected =
            chosen.ok_or("Selected fullscreen resolution is not supported by this monitor")?;
        selected.dmDriverExtra = 0;
        selected.dmFields =
            DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY | DM_DISPLAYFLAGS;
        let test = unsafe {
            ChangeDisplaySettingsExW(
                display.device.as_ptr(),
                &mut selected,
                std::ptr::null_mut(),
                CDS_TEST,
                std::ptr::null(),
            )
        };
        if test != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("Fullscreen mode test failed: {test}"));
        }
        let result = unsafe {
            ChangeDisplaySettingsExW(
                display.device.as_ptr(),
                &mut selected,
                std::ptr::null_mut(),
                CDS_FULLSCREEN,
                std::ptr::null(),
            )
        };
        if result != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("Fullscreen mode switch failed: {result}"));
        }
        display.original = Some(current);
        display.rect.right = display.rect.left + size[0] as i32;
        display.rect.bottom = display.rect.top + size[1] as i32;
        eprintln!(
            "RBO_DISPLAY fullscreen={}x{} hz={}",
            size[0], size[1], selected.dmDisplayFrequency
        );
    }
    if mode != Mode::Windowed {
        let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
        unsafe {
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                ((style & !(WS_OVERLAPPEDWINDOW)) | WS_POPUP) as i32,
            );
        }
        let r = display.rect;
        if unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOP,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            )
        } == 0
        {
            return Err("Cannot apply fullscreen window rectangle".into());
        }
    }
    Ok(display)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_are_explicit() {
        assert_eq!(Mode::parse("windowed").unwrap(), Mode::Windowed);
        assert_eq!(Mode::parse("fullscreen").unwrap(), Mode::Fullscreen);
        assert_eq!(Mode::parse("borderless").unwrap(), Mode::Borderless);
        assert!(Mode::parse("exclusive-ish").is_err());
    }
}
