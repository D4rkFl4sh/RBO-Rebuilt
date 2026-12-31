//! Native Direct3D11 frontend; presentation transforms match the Vulkan frontend.
//! Commands retain their resources and preserve transparent ordering and copy barriers.
use crate::Result;
use std::{collections::BTreeMap, sync::Arc};
mod gpu;
#[cfg(test)]
mod tests;
struct Texture {
    image: gpu::Image,
}
struct Target {
    source: [u32; 2],
    gpu: gpu::Target,
    width: u32,
    height: u32,
}
// Every source draw contains at most two triangles. Keep its GPU copy inline
// instead of allocating and freeing a separate heap block for every sprite.
#[derive(Clone, Debug, PartialEq, Eq)]
struct VertexBytes {
    bytes: [u8; 192],
    len: usize,
}
impl VertexBytes {
    fn new() -> Self {
        Self {
            bytes: [0; 192],
            len: 0,
        }
    }
    fn extend_from_slice(&mut self, bytes: &[u8]) {
        let end = self.len + bytes.len();
        self.bytes[self.len..end].copy_from_slice(bytes);
        self.len = end;
    }
}
impl std::ops::Deref for VertexBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}
impl std::ops::DerefMut for VertexBytes {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.len]
    }
}
enum Command {
    Clear(Arc<Target>, u32, u32),
    Copy {
        source: Arc<Target>,
        destination: Arc<Target>,
        rect: [u32; 4],
        origin: [u32; 2],
    },
    Draw {
        target: Arc<Target>,
        texture: Arc<Texture>,
        vertices: VertexBytes,
        state: [u32; 64],
        viewport: [u32; 6],
        logical_viewport: [f32; 4],
        scissor: [u32; 4],
        linear: [bool; 2],
        textured: bool,
    },
}
/// Merge only adjacent draws with identical complete source render state.
/// Clear/copy operations, textures and transparency ordering remain barriers.
fn compatible_draws(a: &Command, b: &Command) -> bool {
    match (a, b) {
        (
            Command::Draw {
                target: a,
                texture: at,
                state: ast,
                viewport: av,
                logical_viewport: al,
                scissor: ac,
                linear: af,
                textured: ax,
                ..
            },
            Command::Draw {
                target: b,
                texture: bt,
                state: bst,
                viewport: bv,
                logical_viewport: bl,
                scissor: bc,
                linear: bf,
                textured: bx,
                ..
            },
        ) => {
            Arc::ptr_eq(a, b)
                && Arc::ptr_eq(at, bt)
                && ast == bst
                && av == bv
                && al == bl
                && ac == bc
                && af == bf
                && ax == bx
        }
        _ => false,
    }
}

pub struct Renderer {
    geometry: Vec<Option<crate::frontend::Geometry<VertexBytes>>>,
    geometry_slots: [u16; 1024],
    presentation: crate::presentation::Presentation,
    scene: Option<u32>,
    camera: [f32; 2],
    resampled_copies: u64,
    movie: Option<Arc<Texture>>,
    online_frame: Option<(Arc<Texture>, [u32; 2], Option<u32>)>,
    bezel: Option<(Arc<Texture>, [u32; 2])>,
    gpu: gpu::Gpu,
    targets: BTreeMap<u32, Arc<Target>>,
    textures: BTreeMap<u32, Arc<Texture>>,
    white: Arc<Texture>,
    current: u32,
    bound: Option<u32>,
    state: [u32; 64],
    viewport: [u32; 6],
    linear: [bool; 2],
    commands: Vec<Command>,
    frame_prepared: Vec<u32>,
    vertices: Vec<u8>,
    metrics: Metrics,
    pub name: String,
}
#[derive(Default)]
struct Metrics {
    since: Option<std::time::Instant>,
    flushes: u64,
    draws: u64,
    nanos: u128,
}
impl Metrics {
    fn record(&mut self, start: std::time::Instant, draws: u64) {
        let since = *self.since.get_or_insert(start);
        self.nanos += start.elapsed().as_nanos();
        self.flushes += 1;
        self.draws += draws;
        if since.elapsed().as_secs() >= 10 {
            eprintln!("RBO_PROFILE Direct3D11 CPU encode+submit: flushes={} draws={} total_ms={:.3} wall_ms={:.3}",self.flushes,self.draws,self.nanos as f64/1e6,since.elapsed().as_secs_f64()*1000.);
            *self = Self::default();
        }
    }
}
impl Renderer {
    crate::frontend::impl_frontend!(|_: &Self| false);

