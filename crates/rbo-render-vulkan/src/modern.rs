//! Host contract for native graphics; backend choice never selects guest logic.
use crate::Result;
enum Backend {
    Vulkan(super::renderer::Renderer),
    #[cfg(windows)]
    D3d11(super::d3d11::Renderer),
}
pub struct Renderer {
    pub name: String,
    backend: Backend,
    wide: bool,
    bound: Option<u32>,
    edge_textures: std::collections::BTreeSet<u32>,
    edge_draws: u64,
}
impl Renderer {
    pub fn new(api: &str) -> Result<Self> {
        let backend = match api {
            "vulkan" => Backend::Vulkan(super::renderer::Renderer::new()?),
            #[cfg(windows)]
            "d3d11" => Backend::D3d11(super::d3d11::Renderer::new()?),
            _ => return Err("Unsupported native graphics API".into()),
        };
        let name = match &backend {
            Backend::Vulkan(r) => r.name.clone(),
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
            Backend::Vulkan(_) => "Vulkan",
            #[cfg(windows)]
            Backend::D3d11(_) => "Direct3D 11",
        }
    }
    pub fn log_storage(&self) {
        match &self.backend {
            Backend::Vulkan(r) => r.log_storage(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.log_storage(),
        }
    }
    pub fn retained_frame_storage(&self) -> u64 {
        match &self.backend {
            Backend::Vulkan(r) => r.retained_frame_storage(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.retained_frame_storage(),
        }
    }
    pub fn presentation(&mut self, p: crate::presentation::Presentation) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.presentation(p),
            #[cfg(windows)]
            Backend::D3d11(r) => r.presentation(p),
        }?;
        self.wide = p.wide;
        Ok(())
    }
    pub fn scene(&mut self, scene: Option<u32>) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.scene(scene),
            #[cfg(windows)]
            Backend::D3d11(r) => r.scene(scene),
        }
    }
    pub fn camera(&mut self, camera: [f32; 2]) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.camera(camera),
            #[cfg(windows)]
            Backend::D3d11(r) => r.camera(camera),
        }
    }
    pub fn finish_frame(&mut self) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.finish_frame(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.finish_frame(),
        }
    }
    pub fn target_size(&self, id: u32) -> Result<[u32; 2]> {
        match &self.backend {
            Backend::Vulkan(r) => r.target_size(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.target_size(id),
        }
    }
    pub fn maximum_texture_size(&self) -> u32 {
        match &self.backend {
            Backend::Vulkan(r) => r.maximum_texture_size(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.maximum_texture_size(),
        }
    }
    pub fn supports_depth16(&self) -> bool {
        match &self.backend {
            Backend::Vulkan(r) => r.supports_depth16(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.supports_depth16(),
        }
    }
    pub fn capture_online_frame(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.capture_online_frame(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.capture_online_frame(id),
        }
    }

    pub fn present_online_frame(&mut self, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.present_online_frame(width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.present_online_frame(width, height),
        }
    }

    pub fn present(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.present(id, width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.present(id, width, height),
        }
    }
    pub fn bezel(&mut self, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.bezel(w, h, rgba),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bezel(w, h, rgba),
        }
    }
    pub fn movie_frame(&mut self, rgba: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.movie_frame(rgba),
            #[cfg(windows)]
            Backend::D3d11(r) => r.movie_frame(rgba),
        }
    }
    pub fn movie_present(&mut self, width: u32, height: u32) -> Result<bool> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.movie_present(width, height),
            #[cfg(windows)]
            Backend::D3d11(r) => r.movie_present(width, height),
        }
    }
    pub fn movie_close(&mut self) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.movie_close(),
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
            Backend::Vulkan(r) => unsafe { r.attach_window(hwnd, hinstance, width, height) },
            #[cfg(windows)]
            Backend::D3d11(r) => unsafe { r.attach_window(hwnd, hinstance, width, height) },
        }
    }
    pub fn target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.target(id, w, h),
            #[cfg(windows)]
            Backend::D3d11(r) => r.target(id, w, h),
        }
    }
    pub fn ensure_target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.ensure_target(id, w, h),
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
            Backend::Vulkan(r) => r.copy_target(source, destination, rect, origin),
            #[cfg(windows)]
            Backend::D3d11(r) => r.copy_target(source, destination, rect, origin),
        }
    }
    pub fn release_target(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.release_target(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.release_target(id),
        }
    }
    pub fn clear_offscreen_black(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.clear_offscreen_black(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.clear_offscreen_black(id),
        }
    }
    pub fn bind_target(&mut self, id: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.bind_target(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bind_target(id),
        }
    }
    pub fn upload(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        self.edge_textures.remove(&id);
        match &mut self.backend {
            Backend::Vulkan(r) => r.upload(id, w, h, rgba),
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
            Backend::Vulkan(r) => r.release_texture(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.release_texture(id),
        }
    }
    pub fn bind_texture(&mut self, id: Option<u32>) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.bind_texture(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.bind_texture(id),
        }?;
        self.bound = id;
        Ok(())
    }
    pub fn state(&mut self, state: u32, value: u32) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.state(state, value),
            #[cfg(windows)]
            Backend::D3d11(r) => r.state(state, value),
        }
    }
    pub fn viewport(&mut self, v: [u32; 6]) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.viewport(v),
            #[cfg(windows)]
            Backend::D3d11(r) => r.viewport(v),
        }
    }
    pub fn filter(&mut self, selector: u32, linear: bool) {
        match &mut self.backend {
            Backend::Vulkan(r) => r.filter(selector, linear),
            #[cfg(windows)]
            Backend::D3d11(r) => r.filter(selector, linear),
        }
    }
    pub fn clear(&mut self, flags: u32, color: u32) -> Result<u32> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.clear(flags, color),
            #[cfg(windows)]
            Backend::D3d11(r) => r.clear(flags, color),
        }
    }
    pub fn draw(&mut self, bytes: &[u8]) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.draw(bytes),
            #[cfg(windows)]
            Backend::D3d11(r) => r.draw(bytes),
        }
    }
    pub fn draw_anchored(&mut self, bytes: &[u8], player: Option<u8>) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.draw_anchored(bytes, player),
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
            Backend::Vulkan(r) => r.draw_anchored_background(bytes, player, background_projection),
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
            Backend::Vulkan(r) => {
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
            Backend::Vulkan(r) => r.cached_pipeline_count(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.cached_pipeline_count(),
        }
    }
    pub fn flush(&mut self) -> Result<()> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.flush(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.flush(),
        }
    }
    pub fn readback(&mut self, id: u32) -> Result<Vec<u8>> {
        match &mut self.backend {
            Backend::Vulkan(r) => r.readback(id),
            #[cfg(windows)]
            Backend::D3d11(r) => r.readback(id),
        }
    }
    /// Host authenticates original landscape pixels at upload, once per texture.
    pub fn landscape_edges(&mut self, id: u32, eligible: bool) {
        if eligible {
            self.edge_textures.insert(id);
        } else {
            self.edge_textures.remove(&id);
        }
    }
    /// Enabled only by the queued Stage2/Area8 metadata. Original draws always run.
    pub fn draw_landscape_edges(
        &mut self,
        bytes: &[u8],
        anchor: Option<u8>,
        projection: Option<f32>,
        scale: Option<f32>,
        phreeoni: bool,
    ) -> Result<()> {
        self.draw_anchored_presentation(bytes, anchor, projection, scale)?;
        if !phreeoni
            || !self.wide
            || anchor.is_some()
            || !self
                .bound
                .is_some_and(|id| self.edge_textures.contains(&id))
        {
            return Ok(());
        }
        let size = match &self.backend {
            Backend::Vulkan(r) => r.drawing_source_size(),
            #[cfg(windows)]
            Backend::D3d11(r) => r.drawing_source_size(),
        }?;
        if size != [640, 480] {
            return Ok(());
        }
        for q in crate::sand_edges::mirrored(bytes, 320. / 3.)
            .into_iter()
            .flatten()
        {
            self.draw_anchored_presentation(&q, None, projection, None)?;
            self.edge_draws += 1;
            if self.edge_draws == 1 {
                eprintln!("RBO_VISUAL Phreeoni arena landscape edge extension active: native_wide=true original_scale=true");
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod edge_tests {
    use super::*;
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
            r.draw_landscape_edges(&q, None, None, None, true).unwrap();
            assert_eq!(r.edge_draws, 0);
            r.landscape_edges(7, true);
            r.draw_landscape_edges(&q, None, None, None, false).unwrap();
            assert_eq!(r.edge_draws, 0);
            r.draw_landscape_edges(&q, None, None, None, true).unwrap();
            assert_eq!(r.edge_draws, 2);
            assert!(r
                .readback(1)
                .unwrap()
                .chunks_exact(4)
                .all(|p| p == [220, 180, 80, 255]));
            r.upload(7, 1, 1, &[255, 0, 0, 255]).unwrap();
            r.draw_landscape_edges(&q, None, None, None, true).unwrap();
            assert_eq!(r.edge_draws, 2);
            r.landscape_edges(7, true);
            r.release_texture(7);
            assert!(r.edge_textures.is_empty());
            assert_eq!(r.bound, None);
        }
    }
}
