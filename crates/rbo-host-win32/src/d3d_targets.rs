//! Source40F290: checked legacy render target identities over real D3D9 targets.
//! Only native X8R8G8B8 offscreen surfaces with matching initial dimensions.
//! No native pointer enters guest memory. CPU readback/submission are separate.
use super::{c_void, ptr, Reply, Request, Result, Session};

unsafe fn present_native(native: usize, destination: Option<&windows_sys::Win32::Foundation::RECT>) -> i32 {
    use windows_sys::Win32::Foundation::RECT;
    let table = unsafe { *(native as *const *const *const c_void) };
    type Present = unsafe extern "system" fn(
        *mut c_void,
        *const RECT,
        *const RECT,
        *mut c_void,
        *const c_void,
    ) -> i32;
    let f: Present = unsafe { std::mem::transmute(*table.add(17)) };
    unsafe {
        f(
            native as _,
            ptr::null(),
            destination.map_or(ptr::null(), |rect| rect),
            ptr::null_mut(),
            ptr::null(),
        )
    }
}
/// Diagnostic frozen-frame refresh only. Does not execute or count a source frame.
pub(super) fn refresh_preview(session: &Session) -> Result<()> {
    let native = {
        let o = session.objects.borrow();
        let g = &o.graphics;
        let (id, surface) = g.current_target.ok_or("Preview target missing")?;
        if !g.targets.get(&surface).is_some_and(|t| t.initial) {
            return Err("Preview requires initial target".into());
        }
        g.devices.get(&id).ok_or("Preview device missing")?.pointer
    };
    let hr = unsafe { present_native(native, None) };
    if hr < 0 {
        return Err(format!("Preview Present failed: {:08x}", hr as u32));
    }
    Ok(())
}

/// Repeat only a confirmed, unchanged COPY backbuffer between online ticks.
/// The source presentation counter and readback remain tied to unique frames.
pub(super) fn repeat_confirmed_frame(session: &Session) -> Result<bool> {
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{GetClientRect, IsIconic}};
    let (native, hwnd) = {
        let objects = session.objects.borrow();
        let graphics = &objects.graphics;
        let Some((device, surface)) = graphics.current_target else { return Ok(false); };
        if !graphics.targets.get(&surface).is_some_and(|target| target.initial) { return Ok(false); }
        let (Some(device), Some(hwnd)) = (graphics.devices.get(&device), objects.windows.first()) else { return Ok(false); };
        (device.pointer, *hwnd)
    };
    let mut client = RECT::default();
    if unsafe { IsIconic(hwnd) } != 0 || unsafe { GetClientRect(hwnd, &mut client) } == 0
        || client.right <= 0 || client.bottom <= 0 { return Ok(false); }
    let fitted = fitted_client(session, client);
    let hr = unsafe { present_native(native, fitted.as_ref()) };
    if hr < 0 { return Ok(false); }
    if let Some(rect) = fitted { paint_aspect_bars(hwnd, client, rect); }
    Ok(true)
}

fn fitted_client(session: &Session, client: windows_sys::Win32::Foundation::RECT)
    -> Option<windows_sys::Win32::Foundation::RECT> {
    use windows_sys::Win32::Foundation::RECT;
    if !session.host.borrow().keep_aspect_ratio() || i64::from(client.right)*3 == i64::from(client.bottom)*4 {
        return None;
    }
    let (_, [x,y,w,h]) = rbo_render_vulkan::presentation::Presentation::default()
        .output([640,480], [client.right as u32,client.bottom as u32], Some(0));
    Some(RECT {left:x as i32,top:y as i32,right:(x+w) as i32,bottom:(y+h) as i32})
}

