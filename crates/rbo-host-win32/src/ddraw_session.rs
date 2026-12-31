//! Bounded native graphics preparation: queries, windowed cooperation, surfaces
//! and clipping; explicit D3D9 enumeration adapter when native D3D7 unavailable.
//! No game drawing/presentation or exclusive display-mode changes supported.
#[path = "vulkan_session.rs"]
mod vulkan_session;
pub(super) fn warm_graphics() { vulkan_session::warm_texture_tables(); }
#[path = "d3d9_adapter.rs"]
mod d3d9_adapter;
#[path = "d3d_callbacks.rs"]
mod d3d_callbacks;
#[path = "d3d_depth.rs"]
mod d3d_depth;
#[path = "d3d_devices.rs"]
mod d3d_devices;
#[path = "d3d_draw.rs"]
mod d3d_draw;
#[path = "d3d_states.rs"]
mod d3d_states;
#[path = "d3d_targets.rs"]
mod d3d_targets;
#[path = "draw_clippers.rs"]
mod draw_clippers;
#[path = "draw_surfaces.rs"]
mod draw_surfaces;
#[path = "draw_textures.rs"]
mod draw_textures;
use super::{Reply, Request, Result, Session};
use rbo_runtime::com32;
use std::{collections::BTreeMap, ffi::c_void, ptr};
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExA, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

#[repr(C)]
struct Guid {
    first: u32,
    second: u16,
    third: u16,
    last: [u8; 8],
}
const IID: Guid = Guid {
    first: 0x15e65ec0,
    second: 0x3b9c,
    third: 0x11d2,
    last: [0xb9, 0x2f, 0, 0x60, 0x97, 0x97, 0xea, 0x5b],
};
type Create =
    unsafe extern "system" fn(*const Guid, *mut *mut c_void, *const Guid, *mut c_void) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;
type GetDisplayMode = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
type GetDeviceIdentifier = unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> i32;
#[repr(C, align(8))]
struct NativeDescriptor([u8; 136]);
// SDK i686/x64 both: size1072, version1024, GUID1048, WHQL1064.
// No pointer fields; bytes including initialized tail padding copy unchanged.
#[repr(C, align(8))]
struct NativeIdentifier([u8; 1072]);

#[derive(Default)]
pub(super) struct GraphicsObjects {
    pub(super) probe_fault: Option<super::graphics_fault::Fault>,
    module: usize,

