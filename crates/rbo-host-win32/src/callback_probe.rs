//! Group: bounded native-to-AOT callback integration. This probe uses its own
//! message-only window; it does not marshal the game's CreateWindowEx structures.
//! No RefCell borrow or guest reference is held across a callback-capable Win32 API.
use crate::NativeHost;
use rbo_runtime::services::GuestMessage;
use rbo_runtime::{
    machine::{Suspension, CALLBACK_RETURN},
    services::Reply,
    Flow, Host, Machine, Request, Result,
};
use std::collections::BTreeMap;
use std::{
    cell::{Cell, RefCell},
    ffi::CString,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::System::Com::{CoInitialize, CoUninitialize};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleA,
    UI::WindowsAndMessaging::*,
};
use windows_sys::Win32::{
    Graphics::Gdi::UpdateWindow,
    UI::Input::KeyboardAndMouse::{GetActiveWindow, SetFocus},
};

#[path = "ddraw_session.rs"]
mod ddraw_session;
#[path = "online_diagnostics.rs"]
mod online_diagnostics;
#[path = "dinput_session.rs"]
mod dinput_session;
#[path = "poring_debug.rs"]
mod poring_debug;
#[path = "dsound_session.rs"]
mod dsound_session;
pub(crate) use dsound_session::ThreadAudioHost;
#[path = "ime_session.rs"]
mod ime_session;
#[path = "window_geometry.rs"]
mod window_geometry;
#[path = "opening_movie.rs"]
mod opening_movie;
fn reserve_com_object(session: &Session) -> Result<u32> {
    let mut state = session.objects.borrow_mut();
    if let Some(object) = state.free_com.pop() {
        return Ok(object);
    }
    let object = rbo_runtime::com32::object_slot(state.next_com).map_err(|error|
        format!("{error}; allocated={}, reusable={}, textures={}, surfaces={}",
            state.next_com,state.free_com.len(),state.graphics.identity_counts().0,state.graphics.identity_counts().1))?;
    state.next_com += 1;
    Ok(object)
}
// Recycle only explicitly released interface identities. Native pointers never
// occupy these cells. Clearing the synthetic vtable makes stale uses fail.
fn recycle_com_object(session: &Session, object: u32) -> Result<rbo_runtime::services::Write> {
    let index = rbo_runtime::com32::object_index(object)?;
    let mut state = session.objects.borrow_mut();
    if index >= state.next_com || state.free_com.contains(&object) {
        return Err("Duplicate or invalid COM identity recycle".into());
    }
    session.machine.borrow().memory.validate_write(object, 4)?;
    state.free_com.push(object);
    Ok(rbo_runtime::services::Write {
        address: object,
        bytes: 0u32.to_le_bytes().to_vec(),
    })
}

type Dispatch = fn(&mut Machine) -> Result<Flow>;
#[path = "audio_fault.rs"]
mod audio_fault;
#[path = "graphics_fault.rs"]
mod graphics_fault;
pub use graphics_fault::with_graphics_fault;
#[path = "thread_creation_probe.rs"]
mod thread_creation_probe;
pub use thread_creation_probe::{
    diagnostic_process_resources, probe_source_audio_creation, probe_source_audio_stop,
};
#[path = "stream_constructor_probe.rs"]
mod stream_constructor_probe;
pub use stream_constructor_probe::{
    probe_source_audio_constructor, probe_source_audio_failure, probe_source_audio_repeated,
    probe_source_audio_streaming,
};
#[derive(Clone, Copy)]
struct NativeFrame {
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    guest_w: u32,
    guest_l: u32,
    record: usize,
}
#[derive(Default)]
struct NativeObjects {
    metrics: crate::session_metrics::Metrics,
    drive_depth: usize,
    fixed_client_ready: bool,
    display:Option<crate::display_mode::Display>,
    movie: opening_movie::Movie,
    threads: crate::threads::NativeThreads,
    ime: ime_session::ImeObjects,
    graphics: ddraw_session::GraphicsObjects,
    sound: dsound_session::SoundObjects,
    input: dinput_session::InputObjects,
    next_com: u32,
    free_com: Vec<u32>,
    com_debt: u32,
    borrowed_windows: BTreeMap<usize, u32>,
    classes: Vec<(CString, usize)>,
    windows: Vec<HWND>,
    cursor_delta: i32,
}
impl Drop for NativeObjects {
    fn drop(&mut self) {
        // SAFETY: these objects were created on this thread and are owned here.
        unsafe {
            let _ = self.movie.close();
            let _ = self.input.cleanup();
            self.graphics.cleanup();
            self.display.take();
            self.sound.cleanup();
            self.ime.cleanup();
            for &window in self.windows.iter().rev() {
                DestroyWindow(window);
            }
            for (name, module) in self.classes.iter().rev() {
                UnregisterClassA(name.as_ptr().cast(), *module as *mut _);
            }
            // Bounded probe cleanup restores only its own cursor increments.
            while self.cursor_delta > 0 {
                ShowCursor(0);
                self.cursor_delta -= 1;
            }
            while self.cursor_delta < 0 {
                ShowCursor(1);
                self.cursor_delta += 1;
            }
            while self.com_debt != 0 {
                CoUninitialize();
                self.com_debt -= 1;
            }
        }
    }
}
struct Session {
    next_call: Cell<u64>,
    active_calls: RefCell<Vec<u64>>,
    queued: RefCell<BTreeMap<u32, (MSG, GuestMessage)>>,
    replies: RefCell<Vec<HostReplyRecord>>,
    machine: rbo_runtime::shared::SharedMachine,
    // Field drop order keeps owned icons alive through window/class cleanup.
    objects: RefCell<NativeObjects>,
    host: RefCell<NativeHost>,
    dispatch: Dispatch,
    target: u32,
    active: Cell<bool>,
    frames: RefCell<Vec<NativeFrame>>,
    failure: RefCell<Option<String>>,
    application: bool,
    // Native title startup may wait on source clocks; bound the whole diagnostic.
    deadline: Option<std::time::Instant>,
    // Explicit manual harness session; closing X ends the probe, not source Exit.
    manual_menu: bool,
    manual_closed: Cell<bool>,
    focused:Cell<bool>,
    windowed_placement: Cell<Option<(i32, WINDOWPLACEMENT)>>,
    callback_messages: RefCell<Vec<u32>>,
    records: RefCell<Vec<CallbackRecord>>,
}
fn callback_sequence(session: &Session) -> usize {
    let objects = session.objects.borrow();
    session.records.borrow().len()
        + objects.input.records.len()
        + objects.graphics.records.len()
        + objects.graphics.device_records.len()
}
thread_local! {
    static CURRENT:RefCell<Option<Rc<Session>>>=const{RefCell::new(None)};
    static ONLINE_NATIVE_ONLY: Cell<bool> = const { Cell::new(false) };
}
struct OnlineWindowGuard;
impl OnlineWindowGuard {
    fn enter() -> Self { ONLINE_NATIVE_ONLY.with(|value| value.set(true)); Self }
}
impl Drop for OnlineWindowGuard {
    fn drop(&mut self) { ONLINE_NATIVE_ONLY.with(|value| value.set(false)); }
}

/// Read the local fifteen slots for the shared session. Remote records remain in memory.
pub fn online_character_catalog() -> Result<Vec<rbo_runtime::online::connection::CharacterOffer>> {
    use rbo_runtime::online::connection::CharacterOffer;
    let session = CURRENT.with(|current| current.borrow().clone()).ok_or("No owning native session")?;
    let mut host = session.host.borrow_mut();
    let mut files = Vec::new();
    for slot in 1..=15 {
        match CharacterOffer::read_selected(&mut *host, slot) {
            Ok(offer) => files.push(offer),
            Err(error) if error == "Selected character file is unavailable" => (),
            Err(_) => rbo_diagnostics::line(format_args!("RBO_ONLINE catalog_skipped slot={slot} reason=unreadable_or_invalid")),
        }
    }
    Ok(files)
}

/// Registry for a confirmed-only media session. The native handles remain in
/// the existing Windows session. An active stream cannot be adopted yet.
pub fn online_media_objects() -> Result<BTreeMap<u32, rbo_runtime::online::media::MediaObject>> {
    let session = CURRENT.with(|slot| slot.borrow().clone()).ok_or("No owning native session")?;
    let state = session.objects.borrow();
    if state.threads.has_native_contexts() && !state.threads.is_parked_for_rollback() {
        return Err("Native worker contexts must be parked before online media adoption".into());
    }
    let mut objects = BTreeMap::new();
    state.graphics.append_online_media(&mut objects)?;
    state.sound.append_online_media(&mut objects)?;
    Ok(objects)
}

/// Native title/scene driver can prepare this package while the resident
/// guest is suspended. If any capture fails, the same workers resume.
struct OnlineHandoffData {
    threads: rbo_runtime::threads::rollback::ThreadHandoff,
    events: rbo_runtime::threads::rollback::EventHandoff,
    media_objects: BTreeMap<u32,rbo_runtime::online::media::MediaObject>,
    resources: rbo_runtime::online::resources::MediaResources,
    files: Option<rbo_runtime::files::ReadOnlyFiles>,
}
pub struct PreparedOnlineHandoff { session: Rc<Session>, data: Option<OnlineHandoffData> }
impl Drop for PreparedOnlineHandoff {
    fn drop(&mut self) { self.session.objects.borrow().threads.cancel_rollback_park(); }
}
pub fn prepare_online_handoff() -> Result<PreparedOnlineHandoff> {
    let session=CURRENT.with(|slot|slot.borrow().clone()).ok_or("No owning native session")?;
    let threads=session.objects.borrow_mut().threads.park_for_rollback(std::time::Duration::from_secs(2))?;
    let mut prepared=PreparedOnlineHandoff{session:session.clone(),data:None};
    let media_objects=online_media_objects()?;
    let resources=online_media_resources()?;
    let events=session.host.borrow().snapshot_online_events()?;
    let files=session.host.borrow().fork_online_files()?;
    prepared.data=Some(OnlineHandoffData{threads,events,media_objects,resources,files});
    Ok(prepared)
}
/// The live dispatcher must exclusively drive the returned execution afterwards.
/// Failed preflight releases the park guard and resumes the original workers.
impl PreparedOnlineHandoff {
    fn execution(&mut self, clock: rbo_runtime::threads::rollback::ClockOrigin) -> Result<rbo_runtime::threads::rollback::RollbackExecution> {
        let session = CURRENT.with(|slot| slot.borrow().clone()).ok_or("No owning native session")?;
        if !Rc::ptr_eq(&session, &self.session) { return Err("Native handoff belongs to another session".into()); }
        let data = self.data.take().ok_or("Native handoff data missing")?;
        let mut execution = rbo_runtime::threads::rollback::RollbackExecution::adopt_shared(
            session.machine.clone(), session.dispatch, data.threads, data.events, clock,
        )?.with_media(data.media_objects)?.with_media_resources(data.resources)?;
        if let Some(files) = data.files { execution = execution.with_resources(files)?; }
        Ok(execution)
    }

    fn commit(self) -> Result<()> {
        self.session.objects.borrow_mut().threads.commit_rollback_park(std::time::Duration::from_secs(2)).map(|_| ())
    }
}

pub fn commit_online_handoff(mut prepared: PreparedOnlineHandoff, clock: rbo_runtime::threads::rollback::ClockOrigin) -> Result<rbo_runtime::threads::rollback::RollbackExecution> {
    let execution = prepared.execution(clock)?;
    prepared.commit()?;
    Ok(execution)
}

/// Export reversible CPU shadows after the native workers have left the
/// resource boundary. Native resources remain owned by the Windows session.
pub fn online_media_resources() -> Result<rbo_runtime::online::resources::MediaResources> {
    let session = CURRENT.with(|slot| slot.borrow().clone()).ok_or("No owning native session")?;
    let state = session.objects.borrow();
    if state.threads.has_native_contexts() && !state.threads.is_parked_for_rollback() { return Err("Native workers must reach the handoff boundary before media capture".into()); }
    let mut resources = rbo_runtime::online::resources::MediaResources::default();
    resources.set_identity_pool(state.next_com,state.free_com.clone())?;
    state.graphics.append_rollback_resources(&mut resources)?;
    state.sound.append_rollback_resources(&mut resources)?;
    Ok(resources)
}

/// Called on the original native owner thread, only after peer input has
/// been confirmed. Allocation, release, lock and callback requests are not
/// accepted by this presentation boundary.
pub fn invoke_confirmed_online_media(request: &Request, context: rbo_runtime::online::media::MediaContext) -> Result<Reply> {
    let session = CURRENT.with(|slot| slot.borrow().clone()).ok_or("No owning native session")?;
    match request {
        Request::OnlineSoundCreate{..}|Request::OnlineSoundDuplicate{..}|Request::OnlineSoundRelease{..}|Request::OnlineNotifyCreate{..}|Request::OnlineNotifyRelease{..}=>dsound_session::invoke_confirmed_sound_lifecycle(&session,request),
        Request::OnlineAudioWrite { object, offset, bytes } => dsound_session::write_confirmed_pcm(&session, *object, *offset, &bytes.0),
        Request::SetSoundPosition { .. } | Request::SetSoundVolume { .. }
        | Request::PlaySoundBuffer { .. } | Request::PlaySoundBufferOnce { .. }
        | Request::StopSoundBuffer { .. } => dsound_session::invoke(&session, request),
        Request::Direct3DSetTransform { .. } | Request::Direct3DSetViewport { .. }
        | Request::Direct3DDisableStencil { .. } | Request::Direct3DRenderState { .. }
        | Request::Direct3DTextureState { .. } | Request::Direct3DScene { .. }
        | Request::Direct3DClear { .. } | Request::Direct3DIndexedQuad { .. }
        | Request::Direct3DIndexedTriangle { .. } | Request::Direct3DClearTexture { .. }
        | Request::Direct3DBindTexture { .. } | Request::Direct3DBindRenderTarget { .. }
        | Request::OnlineSurfaceCreate { .. } | Request::OnlineSurfaceRelease { .. }
        | Request::OnlineTextureCreate { .. } | Request::OnlineTextureRelease { .. } | Request::OnlineTextureUpload { .. } | Request::DrawSurfaceClearBlack { .. } | Request::DrawSurfaceCopy { .. }
        | Request::DrawSurfacePresent { .. } => ddraw_session::invoke_confirmed(&session, request, context),
        _ => Err("Request does not belong to confirmed native media".into()),
    }
}

fn online_fingerprint() -> Result<[u8; 32]> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let bytes = std::fs::read(exe).map_err(|error| error.to_string())?;
    let hex = rbo_runtime::image::digest(&bytes);
    let mut fingerprint = [0; 32];
    for (index, byte) in fingerprint.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).map_err(|error| error.to_string())?;
    }
    Ok(fingerprint)
}

fn online_error(parent: HWND, error: &str) {
    rbo_diagnostics::line(format_args!("RBO_ONLINE error={error}"));
    let message = format!("Online session could not continue.\r\n{error}").encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let caption = "RBO-Rebuilt | Online".encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    unsafe { MessageBoxW(parent, message.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR); }
}

