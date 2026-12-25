//! Opt-in source constructor418080, Play418380 and Stop418490 diagnostic.
//! Own loose silent PCM file/reader; no game assets, PAC audio or streaming claim.
use super::*;
fn call_snapshot(session: &Session, entry: u32) -> Result<(u32, [u32; 8], u32)> {
    let frame = {
        let mut m = session.machine.borrow_mut();
        let frame = m.begin_callback(entry, &[])?;
        m.regs[1] = 0x72000000;
        frame
    };
    let result = drive(session, CALLBACK_RETURN);
    let (registers, flags) = {
        let m = session.machine.borrow();
        (m.regs, m.flags)
    };
    let restored = session
        .machine
        .borrow_mut()
        .end_callback(frame, result.is_ok());
    result?;
    Ok((restored?, registers, flags))
}
fn call(session: &Session, entry: u32) -> Result<u32> {
    Ok(call_snapshot(session, entry)?.0)
}
pub struct ConstructorObservation {
    pub constructor_result: u32,
    pub constructor_registers: [u32; 8],
    pub constructor_flags: u32,
    pub constructor_class: Vec<u8>,
    pub constructor_reader: Vec<u8>,
    pub constructor_replies: Vec<HostReplyRecord>,
    pub half_bytes: u32,
    pub file_position: u32,
    pub locks: usize,
    pub unlocks: usize,
    pub created_threads: usize,
    pub stop_calls: usize,
    pub exit_queries: usize,
    pub closed_threads: usize,
    pub final_status: u32,
    pub cleanup: Vec<u32>,
    pub cpu_restored: bool,
    pub continuous: bool,
    pub eof_reached: bool,
    pub initial_pcm_matches: bool,
    pub final_pcm_zero: bool,
    pub worker_traces: Vec<crate::threads::ThreadTrace>,
    pub worker_fields: Vec<(u32, u32)>,
}
pub fn probe_source_audio_constructor(
    machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
) -> Result<(Machine, ConstructorObservation)> {
    probe_mode(machine, dispatch, root, false)
}
pub fn probe_source_audio_streaming(
    machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
) -> Result<(Machine, ConstructorObservation)> {
    probe_mode(machine, dispatch, root, true)
}
fn prepare_session(
    mut machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
) -> Result<(Session, u32)> {
    machine.memory.map(
        0x72000000,
        0x1000,
        rbo_runtime::Permission::ReadWrite,
        "own PCM reader/class fixture",
        &[],
    )?;
    let mut host = NativeHost::new(Some(root))?;
    let file = host
        .invoke(&Request::OpenRead {
            path: "silence.pcm".into(),
            share: 1,
            flags: 0x80,
        })?
        .value;
    if file == u32::MAX {
        return Err("Own PCM fixture open failed".into());
    }
    // Linked source reader node -> descriptor, exact WAVEFORMATEX offsets.
    for (address, value) in [
        (0x720001f4, 0x72000500),
        (0x72000504, 0x72000600),
        (0x72000608, file),
        (0x72000618, 176400),
        (0x7200063c, 176400),
    ] {
        machine.memory.write32(address, value)?;
    }
    machine.memory.write(
        0x72000628,
        &[
            1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
        ],
    )?;
    let session = Session {
        next_call: Cell::new(1),
        active_calls: RefCell::new(vec![]),
        queued: RefCell::new(BTreeMap::new()),
        replies: RefCell::new(vec![]),
        machine: rbo_runtime::shared::SharedMachine::new(machine),
        objects: RefCell::new(NativeObjects::default()),
        host: RefCell::new(host),
        dispatch,
        target: 0,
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
    };
    session.objects.borrow_mut().threads.enable_diagnostics()?;
    let window = unsafe {
        CreateWindowExA(
            0,
            c"STATIC".as_ptr().cast(),
            c"RBO source constructor fixture".as_ptr().cast(),
            WS_POPUP,
            0,
            0,
            64,
            64,
            ptr::null_mut(),
            ptr::null_mut(),
            GetModuleHandleA(ptr::null()),
            ptr::null(),
        )
    };
    if window.is_null() {
        return Err("Own constructor fixture window failed".into());
    }
    session.objects.borrow_mut().windows.push(window);
    let created = dsound_session::invoke(
        &session,
        &Request::DirectSoundCreate8 {
            destination: 0xa80810,
        },
    )?;
    if created.value != 0 {
        return Err("Own DirectSound factory failed".into());
    }
    let sound = u32::from_le_bytes(created.writes[0].bytes[..4].try_into().unwrap());
    {
        let mut m = session.machine.borrow_mut();
        for w in created.writes {
            m.memory.write(w.address, &w.bytes)?;
        }
    }
    if dsound_session::invoke(
        &session,
        &Request::SetSoundCooperativeLevel {
            object: sound,
            window: 0x10004,
            level: 1,
        },
    )?
    .value
        != 0
    {
        return Err("Own source fixture cooperation failed".into());
    }
    Ok((session, file))
}
fn probe_mode(
    machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
    continuous: bool,
) -> Result<(Machine, ConstructorObservation)> {
    let (session, file) = prepare_session(machine, dispatch, root)?;
    let before = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
        )
    };
    let execution = (|| -> Result<_> {
        let (constructed, ctor_regs, ctor_flags) = call_snapshot(&session, 0x418080)?;
        let (ctor_class, ctor_reader) = {
            let m = session.machine.borrow();
            (
                m.memory.read(0x72000000, 0x230)?.to_vec(),
                m.memory.read(0x72000600, 0x44)?.to_vec(),
            )
        };
        let ctor_replies = session.replies.borrow_mut().drain(..).collect::<Vec<_>>();
        if constructed != 1 {
            return Err("Source constructor did not return1".into());
        }
        let (half, position, buffer) = {
            let m = session.machine.borrow();
            (
                m.memory.read32(0x7200022c)?,
                m.memory.read32(0x7200061c)?,
                m.memory.read32(0x720001fc)?,
            )
        };
        if half != 29400 || position != 58800 || buffer == 0 {
            return Err("Source constructor buffer/reader mismatch".into());
        }
        let actual = dsound_session::diagnostic_pcm_snapshot(&session, buffer)?;
        let expected = (0..58800).map(|n| (n % 251) as u8).collect::<Vec<_>>();
        if actual != expected {
            return Err("Native PCM initial fills differ from own pattern".into());
        }
        // Always mute the own nonzero pattern before source Play. This is a
        // diagnostic override, not a change to source volume logic or game data.
        if dsound_session::invoke(
            &session,
            &Request::SetSoundVolume {
                object: buffer,
                volume: -10000,
            },
        )?
        .value
            != 0
        {
            return Err("Own pattern could not be muted".into());
        }
        call(&session, 0x418380)?;
        if continuous {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            loop {
                let done = {
                    let m = session.machine.borrow();
                    m.memory.read32(0x720001f4)? == 0 && m.memory.read32(0x720001f0)? == 3
                };
                if done {
                    break;
                }
                let handle = session.machine.borrow().memory.read32(0x72000210)?;
                if session.objects.borrow().threads.exit_code(handle)? != 259 {
                    return Err("Streaming worker terminated before EOF".into());
                }
                if std::time::Instant::now() >= deadline {
                    return Err("Streaming EOF timeout".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        call(&session, 0x418490)?;
        let status = session.machine.borrow().memory.read32(0x720001f0)?;
        if status != 2 || session.machine.borrow().memory.read32(0x72000210)? != 0 {
            return Err("Source Stop failed to terminate constructor worker".into());
        }
        let final_pcm_zero = dsound_session::diagnostic_pcm_snapshot(&session, buffer)?
            .iter()
            .all(|b| *b == 0);
        if continuous && !final_pcm_zero {
            return Err("EOF failed to clear actual native PCM".into());
        }
        // Source event cleanup417B80; interface order follows source destructor.
        call(&session, 0x417b80)?;
        let notify = session.machine.borrow().memory.read32(0x72000200)?;
        let mut counts = vec![
            dsound_session::invoke(&session, &Request::SoundNotifyRelease { object: notify })?
                .value,
            dsound_session::invoke(&session, &Request::SoundBufferRelease { object: buffer })?
                .value,
        ];
        counts.extend(session.objects.borrow_mut().sound.cleanup());
        if counts != vec![0, 0, 0] {
            return Err("Constructor audio references remain".into());
        }
        Ok((
            constructed,
            half,
            position,
            status,
            ctor_regs,
            ctor_flags,
            ctor_class,
            ctor_reader,
            ctor_replies,
            final_pcm_zero,
        ))
    })();
    if execution.is_err() {
        let (handle, event) = {
            let m = session.machine.borrow();
            (m.memory.read32(0x72000210)?, m.memory.read32(0x7200020c)?)
        };
        if handle != 0 && session.objects.borrow().threads.owns(handle) {
            if event != 0 {
                let _ = session
                    .host
                    .borrow_mut()
                    .invoke(&Request::SetEvent { handle: event });
            }
            let _ = session.objects.borrow().threads.wait(handle, 2000);
            let _ = session.objects.borrow_mut().threads.close(handle);
        }
    }
    let (
        constructor_result,
        half_bytes,
        file_position,
        final_status,
        constructor_registers,
        constructor_flags,
        constructor_class,
        constructor_reader,
        constructor_replies,
        final_pcm_zero,
    ) = execution?;
    let after = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
        )
    };
    let (locks, unlocks, created_threads, stop_calls, exit_queries, closed_threads) = {
        let m = session.machine.borrow();
        let count = |f: fn(&Request) -> bool| m.services.iter().filter(|s| f(&s.request)).count();
        (
            count(|r| matches!(r, Request::LockSoundBuffer { .. })),
            count(|r| matches!(r, Request::UnlockSoundBuffer { .. })),
            count(|r| matches!(r, Request::CreateAotThread { .. })),
            count(|r| matches!(r, Request::StopSoundBuffer { .. })),
            count(|r| matches!(r, Request::GetAotThreadExitCode { .. })),
            count(
                |r| matches!(r,Request::CloseHandle {handle} if *handle>=0x19000000 && *handle<0x1a000000),
            ),
        )
    };
    session
        .host
        .borrow_mut()
        .invoke(&Request::CloseHandle { handle: file })?;
    if (if continuous {
        locks < 7 || unlocks != locks
    } else {
        locks != 2 || unlocks != 2
    }) || created_threads != 1
        || stop_calls != 1
        || closed_threads != 1
        || before != after
    {
        return Err("Source constructor/Play/Stop service composition mismatch".into());
    }
    let worker_traces = session
        .objects
        .borrow_mut()
        .threads
        .take_completed_traces()?;
    if worker_traces.len() != 1
        || worker_traces[0].exit_code != Some(1)
        || worker_traces[0].error.is_some()
    {
        return Err("Source worker diagnostic completion mismatch".into());
    }
    let worker_fields = {
        let m = session.machine.borrow();
        [
            0x720001e0, 0x720001ec, 0x720001f0, 0x720001f4, 0x72000218, 0x7200061c, 0x72000620,
        ]
        .into_iter()
        .map(|a| Ok((a, m.memory.read32(a)?)))
        .collect::<Result<Vec<_>>>()?
    };
    let result = ConstructorObservation {
        constructor_result,
        constructor_registers,
        constructor_flags,
        constructor_class,
        constructor_reader,
        constructor_replies,
        half_bytes,
        file_position,
        locks,
        unlocks,
        created_threads,
        stop_calls,
        exit_queries,
        closed_threads,
        final_status,
        cleanup: vec![0, 0, 0],
        cpu_restored: before == after,
        continuous,
        initial_pcm_matches: true,
        final_pcm_zero,
        worker_traces,
        worker_fields,
        eof_reached: session.machine.borrow().memory.read32(0x720001f4)? == 0,
    };
    Ok((session.machine.try_into_inner()?, result))
}

/// Source failure branch only, with one explicitly injected API result.
pub struct FailureObservation {
    pub name: String,
    pub hits: u32,
    pub constructor_result: u32,
    pub constructor_registers: [u32; 8],
    pub constructor_flags: u32,
    pub constructor_class: Vec<u8>,
    pub constructor_reader: Vec<u8>,
    pub replies: Vec<HostReplyRecord>,
    pub releases: Vec<u32>,
    pub cleanup: Vec<u32>,
    pub cpu_restored: bool,
    pub fields_cleared: bool,
    pub mapped_bytes_restored: bool,
}
pub fn probe_source_audio_failure(
    machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
    name: &str,
) -> Result<(Machine, FailureObservation)> {
    let (session, file) = prepare_session(machine, dispatch, root)?;
    let before = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    let ((constructor_result, constructor_registers, constructor_flags), hits) =
        audio_fault::with_fault(name, || call_snapshot(&session, 0x418080))?;
    let (constructor_class, constructor_reader, fields_cleared) = {
        let m = session.machine.borrow();
        let cleared = [0x1fc, 0x200, 0x204, 0x208, 0x20c, 0x210]
            .iter()
            .map(|o| m.memory.read32(0x72000000 + *o))
            .collect::<Result<Vec<_>>>()?
            .iter()
            .all(|v| *v == 0);
        (
            m.memory.read(0x72000000, 0x230)?.to_vec(),
            m.memory.read(0x72000600, 0x44)?.to_vec(),
            cleared,
        )
    };
    let replies = session.replies.borrow_mut().drain(..).collect::<Vec<_>>();
    let releases = replies
        .iter()
        .filter(|r| {
            matches!(
                r.request,
                Request::SoundBufferRelease { .. } | Request::SoundNotifyRelease { .. }
            )
        })
        .map(|r| r.value)
        .collect::<Vec<_>>();
    let cleanup = session.objects.borrow_mut().sound.cleanup();
    session
        .host
        .borrow_mut()
        .invoke(&Request::CloseHandle { handle: file })?;
    let after = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    if constructor_result != 0
        || hits != 1
        || !fields_cleared
        || before != after
        || cleanup != vec![0]
        || releases.iter().any(|r| *r != 0)
    {
        return Err("Source audio failure cleanup/state mismatch".into());
    }
    let result = FailureObservation {
        name: name.into(),
        hits,
        constructor_result,
        constructor_registers,
        constructor_flags,
        constructor_class,
        constructor_reader,
        replies,
        releases,
        cleanup,
        cpu_restored: before == after,
        fields_cleared,
        mapped_bytes_restored: before.6 == after.6,
    };
    Ok((session.machine.try_into_inner()?, result))
}

pub struct RepeatedObservation {
    pub repetitions: u32,
    pub created_threads: usize,
    pub released_interfaces: usize,
    pub closed_events: usize,
    pub closed_threads: usize,
    pub max_com_slots: u32,
    pub memory_restored: bool,
    pub cpu_restored: bool,
    pub cleanup: Vec<u32>,
}
/// Same VM, file, native root and class: source418080 itself replaces each old
/// buffer/Notify/events. No fresh VM or host registry per track.
pub fn probe_source_audio_repeated(
    machine: Machine,
    dispatch: Dispatch,
    root: &std::path::Path,
    repetitions: u32,
) -> Result<(Machine, RepeatedObservation)> {
    if !(1..=50).contains(&repetitions) {
        return Err("Repeat count must be1..50".into());
    }
    let (session, file) = prepare_session(machine, dispatch, root)?;
    let before = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    for _ in 0..repetitions {
        session
            .machine
            .borrow_mut()
            .memory
            .write32(0x720001f4, 0x72000500)?;
        if call(&session, 0x418080)? != 1 {
            return Err("Repeated source constructor failed".into());
        }
        let buffer = session.machine.borrow().memory.read32(0x720001fc)?;
        if dsound_session::invoke(
            &session,
            &Request::SetSoundVolume {
                object: buffer,
                volume: -10000,
            },
        )?
        .value
            != 0
        {
            return Err("Repeated PCM fixture mute failed".into());
        }
        call(&session, 0x418380)?;
        call(&session, 0x418490)?;
        if session.machine.borrow().memory.read32(0x72000210)? != 0 {
            return Err("Repeated source worker handle retained".into());
        }
    }
    call(&session, 0x417b80)?;
    let (notify, buffer) = {
        let m = session.machine.borrow();
        (m.memory.read32(0x72000200)?, m.memory.read32(0x720001fc)?)
    };
    let mut cleanup = vec![
        dsound_session::invoke(&session, &Request::SoundNotifyRelease { object: notify })?.value,
        dsound_session::invoke(&session, &Request::SoundBufferRelease { object: buffer })?.value,
    ];
    cleanup.extend(session.objects.borrow_mut().sound.cleanup());
    session
        .host
        .borrow_mut()
        .invoke(&Request::CloseHandle { handle: file })?;
    let (created_threads, released_interfaces, closed_events, closed_threads, all_closes_succeeded) = {
        let m = session.machine.borrow();
        (
            m.services
                .iter()
                .filter(|r| matches!(r.request, Request::CreateAotThread { .. }))
                .count(),
            m.services
                .iter()
                .filter(|r| {
                    matches!(
                        r.request,
                        Request::SoundBufferRelease { .. } | Request::SoundNotifyRelease { .. }
                    ) && r.result == 0
                })
                .count(),
            m.services.iter().filter(|r|matches!(r.request,Request::CloseHandle {handle} if (0x18000000..0x19000000).contains(&handle))).count(),
            m.services.iter().filter(|r|matches!(r.request,Request::CloseHandle {handle} if (0x19000000..0x1a000000).contains(&handle))).count(),
            m.services.iter().filter(|r|matches!(r.request,Request::CloseHandle {..})).all(|r|r.result==1),
        )
    };
    let after = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    let max_com_slots = session.objects.borrow().next_com;
    let traces = session
        .objects
        .borrow_mut()
        .threads
        .take_completed_traces()?;
    if created_threads != repetitions as usize
        || released_interfaces != 2 * (repetitions - 1) as usize
        || closed_events != 3 * repetitions as usize
        || closed_threads != repetitions as usize
        || !all_closes_succeeded
        || traces.len() != repetitions as usize
        || traces
            .iter()
            .any(|t| t.exit_code != Some(1) || t.error.is_some() || t.initial.fs != 0x68000000)
        || before != after
        || cleanup != vec![0, 0, 0]
        || max_com_slots != 3
    {
        return Err("Repeated source audio lifetime/reuse mismatch".into());
    }
    let result = RepeatedObservation {
        repetitions,
        created_threads,
        released_interfaces,
        closed_events,
        closed_threads,
        max_com_slots,
        memory_restored: before.6 == after.6,
        cpu_restored: before == after,
        cleanup,
    };
    Ok((session.machine.try_into_inner()?, result))
}

pub struct CompositionObservation {
    pub constructor_result: u32,
    pub fault: Option<String>,
    pub injected: u32,
    pub prefix_services: usize,
    pub prefix_callbacks: usize,
    pub prefix_replies: usize,
    pub prefix_stack_window: Vec<u8>,
    pub live_stack_preserved: bool,
    pub source_callbacks: usize,
    pub locks: usize,
    pub unlocks: usize,
    pub eof: bool,
    pub initial_pcm_matches: bool,
    pub final_pcm_zero: bool,
    pub child_releases: Vec<u32>,
    pub prefix_cpu_restored: bool,
    pub root_preserved: bool,
    pub graphics_preserved: bool,
    pub worker_mappings_released: bool,
    pub fixture_mapping_bytes: usize,
}
pub(super) fn probe_composition(
    session: &Session,
    root: &std::path::Path,
    fault: Option<&str>,
) -> Result<CompositionObservation> {
    let prefix_services = session.machine.borrow().services.len();
    let prefix_callbacks = session.records.borrow().len();
    let prefix_replies = session.replies.borrow().len();
    let before = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    let prefix_stack_window = session
        .machine
        .borrow()
        .memory
        .read(rbo_runtime::machine::INITIAL_SP - 128, 160)?
        .to_vec();
    let sound_root = session.machine.borrow().memory.read32(0xa80810)?;
    let sound_before = session.objects.borrow().sound.diagnostic_counts();
    let graphics_before = session.objects.borrow().graphics.device_summaries();
    let hwnd = *session
        .objects
        .borrow()
        .windows
        .first()
        .ok_or("Composition requires source-created window")?;
    if sound_root == 0 || sound_before != [1, 0, 0] || graphics_before.is_empty() {
        return Err("Composition requires live prefix audio/graphics devices".into());
    }
    let file = session.host.borrow_mut().open_diagnostic_pcm(root)?;
    {
        let mut m = session.machine.borrow_mut();
        m.memory.map(
            0x72000000,
            0x1000,
            rbo_runtime::Permission::ReadWrite,
            "own composition PCM actor",
            &[],
        )?;
        for (address, value) in [
            (0x720001f4, 0x72000500),
            (0x72000504, 0x72000600),
            (0x72000608, file),
            (0x72000618, 176400),
            (0x7200063c, 176400),
        ] {
            m.memory.write32(address, value)?;
        }
        m.memory.write(
            0x72000628,
            &[
                1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
            ],
        )?;
    }
    session.objects.borrow_mut().threads.enable_diagnostics()?;
    let mut source_callbacks = 0;
    let mut initial_pcm_matches = false;
    let mut final_pcm_zero = false;
    let mut child_releases = vec![];
    let mut eof = false;
    let executed = (|| -> Result<(u32, u32)> {
        let (constructed, injected) = if let Some(name) = fault {
            audio_fault::with_fault(name, || call(session, 0x418080))?
        } else {
            (call(session, 0x418080)?, 0)
        };
        if fault.is_some() {
            if constructed != 0 || injected != 1 {
                return Err("Composed audio fault not handled by source constructor".into());
            }
            let fields = {
                let m = session.machine.borrow();
                [0x1fc, 0x200, 0x204, 0x208, 0x20c, 0x210]
                    .into_iter()
                    .map(|o| m.memory.read32(0x72000000 + o))
                    .collect::<Result<Vec<_>>>()?
            };
            if fields.iter().any(|v| *v != 0) {
                return Err("Composed audio fault retained objects/events/thread".into());
            }
            child_releases = session
                .replies
                .borrow()
                .iter()
                .skip(prefix_replies)
                .filter(|r| {
                    matches!(
                        r.request,
                        Request::SoundNotifyRelease { .. } | Request::SoundBufferRelease { .. }
                    )
                })
                .map(|r| r.value)
                .collect();
            if child_releases.iter().any(|v| *v != 0) {
                return Err("Composed audio fault interface still referenced".into());
            }
        } else {
            if constructed != 1 {
                return Err("Composed audio constructor failed".into());
            }
            let buffer = session.machine.borrow().memory.read32(0x720001fc)?;
            initial_pcm_matches = dsound_session::diagnostic_pcm_snapshot(session, buffer)?
                == (0..58800).map(|n| (n % 251) as u8).collect::<Vec<_>>();
            if !initial_pcm_matches {
                return Err("Composed native initial PCM differs".into());
            }
            if dsound_session::invoke(
                session,
                &Request::SetSoundVolume {
                    object: buffer,
                    volume: -10000,
                },
            )?
            .value
                != 0
            {
                return Err("Composed PCM mute failed".into());
            }
            call(session, 0x418380)?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            loop {
                // Real source WndProc, same active Session/VM and native window.
                if unsafe { SendMessageA(hwnd, 0, 0, 0) } != 0 {
                    return Err("Source WM_NULL callback unexpected result".into());
                }
                source_callbacks += 1;
                if session.failure.borrow().is_some() {
                    return Err("Source window callback failed during audio".into());
                }
                eof = {
                    let m = session.machine.borrow();
                    m.memory.read32(0x720001f4)? == 0 && m.memory.read32(0x720001f0)? == 3
                };
                if eof {
                    break;
                }
                let thread = session.machine.borrow().memory.read32(0x72000210)?;
                if session.objects.borrow().threads.exit_code(thread)? != 259 {
                    return Err("Composed audio worker exited early".into());
                }
                if std::time::Instant::now() >= deadline {
                    return Err("Composed EOF timeout".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            call(session, 0x418490)?;
            final_pcm_zero = dsound_session::diagnostic_pcm_snapshot(session, buffer)?
                .iter()
                .all(|v| *v == 0);
            if !final_pcm_zero {
                return Err("Composed native PCM not cleared at EOF".into());
            }
            call(session, 0x417b80)?;
            let notify = session.machine.borrow().memory.read32(0x72000200)?;
            child_releases = vec![
                dsound_session::invoke(session, &Request::SoundNotifyRelease { object: notify })?
                    .value,
                dsound_session::invoke(session, &Request::SoundBufferRelease { object: buffer })?
                    .value,
            ];
            if child_releases != vec![0, 0] {
                return Err("Composed child interfaces retained".into());
            }
        }
        Ok((constructed, injected))
    })();
    if executed.is_err() {
        let (thread, event) = {
            let m = session.machine.borrow();
            (m.memory.read32(0x72000210)?, m.memory.read32(0x7200020c)?)
        };
        if thread != 0 && session.objects.borrow().threads.owns(thread) {
            if event != 0 {
                let _ = session
                    .host
                    .borrow_mut()
                    .invoke(&Request::SetEvent { handle: event });
            }
            let _ = session.objects.borrow().threads.wait(thread, 2000);
            let _ = session.objects.borrow_mut().threads.close(thread);
        }
    }
    let (constructor_result, injected) = executed?;
    if session
        .host
        .borrow_mut()
        .invoke(&Request::CloseHandle { handle: file })?
        .value
        != 1
    {
        return Err("Composed PCM file close failed".into());
    }
    let traces = session
        .objects
        .borrow_mut()
        .threads
        .take_completed_traces()?;
    if (fault.is_none()
        && (traces.len() != 1 || traces[0].exit_code != Some(1) || traces[0].error.is_some()))
        || (fault.is_some() && !traces.is_empty())
    {
        return Err("Composed worker lifecycle mismatch".into());
    }
    let after = {
        let m = session.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
            m.memory.mapped_bytes(),
        )
    };
    let window_start = rbo_runtime::machine::INITIAL_SP - 128;
    let live_index = before.0[4].saturating_sub(window_start).min(160) as usize;
    let live_stack_preserved = session
        .machine
        .borrow()
        .memory
        .read(window_start + live_index as u32, 160 - live_index)?
        == &prefix_stack_window[live_index..];
    let prefix_cpu_restored = (before.0, before.1, before.2, before.3, before.4, before.5)
        == (after.0, after.1, after.2, after.3, after.4, after.5);
    let root_preserved = session.machine.borrow().memory.read32(0xa80810)? == sound_root
        && session.objects.borrow().sound.diagnostic_counts() == sound_before;
    let graphics_preserved =
        session.objects.borrow().graphics.device_summaries() == graphics_before;
    let worker_mappings_released = after.6 == before.6 + 0x1000;
    let (locks, unlocks) = {
        let m = session.machine.borrow();
        let rows = &m.services[prefix_services..];
        (
            rows.iter()
                .filter(|r| matches!(r.request, Request::LockSoundBuffer { .. }))
                .count(),
            rows.iter()
                .filter(|r| matches!(r.request, Request::UnlockSoundBuffer { .. }))
                .count(),
        )
    };
    if !prefix_cpu_restored
        || !live_stack_preserved
        || !root_preserved
        || !graphics_preserved
        || !worker_mappings_released
        || (fault.is_none() && (locks < 7 || locks != unlocks || source_callbacks == 0))
    {
        return Err("Prefix/audio composition state changed unexpectedly".into());
    }
    Ok(CompositionObservation {
        constructor_result,
        fault: fault.map(str::to_string),
        injected,
        prefix_services,
        prefix_callbacks,
        prefix_replies,
        prefix_stack_window,
        live_stack_preserved,
        source_callbacks,
        locks,
        unlocks,
        eof,
        initial_pcm_matches,
        final_pcm_zero,
        child_releases,
        prefix_cpu_restored,
        root_preserved,
        graphics_preserved,
        worker_mappings_released,
        fixture_mapping_bytes: 0x1000,
    })
}