    objects: BTreeMap<u32, usize>,
    d3d_objects: BTreeMap<u32, usize>,
    surfaces: BTreeMap<u32, draw_surfaces::Surface>,
    clippers: BTreeMap<u32, usize>,
    modern: Option<std::rc::Rc<d3d9_adapter::Adapter>>,
    devices: BTreeMap<u32, d3d_devices::Device>,
    textures: BTreeMap<u32, draw_textures::Texture>,
    targets: BTreeMap<u32, d3d_targets::Target>,
    current_target: Option<(u32, u32)>,
    pub(super) presented_frame: Option<(u32, u32, Vec<u8>)>,
    pub(super) present_count: u64,
    legacy_confirmed_frame_current: bool,
    vulkan: vulkan_session::State,
    readback: Option<d3d_targets::SurfaceReadback>,
    pub(super) readback_count: u32,
    pub(super) uv_observations: Vec<([u32; 4], [u32; 8])>,
    pub(super) texture_creations: Vec<(u32, u32, [u32; 8])>,
    modern_objects: std::collections::BTreeSet<u32>,
    pub(super) native_d3d_query: Option<u32>,
    // Same value-byte callback trace shape as input, separate ownership/channel.
    pub(super) records: Vec<super::InputCallbackRecord>,
    pub(super) device_records: Vec<super::GraphicsDeviceCallbackRecord>,
    depth: usize,
}
unsafe fn method(pointer: usize, index: usize) -> *const c_void {
    // SAFETY: only native interfaces returned for the selected IID enter registry;
    // IUnknown slot 2 is common to both supported interfaces; display slot 12
    // is used only on IDirectDraw7. Reference owned until Release.
    let table = unsafe { *(pointer as *const *const *const c_void) };
    unsafe { *table.add(index) }
}
pub(super) unsafe fn release(pointer: usize) -> u32 {
    let function: Release = unsafe { std::mem::transmute(method(pointer, 2)) };
    unsafe { function(pointer as *mut c_void) }
}
impl GraphicsObjects {
    pub(super) fn append_rollback_resources(&self, resources: &mut rbo_runtime::online::resources::MediaResources) -> Result<()> {
        if !self.textures.is_empty() { return Err("Legacy native texture capture requires a separate pixel read contract".into()); }
        // Capture the same immutable descriptor returned by modern GetCaps.
        // The checkpoint hash rejects capability differences between peers.
        for (&id, device) in &self.devices {
            if !device.modern {
                return Err("Legacy native device capability capture unsupported".into());
            }
            let adapter = self.modern.as_ref().ok_or("Missing rollback capability adapter")?;
            resources.insert_device_caps(id, adapter.descriptor())?;
        }
        self.vulkan.append_rollback_resources(resources)
    }
    pub(super) fn append_online_media(&self, objects: &mut BTreeMap<u32, rbo_runtime::online::media::MediaObject>) -> Result<()> {
        if self.vulkan.has_lock() || self.textures.values().any(|texture| texture.has_lock()) || self.readback.is_some() {
            return Err("Native graphics has an outstanding lock or readback".into());
        }
        use rbo_runtime::online::media::MediaObject;
        objects.extend(self.objects.keys().map(|&id| (id, MediaObject::DrawRoot)));
        objects.extend(self.devices.keys().map(|&id| (id, MediaObject::Device)));
        objects.extend(self.surfaces.keys().map(|&id| (id, MediaObject::Surface)));
        objects.extend(self.textures.keys().map(|&id| (id, MediaObject::Surface)));
        self.vulkan.append_online_media(objects)
    }
    pub(super) fn identity_counts(&self) -> (usize,usize) {
        (self.textures.len(),self.surfaces.len())
    }
    pub(super) fn depth_summaries(&self) -> Vec<(u32, Option<[u32; 8]>)> {
        self.devices
            .iter()
            .map(|(id, d)| (*id, d.depth_description))
            .collect()
    }
    pub(super) fn device_summaries(&self) -> Vec<(u32, bool, u32, Option<[u32; 8]>)> {
        self.devices
            .iter()
            .map(|(id, d)| (*id, d.modern, d.target, d.target_description))
            .collect()
    }
    pub(super) fn modern_adapter_used(&self) -> bool {
        self.modern.is_some()
    }
    pub(super) fn cleanup(&mut self) -> Vec<(&'static str, u32)> {
        let mut counts = vec![];
        d3d_targets::cleanup(self);
        // Host-only teardown: remove device-held texture refs before app refs.
        for d in self.devices.values().filter(|d| d.modern && d.pointer!=0) {
            let clear: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                unsafe { std::mem::transmute(method(d.pointer, 65)) };
            let _ = unsafe { clear(d.pointer as _, 0, ptr::null_mut()) };
        }

        // Device references must go before surfaces/parent interfaces/modules.
        for (_, mut texture) in std::mem::take(&mut self.textures) {
            counts.push(("texture9", texture.release_owned()));
        }
        for (_, mut device) in std::mem::take(&mut self.devices) {
            counts.push(("device", device.release_owned()));
        }
        for (_, surface) in std::mem::take(&mut self.surfaces) {
            counts.push(("surface7", unsafe { release(surface.pointer) }));
        }
        for (_, p) in std::mem::take(&mut self.clippers) {
            counts.push(("clipper", unsafe { release(p) }));
        }
        self.vulkan=Default::default();
        self.modern_objects.clear();
        if let Some(mut adapter) = self.modern.take() {
            if let Some(adapter) = std::rc::Rc::get_mut(&mut adapter) {
                counts.push(("adapter9", adapter.release_root()));
            } else {
                counts.push(("deferred_adapter9", u32::MAX));
            }
        }
        for (_, pointer) in std::mem::take(&mut self.d3d_objects) {
            counts.push(("direct3d7", unsafe { release(pointer) }));
        }
        // Host-only bounded cleanup runs with guest callbacks disabled, before
        // CoUninitialize. Only our acquired references and DLL are released.
        for (_, pointer) in std::mem::take(&mut self.objects) {
            counts.push(("directdraw7", unsafe { release(pointer) }));
        }
        if self.module != 0 {
            unsafe {
                FreeLibrary(self.module as _);
            }
            self.module = 0;
        }
        counts
    }
}
fn pointer(session: &Session, object: u32) -> Result<usize> {
    session
        .objects
        .borrow()
        .graphics
        .objects
        .get(&object)
        .copied()
        .ok_or_else(|| "Unknown/released guest IDirectDraw7 object".into())
}
pub(super) fn capture_target(session: &Session) -> Result<Option<(u32, u32, Vec<u8>)>> {
    let vk={let o=session.objects.borrow();o.graphics.modern.as_ref().and_then(|a|a.vulkan.clone()).map(|r|(r,o.graphics.vulkan.initial))};
    if let Some((renderer,id))=vk{if id==0{return Ok(None);}let size=renderer.borrow().target_size(id)?;let mut pixels=renderer.borrow_mut().readback(id)?;for p in pixels.chunks_exact_mut(4){p.swap(0,2);p[3]=255;}return Ok(Some((size[0],size[1],pixels)));}
    d3d_targets::capture(session)
}
pub(super) fn refresh_preview(session: &Session) -> Result<()> {
    d3d_targets::refresh_preview(session)
}
pub(super) fn uploaded_readbacks(session: &Session) -> Result<Vec<(u32, u32, String, bool)>> {
    draw_textures::uploaded_readbacks(session)
}
/// Confirmed media commands carry copied source visual state. The native
/// modern backend must never read the speculative guest draw stack here.
pub(super) fn has_independent_online_presentation(session: &Session) -> bool {
    session.objects.borrow().graphics.modern.as_ref().is_some_and(|adapter| adapter.vulkan.is_some())
}