/// Return false only when the original suspended title can safely resume.
fn start_online_game(
    session: &Session,
    pending: &rbo_runtime::machine::PendingService,
    hosting: bool,
) -> Result<bool> {
    use rbo_runtime::online::pacing::OnlinePacer;
    use std::{sync::atomic::AtomicBool, time::{Duration, Instant}};
    const SNAPSHOT_BUDGET: usize = u32::MAX as usize;
    const SLICE_BUDGET: usize = 2_000_000;
    let parent = session.objects.borrow().windows.first().copied().ok_or("Online menu window missing")?;
    let _window = OnlineWindowGuard::enter();
    let fingerprint = match online_fingerprint() {
        Ok(fingerprint) => fingerprint,
        Err(error) => { online_error(parent, &error); return Ok(false); }
    };
    let Some((mut lobby, permit)) = crate::online_dialog::show(parent, hosting, fingerprint) else {
        return Ok(false);
    };
    let cancelled = AtomicBool::new(false);
    let preflight = (|| {
        if hosting {
            lobby.authorize_start(&cancelled)?;
        }
        let input = dinput_session::OnlineInput::prepare(session)?;
        let local_clock = session.host.borrow().online_clock_origin()?;
        let clock = lobby.synchronize_clock(local_clock, &cancelled)?;
        let mut local_system = [0u32; 12];
        {
            let machine = session.machine.borrow();
            for (index, word) in local_system.iter_mut().enumerate() {
                *word = machine.memory.read32(0xae2ed8 + index as u32 * 4)?;
            }
        }
        let character_system = lobby.synchronize_character_system(local_system, &cancelled)?;
        let mut prepared = prepare_online_handoff()?;
        let roster = lobby.roster().clone();
        let execution = prepared.execution(clock)?
            .with_characters(lobby.session_characters()?)?
            .with_source_roster(roster)?;
        Ok::<_, String>((input, prepared, execution, character_system))
    })();
    let (input, prepared, mut execution, character_system) = match preflight {
        Ok(value) => value,
        Err(error) => { online_error(parent, &error); return Ok(false); }
    };
    // No native resource commands are confirmed and no native worker is
    // committed until the actual first source checkpoint agrees.
    let baseline = match execution.capture(SNAPSHOT_BUDGET) {
        Ok(snapshot) => snapshot,
        Err(error) => { online_error(parent, &error); return Ok(false); }
    };
    let multiplayer = lobby.roster().player_count() > 1;
    let start = (|| {
        if multiplayer {
            execution.initialize_online_title_seed()?;
            execution.apply_online_character_system(character_system)?;
        }
        execution.begin_tavern(pending.clone(), permit)?;
        execution.finish_title_start(SLICE_BUDGET)?;
        if multiplayer { execution.finish_online_title_prelude(SLICE_BUDGET)?; }
        lobby.start_source(&mut execution, SNAPSHOT_BUDGET, &cancelled)
    })();
    let mut connection = match start {
        Ok(connection) => connection,
        Err(error) => {
            if let Err(restore_error) = execution.restore(&baseline) {
                // Never resume a native source process whose preflight state
                // could not be recovered.
                session.manual_closed.set(true);
                drop(prepared);
                online_error(parent, &format!("{error}; title restore failed: {restore_error}"));
                return Ok(true);
            }
            drop(prepared);
            online_error(parent, &error);
            return Ok(false);
        }
    };
    drop(baseline);
    // From here onward the offline resident loop must never resume.
    let committed = prepared.commit();
    let agreement = connection.confirm_native_handoff(committed.is_ok(), &cancelled);
    if let Err(error) = committed.and(agreement) {
        session.manual_closed.set(true);
        online_error(parent, &error);
        return Ok(true);
    }
    if multiplayer {
        if let Err(error) = execution.confirm_media(0, invoke_confirmed_online_media) {
            session.manual_closed.set(true);
            online_error(parent, &error);
            return Ok(true);
        }
    }
    // Local remapping is host-only, so a concurrent profile conflict never
    // changes the synchronized guest catalog or another player's save file.
    let mut local_save_slots: [u8; 15] = std::array::from_fn(|index| index as u8 + 1);
    let mut pacer = OnlinePacer::default();
    let started = Instant::now();
    let mut trace = online_diagnostics::OnlineTrace::new(session.machine.borrow().logic_updates);
    let mut last_present_cost = Duration::ZERO;
    let independent = ddraw_session::has_independent_online_presentation(session);
    let solo = connection.roster.player_count() == 1;
    let initial_present_count = session.objects.borrow().graphics.present_count;
    let captured_frames = || if independent {
        ddraw_session::online_captured_frames(session)
    } else {
        session.objects.borrow().graphics.present_count - initial_present_count
    };
    let presentation = if independent { "confirmed_frame" } else { "legacy_confirmed_copy" };
    rbo_diagnostics::line(format_args!("RBO_ONLINE started players={} simulation_hz=120 source_draw_max_hz=120 fps_cap=none wall_deadline_policy=rebase presentation={presentation} independent={independent} prediction_frames={} input_delay_frames={}", connection.roster.player_count(), connection.timing.prediction, connection.timing.input_delay));
    let outcome = (|| {
        while !session.manual_closed.get() {
            let mut message = MSG::default();
            while unsafe { PeekMessageA(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if message.message == WM_QUIT { session.manual_closed.set(true); break; }
                unsafe { TranslateMessage(&message); DispatchMessageA(&message); }
            }
            if session.manual_closed.get() { break; }
            let elapsed = started.elapsed();
            let tick_due = pacer.tick_due(elapsed);
            let buttons = if tick_due { input.sample(session)? } else { 0 };
            let completed_before = pacer.stats().completed;
            let mut legacy_presents = Vec::new();
            // Solo ticks are confirmed immediately, with no incoming
            // network events to poll between deadlines.
            if tick_due || !solo {
                connection.pump_source(
                    &mut pacer, &mut execution, elapsed, i32::MAX as u64,
                    SLICE_BUDGET, SNAPSHOT_BUDGET, |_| buttons, |request, context| {
                        if independent || !matches!(request, Request::DrawSurfacePresent { .. }) {
                            return invoke_confirmed_online_media(request, context);
                        }
                        let before = session.objects.borrow().graphics.present_count;
                        let present_started = Instant::now();
                        let reply = invoke_confirmed_online_media(request, context)?;
                        if session.objects.borrow().graphics.present_count > before {
                            legacy_presents.push((present_started.elapsed(), started.elapsed()));
                        }
                        Ok(reply)
                    },
                    |batch| trace.observe(batch, started.elapsed()),
                )?;
            }
            for update in execution.take_confirmed_character_saves(pacer.stats().applied_confirmed)? {
                let mapped = &mut local_save_slots[usize::from(update.slot - 1)];
                let written = session.host.borrow().persist_online_character(*mapped, update.previous, &update.bytes)?;
                if let Some(slot) = written {
                    *mapped = slot;
                    rbo_diagnostics::line(format_args!("RBO_ONLINE character_progress_saved owner={} source_slot={} local_slot={slot} frame={}", update.owner + 1, update.slot, update.frame));
                } else {
                    rbo_diagnostics::line(format_args!("RBO_ONLINE character_progress_recovered owner={} source_slot={} reason=local_slot_unavailable frame={}", update.owner + 1, update.slot, update.frame));
                }
            }
            for (cost, elapsed) in legacy_presents {
                trace.presented(true, cost, elapsed);
            }
            if execution.source_exit_confirmed(pacer.stats().applied_confirmed) {
                break;
            }
            let present_started = Instant::now();
            // Repeats are optional. Do not start one if its last measured
            // cost would consume the next simulation deadline.
            let allow_repeat = !pacer.tick_due(started.elapsed().saturating_add(last_present_cost));
            if independent && !allow_repeat {
                trace.repeat_deferred();
            }
            let presented = ddraw_session::present_online_latest(session, allow_repeat)?;
            if let Some(unique) = presented {
                last_present_cost = present_started.elapsed();
                trace.presented(unique, last_present_cost, started.elapsed());
            }
            if trace.report_due(started.elapsed()) {
                let machine = session.machine.borrow();
                trace.report(started.elapsed(), pacer.stats(), &connection,
                    machine.logic_updates, machine.memory.read32(crate::session_metrics::SCENE).ok(),
                    crate::gameplay_metrics::location(&machine.memory), machine.source_timer_sample(),
                    captured_frames(), false);
            }
            if presented.is_none() &&
                (!pacer.tick_due(started.elapsed()) || pacer.stats().completed == completed_before) {
                if !pacer.tick_due(started.elapsed()) &&
                    pacer.tick_due(started.elapsed().saturating_add(Duration::from_millis(1))) {
                    std::thread::yield_now();
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
        Ok::<(), String>(())
    })();
    {
        let machine = session.machine.borrow();
        trace.report(started.elapsed(), pacer.stats(), &connection,
            machine.logic_updates, machine.memory.read32(crate::session_metrics::SCENE).ok(),
            crate::gameplay_metrics::location(&machine.memory), machine.source_timer_sample(),
            captured_frames(), true);
    }
    session.manual_closed.set(true);
    if execution.source_exit_confirmed(pacer.stats().applied_confirmed) {
        rbo_diagnostics::line(format_args!("RBO_ONLINE stop reason=confirmed_source_exit"));
    } else if let Err(error) = outcome { online_error(parent, &error); }
    Ok(true)
}

thread_local! {
    static PREVIEW_MS:Cell<Option<u32>>=const{Cell::new(None)};
    static PREVIEW_SIZE:Cell<[u32;2]>=const{Cell::new([640,480])};
    static PREVIEW_HOLDING:Cell<bool>=const{Cell::new(false)};
    static PREVIEW_CLOSED:Cell<bool>=const{Cell::new(false)};
}
/// Diagnostic visual test only: run original frames until visible, then freeze.
/// The frozen window is a host viewer, not live gameplay or original shutdown.
pub fn with_startup_preview<T>(milliseconds: u32, run: impl FnOnce() -> Result<T>) -> Result<T> {
    with_startup_preview_size(milliseconds, [640, 480], run)
}
/// Size is a diagnostic presentation setting; source render/VM dimensions stay640x480.
pub fn with_startup_preview_size<T>(milliseconds: u32, size: [u32; 2], run: impl FnOnce() -> Result<T>) -> Result<T> {
    if !matches!(size, [640, 480] | [1024, 768]) {
        return Err("Preview size must be640x480 or1024x768".into());
    }
    if milliseconds > 300000 {
        return Err("Preview maximum is five minutes".into());
    }
    if PREVIEW_MS.with(|v| v.get().is_some()) {
        return Err("Nested manual preview".into());
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            PREVIEW_MS.with(|v| v.set(None));
            PREVIEW_SIZE.with(|v| v.set([640, 480]));
            PREVIEW_HOLDING.with(|v| v.set(false));
            PREVIEW_CLOSED.with(|v| v.set(false));
        }
    }
    PREVIEW_MS.with(|v| v.set(Some(milliseconds)));
    PREVIEW_SIZE.with(|v| v.set(size));
    let _guard = Guard;
    run()
}
/// Resize the owned window, preserving its center and window frame.
/// Query current client/outer rectangles in the same DPI context; no source state
/// or D3D backbuffer is changed. Native calls run without live guest/COM borrows.
fn resize_window_client(hwnd: HWND, size: [u32; 2]) -> Result<[u32; 2]> {
    use windows_sys::Win32::Foundation::RECT;
    let mut client = RECT::default();
    let mut outer = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut client) } == 0 || unsafe { GetWindowRect(hwnd, &mut outer) } == 0 {
        return Err("Cannot query window geometry".into());
    }
    let width = outer.right.checked_sub(outer.left).ok_or("Preview width overflow")?;
    let height = outer.bottom.checked_sub(outer.top).ok_or("Preview height overflow")?;
    let dx = (size[0] as i32).checked_sub(client.right - client.left).ok_or("Preview client width overflow")?;
    let dy = (size[1] as i32).checked_sub(client.bottom - client.top).ok_or("Preview client height overflow")?;
    let new_width = width.checked_add(dx).ok_or("Preview outer width overflow")?;
    let new_height = height.checked_add(dy).ok_or("Preview outer height overflow")?;
    let left = outer.left.checked_sub(dx / 2).ok_or("Preview X overflow")?;
    let top = outer.top.checked_sub(dy / 2).ok_or("Preview Y overflow")?;
    if unsafe { SetWindowPos(hwnd, ptr::null_mut(), left, top, new_width, new_height, SWP_NOZORDER | SWP_NOACTIVATE) } == 0 {
        return Err("Cannot resize owned window".into());
    }
    if unsafe { GetClientRect(hwnd, &mut client) } == 0 {
        return Err("Cannot read resized client geometry".into());
    }
    Ok([client.right.max(0) as u32, client.bottom.max(0) as u32])
}

/// The frozen diagnostic capture requires the exact requested dimensions.
fn resize_frozen_preview(hwnd: HWND, size: [u32; 2]) -> Result<()> {
    if resize_window_client(hwnd, size)? != size {
        return Err("Diagnostic client size did not match the requested dimensions".into());
    }
    Ok(())
}
fn preview_startup(session: &Session, stop: u32) -> Result<()> {
    let Some(milliseconds) = PREVIEW_MS.with(|v| v.get()) else {
        return Ok(());
    };
    let return_site = match stop {
        0x43971b => 0x439720,
        0x439683 => 0x439688,
        _ => return Err("Manual preview requires intro-frame or title-frame profile".into()),
    };
    let visible = || {
        // Observe original fade endpoints; never patch a scene, alpha or clock.
        let m=session.machine.borrow();
        let opaque=if stop==0x439683 {
            m.memory.read32(0xd7d0c8).ok()==Some(2)
                && m.memory.read32(0x26aae10).ok()==Some(255)
                && m.memory.read32(0x26aae14).ok()==Some(255)
        } else {m.memory.read32(0x494058).ok()==Some(255)};
        drop(m);
        if !opaque {return false;}
        let o = session.objects.borrow();
        o.graphics
            .presented_frame
            .as_ref()
            .is_some_and(|(_, _, pixels)| {
                pixels
                    .chunks_exact(4)
                    .filter(|p| p[..3].iter().any(|v| *v >= 128))
                    .take(1000)
                    .count()
                    >= 1000
            })
    };
    for _ in 0..180 {
        if visible() {
            break;
        }
        // Execute the original MOV, then continue its original RET/main loop.
        // No scene, alpha, input, time or instruction is patched to force visibility.
        drive(session, return_site)?;
        drive(session, stop)?;
    }
    if !visible() {
        return Err("Original scene did not become visibly readable within180frames".into());
    }
    if milliseconds == 0 {
        return Ok(());
    }
    PREVIEW_HOLDING.with(|v| v.set(true));
    PREVIEW_CLOSED.with(|v| v.set(false));
    let hwnd = session.objects.borrow().windows.first().copied().ok_or("Preview window missing")?;
    let size = PREVIEW_SIZE.with(|v| v.get());
    resize_frozen_preview(hwnd, size)?;
    let title: Vec<u16> = format!("RBO Native - Prueba visual F4 - {}x{} (Esc para cerrar)\0", size[0], size[1]).encode_utf16().collect();
    // Only the frozen diagnostic viewer's caption changes; no guest state changes.
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(hwnd, title.as_ptr()) } == 0 {
        return Err("Cannot label diagnostic preview window".into());
    }
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_millis(u64::from(milliseconds))
        && !PREVIEW_CLOSED.with(|v| v.get())
    {
        let mut message = MSG::default();
        while unsafe { PeekMessageA(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_QUIT {
                PREVIEW_CLOSED.with(|v| v.set(true));
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageA(&message);
            }
        }
        if PREVIEW_CLOSED.with(|v| v.get()) {
            break;
        }
        let hwnd = session
            .objects
            .borrow()
            .windows
            .first()
            .copied()
            .ok_or("Preview window missing")?;
        if unsafe { IsIconic(hwnd) } == 0 {
            ddraw_session::refresh_preview(session)?;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    PREVIEW_HOLDING.with(|v| v.set(false));
    Ok(())
}
#[derive(Clone)]
pub struct CallbackRecord {
    pub sequence: usize,
    pub owner_call: u64,
    pub owner_service: u32,
    pub args: [u32; 4],
    pub depth: usize,
    pub value: u32,
    pub default_value: Option<u32>,
}
pub struct InputCallbackRecord {
    pub sequence: usize,
    pub owner_call: u64,
    pub target: u32,
    pub args: [u32; 2],
    pub instance: Vec<u8>,
    pub depth: usize,
    pub value: Option<u32>,
}
pub struct GraphicsDeviceCallbackRecord {
    pub sequence: usize,
    pub owner_call: u64,
    pub target: u32,
    pub args: [u32; 4],
    pub buffers: Vec<rbo_runtime::services::Write>,
    pub depth: usize,
    pub value: Option<u32>,
}
pub struct HostReplyRecord {
    pub call_id: u64,
    pub request: Request,
    pub value: u32,
    pub last_error: Option<u32>,
    pub writes: Vec<(u32, Vec<u8>)>,
}
struct ActiveCall<'a>(&'a RefCell<Vec<u64>>);
impl Drop for ActiveCall<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().pop();
    }
}

fn guest_lresult(value: isize) -> Result<u32> {
    if value < i32::MIN as isize || value > u32::MAX as isize {
        return Err("Native LRESULT exceeds guest32".into());
    }
    Ok(value as u32)
}
pub struct CallbackObservation {
    pub message: u32,
    pub value: u32,
    pub interrupted_state_restored: bool,
}