/// Source413EBE: full windowed primary Blt, no flags/effects/stretch.
/// Project the owned initial D3D9 target to its own HWND, not an arbitrary copy.
pub(super) fn present(
    session: &Session,
    primary: u32,
    source: u32,
    destination: [i32; 4],
    source_rect: [i32; 4],
) -> Result<Reply> {
    let (native, width, height, hwnd) = {
        let o = session.objects.borrow();
        let g = &o.graphics;
        if !g.surfaces.get(&primary).is_some_and(|s| s.primary) {
            return Err("Presentation destination is not owned primary surface".into());
        }
        let (device, target) = g.current_target.ok_or("No presentation render target")?;
        let t = g
            .targets
            .get(&source)
            .ok_or("Presentation source is not projected target")?;
        if target != source || t.device != device || !t.initial {
            return Err("Only own initial render target can present".into());
        }
        let d = g
            .devices
            .get(&device)
            .ok_or("Presentation device released")?;
        let desc = d
            .target_description
            .ok_or("Presentation dimensions missing")?;
        let hwnd = *o.windows.first().ok_or("Presentation window missing")?;
        (d.pointer, desc[6], desc[7], hwnd)
    };
    if source_rect != [0, 0, width as i32, height as i32] {
        return Err("Presentation source rectangle outside full target".into());
    }
    // Background execution requested by the user. A minimized HWND has no
    // visible client to present to; keep source updates/audio/resource loading
    // running, but do not read back or Present a frame, or count it as displayed.
    // Source/target ownership and the source rectangle were still validated.
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0 {
        let mut o=session.objects.borrow_mut();
        o.metrics.set_minimized(true,std::time::Instant::now());
        return Ok(Reply::value(0));
    }
    let requested = session.host.borrow().display_size();
    let first = session.objects.borrow().graphics.present_count == 0;
    use windows_sys::Win32::Foundation::{POINT, RECT};
    let mut origin = POINT { x: 0, y: 0 };
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: live owned window, local initialized structures. No guest pointers.
    if unsafe { windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin) } == 0
        || unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) }
            == 0
    {
        return Err("Cannot verify presentation window geometry".into());
    }
    if destination
            != [
                origin.x,
                origin.y,
                origin
                    .x
                    .checked_add(width as i32)
                    .ok_or("Presentation X overflow")?,
                origin
                    .y
                    .checked_add(height as i32)
                    .ok_or("Presentation Y overflow")?,
            ]
    {
        return Err("Presentation requires matching full own client area".into());
    }
    if first {
        if let Some(size) = requested {
            // Validate source's logical destination before moving/resizing HWND.
            // Use the selected size only when opening the window.
            super::super::resize_window_client(hwnd,size)?;
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) } == 0 {
                return Err("Cannot read the resized D3D9 client".into());
            }
        }
        session.objects.borrow_mut().fixed_client_ready=true;
    }
    if client.right <= 0 || client.bottom <= 0 {
        return Ok(Reply::value(0));
    }
    let fitted = fitted_client(session, client);
    // Capture the rendered source before Present, even with the preserving COPY swap chain.
    let frame = capture(session)?;
    let hr = unsafe { present_native(native, fitted.as_ref()) };
    if hr >= 0 {
        if let Some(rect) = fitted {
            paint_aspect_bars(hwnd, client, rect);
        }
        let mut o = session.objects.borrow_mut();
        o.graphics.presented_frame = frame;
        o.graphics.present_count += 1;
        let now = std::time::Instant::now();
        o.metrics.set_minimized(false, now);
        o.metrics.presented(now);
        let machine = session.machine.borrow();
        o.metrics.observe_logic(machine.logic_updates, now);
        o.metrics.observe_gameplay(&machine.memory, machine.logic_updates, now, None);
    } else {
        // Preserve the first presentation failure before source cleanup can
        // encounter a second unsupported operation (e.g. TerminateThread).
        eprintln!("Native Present failed: {:08x}; minimized={}",hr as u32,
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0);
    }
    Ok(Reply::value(hr as u32))
}
fn paint_aspect_bars(
    hwnd: windows_sys::Win32::Foundation::HWND,
    client: windows_sys::Win32::Foundation::RECT,
    picture: windows_sys::Win32::Foundation::RECT,
) {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
    // D3D9 COPY presents only the destination rectangle. Fill the uncovered
    // client area so an earlier frame cannot remain visible after resizing.
    let dc = unsafe { GetDC(hwnd) };
    if dc.is_null() { return; }
    let bars = [
        RECT { bottom: picture.top, ..client },
        RECT { top: picture.bottom, ..client },
        RECT { right: picture.left, top: picture.top, bottom: picture.bottom, ..client },
        RECT { left: picture.right, top: picture.top, bottom: picture.bottom, ..client },
    ];
    let brush = unsafe { GetStockObject(BLACK_BRUSH) };
    for rect in bars {
        if rect.left < rect.right && rect.top < rect.bottom {
            unsafe { FillRect(dc, &rect, brush as _); }
        }
    }
    unsafe { ReleaseDC(hwnd, dc); }
}
// Readback-only legacy Lock projection. Modified data is rejected rather than
// silently discarding a source write; current calibration only reads pixels.
pub(super) struct SurfaceReadback {
    pub(super) object: u32,
    bytes: u32,
    sha256: String,
    machine: rbo_runtime::shared::SharedMachine,
}
impl Drop for SurfaceReadback {
    fn drop(&mut self) {
        if let Ok(mut m) = self.machine.try_borrow_mut() {
            let _ = m.memory.unmap_texture_lock(self.bytes);
        }
    }
}
pub(super) struct Target {
    pub(super) pointer: usize,
    pub(super) device: u32,
    pub(super) initial: bool,
}
impl Drop for Target {
    fn drop(&mut self) {
        if self.pointer != 0 {
            unsafe {
                super::release(self.pointer);
            }
        }
    }
}
unsafe fn set(native: usize, target: usize) -> i32 {
    let f: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
        unsafe { std::mem::transmute(super::method(native, 37)) };
    unsafe { f(native as _, 0, target as _) }
}
unsafe fn set_depth(native:usize,depth:usize)->i32 {
    let f:unsafe extern "system" fn(*mut c_void,*mut c_void)->i32=unsafe{std::mem::transmute(super::method(native,39))};
    unsafe{f(native as _,depth as _)}
}
fn depth_for_target(requested:Option<[u8;32]>,initial:Option<[u8;32]>,saved:usize)->Result<usize> {
    match requested {
        None=>Ok(0),
        Some(format) if Some(format)==initial && saved!=0=>Ok(saved),
        _=>Err("Unreviewed render-target depth attachment".into()),
    }
}
#[cfg(test)] mod depth_binding_tests {
    use super::*;
    #[test] fn target_depth_is_detached_and_restored_from_source_attachment() {
        let format=[7;32];assert_eq!(depth_for_target(None,Some(format),123).unwrap(),0);
        assert_eq!(depth_for_target(Some(format),Some(format),123).unwrap(),123);
        assert!(depth_for_target(Some([8;32]),Some(format),123).is_err());
        assert!(depth_for_target(Some(format),Some(format),0).is_err());
    }
    #[test] fn depth_binding_uses_native_slot_and_preserves_hresult() {
        #[repr(C)]struct Fake{table:*const usize,depth:usize,hr:i32,calls:u32}
        unsafe extern "system" fn set(p:*mut c_void,depth:*mut c_void)->i32{let f=unsafe{&mut *p.cast::<Fake>()};f.depth=depth as usize;f.calls+=1;f.hr}
        let mut table=[0usize;40];table[39]=set as *const () as usize;
        let mut fake=Fake{table:table.as_ptr(),depth:99,hr:0,calls:0};
        for depth in [0,123,0,123]{assert_eq!(unsafe{set_depth(&mut fake as *mut _ as usize,depth)},0);assert_eq!(fake.depth,depth);}
        fake.hr=-123;assert_eq!(unsafe{set_depth(&mut fake as *mut _ as usize,0)},-123);assert_eq!(fake.calls,5);
    }
}
pub(super) fn bind(session: &Session, object: u32, surface: u32) -> Result<Reply> {
    let (native, initial, width, height) = {
        let o = session.objects.borrow();
        let d = o
            .graphics
            .devices
            .get(&object)
            .ok_or("Unknown render-target device")?;
        if !d.modern {
            return Err("Only reviewed D3D9 target bridge supported".into());
        }
        let desc = d
            .target_description
            .ok_or("Missing initial target description")?;
        (d.pointer, d.target, desc[6], desc[7])
    };
    let description = super::draw_surfaces::invoke(
        session,
        &Request::DrawSurfaceGetDesc {
            object: surface,
            destination: 0,
        },
    )?;
    if description.value != 0 {
        return Ok(Reply::value(description.value));
    }
    let d = &description.writes[0].bytes;
    let word = |n| u32::from_le_bytes(d[n..n + 4].try_into().unwrap());
    if word(12) != width
        || word(8) != height
        || word(84) != 32
        || word(88) != 0xff0000
        || word(92) != 0xff00
        || word(96) != 0xff
    {
        return Err("Unreviewed render target dimensions/pixel format".into());
    }
    if !session
        .objects
        .borrow()
        .graphics
        .targets
        .contains_key(&initial)
    {
        let get: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(super::method(native, 38)) };
        let mut pointer = ptr::null_mut();
        let hr = unsafe { get(native as _, 0, &mut pointer) };
        if hr < 0 || pointer.is_null() {
            return Err(format!("Save native initial target failed {hr:08X}").into());
        }
        session.objects.borrow_mut().graphics.targets.insert(
            initial,
            Target {
                pointer: pointer as usize,
                device: object,
                initial: true,
            },
        );
    }
    if !session
        .objects
        .borrow()
        .graphics
        .targets
        .contains_key(&surface)
    {
        let create: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            u32,
            u32,
            u32,
            i32,
            *mut *mut c_void,
            *mut c_void,
        ) -> i32 = unsafe { std::mem::transmute(super::method(native, 28)) };
        let mut pointer = ptr::null_mut();
        let hr = unsafe {
            create(
                native as _,
                width,
                height,
                22,
                0,
                0,
                0,
                &mut pointer,
                ptr::null_mut(),
            )
        };
        if hr < 0 {
            return Ok(Reply::value(hr as u32));
        }
        if pointer.is_null() {
            return Err("Native target creation succeeded with NULL".into());
        }
        session.objects.borrow_mut().graphics.targets.insert(
            surface,
            Target {
                pointer: pointer as usize,
                device: object,
                initial: false,
            },
        );
    }
    let pointer = {
        let o = session.objects.borrow();
        let t = o
            .graphics
            .targets
            .get(&surface)
            .ok_or("Target disappeared")?;
        if t.device != object {
            return Err("Render target belongs to another device".into());
        }
        t.pointer
    };
    let depth={
        let o=session.objects.borrow();let g=&o.graphics;
        let requested=g.surfaces.get(&surface).ok_or("Depth target missing")?.depth_format;
        let initial_format=g.surfaces.get(&initial).ok_or("Initial depth target missing")?.depth_format;
        depth_for_target(requested,initial_format,g.devices.get(&object).ok_or("Depth device missing")?.depth_surface)?
    };
    let hr = unsafe { set(native, pointer) };
    if hr >= 0 {
        // DX7 associates Z with a surface; DX9 retains it independently. Detach
        // for targets with no source Z surface and restore the owned D16 ref
        // when returning, instead of letting UI surfaces share stale depth.
        let depth_hr=unsafe{set_depth(native,depth)};
        if depth_hr<0 {return Err(format!("Native target depth binding failed {depth_hr:08x}"));}
        session.objects.borrow_mut().graphics.current_target = Some((object, surface));
    }
    Ok(Reply::value(hr as u32))
}
pub(super) fn clear_if_bound(session: &Session, surface: u32) -> Result<i32> {
    let binding = session.objects.borrow().graphics.current_target;
    let Some((device, target)) = binding else {
        return Ok(0);
    };
    if !session
        .objects
        .borrow()
        .graphics
        .targets
        .contains_key(&surface)
    {
        return Ok(0);
    }
    if target != surface {
        return Err("Unimplemented clear of unbound paired target".into());
    }
    let native = session
        .objects
        .borrow()
        .graphics
        .devices
        .get(&device)
        .ok_or("Target device missing")?
        .pointer;
    let clear: unsafe extern "system" fn(
        *mut c_void,
        u32,
        *const c_void,
        u32,
        u32,
        f32,
        u32,
    ) -> i32 = unsafe { std::mem::transmute(super::method(native, 43)) };
    Ok(unsafe { clear(native as _, 0, ptr::null(), 1, 0, 1.0, 0) })
}
/// Restore the saved native target before releasing app-owned offscreen refs.
pub(super) fn cleanup(graphics: &mut super::GraphicsObjects) {
    if let Some((device, _)) = graphics.current_target.take() {
        if let Some(d) = graphics.devices.get(&device) {
            if let Some(t) = graphics
                .targets
                .values()
                .find(|t| t.device == device && t.initial)
            {
                let _ = unsafe { set(d.pointer, t.pointer) };
            }
        }
    }
    graphics.readback.take();
    graphics.targets.clear();
}