pub(super) fn online_captured_frames(session: &Session) -> u64 {
    session.objects.borrow().graphics.vulkan.online_captured
}

pub(super) fn present_online_latest(session: &Session, allow_repeat: bool) -> Result<Option<bool>> {
    if has_independent_online_presentation(session) {
        vulkan_session::present_online_latest(session, allow_repeat)
    } else if allow_repeat && session.objects.borrow().graphics.legacy_confirmed_frame_current {
        Ok(d3d_targets::repeat_confirmed_frame(session)?.then_some(false))
    } else {
        Ok(None)
    }
}

pub(super) fn invoke_confirmed(session: &Session, request: &Request, context: rbo_runtime::online::media::MediaContext) -> Result<Reply> {
    if let Some(reply) = vulkan_session::invoke_with_context(session, request, Some(context))? {
        return Ok(reply);
    }
    // The D3D9 COPY swap chain preserves its completed backbuffer. Any
    // subsequent graphics service may change it: only repeat while current.
    let before = session.objects.borrow().graphics.present_count;
    session.objects.borrow_mut().graphics.legacy_confirmed_frame_current = false;
    let reply = invoke(session, request)?;
    if matches!(request, Request::DrawSurfacePresent { .. }) {
        let mut objects = session.objects.borrow_mut();
        objects.graphics.legacy_confirmed_frame_current = objects.graphics.present_count > before;
    }
    Ok(reply)
}

pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    let injected = session
        .objects
        .borrow_mut()
        .graphics
        .probe_fault
        .as_mut()
        .and_then(|f| f.reply(request));
    if let Some(reply) = injected {
        return Ok(reply);
    }
    if let Some(reply)=vulkan_session::invoke(session,request)?{return Ok(reply);}
    if std::mem::size_of::<usize>() != 8 {
        return Err("Native DirectDraw descriptor bridge requires x64 host".into());
    }
    match *request {
        Request::Direct3DScene { .. }
        | Request::Direct3DClear { .. }
        | Request::Direct3DBindTexture { .. }
        | Request::Direct3DIndexedQuad { .. } => d3d_draw::invoke(session, request),
        Request::Direct3DIndexedTriangle { .. } => d3d_draw::invoke(session, request),
        Request::Direct3DBindRenderTarget { object, surface } => {
            d3d_targets::bind(session, object, surface)
        }
        Request::DrawSurfaceLock { object, .. } | Request::DrawSurfaceUnlock { object, .. } => {
            if session
                .objects
                .borrow()
                .graphics
                .textures
                .contains_key(&object)
            {
                draw_textures::invoke(session, request)
            } else {
                d3d_targets::surface_mapping(session, request)
            }
        }
        Request::CreateDrawClipper { .. }
        | Request::DrawClipperRelease { .. }
        | Request::DrawClipperSetWindow { .. }
        | Request::DrawSurfaceSetClipper { .. } => draw_clippers::invoke(session, request),
        Request::CreateDrawSurface { .. }
        | Request::DrawSurfaceRelease { .. }
        | Request::DrawSurfaceGetDesc { .. }
        | Request::DrawSurfaceSetColorKey { .. }
        | Request::DrawSurfaceClearBlack { .. }
        | Request::DrawSurfacePresent { .. } => draw_surfaces::invoke(session, request),
        Request::DrawSurfaceAttach { .. } => draw_surfaces::invoke(session, request),
        Request::QueryDirect3D7 {object,destination} => {
            pointer(session,object)?; // Validate owned DirectDraw parent, no native D3D query.
            let guest=super::reserve_com_object(session)?;
            if session.objects.borrow().graphics.modern.is_none(){
                let adapter=d3d9_adapter::Adapter::new()?;
                session.objects.borrow_mut().graphics.modern=Some(std::rc::Rc::new(adapter));
            }
            session.objects.borrow_mut().graphics.modern_objects.insert(guest);
            let mut reply=Reply::with_bytes(0,destination,guest.to_le_bytes().to_vec());
            reply.writes.push(rbo_runtime::services::Write{address:guest,bytes:com32::D3D_VTABLE.to_le_bytes().to_vec()});
            Ok(reply)
        }
        Request::Direct3DRelease { object } => {
            if session
                .objects
                .borrow_mut()
                .graphics
                .modern_objects
                .remove(&object)
            {
                return Ok(Reply::value(0));
            }
            let native = session
                .objects
                .borrow_mut()
                .graphics
                .d3d_objects
                .remove(&object)
                .ok_or("Unknown/released Direct3D7")?;
            Ok(Reply::value(unsafe { release(native) }))
        }
        Request::Direct3DEnumDevices {
            object,
            callback,
            context,
        } => d3d_callbacks::enumerate(session, object, callback, context),
        Request::CreateDirect3DDevice { .. }
        | Request::Direct3DDeviceRelease { .. }
        | Request::Direct3DDeviceGetCaps { .. }
        | Request::Direct3DSetTransform { .. }
        | Request::Direct3DSetViewport { .. }
        | Request::Direct3DDisableStencil { .. }
        | Request::Direct3DClearTexture { .. } => d3d_devices::invoke(session, request),
        Request::Direct3DRenderState { .. } | Request::Direct3DTextureState { .. } => {
            d3d_states::invoke(session, request)
        }
        Request::Direct3DEnumTextureFormats {
            object,
            callback,
            context,
        } => d3d_depth::enumerate_textures(session, object, callback, context),
        Request::Direct3DEnumDepthFormats {
            object,
            guid,
            callback,
            context,
        } => d3d_depth::enumerate(session, object, guid, callback, context),
        Request::DirectDrawCreate7 { destination } => {
            let object = super::reserve_com_object(session)?;
            let mut module = session.objects.borrow().graphics.module;
            if module == 0 {
                // SAFETY: system directory only, no original executable/module.
                let loaded = unsafe {
                    LoadLibraryExA(
                        c"ddraw.dll".as_ptr().cast(),
                        ptr::null_mut(),
                        LOAD_LIBRARY_SEARCH_SYSTEM32,
                    )
                };
                if loaded.is_null() {
                    return Err("System DirectDraw library unavailable".into());
                }
                module = loaded as usize;
                session.objects.borrow_mut().graphics.module = module;
            }
            let address =
                unsafe { GetProcAddress(module as _, c"DirectDrawCreateEx".as_ptr().cast()) }
                    .ok_or("System DirectDrawCreateEx unavailable")?;
            let create: Create = unsafe { std::mem::transmute(address) };
            let mut native = ptr::null_mut();
            // SAFETY: NULL default driver, native out-pointer, exact IID, no
            // aggregation; all RefCell borrows ended before entering native COM.
            let result = unsafe { create(ptr::null(), &mut native, &IID, ptr::null_mut()) };
            if result == 0 {
                if native.is_null() {
                    return Err("DirectDraw succeeded with NULL interface".into());
                }
                session
                    .objects
                    .borrow_mut()
                    .graphics
                    .objects
                    .insert(object, native as usize);
                let mut reply =
                    Reply::with_bytes(result as u32, destination, object.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: object,
                    bytes: com32::VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !native.is_null() {
                    return Err("DirectDraw failed with unexpected native interface".into());
                }
                Ok(Reply::with_bytes(
                    result as u32,
                    destination,
                    0u32.to_le_bytes().to_vec(),
                ))
            }
        }
        Request::DirectDrawGetDisplayMode {
            object,
            destination,
        } => {
            let native = pointer(session, object)?;
            let mut descriptor = NativeDescriptor([0; 136]);
            descriptor.0[..4].copy_from_slice(&136u32.to_le_bytes());
            let get: GetDisplayMode = unsafe { std::mem::transmute(method(native, 12)) };
            // SAFETY: native live interface, correctly aligned native descriptor.
            let result = unsafe { get(native as _, descriptor.0.as_mut_ptr().cast()) };
            Ok(Reply::with_bytes(
                result as u32,
                destination,
                com32::display_descriptor(&descriptor.0)?,
            ))
        }
        Request::DirectDrawRelease { object } => {
            let native = session
                .objects
                .borrow_mut()
                .graphics
                .objects
                .remove(&object)
                .ok_or("Unknown/already released IDirectDraw7")?;
            // The acquired reference is discharged regardless of total COM count.
            let count = unsafe { release(native) };
            Ok(Reply::value(count))
        }
        Request::DirectDrawGetDeviceIdentifier {
            object,
            destination,
            flags,
        } => {
            if flags & !1 != 0 {
                return Err("Unsupported DirectDraw identifier flags".into());
            }
            let native = pointer(session, object)?;
            let mut descriptor = NativeIdentifier([0; 1072]);
            // SAFETY: live IDirectDraw7, SDK slot27 and correctly sized/aligned
            // pointer-free buffer; no RefCell borrow held across native call.
            let get: GetDeviceIdentifier = unsafe { std::mem::transmute(method(native, 27)) };
            let result = unsafe { get(native as _, descriptor.0.as_mut_ptr().cast(), flags) };
            Ok(Reply::with_bytes(
                result as u32,
                destination,
                descriptor.0.to_vec(),
            ))
        }
        Request::DirectDrawEnumDisplayModes {
            object,
            callback,
            context,
        } => enumerate(session, object, callback, context),
        Request::DirectDrawSetCooperativeLevel {
            object,
            window,
            flags,
        } => {
            if window != 0x10004 || flags != 8 {
                return Err("Unverified display cooperation window/flags".into());
            }
            let native = pointer(session, object)?;
            let hwnd = session
                .objects
                .borrow()
                .windows
                .first()
                .copied()
                .ok_or("Display window not created")?;
            type SetCooperative = unsafe extern "system" fn(
                *mut c_void,
                windows_sys::Win32::Foundation::HWND,
                u32,
            ) -> i32;
            let set: SetCooperative = unsafe { std::mem::transmute(method(native, 20)) };
            rbo_diagnostics::line(format_args!("RBO_X87_COOPERATIVE flags={flags:08x} fpu_f64={}", rbo_runtime::x87::compare_f64_enabled()));
            // Own live window, DDSCL_NORMAL only: no exclusive display changes.
            Ok(Reply::value(unsafe { set(native as _, hwnd, flags) } as u32))
        }
        _ => Err("DirectDraw method outside bounded display query".into()),
    }
}

