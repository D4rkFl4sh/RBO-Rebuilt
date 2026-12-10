//! Window-bound clipping, native identities kept in the graphics registry.
use super::{c_void, ptr, Reply, Request, Result, Session};
use rbo_runtime::com32;
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::CreateDrawClipper {
            object,
            destination,
        } => {
            let native = super::pointer(session, object)?;
            let guest = super::super::reserve_com_object(session)?;
            type Create =
                unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, *mut c_void) -> i32;
            let create: Create = unsafe { std::mem::transmute(super::method(native, 4)) };
            let mut clipper = ptr::null_mut();
            let result = unsafe { create(native as _, 0, &mut clipper, ptr::null_mut()) };
            if result == 0 {
                if clipper.is_null() {
                    return Err("CreateClipper succeeded with NULL interface".into());
                }
                session
                    .objects
                    .borrow_mut()
                    .graphics
                    .clippers
                    .insert(guest, clipper as usize);
                let mut reply = Reply::with_bytes(0, destination, guest.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: guest,
                    bytes: com32::CLIPPER_VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !clipper.is_null() {
                    return Err("Failed CreateClipper returned unexpected object".into());
                }
                Ok(Reply::with_bytes(
                    result as u32,
                    destination,
                    0u32.to_le_bytes().to_vec(),
                ))
            }
        }
        Request::DrawClipperRelease { object } => {
            let p = session
                .objects
                .borrow_mut()
                .graphics
                .clippers
                .remove(&object)
                .ok_or("Unknown/released clipper")?;
            Ok(Reply::value(unsafe { super::release(p) }))
        }
        Request::DrawClipperSetWindow { object, window } => {
            if window != 0x10004 {
                return Err("Unknown clipper HWND token".into());
            }
            let p = session
                .objects
                .borrow()
                .graphics
                .clippers
                .get(&object)
                .copied()
                .ok_or("Unknown/released clipper")?;
            let hwnd = session
                .objects
                .borrow()
                .windows
                .first()
                .copied()
                .ok_or("Clipper window not created")?;
            type Set = unsafe extern "system" fn(
                *mut c_void,
                u32,
                windows_sys::Win32::Foundation::HWND,
            ) -> i32;
            let set: Set = unsafe { std::mem::transmute(super::method(p, 8)) };
            Ok(Reply::value(unsafe { set(p as _, 0, hwnd) } as u32))
        }
        Request::DrawSurfaceSetClipper { object, clipper } => {
            let surface = session
                .objects
                .borrow()
                .graphics
                .surfaces
                .get(&object)
                .map(|s| s.pointer)
                .ok_or("Unknown/released surface")?;
            let p = if clipper == 0 {
                0
            } else {
                session
                    .objects
                    .borrow()
                    .graphics
                    .clippers
                    .get(&clipper)
                    .copied()
                    .ok_or("Unknown/released clipper")?
            };
            type Set = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
            let set: Set = unsafe { std::mem::transmute(super::method(surface, 28)) };
            Ok(Reply::value(unsafe { set(surface as _, p as _) } as u32))
        }
        _ => Err("Unsupported clipper service".into()),
    }
}
