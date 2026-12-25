//! Group: bounded IME handles for source 0x46C770/0x46C7D0 and IMM32 thunks.
//! Inputs are guest tokens. Effects are native IME calls on our session window.
//! No native pointer is truncated, and no RefCell borrow survives native calls.
use super::{Reply, Request, Result, Session};
use std::{collections::BTreeMap, ptr};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Input::Ime::*, WindowsAndMessaging::DestroyWindow},
};

struct Context {
    window: usize,
    native: usize,
    original_open: i32,
    debt: u32,
}
#[derive(Default)]
pub(super) struct ImeObjects {
    contexts: BTreeMap<u32, Context>,
    windows: BTreeMap<u32, usize>,
    next_window: u32,
    detached: BTreeMap<usize, usize>,
}
impl ImeObjects {
    pub(super) fn cleanup(&mut self) {
        // SAFETY: own live runtime windows; restore only this probe's changes.
        // This is host cleanup after the bounded stop, not extra guest behavior.
        unsafe {
            for (&window, &context) in &self.detached {
                ImmAssociateContext(window as HWND, context as _);
            }
            for context in self.contexts.values_mut() {
                ImmSetOpenStatus(context.native as _, context.original_open);
                while context.debt != 0 {
                    ImmReleaseContext(context.window as HWND, context.native as _);
                    context.debt -= 1;
                }
            }
        }
        self.detached.clear();
    }
}
fn window(session: &Session, token: u32) -> Result<HWND> {
    if token != 0x10004 {
        return Err("IME requires the own session window token".into());
    }
    session
        .objects
        .borrow()
        .windows
        .first()
        .copied()
        .ok_or_else(|| "IME window not created".into())
}
fn context(session: &Session, token: u32) -> Result<usize> {
    session
        .objects
        .borrow()
        .ime
        .contexts
        .get(&token)
        .filter(|c| c.debt != 0)
        .map(|c| c.native)
        .ok_or_else(|| "Unknown or released HIMC token".into())
}
/// Source439E86 destroys the owned main HWND when its message loop finishes.
/// Keep its token live throughout synchronous WM_DESTROY/WM_NCDESTROY callbacks;
/// remove ownership only after native success, avoiding a second destroy at Drop.
fn destroy_main_with(session:&Session,destroy:impl FnOnce(HWND)->i32)->Result<Reply>{
    let hwnd=window(session,0x10004)?;
    // No objects/machine borrow crosses a callback-capable native operation.
    let result=destroy(hwnd);
    if result==0{
        let mut reply=Reply::value(0);
        reply.last_error=Some(unsafe{windows_sys::Win32::Foundation::GetLastError()});
        return Ok(reply);
    }
    let mut objects=session.objects.borrow_mut();
    objects.windows.retain(|&w|w!=hwnd);
    // Windows destroys the window's associated default IME context. Expire
    // tokens instead of restoring/releasing handles against an already dead HWND.
    objects.ime.contexts.retain(|_,c|c.window!=hwnd as usize);
    objects.ime.detached.remove(&(hwnd as usize));
    objects.ime.windows.clear();
    Ok(Reply::value(result as u32))
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    if matches!(request,Request::DestroyWindow{window:0x10004}){
        if session.manual_menu && session.frames.borrow().is_empty() {
            // Main loop exit (return 00439E86). Match the title-bar close path:
            // NativeObjects drops the HWND once, after IME cleanup and callback
            // deactivation. WM_DESTROY must not reenter guest cleanup at 00438D60.
            window(session, 0x10004)?;
            session.manual_closed.set(true);
            return Ok(Reply::value(1));
        }
        return destroy_main_with(session,|hwnd|unsafe{DestroyWindow(hwnd)});
    }
    // SAFETY: APIs receive native handles recovered by kind/ownership checks.
    // All lookups copy values before the native API can reenter the guest.
    let value = unsafe {
        match *request {
            Request::ImmGetContext { window: token } => {
                let hwnd = window(session, token)?;
                let native = ImmGetContext(hwnd);
                if native.is_null() {
                    0
                } else {
                    let open = ImmGetOpenStatus(native);
                    let mut objects = session.objects.borrow_mut();
                    let ime = &mut objects.ime;
                    if let Some((&key, c)) = ime
                        .contexts
                        .iter_mut()
                        .find(|(_, c)| c.window == hwnd as usize && c.native == native as usize)
                    {
                        c.debt = c.debt.checked_add(1).ok_or("IME acquire count overflow")?;
                        key
                    } else {
                        let key = 0x62000000u32
                            .checked_add(ime.contexts.len() as u32)
                            .ok_or("IME token overflow")?;
                        ime.contexts.insert(
                            key,
                            Context {
                                window: hwnd as usize,
                                native: native as usize,
                                original_open: open,
                                debt: 1,
                            },
                        );
                        key
                    }
                }
            }
            Request::ImmSetOpenStatus {
                context: token,
                open,
            } => {
                let native = context(session, token)?;
                ImmSetOpenStatus(native as _, open as i32) as u32
            }
            Request::ImmAssociateContext {
                window: token,
                context: 0,
            } => {
                let hwnd = window(session, token)?;
                let old = ImmAssociateContext(hwnd, ptr::null_mut());
                if old.is_null() {
                    0
                } else {
                    let mut objects = session.objects.borrow_mut();
                    objects
                        .ime
                        .detached
                        .entry(hwnd as usize)
                        .or_insert(old as usize);
                    let key = objects
                        .ime
                        .contexts
                        .iter()
                        .find(|(_, c)| c.window == hwnd as usize && c.native == old as usize)
                        .map(|(&key, _)| key)
                        .ok_or("Associated HIMC was not acquired by this session")?;
                    key
                }
            }
            Request::ImmGetDefaultIMEWnd { window: token } => {
                let hwnd = window(session, token)?;
                let native = ImmGetDefaultIMEWnd(hwnd);
                if native.is_null() {
                    0
                } else {
                    let mut objects = session.objects.borrow_mut();
                    if let Some((&key, _)) = objects
                        .ime
                        .windows
                        .iter()
                        .find(|(_, v)| **v == native as usize)
                    {
                        key
                    } else {
                        let key = 0x61000000u32
                            .checked_add(objects.ime.next_window)
                            .ok_or("IME window token overflow")?;
                        objects.ime.next_window = objects
                            .ime
                            .next_window
                            .checked_add(1)
                            .ok_or("IME window counter overflow")?;
                        objects.ime.windows.insert(key, native as usize);
                        key
                    }
                }
            }
            Request::ImmReleaseContext {
                window: token,
                context: key,
            } => {
                let hwnd = window(session, token)?;
                let native = context(session, key)?;
                if session.objects.borrow().ime.contexts[&key].window != hwnd as usize {
                    return Err("HIMC belongs to another window".into());
                }
                let result = ImmReleaseContext(hwnd, native as _);
                if result != 0 {
                    session
                        .objects
                        .borrow_mut()
                        .ime
                        .contexts
                        .get_mut(&key)
                        .unwrap()
                        .debt -= 1;
                }
                result as u32
            }
            Request::DestroyWindow { window: token } => {
                let native = *session.objects.borrow().ime.windows.get(&token).ok_or(
                    "DestroyWindow only supports observed IME auxiliary windows in this cut",
                )?;
                let result = DestroyWindow(native as HWND);
                if result != 0 {
                    session.objects.borrow_mut().ime.windows.remove(&token);
                }
                result as u32
            }
            _ => {
                return Err(
                    "IME request outside bounded contract (only NULL association supported)".into(),
                )
            }
        }
    };
    Ok(Reply::value(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NativeHost;
    use rbo_runtime::{Flow, Machine, Memory};
    use std::cell::{Cell, RefCell};
    use windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExA;

    #[test]
    fn native_ime_tokens_detach_restore_and_release_on_own_thread() {
        std::thread::spawn(|| {
            // Hidden own STATIC window: no guest callback or original process.
            let hwnd = unsafe {
                CreateWindowExA(
                    0,
                    c"STATIC".as_ptr().cast(),
                    c"RBO IME test".as_ptr().cast(),
                    0,
                    0,
                    0,
                    1,
                    1,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null(),
                )
            };
            assert!(!hwnd.is_null());
            fn unused(_: &mut Machine) -> Result<Flow> {
                Err("No guest callback expected in STATIC test".into())
            }
            let mut objects = super::super::NativeObjects::default();
            objects.windows.push(hwnd);
            let mut session = Session {
                next_call: Cell::new(1),
                active_calls: RefCell::new(vec![]),
                queued: RefCell::new(BTreeMap::new()),
                replies: RefCell::new(vec![]),
                machine: rbo_runtime::shared::SharedMachine::new(
                    Machine::from_image(Memory::default(), vec![], b"", false).unwrap(),
                ),
                host: RefCell::new(NativeHost::new(None).unwrap()),
                dispatch: unused,
                target: 0,
                active: Cell::new(false),
                frames: RefCell::new(vec![]),
                failure: RefCell::new(None),
                application: true,
            deadline: None,
            manual_menu: false,
            windowed_placement: Cell::new(None),
            manual_closed: std::cell::Cell::new(false),
            focused: std::cell::Cell::new(true),
                objects: RefCell::new(objects),
                callback_messages: RefCell::new(vec![]),
                records: RefCell::new(vec![]),
            };
            assert!(invoke(&session, &Request::ImmGetContext { window: 0xdeadbeef }).is_err());
            assert!(invoke(
                &session,
                &Request::ImmSetOpenStatus {
                    context: 0xdeadbeef,
                    open: false
                }
            )
            .is_err());
            let token = invoke(&session, &Request::ImmGetContext { window: 0x10004 })
                .unwrap()
                .value;
            if token != 0 {
                assert_ne!(context(&session, token).unwrap(), 0);
                let original_native = context(&session, token).unwrap();
                let original_open = session.objects.borrow().ime.contexts[&token].original_open;
                invoke(
                    &session,
                    &Request::ImmSetOpenStatus {
                        context: token,
                        open: false,
                    },
                )
                .unwrap();
                assert_eq!(
                    invoke(
                        &session,
                        &Request::ImmAssociateContext {
                            window: 0x10004,
                            context: 0
                        }
                    )
                    .unwrap()
                    .value,
                    token
                );
                assert_eq!(
                    invoke(&session, &Request::ImmGetContext { window: 0x10004 })
                        .unwrap()
                        .value,
                    0
                );
                assert_ne!(
                    invoke(
                        &session,
                        &Request::ImmReleaseContext {
                            window: 0x10004,
                            context: token
                        }
                    )
                    .unwrap()
                    .value,
                    0
                );
                assert!(context(&session, token).is_err());
                assert!(invoke(
                    &session,
                    &Request::ImmReleaseContext {
                        window: 0x10004,
                        context: token
                    }
                )
                .is_err());
                session.objects.borrow_mut().ime.cleanup();
                let restored = unsafe { ImmGetContext(hwnd) };
                assert_eq!(restored as usize, original_native);
                assert_eq!(unsafe { ImmGetOpenStatus(restored) }, original_open);
                assert_ne!(unsafe { ImmReleaseContext(hwnd, restored) }, 0);
            }
            // Drop restores association/open status and destroys our hidden window.
            assert!(invoke(&session,&Request::DestroyWindow{window:0xdeadbeef}).is_err());
            session.manual_menu = true;
            assert_eq!(invoke(&session, &Request::DestroyWindow { window: 0x10004 }).unwrap().value, 1);
            assert!(session.manual_closed.get());
            assert_eq!(window(&session, 0x10004).unwrap(), hwnd);
            session.manual_menu = false;
            session.manual_closed.set(false);
            // A failed native destruction must retain ownership and native error.
            let failed=destroy_main_with(&session,|native|{
                assert_eq!(native,hwnd);
                assert_eq!(session.objects.borrow_mut().windows[0],hwnd);
                unsafe{windows_sys::Win32::Foundation::SetLastError(5);}
                0
            }).unwrap();
            assert_eq!(failed.value,0);assert_eq!(failed.last_error,Some(5));
            assert_eq!(session.objects.borrow().windows[0],hwnd);
            let destroyed=invoke(&session,&Request::DestroyWindow{window:0x10004}).unwrap();
            assert_ne!(destroyed.value,0);
            assert_eq!(unsafe{windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(hwnd)},0);
            assert!(session.objects.borrow().windows.is_empty());
            assert!(session.objects.borrow().ime.contexts.is_empty());
            assert!(session.objects.borrow().ime.detached.is_empty());
            assert!(invoke(&session,&Request::DestroyWindow{window:0x10004}).is_err());
        })
        .join()
        .unwrap();
    }
}
