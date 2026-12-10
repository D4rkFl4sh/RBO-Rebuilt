//! Source4121F0 quad submission: compiled DX9 calls, no guest instruction execution.
//! Bounded transformed XYZRHW/diffuse/specular/UV vertices; stage0 owned texture.
use super::{c_void, ptr, Reply, Request, Result, Session};
fn trace_geometry(data:&[u32]) {
    static SEEN:std::sync::Mutex<Vec<[u32;5]>>=std::sync::Mutex::new(Vec::new());
    let range=|index:usize|data.chunks_exact(8).map(|v|f32::from_bits(v[index])).fold((f32::INFINITY,f32::NEG_INFINITY),|(lo,hi),v|(lo.min(v),hi.max(v)));
    let z=range(2);let rhw=range(3);
    let key=[data.len() as u32,z.0.to_bits(),z.1.to_bits(),rhw.0.to_bits(),rhw.1.to_bits()];
    if let Ok(mut seen)=SEEN.lock() {
        if seen.len()>=64 || seen.contains(&key) {return;}
        seen.push(key);
        let alpha:Vec<_>=data.chunks_exact(8).map(|v|v[4]>>24).collect();
        eprintln!("Native draw geometry: vertices={} x={:?} y={:?} z={z:?} rhw={rhw:?} u={:?} v={:?} alpha={alpha:?}",data.len()/8,range(0),range(1),range(6),range(7));
    }
}
// Native bridge for the reviewed full-viewport clears. In particular, flag2
// clears depth without clearing color; preserve HRESULT instead of masking it.
unsafe fn clear_native(native: usize, flags: u32, color: u32, stencil:u32) -> Result<Reply> {
    if !matches!((flags,stencil),(1..=3,0)|(4,0xff)) {
        return Err("Unreviewed clear flags".into());
    }
    let f: unsafe extern "system" fn(*mut c_void,u32,*const c_void,u32,u32,f32,u32)->i32 =
        unsafe { std::mem::transmute(super::method(native, 43)) };
    // Return the native HRESULT unchanged, including a stencil clear on a
    // format without stencil. Source40F1B0 records that failure and continues.
    Ok(Reply::value(unsafe { f(native as _,0,ptr::null(),flags,color,1.0,stencil) } as u32))
}
fn device(session: &Session, object: u32) -> Result<usize> {
    let o = session.objects.borrow();
    let d = o
        .graphics
        .devices
        .get(&object)
        .ok_or("Unknown drawing device")?;
    if !d.modern {
        return Err("Only reviewed D3D9 drawing bridge supported".into());
    }
    Ok(d.pointer)
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match request {
        Request::Direct3DScene { object, begin } => {
            let native = device(session, *object)?;
            let f: unsafe extern "system" fn(*mut c_void) -> i32 =
                unsafe { std::mem::transmute(super::method(native, if *begin { 41 } else { 42 })) };
            Ok(Reply::value(unsafe { f(native as _) } as u32))
        }
        Request::Direct3DClear {
            object,
            flags,
            color,
            stencil,
        } => {
            let native = device(session, *object)?;
            unsafe { clear_native(native, *flags, *color, *stencil) }
        }
        Request::Direct3DBindTexture { object, texture } => {
            let native = device(session, *object)?;
            let t = super::draw_textures::pointer(session, *texture)?;
            let set: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                unsafe { std::mem::transmute(super::method(native, 65)) };
            let hr = unsafe { set(native as _, 0, t as _) };
            if hr >= 0 {
                let get: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                    unsafe { std::mem::transmute(super::method(native, 64)) };
                let mut actual = ptr::null_mut();
                let read = unsafe { get(native as _, 0, &mut actual) };
                let matched = actual as usize == t;
                if !actual.is_null() {
                    unsafe {
                        super::release(actual as usize);
                    }
                }
                if read < 0 || !matched {
                    return Err("Native texture binding readback differs".into());
                }
            }
            Ok(Reply::value(hr as u32))
        }
        Request::Direct3DIndexedQuad { object, vertices } | Request::Direct3DIndexedTriangle { object, vertices } => {
            let triangle=matches!(request,Request::Direct3DIndexedTriangle{..});
            let count=if triangle {3}else{4};
            let native = device(session, *object)?;
            if vertices.len() != count*32 {
                return Err("Unexpected transformed vertex count".into());
            }
            let mut data = [0u32; 32];
            for (out, bytes) in data.iter_mut().zip(vertices.chunks_exact(4)) {
                *out = u32::from_le_bytes(bytes.try_into().unwrap());
            }
            for v in data[..count*8].chunks_exact(8) {
                if [0, 1, 2, 3, 6, 7]
                    .iter()
                    .any(|i| !f32::from_bits(v[*i]).is_finite())
                    || f32::from_bits(v[3]) <= 0.0
                {
                    return Err("Unreviewed nonfinite/invalid transformed vertex".into());
                }
            }
            trace_geometry(&data[..count*8]);
            let fvf: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                unsafe { std::mem::transmute(super::method(native, 89)) };
            let hr = unsafe { fvf(native as _, 0x1c4) };
            if hr < 0 {
                return Ok(Reply::value(hr as u32));
            }
            let get: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                unsafe { std::mem::transmute(super::method(native, 90)) };
            let mut actual = 0;
            let read = unsafe { get(native as _, &mut actual) };
            if read < 0 || actual != 0x1c4 {
                return Err("Native FVF readback differs".into());
            }
            let indices = [0u16, 1, 2, 3];
            let draw: unsafe extern "system" fn(
                *mut c_void,
                u32,
                u32,
                u32,
                u32,
                *const u16,
                u32,
                *const u32,
                u32,
            ) -> i32 = unsafe { std::mem::transmute(super::method(native, 84)) };
            Ok(Reply::value(unsafe {
                draw(
                    native as _,
                    if triangle {4}else{5},
                    0,
                    count as u32,
                    if triangle {1}else{2},
                    indices.as_ptr(),
                    101,
                    data.as_ptr(),
                    32,
                )
            } as u32))
        }
        _ => Err("Unsupported bounded drawing request".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[repr(C)]
    struct Fake { table:*const usize, calls:u32, flags:u32, color:u32, stencil:u32, result:i32 }
    unsafe extern "system" fn clear(p:*mut c_void,count:u32,rects:*const c_void,flags:u32,color:u32,z:f32,stencil:u32)->i32 {
        assert_eq!(count,0);assert!(rects.is_null());assert_eq!(z.to_bits(),0x3f800000);
        let state=unsafe { &mut *(p as *mut Fake) };
        state.calls+=1;state.flags=flags;state.color=color;state.stencil=stencil;state.result
    }
    #[test]
    fn depth_clear_bridge_preserves_flags_and_hresult_without_native_graphics() {
        let mut table=[0usize;44];table[43]=clear as *const () as usize;
        let mut fake=Fake{table:table.as_ptr(),calls:0,flags:0,color:0,stencil:0,result:0};
        for (flags,stencil) in [(1,0),(2,0),(3,0),(4,0xff)] {
            for result in [0,0x8876086cu32 as i32] {
                fake.result=result;
                let reply=unsafe { clear_native(&mut fake as *mut Fake as usize,flags,0x12345678,stencil) }.unwrap();
                assert_eq!(reply.value,result as u32);assert_eq!((fake.flags,fake.color,fake.stencil),(flags,0x12345678,stencil));
            }
        }
        assert_eq!(fake.calls,8);
        for bad in [0,4,5,6,7,u32::MAX] {
            assert!(unsafe { clear_native(&mut fake as *mut Fake as usize,bad,0,0) }.is_err());
        }
        assert_eq!(fake.calls,8);
    }
}