/// Own native staging capture, outside guest execution. Only RGB32 current
/// target; output rows contain no native pitch padding or pointer values.
pub(super) fn capture(session: &Session) -> Result<Option<(u32, u32, Vec<u8>)>> {
    let (device, target, width, height) = {
        let o = session.objects.borrow();
        let Some((id, surface)) = o.graphics.current_target else {
            return Ok(None);
        };
        let d = o
            .graphics
            .devices
            .get(&id)
            .ok_or("Capture device missing")?;
        let t = o
            .graphics
            .targets
            .get(&surface)
            .ok_or("Capture target missing")?;
        let desc = d.target_description.ok_or("Capture dimensions missing")?;
        (d.pointer, t.pointer, desc[6], desc[7])
    };
    let create: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        *mut *mut c_void,
        *mut c_void,
    ) -> i32 = unsafe { std::mem::transmute(super::method(device, 36)) };
    let copy: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 =
        unsafe { std::mem::transmute(super::method(device, 32)) };
    let mut staging = ptr::null_mut();
    let made = unsafe {
        create(
            device as _,
            width,
            height,
            22,
            2,
            &mut staging,
            ptr::null_mut(),
        )
    };
    if made < 0 || staging.is_null() {
        return Err(format!("Native capture staging failed {made:08x}").into());
    }
    struct Owned(usize);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                super::release(self.0);
            }
        }
    }
    let _owned = Owned(staging as usize);
    let copied = unsafe { copy(device as _, target as _, staging) };
    if copied < 0 {
        return Err(format!("Native target readback failed {copied:08x}").into());
    }
    #[repr(C)]
    struct Locked {
        pitch: i32,
        pixels: *mut c_void,
    }
    let lock: unsafe extern "system" fn(*mut c_void, *mut Locked, *const c_void, u32) -> i32 =
        unsafe { std::mem::transmute(super::method(staging as usize, 13)) };
    let unlock: unsafe extern "system" fn(*mut c_void) -> i32 =
        unsafe { std::mem::transmute(super::method(staging as usize, 14)) };
    let mut rect = Locked {
        pitch: 0,
        pixels: ptr::null_mut(),
    };
    let locked = unsafe { lock(staging, &mut rect, ptr::null(), 0x10) };
    if locked < 0 {
        return Err(format!("Native capture Lock failed {locked:08x}").into());
    }
    let size = (rect.pitch as u32)
        .checked_mul(height)
        .filter(|n| *n > 0 && *n as usize <= rbo_runtime::memory::MAX_TEXTURE_LOCK_BYTES);
    if rect.pitch <= 0 || (rect.pitch as u32) < width * 4 || rect.pixels.is_null() || size.is_none()
    {
        let _ = unsafe { unlock(staging) };
        return Err("Invalid native capture span".into());
    }
    let native =
        unsafe { std::slice::from_raw_parts(rect.pixels.cast::<u8>(), size.unwrap() as usize) };
    let mut output = Vec::with_capacity((width * height * 4) as usize);
    for row in native
        .chunks_exact(rect.pitch as usize)
        .take(height as usize)
    {
        output.extend_from_slice(&row[..width as usize * 4]);
    }
    let end = unsafe { unlock(staging) };
    if end < 0 {
        return Err(format!("Native capture Unlock failed {end:08x}").into());
    }
    Ok(Some((width, height, output)))
}