#[cfg(test)]
mod drive_slice_tests {
    use super::*;
    fn step(m:&mut Machine)->Result<Flow> {m.tick(m.pc)?;m.regs[0]+=1;Ok(Flow::Jump(if m.regs[0]==1000 {0xfffffffe}else{0x401000}))}
    #[test]
    fn loading_slices_yield_without_changing_compiled_results() {
        let make=|| {let mut m=Machine::from_image(rbo_runtime::Memory::default(),vec![],b"",false).unwrap();m.pc=0x401000;m.regs[0]=0;m};
        let mut sliced=make();assert!(matches!(advance_drive_slice(&mut sliced,step,0xfffffffe).unwrap(),Suspension::Yielded));assert_eq!(sliced.steps,256);
        loop {match advance_drive_slice(&mut sliced,step,0xfffffffe).unwrap(){Suspension::Yielded=>{},Suspension::Stopped=>break,_=>panic!("Unexpected service")}}
        let mut full=make();full.run(step,0xfffffffe,&mut rbo_runtime::DeterministicHost).unwrap();
        assert_eq!((sliced.regs,sliced.flags,sliced.steps,sliced.pc),(full.regs,full.flags,full.steps,full.pc));
    }
}
#[cfg(test)]
mod metric_boundary_tests {
    use super::*;
    fn blocks(m:&mut Machine)->Result<Flow> {
        m.tick(m.pc)?;m.regs[0]=m.add(m.regs[0],1,32);
        Ok(Flow::Jump(match m.pc {crate::session_metrics::INIT=>crate::session_metrics::INITIALIZED,crate::session_metrics::INITIALIZED=>crate::session_metrics::TEARDOWN,crate::session_metrics::TEARDOWN=>CALLBACK_RETURN,_=>return Err("Unexpected fixture block".into())}))
    }
    #[test]
    fn observing_main_boundaries_preserves_execution_and_never_observes_nested_callbacks() {
        let mut session=ddraw_session::tests::session();session.manual_menu=true;session.dispatch=blocks;
        session.objects.borrow_mut().metrics.enable();
        {let mut m=session.machine.borrow_mut();m.pc=crate::session_metrics::INIT;m.regs[0]=0;m.flags=0x202;
        m.memory.map(crate::session_metrics::SCENE,8,rbo_runtime::Permission::ReadWrite,"own metric fixture",&[2,0,0,0,2,0,0,0]).unwrap();}
        // A reentrant callback can happen to execute the same addresses. It must
        // not advance the main loop's observation state.
        session.objects.borrow_mut().drive_depth=1;
        drive(&session,CALLBACK_RETURN).unwrap();
        assert_eq!(session.objects.borrow().metrics.next_boundary(),crate::session_metrics::INIT);
        assert_eq!(session.objects.borrow().drive_depth,1);
        let expected={let m=session.machine.borrow();(m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status)};
        {let mut m=session.machine.borrow_mut();m.pc=crate::session_metrics::INIT;m.regs[0]=0;m.steps=0;m.flags=0x202;}
        session.objects.borrow_mut().drive_depth=0;
        drive(&session,crate::session_metrics::INITIALIZED).unwrap();
        assert_eq!(session.objects.borrow().metrics.next_boundary(),crate::session_metrics::INITIALIZED);
        assert_eq!(session.machine.borrow().steps,1);
        drive(&session,CALLBACK_RETURN).unwrap();
        let m=session.machine.borrow();assert_eq!((m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status),expected);
        assert_eq!(session.objects.borrow().drive_depth,0);
    }
    #[test]
    fn secondary_checkpoint_never_hides_real_stop_or_consumes_budget() {
        let mut m=Machine::from_image(rbo_runtime::Memory::default(),vec![],b"",false).unwrap();m.pc=crate::session_metrics::INIT;m.steps=0;m.budget=1;
        assert!(matches!(m.advance_slice_to_checkpoint(blocks,CALLBACK_RETURN,m.pc,256).unwrap(),Suspension::Stopped));assert_eq!(m.steps,0);
        assert!(matches!(m.advance_slice_to_checkpoint(blocks,crate::session_metrics::INITIALIZED,0x400000,256).unwrap(),Suspension::Stopped));assert_eq!(m.steps,1);assert_eq!(m.pc,crate::session_metrics::INITIALIZED);
        let error=m.advance_slice_to_checkpoint(blocks,CALLBACK_RETURN,0x400000,256).err().unwrap();assert!(error.contains("budget"));assert_eq!(m.steps,2);
    }
}
fn record_host_reply(session:&Session,call_id:u64,request:&Request,reply:&Reply){
    // Full payload clones are required by bounded differential probes only.
    // Live evidence is retained by Machine's fixed metadata history instead.
    if session.manual_menu{return;}
    session.replies.borrow_mut().push(HostReplyRecord{call_id,request:request.clone(),value:reply.value,last_error:reply.last_error,writes:reply.writes.iter().map(|w|(w.address,w.bytes.clone())).collect()});
}
#[cfg(test)]mod live_reply_trace_tests{
 use super::*;
 #[test]fn live_mode_does_not_clone_reply_payloads_and_probe_capture_is_unchanged(){
  let mut session=ddraw_session::tests::session();let request=Request::Sleep{milliseconds:0};let reply=Reply::with_bytes(7,0x1234,vec![0xa5;1024*1024]);
  record_host_reply(&session,1,&request,&reply);assert_eq!(session.replies.borrow().len(),1);assert_eq!(session.replies.borrow()[0].writes[0].1,reply.writes[0].bytes);
  session.manual_menu=true;for n in 2..10002{record_host_reply(&session,n,&request,&reply);}assert_eq!(session.replies.borrow().len(),1);assert_eq!(reply.value,7);assert_eq!(reply.writes[0].bytes.len(),1024*1024);
 }
}
fn advance_drive_slice(machine:&mut Machine,dispatch:Dispatch,stop:u32)->Result<Suspension> {
    // Bound VM-lock ownership during CPU-only image/script work so the PCM
    // worker can refill buffers. No clock scaling or extra guest instructions.
    machine.advance_slice(dispatch,stop,256)
}
// Failure-only bounded observations. Invalid pointers stay errors; diagnostics
// neither dereference host pointers nor alter CPU/memory or skip source cleanup.
fn log_fault_context(machine:&Machine) {
    let sp=machine.regs[4];
    let words:Vec<_>=(0..24).map(|i|sp.checked_add(i*4).and_then(|a|machine.memory.read32(a).ok())).collect();
    // Reviewed base-program group-head lookup43CAF0: base2430324,stride2376.
    // Five raw slots are context, not a declaration that every object is valid.
    let heads:Vec<_>=(0..5).map(|i|machine.memory.read32(0x2430324+i*2376).ok()).collect();
    eprintln!("RBO_FAULT pc={:08x} regs={:08x?} flags={:08x} steps={} fpu_control={:04x} fpu_status={:04x} stack_words={:08x?} source_group_heads={:08x?}",machine.pc,machine.regs,machine.flags,machine.steps,machine.fpu.control,machine.fpu.status,words,heads);
    eprintln!("RBO_RECENT_SERVICES total={} metadata={:?}",machine.service_count(),machine.recent_services());
    if machine.pc==0x43be6e {
        let read_words=|address:u32,count:u32|->Vec<Option<u32>>{(0..count).map(|i|address.checked_add(i*4).and_then(|p|machine.memory.read32(p).ok())).collect()};
        for address in [0xab6b64,0xab6a58,0xae1d20] {
            let pointer=machine.memory.read32(address).ok();
            let words=pointer.map(|p|read_words(p,32));
            eprintln!("RBO_SCRIPT_CONTEXT anchor={address:08x} pointer={pointer:08x?} words={words:08x?}");
        }
        if let Ok(p)=machine.memory.read32(0xab6b64) {if let Ok(ip)=machine.memory.read32(p){
            let start=ip.saturating_sub(64);eprintln!("RBO_SCRIPT_CODE address={start:08x} bytes={:02x?}",machine.memory.read(start,256).ok());
        }}
        eprintln!("RBO_SCRIPT_GROUPS words={:08x?}",read_words(0x2433180,32));
    }

}
// Distinguish the main drive from reentrant WndProc/input/audio callbacks.
// No diagnostic borrows survive execution or a callback-capable native call.
struct DriveDepth<'a>(&'a Session);
impl Drop for DriveDepth<'_> {
    fn drop(&mut self) {self.0.objects.borrow_mut().drive_depth-=1;}
}
#[derive(Default)]
struct AudioServiceProfile {
    timings: BTreeMap<(&'static str, u32), (u64, std::time::Duration, std::time::Duration)>,
}

impl Drop for AudioServiceProfile {
    fn drop(&mut self) {
        for (&(phase, pc), &(calls, total, peak)) in &self.timings {
            rbo_diagnostics::line(format_args!(
                "RBO_PROFILE audio_service phase={phase} pc={pc:08x} calls={calls} total_ms={:.3} peak_ms={:.3}",
                total.as_secs_f64() * 1000.0, peak.as_secs_f64() * 1000.0
            ));
        }
    }
}

fn is_audio_service(request: &Request) -> bool {
    matches!(request,
        Request::CreatePrimarySoundBuffer { .. } | Request::CreateSecondarySoundBuffer { .. }
        | Request::SetSoundPosition { .. } | Request::SetSoundVolume { .. }
        | Request::PlaySoundBuffer { .. } | Request::PlaySoundBufferOnce { .. }
        | Request::LockSoundBuffer { .. } | Request::UnlockSoundBuffer { .. }
        | Request::QuerySoundNotify { .. } | Request::SoundNotifyRelease { .. }
        | Request::SetSoundNotifications { .. } | Request::StopSoundBuffer { .. }
        | Request::SoundBufferStatus { .. } | Request::SoundBufferRelease { .. }
        | Request::DirectSoundCreate8 { .. } | Request::DirectSoundRelease { .. }
        | Request::DuplicateSoundBuffer { .. } | Request::SetSoundCooperativeLevel { .. }
    )
}

fn drive(session: &Session, stop: u32) -> Result<()> {
    let observed={let mut o=session.objects.borrow_mut();let observed=session.manual_menu&&o.drive_depth==0&&o.metrics.enabled();o.drive_depth+=1;observed};
    let _depth=DriveDepth(session);
    use crate::gameplay_metrics::Phase;
    let profile = observed && std::env::var_os("RBO_FRAME_DIAGNOSTICS").as_deref()
        == Some(std::ffi::OsStr::new("1"));
    let mut checkpoint=if observed {session.objects.borrow().metrics.next_boundary()} else {stop};
    // Measure only the outer driver before the first scene. Service time
    // includes nested callbacks and is separate from guest slices and yields.
    let mut boot = (observed && checkpoint == crate::session_metrics::INIT)
        .then(std::time::Instant::now);
    let mut audio_services = AudioServiceProfile::default();
    let mut boot_services = std::time::Duration::ZERO;
    let mut boot_max = (std::time::Duration::ZERO, 0u32);
    let mut load_scene = None;
    let mut execution = std::time::Duration::ZERO;
    let mut yielding = std::time::Duration::ZERO;
    let mut yields = 0u64;
    let mut last_gameplay_yield = None;
    let mut deferred_yields = 0;
    let outer_game = session.manual_menu && session.objects.borrow().drive_depth == 1;
    loop {
        if session.manual_closed.get() && session.frames.borrow().is_empty() { return Ok(()); }
        if observed&&!session.focused.get(){wait_for_focus(session)?;if session.manual_closed.get()&&session.frames.borrow().is_empty(){return Ok(());}}
        if session.deadline.is_some_and(|deadline| std::time::Instant::now() >= deadline) {
            return Err("Title diagnostic reached its wall-clock limit".into());
        }
        let suspended = {
            let mut machine = session
                .machine
                .try_borrow_mut()
                .map_err(|_| "Guest borrowed during drive")?;
            // Catch while the guard remains outside the unwind boundary. A
            // callback panic must not poison the VM lock before end_callback
            // restores its saved CPU/FPU context.
            let slice_start = (boot.is_some() || load_scene.is_some()).then(std::time::Instant::now);
            let gameplay = profile && Phase::active();
            if profile { machine.profile_gameplay(gameplay); }
            let detailed = profile && Phase::detailed();
            if detailed { machine.profile_graphics_entries(true); }
            let phase = profile.then(|| Phase::start(0,machine.pc));
            let advanced =
                catch_unwind(AssertUnwindSafe(|| if observed {machine.advance_slice_to_checkpoint(session.dispatch,stop,checkpoint,256)} else {advance_drive_slice(&mut machine,session.dispatch,stop)}))
                    .unwrap_or_else(|_| Err("Panic in AOT drive; shared VM lock retained".into()));
            if let Some(p) = phase { p.finish(); }
            if detailed {
                machine.profile_graphics_entries(false);
                Phase::entries(machine.take_graphics_times());
            }
            if gameplay { Phase::collect(machine.finish_profile_slice()); }
            if let Some(start) = slice_start { execution += start.elapsed(); }
            if observed {
                if let Some(at) = machine.take_logic_timestamp() {
                    session.objects.borrow_mut().metrics.logic_tick(&machine.memory,at);
                }
            }
            match advanced {
                Ok(suspended) => suspended,
                Err(error) => {
                    log_fault_context(&machine);
                    // Diagnostics only: addresses identify the source caller without
                    // executing an untranslated error/UI path or exposing host pointers.
                    let stack = machine.regs[4];
                    let caller = machine
                        .memory
                        .read32(stack)
                        .map(|value| format!("{value:08x}"))
                        .unwrap_or_else(|_| "unmapped".into());
                    return Err(format!("{error}; guest SP={stack:08x}, caller={caller}"));
                }
            }
        };
        match suspended {
            Suspension::Yielded => {
                let start = (boot.is_some() || load_scene.is_some()).then(std::time::Instant::now);
                // Preserve checkpoint and focus polling on every slice. Only
                // coalesce voluntary OS handoffs during active gameplay.
                let playing = outer_game && if observed {
                    Phase::active()
                } else {
                    session.machine.borrow().memory.read32(crate::session_metrics::SCENE).ok() == Some(0)
                };
                if playing {
                    let now = std::time::Instant::now();
                    let recovering = session.machine.borrow().recovering_offline_ticks();
                    let (limit, interval) = if recovering { (7, 300) } else { (3, 100) };
                    if deferred_yields < limit && last_gameplay_yield.is_some_and(|last|
                        now.duration_since(last) < std::time::Duration::from_micros(interval))
                    {
                        deferred_yields += 1;
                        continue;
                    }
                    deferred_yields = 0;
                    last_gameplay_yield = Some(now);
                }
                let phase = profile.then(|| Phase::start(1,0));
                std::thread::yield_now();
                if let Some(p) = phase { p.finish(); }
                if let Some(start) = start {
                    yielding += start.elapsed();
                    yields += 1;
                }
                continue;
            },
            Suspension::Stopped => {
                let mut m=session.machine.borrow_mut();
                if !observed||m.pc==stop {return Ok(());}
                let scene=m.memory.read32(crate::session_metrics::SCENE).unwrap_or(u32::MAX);
                let next=m.memory.read32(crate::session_metrics::NEXT_SCENE).unwrap_or(u32::MAX);
                let mut o=session.objects.borrow_mut();
                o.metrics.boundary(m.pc,if m.pc==crate::session_metrics::INIT {m.regs[0]} else {scene},next,std::time::Instant::now());
                checkpoint=o.metrics.next_boundary();
                if m.pc == crate::session_metrics::INIT {
                    if let Some(begin) = boot.take() {
                        rbo_diagnostics::line(format_args!(
                            "RBO_PROFILE pre_scene wall_ms={:.3} guest_ms={:.3} steps={} yields={} yield_ms={:.3} services_ms={:.3} slowest_service_pc={:08x} slowest_service_ms={:.3}",
                            begin.elapsed().as_secs_f64()*1000.0, execution.as_secs_f64()*1000.0,
                            m.steps, yields, yielding.as_secs_f64()*1000.0, boot_services.as_secs_f64()*1000.0,
                            boot_max.1, boot_max.0.as_secs_f64()*1000.0));
                    }
                    let id = m.regs[0];
                    load_scene = Some(id);
                    if id == 0 {
                        ddraw_session::warm_graphics();
                        if matches!(crate::gameplay_metrics::location(&m.memory), Some((1, _))) {
                            session.host.borrow().warm_stage_one();
                        }
                    }
                    execution = std::time::Duration::ZERO;
                    yielding = std::time::Duration::ZERO;
                    yields = 0;
                    m.profile_load_boundary(true, id);
                } else if m.pc == crate::session_metrics::INITIALIZED {
                    if let Some(id) = load_scene.take() {
                        m.profile_load_boundary(false, id);
                        // Hashing is inside the guest slice, not additive.
                        rbo_diagnostics::line(format_args!(
                            "RBO_PROFILE init_driver scene_id={} execution_including_hash_ms={:.3} yields={} yield_ms={:.3}",
                            id, execution.as_secs_f64()*1000.0, yields, yielding.as_secs_f64()*1000.0));
                    }
                }
                // Resume the same instruction. The extra stop never patches a
                // guest PC, stack, clock, budget, service or scene variable.
                continue;
            },
            Suspension::Service(pending) => {
                let phase = profile.then(|| {
                    let index = match &pending.request {
                        Request::Direct3DIndexedQuad { .. } | Request::Direct3DIndexedTriangle { .. } => 2,
                        Request::CreateDrawSurface { .. } | Request::DrawSurfaceLock { .. }
                        | Request::DrawSurfaceUnlock { .. } | Request::DrawSurfaceUnlockLocal { .. }
                        | Request::DrawSurfaceCopy { .. } => 3,
                        Request::OpenRead { .. } | Request::ReadFile { .. } | Request::SeekFile { .. } => 4,
                        request if is_audio_service(request) => 5,
                        _ => 6,
                    };
                    Phase::service(index,session.machine.borrow().pc, &pending.request)
                });
                let boot_call = boot.map(|_| (std::time::Instant::now(), session.machine.borrow().pc));
                let audio_call = (observed && is_audio_service(&pending.request)).then(|| {
                    let phase = if boot.is_some() { "startup" }
                        else if load_scene.is_some() { "initialization" }
                        else { "scene" };
                    (phase, session.machine.borrow().pc, std::time::Instant::now())
                });
                let mut poring_menu = None;
                let call_id = session.next_call.get();
                session.next_call.set(
                    call_id
                        .checked_add(1)
                        .ok_or("Service call counter overflow")?,
                );
                session.active_calls.borrow_mut().push(call_id);
                let _active_call = ActiveCall(&session.active_calls);
                let texture_op = match &pending.request {
                    Request::CreateDrawSurface { .. } => Some(0),
                    Request::DrawSurfaceLock { .. } => Some(1),
                    Request::DrawSurfaceUnlock { .. } | Request::DrawSurfaceUnlockLocal { .. } => Some(2),
                    _ => None,
                };
                let tavern_timer = (observed && texture_op.is_some()
                    && session.objects.borrow().metrics.in_tavern()).then(std::time::Instant::now);
                let timing = (observed && checkpoint == crate::session_metrics::INITIALIZED
                    && session.objects.borrow().metrics.measuring_initialization())
                    .then(|| {
                        use crate::session_metrics::*;
                        let category = match &pending.request {
                            Request::OpenRead { .. } | Request::ReadFile { .. }
                            | Request::SeekFile { .. } => LOAD_FILES,
                            Request::CreateDrawSurface { .. } | Request::DrawSurfaceLock { .. }
                            | Request::DrawSurfaceUnlock { .. } | Request::DrawSurfaceUnlockLocal { .. } | Request::DrawSurfaceCopy { .. }
                            | Request::DrawSurfacePresent { .. } => LOAD_GRAPHICS,
                            Request::CreateSecondarySoundBuffer { .. }
                            | Request::LockSoundBuffer { .. } | Request::UnlockSoundBuffer { .. }
                            | Request::PlaySoundBuffer { .. } => LOAD_AUDIO,
                            _ => LOAD_OTHER,
                        };
                        (category, std::time::Instant::now())
                    });
                let injected_audio = audio_fault::reply(&pending.request);
                let reply = match &pending.request {
                    Request::OnlineProbe { hosting } if session.manual_menu => {
                        // No RefCell borrow may cross a modal message loop.
                        if start_online_game(session, &pending, *hosting)? {
                            return Ok(());
                        }
                        Reply::value(1)
                    }
                    Request::StartOpening { window, .. } if session.application => {
                        session.objects.borrow_mut().metrics.set_movie(true,std::time::Instant::now());
                        if *window != 0x10004 { return Err("Unknown movie window token".into()); }
                        let path = session.host.borrow().opening_path()?;
                        let volume=session.host.borrow().channel_volume_percent(true);
                        // Own PCM clock + existing Vulkan surface; no video HWND.
                        let mut movie = std::mem::take(&mut session.objects.borrow_mut().movie);
                        let result=(||{movie.start(&path,volume)?;ddraw_session::movie_present(session,movie.pixels()?)?;movie.play()})();
                        session.objects.borrow_mut().movie = movie;
                        result?;
                        let mut reply = Reply::with_bytes(1, 0x26528a8, 1u32.to_le_bytes().to_vec());
                        for (address, value) in [(0x26529e0, 2u32), (0x26529d8, 0)] {
                            reply.writes.push(rbo_runtime::services::Write { address, bytes: value.to_le_bytes().to_vec() });
                        }
                        reply
                    }
                    Request::PollOpening if session.application => {
                        let mut movie = std::mem::take(&mut session.objects.borrow_mut().movie);
                        let result=(||{let(finished,dirty)=movie.update()?;if dirty{ddraw_session::movie_present(session,movie.pixels()?)?;}Ok::<bool,String>(finished)})();
                        session.objects.borrow_mut().movie = movie;
                        // Yield to PCM and native messages. Frames are selected from
                        // played sample positions, never the source polling rate.
                        std::thread::sleep(std::time::Duration::from_millis(1));
                        let finished = result? as u32;
                        Reply::with_bytes(finished, 0x26528a0, finished.to_le_bytes().to_vec())
                    }
                    Request::StopOpening if session.application => {
                        session.objects.borrow_mut().metrics.set_movie(false,std::time::Instant::now());
                        let mut movie = std::mem::take(&mut session.objects.borrow_mut().movie);
                        let result = movie.close();
                        ddraw_session::movie_close(session);
                        session.objects.borrow_mut().movie = movie;
                        result?;
                        let mut reply = Reply::with_bytes(1, 0x26528a8, 0u32.to_le_bytes().to_vec());
                        for (address, value) in [(0x26529e0, 3u32), (0x26529d4, 1)] {
                            reply.writes.push(rbo_runtime::services::Write { address, bytes: value.to_le_bytes().to_vec() });
                        }
                        reply.writes.push(rbo_runtime::services::Write { address: 0x26528d0, bytes: vec![0] });
                        reply
                    }
                    _ if injected_audio.is_some() => injected_audio.unwrap(),
                    Request::GetAotThreadExitCode {
                        handle,
                        destination,
                    } if session.application => {
                        let code = session.objects.borrow().threads.exit_code(*handle)?;
                        Reply::with_bytes(1, *destination, code.to_le_bytes().to_vec())
                    }
                    Request::WaitForSingle {
                        handle,
                        milliseconds,
                    } if session.application && session.objects.borrow().threads.owns(*handle) => {
                        Reply::value(
                            session
                                .objects
                                .borrow()
                                .threads
                                .wait(*handle, *milliseconds)?,
                        )
                    }
                    Request::CloseHandle { handle }
                        if session.application
                            && session.objects.borrow().threads.owns(*handle) =>
                    {
                        session.objects.borrow_mut().threads.close(*handle)?;
                        Reply::value(1)
                    }
                    Request::CreateAotThread {
                        entry,
                        parameter,
                        id_address,
                    } if session.application => {
                        let process =
                            std::sync::Arc::new(rbo_runtime::threads::Process::from_shared(
                                session.machine.clone(),
                                session.dispatch,
                            ));
                        let mut host = session.host.borrow().experimental_thread_host()?;
                        host.set_thread_audio(dsound_session::ThreadAudioHost::for_worker(
                            session, *parameter,
                        )?);
                        if let Some(context) =
                            process.try_create_context_auto(*entry, *parameter)?
                        {
                            let created=session.objects.borrow_mut().threads.create_api(process,context,Box::new(host))?;
                            match created {
                                crate::threads::CreateOutcome::Created { token, id } => {
                                    dsound_session::register_stream_worker(session,*entry,*parameter,token)?;
                                    if *id_address == 0 {
                                        Reply::value(token)
                                    } else {
                                        Reply::with_bytes(
                                            token,
                                            *id_address,
                                            id.to_le_bytes().to_vec(),
                                        )
                                    }
                                }
                                crate::threads::CreateOutcome::Failed { error } => {
                                    Reply::failure(0, error)
                                }
                            }
                        } else {
                            Reply::failure(0, 8)
                        }
                    }
                    Request::SetRectangle { .. }
                    | Request::AdjustRectangle { .. }
                    | Request::GetDesktopWindow
                    | Request::GetWindowRectangle { .. }
                    | Request::GetClientRectangle { .. }
                    | Request::SetWindowStyle { .. }
                    | Request::MoveOwnWindow { .. }
                    | Request::PositionOwnWindow { .. }
                    | Request::GetScreenMetric { .. }
                        if session.application =>
                    {
                        window_geometry::invoke(session, &pending.request)?
                    }
                    Request::CreatePrimarySoundBuffer { .. }
                    | Request::CreateSecondarySoundBuffer { .. }
                    | Request::DuplicateSoundBuffer { .. }
                    | Request::SetSoundPosition { .. }
                    | Request::SetSoundVolume { .. }
                    | Request::PlaySoundBuffer { .. }
                    | Request::PlaySoundBufferOnce { .. }
                    | Request::LockSoundBuffer { .. }
                    | Request::UnlockSoundBuffer { .. }
                    | Request::QuerySoundNotify { .. }
                    | Request::SoundNotifyRelease { .. }
                    | Request::SetSoundNotifications { .. }
                    | Request::StopSoundBuffer { .. }
                    | Request::SoundBufferStatus { .. }
                    | Request::SoundBufferRelease { .. }
                    | Request::DirectSoundCreate8 { .. }
                    | Request::DirectSoundRelease { .. }
                    | Request::SetSoundCooperativeLevel { .. }
                        if session.application =>
                    {
                        dsound_session::invoke(session, &pending.request)?
                    }
                    Request::ImmGetContext { .. }
                    | Request::ImmSetOpenStatus { .. }
                    | Request::ImmAssociateContext { .. }
                    | Request::ImmGetDefaultIMEWnd { .. }
                    | Request::ImmReleaseContext { .. }
                    | Request::DestroyWindow { .. }
                        if session.application =>
                    {
                        ime_session::invoke(session, &pending.request)?
                    }
                    Request::DirectDrawCreate7 { .. }
                    | Request::CreateDrawClipper { .. }
                    | Request::DrawClipperRelease { .. }
                    | Request::DrawClipperSetWindow { .. }
                    | Request::DrawSurfaceSetClipper { .. }
                    | Request::DrawSurfaceAttach { .. }
                    | Request::CreateDrawSurface { .. }
                    | Request::DrawSurfaceRelease { .. }
                    | Request::DrawSurfaceGetDesc { .. }
                    | Request::DrawSurfaceLock { .. }
                    | Request::DrawSurfaceUnlock { .. } | Request::DrawSurfaceUnlockLocal { .. }
                    | Request::DrawSurfaceSetColorKey { .. }
                    | Request::DrawSurfaceClearBlack { .. }
                    | Request::DrawSurfaceCopy { .. }
                    | Request::DrawSurfacePresent { .. }
                    | Request::QueryDirect3D7 { .. }
                    | Request::Direct3DRelease { .. }
                    | Request::Direct3DEnumDevices { .. }
                    | Request::Direct3DEnumDepthFormats { .. }
                    | Request::CreateDirect3DDevice { .. }
                    | Request::Direct3DDeviceRelease { .. }
                    | Request::Direct3DEnumTextureFormats { .. }
                    | Request::Direct3DDeviceGetCaps { .. }
                    | Request::Direct3DSetTransform { .. }
                    | Request::Direct3DSetViewport { .. }
                    | Request::Direct3DDisableStencil { .. }
                    | Request::Direct3DClearTexture { .. }
                    | Request::Direct3DBindRenderTarget { .. }
                    | Request::Direct3DScene { .. }
                    | Request::Direct3DClear { .. }
                    | Request::Direct3DBindTexture { .. }
                    | Request::Direct3DIndexedQuad { .. }
                    | Request::Direct3DIndexedTriangle { .. }
                    | Request::Direct3DRenderState { .. }
                    | Request::Direct3DTextureState { .. }
                    | Request::DirectDrawGetDisplayMode { .. }
                    | Request::DirectDrawGetDeviceIdentifier { .. }
                    | Request::DirectDrawEnumDisplayModes { .. }
                    | Request::DirectDrawSetCooperativeLevel { .. }
                    | Request::DirectDrawRelease { .. }
                        if session.application =>
                    {
                        ddraw_session::invoke(session, &pending.request).map_err(|error| {
                            let m=session.machine.borrow();
                            let caller=m.memory.read32(m.regs[4]).unwrap_or(0);
                            let request=format!("{:?}",pending.request);
                            format!("Graphics service: {error}; caller={caller:08x}; {}", request.chars().take(600).collect::<String>())
                        })?
                    }
                    Request::DirectInputCreate8 { .. }
                    | Request::DirectInputRelease { .. }
                    | Request::DirectInputCreateDevice8 { .. }
                    | Request::DirectInputDeviceRelease { .. }
                    | Request::SetInputDataFormat { .. }
                    | Request::SetInputCooperativeLevel { .. }
                    | Request::SetInputBufferSize { .. }
                    | Request::AcquireInputDevice { .. }
                    | Request::UnacquireInputDevice { .. }
                    | Request::PollInputDevice { .. }
                    | Request::GetInputDeviceState { .. }
                    | Request::EnumInputDevices { .. }
                    | Request::GetInputDeviceStatus { .. }
                    | Request::EnumInputObjects { .. }
                    | Request::SetInputAxisRange { .. }
                    | Request::GetInputJoystickId { .. }
                        if session.application =>
                    {
                        dinput_session::invoke(session, &pending.request)?
                    }
                    Request::CoInitialize if session.application => {
                        // SAFETY: reserved NULL, initializes only this thread; no borrows
                        // survive across COM, which may run callbacks.
                        let result = unsafe { CoInitialize(ptr::null_mut()) };
                        if result >= 0 {
                            let mut objects = session.objects.borrow_mut();
                            objects.com_debt = objects
                                .com_debt
                                .checked_add(1)
                                .ok_or("COM initialization counter overflow")?;
                        }
                        Reply::value(result as u32)
                    }
                    Request::CoUninitialize if session.application => {
                        if session.objects.borrow().com_debt == 0 {
                            return Err(
                                "Unbalanced CoUninitialize outside this cut's contract".into()
                            );
                        }
                        // SAFETY: one owned successful initialization on this thread.
                        unsafe {
                            CoUninitialize();
                        }
                        session.objects.borrow_mut().com_debt -= 1;
                        Reply::value(0)
                    }
                    Request::GetActiveWindow if session.application => {
                        // SAFETY: no pointers; borrowed HWND result remains native.
                        let active = unsafe { GetActiveWindow() };
                        let own = session.objects.borrow().windows.first().copied();
                        if active.is_null() {
                            Reply::value(0)
                        } else if own == Some(active) {
                            Reply::value(0x10004)
                        } else {
                            return Err("Unknown active HWND on runtime thread".into());
                        }
                    }
                    Request::PeekMessage {
                        destination,
                        window,
                        min,
                        max,
                        remove,
                    } if session.application => {
                        if *remove > 1 {
                            return Err("PeekMessage queue flags outside cut".into());
                        }
                        let hwnd = match *window {
                            0 => ptr::null_mut(),
                            0x10004 => *session
                                .objects
                                .borrow()
                                .windows
                                .first()
                                .ok_or("Window not created")?,
                            _ => return Err("Unknown PeekMessage filter HWND".into()),
                        };
                        let mut native = MSG::default();
                        // SAFETY: native stack MSG; borrows ended before sent-message callbacks.
                        let found = unsafe { PeekMessageA(&mut native, hwnd, *min, *max, *remove) };
                        if found == 0 {
                            Reply::value(0)
                        } else {
                            let own = session.objects.borrow().windows.first().copied();
                            let (token, w, l) =
                                if native.hwnd.is_null() && native.message == WM_QUIT {
                                    (0, native.wParam as u32, native.lParam as u32)
                                } else if own == Some(native.hwnd) {
                                    if session.manual_menu && (native_menu_payload(native.message)
                                        || poring_debug::key_menu(native.message, native.wParam, native.lParam)) {
                                        // Dispatch retains the native MSG. Neither parameter belongs in guest memory.
                                        (0x10004, 0, 0)
                                    } else if session.manual_menu && host_system_notification(native.message) {
                                        // The guest pump forwards this MSG unchanged. Dispatch
                                        // uses the captured native MSG, including its LPARAM.
                                        let w = u32::try_from(native.wParam)
                                            .map_err(|_| "System notification WPARAM exceeds guest32")?;
                                        (0x10004, w, 0)
                                    } else {
                                        let (w, l) = marshal_creation_message(
                                            native.hwnd,
                                            native.message,
                                            native.wParam,
                                            native.lParam,
                                            0,
                                        )?;
                                        (0x10004, w, l)
                                    }
                                } else {
                                    // The observed pump only tests message ID and forwards
                                    // MSG unchanged. Other native windows (e.g. IME/DWM)
                                    // therefore retain native payloads in the captured MSG;
                                    // guest values are opaque, unmapped references only.
                                    let mut objects = session.objects.borrow_mut();
                                    let next = 0x10100u32
                                        .checked_add(objects.borrowed_windows.len() as u32)
                                        .ok_or("Borrowed HWND table overflow")?;
                                    let token = if native.hwnd.is_null() {
                                        0
                                    } else {
                                        *objects
                                            .borrowed_windows
                                            .entry(native.hwnd as usize)
                                            .or_insert(next)
                                    };
                                    (token, 0x74000000, 0x74000004)
                                };
                            let message = GuestMessage {
                                window: token,
                                message: native.message,
                                wparam: w,
                                lparam: l,
                                time: native.time,
                                x: native.pt.x,
                                y: native.pt.y,
                            };
                            if session.queued.borrow().len() > 1024 {
                                return Err("Queued MSG slot limit exceeded".into());
                            }
                            session
                                .queued
                                .borrow_mut()
                                .insert(*destination, (native, message));
                            Reply::with_bytes(found as u32, *destination, message.bytes())
                        }
                    }
                    Request::TranslateMessage { address, message }
                    | Request::DispatchMessage { address, message }
                        if session.application =>
                    {
                        let (native, expected) = session
                            .queued
                            .borrow()
                            .get(address)
                            .copied()
                            .ok_or("MSG was not produced by PeekMessage in this session")?;
                        if message != &expected {
                            return Err("MSG changed after native capture; schema needs explicit marshalling".into());
                        }
                        // SAFETY: captured native MSG; never a cast of guest memory.
                        let result = unsafe {
                            match &pending.request {
                                Request::TranslateMessage { .. } => {
                                    TranslateMessage(&native) as isize
                                }
                                _ if outer_game && poring_debug::shortcut(session, &native) => {
                                    if matches!(native.message, WM_KEYDOWN | WM_SYSKEYDOWN)
                                        && native.lParam & (1 << 30) == 0 {
                                        poring_menu = Some(native.hwnd);
                                    }
                                    0
                                }
                                _ => DispatchMessageA(&native),
                            }
                        };
                        Reply::value(guest_lresult(result)?)
                    }
                    Request::ScreenPointToClient {
                        window,
                        destination,
                        point,
                    }
                    | Request::ClientPointToScreen {
                        window,
                        destination,
                        point,
                    } if session.application => {
                        if *window != 0x10004 {
                            return Err("Unknown ScreenToClient window".into());
                        }
                        let hwnd = *session
                            .objects
                            .borrow()
                            .windows
                            .first()
                            .ok_or("Window not created")?;
                        let mut native = windows_sys::Win32::Foundation::POINT {
                            x: point[0],
                            y: point[1],
                        };
                        // SAFETY: own live HWND, initialized native POINT; no guest pointer cast.
                        let result = unsafe {
                            if matches!(&pending.request, Request::ClientPointToScreen { .. }) {
                                windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut native)
                            } else {
                                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut native)
                            }
                        };
                        Reply::with_bytes(
                            result as u32,
                            *destination,
                            [native.x, native.y]
                                .into_iter()
                                .flat_map(i32::to_le_bytes)
                                .collect(),
                        )
                    }
                    Request::ShowCursor { show } if session.application => {
                        let next = session
                            .objects
                            .borrow()
                            .cursor_delta
                            .checked_add(if *show { 1 } else { -1 })
                            .ok_or("Cursor accounting overflow")?;
                        if next.unsigned_abs() > 1024 {
                            return Err("Cursor accounting exceeds bounded probe".into());
                        }
                        // SAFETY: native scalar bool; no memory/pointer arguments.
                        let result = unsafe { ShowCursor(*show as i32) };
                        session.objects.borrow_mut().cursor_delta = next;
                        Reply::value(result as u32)
                    }
                    Request::PostQuitMessage { code } if session.application => {
                        // SAFETY: only posts to this own runtime thread's message queue.
                        unsafe {
                            PostQuitMessage(*code);
                        }
                        Reply::value(0)
                    }
                    Request::GetWindowIcon { window, kind, dpi } if session.application => {
                        if *window != 0x10004 || *kind > 2 {
                            return Err("WM_GETICON window/type outside bounded contract".into());
                        }
                        let hwnd = *session
                            .objects
                            .borrow()
                            .windows
                            .first()
                            .ok_or("Icon window not created")?;
                        let value =
                            unsafe { SendMessageA(hwnd, 0x7f, *kind as usize, *dpi as isize) };
                        Reply::value(session.host.borrow_mut().icon_token(value as usize)?)
                    }
                    Request::SetWindowIcon { window, kind, icon } if session.application => {
                        if *window != 0x10004 || *kind > 1 {
                            return Err("WM_SETICON window/type outside bounded contract".into());
                        }
                        let hwnd = *session
                            .objects
                            .borrow()
                            .windows
                            .first()
                            .ok_or("Icon window not created")?;
                        let pointer = session.host.borrow().icon_pointer(*icon)?;
                        // SAFETY: own live HWND, typed icon handle (or NULL). No
                        // borrow survives SendMessage, which reenters our WndProc.
                        let old =
                            unsafe { SendMessageA(hwnd, 0x80, *kind as usize, pointer as isize) };
                        Reply::value(session.host.borrow_mut().icon_token(old as usize)?)
                    }
                    Request::ShowWindow { window, .. }
                    | Request::UpdateWindow { window }
                    | Request::SetFocus { window }
                    | Request::ForegroundOwnWindow { window }
                        if session.application =>
                    {
                        if *window != 0x10004 {
                            return Err("Unknown lifecycle window token".into());
                        }
                        let hwnd = *session
                            .objects
                            .borrow()
                            .windows
                            .first()
                            .ok_or("Window not created")?;
                        // SAFETY: own live window; all borrows end before callback-capable APIs.
                        let value = unsafe {
                            match &pending.request {
                                Request::ShowWindow { command, .. } => {
                                    ShowWindow(hwnd, *command) as u32
                                }
                                Request::UpdateWindow { .. } => UpdateWindow(hwnd) as u32,
                                Request::ForegroundOwnWindow { .. } => SetForegroundWindow(hwnd) as u32,
                                Request::SetFocus { .. } => {
                                    let old = SetFocus(hwnd);
                                    if old.is_null() {
                                        0
                                    } else if old == hwnd {
                                        0x10004
                                    } else {
                                        return Err("Unknown previous focus HWND".into());
                                    }
                                }
                                _ => unreachable!(),
                            }
                        };
                        Reply::value(value)
                    }
                    Request::DefWindowProc {
                        window,
                        message,
                        wparam,
                        lparam,
                    } => {
                        let native = *session
                            .frames
                            .borrow()
                            .last()
                            .ok_or("Default procedure outside native callback")?;
                        if *window != 0x10004
                            || *message != native.msg
                            || *wparam != native.guest_w
                            || *lparam != native.guest_l
                        {
                            return Err(
                                "Default procedure arguments differ from native callback frame"
                                    .into(),
                            );
                        }
                        // SAFETY: values come from the live Windows callback frame;
                        // no guest pointer becomes native, and all borrows ended above.
                        let value =
                            unsafe { DefWindowProcA(native.hwnd, native.msg, native.w, native.l) };
                        let value = if matches!(native.msg, 0x7f | 0x80) {
                            session.host.borrow_mut().icon_token(value as usize)?
                        } else {
                            guest_lresult(value)?
                        };
                        session.records.borrow_mut()[native.record].default_value = Some(value);
                        Reply::value(value)
                    }
                    Request::RegisterClass { class } if session.application => {
                        if class.procedure != session.target
                            || class.class_extra != 0
                            || class.window_extra != 0
                        {
                            return Err(
                                "WNDCLASS callback/extra fields outside current profile".into()
                            );
                        }
                        let resources = session.host.borrow().window_resources(
                            class.module,
                            class.icon,
                            class.cursor,
                            class.brush,
                        )?;
                        let name = CString::new(class.name.clone())
                            .map_err(|_| "Class name contains NUL")?;
                        let wc = WNDCLASSA {
                            style: class.style,
                            lpfnWndProc: Some(procedure),
                            hInstance: resources[0] as *mut _,
                            hIcon: resources[1] as *mut _,
                            hCursor: resources[2] as *mut _,
                            hbrBackground: resources[3] as *mut _,
                            lpszClassName: name.as_ptr().cast(),
                            ..Default::default()
                        };
                        // SAFETY: native layout built field-by-field, resource kinds checked;
                        // callback address is ours, never the original guest address.
                        let atom = unsafe { RegisterClassA(&wc) };
                        if atom == 0 {
                            Reply::failure(0, unsafe {
                                windows_sys::Win32::Foundation::GetLastError()
                            })
                        } else {
                            session
                                .objects
                                .borrow_mut()
                                .classes
                                .push((name, resources[0]));
                            Reply::value(u32::from(atom))
                        }
                    }
                    Request::CreateWindow { window } if session.application => {
                        if window.parent != 0 || window.menu != 0 || window.parameter != 0 {
                            return Err(
                                "CreateWindow parent/menu/parameter need marshalling".into()
                            );
                        }
                        let module =
                            session
                                .host
                                .borrow()
                                .window_resources(window.module, 0, 0, 0)?[0];
                        let class =
                            CString::new(window.class.clone()).map_err(|_| "Class contains NUL")?;
                        let api = match std::env::var("RBO_RENDER_API").as_deref() {
                            Ok("d3d9") => "Direct3D 9",
                            Ok("d3d11") => "Direct3D 11",
                            Ok("opengl") => "OpenGL",
                            _ => "Vulkan",
                        };
                        let title = CString::new(format!("RBO-Rebuilt | {api}")).unwrap();
                        if !session
                            .objects
                            .borrow()
                            .classes
                            .iter()
                            .any(|(name, _)| name == &class)
                        {
                            return Err("CreateWindow class not registered by this runtime".into());
                        }
                        let (style,width,height)=if session.manual_menu {
                            window_geometry::initial_window_geometry(window.style,window.extended_style)?
                        } else {(window.style,window.width,window.height)};
                        // SAFETY: owned C strings and checked module, no guest pointer.
                        // All guest/host RefCell borrows are dropped before callbacks.
                        let hwnd = unsafe {
                            CreateWindowExA(
                                window.extended_style,
                                class.as_ptr().cast(),
                                title.as_ptr().cast(),
                                style,
                                window.x,
                                window.y,
                                width,
                                height,
                                ptr::null_mut(),
                                ptr::null_mut(),
                                module as *mut _,
                                ptr::null(),
                            )
                        };
                        if hwnd.is_null() {
                            Reply::failure(0, unsafe {
                                windows_sys::Win32::Foundation::GetLastError()
                            })
                        } else {
                            session.objects.borrow_mut().windows.push(hwnd);
                            Reply::value(0x10004)
                        }
                    }
                    // The probe deliberately excludes APIs that change global cursor
                    // state or quit the thread. Their dispatch is still tested by oracle.
                    Request::ShowCursor { .. } | Request::PostQuitMessage { .. } => {
                        return Err("Lifecycle message outside native probe scope".into())
                    }
                    request => session
                        .host
                        .try_borrow_mut()
                        .map_err(|_| "Reentrant primitive host borrow")?
                        .invoke(request).map_err(|error| {
                            let detail: String = format!("{request:?}").chars().take(300).collect();
                            format!("Native primitive service at {:08x}: {error}; {detail}", session.machine.borrow().pc)
                        })?,
                };
                if let Some(error) = session.failure.borrow().as_ref() {
                    return Err(error.clone());
                }
                let poll_poring = outer_game && matches!(&pending.request, Request::PeekMessage { .. });
                record_host_reply(session,call_id,&pending.request,&reply);
                session
                    .machine
                    .try_borrow_mut()
                    .map_err(|_| "Guest borrowed during service completion")?
                    .complete_service(pending, reply)?;
                if let Some(p) = phase { p.finish(); }
                if let Some(hwnd) = poring_menu {
                    poring_debug::open(session, hwnd)?;
                }
                if poll_poring { poring_debug::refill(session)?; }
                if let Some((phase, pc, started)) = audio_call {
                    let elapsed = started.elapsed();
                    let (calls, total, peak) = audio_services.timings.entry((phase, pc)).or_default();
                    *calls += 1;
                    *total += elapsed;
                    *peak = (*peak).max(elapsed);
                }
                if let Some((started, pc)) = boot_call {
                    let elapsed = started.elapsed();
                    boot_services += elapsed;
                    if elapsed > boot_max.0 { boot_max = (elapsed, pc); }
                }
                if let Some((category, started)) = timing {
                    let elapsed = started.elapsed();
                    let mut o = session.objects.borrow_mut();
                    o.metrics.initialization_service(category, elapsed);
                    if let Some(index) = texture_op {
                        o.metrics.texture_service(index, elapsed);
                    }
                } else if let (Some(index), Some(started)) = (texture_op, tavern_timer) {
                    session.objects.borrow_mut().metrics.tavern_texture_service(index, started);
                }
            }
        }
    }
}

