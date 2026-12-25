//! Group: bounded legacy texture surface facade over a real D3D9 managed
//! texture. This host's x64 DirectDraw returns E_NOINTERFACE for texture surfaces.
//! Own descriptors project native dimensions/format; no native pitch/pointer is
//! advertised without Lock. Checked full texture Lock/Unlock only; no drawing.
use super::{c_void, ptr, Reply, Request, Result, Session};
use rbo_runtime::{com32, services::Write};
pub(super) struct Texture {
    pointer: usize,
    descriptor: Vec<u8>,
    locked: Option<TextureLock>,
    last_upload: Option<(u32, String)>,
}
impl Texture {
    pub(super) fn has_lock(&self) -> bool { self.locked.is_some() }
    pub(super) fn release_owned(&mut self) -> u32 {
        if self.pointer == 0 {
            return 0;
        }
        self.retire_lock();
        let count = unsafe { super::release(self.pointer) };
        self.pointer = 0;
        count
    }
}
impl Drop for Texture {
    fn drop(&mut self) {
        self.retire_lock();
        if self.pointer != 0 {
            unsafe {
                super::release(self.pointer);
            }
        }
    }
}
// Source4141B0/414240. Pointer never leaves host; mapped bytes use checked32.
struct TextureLock {
    pointer: usize,
    bytes: u32,
    machine: rbo_runtime::shared::SharedMachine,
}
#[repr(C)]
struct LockedRect {
    pitch: i32,
    pixels: *mut c_void,
}
unsafe fn unlock_native(pointer: usize) -> i32 {
    let f: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
        unsafe { std::mem::transmute(super::method(pointer, 20)) };
    unsafe { f(pointer as _, 0) }
}
impl Texture {
    fn retire_lock(&mut self) {
        if let Some(lock) = self.locked.take() {
            let _ = unsafe { unlock_native(self.pointer) };
            if let Ok(mut m) = lock.machine.try_borrow_mut() {
                let _ = m.memory.unmap_texture_lock(lock.bytes);
            }
        }
    }
}
fn format(pixel: &[u8]) -> Option<u32> {
    for (id, flags, bits, r, g, b, a) in [
        (21, 0x41, 32, 0xff0000, 0xff00, 0xff, 0xff000000),
        (22, 0x40, 32, 0xff0000, 0xff00, 0xff, 0),
        (23, 0x40, 16, 0xf800, 0x7e0, 0x1f, 0),
        (24, 0x40, 16, 0x7c00, 0x3e0, 0x1f, 0),
        (25, 0x41, 16, 0x7c00, 0x3e0, 0x1f, 0x8000),
        (26, 0x41, 16, 0xf00, 0xf0, 0xf, 0xf000),
    ] {
        let expected = [32u32, flags, 0, bits, r, g, b, a]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        if pixel == expected {
            return Some(id);
        }
    }
    None
}
pub(super) fn validate_descriptor(descriptor: &[u8]) -> Result<(u32, u32, u32, Vec<u8>)> {
    if descriptor.len() != 124 {
        return Err("Invalid texture surface descriptor size".into());
    }
    let word = |offset| u32::from_le_bytes(descriptor[offset..offset + 4].try_into().unwrap());
    let (width, height) = (word(12), word(8));
    let id = format(&descriptor[72..104]).ok_or("Unsupported RGB texture pixel format")?;
    let mut expected = vec![0u8; 124];
    for (offset, value) in [
        (0, 124),
        (4, 0x101007),
        (8, height),
        (12, width),
        (104, 0x1000),
        (108, word(108)),
    ] {
        expected[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    expected[72..104].copy_from_slice(&descriptor[72..104]);
    if descriptor != expected
        || !matches!(word(108), 0 | 16)
        || width == 0
        || height == 0
        || width > 4096
        || height > 4096
    {
        return Err("Texture surface outside one-level managed RGB contract".into());
    }
    Ok((width, height, id, expected))
}
pub(super) fn create(
    session: &Session,
    object: u32,
    descriptor: &[u8],
    destination: u32,
) -> Result<Reply> {
    super::pointer(session, object)?; // Parent must still be a live own DD object.
    let (width, height, id, expected) = validate_descriptor(descriptor)?;
    let device = {
        let objects = session.objects.borrow();
        let devices = &objects.graphics.devices;
        if devices.len() != 1 {
            return Err("Texture facade requires one selected native device".into());
        }
        let device = devices.values().next().ok_or("Missing texture device")?;
        if !device.modern {
            return Err("Texture facade requires D3D9 backend".into());
        }
        device.pointer
    };
    type Create = unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        *mut *mut c_void,
        *mut c_void,
    ) -> i32;
    let create: Create = unsafe { std::mem::transmute(super::method(device, 23)) };
    let mut pointer = ptr::null_mut();
    let result = unsafe {
        create(
            device as _,
            width,
            height,
            1,
            0,
            id,
            1,
            &mut pointer,
            ptr::null_mut(),
        )
    };
    if result < 0 {
        if !pointer.is_null() {
            unsafe {
                super::release(pointer as usize);
            }
        }
        return Ok(Reply::with_bytes(
            result as u32,
            destination,
            0u32.to_le_bytes().to_vec(),
        ));
    }
    if pointer.is_null() {
        return Err("CreateTexture succeeded with NULL".into());
    }
    let mut texture = Texture {
        pointer: pointer as usize,
        descriptor: expected,
        locked: None,
        last_upload: None,
    };
    type Desc = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> i32;
    let get: Desc = unsafe { std::mem::transmute(super::method(texture.pointer, 17)) };
    let mut actual = [0u32; 8];
    let described = unsafe { get(pointer, 0, actual.as_mut_ptr()) };
    if described < 0 || actual[0] != id || actual[6] != width || actual[7] != height {
        return Err(format!(
            "Native texture description mismatch/failure {described:08x}"
        ));
    }
    // DDSD_PITCH deliberately absent: GetLevelDesc supplies dimensions and
    // format, never a usable lock pitch/address. Preserve declared source caps.
    texture.descriptor[4..8].copy_from_slice(&0x101007u32.to_le_bytes());
    let guest = super::super::reserve_com_object(session)?;
    {
        let mut objects = session.objects.borrow_mut();
        objects.graphics.texture_creations.push((guest, id, actual));
        objects.graphics.textures.insert(guest, texture);
    }
    let mut reply = Reply::with_bytes(result as u32, destination, guest.to_le_bytes().to_vec());
    reply.writes.push(Write {
        address: guest,
        bytes: com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
    });
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texture_sha(s: &Session) -> String {
        let m = s.machine.borrow();
        m.memory
            .texture_lock_bytes()
            .map(rbo_runtime::image::digest)
            .unwrap_or_default()
    }
    #[test]
    fn native_lock_shadow_upload_roundtrip_padding_rejection_and_abort_cleanup() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WS_OVERLAPPEDWINDOW,
        };
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                windows_sys::w!("RBO own texture lock test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                128,
                128,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        let adapter = super::super::d3d9_adapter::Adapter::legacy_d3d9_reference().unwrap();
        let (hr, device) = adapter.create_device(hwnd, 128, 128, false).unwrap();
        assert_eq!(hr, 0);
        let s = super::super::tests::session();
        type Create = unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            *mut *mut c_void,
            *mut c_void,
        ) -> i32;
        let create: Create = unsafe { std::mem::transmute(super::super::method(device, 23)) };
        let mut texture = ptr::null_mut();
        assert_eq!(
            unsafe {
                create(
                    device as _,
                    7,
                    5,
                    1,
                    0,
                    25,
                    1,
                    &mut texture,
                    ptr::null_mut(),
                )
            },
            0
        );
        let mut d = vec![0u8; 124];
        for (offset, value) in [(0, 124u32), (4, 0x101007), (8, 5), (12, 7), (84, 16)] {
            d[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let object = 0x76000000;
        let destination = rbo_runtime::machine::STACK_BASE;
        s.objects.borrow_mut().graphics.textures.insert(
            object,
            Texture {
                pointer: texture as usize,
                descriptor: d,
                locked: None,
                last_upload: None,
            },
        );
        let baseline = s.machine.borrow().memory.mapped_bytes();
        assert!(invoke(
            &s,
            &Request::DrawSurfaceUnlock {
                object,
                sha256: texture_sha(&s)
            }
        )
        .is_err());
        assert!(invoke(
            &s,
            &Request::DrawSurfaceLock {
                object,
                destination,
                flags: 0
            }
        )
        .is_err());
        let reply = invoke(
            &s,
            &Request::DrawSurfaceLock {
                object,
                destination,
                flags: 0x4800,
            },
        )
        .unwrap();
        assert_eq!(reply.value, 0);
        let desc = &reply.writes[0].bytes;
        let pitch = u32::from_le_bytes(desc[16..20].try_into().unwrap()) as usize;
        assert!(pitch >= 14);
        assert_eq!(
            u32::from_le_bytes(desc[36..40].try_into().unwrap()),
            rbo_runtime::memory::TEXTURE_LOCK_SHADOW
        );
        let original = s
            .machine
            .borrow()
            .memory
            .read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, pitch * 5)
            .unwrap()
            .to_vec();
        assert!(invoke(
            &s,
            &Request::DrawSurfaceLock {
                object,
                destination,
                flags: 0x4800
            }
        )
        .is_err());
        assert!(invoke(&s, &Request::DrawSurfaceRelease { object }).is_err());
        {
            let mut m = s.machine.borrow_mut();
            for y in 0..5 {
                for x in 0..14 {
                    m.memory
                        .write8(
                            rbo_runtime::memory::TEXTURE_LOCK_SHADOW + (y * pitch + x) as u32,
                            (y * 37 + x * 11 + 19) as u8,
                        )
                        .unwrap();
                }
            }
        }
        assert_eq!(
            invoke(
                &s,
                &Request::DrawSurfaceUnlock {
                    object,
                    sha256: texture_sha(&s)
                }
            )
            .unwrap()
            .value,
            0
        );
        assert_eq!(s.machine.borrow().memory.mapped_bytes(), baseline);
        assert!(s
            .machine
            .borrow()
            .memory
            .read8(rbo_runtime::memory::TEXTURE_LOCK_SHADOW)
            .is_err());
        invoke(
            &s,
            &Request::DrawSurfaceLock {
                object,
                destination,
                flags: 0x4800,
            },
        )
        .unwrap();
        {
            let m = s.machine.borrow();
            let bytes = m
                .memory
                .read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, pitch * 5)
                .unwrap();
            for y in 0..5 {
                for x in 0..pitch {
                    assert_eq!(
                        bytes[y * pitch + x],
                        if x < 14 {
                            (y * 37 + x * 11 + 19) as u8
                        } else {
                            original[y * pitch + x]
                        }
                    );
                }
            }
        }
        // Abort/host-owned cleanup must expire the shadow before VM extraction.
        let mut owned = s
            .objects
            .borrow_mut()
            .graphics
            .textures
            .remove(&object)
            .unwrap();
        assert_eq!(owned.release_owned(), 0);
        drop(owned);
        assert_eq!(s.machine.borrow().memory.mapped_bytes(), baseline);
        drop(s);
        assert_eq!(unsafe { super::super::release(device) }, 0);
        drop(adapter);
        assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
    }
    #[test]
    fn texture_descriptor_rejects_pointer_pitch_unknown_caps_stage_and_unsupported_format() {
        let mut d = vec![0u8; 124];
        for (offset, value) in [
            (0, 124u32),
            (4, 0x101007),
            (8, 256),
            (12, 256),
            (104, 0x1000),
            (108, 16),
        ] {
            d[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (i, value) in [32u32, 0x41, 0, 16, 0x7c00, 0x3e0, 0x1f, 0x8000]
            .iter()
            .enumerate()
        {
            d[72 + i * 4..76 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
        let (w, h, id, _) = validate_descriptor(&d).unwrap();
        assert_eq!((w, h, id), (256, 256, 25));
        for offset in [16, 36, 68, 76, 112, 116, 120] {
            let mut invalid = d.clone();
            invalid[offset] ^= 1;
            assert!(validate_descriptor(&invalid).is_err(), "offset{offset}");
        }
        for (offset, value) in [(8, 0u32), (12, 4097), (104, 0x3000), (108, 32)] {
            let mut invalid = d.clone();
            invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(validate_descriptor(&invalid).is_err());
        }
        assert!(validate_descriptor(&d[..123]).is_err());
    }
}
/// Exact color-fill0 on an owned managed texture, including zero alpha. No fake
/// surface success: native Lock/Unlock and dimensions/pitch are checked.
pub(super) fn clear_black(session: &Session, object:u32) -> Result<Reply> {
    let (native,width,height,bpp)={
        let o=session.objects.borrow();
        let t=o.graphics.textures.get(&object).ok_or("Black fill texture missing")?;
        if t.locked.is_some(){return Err("Cannot black-fill locked texture".into());}
        let word=|i|u32::from_le_bytes(t.descriptor[i..i+4].try_into().unwrap());
        (t.pointer,word(12),word(8),word(84)/8)
    };
    let lock:unsafe extern "system" fn(*mut c_void,u32,*mut LockedRect,*const c_void,u32)->i32=
        unsafe{std::mem::transmute(super::method(native,19))};
    let mut rect=LockedRect{pitch:0,pixels:ptr::null_mut()};
    let hr=unsafe{lock(native as _,0,&mut rect,ptr::null(),0)};
    if hr<0{return Ok(Reply::value(hr as u32));}
    let span=(rect.pitch as u32).checked_mul(height);
    if rect.pixels.is_null() || rect.pitch<=0 || (rect.pitch as u32) < width.saturating_mul(bpp)
        || span.is_none_or(|n|n as usize > rbo_runtime::memory::MAX_TEXTURE_LOCK_BYTES){
        let _=unsafe{unlock_native(native)};
        return Err("Invalid black-fill texture span".into());
    }
    // Only active pixels, not native row padding, have source color-fill semantics.
    for y in 0..height {unsafe{std::ptr::write_bytes(rect.pixels.cast::<u8>().add(y as usize*rect.pitch as usize),0,(width*bpp) as usize)}}
    let hr=unsafe{unlock_native(native)};
    if hr>=0{session.objects.borrow_mut().graphics.textures.get_mut(&object).ok_or("Black fill texture lost")?.last_upload=None;}
    Ok(Reply::value(hr as u32))
}
pub(super) fn pointer(session: &Session, object: u32) -> Result<usize> {
    session
        .objects
        .borrow()
        .graphics
        .textures
        .get(&object)
        .map(|t| t.pointer)
        .ok_or("Unknown/released texture binding".into())
}

#[cfg(test)]
mod black_fill_contract_tests {
    use super::*;
    #[repr(C)]
    struct FakeTexture { table:*const usize, pixels:[u8;64], pitch:i32, lock_result:i32, locks:u32, unlocks:u32 }
    unsafe extern "system" fn lock(p:*mut c_void,_level:u32,rect:*mut LockedRect,_region:*const c_void,_flags:u32)->i32 {
        let t=unsafe{&mut *p.cast::<FakeTexture>()};t.locks+=1;
        if t.lock_result<0{return t.lock_result;}
        unsafe{*rect=LockedRect{pitch:t.pitch,pixels:t.pixels.as_mut_ptr().cast()};}0
    }
    unsafe extern "system" fn unlock(p:*mut c_void,_level:u32)->i32 {
        let t=unsafe{&mut *p.cast::<FakeTexture>()};t.unlocks+=1;0
    }
    #[test]
    fn texture_black_fill_checks_hresult_and_preserves_padding_without_window() {
        let s=super::super::tests::session();
        let mut table=[0usize;21];table[19]=lock as *const () as usize;table[20]=unlock as *const () as usize;
        let mut native=FakeTexture{table:table.as_ptr(),pixels:[0xa5;64],pitch:16,lock_result:0,locks:0,unlocks:0};
        let object=0x76000000;
        let mut desc=vec![0u8;124];
        for (at,value) in [(8,2u32),(12,3),(84,16)]{desc[at..at+4].copy_from_slice(&value.to_le_bytes());}
        s.objects.borrow_mut().graphics.textures.insert(object,Texture{pointer:(&mut native as *mut FakeTexture) as usize,descriptor:desc,locked:None,last_upload:None});
        let result=(||->Result<()>{
            assert_eq!(clear_black(&s,object)?.value,0);
            assert_eq!(&native.pixels[..6],&[0;6]);assert_eq!(&native.pixels[16..22],&[0;6]);
            assert!(native.pixels[6..16].iter().all(|&b|b==0xa5));assert!(native.pixels[22..].iter().all(|&b|b==0xa5));
            assert_eq!((native.locks,native.unlocks),(1,1));
            native.pitch=0;assert!(clear_black(&s,object).is_err());assert_eq!(native.unlocks,2);
            native.lock_result=-1;assert_eq!(clear_black(&s,object)?.value,u32::MAX);assert_eq!(native.unlocks,2);
            Ok(())
        })();
        // Fake interface is stack-owned, not a native COM reference to Release.
        s.objects.borrow_mut().graphics.textures.remove(&object).unwrap().pointer=0;
        result.unwrap();
    }
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::DrawSurfaceLock {
            object,
            destination,
            flags,
        } => {
            if flags != 0x4800 {
                return Err("Unreviewed texture Lock flags".into());
            }
            let (native, mut descriptor) = {
                let objects = session.objects.borrow();
                let t = objects
                    .graphics
                    .textures
                    .get(&object)
                    .ok_or("Only owned D3D9 texture Lock implemented")?;
                if t.locked.is_some() {
                    return Err("Texture already locked".into());
                }
                (t.pointer, t.descriptor.clone())
            };
            session
                .machine
                .borrow()
                .memory
                .validate_write(destination, 124)?;
            let lock: unsafe extern "system" fn(
                *mut c_void,
                u32,
                *mut LockedRect,
                *const c_void,
                u32,
            ) -> i32 = unsafe { std::mem::transmute(super::method(native, 19)) };
            let mut rect = LockedRect {
                pitch: 0,
                pixels: ptr::null_mut(),
            };
            let result = unsafe { lock(native as _, 0, &mut rect, ptr::null(), flags) };
            if result < 0 {
                return Ok(Reply::value(result as u32));
            }
            let height = u32::from_le_bytes(descriptor[8..12].try_into().unwrap());
            let width = u32::from_le_bytes(descriptor[12..16].try_into().unwrap());
            let bpp = u32::from_le_bytes(descriptor[84..88].try_into().unwrap()) / 8;
            let bytes = (rect.pitch as u32)
                .checked_mul(height)
                .filter(|n| *n > 0 && *n as usize <= rbo_runtime::memory::MAX_TEXTURE_LOCK_BYTES);
            if rect.pixels.is_null()
                || rect.pitch <= 0
                || (rect.pitch as u32) < width * bpp
                || bytes.is_none()
            {
                let _ = unsafe { unlock_native(native) };
                return Err("Invalid native texture Lock span".into());
            }
            let bytes = bytes.unwrap();
            // SDK-owned successful full-level mapping; include padding so native
            // pitch remains exact. No VM/RefCell borrow crosses either API call.
            let shadow =
                unsafe { std::slice::from_raw_parts(rect.pixels.cast::<u8>(), bytes as usize) };
            let mapped = { session.machine.borrow_mut().memory.map_texture_lock(shadow) };
            if let Err(error) = mapped {
                let _ = unsafe { unlock_native(native) };
                return Err(error);
            }
            descriptor[4..8].copy_from_slice(&(0x10100fu32 | 0x800).to_le_bytes());
            descriptor[16..20].copy_from_slice(&(rect.pitch as u32).to_le_bytes());
            descriptor[36..40]
                .copy_from_slice(&rbo_runtime::memory::TEXTURE_LOCK_SHADOW.to_le_bytes());
            session
                .objects
                .borrow_mut()
                .graphics
                .textures
                .get_mut(&object)
                .ok_or("Texture lost during Lock")?
                .locked = Some(TextureLock {
                pointer: rect.pixels as usize,
                bytes,
                machine: session.machine.clone(),
            });
            let mut reply = Reply::with_bytes(result as u32, destination, descriptor);
            // Local bounded trace also seeds the independent checked x86 replay.
            reply.writes.push(Write {
                address: rbo_runtime::memory::TEXTURE_LOCK_SHADOW,
                bytes: shadow.to_vec(),
            });
            Ok(reply)
        }
        Request::DrawSurfaceUnlock { object, ref sha256 } => {
            let (native, pointer, bytes) = {
                let objects = session.objects.borrow();
                let t = objects
                    .graphics
                    .textures
                    .get(&object)
                    .ok_or("Unknown texture Unlock")?;
                let l = t.locked.as_ref().ok_or("Texture not locked")?;
                (t.pointer, l.pointer, l.bytes)
            };
            let shadow = session
                .machine
                .borrow()
                .memory
                .read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, bytes as usize)?
                .to_vec();
            if &rbo_runtime::image::digest(&shadow) != sha256 {
                return Err("Texture Unlock data changed across boundary".into());
            }
            unsafe {
                std::ptr::copy_nonoverlapping(shadow.as_ptr(), pointer as *mut u8, bytes as usize);
            }
            let result = unsafe { unlock_native(native) };
            if result >= 0 {
                session
                    .objects
                    .borrow_mut()
                    .graphics
                    .textures
                    .get_mut(&object)
                    .ok_or("Texture lost during upload recording")?
                    .last_upload = Some((bytes, sha256.clone()));
                session
                    .machine
                    .borrow_mut()
                    .memory
                    .unmap_texture_lock(bytes)?;
                session
                    .objects
                    .borrow_mut()
                    .graphics
                    .textures
                    .get_mut(&object)
                    .ok_or("Texture lost during Unlock")?
                    .locked = None;
            }
            Ok(Reply::value(result as u32))
        }
        Request::DrawSurfaceGetDesc {
            object,
            destination,
        } => {
            let objects = session.objects.borrow();
            let texture = objects
                .graphics
                .textures
                .get(&object)
                .ok_or("Unknown/released texture surface")?;
            Ok(Reply::with_bytes(
                0,
                destination,
                texture.descriptor.clone(),
            ))
        }
        Request::DrawSurfaceRelease { object } => {
            if session
                .objects
                .borrow()
                .graphics
                .textures
                .get(&object)
                .ok_or("Unknown texture Release")?
                .locked
                .is_some()
            {
                return Err("Cannot release a locked texture through guest API".into());
            }
            let mut texture = session
                .objects
                .borrow_mut()
                .graphics
                .textures
                .remove(&object)
                .ok_or("Unknown/released texture surface")?;
            let count = unsafe { super::release(texture.pointer) };
            texture.pointer = 0; // Ordinary Drop still frees the owned descriptor.
            Ok(Reply::value(count))
        }
        _ => Err("Texture surface operation not implemented".into()),
    }
}

/// Host-only bounded probe at the completed upload cut. No guest effects,
/// no frame presentation, no borrow across native APIs; only digest leaves host.
pub(super) fn uploaded_readbacks(session: &Session) -> Result<Vec<(u32, u32, String, bool)>> {
    let candidates = {
        let objects = session.objects.borrow();
        objects
            .graphics
            .textures
            .iter()
            .filter_map(|(id, t)| {
                t.last_upload
                    .as_ref()
                    .map(|u| (*id, t.pointer, t.descriptor.clone(), u.clone()))
            })
            .collect::<Vec<_>>()
    };
    let mut records = vec![];
    for (object, native, descriptor, (expected_len, expected_sha)) in candidates {
        let lock: unsafe extern "system" fn(
            *mut c_void,
            u32,
            *mut LockedRect,
            *const c_void,
            u32,
        ) -> i32 = unsafe { std::mem::transmute(super::method(native, 19)) };
        let mut rect = LockedRect {
            pitch: 0,
            pixels: ptr::null_mut(),
        };
        let hr = unsafe { lock(native as _, 0, &mut rect, ptr::null(), 0x10) };
        if hr < 0 {
            return Err(format!("Texture diagnostic read Lock failed {hr:08X}").into());
        }
        let height = u32::from_le_bytes(descriptor[8..12].try_into().unwrap());
        let bytes = if rect.pitch > 0 {
            (rect.pitch as u32).checked_mul(height)
        } else {
            None
        };
        let valid = bytes.filter(|v| {
            *v > 0
                && *v as usize <= rbo_runtime::memory::MAX_TEXTURE_LOCK_BYTES
                && !rect.pixels.is_null()
        });
        let sha = valid.map(|len| {
            rbo_runtime::image::digest(unsafe {
                std::slice::from_raw_parts(rect.pixels.cast::<u8>(), len as usize)
            })
        });
        let unlocked = unsafe { unlock_native(native) };
        if unlocked < 0 {
            return Err(format!("Texture diagnostic read Unlock failed {unlocked:08X}").into());
        }
        let sha = sha.ok_or("Invalid texture diagnostic read span")?;
        records.push((
            object,
            rect.pitch as u32,
            sha.clone(),
            bytes == Some(expected_len) && sha == expected_sha,
        ));
    }
    Ok(records)
}
