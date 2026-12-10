//! Group: pixel-format enumeration, source callbacks0x40EE00/0x40EFD0. SDK
//! DDPIXELFORMAT is32 pointer-free bytes on x86/x64. Temporary RO value mapping;
//! native pointers never enter the translated machine. No depth surface yet.
use super::{c_void, Reply, Result, Session};
use rbo_runtime::Permission;
const SCRATCH: u32 = 0x7a000000;
struct Context<'a> {
    session: &'a Session,
    target: u32,
    context: u32,
    calls: usize,
    error: Option<String>,
}
unsafe extern "system" fn callback(format: *const u8, opaque: *mut c_void) -> i32 {
    // SAFETY: synchronous native enumerator receives our live stack context.
    let state = unsafe { &mut *opaque.cast::<Context>() };
    let session = state.session;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if format.is_null() || state.calls >= 128 {
            return Err("Invalid/budget-exhausted depth enumeration".into());
        }
        if unsafe { std::ptr::read_unaligned(format.cast::<u32>()) } != 32 {
            return Err("Unexpected DDPIXELFORMAT size".into());
        }
        state.calls += 1;
        let bytes = unsafe { std::ptr::read_unaligned(format.cast::<[u8; 32]>()) };
        let depth = session.objects.borrow().graphics.depth;
        if depth + session.frames.borrow().len() >= 32 {
            return Err("Depth-format callback nesting exhausted".into());
        }
        let address = SCRATCH + depth as u32 * 0x1000;
        session.machine.borrow_mut().memory.map(
            address,
            32,
            Permission::ReadOnly,
            "depth-format callback value",
            &bytes,
        )?;
        let record = session.objects.borrow().graphics.records.len();
        let sequence = super::super::callback_sequence(session);
        session
            .objects
            .borrow_mut()
            .graphics
            .records
            .push(super::super::InputCallbackRecord {
                sequence,
                owner_call: session.active_calls.borrow().last().copied().unwrap_or(0),
                target: state.target,
                args: [address, state.context],
                instance: bytes.to_vec(),
                depth,
                value: None,
            });
        session.objects.borrow_mut().graphics.depth += 1;
        let execution =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
                let saved = session
                    .machine
                    .borrow_mut()
                    .begin_callback(state.target, &[address, state.context])?;
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    super::super::drive(session, rbo_runtime::machine::CALLBACK_RETURN)
                }))
                .unwrap_or_else(|_| Err("Panic in depth-format AOT callback".into()));
                let value = session
                    .machine
                    .borrow_mut()
                    .end_callback(saved, ran.is_ok());
                ran?;
                let value = value?;
                if value > 1 {
                    return Err("Non-BOOL depth enumeration decision".into());
                }
                Ok(value)
            }))
            .unwrap_or_else(|_| Err("Panic at depth callback boundary".into()));
        session.objects.borrow_mut().graphics.depth -= 1;
        let cleanup = session
            .machine
            .borrow_mut()
            .memory
            .unmap_readonly(address, 32);
        if let Ok(value) = execution {
            session.objects.borrow_mut().graphics.records[record].value = Some(value);
        }
        cleanup?;
        execution
    }))
    .unwrap_or_else(|_| Err("Panic marshalling depth format".into()));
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
    guid: [u8; 16],
    target: u32,
    context: u32,
) -> Result<Reply> {
    if target != 0x40ee00 {
        return Err("Unverified depth callback".into());
    }
    let mut state = Context {
        session,
        target,
        context,
        calls: 0,
        error: None,
    };
    let modern = session
        .objects
        .borrow()
        .graphics
        .modern_objects
        .contains(&object);
    if modern {
        let format = {
            let objects = session.objects.borrow();
            let adapter = objects
                .graphics
                .modern
                .as_ref()
                .ok_or("Missing D3D9 adapter")?;
            if guid != adapter.descriptor()[196..212] {
                return Err("Depth format requested for unadvertised HAL GUID".into());
            }
            adapter.depth16()?
        };
        // No borrow across callback. Unsupported D16 yields an empty enumeration,
        // not an invented format. The source decides what to do with no formats.
        if let Some(format) = format {
            unsafe {
                callback(format.as_ptr(), &mut state as *mut _ as _);
            }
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
        .ok_or("Unknown/released Direct3D7 for depth enumeration")?;
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        *const super::Guid,
        unsafe extern "system" fn(*const u8, *mut c_void) -> i32,
        *mut c_void,
    ) -> i32;
    let function: Enumerate = unsafe { std::mem::transmute(super::method(native, 6)) };
    let native_guid = super::Guid {
        first: u32::from_le_bytes(guid[0..4].try_into().unwrap()),
        second: u16::from_le_bytes(guid[4..6].try_into().unwrap()),
        third: u16::from_le_bytes(guid[6..8].try_into().unwrap()),
        last: guid[8..16].try_into().unwrap(),
    };
    let result = unsafe {
        function(
            native as _,
            &native_guid,
            callback,
            &mut state as *mut _ as _,
        )
    };
    if let Some(error) = state.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}

pub(super) fn enumerate_textures(
    session: &Session,
    object: u32,
    target: u32,
    context: u32,
) -> Result<Reply> {
    if target != 0x40efd0 || context != 0x80a390 {
        return Err("Unverified texture enumeration callback/context".into());
    }
    let (modern, pointer, adapter) = {
        let objects = session.objects.borrow();
        let device = objects
            .graphics
            .devices
            .get(&object)
            .ok_or("Unknown/released texture device")?;
        (
            device.modern,
            device.pointer,
            objects.graphics.modern.clone(),
        )
    };
    let mut state = Context {
        session,
        target,
        context,
        calls: 0,
        error: None,
    };
    if modern {
        let formats = adapter
            .ok_or("Missing D3D9 texture adapter")?
            .texture_formats()?;
        for format in formats {
            // A source decision0 terminates enumeration; never invoke later formats.
            let decision = unsafe { callback(format.as_ptr(), &mut state as *mut _ as _) };
            if let Some(error) = state.error {
                return Err(error);
            }
            if decision == 0 {
                break;
            }
        }
        return Ok(Reply::value(0));
    }
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        unsafe extern "system" fn(*const u8, *mut c_void) -> i32,
        *mut c_void,
    ) -> i32;
    let enumerate: Enumerate = unsafe { std::mem::transmute(super::method(pointer, 4)) };
    let result = unsafe { enumerate(pointer as _, callback, &mut state as *mut _ as _) };
    if let Some(error) = state.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depth_value_callback_restores_state_and_removes_temporary_map_on_success_or_error() {
        let s = super::super::tests::session();
        let before = {
            let m = s.machine.borrow();
            (m.regs, m.pc, m.flags, m.fpu.control)
        };
        for (size, decision, target) in [
            (32, 0, 0x401000),
            (32, 1, 0x401000),
            (32, 2, 0x401000),
            (31, 0, 0x401000),
            (32, 0, 0xdead0000),
        ] {
            let format = [size, 0x400, 0, decision, 0, 0xffff, 0, 0];
            let mut state = Context {
                session: &s,
                target,
                context: 0x1234,
                calls: 0,
                error: None,
            };
            let result = unsafe { callback(format.as_ptr().cast(), &mut state as *mut _ as _) };
            let ok = size == 32 && decision < 2 && target == 0x401000;
            assert_eq!(state.error.is_none(), ok);
            assert_eq!(result, if ok { decision as i32 } else { 0 });
            let m = s.machine.borrow();
            assert_eq!((m.regs, m.pc, m.flags, m.fpu.control), before);
            assert!(m.memory.read(SCRATCH, 1).is_err());
            assert_eq!(s.objects.borrow().graphics.depth, 0);
        }
    }
    #[test]
    fn readonly_collision_and_budget_reject_without_removing_foreign_map() {
        let s = super::super::tests::session();
        s.machine
            .borrow_mut()
            .memory
            .map(
                SCRATCH,
                32,
                Permission::ReadOnly,
                "foreign fixture",
                &[7; 32],
            )
            .unwrap();
        let format = [32u32, 0x400, 0, 16, 0, 0xffff, 0, 0];
        for calls in [0, 128] {
            let mut state = Context {
                session: &s,
                target: 0x401000,
                context: 0,
                calls,
                error: None,
            };
            assert_eq!(
                unsafe { callback(format.as_ptr().cast(), &mut state as *mut _ as _) },
                0
            );
            assert!(state.error.is_some());
            assert_eq!(
                s.machine.borrow().memory.read(SCRATCH, 32).unwrap(),
                &[7; 32]
            );
            assert_eq!(s.objects.borrow().graphics.depth, 0);
        }
    }
}
