//! Group: native ABI proof. Message-only window, no game files or visible UI.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
mod windows_probe {
    use rbo_bridge_experiment::{Bridge, HandleKind};
    use rbo_x87_experiment::{Context, Result};
    use std::{
        cell::RefCell,
        ffi::CString,
        panic::{catch_unwind, AssertUnwindSafe},
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleA,
        UI::WindowsAndMessaging::*,
    };
    const SUM: u32 = WM_APP + 41;
    const NEGATIVE: u32 = WM_APP + 42;
    const UNKNOWN: u32 = WM_APP + 43;
    thread_local! {
        static BRIDGE:RefCell<Option<Bridge>>=const {RefCell::new(None)};
        static FAILURE:RefCell<Option<String>>=const {RefCell::new(None)};
    }

    // Group: synthetic compiled guest procedures. Four arguments and RET 16 shape
    // matches the observed RBO window callback ABI, without claiming to translate it.
    fn guest_sum(c: &mut Context) -> Result<()> {
        let esp = c.regs[4];
        let hwnd = c.read32(esp + 4)?;
        let a = c.read32(esp + 12)?;
        let b = c.read32(esp + 16)?;
        c.write32(0x102000, hwnd)?;
        c.write32(0x102004, c.read32(0x102004)?.wrapping_add(1))?;
        c.regs[0] = a.wrapping_add(b);
        c.eip = c.pop32()?;
        c.regs[4] += 16;
        Ok(())
    }
    fn guest_negative(c: &mut Context) -> Result<()> {
        c.regs[0] = (-5i32) as u32;
        c.eip = c.pop32()?;
        c.regs[4] += 16;
        Ok(())
    }