/// Suspend only the outer source driver, never a reentrant WndProc/native API.
/// Pump real messages without retaining VM, object or host borrows so restore,
/// minimize and close remain responsive. Main-source clocks exclude this time;
/// the independent native audio worker keeps streaming music.
fn wait_for_focus(session:&Session)->Result<()>{
    if !session.host.borrow().pause_on_focus_loss(){return Ok(());}
    session.host.borrow_mut().set_source_paused(true)?;
    {let mut o=session.objects.borrow_mut();o.metrics.set_paused(true,std::time::Instant::now());}
    let result=(||->Result<()>{
        while !session.focused.get()&&!session.manual_closed.get(){
            let mut message:MSG=unsafe{std::mem::zeroed()};
            while unsafe{PeekMessageA(&mut message,ptr::null_mut(),0,0,PM_REMOVE)}!=0{
                if message.message==WM_QUIT{session.manual_closed.set(true);break;}
                unsafe{TranslateMessage(&message);DispatchMessageA(&message);}
                if let Some(error)=session.failure.borrow().as_ref(){return Err(error.clone());}
            }
            if !session.focused.get()&&!session.manual_closed.get(){std::thread::sleep(std::time::Duration::from_millis(10));}
        }
        Ok(())
    })();
    let resumed=session.host.borrow_mut().set_source_paused(false);
    {let mut o=session.objects.borrow_mut();o.metrics.set_paused(false,std::time::Instant::now());}
    resumed?;result
}