pub(super) fn surface_mapping(session: &Session, request: &Request) -> Result<Reply> {
    match request {
        Request::DrawSurfaceLock {
            object,
            destination,
            flags,
        } => {
            if *flags != 0x4800 {
                return Err("Unsupported paired surface Lock flags".into());
            }
            {
                let o = session.objects.borrow();
                if o.graphics.readback.is_some()
                    || o.graphics.current_target.is_none_or(|(_, t)| t != *object)
                {
                    return Err("Only current paired target readback can be locked".into());
                }
                if o.graphics.readback_count >= 64 {
                    return Err(format!("Bounded GPU calibration readback limit reached; convergence unverified; observations={:?}",o.graphics.uv_observations).into());
                }
            }
            session
                .machine
                .borrow()
                .memory
                .validate_write(*destination, 124)?;
            let description = super::draw_surfaces::invoke(
                session,
                &Request::DrawSurfaceGetDesc {
                    object: *object,
                    destination: *destination,
                },
            )?;
            if description.value != 0 {
                return Ok(description);
            }
            let (width, _height, pixels) =
                capture(session)?.ok_or("No bound native readback target")?;
            let mut descriptor = description.writes[0].bytes.clone();
            let flags = u32::from_le_bytes(descriptor[4..8].try_into().unwrap()) | 8 | 0x800;
            descriptor[4..8].copy_from_slice(&flags.to_le_bytes());
            descriptor[16..20].copy_from_slice(&(width * 4).to_le_bytes());
            descriptor[36..40]
                .copy_from_slice(&rbo_runtime::memory::TEXTURE_LOCK_SHADOW.to_le_bytes());
            let sha256 = rbo_runtime::image::digest(&pixels);
            let bytes = pixels.len() as u32;
            {
                session
                    .machine
                    .borrow_mut()
                    .memory
                    .map_texture_lock(&pixels)?;
            }
            {
                let mut o = session.objects.borrow_mut();
                o.graphics.readback_count += 1;
                o.graphics.readback = Some(SurfaceReadback {
                    object: *object,
                    bytes,
                    sha256,
                    machine: session.machine.clone(),
                });
            }
            Ok(Reply {
                value: 0,
                writes: vec![
                    rbo_runtime::services::Write {
                        address: *destination,
                        bytes: descriptor,
                    },
                    rbo_runtime::services::Write {
                        address: rbo_runtime::memory::TEXTURE_LOCK_SHADOW,
                        bytes: pixels,
                    },
                ],
                last_error: None,
            })
        }
        Request::DrawSurfaceUnlock { object, sha256 } => {
            {
                let o = session.objects.borrow();
                let lock = o
                    .graphics
                    .readback
                    .as_ref()
                    .ok_or("No paired surface readback lock")?;
                if lock.object != *object || lock.sha256 != *sha256 {
                    return Err(
                        "Paired readback Unlock does not match; source writes not yet supported"
                            .into(),
                    );
                }
            }
            let observed = {
                let m = session.machine.borrow();
                let sp = m.regs[4];
                let mut classes = [0; 4];
                let mut bounds = [0; 8];
                for (i, v) in classes.iter_mut().enumerate() {
                    *v = m.memory.read32(sp + 0x108 + i as u32 * 4)?;
                }
                for (i, v) in bounds.iter_mut().enumerate() {
                    *v = m.memory.read32(sp + 0x120 + i as u32 * 4)?;
                }
                (classes, bounds)
            };
            session
                .objects
                .borrow_mut()
                .graphics
                .uv_observations
                .push(observed);
            session.objects.borrow_mut().graphics.readback.take();
            Ok(Reply::value(0))
        }
        _ => Err("Unsupported paired surface mapping".into()),
    }
}