struct EnumContext<'a> {
    session: &'a Session,
    target: u32,
    context: u32,
    calls: usize,
    error: Option<String>,
}
const SCRATCH: u32 = 0x78000000;
unsafe extern "system" fn enum_callback(descriptor: *const u8, opaque: *mut c_void) -> i32 {
    // SAFETY: synchronous DirectDraw callback and own stack context below.
    let context = unsafe { &mut *opaque.cast::<EnumContext>() };
    let session = context.session;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if descriptor.is_null() || context.calls >= 512 {
            return Err("Invalid/budget-exhausted display enumeration".into());
        }
        context.calls += 1;
        let size = unsafe { std::ptr::read_unaligned(descriptor.cast::<u32>()) };
        if size != 136 {
            return Err("Unexpected native display-mode descriptor size".into());
        }
        // The SDK supplies a live DDSURFACEDESC2 for this synchronous callback.
        let native = unsafe { std::ptr::read_unaligned(descriptor.cast::<[u8; 136]>()) };
        let bytes = com32::display_descriptor(&native)?;
        let depth = session.objects.borrow().graphics.depth;
        if depth + session.frames.borrow().len() >= 32 {
            return Err("Display callback depth exhausted".into());
        }
        let address = SCRATCH + depth as u32 * 0x1000;
        session.machine.borrow_mut().memory.map(
            address,
            124,
            rbo_runtime::Permission::ReadOnly,
            "display-mode callback descriptor",
            &bytes,
        )?;
        let record = session.objects.borrow().graphics.records.len();
        let sequence = super::callback_sequence(session);
        session
            .objects
            .borrow_mut()
            .graphics
            .records
            .push(super::InputCallbackRecord {
                sequence,
                owner_call: session.active_calls.borrow().last().copied().unwrap_or(0),
                target: context.target,
                args: [address, context.context],
                instance: bytes,
                depth,
                value: None,
            });
        session.objects.borrow_mut().graphics.depth += 1;
        let execution =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
                let saved = session
                    .machine
                    .borrow_mut()
                    .begin_callback(context.target, &[address, context.context])?;
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    super::drive(session, rbo_runtime::machine::CALLBACK_RETURN)
                }))
                .unwrap_or_else(|_| Err("Panic in display AOT callback".into()));
                let value = session
                    .machine
                    .borrow_mut()
                    .end_callback(saved, ran.is_ok());
                ran?;
                let value = value?;
                if value > 1 {
                    return Err("Non-BOOL display enumeration decision".into());
                }
                Ok(value)
            }))
            .unwrap_or_else(|_| Err("Panic at display callback boundary".into()));
        session.objects.borrow_mut().graphics.depth -= 1;
        let cleanup = session
            .machine
            .borrow_mut()
            .memory
            .unmap_readonly(address, 124);
        if let Ok(value) = execution {
            session.objects.borrow_mut().graphics.records[record].value = Some(value);
        }
        cleanup?;
        execution
    }))
    .unwrap_or_else(|_| Err("Panic marshalling display descriptor".into()));
    match result {
        Ok(value) => value as i32,
        Err(error) => {
            context.error = Some(error);
            0
        }
    }
}
fn enumerate(session: &Session, object: u32, callback: u32, context: u32) -> Result<Reply> {
    if callback != 0x4151b0 || context != 0 {
        return Err("Unverified display callback/context".into());
    }
    let native = pointer(session, object)?;
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        u32,
        *const c_void,
        *mut c_void,
        unsafe extern "system" fn(*const u8, *mut c_void) -> i32,
    ) -> i32;
    let function: Enumerate = unsafe { std::mem::transmute(method(native, 8)) };
    let mut state = EnumContext {
        session,
        target: callback,
        context,
        calls: 0,
        error: None,
    };
    // SAFETY: live owned interface, NULL filter, synchronous own callback;
    // no machine or objects borrow held while Windows enumerates/calls back.
    let result = unsafe {
        function(
            native as _,
            0,
            ptr::null(),
            &mut state as *mut _ as _,
            enum_callback,
        )
    };
    if let Some(error) = state.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    fn dispatch(m: &mut rbo_runtime::Machine) -> Result<rbo_runtime::Flow> {
        if m.pc == 0x401010 {
            for offset in [4, 8, 12] {
                let p = m.memory.read32(m.regs[4] + offset)?;
                assert!(m.memory.write(p, &[0]).is_err());
            }
            let descriptor = m.memory.read32(m.regs[4] + 12)?;
            m.regs[0] = m.memory.read32(descriptor)?;
            m.flags = 0xad7;
            m.fpu.control = 0xf7f;
            return Ok(rbo_runtime::Flow::Return(16));
        }
        if m.pc != 0x401000 {
            return Err("Unknown fixture callback".into());
        }
        let p = m.memory.read32(m.regs[4] + 4)?;
        assert!(m.memory.write32(p, 0).is_err());
        let width = m.memory.read32(p + 12)?;
        m.memory.write32(rbo_runtime::machine::STACK_BASE, width)?;
        m.regs[0] = width;
        m.flags = 0xad7;
        m.fpu.control = 0xf7f;
        Ok(rbo_runtime::Flow::Return(8))
    }
    pub(crate) fn session() -> Session {
        Session {
            next_call: Cell::new(1),
            active_calls: RefCell::new(vec![42]),
            queued: RefCell::new(BTreeMap::new()),
            replies: RefCell::new(vec![]),
            machine: rbo_runtime::shared::SharedMachine::new(
                rbo_runtime::Machine::from_image(
                    rbo_runtime::Memory::default(),
                    vec![],
                    b"",
                    false,
                )
                .unwrap(),
            ),
            host: RefCell::new(crate::NativeHost::new(None).unwrap()),
            dispatch,
            target: 0,
            active: Cell::new(true),
            frames: RefCell::new(vec![]),
            failure: RefCell::new(None),
            application: true,
            deadline: None,
            manual_menu: false,
            windowed_placement: Cell::new(None),
            manual_closed: std::cell::Cell::new(false),
            focused: std::cell::Cell::new(true),
            objects: RefCell::new(Default::default()),
            callback_messages: RefCell::new(vec![]),
            records: RefCell::new(vec![]),
        }
    }
    #[test]
    fn descriptor_callback_restores_cpu_and_expires_readonly_memory() {
        let s = session();
        let before = {
            let m = s.machine.borrow();
            (m.regs, m.pc, m.flags, m.fpu.control)
        };
        let mut native = [0u32; 34];
        native[0] = 136;
        for decision in [0, 1] {
            native[3] = decision;
            let mut state = EnumContext {
                session: &s,
                target: 0x401000,
                context: 0x1234,
                calls: 0,
                error: None,
            };
            assert_eq!(
                unsafe { enum_callback(native.as_ptr().cast(), &mut state as *mut _ as _) },
                decision as i32
            );
            assert!(state.error.is_none());
            let m = s.machine.borrow();
            assert_eq!((m.regs, m.pc, m.flags, m.fpu.control), before);
            assert!(m.memory.read(SCRATCH, 124).is_err());
            assert_eq!(
                m.memory.read32(rbo_runtime::machine::STACK_BASE).unwrap(),
                decision
            );
        }
        let o = s.objects.borrow();
        assert_eq!(o.graphics.depth, 0);
        assert_eq!(o.graphics.records.len(), 2);
        assert_eq!(o.graphics.records[0].owner_call, 42);
    }
    #[test]
    fn callback_errors_stop_and_cleanup_without_unwinding_across_com() {
        let s = session();
        let before = {
            let m = s.machine.borrow();
            (m.regs, m.pc, m.flags)
        };
        for (size, width, target, calls) in [
            (124, 0, 0x401000, 0),
            (136, 2, 0x401000, 0),
            (136, 1, 0xdeadbeef, 0),
            (136, 1, 0x401000, 512),
        ] {
            let mut native = [0u32; 34];
            native[0] = size;
            native[3] = width;
            let mut state = EnumContext {
                session: &s,
                target,
                context: 0,
                calls,
                error: None,
            };
            assert_eq!(
                unsafe { enum_callback(native.as_ptr().cast(), &mut state as *mut _ as _) },
                0
            );
            assert!(state.error.is_some());
            assert_eq!(s.objects.borrow().graphics.depth, 0);
            let m = s.machine.borrow();
            assert_eq!((m.regs, m.pc, m.flags), before);
            assert!(m.memory.read(SCRATCH, 124).is_err());
        }
    }
}