// Only filter the live client window. DirectInput bindings and title-bar
// actions remain independent of the legacy WM_KEYDOWN exit shortcut.
fn ignore_live_input(msg: u32, w: WPARAM) -> bool {
    matches!(msg, WM_RBUTTONDOWN | WM_RBUTTONUP | WM_RBUTTONDBLCLK)
        || (matches!(msg, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR)
            && w == 27)
}

fn native_show_command(msg: u32, w: WPARAM) -> bool {
    msg == WM_SYSCOMMAND && matches!(w & !15, v if v == SC_MINIMIZE as usize || v == SC_RESTORE as usize)
}

#[cfg(test)]
#[test]
fn modal_idle_notification_stays_in_the_native_window() {
    assert!(host_system_notification(WM_ENTERIDLE));
    for msg in 0x0090..=0x0095 {
        assert!(host_system_notification(msg));
    }
    assert!(!host_system_notification(WM_NCHITTEST));
    assert!(!host_system_notification(WM_CLOSE));
    assert!(!host_system_notification(WM_KEYDOWN));
}

// Windows UAH menu notifications carry native pointers (notably 0093).
// They can arrive during popup destruction, after TrackPopupMenu returns.
fn native_menu_payload(message: u32) -> bool {
    matches!(message, 0x0090..=0x0095)
}

fn host_system_notification(message: u32) -> bool {
    native_menu_payload(message) || matches!(message, WM_POWERBROADCAST | WM_DPICHANGED | WM_ENTERIDLE)
}

const TOGGLE_BORDERLESS: u32 = WM_APP + 0x52;

fn alt_enter(msg: u32, key: WPARAM, flags: LPARAM) -> bool {
    matches!(msg, WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SYSCHAR)
        && key == 0x0d && flags & (1 << 29) != 0
}

#[cfg(test)]
#[test]
fn alt_enter_is_handled_without_capturing_standard_enter_or_alt_f4() {
    assert!(alt_enter(WM_SYSKEYDOWN, 0x0d, 1 << 29));
    assert!(alt_enter(WM_SYSCHAR, 0x0d, 1 << 29));
    assert!(!alt_enter(WM_KEYDOWN, 0x0d, 0));
    assert!(!alt_enter(WM_SYSKEYDOWN, 0x73, 1 << 29));
}