    pub fn new() -> Result<Self> {
        Self::with_gpu_preference(crate::modern::GpuPreference::Automatic)
    }
    pub(crate) fn with_gpu_preference(preference: crate::modern::GpuPreference) -> Result<Self> {
        let gpu = gpu::Gpu::new(preference)?;
        let name = gpu.name.clone();
        let white = Arc::new(Texture {
            image: gpu.image(1, 1, Some(&[255; 4]))?,
        });
        let mut state = [0; 64];
        state[19] = 2;
        state[20] = 1;
        state[23] = 4;
        state[25] = 8;
        Ok(Self {
            presentation: Default::default(),
            geometry: Vec::new(),
            geometry_slots: [0; 1024],
            scene: None,
            camera: [0.; 2],
            resampled_copies: 0,
            movie: None,
            online_frame: None,
            bezel: None,
            gpu,
            targets: Default::default(),
            textures: Default::default(),
            white,
            current: 0,
            bound: None,
            state,
            viewport: [0, 0, 640, 480, 0f32.to_bits(), 1f32.to_bits()],
            linear: [false; 2],
            commands: Vec::new(),
            frame_prepared: Vec::new(),
            vertices: Vec::new(),
            metrics: Default::default(),
            name,
        })
    }
    /// Caller keeps the native HWND alive until this renderer is dropped.
    pub unsafe fn attach_window(
        &mut self,
        hwnd: isize,
        _instance: isize,
        width: u32,
        height: u32,
    ) -> Result<()> {
        self.gpu.attach(hwnd, width, height)
    }

