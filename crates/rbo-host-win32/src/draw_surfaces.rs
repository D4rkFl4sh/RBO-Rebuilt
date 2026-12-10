//! Bounded native DirectDraw7 surface ownership and descriptor queries.
use super::{c_void, ptr, NativeDescriptor, Reply, Request, Result, Session};
use rbo_runtime::com32;
pub(super) struct Surface {
    pub(super) pointer: usize,
    pub(super) primary: bool,
    pub(super) requested: Vec<u8>,
    pub(super) depth_format: Option<[u8; 32]>,
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    if let Request::DrawSurfaceGetDesc { object, .. } | Request::DrawSurfaceRelease { object } | Request::DrawSurfaceClearBlack {object} =
        request
    {
        let modern = session
            .objects
            .borrow()
            .graphics
            .textures
            .contains_key(object);
        if modern {
            if matches!(request, Request::DrawSurfaceClearBlack {..}) { return super::draw_textures::clear_black(session,*object); }
            return super::draw_textures::invoke(session, request);
        }
    }
    match request {
        Request::DrawSurfacePresent {
            object,
            source,
            destination_rect,
            source_rect,
        } => {
            super::d3d_targets::present(session, *object, *source, *destination_rect, *source_rect)
        }
        Request::DrawSurfaceAttach { object, attachment } => {
            let (native, attached, format) = {
                let objects = session.objects.borrow();
                let target = objects
                    .graphics
                    .surfaces
                    .get(object)
                    .ok_or("Unknown attachment target")?;
                let source = objects
                    .graphics
                    .surfaces
                    .get(attachment)
                    .ok_or("Unknown attached surface")?;
                if object == attachment || target.primary || source.primary {
                    return Err("Only distinct offscreen depth attachment supported".into());
                }
                let caps =
                    |s: &Surface| u32::from_le_bytes(s.requested[104..108].try_into().unwrap());
                if caps(target) & 0x2000 == 0
                    || caps(source) & 0x20000 == 0
                    || target.requested[8..16] != source.requested[8..16]
                {
                    return Err(
                        "Attachment requires matching render/depth surface dimensions".into(),
                    );
                }
                (
                    target.pointer,
                    source.pointer,
                    source.requested[72..104]
                        .try_into()
                        .map_err(|_| "Invalid depth format")?,
                )
            };
            type Attach = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
            let attach: Attach = unsafe { std::mem::transmute(super::method(native, 3)) };
            // Native DirectDraw owns the attachment reference; registry retains
            // its separate creation reference, released during normal cleanup.
            let result = unsafe { attach(native as _, attached as _) };
            if result >= 0 {
                session
                    .objects
                    .borrow_mut()
                    .graphics
                    .surfaces
                    .get_mut(object)
                    .ok_or("Released attachment target")?
                    .depth_format = Some(format);
            }
            Ok(Reply::value(result as u32))
        }
        Request::DrawSurfaceClearBlack { object } => {
            let (native, primary) = {
                let objects = session.objects.borrow();
                let surface = objects
                    .graphics
                    .surfaces
                    .get(object)
                    .ok_or("Unknown/released surface")?;
                (surface.pointer, surface.primary)
            };
            if primary {
                return Err("Initial black fill only supports offscreen surface".into());
            }
            // SDK x64 DDBLTFX:128 bytes/align8; only dwSize and zero fill color.
            // Guest effect was checked fully zero except source size100.
            let mut fx = [0u64; 16];
            fx[0] = 128;
            type Blt = unsafe extern "system" fn(
                *mut c_void,
                *const c_void,
                *mut c_void,
                *const c_void,
                u32,
                *mut c_void,
            ) -> i32;
            let blt: Blt = unsafe { std::mem::transmute(super::method(native, 5)) };
            let result = unsafe {
                blt(
                    native as _,
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null(),
                    0x400,
                    fx.as_mut_ptr().cast(),
                )
            };
            if result != 0 {
                return Ok(Reply::value(result as u32));
            }
            Ok(Reply::value(
                super::d3d_targets::clear_if_bound(session, *object)? as u32,
            ))
        }
        Request::DrawSurfaceSetColorKey { object, flags, key } => {
            if *flags != 8 {
                return Err("Unverified surface color-key flags".into());
            }
            let native = session
                .objects
                .borrow()
                .graphics
                .surfaces
                .get(object)
                .map(|s| s.pointer)
                .ok_or("Unknown/released surface")?;
            type Set = unsafe extern "system" fn(*mut c_void, u32, *const u32) -> i32;
            let set: Set = unsafe { std::mem::transmute(super::method(native, 29)) };
            Ok(Reply::value(
                unsafe { set(native as _, *flags, key.as_ptr()) } as u32,
            ))
        }
        Request::CreateDrawSurface {
            object,
            descriptor,
            destination,
        } => {
            if descriptor.len() == 124
                && u32::from_le_bytes(descriptor[104..108].try_into().unwrap()) & 0x1000 != 0
                && session.objects.borrow().graphics.modern_adapter_used()
            {
                return super::draw_textures::create(session, *object, descriptor, *destination);
            }
            let mut native_desc = NativeDescriptor(com32::native_surface_descriptor(descriptor)?);
            let parent = super::pointer(session, *object)?;
            let guest = super::super::reserve_com_object(session)?;
            type Create = unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                *mut *mut c_void,
                *mut c_void,
            ) -> i32;
            let create: Create = unsafe { std::mem::transmute(super::method(parent, 6)) };
            let mut native = ptr::null_mut();
            // Live parent, correctly sized native descriptor, NULL aggregation.
            // The surface pointer stays exclusively in this registry.
            let result = unsafe {
                create(
                    parent as _,
                    native_desc.0.as_mut_ptr().cast(),
                    &mut native,
                    ptr::null_mut(),
                )
            };
            if result == 0 {
                if native.is_null() {
                    return Err("CreateSurface succeeded with NULL interface".into());
                }
                let primary =
                    u32::from_le_bytes(descriptor[104..108].try_into().unwrap()) & 0x200 != 0;
                session.objects.borrow_mut().graphics.surfaces.insert(
                    guest,
                    Surface {
                        pointer: native as usize,
                        primary,
                        requested: descriptor.clone(),
                        depth_format: None,
                    },
                );
                let mut reply = Reply::with_bytes(0, *destination, guest.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: guest,
                    bytes: com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !native.is_null() {
                    return Err(format!("CreateSurface nonzero HRESULT {result:08x} returned unexpected object; flags/caps/pixel={:02x?}/{:02x?}/{:02x?}", &descriptor[4..8],&descriptor[104..120],&descriptor[72..104]));
                }
                Ok(Reply::with_bytes(
                    result as u32,
                    *destination,
                    0u32.to_le_bytes().to_vec(),
                ))
            }
        }
        Request::DrawSurfaceRelease { object } => {
            if session
                .objects
                .borrow()
                .graphics
                .readback
                .as_ref()
                .is_some_and(|r| r.object == *object)
            {
                return Err("Cannot release a locked paired readback".into());
            }
            if session
                .objects
                .borrow()
                .graphics
                .current_target
                .is_some_and(|(_, t)| t == *object)
            {
                return Err("Cannot release currently bound paired target".into());
            }
            session.objects.borrow_mut().graphics.targets.remove(object);
            let native = session
                .objects
                .borrow_mut()
                .graphics
                .surfaces
                .remove(object)
                .ok_or("Unknown/released surface")?;
            Ok(Reply::value(unsafe { super::release(native.pointer) }))
        }
        Request::DrawSurfaceGetDesc {
            object,
            destination,
        } => {
            let native = session
                .objects
                .borrow()
                .graphics
                .surfaces
                .get(object)
                .map(|s| s.pointer)
                .ok_or("Unknown/released surface")?;
            let mut desc = NativeDescriptor([0; 136]);
            desc.0[..4].copy_from_slice(&136u32.to_le_bytes());
            type Get = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
            let get: Get = unsafe { std::mem::transmute(super::method(native, 22)) };
            let result = unsafe { get(native as _, desc.0.as_mut_ptr().cast()) };
            Ok(Reply::with_bytes(
                result as u32,
                *destination,
                com32::display_descriptor(&desc.0)?,
            ))
        }
        _ => Err("Unsupported surface method".into()),
    }
}