    // Group: native callback boundary. Only our custom messages enter guest32.
    // OS lifecycle messages use DefWindowProc: generic RBO message marshalling remains F3 work.
    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if ![SUM, NEGATIVE, UNKNOWN].contains(&msg) {
            // SAFETY: Windows supplies the live HWND and message arguments to this callback.
            return unsafe { DefWindowProcA(hwnd, msg, w, l) };
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            BRIDGE.with(|slot| -> Result<isize> {
                let mut slot = slot
                    .try_borrow_mut()
                    .map_err(|_| "Reentrant bridge borrow")?;
                let bridge = slot.as_mut().ok_or("Bridge not initialized")?;
                let w = u32::try_from(w).map_err(|_| "WPARAM exceeds guest32")?;
                let l = u32::try_from(l).map_err(|_| "LPARAM exceeds guest32")?;
                let token = bridge.handle(HandleKind::Window, hwnd as usize)?;
                let target = match msg {
                    SUM => 0x401000,
                    NEGATIVE => 0x401010,
                    _ => 0xDEAD0000,
                };
                Ok(bridge.callback_stdcall(target, &[token, msg, w, l])? as i32 as isize)
            })
        }));
        match result {
            Ok(Ok(value)) => value,
            failure => {
                let text = match failure {
                    Ok(Err(e)) => e,
                    _ => "Panic caught at native callback boundary".into(),
                };
                FAILURE.with(|slot| {
                    if let Ok(mut slot) = slot.try_borrow_mut() {
                        *slot = Some(text);
                    }
                });
                0
            }
        }
    }

    fn invoke_import(bridge: &mut Bridge, name: &str) -> Result<()> {
        if name != "KERNEL32.dll!GetModuleHandleA" {
            return Err(format!("Unimplemented import {name}"));
        }
        let sp = bridge.context.regs[4];
        if bridge.context.read32(sp + 4)? != 0 {
            return Err("Only NULL module name proven in this probe".into());
        }
        // SAFETY: NULL requests current process module, with no dereferenced guest pointer.
        let native = unsafe { GetModuleHandleA(ptr::null()) };
        let token = bridge.handle(HandleKind::Module, native as usize)?;
        bridge.context.regs[0] = token;
        bridge.context.eip = bridge.context.pop32()?;
        bridge.context.regs[4] += 4;
        Ok(())
    }

    struct NativeWindow {
        hwnd: HWND,
        instance: *mut std::ffi::c_void,
        class: CString,
    }
    impl NativeWindow {
        fn create(instance: *mut std::ffi::c_void) -> Result<Self> {
            let class =
                CString::new(format!("RBO_Native_ABI_Probe_{}", std::process::id())).unwrap();
            // SAFETY: WNDCLASSA is zero-initializable; strings/callback remain valid until cleanup.
            let mut wc: WNDCLASSA = unsafe { std::mem::zeroed() };
            wc.lpfnWndProc = Some(wndproc);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr().cast();
            // SAFETY: initialized class fields; no borrowed temporary data is stored by Windows.
            if unsafe { RegisterClassA(&wc) } == 0 {
                return Err("RegisterClassA failed".into());
            }
            // SAFETY: owned class/instance, message-only parent; no visible window or guest pointers.
            let hwnd = unsafe {
                CreateWindowExA(
                    0,
                    class.as_ptr().cast(),
                    class.as_ptr().cast(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    ptr::null_mut(),
                    instance,
                    ptr::null(),
                )
            };
            if hwnd.is_null() {
                // SAFETY: no window exists for this owned class.
                unsafe { UnregisterClassA(class.as_ptr().cast(), instance) };
                return Err("CreateWindowExA failed".into());
            }
            Ok(Self {
                hwnd,
                instance,
                class,
            })
        }
        fn close(mut self) -> Result<()> {
            // SAFETY: owned live HWND and class; cleanup remains on the creating thread.
            if unsafe { DestroyWindow(self.hwnd) } == 0 {
                return Err("DestroyWindow failed".into());
            }
            self.hwnd = ptr::null_mut();
            if unsafe { UnregisterClassA(self.class.as_ptr().cast(), self.instance) } == 0 {
                return Err("UnregisterClassA failed".into());
            }
            self.instance = ptr::null_mut();
            Ok(())
        }
    }
    impl Drop for NativeWindow {
        fn drop(&mut self) {
            // SAFETY: created and dropped on this thread, ownership has not escaped this probe.
            unsafe {
                if !self.hwnd.is_null() {
                    DestroyWindow(self.hwnd);
                }
                if !self.instance.is_null() {
                    UnregisterClassA(self.class.as_ptr().cast(), self.instance);
                }
            }
        }
    }

    pub fn run() -> Result<()> {
        let mut bridge = Bridge::new()?;
        bridge.register(0x401000, guest_sum)?;
        bridge.register(0x401010, guest_negative)?;
        bridge.context.push32(0)?;
        bridge.context.push32(0xBADF00D)?;
        invoke_import(&mut bridge, "KERNEL32.dll!GetModuleHandleA")?;
        if bridge.context.eip != 0xBADF00D || bridge.context.regs[4] != 0x120000 {
            return Err("Import stdcall cleanup mismatch".into());
        }
        let instance = bridge.resolve_handle(bridge.context.regs[0], HandleKind::Module)?;
        if !invoke_import(&mut bridge, "UNKNOWN.dll!Missing")
            .unwrap_err()
            .contains("Unimplemented")
        {
            return Err("Unknown import did not fail".into());
        }
        BRIDGE.with(|slot| *slot.borrow_mut() = Some(bridge));
        let window = NativeWindow::create(instance as *mut _)?;
        // SAFETY: send only our custom messages to our own same-thread message-only HWND.
        let (sum, negative) = unsafe {
            (
                SendMessageA(window.hwnd, SUM, 1234, 5678),
                SendMessageA(window.hwnd, NEGATIVE, 0, 0),
            )
        };
        if sum != 6912 || negative != -5 {
            return Err("Native callback result mismatch".into());
        }
        let unknown = unsafe { SendMessageA(window.hwnd, UNKNOWN, 0, 0) };
        let error = FAILURE
            .with(|s| s.borrow_mut().take())
            .ok_or("Unknown callback did not fail visibly")?;
        if unknown != 0 || !error.contains("Untranslated") {
            return Err(error);
        }
        let wide = unsafe { SendMessageA(window.hwnd, SUM, 1usize << 40, 0) };
        let width_error = FAILURE
            .with(|s| s.borrow_mut().take())
            .ok_or("Oversized native argument was truncated")?;
        if wide != 0 || !width_error.contains("exceeds guest32") {
            return Err(width_error);
        }
        let (token, callback_count) = BRIDGE.with(|slot| -> Result<_> {
            let slot = slot.borrow();
            let b = slot.as_ref().ok_or("Missing context")?;
            Ok((b.context.read32(0x102000)?, b.context.read32(0x102004)?))
        })?;
        if callback_count != 1 {
            return Err("Sum callback count mismatch".into());
        }
        window.close()?;
        BRIDGE.with(|slot| -> Result<()> {
            let mut slot = slot.borrow_mut();
            let b = slot.as_mut().ok_or("Missing bridge")?;
            b.remove_handle(token)?;
            if b.resolve_handle(token, HandleKind::Window).is_ok() {
                return Err("Stale handle accepted".into());
            }
            Ok(())
        })?;
        BRIDGE.with(|s| *s.borrow_mut() = None);
        println!(
            "{}",
            serde_json::json!({"native_pointer_bits":usize::BITS,"get_module_handle_import":true,
            "stdcall_cleanup":true,"native_callback_sum":sum,"signed_lresult":negative,"sum_callback_count":callback_count,
            "unknown_import_rejected":true,"unknown_target_rejected":true,"wide_argument_rejected":true,"stale_handle_rejected":true,
            "message_only_window":true,"window_destroyed":true,"class_unregistered":true,"game_started":false})
        );
        Ok(())
    }
}

fn main() {
    #[cfg(windows)]
    if let Err(error) = windows_probe::run() {
        eprintln!("Bridge probe failed: {error}");
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    {
        eprintln!("Native bridge probe requires Windows");
        std::process::exit(1);
    }
}
