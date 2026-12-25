//! Own-window geometry only. RECT marshaled as four signed DWORDs; native HWNDs
//! remain host-side. No procedure pointer/index may pass through SetWindowLong.
use super::{Reply, Request, Result, Session};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::SetRect,
    UI::WindowsAndMessaging::*,
};
fn own(session: &Session, window: u32) -> Result<HWND> {
    if window != 0x10004 {
        return Err("Unknown own geometry HWND token".into());
    }
    session
        .objects
        .borrow()
        .windows
        .first()
        .copied()
        .ok_or("Geometry window not created".into())
}
fn bytes(rect: RECT) -> Vec<u8> {
    [rect.left, rect.top, rect.right, rect.bottom]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect()
}
/// Start with the logical canvas size. First Present applies the selected size.
pub(super) fn initial_window_geometry(style:u32,extended:u32)->Result<(u32,i32,i32)> {
    let fixed=resizable_windowed_style(style);
    let mut rect=RECT{left:0,top:0,right:640,bottom:480};
    if unsafe{AdjustWindowRectEx(&mut rect,fixed,0,extended)}==0{return Err("Cannot calculate fixed frame".into());}
    Ok((fixed,rect.right-rect.left,rect.bottom-rect.top))
}
/// Keep the source caption and enable standard Windows sizing controls.
fn resizable_windowed_style(style:u32)->u32{style | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX}
fn constrain_position(position:&mut WINDOWPOS,hwnd:HWND,outer:[i32;2])->Result<()> {
    if position.hwnd!=hwnd || outer.iter().any(|&n|n<=0){return Err("Invalid owned fixed-size position packet".into());}
    if position.flags & SWP_NOSIZE==0 {position.cx=outer[0];position.cy=outer[1];}
    Ok(())
}
/// Native sizing data stays host-side. Change only dimensions, leaving movement,
/// z-order and the source640x480 canvas intact.
pub(super) fn lock_selected_client(session:&Session,hwnd:HWND,msg:u32,l:isize)->Result<bool> {
    if !matches!(msg,WM_GETMINMAXINFO|WM_WINDOWPOSCHANGING) || l==0{return Ok(false);}
    if session.host.borrow().window_mode() == crate::display_mode::Mode::Windowed { return Ok(false); }
    let ready={let o=session.objects.borrow();o.fixed_client_ready && o.windows.first().copied()==Some(hwnd)};
    if !ready{return Ok(false);}
    // Windows owns the iconic placement, which is not a resize of the game's
    // logical canvas. Do not impose the selected visible client on that state.
    // The selected size is enforced again when the window is restored.
    if unsafe{IsIconic(hwnd)}!=0{return Ok(false);}
    let mut size=session.host.borrow().display_size().unwrap_or([640,480]);
    if session.host.borrow().window_mode()!=crate::display_mode::Mode::Windowed{if let Some(display)=&session.objects.borrow().display{size=[(display.rect.right-display.rect.left)as u32,(display.rect.bottom-display.rect.top)as u32];}}
    let mut frame=RECT{left:0,top:0,right:size[0] as i32,bottom:size[1] as i32};
    // Live owned HWND and local RECT; no source pointer or borrow crosses API.
    let style=unsafe{GetWindowLongW(hwnd,GWL_STYLE)} as u32;
    let extended=unsafe{GetWindowLongW(hwnd,GWL_EXSTYLE)} as u32;
    let dpi=unsafe{windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd)}.max(96);
    if unsafe{windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut frame,style,0,extended,dpi)}==0{return Err("Cannot calculate selected fixed frame".into());}
    let outer=[frame.right-frame.left,frame.bottom-frame.top];
    if msg==WM_GETMINMAXINFO {
        // Windows owns this writable native MINMAXINFO for the synchronous call.
        let info=unsafe{&mut *(l as *mut MINMAXINFO)};
        info.ptMinTrackSize.x=outer[0];info.ptMinTrackSize.y=outer[1];
        info.ptMaxTrackSize=info.ptMinTrackSize;
        return Ok(true);
    }
    // Native x64 WINDOWPOS includes native HWND fields. Preserve the raw pointer
    // for the source's default-forwarding path after constraining its dimensions.
    let position=unsafe{&mut *(l as *mut WINDOWPOS)};
    constrain_position(position,hwnd,outer)?;
    if session.host.borrow().window_mode()!=crate::display_mode::Mode::Windowed{if let Some(display)=&session.objects.borrow().display{if position.flags&SWP_NOMOVE==0{position.x=display.rect.left;position.y=display.rect.top;}}}
    Ok(false)
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::GetClientRectangle {
            window,
            destination,
        } => {
            let hwnd = own(session, window)?;
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let result = unsafe { GetClientRect(hwnd, &mut rect) };
            if session.manual_menu || session.host.borrow().display_size().is_some() {
                // Logical game canvas stays640x480; only native presentation scales.
                rect = RECT {left:0,top:0,right:640,bottom:480};
            }
            Ok(Reply::with_bytes(result as u32, destination, bytes(rect)))
        }
        Request::SetRectangle {
            destination,
            coordinates,
        } => {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let value = unsafe {
                SetRect(
                    &mut rect,
                    coordinates[0],
                    coordinates[1],
                    coordinates[2],
                    coordinates[3],
                )
            };
            Ok(Reply::with_bytes(value as u32, destination, bytes(rect)))
        }
        Request::AdjustRectangle {
            destination,
            coordinates,
            style,
            menu,
        } => {
            let mut rect = RECT {
                left: coordinates[0],
                top: coordinates[1],
                right: coordinates[2],
                bottom: coordinates[3],
            };
            let value = unsafe { AdjustWindowRect(&mut rect, style, menu as i32) };
            Ok(Reply::with_bytes(value as u32, destination, bytes(rect)))
        }
        Request::GetDesktopWindow => {
            let desktop = unsafe { GetDesktopWindow() };
            Ok(Reply::value(if desktop.is_null() { 0 } else { 0x10007 }))
        }
        Request::GetWindowRectangle {
            window,
            destination,
        } => {
            let hwnd = if window == 0x10007 {
                unsafe { GetDesktopWindow() }
            } else {
                own(session, window)?
            };
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let value = unsafe { GetWindowRect(hwnd, &mut rect) };
            Ok(Reply::with_bytes(value as u32, destination, bytes(rect)))
        }
        Request::SetWindowStyle { window, style } => {
            let hwnd = own(session, window)?;
            let style=if session.host.borrow().window_mode()!=crate::display_mode::Mode::Windowed&&(session.objects.borrow().fixed_client_ready){(style&!WS_OVERLAPPEDWINDOW)|WS_POPUP}else if session.manual_menu{resizable_windowed_style(style)}else{style};
            // Scalar GWL_STYLE only. Native LONG is 32-bit on both architectures.
            let old = unsafe { SetWindowLongA(hwnd, GWL_STYLE, style as i32) };
            Ok(Reply::value(old as u32))
        }
        Request::PositionOwnWindow {
            window,
            x,
            y,
            flags,
        } => {
            if ![5, 0x201].contains(&flags) {
                return Err("Unverified startup positioning flags".into());
            }
            let hwnd = own(session, window)?;
            // Source438820/46C400: HWND_TOP or ignored insert-after, NOSIZE;
            // real API can reenter the source WndProc. No VM/RefCell guard spans it.
            let value = unsafe { SetWindowPos(hwnd, HWND_TOP, x, y, 0, 0, flags) };
            if value == 0 {
                Ok(Reply::failure(0, unsafe {
                    windows_sys::Win32::Foundation::GetLastError()
                }))
            } else {
                Ok(Reply::value(value as u32))
            }
        }
        Request::MoveOwnWindow {
            window,
            x,
            y,
            width,
            height,
            repaint,
        } => {
            let hwnd = own(session, window)?;
            let value = unsafe { MoveWindow(hwnd, x, y, width, height, repaint as i32) };
            Ok(Reply::value(value as u32))
        }
        Request::GetScreenMetric { index } => {
            if index != 0 && index != 1 {
                return Err("Unverified screen metric index".into());
            }
            Ok(Reply::value(unsafe { GetSystemMetrics(index) } as u32))
        }
        _ => Err("Unsupported window geometry service".into()),
    }
}

