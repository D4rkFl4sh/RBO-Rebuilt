//! Own legacy-object facade over native Vulkan. No COM device pointers here.
use super::{Reply, Request, Result, Session};
use rbo_runtime::{
    com32,
    graphics::{self, RenderPlan, TexturePlan},
    services::Write,
};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct State {
    memory_report:Option<std::time::Instant>,
    pub(super) online_captured: u64,
    online_presented: u64,
    textures: BTreeMap<u32, Texture>,
    // Only the current, never-bound atlas may have outstanding writes.
    pending_upload: Option<u32>,
    lock: Option<(u32, u32, Option<String>)>,
    pub(super) initial: u32,
    device: u32,
    transforms: BTreeMap<u32, [u32; 16]>,
}
impl State {
    pub(super) fn has_lock(&self) -> bool { self.lock.is_some() }
    pub(super) fn append_online_media(&self, objects: &mut BTreeMap<u32, rbo_runtime::online::media::MediaObject>) -> Result<()> {
        use rbo_runtime::online::media::MediaObject;
        // Vulkan textures own separate COM identities from the legacy
        // GraphicsObjects texture map. Export the same keys as the CPU shadows.
        for &object in self.textures.keys() {
            if objects.contains_key(&object) {
                return Err(format!("Duplicate Vulkan texture identity {object:08x} in native media registry"));
            }
            objects.insert(object, MediaObject::Surface);
        }
        Ok(())
    }
    pub(super) fn append_rollback_resources(&self, resources: &mut rbo_runtime::online::resources::MediaResources) -> Result<()> {
        if self.has_lock() { return Err("Texture capture requires an unlocked Vulkan boundary".into()); }
        for (&object, texture) in &self.textures {
            resources.insert_texture(object, rbo_runtime::online::resources::TextureResource::new(texture.descriptor.clone(), texture.pitch, texture.pixels.clone())?)?;
        }
        Ok(())
    }
}
struct Texture {
    descriptor: Vec<u8>,
    pixels: Vec<u8>,
    uploaded: bool,
    pitch: u32,
}
fn word(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(d[i..i + 4].try_into().unwrap())
}
/// Read-only provenance fingerprints of base BG01.PAC landscape IMG payloads.
/// Excludes sky, wind and effects. No embedded image data or per-frame hashing.
fn stage02_landscape(width:u32,height:u32,pixels_sha256:&str)->bool{
    width==2048&&height==1024&&matches!(pixels_sha256,
      "714cd9d403e4caa67dd85a3e8d887a0d2102edb04c85b1146cc8d6ed2e48f754"|
      "84e9ba0877dd391eb38d9a98c362d3877e19c767bd600275a47e29d95539b50f"|
      "588c753e2ab24545270b697b150ecff5bc9fdd42bc87c9d270669976218133fc"|
      "a84d47134d1a915b6beeda93d22f691d0a851460e9a5c79d4fad2dcb78e2e5bd"|
      "6bc3e11e7af1128a5d49d36fb4c1ae113271e3ccd32b72bc9cbf3b5aad10130c"|
      "b325d387089081fff82d29fdcce8f816a7f747eefdb04f416e5fed2f0d01ac7d"|
      "a343d7eee41629757c572a64be5b55cebb29696bc968419de8f7d2ae1e2df9f4"|
      "d550235636af1e18ef66304673fee0573a08c8c2d59d22f7609d11abc2c66ecc")
}
/// Source may select a 16-bit upload format. Sampling the same 32 positions at
/// five RGB bits preserves recognition after RGB555/565 expansion. This hashes
/// only96 bytes, once at upload; no image pixels are retained or embedded here.
fn landscape_sample(w: u32, h: u32, rgba: &[u8]) -> Option<u8> {
    if !matches!((w,h), (2048,1024) | (1024,512)) || rgba.len() != w as usize*h as usize*4 {
        return None;
    }
    let mut sample = [0;96];
    for i in 0..32usize {
        let x = (i%8*2+1)*w as usize/16;
        let y = (i/8*2+1)*h as usize/8;
        let p = (y*w as usize+x)*4;
        for c in 0..3 { sample[i*3+c] = rgba[p+c]>>3; }
    }
    match ((w,h), rbo_runtime::image::digest(&sample).as_str()) {
        // BG01_01_01 through BG01_05_01: scenery, grass, path and cliff.
        ((2048,1024), "ca31632a3161321076eec615004bcc903541796ea116acd8e0f3ad2559ac8d95" |
          "b697b58e788ed660d06b7c09b88a65387174f3868ebddca5a9a1c85cd1e50f5c" |
          "d874318ee7515d9cb647d1c86c39ab1eee1a543bc84b1aa286e6b1c8c6465fb9" |
          "97a4a15b50ad8b1a0f84192041053e54c1b999a2ef0565554031624c042b5ae8" |
          "249f53c9c11f247e73f1acaba7f6f66bcc07513d2b25ec6da12da5ea6713cb00" |
          "eafb2e2bfc8a3f025a5314d7ec024d8f3bebb9f986016dd1d91b1f67608d31a8")
        | ((1024,512), "3d267f83bb880a4983cc2610b3bbf42a76a5c73dbae8d8c9feca69a06cc2f18c") => Some(1),
        // BG02_01: previous arena layers plus the smaller original landscape tile.
        ((2048,1024), "fe0c5623915e64f9521c5f04b2e0f8d9a82b0054b6531868a74ea3f50fa63eb1" |
          "6a581f384e899eee167aed0bb6a3ae798858db5e4fdf280bbc00640096c81982" |
          "f07c82fd2845265d28645339e308e12bc1d3ec00ceb8e3bd14e84be6b6d36510" |
          "d858a458dcfc032828b2671dd363d8e7786b0a211dedefc9a9c4212aced458e3" |
          "a4030ae2232566bade812a095b10789390e0d0163acbca222dcb322eef56ac83" |
          "7609ab1c5727a9a0fb5d3aabb22fb2f7d7c052c98c15b630a0aa5deac0e2cb59" |
          "dc2ad5b7350159fcbbc1303f576d8f90ca5c9b975c28090143b4e035e201b70e")
        | ((1024,512), "ed7dbc11016ee370451c4a72cb20110331c70217c5a45cec5eb84b812abb8039") => Some(2),
        // BG03_01_01 to BG03_01_04: cave and temple scenery. Skip the props tile.
        ((2048,1024), "fda6ded8438fd7a54c66315e59bdcf05992d9c8f4e8278926797e0cad498fc41" |
          "3245b1c2aad90ed35ec83abc527d961b3b1acf5078537edc52ea598e9d10351e" |
          "4921dbd9a6f3cf300a0867d7221a25c162f3e20ae1c18bf0d152a7ea74af1798" |
          "5d23954902ef12627a283b9fd7f1859bc04736e333975aa51b535700be866cc0") => Some(3),
        _ => None,
    }
}

