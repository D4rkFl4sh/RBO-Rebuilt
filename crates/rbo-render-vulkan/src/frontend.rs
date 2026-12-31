//! Shared command capture and presentation transforms for Vulkan and Direct3D11.
//! Only resource allocation, GPU execution and presentation differ by API.
// Only pure screen-space geometry is cached. Resources and mutable draw state
// are taken from the current command even for identical vertex input.
#[derive(PartialEq, Eq)]
pub(crate) struct GeometryKey {
    pub presentation: crate::presentation::Presentation,
    pub source: [u32; 2],
    pub camera: [u32; 2],
    pub player: Option<u8>,
    pub projection: Option<u32>,
    pub scale: Option<u32>,
    pub textured: bool,
    pub viewport: [u32;6],
}
pub(crate) struct Geometry<V> {
    pub key: GeometryKey,
    pub input: [u8; 128],
    pub len: usize,
    pub vertices: V,
    pub logical: [f32;4],
    pub physical: [u32;6],
    pub scissor: [u32;4],
}

// Candidate only. A stale index or collision still requires exact input and key equality.
#[inline]
pub(crate) fn sprite_bucket(bytes: &[u8]) -> usize {
    let word = |i: usize| u32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
    let h = word(0) ^ word(4).rotate_left(13) ^ word(24).rotate_left(7) ^ word(28).rotate_left(19);
    (h.wrapping_mul(0x9e3779b9) >> 22) as usize
}

pub(crate) fn stencil_key(state: &[u32; 64]) -> [u32; 5] {
    if state[52] == 0 {
        return [0; 5];
    }
    // DX7 defaults: KEEP on every outcome, ALWAYS compare, full masks.
    [1, state[53].max(1), state[54].max(1), state[55].max(1),
        if state[56] == 0 { 8 } else { state[56] }]
}

/// Reject only whole primitives beyond one common clip plane. Coordinates
/// already include camera and widescreen shifts. Leave a pixel of margin
/// for the shader's half-pixel offset and rasterization rounding.
#[inline]
pub(crate) fn outside_viewport(vertices: &[u8], [left, top, width, height]: [f32; 4]) -> bool {
    let mut planes = 0b1111u8;
    for vertex in vertices.chunks_exact(32) {
        let x = f32::from_le_bytes(vertex[..4].try_into().unwrap());
        let y = f32::from_le_bytes(vertex[4..8].try_into().unwrap());
        planes &= u8::from(x < left - 1.)
            | (u8::from(x > left + width + 1.) << 1)
            | (u8::from(y < top - 1.) << 2)
            | (u8::from(y > top + height + 1.) << 3);
        if planes == 0 { return false; }
    }
    planes != 0
}

