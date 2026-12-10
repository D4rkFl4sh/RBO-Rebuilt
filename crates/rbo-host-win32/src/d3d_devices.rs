//! Group: source0x40DE10 device creation. Own guest identities, native COM
//! references. The D3D9 windowed render target is real; drawing/presenting it
//! through the DirectDraw target remains unsupported and is never fabricated.
use super::{c_void, ptr, Guid, Reply, Request, Result, Session};
use rbo_runtime::{com32, services::Write};
pub(super) struct Device {
    pub(super) pointer: usize,
    pub(super) modern: bool,
    pub(super) target: u32,
    pub(super) target_description: Option<[u32; 8]>,
    pub(super) depth_description: Option<[u32; 8]>,
    pub(super) depth_surface:usize,
}
impl Drop for Device {
    fn drop(&mut self) {
        self.release_owned();
    }
}
impl Device {
    pub(super) fn release_owned(&mut self) -> u32 {
        if self.depth_surface!=0 {unsafe{super::release(std::mem::take(&mut self.depth_surface));}}
        if self.pointer == 0 {
            return 0;
        }
        let count = unsafe { super::release(self.pointer) };
        self.pointer = 0;
        count
    }
}
fn target_description(pointer: usize) -> Result<[u32; 8]> {
    type GetTarget = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type Desc = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
    let get: GetTarget = unsafe { std::mem::transmute(super::method(pointer, 38)) };
    let mut surface = ptr::null_mut();
    let result = unsafe { get(pointer as _, 0, &mut surface) };
    if result < 0 || surface.is_null() {
        return Err(format!("D3D9 GetRenderTarget failed {result:08x}"));
    }
    let desc: Desc = unsafe { std::mem::transmute(super::method(surface as usize, 12)) };
    let mut values = [0u32; 8];
    let result = unsafe { desc(surface, values.as_mut_ptr()) };
    unsafe {
        super::release(surface as usize);
    }
    if result < 0 {
        return Err(format!("D3D9 target GetDesc failed {result:08x}"));
    }
    Ok(values)
}
fn depth_description(pointer: usize) -> Result<([u32; 8],usize)> {
    type Get = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type Desc = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
    let get: Get = unsafe { std::mem::transmute(super::method(pointer, 40)) };
    let mut surface = ptr::null_mut();
    let result = unsafe { get(pointer as _, &mut surface) };
    if result < 0 || surface.is_null() {
        return Err(format!("Native depth attachment missing {result:08x}"));
    }
    let desc: Desc = unsafe { std::mem::transmute(super::method(surface as usize, 12)) };
    let mut values = [0u32; 8];
    let result = unsafe { desc(surface, values.as_mut_ptr()) };
    if result < 0 {
        unsafe{super::release(surface as usize);}
        return Err(format!("Native depth description failed {result:08x}"));
    }
    Ok((values,surface as usize))
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::Direct3DDisableStencil { object } => {
            let (pointer, modern) = {
                let o = session.objects.borrow();
                let d = o
                    .graphics
                    .devices
                    .get(&object)
                    .ok_or("Unknown stencil device")?;
                (d.pointer, d.modern)
            };
            type Set = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
            let set: Set = unsafe {
                std::mem::transmute(super::method(pointer, if modern { 57 } else { 20 }))
            };
            let result = unsafe { set(pointer as _, 52, 0) };
            if result >= 0 && modern {
                type Get = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> i32;
                let get: Get = unsafe { std::mem::transmute(super::method(pointer, 58)) };
                let mut value = u32::MAX;
                let read = unsafe { get(pointer as _, 52, &mut value) };
                if read < 0 || value != 0 {
                    return Err("Stencil disable native readback failed".into());
                }
            }
            Ok(Reply::value(result as u32))
        }
        Request::Direct3DClearTexture { object } => {
            let (pointer, modern) = {
                let o = session.objects.borrow();
                let d = o
                    .graphics
                    .devices
                    .get(&object)
                    .ok_or("Unknown texture binding device")?;
                (d.pointer, d.modern)
            };
            type Set = unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32;
            let set: Set = unsafe {
                std::mem::transmute(super::method(pointer, if modern { 65 } else { 35 }))
            };
            let result = unsafe { set(pointer as _, 0, ptr::null_mut()) };
            if result >= 0 && modern {
                type Get = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
                let get: Get = unsafe { std::mem::transmute(super::method(pointer, 64)) };
                let mut texture = ptr::null_mut();
                let read = unsafe { get(pointer as _, 0, &mut texture) };
                if !texture.is_null() {
                    unsafe {
                        super::release(texture as usize);
                    }
                }
                if read < 0 || !texture.is_null() {
                    return Err("Texture NULL binding native readback failed".into());
                }
            }
            Ok(Reply::value(result as u32))
        }
        Request::Direct3DSetTransform {
            object,
            state,
            matrix,
        } => {
            let (pointer, modern) = {
                let objects = session.objects.borrow();
                let d = objects
                    .graphics
                    .devices
                    .get(&object)
                    .ok_or("Unknown transform device")?;
                (d.pointer, d.modern)
            };
            // DX7 WORLD=1 becomes DX9 WORLD=256. VIEW/PROJECTION remain2/3.
            let selector = match state {
                1 => {
                    if modern {
                        256
                    } else {
                        1
                    }
                }
                2 | 3 => state,
                _ => return Err("Unsupported transform selector".into()),
            };
            type Set = unsafe extern "system" fn(*mut c_void, u32, *const u32) -> i32;
            let set: Set = unsafe {
                std::mem::transmute(super::method(pointer, if modern { 44 } else { 11 }))
            };
            let result = unsafe { set(pointer as _, selector, matrix.as_ptr()) };
            if result >= 0 && modern {
                type Get = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> i32;
                let get: Get = unsafe { std::mem::transmute(super::method(pointer, 45)) };
                let mut actual = [0u32; 16];
                let read = unsafe { get(pointer as _, selector, actual.as_mut_ptr()) };
                if read < 0 || actual != matrix {
                    return Err("Native transform readback mismatch/failure".into());
                }
            }
            Ok(Reply::value(result as u32))
        }
        Request::Direct3DSetViewport { object, viewport } => {
            let (pointer, modern) = {
                let objects = session.objects.borrow();
                let d = objects
                    .graphics
                    .devices
                    .get(&object)
                    .ok_or("Unknown viewport device")?;
                (d.pointer, d.modern)
            };
            type Set = unsafe extern "system" fn(*mut c_void, *const u32) -> i32;
            let set: Set = unsafe {
                std::mem::transmute(super::method(pointer, if modern { 47 } else { 13 }))
            };
            let result = unsafe { set(pointer as _, viewport.as_ptr()) };
            if result >= 0 && modern {
                type Get = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
                let get: Get = unsafe { std::mem::transmute(super::method(pointer, 48)) };
                let mut actual = [0u32; 6];
                let read = unsafe { get(pointer as _, actual.as_mut_ptr()) };
                if read < 0 || actual != viewport {
                    return Err("Native viewport readback mismatch/failure".into());
                }
            }
            Ok(Reply::value(result as u32))
        }
        Request::Direct3DDeviceGetCaps {
            object,
            destination,
        } => {
            let (modern, pointer, adapter) = {
                let objects = session.objects.borrow();
                let device = objects
                    .graphics
                    .devices
                    .get(&object)
                    .ok_or("Unknown/released GetCaps device")?;
                (
                    device.modern,
                    device.pointer,
                    objects.graphics.modern.clone(),
                )
            };
            if modern {
                let descriptor = adapter
                    .ok_or("Missing D3D9 capability adapter")?
                    .descriptor();
                return Ok(Reply::with_bytes(0, destination, descriptor.to_vec()));
            }
            let mut descriptor = [0u32; 59];
            type Caps = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
            let caps: Caps = unsafe { std::mem::transmute(super::method(pointer, 3)) };
            let result = unsafe { caps(pointer as _, descriptor.as_mut_ptr()) };
            if result < 0 {
                return Ok(Reply::value(result as u32));
            }
            Ok(Reply::with_bytes(
                result as u32,
                destination,
                descriptor.iter().flat_map(|v| v.to_le_bytes()).collect(),
            ))
        }
        Request::Direct3DDeviceRelease { object } => {
            let device = session
                .objects
                .borrow_mut()
                .graphics
                .devices
                .remove(&object)
                .ok_or("Unknown/released Direct3D device")?;
            // Explicit Release returns the actual remaining native reference count.
            let count = unsafe { super::release(device.pointer) };
            std::mem::forget(device);
            Ok(Reply::value(count))
        }
        Request::CreateDirect3DDevice {
            object,
            guid,
            surface,
            destination,
        } => {
            let (render, width, height, adapter, native, depth_format) = {
                let objects = session.objects.borrow();
                let graphics = &objects.graphics;
                let render = graphics
                    .surfaces
                    .get(&surface)
                    .ok_or("Unknown/released render surface")?;
                let d = &render.requested;
                let caps = u32::from_le_bytes(d[104..108].try_into().unwrap());
                if render.primary || caps & 0x2000 == 0 || caps & 0x20000 != 0 {
                    return Err("CreateDevice requires own offscreen3D render target".into());
                }
                let width = u32::from_le_bytes(d[12..16].try_into().unwrap());
                let height = u32::from_le_bytes(d[8..12].try_into().unwrap());
                let adapter = if graphics.modern_objects.contains(&object) {
                    Some(
                        graphics
                            .modern
                            .clone()
                            .ok_or("Missing native D3D9 adapter")?,
                    )
                } else {
                    None
                };
                let native = if adapter.is_none() {
                    Some(
                        *graphics
                            .d3d_objects
                            .get(&object)
                            .ok_or("Unknown/released Direct3D7")?,
                    )
                } else {
                    None
                };
                (
                    render.pointer,
                    width,
                    height,
                    adapter,
                    native,
                    render.depth_format,
                )
            };
            let guest = super::super::reserve_com_object(session)?;
            // Rc keeps the D3D9 interface/DLL alive across reentrant window
            // callbacks. No RefCell borrow crosses CreateDevice in either API.
            let modern = adapter.is_some();
            let depth16 = if modern {
                match depth_format {
                    None => false,
                    Some(bytes) => {
                        let d16 = [32u32, 0x400, 0, 16, 0, 0xffff, 0, 0]
                            .into_iter()
                            .flat_map(u32::to_le_bytes)
                            .collect::<Vec<_>>();
                        if bytes.as_slice() != d16 {
                            return Err("Unsupported source depth attachment for D3D9".into());
                        }
                        true
                    }
                }
            } else {
                false
            };
            let (result, pointer) = if let Some(adapter) = adapter {
                if guid != adapter.descriptor()[196..212] {
                    return Err("CreateDevice GUID not advertised by the HAL adapter".into());
                }
                let window = session
                    .objects
                    .borrow()
                    .windows
                    .first()
                    .copied()
                    .ok_or("Missing own graphics window")?;
                adapter.create_device(window, width, height, depth16)?
            } else {
                let native = native.ok_or("Missing Direct3D7 interface")?;
                let id = Guid {
                    first: u32::from_le_bytes(guid[0..4].try_into().unwrap()),
                    second: u16::from_le_bytes(guid[4..6].try_into().unwrap()),
                    third: u16::from_le_bytes(guid[6..8].try_into().unwrap()),
                    last: guid[8..16].try_into().unwrap(),
                };
                type Create = unsafe extern "system" fn(
                    *mut c_void,
                    *const Guid,
                    *mut c_void,
                    *mut *mut c_void,
                ) -> i32;
                let create: Create = unsafe { std::mem::transmute(super::method(native, 4)) };
                let mut pointer = ptr::null_mut();
                let result = unsafe { create(native as _, &id, render as _, &mut pointer) };
                if result < 0 && !pointer.is_null() {
                    unsafe {
                        super::release(pointer as usize);
                    }
                    return Err("Failed D3D7 creation returned an object".into());
                }
                (result, pointer as usize)
            };
            if result < 0 {
                return Ok(Reply::with_bytes(
                    result as u32,
                    destination,
                    0u32.to_le_bytes().to_vec(),
                ));
            }
            if pointer == 0 {
                return Err("CreateDevice succeeded with NULL".into());
            }
            let mut device = Device {
                pointer,
                modern,
                target: surface,
                target_description: None,
                depth_description: None,
                depth_surface:0,
            };
            if modern {
                let desc = target_description(pointer)?;
                if desc[0] != 22 || desc[6] != width || desc[7] != height {
                    return Err(
                        "Native D3D9 render target differs from requested X8R8G8B8 dimensions"
                            .into(),
                    );
                }
                device.target_description = Some(desc);
                if depth16 {
                    let (depth,depth_surface) = depth_description(pointer)?;
                    device.depth_surface=depth_surface;
                    if depth != [80, 1, 2, 0, 0, 0, width, height] {
                        return Err(
                            "Native depth attachment differs from D16 target dimensions".into()
                        );
                    }
                    device.depth_description = Some(depth);
                }
            }
            session
                .objects
                .borrow_mut()
                .graphics
                .devices
                .insert(guest, device);
            let mut reply =
                Reply::with_bytes(result as u32, destination, guest.to_le_bytes().to_vec());
            reply.writes.push(Write {
                address: guest,
                bytes: com32::D3D_DEVICE_VTABLE.to_le_bytes().to_vec(),
            });
            Ok(reply)
        }
        _ => Err("Unsupported Direct3D device service".into()),
    }
}