fn upload_texture(render: &mut rbo_render_vulkan::modern::Renderer, id: u32, t: &Texture, digest: Option<&str>) -> Result<()> {
    let (w,h) = (word(&t.descriptor,12),word(&t.descriptor,8));
    let bytes = rgba(t)?;
    let stage = landscape_sample(w,h,&bytes).or_else(|| {
        digest.filter(|sha| stage02_landscape(w,h,sha)).map(|_| 2)
    });
    render.upload(id,w,h,&bytes)?;
    render.landscape_edges(id,stage);
    Ok(())
}
fn rgba(t: &Texture) -> Result<Vec<u8>> {
    let d = &t.descriptor;
    let w = word(d, 12);
    let h = word(d, 8);
    let bits = word(d, 84);
    if !matches!(bits, 16 | 32) {
        return Err("Vulkan RGB texture bit count".into());
    }
    let masks = [word(d, 88), word(d, 92), word(d, 96), word(d, 100)];
    let row_bytes = w as usize * 4;
    let mut out = vec![0; row_bytes * h as usize];
    if row_bytes == 0 || h == 0 {
        return Ok(out);
    }
    // Specialize common byte layouts and 16-bit masks once per image.
    // Same integer rounding as the generic path, including one-bit alpha.
    let table = if bits == 16 {
        type Lookup = std::sync::OnceLock<Box<[[u8; 4]]>>;
        static RGB565: Lookup = Lookup::new();
        static RGB555: Lookup = Lookup::new();
        static ARGB1555: Lookup = Lookup::new();
        static ARGB4444: Lookup = Lookup::new();
        let slot = match masks {
            [0xf800, 0x7e0, 0x1f, 0] => Some(&RGB565),
            [0x7c00, 0x3e0, 0x1f, 0] => Some(&RGB555),
            [0x7c00, 0x3e0, 0x1f, 0x8000] => Some(&ARGB1555),
            [0xf00, 0xf0, 0xf, 0xf000] => Some(&ARGB4444),
            _ => None,
        };
        slot.map(|slot| slot.get_or_init(|| {
            (0..=65535u32).map(|value| masks.map(|mask| {
                if mask == 0 { return 255; }
                let shift = mask.trailing_zeros();
                let max = mask >> shift;
                ((((value & mask) >> shift) * 255 + max / 2) / max) as u8
            })).collect::<Vec<_>>().into_boxed_slice()
        }).as_ref())
    } else { None };
    let channels = masks.map(|mask| {
        let shift = mask.trailing_zeros();
        (mask, shift, mask.checked_shr(shift).unwrap_or(0))
    });
    let decode_rows = |first_row: usize, output: &mut [u8]| {
        for (row, dest) in output.chunks_exact_mut(row_bytes).enumerate() {
            let start = (first_row + row) * t.pitch as usize;
            let pixel_bytes = (bits / 8) as usize;
            let source = &t.pixels[start..start + w as usize * pixel_bytes];
            if let Some(table) = table {
                for (pixel, dst) in source.chunks_exact(2).zip(dest.chunks_exact_mut(4)) {
                    dst.copy_from_slice(&table[u16::from_le_bytes([pixel[0], pixel[1]]) as usize]);
                }
                continue;
            }
            if bits == 32 && matches!(masks, [0xff0000, 0xff00, 0xff, 0 | 0xff000000]) {
                for (pixel, dst) in source.chunks_exact(4).zip(dest.chunks_exact_mut(4)) {
                    let alpha = if masks[3] == 0 { 255 } else { pixel[3] };
                    dst.copy_from_slice(&[pixel[2], pixel[1], pixel[0], alpha]);
                }
                continue;
            }
            for (pixel, dest) in source.chunks_exact(pixel_bytes).zip(dest.chunks_exact_mut(4)) {
                let value = if bits == 16 {
                    u16::from_le_bytes(pixel.try_into().unwrap()) as u32
                } else {
                    u32::from_le_bytes(pixel.try_into().unwrap())
                };
                for (index, &(mask, shift, max)) in channels.iter().enumerate() {
                    dest[index] = if mask == 0 {
                        if index == 3 { 255 } else { 0 }
                    } else {
                        ((((value & mask) >> shift) * 255 + max / 2) / max) as u8
                    };
                }
            }
        }
    };
    // Large uploads can amortize a worker. Each half reads the same immutable
    // texture and writes to independent rows of the final upload buffer.
    if out.len() >= 512 * 1024 && h >= 2 && rbo_render_vulkan::has_parallel_capacity() {
        let middle = h as usize / 2;
        let parallel = std::thread::scope(|scope| {
            let (top, bottom) = out.split_at_mut(middle * row_bytes);
            if std::thread::Builder::new().spawn_scoped(scope, || decode_rows(0, top)).is_err() {
                return false;
            }
            decode_rows(middle, bottom);
            true
        });
        if !parallel {
            decode_rows(0, &mut out);
        }
    } else {
        decode_rows(0, &mut out);
    }
    Ok(out)
}
/// Present the latest complete confirmed frame independently of the source
/// update clock. Some(true) is a new source frame; Some(false) is a repeat.
pub(super) fn present_online_latest(s: &Session, allow_repeat: bool) -> Result<Option<bool>> {
    let (renderer, hwnd) = {
        let objects = s.objects.borrow();
        if objects.graphics.vulkan.online_captured == 0 || !objects.fixed_client_ready ||
            (!allow_repeat && objects.graphics.vulkan.online_captured == objects.graphics.vulkan.online_presented) {
            return Ok(None);
        }
        let renderer = objects.graphics.modern.as_ref().and_then(|adapter| adapter.vulkan.clone());
        (renderer, objects.windows.first().copied())
    };
    let (Some(renderer), Some(hwnd)) = (renderer, hwnd) else { return Ok(None); };
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0 {
        return Ok(None);
    }
    let mut client = windows_sys::Win32::Foundation::RECT::default();
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) } == 0 {
        return Err("Cannot read online presentation client size".into());
    }
    if client.right <= 0 || client.bottom <= 0 {
        return Ok(None);
    }
    if !renderer.borrow_mut().present_online_frame(client.right as u32, client.bottom as u32)? {
        return Ok(None);
    }
    let now = std::time::Instant::now();
    let mut objects = s.objects.borrow_mut();
    objects.graphics.present_count += 1;
    let state = &mut objects.graphics.vulkan;
    let unique = state.online_presented != state.online_captured;
    state.online_presented = state.online_captured;
    if state.memory_report.is_none_or(|last| now.duration_since(last).as_secs() >= 10) {
        state.memory_report = Some(now);
        drop(objects);
        crate::session_metrics::native_memory();
        renderer.borrow().log_storage();
    }
    Ok(Some(unique))
}

