//! Host contract for native graphics; backend choice never selects guest logic.
use crate::Result;
#[derive(Clone, Copy, Default)]
pub enum GpuPreference {
    #[default]
    Automatic,
    Integrated,
    Dedicated,
    Device { vendor: u32, device: u32 },
}

enum Backend {
    Wgpu(crate::render_lane::Lane),
    #[cfg(windows)]
    D3d11(super::d3d11::Renderer),
}
pub struct Renderer {
    pub name: String,
    backend: Backend,
    wide: bool,
    bound: Option<u32>,
    edge_textures: std::collections::BTreeMap<u32, u8>,
    edge_draws: u64,
}
impl Renderer {
    pub fn new(api: &str) -> Result<Self> {
        Self::with_gpu_preference(api, GpuPreference::Automatic)
    }
    pub fn with_gpu_preference(api: &str, preference: GpuPreference) -> Result<Self> {
        let backend = match api {
            "vulkan" => Backend::Wgpu(crate::render_lane::Lane::new(super::renderer::Renderer::with_gpu_preference(preference)?)),
            "opengl" => Backend::Wgpu(crate::render_lane::Lane::new(super::renderer::Renderer::with_backend(preference, wgpu::Backend::Gl)?)),
            #[cfg(windows)]
            "d3d11" => Backend::D3d11(super::d3d11::Renderer::with_gpu_preference(preference)?),
            _ => return Err("Unsupported native graphics API".into()),
        };
        let name = match &backend {
            Backend::Wgpu(r) => r.view().name.clone(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.name.clone(),
        };
        Ok(Self {
            name,
            backend,
            wide: false,
            bound: None,
            edge_textures: Default::default(),
            edge_draws: 0,
        })
    }
    pub fn api_label(&self) -> &'static str {
        match self.backend {
            Backend::Wgpu(ref r) => r.view().api_label(),
            #[cfg(windows)]
            Backend::D3d11(_) => "Direct3D 11",
        }
    }
    pub fn log_storage(&self) {
        match &self.backend {
            Backend::Wgpu(r) => r.view().log_storage(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.log_storage(),
        }
    }
    pub fn retained_frame_storage(&self) -> u64 {
        match &self.backend {
            Backend::Wgpu(r) => r.view().retained_frame_storage(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.retained_frame_storage(),
        }
    }
    pub fn presentation(&mut self, p: crate::presentation::Presentation) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.presentation(p),
            #[cfg(windows)]
            Backend::D3d11(r) => r.presentation(p),
        }?;
        self.wide = p.wide;
        Ok(())
    }
    pub fn scene(&mut self, scene: Option<u32>) { self.scene_mode(scene, false); }
    pub fn end_scene(&mut self) {
        if let Backend::Wgpu(r) = &mut self.backend { r.end_scene(); }
    }
    pub fn scene_mode(&mut self, scene: Option<u32>, offline: bool) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.scene(scene, offline),
            #[cfg(windows)]
            Backend::D3d11(r) => r.scene(scene),
        }
    }
    pub fn camera(&mut self, camera: [f32; 2]) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.camera(camera),
            #[cfg(windows)]
            Backend::D3d11(r) => r.camera(camera),
        }
    }
    pub fn finish_frame(&mut self) {
        match &mut self.backend {
            Backend::Wgpu(r) => {
                let mut r = r.ordered();
                r.profile_location(None);
                r.finish_frame();
            }
            #[cfg(windows)]
            Backend::D3d11(r) => r.finish_frame(),
        }
    }
    pub fn target_size(&self, id: u32) -> Result<[u32; 2]> {
        match &self.backend {
            Backend::Wgpu(r) => r.view().target_size(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.target_size(id),
        }
    }
    pub fn maximum_texture_size(&self) -> u32 {
        match &self.backend {
            Backend::Wgpu(r) => r.view().maximum_texture_size(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.maximum_texture_size(),
        }
    }
    pub fn supports_depth16(&self) -> bool {
        match &self.backend {
            Backend::Wgpu(r) => r.view().supports_depth16(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.supports_depth16(),
        }
    }
    pub fn capture_online_frame(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.capture_online_frame(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.capture_online_frame(id),
        }
    }

    pub fn present_online_frame(&mut self, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.present_online_frame(width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.present_online_frame(width, height),
        }
    }

    pub fn profile_location(&mut self, location: Option<(u32, u32)>) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.ordered().profile_location(location),
            #[cfg(windows)]
            Backend::D3d11(_) => {}
        }
    }

    pub fn replay_scene(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.replay_scene(id, width, height),
            #[cfg(windows)]
            Backend::D3d11(_) => Ok(false),
        }
    }

    pub fn present(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.present(id, width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.present(id, width, height),
        }
    }
    pub fn bezel(&mut self, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.bezel(w, h, rgba),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bezel(w, h, rgba),
        }
    }
    pub fn movie_frame(&mut self, rgba: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.movie_frame(rgba),
            #[cfg(windows)]
            Backend::D3d11(r) => r.movie_frame(rgba),
        }
    }
    pub fn movie_present(&mut self, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.movie_present(width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.movie_present(width, height),
        }
    }
    pub fn movie_close(&mut self) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.ordered().movie_close(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.movie_close(),
        }
    }
    pub unsafe fn attach_window(
        &mut self,
        hwnd: isize,
        hinstance: isize,
        width: u32,
        height: u32,
    ) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => unsafe { r.sync()?.attach_window(hwnd, hinstance, width, height) },
            #[cfg(windows)]
            Backend::D3d11(r) => unsafe { r.attach_window(hwnd, hinstance, width, height) },
        }
    }
    pub fn target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.target(id, w, h),
            #[cfg(windows)]
            Backend::D3d11(r) => r.target(id, w, h),
        }
    }
    pub fn ensure_target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.ensure_target(id, w, h),
            #[cfg(windows)]
            Backend::D3d11(r) => r.ensure_target(id, w, h),
        }
    }
    pub fn copy_target(
        &mut self,
        source: u32,
        destination: u32,
        rect: [i32; 4],
        origin: [u32; 2],
    ) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.copy_target(source, destination, rect, origin),
            #[cfg(windows)]
            Backend::D3d11(r) => r.copy_target(source, destination, rect, origin),
        }
    }
    pub fn release_target(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.release_target(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.release_target(id),
        }
    }
    pub fn clear_offscreen_black(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.clear_offscreen_black(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.clear_offscreen_black(id),
        }
    }
    pub fn bind_target(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.bind_target(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bind_target(id),
        }
    }
    pub fn upload(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        self.edge_textures.remove(&id);
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.upload(id, w, h, rgba),
            #[cfg(windows)]
            Backend::D3d11(r) => r.upload(id, w, h, rgba),
        }
    }
    pub fn release_texture(&mut self, id: u32) {
        self.edge_textures.remove(&id);
        if self.bound == Some(id) {
            self.bound = None;
        }
        match &mut self.backend {
            Backend::Wgpu(r) => r.ordered().release_texture(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.release_texture(id),
        }
    }
    pub fn bound_texture(&self) -> Option<u32> {
        self.bound
    }
    pub fn bind_texture(&mut self, id: Option<u32>) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.bind_texture(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bind_texture(id),
        }?;
        self.bound = id;
        Ok(())
    }
    pub fn state(&mut self, state: u32, value: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.state(state, value),
            #[cfg(windows)]
            Backend::D3d11(r) => r.state(state, value),
        }
    }
    pub fn viewport(&mut self, v: [u32; 6]) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.viewport(v),
            #[cfg(windows)]
            Backend::D3d11(r) => r.viewport(v),
        }
    }
    pub fn filter(&mut self, selector: u32, linear: bool) {
        match &mut self.backend {
            Backend::Wgpu(r) => r.filter(selector, linear),
            #[cfg(windows)]
            Backend::D3d11(r) => r.filter(selector, linear),
        }
    }
    pub fn clear(&mut self, flags: u32, color: u32) -> Result<u32> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.clear(flags, color),
            #[cfg(windows)]
            Backend::D3d11(r) => r.clear(flags, color),
        }
    }
    pub fn draw(&mut self, bytes: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.draw_anchored_presentation(bytes, None, None, None),
            #[cfg(windows)]
            Backend::D3d11(r) => r.draw(bytes),
        }
    }
    pub fn draw_anchored(&mut self, bytes: &[u8], player: Option<u8>) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.draw_anchored_presentation(bytes, player, None, None),
            #[cfg(windows)]
            Backend::D3d11(r) => r.draw_anchored(bytes, player),
        }
    }
    pub fn draw_anchored_background(
        &mut self,
        bytes: &[u8],
        player: Option<u8>,
        background_projection: Option<f32>,
    ) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.draw_anchored_presentation(bytes, player, background_projection, None),
            #[cfg(windows)]
            Backend::D3d11(r) => r.draw_anchored_background(bytes, player, background_projection),
        }
    }
    pub fn draw_anchored_presentation(
        &mut self,
        bytes: &[u8],
        player: Option<u8>,
        background_projection: Option<f32>,
        world_scale: Option<f32>,
    ) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => {
                r.draw_anchored_presentation(bytes, player, background_projection, world_scale)
            }
            #[cfg(windows)]
            Backend::D3d11(r) => {
                r.draw_anchored_presentation(bytes, player, background_projection, world_scale)
            }
        }
    }
    pub fn cached_pipeline_count(&self) -> usize {
        match &self.backend {
            Backend::Wgpu(r) => r.view().cached_pipeline_count(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.cached_pipeline_count(),
        }
    }
    pub fn flush(&mut self) -> Result<()> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.flush(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.flush(),
        }
    }
    pub fn readback(&mut self, id: u32) -> Result<Vec<u8>> {
        match &mut self.backend {
            Backend::Wgpu(r) => r.sync()?.readback(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.readback(id),
        }
    }
    /// Host authenticates original landscape pixels at upload, once per texture.
    pub fn landscape_edges(&mut self, id: u32, stage: Option<u8>) {
        if let Some(stage) = stage {
            self.edge_textures.insert(id, stage);
        } else {
            self.edge_textures.remove(&id);
        }
    }
    /// Extend a queued scenery draw from the identified source emitter or a known landscape texture.
    pub fn draw_landscape_edges(
        &mut self,
        bytes: &[u8],
        anchor: Option<u8>,
        projection: Option<f32>,
        scale: Option<f32>,
        edge: Option<(u8, bool)>,
    ) -> Result<()> {
        // The legacy rejection keeps a draw if any corner intersects 4:3.
        // Recheck the final projected actor quad before showing it in the extra margin.
        if self.wide && anchor == Some(16) {
            let opacity = crate::presentation::classic_right_opacity(bytes);
            if opacity == 0. {
                return Ok(());
            }
            if opacity < 1. {
                if let Ok(mut vertices) = <[u8; 128]>::try_from(bytes) {
                    for vertex in vertices.chunks_exact_mut(32) {
                        vertex[19] = (f32::from(vertex[19]) * opacity).round() as u8;
                    }
                    return self.draw_anchored_presentation(&vertices, anchor, projection, scale);
                }
            }
        }
        self.draw_anchored_presentation(bytes, anchor, projection, scale)?;
        let Some((stage, right)) = edge else { return Ok(()); };
        let source_scenery = matches!(anchor, Some(14 | 17)) && self.bound.is_some();
        if !self.wide
            || (!source_scenery
                && (!matches!(anchor, None | Some(15))
                    || self.bound.and_then(|id| self.edge_textures.get(&id)) != Some(&stage)))
        {
            return Ok(());
        }
        let size = match &self.backend {
            Backend::Wgpu(r) => r.view().drawing_source_size(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.drawing_source_size(),
        }?;
        if size != [640, 480] {
            return Ok(());
        }
        let strips = if source_scenery {
            let mut strips = if anchor == Some(17) {
                crate::sand_edges::repeated_scenery(bytes, 320. / 3.)
            } else {
                crate::sand_edges::mirrored_scenery(bytes, 320. / 3.)
            };
            if stage == 2 {
                // Keep the existing Phreeoni right edge rule. Only the left
                // side needs the additional source-scenery coverage.
                strips[1] = self.bound
                    .filter(|id| self.edge_textures.get(id) == Some(&stage))
                    .and_then(|_| crate::sand_edges::mirrored(bytes, 320. / 3.)[1]);
            }
            strips
        } else {
            crate::sand_edges::mirrored(bytes, 320. / 3.)
        };
        for (side, strip) in strips.into_iter().enumerate() {
            // Keep the existing Phreeoni right-edge coverage.
            if stage != 2 && (side == 1) != right { continue; }
            let Some(q) = strip else { continue; };
            self.draw_anchored_presentation(&q, anchor.filter(|&tag| matches!(tag, 14 | 17)), projection, scale)?;
            self.edge_draws += 1;
            if self.edge_draws == 1 {
                eprintln!("RBO_VISUAL Stage {stage} landscape edge extension active: native_wide=true original_scale=true");
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod edge_tests {
    use super::*;

    #[test]
    fn stencil_keeps_mouth_pixels_in_front_of_a_later_pillar_draw() {
        fn quad(left: f32, right: f32, color: u32) -> [u8; 128] {
            let mut vertices = [0; 128];
            for (i, v) in vertices.chunks_exact_mut(32).enumerate() {
                let x = if i % 2 == 0 { left } else { right };
                let y = if i < 2 { 100.0f32 } else { 300. };
                v[..4].copy_from_slice(&x.to_le_bytes());
                v[4..8].copy_from_slice(&y.to_le_bytes());
                v[12..16].copy_from_slice(&1.0f32.to_le_bytes());
                v[16..20].copy_from_slice(&color.to_le_bytes());
            }
            vertices
        }
        for api in ["vulkan", #[cfg(windows)] "d3d11"] {
            for (wide, size) in [(false, [640, 480]), (true, [1280, 720])] {
                let mut r = Renderer::new(api).unwrap();
                r.presentation(crate::presentation::Presentation::new(wide, size).unwrap()).unwrap();
                r.scene(Some(0));
                r.target(1, 640, 480).unwrap();
                r.clear(3, 0xff000000).unwrap();
                assert_eq!(r.clear(4, 0).unwrap(), 0);
                let mouth = quad(300., 360., 0xffff0000);
                r.draw(&mouth).unwrap();
                for (state, value) in [(52, 1), (56, 8), (55, 5), (19, 1), (20, 2)] {
                    r.state(state, value).unwrap();
                }
                r.draw(&mouth).unwrap();
                r.clear(2, 0).unwrap();
                for (state, value) in [(56, 3), (57, 255), (55, 1), (19, 5), (20, 6)] {
                    r.state(state, value).unwrap();
                }
                let pillar = quad(180., 420., 0xff0000ff);
                r.draw(&pillar).unwrap();
                let pixel = |x: usize| (200 * 640 + x) * 4;
                let pixels = r.readback(1).unwrap();
                assert_eq!(&pixels[pixel(330)..pixel(330) + 4], &[255, 0, 0, 255]);
                assert_eq!(&pixels[pixel(230)..pixel(230) + 4], &[0, 0, 255, 255]);
                r.clear(4, 0).unwrap();
                r.draw(&pillar).unwrap();
                let pixels = r.readback(1).unwrap();
                assert_eq!(&pixels[pixel(330)..pixel(330) + 4], &[0, 0, 255, 255]);
            }
        }
    }

    #[test]
    fn extension_requires_wide_room_authentication_and_does_not_survive_texture_reuse() {
        for api in [
            "vulkan",
            #[cfg(windows)]
            "d3d11",
        ] {
            let mut r = Renderer::new(api).unwrap();
            r.presentation(crate::presentation::Presentation::new(true, [1280, 720]).unwrap())
                .unwrap();
            r.scene(Some(0));
            r.target(1, 640, 480).unwrap();
            let mut q = [0; 128];
            for (i, v) in q.chunks_exact_mut(32).enumerate() {
                for (off, n) in [
                    (0, if i % 2 == 0 { -0.5f32 } else { 639.5 }),
                    (4, if i < 2 { -0.5f32 } else { 479.5 }),
                    (8, 0.5),
                    (12, 0.002),
                    (24, (i % 2) as f32),
                    (28, (i / 2) as f32),
                ] {
                    v[off..off + 4].copy_from_slice(&n.to_le_bytes());
                }
                v[16..20].copy_from_slice(&0xffffffffu32.to_le_bytes());
            }
            r.upload(7, 1, 1, &[220, 180, 80, 255]).unwrap();
            r.bind_texture(Some(7)).unwrap();
            r.draw_landscape_edges(&q, None, None, None, Some((2, false))).unwrap();
            assert_eq!(r.edge_draws, 0);
            r.landscape_edges(7, Some(2));
            r.draw_landscape_edges(&q, None, None, None, None).unwrap();
            assert_eq!(r.edge_draws, 0);
            r.draw_landscape_edges(&q, None, None, None, Some((2, false))).unwrap();
            assert_eq!(r.edge_draws, 2);
            assert!(r
                .readback(1)
                .unwrap()
                .chunks_exact(4)
                .all(|p| p == [220, 180, 80, 255]));
            r.landscape_edges(7, Some(1));
            r.draw_landscape_edges(&q, None, None, None, Some((3, true))).unwrap();
            assert_eq!(r.edge_draws, 2);
            r.draw_landscape_edges(&q, None, None, None, Some((1, false))).unwrap();
            assert_eq!(r.edge_draws, 3);
            r.upload(7, 1, 1, &[255, 0, 0, 255]).unwrap();
            r.draw_landscape_edges(&q, None, None, None, Some((2, false))).unwrap();
            assert_eq!(r.edge_draws, 3);
            for vertex in q.chunks_exact_mut(32) {
                vertex[12..16].copy_from_slice(&1.0f32.to_le_bytes());
            }
            r.draw_landscape_edges(&q, None, None, None, Some((1, true))).unwrap();
            assert_eq!(r.edge_draws, 3);
            r.draw_landscape_edges(&q, Some(14), None, None, Some((1, true))).unwrap();
            assert_eq!(r.edge_draws, 4);
            r.landscape_edges(7, Some(2));
            r.release_texture(7);
            assert!(r.edge_textures.is_empty());
            assert_eq!(r.bound, None);
        }
    }
}