#[cfg(test)]
mod fixed_tests {
    use super::*;
    #[test]fn windowed_style_enables_resize_minimize_and_maximize(){
        let style=resizable_windowed_style(WS_OVERLAPPEDWINDOW);
        assert_ne!(style&WS_MINIMIZEBOX,0);assert_ne!(style&WS_SYSMENU,0);assert_eq!(style & (WS_THICKFRAME | WS_MAXIMIZEBOX), WS_THICKFRAME | WS_MAXIMIZEBOX);
        assert_eq!(resizable_windowed_style(style),style);
    }
    #[test]
    fn fixed_client_rejects_size_changes_without_blocking_position_or_native_handles() {
        let hwnd=0x123456789abcusize as HWND;
        let after=0xabc123456789usize as HWND;
        let mut p=WINDOWPOS{hwnd,hwndInsertAfter:after,x:-120,y:48,cx:1920,cy:1080,flags:SWP_NOZORDER};
        constrain_position(&mut p,hwnd,[1296,759]).unwrap();
        assert_eq!((p.x,p.y,p.cx,p.cy),(-120,48,1296,759));
        assert_eq!(p.hwndInsertAfter,after);assert_eq!(p.flags,SWP_NOZORDER);
        p.flags=SWP_NOSIZE;p.cx=0;p.cy=0;
        constrain_position(&mut p,hwnd,[1296,759]).unwrap();assert_eq!((p.cx,p.cy),(0,0));
        assert!(constrain_position(&mut p,1usize as HWND,[1296,759]).is_err());
        assert!(constrain_position(&mut p,hwnd,[0,759]).is_err());
    }
}
