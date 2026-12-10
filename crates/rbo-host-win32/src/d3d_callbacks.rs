//! Direct3D7 enumeration -> source callback 0x40EE70. Strings and pointer-free
//! SDK D3DDEVICEDESC7 (236 bytes on x86/x64) are temporary read-only value maps.
use super::{c_void, Reply, Result, Session};
use rbo_runtime::{services::Write, Permission};
struct Context<'a> {
    session: &'a Session,
    target: u32,
    guest_context: u32,
    calls: usize,
    error: Option<String>,
}
const SCRATCH: u32 = 0x79000000;
unsafe fn string(pointer: *const u8) -> Result<Vec<u8>> {
    if pointer.is_null() {
        return Err("NULL Direct3D enumeration string".into());
    }
    let mut bytes = Vec::new();
    // SDK callback guarantees NUL-terminated strings live for this call.
    for offset in 0..1024 {
        let value = unsafe { *pointer.add(offset) };
        bytes.push(value);
        if value == 0 {
            return Ok(bytes);
        }
    }
    Err("Direct3D string exceeds supported callback budget".into())
}
unsafe extern "system" fn callback(
    description: *const u8,
    name: *const u8,
    descriptor: *const u8,
    opaque: *mut c_void,
) -> i32 {
    // SAFETY: native synchronous enumerator receives our live stack Context.
    let state = unsafe { &mut *opaque.cast::<Context>() };
    let session = state.session;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if descriptor.is_null() || state.calls >= 32 {
            return Err("Invalid/budget-exhausted Direct3D callback".into());
        }
        state.calls += 1;
        let desc = unsafe { std::ptr::read_unaligned(descriptor.cast::<[u8; 236]>()) }.to_vec();
        let description = unsafe { string(description) }?;
        let name = unsafe { string(name) }?;
        let depth = session.objects.borrow().graphics.depth;
        if depth + session.frames.borrow().len() >= 32 {
            return Err("Direct3D callback depth exhausted".into());
        }
        let base = SCRATCH + depth as u32 * 0x10000;
        let buffers = vec![
            Write {
                address: base,
                bytes: description,
            },
            Write {
                address: base + 0x1000,
                bytes: name,
            },
            Write {
                address: base + 0x2000,
                bytes: desc,
            },
        ];
        let mut mapped = vec![];
        for b in &buffers {
            let map = session.machine.borrow_mut().memory.map(
                b.address,
                b.bytes.len() as u32,
                Permission::ReadOnly,
                "Direct3D callback value",
                &b.bytes,
            );
            if let Err(error) = map {
                for (address, length) in mapped {
                    session
                        .machine
                        .borrow_mut()
                        .memory
                        .unmap_readonly(address, length)?;
                }
                return Err(error);
            }
            mapped.push((b.address, b.bytes.len() as u32));
        }
        let record = session.objects.borrow().graphics.device_records.len();
        let sequence = super::super::callback_sequence(session);
        let args = [base, base + 0x1000, base + 0x2000, state.guest_context];
        session.objects.borrow_mut().graphics.device_records.push(
            super::super::GraphicsDeviceCallbackRecord {
                sequence,
                owner_call: session.active_calls.borrow().last().copied().unwrap_or(0),
                target: state.target,
                args,
                buffers,
                depth,
                value: None,
            },
        );
        session.objects.borrow_mut().graphics.depth += 1;
        let execution =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
                let saved = session
                    .machine
                    .borrow_mut()
                    .begin_callback(state.target, &args)?;
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    super::super::drive(session, rbo_runtime::machine::CALLBACK_RETURN)
                }))
                .unwrap_or_else(|_| Err("Panic in Direct3D AOT callback".into()));
                let value = session
                    .machine
                    .borrow_mut()
                    .end_callback(saved, ran.is_ok());
                ran?;
                let value = value?;
                if value > 1 {
                    return Err("Non-BOOL Direct3D enumeration decision".into());
                }
                Ok(value)
            }))
            .unwrap_or_else(|_| Err("Panic at Direct3D callback boundary".into()));
        session.objects.borrow_mut().graphics.depth -= 1;
        let mut cleanup_error = None;
        for (address, length) in mapped {
            if let Err(e) = session
                .machine
                .borrow_mut()
                .memory
                .unmap_readonly(address, length)
            {
                cleanup_error = Some(e);
            }
        }
        if let Ok(value) = execution {
            session.objects.borrow_mut().graphics.device_records[record].value = Some(value);
        }
        if let Some(e) = cleanup_error {
            return Err(e);
        }
        execution
    }))
    .unwrap_or_else(|_| Err("Panic marshalling Direct3D enumeration".into()));
    match result {
        Ok(value) => value as i32,
        Err(error) => {
            state.error = Some(error);
            0
        }
    }
}
pub(super) fn enumerate(
    session: &Session,
    object: u32,
    target: u32,
    guest_context: u32,
) -> Result<Reply> {
    if target != 0x40ee70 || guest_context != 0xa0cf98 {
        return Err("Unverified Direct3D callback/context".into());
    }
    if session
        .objects
        .borrow()
        .graphics
        .modern_objects
        .contains(&object)
    {
        let descriptor = session
            .objects
            .borrow()
            .graphics
            .modern
            .as_ref()
            .ok_or("Missing D3D9 adapter")?
            .descriptor();
        let mut state = Context {
            session,
            target,
            guest_context,
            calls: 0,
            error: None,
        };
        // Own adapter enumerates its one verified native HAL, with the same
        // synchronous callback/value contract. No original x86 implementation.
        unsafe {
            callback(
                c"RBO Native Graphics HAL".as_ptr().cast(),
                c"Native HAL".as_ptr().cast(),
                descriptor.as_ptr(),
                &mut state as *mut _ as _,
            );
        }
        if let Some(error) = state.error {
            return Err(error);
        }
        return Ok(Reply::value(0));
    }
    let native = session
        .objects
        .borrow()
        .graphics
        .d3d_objects
        .get(&object)
        .copied()
        .ok_or("Unknown/released Direct3D7")?;
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        unsafe extern "system" fn(*const u8, *const u8, *const u8, *mut c_void) -> i32,
        *mut c_void,
    ) -> i32;
    let enumerate: Enumerate = unsafe { std::mem::transmute(super::method(native, 3)) };
    let mut state = Context {
        session,
        target,
        guest_context,
        calls: 0,
        error: None,
    };
    // No session borrow crosses into this callback-capable native operation.
    let result = unsafe { enumerate(native as _, callback, &mut state as *mut _ as _) };
    if let Some(error) = state.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_argument_values_restore_state_and_all_maps_expire() {
        let s = super::super::tests::session();
        let before = {
            let m = s.machine.borrow();
            (m.regs, m.pc, m.flags, m.fpu.control)
        };
        let description = b"Own device description\0";
        let name = b"Own device\0";
        for value in [0u32, 1, 2] {
            let mut descriptor = [0u32; 59];
            descriptor[0] = value;
            let mut state = Context {
                session: &s,
                target: 0x401010,
                guest_context: 0x1234,
                calls: 0,
                error: None,
            };
            let returned = unsafe {
                callback(
                    description.as_ptr(),
                    name.as_ptr(),
                    descriptor.as_ptr().cast(),
                    &mut state as *mut _ as _,
                )
            };
            assert_eq!(returned, if value > 1 { 0 } else { value as i32 });
            assert_eq!(state.error.is_some(), value > 1);
            let m = s.machine.borrow();
            assert_eq!((m.regs, m.pc, m.flags, m.fpu.control), before);
            for address in [SCRATCH, SCRATCH + 0x1000, SCRATCH + 0x2000] {
                assert!(m.memory.read(address, 1).is_err());
            }
            assert_eq!(s.objects.borrow().graphics.depth, 0);
        }
        assert_eq!(s.objects.borrow().graphics.device_records.len(), 3);
    }
    #[test]
    fn incomplete_mapping_rolls_back_only_its_own_buffers() {
        let s = super::super::tests::session();
        s.machine
            .borrow_mut()
            .memory
            .map(
                SCRATCH + 0x2000,
                236,
                Permission::ReadOnly,
                "own collision fixture",
                &[7; 236],
            )
            .unwrap();
        let descriptor = [0u32; 59];
        let text = b"Own\0";
        let mut state = Context {
            session: &s,
            target: 0x401010,
            guest_context: 0,
            calls: 0,
            error: None,
        };
        assert_eq!(
            unsafe {
                callback(
                    text.as_ptr(),
                    text.as_ptr(),
                    descriptor.as_ptr().cast(),
                    &mut state as *mut _ as _,
                )
            },
            0
        );
        assert!(state.error.is_some());
        let m = s.machine.borrow();
        assert!(m.memory.read(SCRATCH, 1).is_err());
        assert!(m.memory.read(SCRATCH + 0x1000, 1).is_err());
        assert_eq!(m.memory.read(SCRATCH + 0x2000, 236).unwrap(), &[7; 236]);
    }
}