fn toggle_borderless(session: &Session, hwnd: HWND) -> Result<()> {
    use crate::display_mode::Mode;
    let mode = session.host.borrow().window_mode();
    if mode == Mode::Windowed {
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(hwnd, &mut placement) } == 0 {
            return Err("Cannot read window placement".into());
        }
        let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
        let display = match crate::display_mode::apply(hwnd, Mode::Borderless, [640, 480]) {
            Ok(display) => display,
            Err(error) => {
                unsafe {
                    SetWindowLongW(hwnd, GWL_STYLE, style);
                    SetWindowPlacement(hwnd, &placement);
                }
                return Err(error);
            }
        };
        session.objects.borrow_mut().display = Some(display);
        session.host.borrow_mut().set_window_mode(Mode::Borderless);
        session.windowed_placement.set(Some((style, placement)));
    } else if let Some((style, placement)) = session.windowed_placement.take() {
        session.host.borrow_mut().set_window_mode(Mode::Windowed);
        session.objects.borrow_mut().display = None;
        unsafe {
            SetWindowLongW(hwnd, GWL_STYLE, style);
            SetWindowPlacement(hwnd, &placement);
            SetWindowPos(hwnd, ptr::null_mut(), 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if PREVIEW_HOLDING.with(|v| v.get()) {
        if msg == WM_CLOSE
            || (msg == WM_SYSCOMMAND && w & 0xfff0 == SC_CLOSE as usize)
        {
            PREVIEW_CLOSED.with(|v| v.set(true));
            return 0;
        }
        // Frozen diagnostic viewer: normal window management without source updates.
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    }
    let session = CURRENT.with(|slot| slot.borrow().clone());
    let Some(session) = session.filter(|s| s.active.get()) else {
        // SAFETY: OS supplies the live native arguments. Probe setup/cleanup is host-only.
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    };
    // F10 can generate a native system command even with the debug menu disabled.
    if session.manual_menu && poring_debug::key_menu(msg, w, l) {
        return 0;
    }
    if poring_debug::menu_notification(msg) {
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    }
    if session.manual_menu && alt_enter(msg, w, l) {
        if msg == WM_SYSKEYDOWN && l & (1 << 30) == 0 {
            unsafe { PostMessageW(hwnd, TOGGLE_BORDERLESS, 0, 0); }
        }
        return 0;
    }
    if session.manual_menu && msg == TOGGLE_BORDERLESS {
        let ready = session.objects.try_borrow().is_ok_and(|objects|
            objects.fixed_client_ready && objects.windows.first().copied() == Some(hwnd));
        if ready && session.host.try_borrow_mut().is_ok() {
            if let Err(error) = toggle_borderless(&session, hwnd) {
                eprintln!("RBO_DISPLAY toggle_failed={error}");
            }
        }
        return 0;
    }
    if ONLINE_NATIVE_ONLY.with(|value| value.get()) {
        if msg == WM_ACTIVATEAPP { session.focused.set(w != 0); }
        if msg == WM_CLOSE || (msg == WM_SYSCOMMAND && w & 0xfff0 == SC_CLOSE as usize) {
            session.manual_closed.set(true);
            return 0;
        }
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    }
    if session.manual_menu && host_system_notification(msg) {
        // Keep native notification payloads out of the guest callback. In
        // particular, the DPI suggestion is a native RECT. The selected
        // client geometry still belongs to the existing display-mode code.
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    }
    if session.manual_menu && ignore_live_input(msg, w) {
        return 0;
    }
    if session.manual_menu && native_show_command(msg, w) {
        // Windows synchronously delivers WM_SIZE and activation notifications.
        // Do not hold any VM or graphics borrow across this call.
        return unsafe { DefWindowProcA(hwnd, msg, w, l) };
    }
    // This thread's owned source windows receive the same app-activation state.
    // No RefCell borrow here: activation can reenter a native call in progress.
    if session.manual_menu&&msg==WM_ACTIVATEAPP{session.focused.set(w!=0);}
    if session.manual_menu && (msg == WM_CLOSE || (msg == WM_SYSCOMMAND && w & 0xfff0 == SC_CLOSE as usize)) {
        session.manual_closed.set(true);
        return 0;
    }
    if session.manual_menu && msg == WM_SYSCOMMAND
        && matches!(w & 0xfff0, v if v == SC_SIZE as usize || v == SC_MAXIMIZE as usize) {
        let windowed = session.host.borrow().window_mode() == crate::display_mode::Mode::Windowed;
        return if windowed { unsafe { DefWindowProcA(hwnd, msg, w, l) } } else { 0 };
    }
    let outcome = catch_unwind(AssertUnwindSafe(|| -> Result<u32> {
        if session.manual_menu&&matches!(msg,WM_DISPLAYCHANGE|WM_STYLECHANGING|WM_STYLECHANGED){return Ok(unsafe{DefWindowProcA(hwnd,msg,w,l)}as u32);}
        if session.manual_menu && msg==WM_SIZE {
            let mut o=session.objects.borrow_mut();
            if o.windows.first().copied()==Some(hwnd) {
                o.metrics.set_minimized(w==SIZE_MINIMIZED as usize,std::time::Instant::now());
            }
            drop(o);
            return Ok(unsafe { DefWindowProcA(hwnd, msg, w, l) } as u32);
        }
        if session.manual_menu && matches!(msg, WM_SIZING | WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE) {
            return Ok(unsafe { DefWindowProcA(hwnd, msg, w, l) } as u32);
        }
        if session.manual_menu && window_geometry::lock_selected_client(&session,hwnd,msg,l)? {
            return Ok(0);
        }
        // Native resize and hit testing use actual HWND dimensions. Keep
        // those messages separate from the source's logical client geometry.
        if session.manual_menu && matches!(msg, WM_GETMINMAXINFO | WM_WINDOWPOSCHANGED | WM_NCHITTEST) {
            return Ok(unsafe { DefWindowProcA(hwnd, msg, w, l) } as u32);
        }
        if !scalar_message(msg) && !session.application {
            return Err(format!("Unmarshalled native message {msg:04x}"));
        }
        if session.frames.borrow().len() >= 32 {
            return Err("Native callback depth exceeds 32".into());
        }
        let depth = session.frames.borrow().len() as u32;
        let (guest_w, guest_l) = if session.application && msg == 0x80 {
            if w > 1 {
                return Err("WM_SETICON kind outside contract".into());
            }
            (w as u32, session.host.borrow_mut().icon_token(l as usize)?)
        } else if session.application {
            match marshal_creation_message(hwnd, msg, w, l, depth) {
                Ok(args) => args,
                Err(_) if live_registered_message_fallback(session.manual_menu, msg) => {
                    // Unknown registered protocols stay on the native side.
                    // Their payload can contain a host pointer.
                    return Ok(unsafe { DefWindowProcA(hwnd, msg, w, l) } as u32);
                }
                Err(error) => return Err(error),
            }
        } else {
            let w = u32::try_from(w).map_err(|_| "Native WPARAM exceeds guest32")?;
            let l = if l < 0 {
                i32::try_from(l).map_err(|_| "Native LPARAM exceeds signed guest32")? as u32
            } else {
                u32::try_from(l).map_err(|_| "Native LPARAM exceeds guest32")?
            };
            (w, l)
        };
        let owner_service = session.machine.borrow().pc;
        let saved = session
            .machine
            .try_borrow_mut()
            .map_err(|_| "Guest borrowed on callback entry")?
            .begin_callback(session.target, &[0x10004, msg, guest_w, guest_l])?;
        session.callback_messages.borrow_mut().push(msg);
        let record = session.records.borrow().len();
        let sequence = callback_sequence(&session);
        session.records.borrow_mut().push(CallbackRecord {
            sequence,
            owner_call: session.active_calls.borrow().last().copied().unwrap_or(0),
            owner_service,
            args: [0x10004, msg, guest_w, guest_l],
            depth: depth as usize,
            value: 0,
            default_value: None,
        });
        session.frames.borrow_mut().push(NativeFrame {
            hwnd,
            msg,
            w,
            l,
            guest_w,
            guest_l,
            record,
        });
        let result = catch_unwind(AssertUnwindSafe(|| drive(&session, CALLBACK_RETURN)))
            .unwrap_or_else(|_| Err("Panic caught while executing AOT callback".into()));
        session.frames.borrow_mut().pop();
        let value = session
            .machine
            .try_borrow_mut()
            .map_err(|_| "Guest borrowed on callback exit")?
            .end_callback(saved, result.is_ok());
        result?;
        let value = value?;
        session.records.borrow_mut()[record].value = value;
        Ok(value)
    }));
    match outcome {
        Ok(Ok(value)) => {
            if matches!(msg, 0x7f | 0x80) {
                match session.host.borrow().icon_pointer(value) {
                    Ok(pointer) => pointer as isize,
                    Err(e) => {
                        *session.failure.borrow_mut() = Some(e);
                        0
                    }
                }
            } else {
                value as i32 as isize
            }
        }
        error => {
            let message = match error {
                Ok(Err(e)) => e,
                _ => "Panic caught at native callback boundary".into(),
            };
            if let Ok(mut failure) = session.failure.try_borrow_mut() {
                if failure.is_none() {
                    *failure = Some(message);
                }
            }
            0
        }
    }
}
fn live_registered_message_fallback(live: bool, message: u32) -> bool {
    live && (0xc000..=0xffff).contains(&message)
}

fn scalar_message(message: u32) -> bool {
    matches!(
        message,
        0x1c | 0x100..=0x107 | 0x200 | 0x201 | 0x202 | 0x204 | 0x205 | 0x8001
    )
}

#[cfg(test)]mod context_menu_tests{
 use super::*;
 #[test]
 fn live_shortcuts_leave_other_controls_and_close_available() {
     for msg in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_CHAR, WM_SYSCHAR] {
         assert!(ignore_live_input(msg, 27));
         assert!(!ignore_live_input(msg, 13));
     }
     for msg in [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK] {
         assert!(ignore_live_input(msg, 3));
     }
     for msg in [WM_LBUTTONDOWN, WM_NCRBUTTONDOWN, WM_CLOSE, WM_SYSCOMMAND, WM_ACTIVATEAPP] {
         assert!(!ignore_live_input(msg, 27));
     }
 }
 #[test]
 fn posted_show_commands_reach_native_dispatch_with_coordinates() {
     for command in [0xf020, 0xf022, 0xf120] {
         assert!(native_show_command(WM_SYSCOMMAND, command));
         assert_eq!(marshal_creation_message(ptr::null_mut(), WM_SYSCOMMAND, command, 0x350576, 0).unwrap(),
                    (command as u32, 0x350576));
     }
     assert!(!native_show_command(WM_SYSCOMMAND, SC_CLOSE as usize));
     assert!(!native_show_command(WM_SYSCOMMAND, 0x10000f020));
 }
 #[test]fn mouse_and_keyboard_context_packets_keep_coordinates_and_map_the_window(){
  let hwnd=0x123456789abcusize as HWND;
  for point in [0isize,0x00ee03c3,-1,(-50i32 as u16 as u32|((-100i32 as u16 as u32)<<16))as isize]{
   assert_eq!(marshal_creation_message(hwnd,WM_CONTEXTMENU,hwnd as usize,point,0).unwrap(),(0x10004,point as u32));
  }
  assert_eq!(marshal_creation_message(hwnd,WM_CONTEXTMENU,0,-1,0).unwrap(),(0,u32::MAX));
  assert!(marshal_creation_message(hwnd,WM_CONTEXTMENU,0x112233445566,0,0).is_err());
  assert!(marshal_creation_message(hwnd,WM_CONTEXTMENU,hwnd as usize,0x100000000,0).is_err());
 }
}
struct Window {
    hwnd: HWND,
    module: *mut std::ffi::c_void,
    class: CString,
}
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: window/class belong to this probe/thread and remain live until here.
        unsafe {
            DestroyWindow(self.hwnd);
            UnregisterClassA(self.class.as_ptr().cast(), self.module);
        }
    }
}
struct Installed;
impl Drop for Installed {
    fn drop(&mut self) {
        CURRENT.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Calls a registered compiled guest WndProc through SendMessageA. Only scalar
/// messages listed above are permitted; pointer-bearing messages fail explicitly.
pub fn probe_window_procedure(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    messages: &[(u32, u32, u32)],
) -> Result<(Machine, Vec<CallbackObservation>)> {
    let (shared, observations) = probe_window_procedure_shared(
        rbo_runtime::shared::SharedMachine::new(machine),
        dispatch,
        target,
        messages,
    )?;
    Ok((shared.try_into_inner()?, observations))
}
/// Own native callback probe with the same VM owner used by worker Process.
/// The caller must join/close its workers before extracting the final Machine.
pub fn probe_window_procedure_shared(
    machine: rbo_runtime::shared::SharedMachine,
    dispatch: Dispatch,
    target: u32,
    messages: &[(u32, u32, u32)],
) -> Result<(rbo_runtime::shared::SharedMachine, Vec<CallbackObservation>)> {
    if messages.iter().any(|(msg, _, _)| !scalar_message(*msg)) {
        return Err("Probe message needs additional marshalling".into());
    }
    if CURRENT.with(|slot| slot.borrow().is_some()) {
        return Err("A native callback probe is already installed".into());
    }
    let session = Rc::new(Session {
        next_call: Cell::new(1),
        active_calls: RefCell::new(vec![]),
        queued: RefCell::new(BTreeMap::new()),
        replies: RefCell::new(vec![]),
        machine,
        host: RefCell::new(NativeHost::new(None)?),
        dispatch,
        target,
        active: Cell::new(false),
        frames: RefCell::new(vec![]),
        failure: RefCell::new(None),
        application: false,
        deadline: None,
        manual_menu: false,
        manual_closed: Cell::new(false),
        focused:Cell::new(true),
        windowed_placement: Cell::new(None),
        objects: RefCell::new(NativeObjects::default()),
        callback_messages: RefCell::new(vec![]),
        records: RefCell::new(vec![]),
    });
    CURRENT.with(|slot| *slot.borrow_mut() = Some(session.clone()));
    let installed = Installed;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let class = CString::new(format!(
        "RBO_AOT_WndProc_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
    .map_err(|e| e.to_string())?;
    // SAFETY: NULL requests current native executable's module.
    let module = unsafe { GetModuleHandleA(ptr::null()) };
    if module.is_null() {
        return Err("Native module missing".into());
    }
    let wc = WNDCLASSA {
        lpfnWndProc: Some(procedure),
        hInstance: module,
        lpszClassName: class.as_ptr().cast(),
        ..Default::default()
    };
    // SAFETY: all native fields are initialized; strings remain alive through unregister.
    if unsafe { RegisterClassA(&wc) } == 0 {
        return Err("Probe RegisterClassA failed".into());
    }
    // SAFETY: no guest pointers; class is registered, parent is message-only.
    let hwnd = unsafe {
        CreateWindowExA(
            0,
            class.as_ptr().cast(),
            c"RBO AOT callback probe".as_ptr().cast(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            module,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        unsafe {
            UnregisterClassA(class.as_ptr().cast(), module);
        };
        return Err("Probe CreateWindowExA failed".into());
    }
    let window = Window {
        hwnd,
        module,
        class,
    };
    let mut observations = vec![];
    for &(message, w, l) in messages {
        let before = {
            let m = session.machine.borrow();
            (m.regs, m.pc, m.flags, m.fs_base)
        };
        session.active.set(true);
        // SAFETY: own live window; scalar arguments validated above. Guest state is unborrowed.
        let result = unsafe { SendMessageA(window.hwnd, message, w as usize, l as i32 as isize) };
        session.active.set(false);
        if let Some(error) = session.failure.borrow_mut().take() {
            return Err(error);
        }
        let after = {
            let m = session.machine.borrow();
            (m.regs, m.pc, m.flags, m.fs_base)
        };
        if before != after {
            return Err("Native callback changed interrupted CPU state".into());
        }
        observations.push(CallbackObservation {
            message,
            value: result as i32 as u32,
            interrupted_state_restored: true,
        });
    }
    drop(window);
    drop(installed);
    let session =
        Rc::try_unwrap(session).map_err(|_| "Native callback session still referenced")?;
    Ok((session.machine, observations))
}

/// During this cut, pointer-bearing creation messages are forwarded unchanged to
/// native DefWindowProc. Their guest values are opaque, *unmapped* references:
/// any translated handler trying to dereference one fails, never reads host data.
/// This is not general-purpose structure marshalling or support for game handlers.
fn marshal_creation_message(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    depth: u32,
) -> Result<(u32, u32)> {
    // Bit-exact NULL parameters need no schema-specific pointer translation.
    // This only marshals the packet: unsupported source handlers still fail.
    // DefWindowProc continues to receive the original native callback frame.
    if w == 0 && l == 0 {
        return Ok((0, 0));
    }
    // HWND plus packed screen coordinates (or -1 for keyboard invocation).
    // NativeFrame retains the native packet for the DefWindowProc path.
    if msg==WM_CONTEXTMENU {
        let window=if w==hwnd as usize{0x10004}else if w==0{0}else{return Err("Context menu for unknown HWND".into());};
        let coordinates=if l<0{i32::try_from(l).map_err(|_|"Context menu coordinates exceed signed32")?as u32}
            else{u32::try_from(l).map_err(|_|"Context menu coordinates exceed32bits")?};
        return Ok((window,coordinates));
    }
    // WM_PARENTNOTIFY mouse events from the movie child: packed coordinates,
    // not HWNDs. The unused high word remains scalar; create/destroy notices
    // still require their own native-handle schema and are not accepted here.
    if msg==0x210 && matches!(w&0xffff,0x201|0x204|0x207) {
        let command=u32::try_from(w).map_err(|_|"Parent mouse command exceeds guest32")?;
        let point=if l<0 {i32::try_from(l).map_err(|_|"Parent mouse coordinates exceed guest32")? as u32}
            else {u32::try_from(l).map_err(|_|"Parent mouse coordinates exceed guest32")?};
        return Ok((command,point));
    }
    // WM_MOUSEACTIVATE: HWND parent stays native; lParam is hit-test/mouse-ID,
    // not a pointer or HWND even if its numeric bits happen to match one.
    if msg == WM_MOUSEACTIVATE {
        let parent=if w==hwnd as usize {0x10004} else if w==0 {0} else {0x75000000+depth*0x1000};
        let bits=if l<0 {i32::try_from(l).map_err(|_|"Mouse activation payload exceeds guest32")? as u32}
            else {u32::try_from(l).map_err(|_|"Mouse activation payload exceeds guest32")?};
        return Ok((parent,bits));
    }
    // Reviewed source window/app handlers forward these RECT payloads unchanged.
    // NativeFrame retains the real writable RECT for DefWindowProc; no native
    // pointer becomes guest memory. This does not implement guest RECT editing.
    if msg == WM_MOVING {
        // Microsoft defines wParam as unused, not as required zero. Retain
        // DWORD values or an opaque identity for wider native payloads; the
        // exact native arguments still reach DefWindowProc via NativeFrame.
        let unused=u32::try_from(w).unwrap_or(0x75000000+depth*0x1000);
        return Ok((unused,if l==0{0}else{0x73000000+depth*0x1000}));
    }
    if msg == WM_SIZING {
        if l == 0 || !(1..=8).contains(&w) {
            return Err(format!("Invalid sizing rectangle notification: msg={msg:04x}, w={w:016x}, l={l:016x}"));
        }
        return Ok((w as u32,0x73000000+depth*0x1000));
    }
    // Capture transitions may accompany native moving loops. The next capture
    // HWND stays host-side, including for windows not owned by the game.
    if msg == WM_CAPTURECHANGED && w == 0 {
        return Ok((0, if l == 0 { 0 } else if l == hwnd as isize { 0x10004 }
            else { 0x75000004 + depth * 0x1000 }));
    }
    // CB_GETCOMBOBOXINFO0x164 / WM_GETTITLEBARINFOEX0x33f: accessibility queries
    // carrying native COMBOBOXINFO/TITLEBARINFOEX output storage. Source default
    // does not inspect it. NativeFrame retains the real pointer; guest gets an
    // unmapped identity. This does not implement a guest combo-box control.
    if matches!(msg, 0x164 | 0x33f) && w == 0 && l != 0 {
        return Ok((0, 0x75000004 + depth * 0x1000));
    }
    // WM_SETTEXT for host caption changes. The source default branch
    // forwards it unchanged; NativeFrame retains the real native string.
    // Guest handlers receive an unmapped identity, never a host text pointer.
    if msg == 0x0c && w == 0 && l != 0 {
        return Ok((0, 0x75000004 + depth * 0x1000));
    }
    // WM_GETTEXT: capacity is scalar, output buffer stays exclusively native.
    // Reviewed source handlers forward this query unchanged to DefWindowProc.
    if msg == 0x0d && l != 0 {
        let capacity = u32::try_from(w).map_err(|_| "WM_GETTEXT capacity exceeds guest32")?;
        return Ok((capacity, 0x75000004 + depth * 0x1000));
    }
    // Accessibility inspection can send this registered Windows hook packet.
    // Its payload schema is not interpreted. In the selected source WndProc,
    // registered IDs take the default path; retain native arguments exclusively
    // in NativeFrame and expose only an unmapped identity for the non-NULL load.
    if (0xc000..=0xffff).contains(&msg) {
        static UIA_HOOK: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let hook = *UIA_HOOK.get_or_init(|| {
            let name: Vec<u16> = "UiaServerConnection_HookMessage\0".encode_utf16().collect();
            unsafe { RegisterWindowMessageW(name.as_ptr()) }
        });
        if hook != 0 && msg == hook {
            return Ok((
                if w == 0 { 0 } else { 0x75000000 + depth * 0x1000 },
                if l == 0 { 0 } else { 0x75000004 + depth * 0x1000 },
            ));
        }
    }
    // DirectInput's observed registered message is forwarded only. Its ID is
    // session-specific; never whitelist the observed numeric value 0xc170.
    // Payload semantics are not exposed: an unmapped identity reaches the
    // translated default branch, while DefWindowProc receives the raw frame.
    // Both observed payload tags (1 at setup, 2 on the next message pump)
    // remain opaque; neither is exposed as a pointer or interpreted as input.
    if (0xc000..=0xffff).contains(&msg) && matches!(w, 1 | 2) && l == 0 {
        static NOTIFICATION: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let notification = *NOTIFICATION.get_or_init(|| {
            let name: Vec<u16> = "DIRECTINPUT_NOTIFICATION_MSGSTRING\0"
                .encode_utf16()
                .collect();
            // SAFETY: owned NUL-terminated UTF-16; no guest pointer or callback.
            unsafe { RegisterWindowMessageW(name.as_ptr()) }
        });
        if notification != 0 && msg == notification {
            return Ok((0x75000000 + depth * 0x1000, 0));
        }
    }
    // Keyboard/character and reviewed nonclient mouse packets carry scalar
    // bit fields, never HWNDs. A coordinate bit pattern equal to HWND stays scalar.
    let nonclient_scalar = (msg == 0x84 && w == 0) || matches!(msg, 0xa0..=0xa9 | 0xab..=0xad);
    // Posted commands pass through PeekMessage before the window procedure.
    let move_size_command = msg == WM_SYSCOMMAND
        && matches!(w & 0xfff0, v if v == SC_MOVE as usize || v == SC_SIZE as usize || v == SC_MAXIMIZE as usize);
    if (0x100..=0x107).contains(&msg) || matches!(msg, WM_MOVE | WM_SIZE) || nonclient_scalar || move_size_command
        || native_show_command(msg, w) || (msg == WM_SYSCOMMAND && w & !15 == SC_CLOSE as usize)
        || matches!(msg, WM_RBUTTONDBLCLK | WM_CLOSE) {
        let key = u32::try_from(w).map_err(|_| "Scalar message WPARAM exceeds guest32")?;
        let bits = if l < 0 {
            i32::try_from(l).map_err(|_| "Scalar message LPARAM exceeds signed guest32")? as u32
        } else {
            u32::try_from(l).map_err(|_| "Scalar message LPARAM exceeds guest32")?
        };
        return Ok((key, bits));
    }
    // Style notifications only forward the original native STYLESTRUCT to
    // DefWindowProc. Source may not dereference the opaque guest placeholder.
    if (msg == 0x7c || msg == 0x7d) && w as isize == -16 && l != 0 {
        return Ok(((-16i32) as u32, 0x73000000 + depth * 0x1000));
    }
    // WM_NCUAHDRAWCAPTION observed after WM_SETICON on modern Windows.
    // Parameter schema is undocumented: preserve raw frame for DefWindowProc,
    // expose only unmapped opaque identities to the source handlers in this cut.
    // WM_SYNCPAINT observed during native initialization: reserved payload is
    // forwarded via the native frame; guest gets only unmapped opaque identities.
    if msg == 0xae || msg == 0x88 {
        return Ok((
            if w == 0 {
                0
            } else {
                0x75000000 + depth * 0x1000
            },
            if l == 0 {
                0
            } else {
                0x75000004 + depth * 0x1000
            },
        ));
    }
    let gw = if msg == 0x85 && w != 1 && w != 0 {
        0x10006
    }
    // Borrowed HRGN, forwarded only.
    else if msg == 0x14 {
        if w == 0 {
            0
        } else {
            0x10005
        }
    }
    // Borrowed HDC, native value stays in NativeFrame.
    else if matches!(msg, 0x20) {
        if w == hwnd as usize {
            0x10004
        } else if w == 0 {
            0
        } else {
            return Err("Unknown message HWND".into());
        }
    } else {
        u32::try_from(w).map_err(|_| format!("Message {msg:04x} WPARAM needs marshalling"))?
    };
    let gl = match msg {
        // Registered Windows messages with both parameters NULL carry no pointer
        // payload to marshal. Unknown nonzero payloads remain unsupported.
        0xc000..=0xffff if w == 0 && l == 0 => 0,
        // WM_DWMNCRENDERINGCHANGED: BOOL in wParam, lParam unused (modern DWM).
        0x31f if w <= 1 && l == 0 => 0,
        // WM_DEVICECHANGE / DBT_DEVNODES_CHANGED: no pointer payload.
        0x219 if w == 7 && l == 0 => 0,
        // WM_CANCELMODE carries no parameters (e.g. focus/menu cancellation).
        0x1f if w == 0 && l == 0 => 0,
        // IMN_CLOSESTATUSWINDOW/IMN_OPENSTATUSWINDOW: lParam unused. The
        // completion of movie playback can restore focus and close IME status.
        // Retain the command; NativeFrame forwards original parameters unchanged.
        // Other IME commands still require their own message-specific schema.
        0x282 if matches!(w, 1 | 2) && l == 0 => 0,
        0x1 | 0x24 | 0x46 | 0x47 | 0x81 | 0x83 => {
            if l == 0 {
                0
            } else {
                0x73000000 + depth * 0x1000
            }
        }
        // Scalar lifecycle, focus, position/size and icon-query messages observed
        // at window creation; this list deliberately rejects all other schemas.
        0x0 | 0x3 | 0x5 | 0x6 | 0x7 | 0x8 | 0xa | 0xf | 0x14 | 0x18 | 0x1c | 0x20 | 0x7f | 0x85
        | 0x86 | 0x3d | 0x100 | 0x101 | 0x104 | 0x105 | 0x200 | 0x201 | 0x202 | 0x204 | 0x205
        | 0x281 | 0x8001 => {
            if l == hwnd as isize {
                0x10004
            } else if l < 0 {
                i32::try_from(l)
                    .map_err(|_| format!("Message {msg:04x} LPARAM needs marshalling"))?
                    as u32
            } else {
                u32::try_from(l)
                    .map_err(|_| format!("Message {msg:04x} LPARAM needs marshalling"))?
            }
        }
        _ => {
            return Err(format!(
                "Unmarshalled creation message {msg:04x}, w={w:016x}, l={l:016x}"
            ))
        }
    };
    Ok((gw, gl))
}

pub use stream_constructor_probe::CompositionObservation;
struct CompositionOptions<'a> {
    root: &'a std::path::Path,
    fault: Option<&'a str>,
}
pub struct ApplicationWindowResult {
    pub composition: Option<CompositionObservation>,
    pub host_replies: Vec<HostReplyRecord>,
    pub machine: Machine,
    pub callback_messages: Vec<u32>,
    pub callback_trace: Vec<CallbackRecord>,
    pub icon_exchange: Option<[u32; 5]>,
    pub input_cleanup_counts: Vec<u32>,
    pub sound_cleanup_counts: Vec<u32>,
    pub input_callbacks: Vec<InputCallbackRecord>,
    pub graphics_callbacks: Vec<InputCallbackRecord>,
    pub graphics_device_callbacks: Vec<GraphicsDeviceCallbackRecord>,
    pub native_d3d_query: Option<u32>,
    pub modern_d3d_adapter: bool,
    pub graphics_native_devices: Vec<(u32, bool, u32, Option<[u32; 8]>)>,
    pub graphics_native_depths: Vec<(u32, Option<[u32; 8]>)>,
    pub graphics_surface_readbacks: u32,
    pub graphics_uv_observations: Vec<([u32; 4], [u32; 8])>,
    pub graphics_frame: Option<(u32, u32, Vec<u8>)>,
    pub graphics_uploaded_readbacks: Vec<(u32, u32, String, bool)>,
    pub graphics_native_textures: Vec<(u32, u32, [u32; 8])>,
    pub graphics_probe_fault: Option<(String, u32)>,
    pub graphics_cleanup_counts: Vec<(&'static str, u32)>,
}
/// Execute only the selected translated prefix through CreateWindowExA. On exit,
/// destroy test window/class host-side; do not claim a playable game or main loop.
pub fn run_application_window(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
) -> Result<ApplicationWindowResult> {
    run_application_with_data(machine, dispatch, target, stop, None)
}

pub fn run_application_with_data(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: Option<&std::path::Path>,
) -> Result<ApplicationWindowResult> {
    run_application_with_icons(machine, dispatch, target, stop, source_data, vec![])
}

pub fn run_application_with_icons(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: Option<&std::path::Path>,
    icons: Vec<rbo_runtime::resources::SourceIcon>,
) -> Result<ApplicationWindowResult> {
    run_application_core(
        machine,
        dispatch,
        target,
        stop,
        source_data,
        icons,
        false,
        None,
        None,
    )
}
pub fn run_application_with_icon_probe(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: Option<&std::path::Path>,
    icons: Vec<rbo_runtime::resources::SourceIcon>,
) -> Result<ApplicationWindowResult> {
    run_application_core(
        machine,
        dispatch,
        target,
        stop,
        source_data,
        icons,
        true,
        None,
        None,
    )
}
pub fn run_application_with_configuration(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: Option<&std::path::Path>,
    icons: Vec<rbo_runtime::resources::SourceIcon>,
    config: &std::path::Path,
    probe_icon: bool,
) -> Result<ApplicationWindowResult> {
    run_application_core(
        machine,
        dispatch,
        target,
        stop,
        source_data,
        icons,
        probe_icon,
        Some(config),
        None,
    )
}
pub fn run_application_with_composition(
    machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: &std::path::Path,
    icons: Vec<rbo_runtime::resources::SourceIcon>,
    config: &std::path::Path,
    fixture: &std::path::Path,
    fault: Option<&str>,
) -> Result<ApplicationWindowResult> {
    run_application_core(
        machine,
        dispatch,
        target,
        stop,
        Some(source_data),
        icons,
        false,
        Some(config),
        Some(CompositionOptions {
            root: fixture,
            fault,
        }),
    )
}
fn application_deadline(machine:&mut Machine,stop:u32)->Option<std::time::Instant> {
    if stop==0xfffffff0 {
        // Interactive sessions end by user action or an actual execution error,
        // never by elapsed time or cumulative instruction count.
        machine.budget=u64::MAX;
        None
    } else {
        (stop==0x439683).then(||std::time::Instant::now()+std::time::Duration::from_secs(180))
    }
}
#[cfg(test)]
mod session_limit_tests {
    use super::*;
    #[test]
    fn manual_session_has_no_time_or_step_deadline_diagnostics_stay_bounded() {
        let mut m=Machine::from_image(rbo_runtime::Memory::default(),vec![],b"",false).unwrap();
        m.budget=123;assert!(application_deadline(&mut m,0x439683).is_some());assert_eq!(m.budget,123);
        assert!(application_deadline(&mut m,0xfffffff0).is_none());assert_eq!(m.budget,u64::MAX);
        m.steps=4000000000;m.tick(0x401000).unwrap();assert_eq!(m.steps,4000000001);
    }
}
fn run_application_core(
    mut machine: Machine,
    dispatch: Dispatch,
    target: u32,
    stop: u32,
    source_data: Option<&std::path::Path>,
    icons: Vec<rbo_runtime::resources::SourceIcon>,
    probe_icon: bool,
    config: Option<&std::path::Path>,
    composition_options: Option<CompositionOptions<'_>>,
) -> Result<ApplicationWindowResult> {
    if CURRENT.with(|slot| slot.borrow().is_some()) {
        return Err("Native session already installed".into());
    }
    let deadline=application_deadline(&mut machine,stop);
    if stop == 0xfffffff0 {
        rbo_diagnostics::line(format_args!("RBO_MEMORY policy private_commit_limit=system graphics_image_limit=device guest_address_bits=32"));
    }
    let _pixel_coordinates=if stop==0xfffffff0{crate::display_mode::pixel_coordinates()}else{None};
    let mut host = NativeHost::with_icons(source_data, icons)?;
    if let Some(config) = config {
        host.enable_local_configuration(
            config,
            source_data.ok_or("Local configuration requires explicit source root")?,
        )?;
    }
    machine.visual.wide=host.native_widescreen();
    let session = Rc::new(Session {
        next_call: Cell::new(1),
        active_calls: RefCell::new(vec![]),
        queued: RefCell::new(BTreeMap::new()),
        replies: RefCell::new(vec![]),
        machine: rbo_runtime::shared::SharedMachine::new(machine),
        host: RefCell::new(host),
        dispatch,
        target,
        active: Cell::new(true),
        frames: RefCell::new(vec![]),
        failure: RefCell::new(None),
        application: true,
        deadline,
        manual_menu: stop == 0xfffffff0,
        manual_closed: Cell::new(false),
        focused:Cell::new(true),
        windowed_placement: Cell::new(None),
        objects: RefCell::new(NativeObjects::default()),
        callback_messages: RefCell::new(vec![]),
        records: RefCell::new(vec![]),
    });
    CURRENT.with(|slot| *slot.borrow_mut() = Some(session.clone()));
    let installed = Installed;
    session.objects.borrow_mut().graphics.probe_fault = graphics_fault::take();
    let mut composition = None;
    let diagnostics = session.manual_menu.then(rbo_diagnostics::SessionLog::start);
    if session.manual_menu {
        let slots = session.machine.borrow().enemy_slot_count;
        eprintln!("RBO_PORING_CONFIG enabled={} slots={slots}", slots == Machine::DEBUG_ENEMY_SLOTS);
    }
    if session.manual_menu {session.machine.borrow_mut().enable_live_diagnostics();session.objects.borrow_mut().metrics.enable();eprintln!("RBO_DIAGNOSTIC live_trace=64_metadata_records full_reply_copies=disabled");}
    let result = drive(&session, stop).and_then(|()| {
        preview_startup(&session, stop)?;
        if let Some(options) = composition_options {
            composition = Some(stream_constructor_probe::probe_composition(
                &session,
                options.root,
                options.fault,
            )?);
        }
        if !probe_icon {
            return Ok(None);
        }
        let hwnd = *session
            .objects
            .borrow()
            .windows
            .first()
            .ok_or("Icon probe needs own window")?;
        let snapshot = || {
            let m = session.machine.borrow();
            (
                m.regs,
                m.pc,
                m.flags,
                m.fs_base,
                m.fpu.control,
                m.fpu.status,
                m.fpu.len(),
                m.fpu.top_bits().ok(),
            )
        };
        let before = snapshot();
        // Host-only diagnostics, outside the original prefix; all four sends
        // reenter the real translated WndProc and restore interrupted CPU.
        let icon = unsafe { SendMessageA(hwnd, 0x7f, 1, 0) };
        if icon == 0 {
            return Err("Icon readback unexpectedly NULL".into());
        }
        let removed = unsafe { SendMessageA(hwnd, 0x80, 1, 0) };
        let restored = unsafe { SendMessageA(hwnd, 0x80, 1, icon) };
        let after = unsafe { SendMessageA(hwnd, 0x7f, 1, 0) };
        if snapshot() != before || removed != icon || restored != 0 || after != icon {
            return Err("Native icon exchange/CPU state mismatch".into());
        }
        let mut host = session.host.borrow_mut();
        Ok(Some([
            host.icon_token(icon as usize)?,
            host.icon_token(removed as usize)?,
            host.icon_token(restored as usize)?,
            host.icon_token(after as usize)?,
            1,
        ]))
    });
    session.active.set(false);
    session.machine.borrow_mut().finish_gameplay_timer("session_end");
    session.objects.borrow_mut().metrics.finish();
    drop(diagnostics);
    let error = session.failure.borrow_mut().take();
    // Preserve the source failure before native resource teardown can fail.
    if let Some(message)=error.as_ref().or_else(||result.as_ref().err()) {
        log_fault_context(&session.machine.borrow());
        eprintln!("AOT execution stopped before native cleanup: {message}");
    }
    // Cleanup is deliberately host-only for this bounded test; game teardown has
    // not been reached. Prevent callbacks into a half-finished initialization.
    let input_callbacks = std::mem::take(&mut session.objects.borrow_mut().input.records);
    let graphics_callbacks = std::mem::take(&mut session.objects.borrow_mut().graphics.records);
    let graphics_device_callbacks =
        std::mem::take(&mut session.objects.borrow_mut().graphics.device_records);
    let surface_readbacks = session.objects.borrow().graphics.readback_count;
    let uv_observations =
        std::mem::take(&mut session.objects.borrow_mut().graphics.uv_observations);
    let graphics_frame = if [0x43971b,0x439683].contains(&stop) {
        Ok(session.objects.borrow_mut().graphics.presented_frame.take())
    } else if [0x46b0ea, 0x46b103].contains(&stop) {
        ddraw_session::capture_target(&session)
    } else {
        Ok(None)
    };
    let uploaded_readbacks = if [0x46b034, 0x46b07b, 0x46ab19, 0x46b0ea, 0x46b103].contains(&stop) {
        ddraw_session::uploaded_readbacks(&session)
    } else {
        Ok(vec![])
    };
    let native_d3d_query = session.objects.borrow().graphics.native_d3d_query;
    let modern_d3d_adapter = session.objects.borrow().graphics.modern_adapter_used();
    let graphics_native_devices = session.objects.borrow().graphics.device_summaries();
    let graphics_native_depths = session.objects.borrow().graphics.depth_summaries();
    let graphics_native_textures =
        std::mem::take(&mut session.objects.borrow_mut().graphics.texture_creations);
    let worker_shutdown = session.objects.borrow_mut().threads.shutdown();
    let sound_cleanup_counts = session.objects.borrow_mut().sound.cleanup();
    let input_cleanup_counts = session.objects.borrow_mut().input.cleanup();
    let graphics_probe_fault = session
        .objects
        .borrow_mut()
        .graphics
        .probe_fault
        .take()
        .map(|f| (f.name, f.injected));
    let graphics_cleanup_counts = session.objects.borrow_mut().graphics.cleanup();
    drop(std::mem::take(&mut *session.objects.borrow_mut()));
    drop(installed);
    if let Some(error) = error {
        return Err(error);
    }
    let icon_exchange = result?;
    worker_shutdown?;
    session.host.borrow().flush_local_state()?;
    let session = Rc::try_unwrap(session).map_err(|_| "Native session still referenced")?;
    Ok(ApplicationWindowResult {
        composition,
        icon_exchange,
        input_cleanup_counts,
        sound_cleanup_counts,
        input_callbacks,
        graphics_callbacks,
        graphics_device_callbacks,
        native_d3d_query,
        modern_d3d_adapter,
        graphics_native_devices,
        graphics_native_depths,
        graphics_surface_readbacks: surface_readbacks,
        graphics_uv_observations: uv_observations,
        graphics_frame: graphics_frame?,
        graphics_uploaded_readbacks: uploaded_readbacks?,
        graphics_native_textures,
        graphics_probe_fault,
        graphics_cleanup_counts,
        host_replies: session.replies.into_inner(),
        machine: session.machine.try_into_inner()?,
        callback_messages: session.callback_messages.into_inner(),
        callback_trace: session.records.into_inner(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extended_com_pool_reserves_and_recycles_without_windows_or_native_resources() {
        let session=ddraw_session::tests::session();
        let mut identities=Vec::new();
        for i in 0..rbo_runtime::com32::OBJECT_SLOTS {
            let object=reserve_com_object(&session).unwrap();
            assert_eq!(object,rbo_runtime::com32::object_slot(i).unwrap());
            session.machine.borrow_mut().memory.write32(object,rbo_runtime::com32::SURFACE_VTABLE).unwrap();
            identities.push(object);
        }
        assert!(reserve_com_object(&session).is_err());
        assert!(recycle_com_object(&session,rbo_runtime::com32::VTABLE).is_err());
        let object=identities[100];let clear=recycle_com_object(&session,object).unwrap();
        session.machine.borrow_mut().memory.write(clear.address,&clear.bytes).unwrap();
        assert_eq!(session.machine.borrow().memory.read32(object).unwrap(),0);
        assert!(recycle_com_object(&session,object).is_err());
        assert_eq!(reserve_com_object(&session).unwrap(),object);
        assert_eq!(session.objects.borrow().next_com,rbo_runtime::com32::OBJECT_SLOTS);
        assert!(reserve_com_object(&session).is_err());
        assert_eq!(session.objects.borrow().graphics.identity_counts(),(0,0));
        assert!(session.objects.borrow().windows.is_empty());
    }
    #[test]
    fn com_preserves_s_ok_s_false_and_balanced_stdcall_on_fresh_thread() {
        std::thread::spawn(|| {
            const INITIALIZE: u32 = 0x20000000;
            const UNINITIALIZE: u32 = 0x20000010;
            fn blocks(m: &mut Machine) -> Result<Flow> {
                m.tick(m.pc)?;
                match m.pc {
                    0x401100 => {
                        m.memory
                            .write32(rbo_runtime::machine::STACK_BASE, m.regs[0])?;
                        m.push32(0)?;
                        Ok(Flow::Call {
                            target: INITIALIZE,
                            return_to: 0x401110,
                        })
                    }
                    0x401110 => {
                        m.memory
                            .write32(rbo_runtime::machine::STACK_BASE + 4, m.regs[0])?;
                        Ok(Flow::Call {
                            target: UNINITIALIZE,
                            return_to: 0x401120,
                        })
                    }
                    0x401120 => Ok(Flow::Call {
                        target: UNINITIALIZE,
                        return_to: CALLBACK_RETURN,
                    }),
                    _ => Err("Unknown synthetic COM block".into()),
                }
            }
            let imports = [
                (INITIALIZE, "CoInitialize"),
                (UNINITIALIZE, "CoUninitialize"),
            ]
            .into_iter()
            .map(|(stub, name)| rbo_runtime::image::Import {
                stub,
                slot: 0,
                library: "ole32.dll".into(),
                name: Some(name.into()),
                ordinal: None,
            })
            .collect();
            let mut m =
                Machine::from_image(rbo_runtime::Memory::default(), imports, b"", false).unwrap();
            m.pc = INITIALIZE;
            m.memory
                .write32(rbo_runtime::machine::INITIAL_SP, 0x401100)
                .unwrap();
            m.memory
                .write32(rbo_runtime::machine::INITIAL_SP + 4, 0)
                .unwrap();
            let result = run_application_window(m, blocks, 0x401000, CALLBACK_RETURN).unwrap();
            assert_eq!(
                result
                    .machine
                    .memory
                    .read32(rbo_runtime::machine::STACK_BASE)
                    .unwrap(),
                0
            );
            assert_eq!(
                result
                    .machine
                    .memory
                    .read32(rbo_runtime::machine::STACK_BASE + 4)
                    .unwrap(),
                1
            );
            assert_eq!(result.machine.regs[4], rbo_runtime::machine::INITIAL_SP + 8);
        })
        .join()
        .unwrap();
    }
    #[test]
    fn lresult_preserves_signed_and_unsigned_guest32_patterns() {
        assert_eq!(guest_lresult(-1).unwrap(), u32::MAX);
        assert_eq!(guest_lresult(0x80000000).unwrap(), 0x80000000);
        assert_eq!(guest_lresult(0xffffffff).unwrap(), u32::MAX);
        assert!(guest_lresult(0x100000000).is_err());
    }
    #[test]
    fn bounded_session_restores_its_own_cursor_counter_changes() {
        // SAFETY: each observation increments then immediately decrements; net zero.
        let before = unsafe {
            let value = ShowCursor(1);
            ShowCursor(0);
            value
        };
        let import = rbo_runtime::image::Import {
            stub: 0x20000000,
            slot: 0,
            library: "USER32.dll".into(),
            name: Some("ShowCursor".into()),
            ordinal: None,
        };
        let mut machine =
            Machine::from_image(rbo_runtime::Memory::default(), vec![import], b"", false).unwrap();
        machine.pc = 0x20000000;
        machine
            .memory
            .write32(rbo_runtime::machine::INITIAL_SP, CALLBACK_RETURN)
            .unwrap();
        machine
            .memory
            .write32(rbo_runtime::machine::INITIAL_SP + 4, 1)
            .unwrap();
        run_application_window(machine, synthetic, 0x401000, CALLBACK_RETURN).unwrap();
        // SAFETY: same net-zero observation on the same thread.
        let after = unsafe {
            let value = ShowCursor(1);
            ShowCursor(0);
            value
        };
        assert_eq!(before, after);
    }
    fn synthetic(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        if m.pc != 0x401000 {
            return Err("Untranslated synthetic callback target".into());
        }
        let sp = m.regs[4];
        assert_eq!(m.memory.read32(sp + 4)?, 0x10004);
        let w = m.memory.read32(sp + 12)?;
        let l = m.memory.read32(sp + 16)?;
        m.regs[0] = w.wrapping_add(l);
        m.memory
            .write32(rbo_runtime::machine::STACK_BASE, m.regs[0])?;
        Ok(Flow::Return(16))
    }
    #[test]
    fn native_callback_uses_guest_handle_and_preserves_signed_result_and_frame() {
        let machine =
            Machine::from_image(rbo_runtime::Memory::default(), vec![], b"", false).unwrap();
        let (machine, observed) = probe_window_procedure(
            machine,
            synthetic,
            0x401000,
            &[(0x8001, 0xfffffffd, 0xfffffffe)],
        )
        .unwrap();
        assert_eq!(observed[0].value, 0xfffffffb);
        assert!(observed[0].interrupted_state_restored);
        assert_eq!(
            machine
                .memory
                .read32(rbo_runtime::machine::STACK_BASE)
                .unwrap(),
            0xfffffffb
        );
    }
    #[test]
    fn panicking_window_callback_restores_shared_cpu_without_poisoning_lock() {
        fn panics(m: &mut Machine) -> Result<Flow> {
            m.flags = 0xad7;
            m.fpu.control = 0xf7f;
            m.regs[0] = 0;
            panic!("Own callback panic fixture")
        }
        let shared = rbo_runtime::shared::SharedMachine::new(
            Machine::from_image(rbo_runtime::Memory::default(), vec![], b"", false).unwrap(),
        );
        let snapshot = || {
            let m = shared.borrow();
            (
                m.regs,
                m.pc,
                m.flags,
                m.fs_base,
                m.fpu.control,
                m.fpu.status,
            )
        };
        let before = snapshot();
        let error =
            probe_window_procedure_shared(shared.clone(), panics, 0x401000, &[(0x8001, 0, 0)])
                .err()
                .unwrap();
        assert!(error.contains("Panic in AOT drive"));
        assert_eq!(snapshot(), before);
    }
    #[test]
    fn native_callback_failure_is_reported_and_session_can_be_used_again() {
        let machine =
            Machine::from_image(rbo_runtime::Memory::default(), vec![], b"", false).unwrap();
        assert!(
            probe_window_procedure(machine, synthetic, 0xdead0000, &[(0x8001, 0, 0)])
                .err()
                .unwrap()
                .contains("Untranslated")
        );
        let machine =
            Machine::from_image(rbo_runtime::Memory::default(), vec![], b"", false).unwrap();
        assert!(probe_window_procedure(machine, synthetic, 0x401000, &[(0x8001, 0, 0)]).is_ok());
    }
    #[test]
    fn ansi_keyboard_messages_preserve_scalar_bits_without_pointer_translation() {
        let hwnd = 0x180001usize as HWND;
        for message in 0x100..=0x107 {
            assert!(scalar_message(message));
            assert_eq!(
                marshal_creation_message(hwnd, message, 0x6f, 0x180001, 0).unwrap(),
                (0x6f, 0x180001)
            );
            assert_eq!(
                marshal_creation_message(hwnd, message, 0x6f, -1072168959, 0).unwrap(),
                (0x6f, (-1072168959i32) as u32)
            );
            assert!(marshal_creation_message(hwnd, message, 0x100000000, 0, 0).is_err());
            assert!(marshal_creation_message(hwnd, message, 0x6f, 0x100000000, 0).is_err());
        }
    }
    #[test]
    fn mouse_activation_keeps_native_parent_opaque_and_hit_test_scalar() {
        let hwnd=0xc088cusize as HWND;
        assert_eq!(marshal_creation_message(hwnd,WM_MOUSEACTIVATE,hwnd as usize,0x2010002,0).unwrap(),(0x10004,0x2010002));
        assert_eq!(marshal_creation_message(hwnd,WM_MOUSEACTIVATE,hwnd as usize,hwnd as isize,0).unwrap(),(0x10004,hwnd as u32));
        assert_eq!(marshal_creation_message(hwnd,WM_MOUSEACTIVATE,0x123456789abc,0x2010002,2).unwrap(),(0x75002000,0x2010002));
        assert_eq!(marshal_creation_message(hwnd,WM_MOUSEACTIVATE,0,-1,0).unwrap(),(0,u32::MAX));
        assert!(marshal_creation_message(hwnd,WM_MOUSEACTIVATE,hwnd as usize,0x100000000,0).is_err());
    }
    #[test]
    fn move_size_messages_keep_coordinates_scalar_and_rectangles_opaque() {
        let hwnd = 0x180001usize as HWND;
        for command in [0xf012, 0xf010, 0xf000, 0xf008] {
            for coordinates in [0x12c03ce, 0x180001, -1] {
                assert_eq!(marshal_creation_message(hwnd, WM_SYSCOMMAND, command, coordinates, 0).unwrap(),
                    (command as u32, coordinates as u32));
            }
        }
        assert!(marshal_creation_message(hwnd, WM_SYSCOMMAND, 0x10000f012, 0, 0).is_err());
        assert!(marshal_creation_message(hwnd, WM_SYSCOMMAND, 0xf012, 0x100000000, 0).is_err());
        assert!(marshal_creation_message(hwnd, WM_SYSCOMMAND, 0xbeef, 1, 0).is_err());
        assert_eq!(marshal_creation_message(hwnd, WM_MOVING, 0, 0x123456789abc, 2).unwrap(), (0, 0x73002000));
        for edge in 1..=8 {
            assert_eq!(marshal_creation_message(hwnd, WM_SIZING, edge, 0x123456789abc, 1).unwrap(), (edge as u32, 0x73001000));
        }
        assert!(marshal_creation_message(hwnd, WM_SIZING, 9, 0x1234, 0).is_err());
        // WM_MOVING has an unused wParam, unlike the WM_SIZING edge enum.
        for value in [1,2,8,u32::MAX as usize] {
            assert_eq!(marshal_creation_message(hwnd,WM_MOVING,value,0x123456789abc,0).unwrap(),(value as u32,0x73000000));
        }
        assert_eq!(marshal_creation_message(hwnd,WM_MOVING,usize::MAX,0x123456789abc,1).unwrap(),(0x75001000,0x73001000));
        assert_eq!(marshal_creation_message(hwnd,WM_MOVING,2,0,0).unwrap(),(2,0));
        assert_eq!(marshal_creation_message(hwnd, WM_CAPTURECHANGED, 0, hwnd as isize, 0).unwrap(), (0, 0x10004));
        assert_eq!(marshal_creation_message(hwnd, WM_CAPTURECHANGED, 0, 0x123456789abc, 1).unwrap(), (0, 0x75001004));
        assert_eq!(marshal_creation_message(hwnd, WM_MOVE, 0, hwnd as isize, 0).unwrap(), (0, hwnd as u32));
    }
    #[test]
    fn accessibility_object_query_preserves_scalar_object_id() {
        let hwnd = 0x10004usize as HWND;
        assert_eq!(
            marshal_creation_message(hwnd, 0x3d, u32::MAX as usize, 0xfffffffcu32 as isize, 0)
                .unwrap(),
            (u32::MAX, 0xfffffffc)
        );
        assert_eq!(
            marshal_creation_message(hwnd, 0x3d, 0, -4, 0).unwrap(),
            (0, 0xfffffffc)
        );
    }
    #[test]
    fn pointer_messages_are_opaque_and_unknown_ime_commands_fail() {
        let hwnd = 0x12345678abcdefusize as HWND;
        for command in [0x201,0x204,0x207,0x12340201] {
            assert_eq!(marshal_creation_message(hwnd,0x210,command,0x316037a,0).unwrap(),(command as u32,0x316037a));
            assert_eq!(marshal_creation_message(hwnd,0x210,command,-1,0).unwrap(),(command as u32,u32::MAX));
        }
        assert_eq!(marshal_creation_message(hwnd,0x210,0x201,hwnd as u32 as isize,0).unwrap(),(0x201,hwnd as u32));
        assert!(marshal_creation_message(hwnd,0x210,1,0x1234,0).is_err());
        assert!(marshal_creation_message(hwnd,0x210,0x201,0x100000000,0).is_err());
        assert!(marshal_creation_message(hwnd,0x210,0x100000201,0,0).is_err());
        assert_eq!(
            marshal_creation_message(hwnd, 0x81, 0, 0x123456789abcd, 2).unwrap(),
            (0, 0x73002000)
        );
        assert_eq!(
            marshal_creation_message(hwnd, 0x14, 0x123456789abc, 0, 0).unwrap(),
            (0x10005, 0)
        );
        for command in [1,2] {
            assert_eq!(marshal_creation_message(hwnd,0x282,command,0,0).unwrap(),(command as u32,0));
            assert!(marshal_creation_message(hwnd,0x282,command,0x123456789abc,0).is_err());
        }
        assert!(marshal_creation_message(hwnd, 0x282, 0x99, 0, 0).is_err());
        assert!(marshal_creation_message(hwnd, 0x004a, 0, 0x1234, 0).is_err());
        assert_eq!(
            marshal_creation_message(hwnd, 0xae, usize::MAX, isize::MAX, 2).unwrap(),
            (0x75002000, 0x75002004)
        );
    }
    #[test]
    fn fps_caption_message_marshals_text_as_opaque_without_relaxing_other_packets() {
        let hwnd=0x12345678abcdefusize as HWND;
        for depth in [0,1,31] {
            let native_text=0xf586dda6d8isize;
            let (w,l)=marshal_creation_message(hwnd,0x0c,0,native_text,depth).unwrap();
            assert_eq!(w,0);assert_eq!(l,0x75000004+depth*0x1000);
            assert_ne!(l,native_text as u32);
            assert!(rbo_runtime::Memory::default().read(l,1).is_err());
        }
        assert_eq!(marshal_creation_message(hwnd,0x0c,0,0,0).unwrap(),(0,0));
        assert!(marshal_creation_message(hwnd,0x0c,1,0x1234,0).is_err());
        assert!(marshal_creation_message(hwnd,0x004a,0,0x1234,0).is_err());
    }
    #[test]
    fn live_windows_keep_unknown_registered_payloads_native() {
        let name: Vec<u16> = "RBO-Native-Registered-Message-Regression\0".encode_utf16().collect();
        let id = unsafe { RegisterWindowMessageW(name.as_ptr()) };
        let hwnd = 0x10004usize as HWND;
        assert!(marshal_creation_message(hwnd, id, 1, 0x49547da0, 0).is_err());
        assert!(live_registered_message_fallback(true, id));
        assert!(!live_registered_message_fallback(false, id));
        assert!(!live_registered_message_fallback(true, WM_COPYDATA));
    }

    #[test]
    fn accessibility_hook_is_named_forwarding_only_with_unmapped_payload() {
        let name: Vec<u16> = "UiaServerConnection_HookMessage\0".encode_utf16().collect();
        let id = unsafe { RegisterWindowMessageW(name.as_ptr()) };
        assert!((0xc000..=0xffff).contains(&id));
        let hwnd = 0x10004usize as HWND;
        assert_eq!(marshal_creation_message(hwnd, id, 0, 0xb0b1c6f5, 2).unwrap(),
            (0, 0x75002004));
        assert_eq!(marshal_creation_message(hwnd, id, 1, 0, 2).unwrap(), (0x75002000, 0));
        assert_eq!(marshal_creation_message(hwnd, id, usize::MAX, -1, 2).unwrap(),
            (0x75002000, 0x75002004));
        let other = if id == 0xffff { id - 1 } else { id + 1 };
        assert!(marshal_creation_message(hwnd, other, 0, 0xb0b1c6f5, 0).is_err());
        assert_eq!(marshal_creation_message(hwnd, 0x164, 0, 0x761af5ba60, 2).unwrap(),
            (0, 0x75002004));
        assert!(marshal_creation_message(hwnd, 0x164, 1, 0x761af5ba60, 0).is_err());
        assert_eq!(marshal_creation_message(hwnd, 0x33f, 0, 0xbc13bfb500, 2).unwrap(),
            (0, 0x75002004));
        assert!(marshal_creation_message(hwnd, 0x33f, 1, 0xbc13bfb500, 0).is_err());
        assert_eq!(marshal_creation_message(hwnd, 0x0d, 27, 0x8da38f8f20, 2).unwrap(),
            (27, 0x75002004));
        assert!(marshal_creation_message(hwnd, 0x0d, 0x100000000, 0x8da38f8f20, 0).is_err());
        for message in [0x84, 0xa0, 0xa1, 0xa9, 0xab, 0xad] {
            assert_eq!(marshal_creation_message(hwnd, message, 0, 0x10004, 0).unwrap(), (0, 0x10004));
            assert_eq!(marshal_creation_message(hwnd, message, 0, -1072168959, 0).unwrap(), (0, (-1072168959i32) as u32));
            assert!(marshal_creation_message(hwnd, message, 0, 0x100000000, 0).is_err());
        }
    }
    #[test]
    fn directinput_notification_is_named_and_opaque_not_a_numeric_whitelist() {
        let name: Vec<u16> = "DIRECTINPUT_NOTIFICATION_MSGSTRING\0"
            .encode_utf16()
            .collect();
        let id = unsafe { RegisterWindowMessageW(name.as_ptr()) };
        assert!((0xc000..=0xffff).contains(&id));
        let hwnd = 0x10004usize as HWND;
        assert_eq!(
            marshal_creation_message(hwnd, id, 1, 0, 2).unwrap(),
            (0x75002000, 0)
        );
        assert_eq!(
            marshal_creation_message(hwnd, id, 2, 0, 2).unwrap(),
            (0x75002000, 0)
        );
        assert!(marshal_creation_message(hwnd, id, 3, 0, 0).is_err());
        assert!(marshal_creation_message(hwnd, id, 1, 1, 0).is_err());
        let other = if id == 0xffff { id - 1 } else { id + 1 };
        assert!(marshal_creation_message(hwnd, other, 1, 0, 0).is_err());
    }
    #[test]
    fn device_nodes_changed_has_no_structure_payload() {
        let hwnd = 0x10004usize as HWND;
        assert_eq!(
            marshal_creation_message(hwnd, 0x219, 7, 0, 0).unwrap(),
            (7, 0)
        );
        assert!(marshal_creation_message(hwnd, 0x219, 7, 0x1234, 0).is_err());
        assert!(marshal_creation_message(hwnd, 0x219, 0x8000, 0, 0).is_err());
    }
    #[test]
    fn null_parameter_packets_are_exact_but_unknown_nonnull_packets_fail() {
        let hwnd = 0x10004usize as HWND;
        for msg in [0x1f, 0x2a2, 0x7777, 0xc123] {
            assert_eq!(
                marshal_creation_message(hwnd, msg, 0, 0, 0).unwrap(),
                (0, 0)
            );
            assert!(marshal_creation_message(hwnd, msg, 1, 0, 0).is_err());
            assert!(marshal_creation_message(hwnd, msg, 0, 1, 0).is_err());
        }
    }
}