/// Opening shares the already configured Vulkan swapchain and own HWND. The
/// movie module never creates or re-parents a native video window.
pub(super) fn movie_present(session:&Session,pixels:&[u8])->Result<()>{
 let(renderer,hwnd)={let o=session.objects.borrow();(o.graphics.modern.as_ref().and_then(|a|a.vulkan.clone()),*o.windows.first().ok_or("Movie host window missing")?)};
 if unsafe{windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd)}!=0{return Ok(());}
 let mut rect=windows_sys::Win32::Foundation::RECT::default();if unsafe{windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd,&mut rect)}==0{return Err("Movie client dimensions missing".into());}
 if let Some(renderer)=renderer {renderer.borrow_mut().movie_frame(pixels)?;renderer.borrow_mut().movie_present((rect.right-rect.left)as u32,(rect.bottom-rect.top)as u32)?;}else{legacy_movie_frame(hwnd,rect,pixels)?;}Ok(())
}
/// Legacy video composition keeps the same owned HWND and the same PCM clock.
/// The D3D9 game renderer is idle during opening; no video/child window exists.
fn legacy_movie_frame(hwnd:windows_sys::Win32::Foundation::HWND,rect:windows_sys::Win32::Foundation::RECT,pixels:&[u8])->Result<()>{
 use windows_sys::Win32::Graphics::Gdi::*;
 let bgra=movie_bgra(pixels)?;let width=rect.right-rect.left;let height=rect.bottom-rect.top;if width<=0||height<=0{return Ok(());}
 let w=width.min(height*4/3);let h=w*3/4;let left=(width-w)/2;let top=(height-h)/2;
 let mut info:BITMAPINFO=unsafe{std::mem::zeroed()};info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>()as u32;info.bmiHeader.biWidth=640;info.bmiHeader.biHeight=-480;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
 let dc=unsafe{GetDC(hwnd)};if dc.is_null(){return Err("Legacy opening DC unavailable".into());}
 unsafe{FillRect(dc,&rect,GetStockObject(BLACK_BRUSH)as _);}
 let result=unsafe{StretchDIBits(dc,left,top,w,h,0,0,640,480,bgra.as_ptr().cast(),&info,DIB_RGB_COLORS,SRCCOPY)};
 unsafe{ReleaseDC(hwnd,dc);}
 if result<=0{return Err("Legacy opening frame submission failed".into());}Ok(())
}
fn movie_bgra(pixels:&[u8])->Result<Vec<u8>>{if pixels.len()!=640*480*4{return Err("Movie RGBA dimensions invalid".into());}let mut out=pixels.to_vec();for pixel in out.chunks_exact_mut(4){pixel.swap(0,2);}Ok(out)}
#[cfg(test)]mod legacy_movie_tests{
 #[test]fn movie_channel_conversion_preserves_rows_alpha_and_source(){let source=[1,2,3,4].repeat(640*480);let converted=super::movie_bgra(&source).unwrap();assert!(converted.chunks_exact(4).all(|v|v==[3,2,1,4]));assert_eq!(&source[..4],&[1,2,3,4]);assert!(super::movie_bgra(&source[..4]).is_err());}
}
pub(super) fn movie_close(session:&Session){let r=session.objects.borrow().graphics.modern.as_ref().and_then(|a|a.vulkan.clone());if let Some(r)=r{r.borrow_mut().movie_close();}}
