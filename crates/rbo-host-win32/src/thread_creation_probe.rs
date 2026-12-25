//! Diagnostic source CreateThread call tail0x4182D6..0x418351 with own class
//! fixture, real worker0x417F20/events and own window callback. Not the complete
//! streaming constructor or DirectSound interface sharing.
use super::*;
/// Diagnostic counts for this process only: kernel handles, GDI, USER objects.
pub fn diagnostic_process_resources() -> Result<[u32; 3]> {
    use windows_sys::Win32::{
        Foundation::{GetLastError, SetLastError},
        System::Threading::{GetCurrentProcess, GetGuiResources, GetProcessHandleCount},
    };
    let process = unsafe { GetCurrentProcess() };
    let mut handles = 0;
    if unsafe { GetProcessHandleCount(process, &mut handles) } == 0 {
        return Err("Process handle-count query failed".into());
    }
    let mut result = [handles, 0, 0];
    for (index, flags) in [(1, 0), (2, 1)] {
        unsafe {
            SetLastError(0);
        }
        let count = unsafe { GetGuiResources(process, flags) };
        if count == 0 && unsafe { GetLastError() } != 0 {
            return Err("Process GUI resource query failed".into());
        }
        result[index] = count;
    }
    Ok(result)
}
pub struct SourceThreadObservation {
    pub creation_registers: [u32; 8],
    pub creation_flags: u32,
    pub stack_balanced: bool,
    pub thread_id: u32,
    pub handle: u32,
    pub exit: u32,
    pub status: u32,
    pub callbacks: usize,
    pub resident_unchanged: bool,
    pub source_create_calls: usize,
    pub source_exit_queries: usize,
    pub source_exit_codes: Vec<u32>,
    pub source_close_calls: usize,
    pub source_handle_cleared: bool,
    pub close_registers: [u32; 8],
    pub close_flags: u32,
    pub source_stop_calls: usize,
    pub sound_release_counts: Vec<u32>,
}
pub fn probe_source_audio_creation(
    machine: Machine,
    dispatch: Dispatch,
) -> Result<(Machine, SourceThreadObservation)> {
    probe_source_audio_mode(machine, dispatch, false)
}
pub fn probe_source_audio_stop(
    machine: Machine,
    dispatch: Dispatch,
) -> Result<(Machine, SourceThreadObservation)> {
    probe_source_audio_mode(machine, dispatch, true)
}
fn probe_source_audio_mode(
    mut machine: Machine,
    dispatch: Dispatch,
    full_stop: bool,
) -> Result<(Machine, SourceThreadObservation)> {
    let initial_sp = machine.regs[4];
    use rbo_runtime::{Host, Permission};
    machine.memory.map(
        0x72000000,
        0x1000,
        Permission::ReadWrite,
        "own source thread class fixture",
        &[],
    )?;
    let mut host = NativeHost::new(None)?;
    let mut events = vec![];
    for i in 0..3 {
        let event = host
            .invoke(&Request::CreateEvent {
                manual_reset: false,
                initial_state: false,
                name: None,
            })?
            .value;
        if event == 0 {
            return Err("Source creation probe event failed".into());
        }
        events.push(event);
        machine.memory.write32(0x72000400 + i * 4, event)?;
    }
    machine.memory.write32(0x72000220, 0x72000400)?;
    machine.memory.write32(0x72000224, 3)?;
    machine.regs[6] = 0x72000000;
    machine.pc = 0x4182d6;
    let session = Rc::new(Session {
        next_call: Cell::new(1),
        active_calls: RefCell::new(vec![]),
        queued: RefCell::new(BTreeMap::new()),
        replies: RefCell::new(vec![]),
        machine: rbo_runtime::shared::SharedMachine::new(machine),
        objects: RefCell::new(NativeObjects::default()),
        host: RefCell::new(host),
        dispatch,
        target: 0x1fff0000,
        active: Cell::new(true),
        frames: RefCell::new(vec![]),
        failure: RefCell::new(None),
        application: true,
            deadline: None,
            manual_menu: false,
            manual_closed: std::cell::Cell::new(false),
            focused: std::cell::Cell::new(true),
            windowed_placement: std::cell::Cell::new(None),
        callback_messages: RefCell::new(vec![]),
        records: RefCell::new(vec![]),
    });
    if CURRENT.with(|p| p.borrow().is_some()) {
        return Err("Existing native callback session".into());
    }
    CURRENT.with(|p| *p.borrow_mut() = Some(session.clone()));
    let installed = Installed;
    let creation = drive(&session, 0x418351);
    session.active.set(false);
    drop(installed);
    let handle = session.machine.borrow().memory.read32(0x72000210)?;
    // Creation errors occur before the thread handle is published by source.
    // Do not attempt callbacks unless the source caller completed successfully.
    creation?;
    let (creation_registers, creation_flags) = {
        let m = session.machine.borrow();
        (m.regs, m.flags)
    };
    let stack_balanced = creation_registers[4] == initial_sp;
    let before = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.flags,
            m.pc,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
        )
    };
    let messages = vec![(0x8001, 0, 0); 40];
    let callback_result =
        probe_window_procedure_shared(session.machine.clone(), dispatch, 0x1fff0000, &messages);
    let exit;
    let (close_registers, close_flags);
    if full_stop {
        // Prepare only own silent PCM and one STOP event. No half-buffer events
        // or source streaming constructor/codec are exercised by this fixture.
        let prepared = dsound_session::prepare_silent_stop_fixture(&session, events[2]);
        if let Err(error) = prepared {
            let _ = session
                .host
                .borrow_mut()
                .invoke(&Request::SetEvent { handle: events[2] });
            let _ = session.objects.borrow().threads.wait(handle, 2000);
            let _ = session.objects.borrow_mut().threads.close(handle);
            return Err(error);
        }
        let frame = {
            let mut m = session.machine.borrow_mut();
            let frame = m.begin_callback(0x418490, &[])?;
            m.regs[1] = 0x72000000;
            frame
        };
        let closing = drive(&session, CALLBACK_RETURN);
        {
            let m = session.machine.borrow();
            close_registers = m.regs;
            close_flags = m.flags;
        }
        let restored = session
            .machine
            .borrow_mut()
            .end_callback(frame, closing.is_ok());
        if let Err(error) = closing {
            let _ = session
                .host
                .borrow_mut()
                .invoke(&Request::SetEvent { handle: events[2] });
            let _ = session.objects.borrow().threads.wait(handle, 2000);
            let _ = session.objects.borrow_mut().threads.close(handle);
            return Err(error);
        }
        restored?;
        exit = close_registers[1]; // source POP ECX loads its GetExitCodeThread local.
    } else {
        let signal = session
            .host
            .borrow_mut()
            .invoke(&Request::SetEvent { handle: events[2] });
        let waited = session.objects.borrow().threads.wait(handle, 2000);
        let exited = session.objects.borrow().threads.exit_code(handle);
        signal?;
        if waited? != 0 {
            return Err("Source-created worker did not stop".into());
        }
        exit = exited?;
        let frame = {
            let mut m = session.machine.borrow_mut();
            let frame = m.begin_callback(0x4184d2, &[])?;
            let (ecx, esi, edi) = (m.regs[1], m.regs[6], m.regs[7]);
            m.push32(ecx)?;
            m.push32(esi)?;
            m.push32(edi)?;
            m.regs[6] = 0x72000000;
            frame
        };
        let closing = drive(&session, CALLBACK_RETURN);
        {
            let m = session.machine.borrow();
            close_registers = m.regs;
            close_flags = m.flags;
        }
        let restored = session
            .machine
            .borrow_mut()
            .end_callback(frame, closing.is_ok());
        closing?;
        restored?;
    }
    let source_handle_cleared = session.machine.borrow().memory.read32(0x72000210)? == 0;
    if session.objects.borrow().threads.owns(handle) || !source_handle_cleared {
        return Err("Source close tail retained thread handle".into());
    }
    let (_, callbacks) = callback_result?;
    let after = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.flags,
            m.pc,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
        )
    };
    let id = session.machine.borrow().memory.read32(0x72000214)?;
    let status = session.machine.borrow().memory.read32(0x720001f0)?;
    let calls = session
        .machine
        .borrow()
        .services
        .iter()
        .filter(|s| matches!(s.request, Request::CreateAotThread { .. }))
        .count();
    let source_exit_queries = session
        .machine
        .borrow()
        .services
        .iter()
        .filter(|s| matches!(s.request, Request::GetAotThreadExitCode { .. }))
        .count();
    let source_exit_codes = session
        .replies
        .borrow()
        .iter()
        .filter_map(|r| {
            if matches!(r.request, Request::GetAotThreadExitCode { .. }) {
                r.writes
                    .first()
                    .and_then(|(_, b)| b.as_slice().try_into().ok())
                    .map(u32::from_le_bytes)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let source_close_calls = session
        .machine
        .borrow()
        .services
        .iter()
        .filter(|s| matches!(s.request, Request::CloseHandle { handle: h } if h == handle))
        .count();
    for event in events {
        session
            .host
            .borrow_mut()
            .invoke(&Request::CloseHandle { handle: event })?;
    }
    if !stack_balanced
        || before != after
        || exit != 1
        || status != 2
        || id == 0
        || calls != 1
        || callbacks
            .iter()
            .any(|c| c.value != 0 || !c.interrupted_state_restored)
    {
        return Err("Source creation/window integration mismatch".into());
    }
    let source_stop_calls = session
        .machine
        .borrow()
        .services
        .iter()
        .filter(|s| matches!(s.request, Request::StopSoundBuffer { .. }))
        .count();
    let sound_release_counts = session.objects.borrow_mut().sound.cleanup();
    if full_stop
        && (source_stop_calls != 1
            || source_exit_codes.last() != Some(&1)
            || sound_release_counts != vec![0, 0, 0])
    {
        return Err("Source Stop or audio ownership mismatch".into());
    }
    let session = Rc::try_unwrap(session).map_err(|_| "Source thread session still referenced")?;
    let observation = SourceThreadObservation {
        creation_registers,
        creation_flags,
        stack_balanced,
        thread_id: id,
        handle,
        exit,
        status,
        callbacks: callbacks.len(),
        resident_unchanged: before == after,
        source_create_calls: calls,
        source_exit_queries,
        source_exit_codes,
        source_close_calls,
        source_handle_cleared,
        close_registers,
        close_flags,
        source_stop_calls,
        sound_release_counts,
    };
    Ok((session.machine.try_into_inner()?, observation))
}