    pub fn target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err("Invalid D3D11 target dimensions".into());
        }
        if self.targets.contains_key(&id) {
            return Ok(());
        }
        let source = [w, h];
        let [width, height] = self.presentation.extent(source);
        let t = Arc::new(Target {
            source,
            gpu: self.gpu.target(width, height)?,
            width,
            height,
        });
        self.commands.push(Command::Clear(t.clone(), 7, 0));
        self.targets.insert(id, t);
        self.mark_frame_target(id);
        self.current = id;
        Ok(())
    }
    pub fn upload(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        let t = self.owned_image(w, h, rgba)?;
        self.textures.insert(id, t);
        Ok(())
    }
    fn owned_image(&self, w: u32, h: u32, rgba: &[u8]) -> Result<Arc<Texture>> {
        if w == 0 || h == 0 || w > 4096 || h > 4096 || rgba.len() != w as usize * h as usize * 4 {
            return Err("Invalid D3D11 image".into());
        }
        Ok(Arc::new(Texture {
            image: self.gpu.image(w, h, Some(rgba))?,
        }))
    }
    pub fn release_texture(&mut self, id: u32) {
        self.textures.remove(&id);
        if self.bound == Some(id) {
            self.bound = None;
        }
    }
    pub fn maximum_texture_size(&self) -> u32 {
        self.gpu.max_texture.min(4096)
    }
    pub fn supports_depth16(&self) -> bool {
        self.gpu.supports_depth16()
    }
    pub fn cached_pipeline_count(&self) -> usize {
        self.gpu.pipeline_count()
    }
    pub fn retained_frame_storage(&self) -> u64 {
        self.gpu.vertex_capacity() as u64 + 32
    }
    pub fn log_storage(&self) {
        self.gpu.log_memory_segments();
        let targets: u64 = self
            .targets
            .values()
            .map(|t| u64::from(t.width) * u64::from(t.height) * 8)
            .sum();
        let textures: u64 = self
            .textures
            .values()
            .map(|t| u64::from(t.image.width) * u64::from(t.image.height) * 4)
            .sum();
        let presentation_bytes: u64 = self.movie.iter()
            .chain(self.bezel.iter().map(|v| &v.0))
            .chain(self.online_frame.iter().map(|v| &v.0))
            .map(|t| u64::from(t.image.width) * u64::from(t.image.height) * 4)
            .sum();
        eprintln!("RBO_RENDER D3D11 requested_target_bytes={targets} requested_texture_bytes={textures} presentation_texture_bytes={presentation_bytes} targets={} textures={} native_wide={} render={}x{} note=allocation_sizes_not_resident_vram",self.targets.len(),self.textures.len(),self.presentation.wide,self.presentation.size[0],self.presentation.size[1]);
    }
    pub fn bezel(&mut self, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        self.bezel = Some((self.owned_image(w, h, rgba)?, [w, h]));
        Ok(())
    }
    pub fn movie_frame(&mut self, rgba: &[u8]) -> Result<()> {
        if rgba.len() != 640 * 480 * 4 {
            return Err("Movie frame must be640x480 RGBA".into());
        }
        if let Some(t) = &self.movie {
            self.gpu.update(&t.image, rgba)?;
        } else {
            self.movie = Some(self.owned_image(640, 480, rgba)?);
        }
        Ok(())
    }
    pub fn movie_close(&mut self) {
        self.movie = None;
    }
    pub fn movie_present(&mut self, width: u32, height: u32) -> Result<bool> {
        self.flush()?;
        let t = self
            .movie
            .as_ref()
            .ok_or("D3D11 movie frame missing")?
            .clone();
        let output =
            crate::presentation::Presentation::default().output([640, 480], [width, height], None);
        let bezel = self.bezel.as_ref().map(|(t, s)| {
            (
                &t.image,
                crate::presentation::bezel_viewport(*s, [width, height]),
            )
        });
        self.gpu.present(&t.image, width, height, output, bezel)
    }
    pub fn present(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        self.flush()?;
        let t = self
            .targets
            .get(&id)
            .ok_or("D3D11 presentation target missing")?
            .clone();
        let output = self
            .presentation
            .output(t.source, [width, height], self.scene);
        let bezel = if !crate::presentation::Presentation::playable(self.scene) {
            self.bezel.as_ref().map(|(t, s)| {
                (
                    &t.image,
                    crate::presentation::bezel_viewport(*s, [width, height]),
                )
            })
        } else {
            None
        };
        let result = self.gpu.present(&t.gpu.image, width, height, output, bezel);
        self.finish_frame();
        result
    }
    pub fn capture_online_frame(&mut self, id: u32) -> Result<()> {
        self.flush()?;
        let target = self.targets.get(&id).ok_or("Online D3D11 presentation target missing")?.clone();
        let image = &target.gpu.image;
        if self.online_frame.as_ref().is_none_or(|(texture, _, _)|
            [texture.image.width, texture.image.height] != [image.width, image.height]) {
            self.online_frame = Some((Arc::new(Texture { image: self.gpu.image(image.width, image.height, None)? }), target.source, self.scene));
        }
        let (texture, source, scene) = self.online_frame.as_mut().unwrap();
        *source = target.source;
        *scene = self.scene;
        self.gpu.copy(image, &texture.image, [0, 0, image.width, image.height], [0, 0]);
        self.finish_frame();
        Ok(())
    }

    pub fn present_online_frame(&mut self, width: u32, height: u32) -> Result<bool> {
        let Some((texture, source, scene)) = self.online_frame.as_ref() else { return Ok(false); };
        let output = self.presentation.output(*source, [width, height], *scene);
        let bezel = if !crate::presentation::Presentation::playable(*scene) {
            self.bezel.as_ref().map(|(t, s)| (&t.image, crate::presentation::bezel_viewport(*s, [width, height])))
        } else { None };
        self.gpu.present(&texture.image, width, height, output, bezel)
    }

    pub fn readback(&mut self, id: u32) -> Result<Vec<u8>> {
        self.flush()?;
        let t = self
            .targets
            .get(&id)
            .ok_or("D3D11 readback target missing")?;
        let pixels = self.gpu.readback(&t.gpu.image)?;
        self.presentation.source_readback(t.source, pixels)
    }
    pub fn flush(&mut self) -> Result<()> {
        if self.commands.is_empty() {
            return Ok(());
        }
        // Reuse allocations. Merge adjacent equivalent draws only; never sort sprites.
        let start = std::time::Instant::now();
        let mut draws = 0;
        let mut i = 0;
        while i < self.commands.len() {
            match &self.commands[i] {
                Command::Clear(t, flags, color) => {
                    self.gpu.clear(&t.gpu, *flags, *color);
                    i += 1;
                }
                Command::Copy {
                    source,
                    destination,
                    rect,
                    origin,
                } => {
                    self.gpu
                        .copy(&source.gpu.image, &destination.gpu.image, *rect, *origin);
                    i += 1;
                }
                Command::Draw {
                    target,
                    texture,
                    state,
                    viewport,
                    logical_viewport,
                    scissor,
                    linear,
                    textured,
                    ..
                } => {
                    let mut end = i + 1;
                    while end < self.commands.len()
                        && compatible_draws(&self.commands[i], &self.commands[end])
                    {
                        end += 1;
                    }
                    let stream: &[u8] = if end == i + 1 {
                        let Command::Draw { vertices, .. } = &self.commands[i] else { unreachable!() };
                        vertices
                    } else {
                        self.vertices.clear();
                        self.vertices.reserve((end-i)*192);
                        for c in &self.commands[i..end] {
                            if let Command::Draw { vertices, .. } = c {
                                self.vertices.extend_from_slice(vertices);
                            }
                        }
                        &self.vertices
                    };
                    self.gpu.draw(
                        &target.gpu,
                        &texture.image,
                        stream,
                        *state,
                        *logical_viewport,
                        *viewport,
                        *scissor,
                        *linear,
                        *textured,
                    )?;
                    draws += 1;
                    i = end;
                }
            }
        }
        self.commands.clear();
        self.metrics.record(start, draws);
        Ok(())
    }

    pub fn copy_target(
        &mut self,
        source: u32,
        destination: u32,
        rect: [i32; 4],
        origin: [u32; 2],
    ) -> Result<()> {
        let src = self
            .targets
            .get(&source)
            .ok_or("Unknown D3D11 copy source")?
            .clone();
        let dst = self
            .targets
            .get(&destination)
            .ok_or("Unknown D3D11 copy destination")?
            .clone();
        if source == destination
            || rect[0] < 0
            || rect[1] < 0
            || rect[2] <= rect[0]
            || rect[3] <= rect[1]
        {
            return Err("Invalid/aliasing D3D11 copy rectangle".into());
        }
        let r = rect.map(|v| v as u32);
        if r[2] > src.source[0]
            || r[3] > src.source[1]
            || origin[0]
                .checked_add(r[2] - r[0])
                .is_none_or(|v| v > dst.source[0])
            || origin[1]
                .checked_add(r[3] - r[1])
                .is_none_or(|v| v > dst.source[1])
        {
            return Err("Copy outside source logical surface".into());
        }
        if src.source != dst.source
            && (self.presentation.extent(src.source) != src.source
                || self.presentation.extent(dst.source) != dst.source)
        {
            // Rare source-sized capture/thumbnail blits. Keep the common full
            // framebuffer copy on the ordered GPU path below. The source API
            // still addresses its original canvas, including gallery captures.
            let pixels = self.readback(source)?;
            let [sx, sy] = if self.presentation.renders_native(dst.source) {
                self.presentation.scale()
            } else {
                [1., 1.]
            };
            let shift = if self.presentation.applies(dst.source) {
                self.presentation.shift()
            } else {
                0.
            };
            let x0 = ((origin[0] as f32 + shift) * sx).round() as u32;
            let y0 = (origin[1] as f32 * sy).round() as u32;
            let w = ((origin[0] as f32 + (r[2] - r[0]) as f32 + shift) * sx).round() as u32 - x0;
            let h = ((origin[1] + r[3] - r[1]) as f32 * sy).round() as u32 - y0;
            if w == 0 || h == 0 || x0 + w > dst.width || y0 + h > dst.height {
                return Err("Scaled copy outside physical destination".into());
            }
            let mut patch = Vec::with_capacity(w as usize * h as usize * 4);
            for y in 0..h {
                for x in 0..w {
                    let sx = r[0] + ((u64::from(x) * u64::from(r[2] - r[0])) / u64::from(w)) as u32;
                    let sy = r[1] + ((u64::from(y) * u64::from(r[3] - r[1])) / u64::from(h)) as u32;
                    let i = ((sy * src.source[0] + sx) * 4) as usize;
                    patch.extend_from_slice(&pixels[i..i + 4]);
                }
            }
            self.gpu
                .patch(&dst.gpu.image, [x0, y0, x0 + w, y0 + h], &patch)?;
            self.resampled_copies += 1;
            return Ok(());
        }
        let (r, origin) = self
            .presentation
            .copy_rect(src.source, dst.source, r, origin)?;
        let w = r[2] - r[0];
        let h = r[3] - r[1];
        if r[2] > src.width
            || r[3] > src.height
            || origin[0].checked_add(w).is_none_or(|x| x > dst.width)
            || origin[1].checked_add(h).is_none_or(|y| y > dst.height)
        {
            return Err("D3D11 copy outside surface".into());
        }
        let complete_frame = src.source == [640, 480]
            && dst.source == [640, 480]
            && r == [0, 0, src.width, src.height]
            && origin == [0, 0];
        self.commands.push(Command::Copy {
            source: src,
            destination: dst,
            rect: r,
            origin,
        });
        // A complete framebuffer copy initializes the destination's margins as
        // well. Later HUD draws must not erase the copied world background.
        if complete_frame {
            self.mark_frame_target(destination);
        }
        Ok(())
    }
}
