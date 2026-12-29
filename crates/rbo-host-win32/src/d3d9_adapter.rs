//! Experimental D3D7 enumeration facade backed by a real system D3D9 HAL.
//! This is a platform replacement, not a claim that native QI succeeded. Only
//! verified capability selectors are exposed; device/surface rendering pending.
use super::{c_void, Result};
use std::ptr;
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExA, LOAD_LIBRARY_SEARCH_SYSTEM32},
};
pub(super) struct Adapter {
    module: usize,
    object: usize,
    pub caps: [u32; 76],
    pub(super) vulkan:Option<std::rc::Rc<std::cell::RefCell<rbo_render_vulkan::modern::Renderer>>>,
}
impl Drop for Adapter {
    fn drop(&mut self) {
        if self.object != 0 {
            unsafe {
                super::release(self.object);
            }
        }
        if self.module != 0 {
            unsafe {
                FreeLibrary(self.module as _);
            }
        }
    }
}
impl Adapter {
    pub(super) fn release_root(&mut self) -> u32 {
        if self.object == 0 {
            return 0;
        }
        let count = unsafe { super::release(self.object) };
        self.object = 0;
        count
    }
    /// Bounded RGB texture candidates, individually queried from the native HAL.
    /// No indexed/compressed/FourCC format is advertised by this initial bridge.
    pub(super) fn texture_formats(&self) -> Result<Vec<[u8; 32]>> {
        type Check = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> i32;
        let check: Option<Check> = if self.vulkan.is_some(){None}else{Some(unsafe { std::mem::transmute(super::method(self.object, 10)) })};
        let mut formats = Vec::new();
        for (format, flags, bits, r, g, b, a) in [
            (21, 0x41, 32, 0xff0000, 0xff00, 0xff, 0xff000000),
            (22, 0x40, 32, 0xff0000, 0xff00, 0xff, 0),
            (23, 0x40, 16, 0xf800, 0x7e0, 0x1f, 0),
            (24, 0x40, 16, 0x7c00, 0x3e0, 0x1f, 0),
            (25, 0x41, 16, 0x7c00, 0x3e0, 0x1f, 0x8000),
            (26, 0x41, 16, 0xf00, 0xf0, 0xf, 0xf000),
        ] {
            // AdapterFmtX8R8G8B8, usage0, D3DRTYPE_TEXTURE=3.
            let result = if let Some(check)=check {unsafe { check(self.object as _, 0, 1, 22, 0, 3, format) }}else{0};
            if result as u32 == 0x8876086a {
                continue;
            }
            if result < 0 {
                return Err(format!("D3D9 texture query failed {result:08x}"));
            }
            let mut bytes = [0u8; 32];
            for (i, v) in [32u32, flags, 0, bits, r, g, b, a].iter().enumerate() {
                bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            formats.push(bytes);
        }
        Ok(formats)
    }
    /// Create a real windowed HAL render target. D3D9 owns its own backbuffer;
    /// copying/presenting it to the DirectDraw target is a separate pending step.
    pub(super) fn create_device(
        &self,
        window: windows_sys::Win32::Foundation::HWND,
        width: u32,
        height: u32,
        depth16: bool,
    ) -> Result<(i32, usize)> {
        if window.is_null()
            || width == 0
            || height == 0
            || width > self.caps[22]
            || height > self.caps[23]
        {
            return Err("Invalid/bounded D3D9 target dimensions".into());
        }
        if depth16 && self.depth16()?.is_none() {
            return Err("Requested D16 attachment is not supported by the native HAL".into());
        }
        let mut parameters = Present {
            width,
            height,
            format: 22,
            count: 1,
            multisample: 0,
            quality: 0,
            // Windowed legacy Blt preserves its source surface; COPY does too.
            swap: 3,
            window,
            windowed: 1,
            auto_depth: i32::from(depth16),
            depth_format: if depth16 { 80 } else { 0 },
            flags: 0,
            refresh: 0,
            // D3DPRESENT_INTERVAL_IMMEDIATE, if advertised by the HAL.
            interval: if self.caps[5] & 0x80000000 != 0 { 0x80000000 } else { 0 },
        };
        type Create = unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            windows_sys::Win32::Foundation::HWND,
            u32,
            *mut Present,
            *mut *mut c_void,
        ) -> i32;
        let create: Create = unsafe { std::mem::transmute(super::method(self.object, 16)) };
        let mut device = ptr::null_mut();
        // D3DCREATE_SOFTWARE_VERTEXPROCESSING. No implicit window/fullscreen switch,
        // source code or native guest pointer. Auto depth is enabled only for a
        // source attachment whose D16 format was checked with both native APIs.
        let result = unsafe {
            create(
                self.object as _,
                0,
                1,
                window,
                0x20,
                &mut parameters,
                &mut device,
            )
        };
        if result < 0 {
            if !device.is_null() {
                unsafe {
                    super::release(device as usize);
                }
            }
            return Ok((result, 0));
        }
        if device.is_null() {
            return Err("D3D9 CreateDevice succeeded with NULL".into());
        }
        Ok((result, device as usize))
    }
    /// Advertise D16 only after both native checks pass for our verified HAL,
    /// X8R8G8B8 windowed target. This does not create a depth surface/device.
    pub(super) fn depth16(&self) -> Result<Option<[u8; 32]>> {
        if self.vulkan.is_some(){let mut b=[0;32];for(i,v) in [32u32,0x400,0,16,0,0xffff,0,0].iter().enumerate(){b[i*4..i*4+4].copy_from_slice(&v.to_le_bytes());}return Ok(Some(b));}
        type Format = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> i32;
        type Match = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, u32) -> i32;
        let format: Format = unsafe { std::mem::transmute(super::method(self.object, 10)) };
        let matches: Match = unsafe { std::mem::transmute(super::method(self.object, 12)) };
        // D3DFMT_D16=80, DEPTHSTENCIL=2, D3DRTYPE_SURFACE=1.
        let supported = unsafe { format(self.object as _, 0, 1, 22, 2, 1, 80) };
        let compatible = unsafe { matches(self.object as _, 0, 1, 22, 22, 80) };
        // D3DERR_NOTAVAILABLE is an ordinary unsupported capability. Other errors
        // remain visible; never turn an invalid native call into empty success.
        for result in [supported, compatible] {
            if result < 0 && result as u32 != 0x8876086a {
                return Err(format!("D3D9 depth query failed {result:08x}"));
            }
        }
        if supported < 0 || compatible < 0 {
            return Ok(None);
        }
        let mut bytes = [0u8; 32];
        for (i, value) in [32u32, 0x400, 0, 16, 0, 0xffff, 0, 0].iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        Ok(Some(bytes))
    }
    pub(super) fn new() -> Result<Self> {
        let started = std::time::Instant::now();
        let selected=std::env::var("RBO_RENDER_API").unwrap_or_else(|_|"vulkan".into());
        if !use_vulkan(&selected)? {
            let adapter=Self::legacy_d3d9_reference()?;
            eprintln!("RBO renderer backend: Direct3D9 HAL; experimental legacy640x480 windowed rendering");
            eprintln!("RBO_METRIC startup renderer_init_ms={:.3}", started.elapsed().as_secs_f64() * 1000.0);
            return Ok(adapter);
        }
        use rbo_render_vulkan::modern::{GpuPreference, Renderer};
        let preference = match std::env::var("RBO_GPU_PREFERENCE").as_deref() {
            Ok("integrated") => GpuPreference::Integrated,
            Ok("dedicated") => GpuPreference::Dedicated,
            Ok(value) => value.split_once(':').and_then(|(vendor, device)| {
                Some(GpuPreference::Device {
                    vendor: u32::from_str_radix(vendor, 16).ok()?,
                    device: u32::from_str_radix(device, 16).ok()?,
                })
            }).unwrap_or_default(),
            _ => GpuPreference::Automatic,
        };
        let renderer = Renderer::with_gpu_preference(&selected, preference)?;
        if !renderer.supports_depth16(){return Err("Native graphics D16 attachment unavailable".into());}
        let max=renderer.maximum_texture_size();let mut caps=[0;76];caps[7]=0x90000;caps[15]=1;caps[22]=max;caps[23]=max;
        if std::env::var_os("RBO_PRIVATE_DIAGNOSTICS").as_deref() == Some(std::ffi::OsStr::new("1")) {
            eprintln!("RBO renderer backend: {}", renderer.api_label());
        } else {
            eprintln!("RBO renderer backend: {}; GPU={}; D3D9 rendering disabled",renderer.api_label(),renderer.name);
        }
        eprintln!("RBO_METRIC startup renderer_init_ms={:.3}", started.elapsed().as_secs_f64() * 1000.0);
        Ok(Self{module:0,object:0,caps,vulkan:Some(std::rc::Rc::new(std::cell::RefCell::new(renderer)))})
    }
    #[allow(dead_code)]
    pub(super) fn legacy_d3d9_reference() -> Result<Self> {
        let module = unsafe {
            LoadLibraryExA(
                c"d3d9.dll".as_ptr().cast(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if module.is_null() {
            return Err("System Direct3D9 unavailable".into());
        }
        let mut adapter = Self {
            module: module as usize,
            object: 0,
            caps: [0; 76],
            vulkan:None,
        };
        let address = unsafe { GetProcAddress(module, c"Direct3DCreate9".as_ptr().cast()) }
            .ok_or("Direct3DCreate9 export unavailable")?;
        let create: unsafe extern "system" fn(u32) -> *mut c_void =
            unsafe { std::mem::transmute(address) };
        // SDK version32, native interface. No source DLL, memory/code or pointers.
        let object = unsafe { create(32) };
        if object.is_null() {
            return Err("Direct3DCreate9 returned NULL".into());
        }
        adapter.object = object as usize;
        type Caps = unsafe extern "system" fn(*mut c_void, u32, u32, *mut u32) -> i32;
        let caps: Caps = unsafe { std::mem::transmute(super::method(adapter.object, 14)) };
        // D3DCAPS9 contains76 DWORD-sized values, size304/align4 verified SDK.
        let result = unsafe { caps(object, 0, 1, adapter.caps.as_mut_ptr()) };
        if result < 0 {
            return Err(format!("D3D9 HAL caps failed {result:08x}"));
        }
        let mut mode = [0u32; 4];
        type Mode = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> i32;
        let get: Mode = unsafe { std::mem::transmute(super::method(adapter.object, 8)) };
        let result = unsafe { get(object, 0, mode.as_mut_ptr()) };
        if result < 0 || mode[3] != 22 {
            return Err("D3D9 adapter currently requires X8R8G8B8 desktop".into());
        }
        type Check = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, i32) -> i32;
        let check: Check = unsafe { std::mem::transmute(super::method(adapter.object, 9)) };
        let result = unsafe { check(object, 0, 1, mode[3], 22, 1) };
        if result < 0 {
            return Err(format!("D3D9 windowed32 HAL unsupported {result:08x}"));
        }
        Ok(adapter)
    }
    pub(super) fn descriptor(&self) -> [u8; 236] {
        let mut out = [0u8; 236];
        let mut set = |offset: usize, value: u32| {
            out[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
        };
        // SDK flags HWRASTERIZATION/HWTRANSFORMANDLIGHT are shared across7/9.
        // No unsupported legacy capabilities or depth formats are invented.
        set(0, self.caps[7] & 0x90000);
        set(4, 56);
        set(60, 56);
        set(116, 0x100); // DDBD_32, verified CheckDeviceType windowed above.
        set(124, 1);
        set(128, 1);
        set(132, self.caps[22]);
        set(136, self.caps[23]);
        let guid = if self.caps[7] & 0x10000 != 0 {
            [
                0x78, 0x9e, 0x04, 0xf5, 0x61, 0x48, 0xd2, 0x11, 0xa4, 7, 0, 0xa0, 0xc9, 6, 0x29,
                0xa8,
            ]
        } else {
            [
                0xe0, 0x3d, 0xe6, 0x84, 0xaa, 0x46, 0xcf, 0x11, 0x81, 0x6f, 0, 0, 0xc0, 0x20, 0x15,
                0x6e,
            ]
        };
        out[196..212].copy_from_slice(&guid);
        out
    }
}

fn use_vulkan(value:&str)->Result<bool>{match value{"vulkan"|"d3d11"|"opengl"=>Ok(true),"d3d9"=>Ok(false),_=>Err("Unknown graphics API; expected vulkan, opengl, d3d11 or d3d9".into())}}
#[cfg(test)]mod api_tests{
 #[test]fn only_implemented_graphics_apis_can_be_selected(){assert_eq!(super::use_vulkan("vulkan").unwrap(),true);assert_eq!(super::use_vulkan("d3d11").unwrap(),true);assert_eq!(super::use_vulkan("d3d9").unwrap(),false);assert!(super::use_vulkan("opengl").unwrap());for name in["dx11","","Vulkan"]{assert!(super::use_vulkan(name).is_err());}}
}

// SDK D3DPRESENT_PARAMETERS x64: size64/align8, hDeviceWindow32, Windowed40.
#[repr(C)]
struct Present {
    width: u32,
    height: u32,
    format: u32,
    count: u32,
    multisample: u32,
    quality: u32,
    swap: u32,
    window: windows_sys::Win32::Foundation::HWND,
    windowed: i32,
    auto_depth: i32,
    depth_format: u32,
    flags: u32,
    refresh: u32,
    interval: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn x64_present_abi_and_invalid_dimensions_reject_before_native_access() {
        assert_eq!(std::mem::size_of::<Present>(), 64);
        assert_eq!(std::mem::offset_of!(Present, window), 32);
        assert_eq!(std::mem::offset_of!(Present, windowed), 40);
        let a = Adapter {
            module: 0,
            object: 0,
            caps: [0; 76],
            vulkan:None,
        };
        // Invalid target must fail before trying our deliberately absent COM object.
        assert!(a.create_device(ptr::null_mut(), 640, 480, false).is_err());
        assert!(a.create_device(1usize as _, 0, 480, false).is_err());
        assert!(a.create_device(1usize as _, 640, 480, false).is_err());
    }
}