macro_rules! impl_frontend {
    ($compact:expr) => {
        pub(crate) fn drawing_source_size(&self)->Result<[u32;2]>{self.target_size(self.current)}
        pub fn presentation(&mut self, p: crate::presentation::Presentation) -> Result<()> {
            if self.presentation != p && !self.targets.is_empty() {
                return Err("Cannot change render canvas during a session".into());
            }
            self.presentation = p;
            Ok(())
        }
        pub fn scene(&mut self, scene: Option<u32>) {
            self.scene = scene;
        }
        pub fn camera(&mut self, camera: [f32; 2]) {
            self.camera = camera;
        }
        pub fn finish_frame(&mut self) {
            self.frame_prepared.clear();
        }
        fn mark_frame_target(&mut self, id: u32) -> bool {
            if self.frame_prepared.contains(&id) {
                false
            } else {
                self.frame_prepared.push(id);
                true
            }
        }
        pub fn target_size(&self, id: u32) -> Result<[u32; 2]> {
            let t = self
                .targets
                .get(&id)
                .ok_or("Unknown native graphics target")?;
            Ok(t.source)
        }
        pub fn ensure_target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
            let current = self.current;
            if let Some(t) = self.targets.get(&id) {
                if t.source != [w, h] {
                    return Err("native graphics target size changed".into());
                }
            }
            self.target(id, w, h)?;
            self.current = current;
            Ok(())
        }
        /// A queued draw/copy retains its own target reference until submission.
        pub fn release_target(&mut self, id: u32) -> Result<()> {
            if self.current == id {
                return Err("Cannot release currently bound render target".into());
            }
            self.targets.remove(&id);
            self.frame_prepared.retain(|&prepared| prepared != id);
            Ok(())
        }
        pub fn clear_offscreen_black(&mut self, id: u32) -> Result<()> {
            let target = self.targets.get(&id).ok_or("Missing offscreen clear target")?.clone();
            self.commands.push(Command::Clear(target, 1, 0));
            self.mark_frame_target(id);
            Ok(())
        }
        pub fn bind_target(&mut self, id: u32) -> Result<()> {
            if !self.targets.contains_key(&id) {
                return Err("Unknown native graphics target".into());
            }
            self.current = id;
            Ok(())
        }
        pub fn bind_texture(&mut self, id: Option<u32>) -> Result<()> {
            if id.is_some_and(|id| !self.textures.contains_key(&id)) {
                return Err("Unuploaded native graphics texture".into());
            }
            self.bound = id;
            Ok(())
        }
        pub fn state(&mut self, state: u32, value: u32) -> Result<()> {
            if state >= 64 {
                return Err("native graphics render state index".into());
            }
            self.state[state as usize] = value;
            Ok(())
        }
        pub fn viewport(&mut self, v: [u32; 6]) {
            self.viewport = v;
        }
        pub fn filter(&mut self, selector: u32, linear: bool) {
            self.linear[if selector == 5 { 0 } else { 1 }] = linear;
        }
        pub fn clear(&mut self, flags: u32, color: u32) -> Result<u32> {
            let target = self
                .targets
                .get(&self.current)
                .ok_or("Missing native graphics clear target")?
                .clone();
            self.commands.push(Command::Clear(target, flags, color));
            if flags & 1 != 0 {
                self.mark_frame_target(self.current);
            }
            Ok(0)
        }
        fn prepare_world_margins(&mut self, source: [u32; 2]) -> Result<()> {
            if self.presentation.applies(source)
                && matches!(self.scene, Some(0 | 1))
                && self.mark_frame_target(self.current)
            {
                // Erase stale Hor+ fragments once, BEFORE the target's first draw.
                // Source411164 clears depth again between layers; doing this there
                // would destroy scenery already drawn in the same source frame.
                let saved = (self.state, self.bound, self.viewport);
                self.state[7] = 0;
                self.state[14] = 0;
                self.state[15] = 0;
                self.state[27] = 0;
                self.state[52] = 0;
                self.bound = None;
                self.viewport = [0, 0, 640, 480, 0f32.to_bits(), 1f32.to_bits()];
                let margin = self.presentation.shift();
                let result = (|| -> Result<()> {
                    for (left, right) in [(-margin, 0.), (640., 640. + margin)] {
                        let mut q = [0u8; 128];
                        for (i, v) in q.chunks_exact_mut(32).enumerate() {
                            v[..4].copy_from_slice(
                                &(if i % 2 == 0 { left - 0.5 } else { right - 0.5 }).to_le_bytes(),
                            );
                            v[4..8].copy_from_slice(
                                &(if i < 2 { -0.5f32 } else { 479.5 }).to_le_bytes(),
                            );
                            v[12..16].copy_from_slice(&1f32.to_le_bytes());
                            v[16..20].copy_from_slice(&0xff000000u32.to_le_bytes());
                        }
                        self.draw_anchored(&q, Some(15))?;
                    }
                    Ok(())
                })();
                (self.state, self.bound, self.viewport) = saved;
                result?;
            }
            Ok(())
        }
        pub fn draw(&mut self, bytes: &[u8]) -> Result<()> {
            self.draw_anchored(bytes, None)
        }
        pub fn draw_anchored(&mut self, bytes: &[u8], player: Option<u8>) -> Result<()> {
            self.draw_anchored_background(bytes, player, None)
        }
        pub fn draw_anchored_background(
            &mut self,
            bytes: &[u8],
            player: Option<u8>,
            background_projection: Option<f32>,
        ) -> Result<()> {
            self.draw_anchored_presentation(bytes, player, background_projection, None)
        }
        pub fn draw_anchored_presentation(
            &mut self,
            bytes: &[u8],
            player: Option<u8>,
            background_projection: Option<f32>,
            world_scale: Option<f32>,
        ) -> Result<()> {
            if !matches!(bytes.len(), 96 | 128) {
                return Err("native graphics draw expects3 or4 vertices".into());
            }
            let target = self
                .targets
                .get(&self.current)
                .ok_or("No native graphics draw target")?
                .clone();
            // Widescreen can insert margin commands, so use a separate
            // lookup before those commands only on the regular canvas.
            let slot = self.commands.len();
            let key = crate::frontend::GeometryKey {
                presentation: self.presentation, source: target.source, viewport: self.viewport,
                camera: self.camera.map(f32::to_bits), player,
                projection: background_projection.map(f32::to_bits),
                scale: world_scale.map(f32::to_bits), textured: self.bound.is_some(),
            };
            let cacheable = self.scene == Some(0) && slot < 4096
                && (!self.presentation.applies(target.source) || self.frame_prepared.contains(&self.current));
            let hit = if cacheable {
                let lookup = |i: usize| self.geometry.get(i).and_then(Option::as_ref).filter(|v|
                    v.len == bytes.len() && &v.input[..v.len] == bytes && v.key == key);
                lookup(slot).or_else(|| {
                    let previous = self.geometry_slots[crate::frontend::sprite_bucket(bytes)].checked_sub(1)?;
                    if usize::from(previous) == slot { None } else { lookup(usize::from(previous)) }
                })
            } else {
                None
            };
            // Geometry plus clipping is pure for this key. A hit is possible
            // only after margins have been prepared or where none apply.
            if let Some(v) = hit {
                let texture = self.bound.and_then(|id| self.textures.get(&id))
                    .cloned().unwrap_or_else(|| self.white.clone());
                self.commands.push(Command::Draw {
                    target,texture,vertices:v.vertices.clone(),state:self.state,
                    viewport:v.physical,logical_viewport:v.logical,scissor:v.scissor,
                    linear:self.linear,textured:self.bound.is_some(),
                });
                return Ok(());
            }
            {
                for vertex in bytes.chunks_exact(32) {
                    for i in [0, 1, 2, 3, 6, 7] {
                        let value = f32::from_le_bytes(vertex[i * 4..i * 4 + 4].try_into().unwrap());
                        if !value.is_finite() || (i == 3 && value <= 0.0) {
                            return Err("Unreviewed nonfinite/invalid transformed vertex".into());
                        }
                    }
                }
            }
            self.prepare_world_margins(target.source)?;
            // Translation of a projected world sprite can be folded into
            // vertex_main's viewport subtraction. Keep HUD, black overlays,
            // parallax and scaled/mixed-depth geometry on the exact path.
            let indexed = ($compact)(self) && self.scene == Some(0);
            let gpu_shift = if indexed && self.presentation.applies(target.source)
                && self.bound.is_some() && matches!(player, None | Some(15))
                && background_projection.is_none() && world_scale.is_none()
                && self.camera.iter().all(|v| v.is_finite())
                && self.camera[0].abs() <= self.presentation.shift()+0.001
                && bytes.chunks_exact(32).all(|v|
                    f32::from_le_bytes(v[12..16].try_into().unwrap()) < 1.)
                && bytes.chunks_exact(32).any(|v| v[16..19] != [0,0,0])
            {
                Some(self.presentation.shift()-self.camera[0])
            } else { None };
            // Cull validated, already projected geometry before quad expansion.
            // Margins have run. No HUD or parallax transform can follow here.
            let (mut logical_viewport, viewport) =
                self.presentation.viewports(target.source, self.viewport);
            if let Some(dx) = gpu_shift { logical_viewport[0] -= dx; }
            let raw_clip = gpu_shift.is_some() || !self.presentation.applies(target.source);
            if raw_clip && matches!(self.scene, Some(0 | 1))
                && crate::frontend::outside_viewport(bytes, logical_viewport) {
                return Ok(());
            }
            let (vertices, cover) = if gpu_shift.is_some() {
                let mut raw = VertexBytes::new();
                raw.extend_from_slice(bytes);
                (raw, false)
            } else {
                let mut vertices = VertexBytes::new();
                // Keep the four source vertices until upload on the regular
                // canvas. Widescreen needs expanded geometry for UI analysis.
                if bytes.len() == 128 && !(indexed
                    && !self.presentation.applies(target.source)) {
                    for index in [0, 1, 2, 2, 1, 3] {
                        vertices.extend_from_slice(&bytes[index * 32..index * 32 + 32]);
                    }
                } else {
                    vertices.extend_from_slice(bytes);
                }
                if let Some(scale) = world_scale.filter(|s| s.is_finite() && *s >= 1. && *s <= 4. / 3.)
                {
                    if self.presentation.applies(target.source)
                        && matches!(self.scene, Some(0 | 1))
                        && matches!(player, None | Some(14 | 15))
                    {
                        for v in vertices.chunks_exact_mut(32) {
                            let rhw = f32::from_le_bytes(v[12..16].try_into().unwrap());
                            // Favor the walk plane while cropping: a screen-center
                            // pivot would cut off the player's feet near the bottom.
                            if rhw > 0. && (rhw < 1. || (player == Some(14) && rhw == 1.)) {
                                for (offset, center) in [(0, 320.), (4, 420.)] {
                                    let value =
                                        f32::from_le_bytes(v[offset..offset + 4].try_into().unwrap());
                                    v[offset..offset + 4].copy_from_slice(
                                        &((value - center) * scale + center).to_le_bytes(),
                                    );
                                }
                            }
                        }
                    }
                }
                if let Some(projection) = background_projection {
                    self.presentation.background_camera(
                        target.source,
                        self.scene,
                        projection,
                        &mut vertices,
                    );
                } else {
                    self.presentation.camera_anchored(
                        target.source,
                        self.scene,
                        self.camera,
                        player,
                        &mut vertices,
                    );
                }
                let black = self.presentation.applies(target.source)
                    && vertices.chunks_exact(32).all(|v| {
                        u32::from_le_bytes(v[16..20].try_into().unwrap()) & 0xffffff == 0
                            && u32::from_le_bytes(v[20..24].try_into().unwrap()) & 0xffffff == 0
                    });
                let full_overlay = (black || self.bound.is_none())
                    && self.presentation.overlay(target.source, &mut vertices);
                if !full_overlay {
                    self.presentation.translate_anchored(
                        target.source,
                        self.scene,
                        player,
                        &mut vertices,
                    );
                }
                let cover = full_overlay && black;
                (vertices, cover)
            };
            if !raw_clip && matches!(self.scene, Some(0 | 1))
                && crate::frontend::outside_viewport(&vertices, logical_viewport)
            {
                return Ok(());
            }
            let texture = self
                .bound
                .and_then(|id| self.textures.get(&id))
                .cloned()
                .unwrap_or_else(|| self.white.clone());
            // Full-frame transitions cover the native pattern as well as the map.
            let scissor = self.presentation.scissor(
                target.source,
                if cover {
                    None
                } else {
                    self.scene
                },
                player,
            );
            if cacheable {
                let mut input = [0;128];
                input[..bytes.len()].copy_from_slice(bytes);
                if self.geometry.len() <= slot { self.geometry.resize_with(slot+1, || None); }
                self.geometry_slots[crate::frontend::sprite_bucket(bytes)] = (slot + 1) as u16;
                self.geometry[slot] = Some(crate::frontend::Geometry {
                    key, input, len: bytes.len(), vertices: vertices.clone(),
                    logical:logical_viewport, physical:viewport, scissor,
                });
            }
            self.commands.push(Command::Draw {
                target,
                texture,
                vertices,
                state: self.state,
                viewport,
                logical_viewport,
                scissor,
                linear: self.linear,
                textured: self.bound.is_some(),
            });
            Ok(())
        }
    };
}
pub(crate) use impl_frontend;