pub(super) fn invoke(s: &Session, r: &Request) -> Result<Option<Reply>> {
    invoke_with_context(s, r, None)
}

pub(super) fn invoke_with_context(s: &Session, r: &Request, context: Option<rbo_runtime::online::media::MediaContext>) -> Result<Option<Reply>> {
    let renderer = {
        s.objects
            .borrow()
            .graphics
            .modern
            .as_ref()
            .and_then(|a| a.vulkan.clone())
    };
    let Some(renderer) = renderer else {
        return Ok(None);
    };
    let device_id = match r {
        Request::Direct3DScene { object, .. }
        | Request::Direct3DClear { object, .. }
        | Request::Direct3DBindTexture { object, .. }
        | Request::Direct3DIndexedQuad { object, .. }
        | Request::Direct3DIndexedTriangle { object, .. }
        | Request::Direct3DRenderState { object, .. }
        | Request::Direct3DTextureState { object, .. }
        | Request::Direct3DSetTransform { object, .. }
        | Request::Direct3DSetViewport { object, .. }
        | Request::Direct3DDisableStencil { object }
        | Request::Direct3DClearTexture { object }
        | Request::Direct3DBindRenderTarget { object, .. }
        | Request::Direct3DDeviceRelease { object } => Some(*object),
        _ => None,
    };
    if let Some(id) = device_id {
        if !s.objects.borrow().graphics.devices.contains_key(&id) {
            return Err("Unknown/released Vulkan device".into());
        }
    }
    // Loading writes an atlas in many Lock/Unlock pairs. Keep the latest
    // pixels in its existing CPU shadow and submit once when changing surfaces
    // or starting rendering. Never postpone an update to a resident texture.
    if matches!(r, Request::DrawSurfaceLock { .. } | Request::Direct3DScene { .. }) {
        let mut o = s.objects.borrow_mut();
        let state = &mut o.graphics.vulkan;
        if let Some(id) = state.pending_upload {
            if !matches!(r, Request::DrawSurfaceLock { object, .. } if *object == id) {
                let t = state.textures.get_mut(&id).ok_or("Missing pending texture")?;
                upload_texture(&mut renderer.borrow_mut(), id, t, None)?;
                t.uploaded = true;
                state.pending_upload = None;
            }
        }
    }
    let result = match r {
        Request::OnlineSurfaceCreate { parent, object, descriptor } => {
            com32::rollback_offscreen_dimensions(descriptor)?;
            // Native memory placement is cosmetic for the modern renderer.
            // If the source's video-memory attempt fails, retry its documented
            // system-memory fallback using the same reserved COM identity.
            let expected = {
                let state = s.objects.borrow();
                state.free_com.last().copied().map_or_else(|| com32::object_slot(state.next_com), Ok)?
            };
            if expected != *object {
                return Err("Confirmed offscreen COM identity differs from rollback allocation".into());
            }
            let create = |descriptor: Vec<u8>| super::draw_surfaces::invoke(s, &Request::CreateDrawSurface {
                object: *parent, descriptor, destination: *object,
            });
            let mut reply = create(descriptor.clone())?;
            let caps = word(descriptor, 104);
            if reply.value != 0 && caps & 0x4000 != 0 {
                super::super::recycle_com_object(s, *object)?;
                let mut fallback = descriptor.clone();
                fallback[104..108].copy_from_slice(&((caps & !0x4000) | 0x800).to_le_bytes());
                reply = create(fallback)?;
            }
            if reply.value != 0 {
                return Err(format!("Confirmed offscreen creation failed HRESULT={:08x} caps={caps:08x}", reply.value));
            }
            if reply.writes.len() != 2
                || reply.writes[0].address != *object || reply.writes[0].bytes != object.to_le_bytes()
                || reply.writes[1].address != *object || reply.writes[1].bytes != com32::SURFACE_VTABLE.to_le_bytes()
            {
                return Err("Confirmed offscreen creation returned a different object".into());
            }
            // Preserve the requested logical dimensions/caps in the facade.
            s.objects.borrow_mut().graphics.surfaces.get_mut(object)
                .ok_or("Confirmed offscreen surface missing")?.requested = descriptor.clone();
            Reply::value(0)
        }
        Request::OnlineSurfaceRelease { object } => {
            {
                let o = s.objects.borrow();
                let surface = o.graphics.surfaces.get(object).ok_or("Unknown confirmed offscreen surface")?;
                com32::rollback_offscreen_dimensions(&surface.requested)?;
                if surface.primary || o.graphics.vulkan.lock.as_ref().is_some_and(|lock| lock.0 == *object) {
                    return Err("Cannot release primary or locked confirmed surface".into());
                }
            }
            renderer.borrow_mut().release_target(*object)?;
            let reply = super::draw_surfaces::invoke(s, &Request::DrawSurfaceRelease { object: *object })?;
            if reply.value != 0 || !reply.writes.is_empty() {
                return Err("Confirmed offscreen release reference count differs".into());
            }
            super::super::recycle_com_object(s, *object)?;
            Reply::value(0)
        }
        Request::OnlineTextureCreate { parent, object, descriptor } => {
            super::pointer(s,*parent)?;
            super::draw_textures::validate_descriptor(descriptor)?;
            let (w,h,bits)=(word(descriptor,12),word(descriptor,8),word(descriptor,84));
            let pitch=(w*(bits/8)+3)&!3;
            let identity=super::super::reserve_com_object(s)?;
            if identity!=*object {return Err("Confirmed texture COM identity differs from rollback allocation".into());}
            let t=Texture{descriptor:descriptor.clone(),pixels:vec![0;pitch as usize*h as usize],pitch,uploaded:false};
            if s.objects.borrow_mut().graphics.vulkan.textures.insert(identity,t).is_some(){return Err("Duplicate confirmed texture".into());}
            Reply::value(0)
        }
        Request::OnlineTextureRelease { object } => {
            let mut o=s.objects.borrow_mut();
            let state=&mut o.graphics.vulkan;
            if state.lock.as_ref().is_some_and(|lock|lock.0==*object) || state.textures.remove(object).is_none(){return Err("Invalid confirmed texture release".into());}
            if state.pending_upload==Some(*object){state.pending_upload=None;}
            drop(o);
            renderer.borrow_mut().release_texture(*object);
            super::super::recycle_com_object(s,*object)?;
            Reply::value(0)
        }
        Request::OnlineTextureUpload { object, pixels } => {
            let mut o = s.objects.borrow_mut();
            let state = &mut o.graphics.vulkan;
            if state.lock.is_some() { return Err("Confirmed upload while a native texture is locked".into()); }
            let texture = state.textures.get_mut(object).ok_or("Unknown confirmed texture identity")?;
            if texture.pixels.len() != pixels.0.len() { return Err("Confirmed texture upload size mismatch".into()); }
            texture.pixels.copy_from_slice(&pixels.0);
            let digest = ((word(&texture.descriptor,12),word(&texture.descriptor,8)) == (2048,1024))
                .then(|| rbo_runtime::image::digest(&pixels.0));
            upload_texture(&mut renderer.borrow_mut(), *object, texture, digest.as_deref())?;
            texture.uploaded = true;
            if state.pending_upload == Some(*object) { state.pending_upload = None; }
            Reply::value(0)
        }
        Request::CreateDirect3DDevice {
            object,
            guid,
            surface,
            destination,
        } => {
            let (w, h, expected, valid) = {
                let o = s.objects.borrow();
                let d = &o
                    .graphics
                    .surfaces
                    .get(surface)
                    .ok_or("Unknown Vulkan source render surface")?
                    .requested;
                (
                    word(d, 12),
                    word(d, 8),
                    o.graphics.modern.as_ref().unwrap().descriptor(),
                    o.graphics.modern_objects.contains(object),
                )
            };
            if !valid || guid.as_slice() != &expected[196..212] {
                return Err("Vulkan device source GUID/parent mismatch".into());
            }
            let presentation={let host=s.host.borrow();rbo_render_vulkan::presentation::Presentation::new(host.native_widescreen(),host.display_size().unwrap_or([640,480]))?.with_aspect_ratio(host.keep_aspect_ratio())};
            renderer.borrow_mut().presentation(presentation)?;
            if let Some((w,h,rgba))=s.host.borrow().bezel()?{renderer.borrow_mut().bezel(w,h,&rgba)?;}
            renderer.borrow_mut().target(*surface, w, h)?;
            let guest = super::super::reserve_com_object(s)?;
            let mut o = s.objects.borrow_mut();
            o.graphics.vulkan.initial = *surface;
            o.graphics.vulkan.device = guest;
            o.graphics.devices.insert(
                guest,
                super::d3d_devices::Device {
                    pointer: 0,
                    modern: true,
                    target: *surface,
                    target_description: Some([22, 1, 1, 0, 0, 0, w, h]),
                    depth_description: Some([80, 1, 2, 0, 0, 0, w, h]),
                    depth_surface: 0,
                },
            );
            let mut reply = Reply::with_bytes(0, *destination, guest.to_le_bytes().to_vec());
            reply.writes.push(Write {
                address: guest,
                bytes: com32::D3D_DEVICE_VTABLE.to_le_bytes().to_vec(),
            });
            reply
        }
        Request::CreateDrawSurface {
            object,
            descriptor,
            destination,
        } if descriptor.len() == 124 && word(descriptor, 104) & 0x1000 != 0 => {
            super::pointer(s, *object)?;
            super::draw_textures::validate_descriptor(descriptor)?;
            let (w, h, bits) = (
                word(descriptor, 12),
                word(descriptor, 8),
                word(descriptor, 84),
            );
            if w == 0 || h == 0 || w > 4096 || h > 4096 || !matches!(bits, 16 | 32) {
                return Err("Vulkan source texture descriptor invalid".into());
            }
            let guest = super::super::reserve_com_object(s)?;
            let pitch = (w * (bits / 8) + 3) & !3;
            let t = Texture {
                descriptor: descriptor.clone(),
                pixels: vec![0; pitch as usize * h as usize],
                pitch,
                // A newly created texture is often overwritten before its first bind.
                uploaded: false,
            };
            s.objects
                .borrow_mut()
                .graphics
                .vulkan
                .textures
                .insert(guest, t);
            let mut reply = Reply::with_bytes(0, *destination, guest.to_le_bytes().to_vec());
            reply.writes.push(Write {
                address: guest,
                bytes: com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
            });
            reply
        }
        Request::DrawSurfaceGetDesc {
            object,
            destination,
        } if s
            .objects
            .borrow()
            .graphics
            .vulkan
            .textures
            .contains_key(object) =>
        {
            Reply::with_bytes(
                0,
                *destination,
                s.objects.borrow().graphics.vulkan.textures[object]
                    .descriptor
                    .clone(),
            )
        }
        Request::DrawSurfaceClearBlack { object }
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .textures
                .contains_key(object) =>
        {
            let mut o = s.objects.borrow_mut();
            let t = o.graphics.vulkan.textures.get_mut(object).unwrap();
            t.pixels.fill(0);
            if t.uploaded {
                renderer.borrow_mut().upload(*object, word(&t.descriptor, 12), word(&t.descriptor, 8), &rgba(t)?)?;
            }
            Reply::value(0)
        }
        Request::DrawSurfaceClearBlack { object } if context.is_some() && s.objects.borrow()
            .graphics.surfaces.get(object).is_some_and(|surface|
                com32::rollback_offscreen_dimensions(&surface.requested).is_ok()) =>
        {
            let (width, height) = {
                let o = s.objects.borrow();
                let [w, h] = com32::rollback_offscreen_dimensions(&o.graphics.surfaces[object].requested)?;
                (w, h)
            };
            let mut render = renderer.borrow_mut();
            render.ensure_target(*object, width, height)?;
            render.clear_offscreen_black(*object)?;
            Reply::value(0)
        }
        Request::DrawSurfaceRelease { object }
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .textures
                .contains_key(object) =>
        {
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .lock
                .as_ref()
                .is_some_and(|v| v.0 == *object)
            {
                return Err("Release of locked Vulkan texture".into());
            }
            renderer.borrow_mut().release_texture(*object);
            {
                let mut o = s.objects.borrow_mut();
                let state = &mut o.graphics.vulkan;
                if state.pending_upload == Some(*object) {
                    state.pending_upload = None;
                }
                state.textures.remove(object);
            }
            // The texture and its binding are gone; retire the guest identity
            // as well, so a long session does not exhaust the bounded pool.
            let mut reply=Reply::value(0);
            reply.writes.push(super::super::recycle_com_object(s,*object)?);
            reply
        }
        Request::DrawSurfaceLock {
            object,
            destination,
            flags,
        } => {
            if *flags != 0x4800 || s.objects.borrow().graphics.vulkan.lock.is_some() {
                return Err("Vulkan Lock flags/nesting outside contract".into());
            }
            let (mut desc, bytes, readback) = {
                let o = s.objects.borrow();
                if let Some(t) = o.graphics.vulkan.textures.get(object) {
                    let mut d = t.descriptor.clone();
                    d[16..20].copy_from_slice(&t.pitch.to_le_bytes());
                    (d, t.pixels.clone(), false)
                } else {
                    let d = o
                        .graphics
                        .surfaces
                        .get(object)
                        .ok_or("Unknown Vulkan lock surface")?
                        .requested
                        .clone();
                    drop(o);
                    let mut bytes = renderer.borrow_mut().readback(*object)?;
                    for p in bytes.chunks_exact_mut(4) {
                        p.swap(0, 2);p[3]=255;
                    }
                    let mut d = d;
                    let pitch = word(&d, 12) * 4;
                    d[16..20].copy_from_slice(&pitch.to_le_bytes());
                    (d, bytes, true)
                }
            };
            let hash = if readback {
                Some(rbo_runtime::image::digest(&bytes))
            } else {
                None
            };
            desc[4..8].copy_from_slice(&0x10180fu32.to_le_bytes());
            desc[36..40].copy_from_slice(&rbo_runtime::memory::TEXTURE_LOCK_SHADOW.to_le_bytes());
            s.machine
                .borrow()
                .memory
                .validate_write(*destination, 124)?;
            // Preserve SHA-256 for readbacks, landscape fingerprints, large
            // surfaces and all differential probes. The live bridge compares
            // ordinary writes byte-for-byte across the suspension instead.
            if s.manual_menu && !readback && bytes.len() <= 1024 * 1024
                && (word(&desc, 12), word(&desc, 8)) != (2048, 1024)
            {
                s.machine.borrow_mut().memory.map_local_texture_lock(*object, &bytes)?;
            } else {
                s.machine.borrow_mut().memory.map_texture_lock(&bytes)?;
            }
            s.objects.borrow_mut().graphics.vulkan.lock = Some((*object, bytes.len() as u32, hash));
            let mut reply = Reply::with_bytes(0, *destination, desc);
            reply.writes.push(Write {
                address: rbo_runtime::memory::TEXTURE_LOCK_SHADOW,
                bytes,
            });
            reply
        }
        Request::DrawSurfaceUnlock { object, .. }
        | Request::DrawSurfaceUnlockLocal { object, .. } => {
            let (locked, length, readback) = s
                .objects
                .borrow()
                .graphics
                .vulkan
                .lock
                .clone()
                .ok_or("No Vulkan lock")?;
            if locked != *object {
                return Err("Vulkan unlock identity mismatch".into());
            }
            let machine = s.machine.borrow();
            let pixels = machine.memory.read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, length as usize)?;
            if machine.memory.texture_lock_bytes()?.len() != pixels.len() {
                return Err("Vulkan unlock length mismatch".into());
            }
            let digest = match r {
                Request::DrawSurfaceUnlockLocal { snapshot, .. } => {
                    if !s.manual_menu || readback.is_some() || !machine.memory.is_local_texture(*object)
                        || !snapshot.matches(pixels)
                    {
                        return Err("Local texture changed across Unlock".into());
                    }
                    None
                }
                Request::DrawSurfaceUnlock { sha256, .. } => {
                    if machine.memory.texture_lock_digest()? != sha256.as_str()
                        || readback.as_ref().is_some_and(|v| v != sha256)
                    {
                        return Err("Vulkan unlock digest mismatch/readback modified".into());
                    }
                    Some(sha256.as_str())
                }
                _ => unreachable!(),
            };
            if readback.is_none() {
                let mut o = s.objects.borrow_mut();
                let state = &mut o.graphics.vulkan;
                let t = state.textures.get_mut(object).ok_or("Texture released during Lock")?;
                if pixels.len() != t.pixels.len() {
                    return Err("Texture shadow size changed".into());
                }
                t.pixels.copy_from_slice(pixels);
                let (w, h) = (word(&t.descriptor, 12), word(&t.descriptor, 8));
                // Landscape recognition needs this exact Unlock's digest.
                if !t.uploaded && (w, h) != (2048, 1024) {
                    state.pending_upload = Some(*object);
                } else {
                    upload_texture(&mut renderer.borrow_mut(), *object, t, digest)?;
                    t.uploaded = true;
                }
            }
            drop(machine);
            s.machine.borrow_mut().memory.unmap_texture_lock(length)?;
            s.objects.borrow_mut().graphics.vulkan.lock = None;
            Reply::value(0)
        }
        Request::Direct3DDeviceRelease { object } => {
            s.objects
                .borrow_mut()
                .graphics
                .devices
                .remove(object)
                .ok_or("Unknown Vulkan device release")?;
            Reply::value(0)
        }
        Request::Direct3DScene { .. } => {let(scene,camera)=if let Some(context)=context{(context.scene,context.camera)}else{let m=s.machine.borrow();(m.memory.read32(crate::session_metrics::SCENE).ok(),m.visual.camera)};let mut r=renderer.borrow_mut();r.scene(scene);r.camera(camera);Reply::value(0)},
        Request::Direct3DSetTransform { state, matrix, .. } => {
            s.objects
                .borrow_mut()
                .graphics
                .vulkan
                .transforms
                .insert(*state, *matrix);
            Reply::value(0)
        }
        Request::Direct3DSetViewport { viewport, .. } => {
            renderer.borrow_mut().viewport(*viewport);
            Reply::value(0)
        }
        Request::Direct3DDisableStencil { .. } => {
            renderer.borrow_mut().state(52, 0)?;
            Reply::value(0)
        }
        Request::Direct3DClearTexture { .. } => {
            renderer.borrow_mut().bind_texture(None)?;
            Reply::value(0)
        }
        Request::Direct3DBindTexture { texture, .. } => {
            // Preserve the zero surface (including opaque formats) when bound
            // before the first Unlock. All subsequent uploads remain ordered.
            let mut o = s.objects.borrow_mut();
            let state = &mut o.graphics.vulkan;
            if let Some(t) = state.textures.get_mut(texture) {
                if !t.uploaded {
                    upload_texture(&mut renderer.borrow_mut(), *texture, t, None)?;
                    t.uploaded = true;
                    if state.pending_upload == Some(*texture) {
                        state.pending_upload = None;
                    }
                }
            }
            drop(o);
            renderer.borrow_mut().bind_texture(Some(*texture))?;
            Reply::value(0)
        }
        Request::Direct3DRenderState { state, value, .. } => {
            if let RenderPlan::Native(states) = graphics::render_state(*state, *value)? {
                for (k, v) in states {
                    renderer.borrow_mut().state(k, v)?;
                }
            }
            Reply::value(0)
        }
        Request::Direct3DTextureState {
            stage,
            state,
            value,
            ..
        } => {
            if let TexturePlan::Sampler(states) = graphics::texture_state(*stage, *state, *value)? {
                for (k, v) in states {
                    if matches!(k, 5 | 6) {
                        renderer.borrow_mut().filter(k, v == 2);
                    }
                }
            }
            Reply::value(0)
        }
        Request::Direct3DClear { flags, color, .. } => {
            Reply::value(renderer.borrow_mut().clear(*flags, *color)?)
        }
        Request::Direct3DIndexedQuad { vertices, .. }
        | Request::Direct3DIndexedTriangle { vertices, .. } => {
            let metadata=if let Some(context)=context{context.metadata}else{let m=s.machine.borrow();if m.visual.wide{let ptr=m.memory.read32(m.regs[4].checked_add(16).ok_or("Visual draw stack overflow")?)?;m.visual.metadata(ptr)}else{Default::default()}};
            renderer.borrow_mut().draw_landscape_edges(vertices,metadata.anchor,metadata.background_projection,metadata.world_scale,metadata.landscape_edges)?;
            Reply::value(0)
        }
        Request::Direct3DBindRenderTarget { surface, .. } => {
            let (w, h) = {
                let o = s.objects.borrow();
                let d = &o
                    .graphics
                    .surfaces
                    .get(surface)
                    .ok_or("Vulkan render target surface missing")?
                    .requested;
                (word(d, 12), word(d, 8))
            };
            renderer.borrow_mut().target(*surface, w, h)?;
            renderer.borrow_mut().bind_target(*surface)?;
            Reply::value(0)
        }
        Request::DrawSurfaceCopy{object,source,destination,source_rect} => {
            let (w,h)={let o=s.objects.borrow();let g=&o.graphics;
                if !g.surfaces.contains_key(source){return Err("BltFast source is not a live surface".into());}
                let d=&g.surfaces.get(object).ok_or("BltFast destination is not a live surface")?;
                if d.primary{return Err("BltFast primary destination not reviewed".into());}
                (word(&d.requested,12),word(&d.requested,8))};
            let mut renderer=renderer.borrow_mut();
            renderer.target_size(*source)?; // Never invent missing source pixels.
            renderer.ensure_target(*object,w,h)?;
            renderer.copy_target(*source,*object,*source_rect,*destination)?;
            Reply::value(0)
        }
        Request::DrawSurfacePresent {
            object,
            source,
            source_rect,
            ..
        } => {
            if !s
                .objects
                .borrow()
                .graphics
                .surfaces
                .get(object)
                .is_some_and(|v| v.primary)
            {
                return Err("Vulkan presentation requires own primary".into());
            }
            let size = renderer.borrow().target_size(*source)?;
            if *source_rect != [0, 0, size[0] as i32, size[1] as i32] {
                return Err("Vulkan presentation source rectangle mismatch".into());
            }
            let (hwnd, ready) = {
                let o = s.objects.borrow();
                (
                    *o.windows.first().ok_or("Vulkan own HWND missing")?,
                    o.fixed_client_ready,
                )
            };
            let mut requested = s.host.borrow().display_size().unwrap_or([640, 480]);
            if !ready {
                let mode=s.host.borrow().window_mode();
                if mode==crate::display_mode::Mode::Windowed {
                    let actual = crate::callback_probe::resize_window_client(hwnd, requested)?;
                    if actual != requested {
                        eprintln!("RBO_DISPLAY requested_client={requested:?} actual_client={actual:?}");
                    }
                    requested = actual;
                }
                let display=crate::display_mode::apply(hwnd,mode,requested)?;
                if mode!=crate::display_mode::Mode::Windowed{requested=[(display.rect.right-display.rect.left)as u32,(display.rect.bottom-display.rect.top)as u32];}
                s.objects.borrow_mut().display=Some(display);
                if requested.contains(&0) {
                    let mut renderer = renderer.borrow_mut();
                    renderer.flush()?;
                    renderer.finish_frame();
                    return Ok(Some(Reply::value(0)));
                }
                let instance = unsafe {
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(std::ptr::null())
                };
                unsafe {
                    renderer.borrow_mut().attach_window(
                        hwnd as isize,
                        instance as isize,
                        requested[0],
                        requested[1],
                    )
                }?;
                s.objects.borrow_mut().fixed_client_ready = true;
            }
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0 {
                {let mut renderer=renderer.borrow_mut();renderer.flush()?;renderer.finish_frame();}
                let mut o=s.objects.borrow_mut();
                o.metrics.set_minimized(true,std::time::Instant::now());
                return Ok(Some(Reply::value(0)));
            }
            let mut client = windows_sys::Win32::Foundation::RECT::default();
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) } == 0 {
                return Err("Cannot read the presentation client size".into());
            }
            if client.right <= 0 || client.bottom <= 0 {
                let mut renderer = renderer.borrow_mut();
                renderer.flush()?;
                renderer.finish_frame();
                return Ok(Some(Reply::value(0)));
            }
            if context.is_some() {
                renderer.borrow_mut().capture_online_frame(*source)?;
                s.objects.borrow_mut().graphics.vulkan.online_captured += 1;
                return Ok(Some(Reply::value(0)));
            }
            let presented = renderer
                .borrow_mut()
                .present(*source, client.right as u32, client.bottom as u32)?;
            if presented {
                let mut o = s.objects.borrow_mut();
                o.graphics.present_count += 1;
                let now=std::time::Instant::now();
                let load_sample = o.metrics.awaiting_first_present();
                if load_sample || o.graphics.vulkan.memory_report.is_none_or(|last| now.duration_since(last).as_secs() >= 10) {
                    o.graphics.vulkan.memory_report = Some(now);
                    crate::session_metrics::native_memory();
                    if load_sample {
                        use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
                        let last_error = unsafe { GetLastError() };
                        renderer.borrow().log_storage();
                        unsafe { SetLastError(last_error) };
                    }
                }
                o.metrics.set_minimized(false,now);
                o.metrics.presented(now);
                if context.is_none() {
                    o.metrics.observe_logic(s.machine.borrow().logic_updates,now);
                    let machine=s.machine.borrow();
                    o.metrics.observe_gameplay(&machine.memory,machine.logic_updates,now);
                }
            }
            Reply::value(0)
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn landscape_fingerprints_exclude_sky_effects_other_assets_and_wrong_dimensions(){
        let ground="714cd9d403e4caa67dd85a3e8d887a0d2102edb04c85b1146cc8d6ed2e48f754";
        assert!(stage02_landscape(2048,1024,ground));assert!(!stage02_landscape(1024,1024,ground));
        for sha in["d25fa59b3c05482a403fa12e73707e4a16dbd007490a3a3a6dd696ec7f92f39b","98ae631dcbf4d10bcb94d524542632fb708536d536c06ac07b0f17e800fb1d7d","e614b57ebf83b31e302ff2c36afd3980e5f1fea27c78cee2f63e1646a368213e","unknown"]{assert!(!stage02_landscape(2048,1024,sha));}
    }
    fn texture(bits: u32, masks: [u32; 4], value: u32) -> Texture {
        let mut descriptor = vec![0; 124];
        for (i, v) in [
            (8, 2u32),
            (12, 1),
            (84, bits),
            (88, masks[0]),
            (92, masks[1]),
            (96, masks[2]),
            (100, masks[3]),
        ] {
            descriptor[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut pixels = vec![0xa5; 16];
        for i in [0, 8] {
            pixels[i..i + (bits / 8) as usize]
                .copy_from_slice(&value.to_le_bytes()[..(bits / 8) as usize]);
        }
        Texture {
            descriptor,
            pixels,
            pitch: 8,
            uploaded: false,
        }
    }
    #[test]
    fn vulkan_texture_registry_matches_rollback_shadows() {
        use rbo_runtime::online::{media::MediaObject, resources::MediaResources};
        use rbo_runtime::threads::rollback::{ClockOrigin, RollbackExecution};
        let session = super::super::tests::session();
        let first = super::super::super::reserve_com_object(&session).unwrap();
        let second = super::super::super::reserve_com_object(&session).unwrap();
        for object in [first, second] {
            let mut image = texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0);
            image.descriptor[..4].copy_from_slice(&124u32.to_le_bytes());
            session.objects.borrow_mut().graphics.vulkan.textures.insert(object, image);
            session.machine.borrow_mut().memory.write32(object, com32::SURFACE_VTABLE).unwrap();
        }
        let state = session.objects.borrow();
        let mut identities = BTreeMap::new();
        state.graphics.append_online_media(&mut identities).unwrap();
        assert_eq!(identities.get(&first), Some(&MediaObject::Surface));
        assert_eq!(identities.get(&second), Some(&MediaObject::Surface));
        let mut resources = MediaResources::default();
        state.graphics.append_rollback_resources(&mut resources).unwrap();
        drop(state);
        let execution = RollbackExecution::adopt_shared(
            session.machine.clone(), session.dispatch, Default::default(), Default::default(),
            ClockOrigin::default(),
        ).unwrap();
        let execution = execution.with_media(identities).unwrap();
        assert!(execution.with_media_resources(resources).is_ok());
    }

    #[test]
    fn rgb_formats_preserve_alpha_channel_order_and_row_padding() {
        for (bits, masks, value, expected) in [
            (
                32,
                [0xff0000, 0xff00, 0xff, 0xff000000],
                0x80112233,
                [17, 34, 51, 128],
            ),
            (
                32,
                [0xff0000, 0xff00, 0xff, 0],
                0x80112233,
                [17, 34, 51, 255],
            ),
            (16, [0xf800, 0x7e0, 0x1f, 0], 0xf800, [255, 0, 0, 255]),
            (16, [0x7c00, 0x3e0, 0x1f, 0], 0x1f, [0, 0, 255, 255]),
            (16, [0x7c00, 0x3e0, 0x1f, 0x8000], 0x7c00, [255, 0, 0, 0]),
            (16, [0x7c00, 0x3e0, 0x1f, 0x8000], 0xfc00, [255, 0, 0, 255]),
            (16, [0xf00, 0xf0, 0xf, 0xf000], 0x8f00, [255, 0, 0, 136]),
        ] {
            assert_eq!(
                rgba(&texture(bits, masks, value)).unwrap(),
                expected.repeat(2)
            );
        }
    }
    #[test]
    fn large_texture_preserves_odd_rows_and_pitch_across_worker_boundary() {
        let mut image = texture(16, [0xf800, 0x7e0, 0x1f, 0], 0);
        let (width, height) = (513_u32, 257_u32);
        image.descriptor[8..12].copy_from_slice(&height.to_le_bytes());
        image.descriptor[12..16].copy_from_slice(&width.to_le_bytes());
        image.pitch = width * 2 + 6;
        image.pixels = vec![0xa5; (image.pitch * height) as usize];
        for (y, row) in image.pixels.chunks_exact_mut(image.pitch as usize).enumerate() {
            let bits = if y % 2 == 0 { 0xf800_u16 } else { 0x1f_u16 };
            for pixel in row[..width as usize * 2].chunks_exact_mut(2) {
                pixel.copy_from_slice(&bits.to_le_bytes());
            }
        }
        let output = rgba(&image).unwrap();
        assert_eq!(output.len(), (width * height * 4) as usize);
        for (y, row) in output.chunks_exact(width as usize * 4).enumerate() {
            let expected = if y % 2 == 0 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
            assert!(row.chunks_exact(4).all(|pixel| pixel == expected));
        }
    }
    #[test]
    fn vulkan_blt_fast_copies_live_surfaces_in_order_and_rejects_bad_bounds(){
        let s=super::super::tests::session();
        // Descriptor-only fixture has no native COM ownership to release.
        struct FixtureCleanup<'a>(&'a Session);
        impl Drop for FixtureCleanup<'_>{fn drop(&mut self){self.0.objects.borrow_mut().graphics.surfaces.clear();}}
        let _cleanup=FixtureCleanup(&s);
        let adapter=super::super::d3d9_adapter::Adapter::new().unwrap();
        let renderer=adapter.vulkan.as_ref().unwrap().clone();
        s.objects.borrow_mut().graphics.modern=Some(std::rc::Rc::new(adapter));
        let source=0x76010000;let destination=0x76010010;
        for id in [source,destination]{
            let mut desc=vec![0;124];desc[8..12].copy_from_slice(&64u32.to_le_bytes());desc[12..16].copy_from_slice(&64u32.to_le_bytes());
            s.objects.borrow_mut().graphics.surfaces.insert(id,super::super::draw_surfaces::Surface{pointer:0,primary:false,requested:desc,depth_format:None});
        }
        renderer.borrow_mut().target(source,64,64).unwrap();renderer.borrow_mut().clear(3,0xff123456).unwrap();
        let request=Request::DrawSurfaceCopy{object:destination,source,destination:[0,0],source_rect:[0,0,64,64]};
        assert_eq!(invoke(&s,&request).unwrap().unwrap().value,0);
        renderer.borrow_mut().clear(3,0xffabcdef).unwrap();
        assert!(renderer.borrow_mut().readback(destination).unwrap().chunks_exact(4).all(|p|p==[0x12,0x34,0x56,255]));
        assert!(renderer.borrow_mut().readback(source).unwrap().chunks_exact(4).all(|p|p==[0xab,0xcd,0xef,255]));
        assert!(invoke(&s,&Request::DrawSurfaceCopy{object:destination,source,destination:[1,0],source_rect:[0,0,64,64]}).is_err());
        s.objects.borrow_mut().graphics.surfaces.remove(&source);
        assert!(invoke(&s,&request).is_err());
    }
    #[test]
    fn offscreen_target_release_preserves_queued_copy_and_recreates_clean_target() {
        let mut renderer = rbo_render_vulkan::modern::Renderer::new("vulkan").unwrap();
        let (source, destination, copy) = (1, 2, 3);
        renderer.target(source, 64, 64).unwrap();
        renderer.clear(3, 0xff123456).unwrap();
        renderer.ensure_target(destination, 64, 64).unwrap();
        renderer.copy_target(source, destination, [0, 0, 64, 64], [0, 0]).unwrap();
        renderer.ensure_target(copy, 64, 64).unwrap();
        renderer.copy_target(destination, copy, [0, 0, 64, 64], [0, 0]).unwrap();
        assert!(renderer.release_target(source).is_err());
        renderer.release_target(destination).unwrap();
        assert!(renderer.target_size(destination).is_err());
        renderer.ensure_target(destination, 32, 32).unwrap();
        renderer.clear_offscreen_black(destination).unwrap();
        assert!(renderer.readback(copy).unwrap().chunks_exact(4).all(|pixel| pixel == [0x12, 0x34, 0x56, 255]));
        assert_eq!(renderer.target_size(destination).unwrap(), [32, 32]);
        assert!(renderer.readback(destination).unwrap().chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    }
    #[test]
    fn released_vulkan_textures_reuse_guest_identity_across_a_long_session(){
        let s=super::super::tests::session();
        let adapter=super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern=Some(std::rc::Rc::new(adapter));
        for _ in 0..4200 {
            let object=super::super::super::reserve_com_object(&s).unwrap();
            s.objects.borrow_mut().graphics.vulkan.textures.insert(object,texture(32,[0xff0000,0xff00,0xff,0xff000000],0));
            let reply=invoke(&s,&Request::DrawSurfaceRelease{object}).unwrap().unwrap();
            for w in reply.writes{s.machine.borrow_mut().memory.write(w.address,&w.bytes).unwrap();}
            assert_eq!(s.machine.borrow().memory.read32(object).unwrap(),0);
        }
        assert_eq!(s.objects.borrow().next_com,1);
        assert_eq!(s.objects.borrow().free_com.len(),1);
        assert!(s.objects.borrow().graphics.vulkan.textures.is_empty());
    }
    #[test]
    fn local_unlock_checks_every_byte_and_keeps_the_lock_on_mismatch() {
        let mut s = super::super::tests::session();
        s.manual_menu = true;
        let adapter = super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern = Some(std::rc::Rc::new(adapter));
        let object = super::super::super::reserve_com_object(&s).unwrap();
        s.objects.borrow_mut().graphics.vulkan.textures.insert(
            object, texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0));
        let destination = rbo_runtime::machine::STACK_BASE;
        let lock = Request::DrawSurfaceLock { object, destination, flags: 0x4800 };
        invoke(&s, &lock).unwrap().unwrap();
        let shadow = rbo_runtime::memory::TEXTURE_LOCK_SHADOW;
        let (unlock, cleanup) = {
            let mut m = s.machine.borrow_mut();
            let sp = m.regs[4];
            m.memory.write32(sp + 4, object).unwrap();
            m.memory.write32(sp + 8, 0).unwrap();
            m.memory.write8(shadow + 15, 77).unwrap();
            rbo_runtime::services::import_request(
                &m, "RBOCOM", Some("IDirectDrawSurface7::Unlock")).unwrap()
        };
        assert_eq!(cleanup, 8);
        assert!(matches!(&unlock, Request::DrawSurfaceUnlockLocal { .. }));
        for pos in [0, 8, 15] {
            let old = s.machine.borrow().memory.read8(shadow + pos).unwrap();
            s.machine.borrow_mut().memory.write8(shadow + pos, old ^ 1).unwrap();
            assert!(invoke(&s, &unlock).is_err());
            s.machine.borrow_mut().memory.write8(shadow + pos, old).unwrap();
        }
        invoke(&s, &unlock).unwrap().unwrap();
        assert_eq!(s.objects.borrow().graphics.vulkan.textures[&object].pixels[15], 77);
        assert!(!s.machine.borrow().memory.is_local_texture(object));
        assert!(invoke(&s, &unlock).is_err());
        invoke(&s, &Request::DrawSurfaceRelease { object }).unwrap();
    }

    #[test]
    fn vulkan_lock_upload_checks_hash_identity_and_retires_shadow() {
        let s = super::super::tests::session();
        let adapter = super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern = Some(std::rc::Rc::new(adapter));
        let object = super::super::super::reserve_com_object(&s).unwrap();
        let destination = rbo_runtime::machine::STACK_BASE;
        s.objects
            .borrow_mut()
            .graphics
            .vulkan
            .textures
            .insert(object, texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0));
        let baseline = s.machine.borrow().memory.mapped_bytes();
        let request = Request::DrawSurfaceLock {
            object,
            destination,
            flags: 0x4800,
        };
        assert_eq!(invoke(&s, &request).unwrap().unwrap().value, 0);
        assert!(invoke(&s, &request).is_err());
        assert!(invoke(&s, &Request::DrawSurfaceRelease { object }).is_err());
        assert!(invoke(
            &s,
            &Request::DrawSurfaceUnlock {
                object,
                sha256: String::new()
            }
        )
        .is_err());
        s.machine
            .borrow_mut()
            .memory
            .write(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, &[10, 20, 30, 128])
            .unwrap();
        let hash = rbo_runtime::image::digest(
            s.machine
                .borrow()
                .memory
                .read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, 16)
                .unwrap(),
        );
        assert_eq!(
            invoke(
                &s,
                &Request::DrawSurfaceUnlock {
                    object,
                    sha256: hash
                }
            )
            .unwrap()
            .unwrap()
            .value,
            0
        );
        assert_eq!(s.machine.borrow().memory.mapped_bytes(), baseline);
        assert_eq!(
            s.objects.borrow().graphics.vulkan.textures[&object].pixels[..4],
            [10, 20, 30, 128]
        );
        assert_eq!(s.objects.borrow().graphics.vulkan.pending_upload, Some(object));
        invoke(&s, &request).unwrap();
        let shadow = rbo_runtime::memory::TEXTURE_LOCK_SHADOW;
        let hash = {
            let mut m = s.machine.borrow_mut();
            assert_eq!(m.memory.read(shadow, 4).unwrap(), &[10, 20, 30, 128]);
            m.memory.write(shadow + 4, &[1, 2, 3, 4]).unwrap();
            rbo_runtime::image::digest(m.memory.read(shadow, 16).unwrap())
        };
        invoke(&s, &Request::DrawSurfaceUnlock { object, sha256: hash }).unwrap();
        assert!(!s.objects.borrow().graphics.vulkan.textures[&object].uploaded);
        assert_eq!(s.objects.borrow().graphics.vulkan.textures[&object].pixels[..8],
            [10, 20, 30, 128, 1, 2, 3, 4]);
        invoke(&s, &Request::DrawSurfaceRelease { object }).unwrap();
        assert_eq!(s.objects.borrow().graphics.vulkan.pending_upload, None);
        assert!(s.objects.borrow().graphics.vulkan.textures.is_empty());
    }
}
