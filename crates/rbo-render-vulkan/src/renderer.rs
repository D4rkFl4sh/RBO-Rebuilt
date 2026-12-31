//! Native Vulkan rendering through wgpu's Vulkan-only backend. No D3D drawing.
use crate::Result;
use std::{collections::BTreeMap, num::NonZeroIsize, sync::Arc};
struct Texture {
    _image: wgpu::Texture,
    view: wgpu::TextureView,
}
struct Target {
    source:[u32;2],
    image: wgpu::Texture,
    view: wgpu::TextureView,
    _depth: wgpu::Texture,
    depth: wgpu::TextureView,
    width: u32,
    height: u32,
}
// Every source draw contains at most two triangles. Keep its GPU copy inline
// instead of allocating and freeing a separate heap block for every sprite.
#[derive(Clone, Debug,PartialEq,Eq)]
struct VertexBytes{bytes:[u8;192],len:usize}
impl VertexBytes{
 fn new()->Self{Self{bytes:[0;192],len:0}}
 fn extend_from_slice(&mut self,bytes:&[u8]){let end=self.len+bytes.len();self.bytes[self.len..end].copy_from_slice(bytes);self.len=end;}
}
// Immutable quad topology. Mixed triangle/quad batches must never merge.
const QUADS: u32 = 4096;
fn quad_indices(device: &wgpu::Device) -> wgpu::Buffer {
    let indices = device.create_buffer(&wgpu::BufferDescriptor {
        label:Some("RBO sprite indices"), size:u64::from(QUADS)*12,
        usage:wgpu::BufferUsages::INDEX, mapped_at_creation:true,
    });
    {
        let mut bytes = indices.slice(..).get_mapped_range_mut();
        for (n,quad) in bytes.chunks_exact_mut(12).enumerate() {
            for (word,i) in quad.chunks_exact_mut(2).zip([0u16,1,2,2,1,3]) {
                word.copy_from_slice(&(4*n as u16+i).to_le_bytes());
            }
        }
    }
    indices.unmap();
    indices
}
impl std::ops::Deref for VertexBytes{type Target=[u8];fn deref(&self)->&[u8]{&self.bytes[..self.len]}}
impl std::ops::DerefMut for VertexBytes{fn deref_mut(&mut self)->&mut[u8]{&mut self.bytes[..self.len]}}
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
        logical_viewport:[f32;4],
        scissor:[u32;4],
        linear: [bool; 2],
        textured: bool,
    },
}
/// Merge only adjacent draws with identical complete source render state.
/// Clear/copy operations, textures and transparency ordering remain barriers.
fn compatible_draws(a:&Command,b:&Command)->bool {
    match(a,b){
        (Command::Draw{target:a,texture:at,state:ast,viewport:av,logical_viewport:al,scissor:ac,linear:af,textured:ax,vertices:ag,..},
         Command::Draw{target:b,texture:bt,state:bst,viewport:bv,logical_viewport:bl,scissor:bc,linear:bf,textured:bx,vertices:bg,..})=>
            Arc::ptr_eq(a,b)&&Arc::ptr_eq(at,bt)&&ast==bst&&av==bv&&al==bl&&ac==bc&&af==bf&&ax==bx&&(ag.len()==128)==(bg.len()==128),
        _=>false
    }
}
// wgpu offsets and lengths must both stay aligned to four bytes. Use
// larger chunks to keep the comparison cheap on multi-megabyte streams.
fn changed_upload(old: &[u8], new: &[u8]) -> std::ops::Range<usize> {
    if old.len() != new.len() { return 0..new.len(); }
    // Callers already ruled out equal buffers.
    const CHUNK: usize = 64;
    let start = old.chunks(CHUNK).zip(new.chunks(CHUNK))
        .take_while(|(a,b)| a == b).count() * CHUNK;
    if start >= new.len() { return 0..0; }
    let tail = old[start..].rchunks(CHUNK).zip(new[start..].rchunks(CHUNK))
        .take_while(|(a,b)| a == b).count() * CHUNK;
    start..new.len()-tail
}

// Resource identity is the generation: a retained Arc prevents both in-place
// replacement and address reuse. Always encode clears/copies from the live list.
#[derive(Default)]
struct VertexDelta {
    bytes: usize,
    first: usize,
    end: usize,
    offset: usize,
    last_dirty_end: usize,
    // Retain up to three clean runs. Never split a vertex.
    gaps: [std::ops::Range<usize>; 3],
    gap_count: usize,
}

fn reusable_plan(old: &[Command], live: &[Command], delta: &mut VertexDelta) -> Option<bool> {
    if old.len() != live.len() || old.is_empty() { return None; }
    let mut identical = true;
    for (index,(a,b)) in old.iter().zip(live).enumerate() {
        match (a,b) {
            (Command::Draw { vertices: x, logical_viewport: vx, .. },
             Command::Draw { vertices: y, logical_viewport: vy, .. })
                if x.len() == y.len() && compatible_draws(a,b)
                    && vx.map(f32::to_bits) == vy.map(f32::to_bits) => {
                if x[..] != y[..] {
                    if identical {
                        delta.first = index;
                        delta.offset = delta.bytes;
                        identical = false;
                    }
                    let gap = delta.bytes - delta.last_dirty_end;
                    if delta.last_dirty_end != 0 && gap >= 32768 && delta.gap_count < delta.gaps.len() {
                        delta.gaps[delta.gap_count] = delta.last_dirty_end..delta.bytes;
                        delta.gap_count += 1;
                    }
                    delta.last_dirty_end = delta.bytes + y.len();
                    delta.end = index + 1;
                }
                delta.bytes += y.len();
            }
            (Command::Clear(t,m,c), Command::Clear(u,n,d))
                if Arc::ptr_eq(t,u) && m == n => {
                // Clear colors come from the current command, never the plan.
                if c != d {
                    static REUSE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                    if !*REUSE.get_or_init(|| std::env::var("RBO_REUSE_CLEAR").as_deref() != Ok("0")) {
                        return None;
                    }
                }
            }
            // A copy may import different contents even with the same coordinates.
            _ => return None,
        }
    }
    Some(identical)
}

struct DrawBatch {
    pipeline_index: usize,
    vertices: std::ops::Range<u64>,
    uniform_offset: u32,
    command_end: usize,
}
#[derive(Default)]
struct FrameScratch {
    vertices:Vec<u8>,uniforms:Vec<u8>,
    batches: Vec<Option<DrawBatch>>,
    pipelines: Vec<Arc<wgpu::RenderPipeline>>,
    bindings:Vec<Option<Arc<wgpu::BindGroup>>>,
}
pub struct Renderer {
    quad_indices: Option<wgpu::Buffer>,
    geometry: Vec<Option<crate::frontend::Geometry<VertexBytes>>>,
    geometry_slots: [u16; 1024],
    gpu_timing: Option<GpuTiming>,
    present_sample: Option<u32>,
    presentation:crate::presentation::Presentation,
    scene:Option<u32>,
    camera:[f32;2],
    resampled_copies:u64,
    capture: Option<(wgpu::RenderPipeline, wgpu::Buffer)>,
    uploaded_vertices: Vec<u8>,
    uploaded_uniforms: Vec<u8>,
    movie:Option<Arc<Texture>>,
    online_frame: Option<(Arc<Texture>, [u32; 2], Option<u32>)>,
    bezel:Option<(Arc<Texture>,[u32;2])>,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    targets: BTreeMap<u32, Arc<Target>>,
    textures: BTreeMap<u32, Arc<Texture>>,
    white: Arc<Texture>,
    current: u32,
    bound: Option<u32>,
    state: [u32; 64],
    viewport: [u32; 6],
    linear: [bool; 2],
    commands: Vec<Command>,
    // Targets already initialized in the current source presentation frame.
    // A depth-group clear is not a new frame (source411164).
    frame_prepared: Vec<u32>,
    scratch:FrameScratch,
    batch_counts:[u64;2],
    previous_queue: Vec<Command>,
    replay_count: u64,
    plan_counts: [u64;3],
    submission_waits: (u64, u128, u128),
    queue_cost_ns: [u128;3],
    queue_area: Option<(u32,u32)>,
    frame_vertices:Option<(wgpu::Buffer,u64)>,
    frame_uniforms:Option<(wgpu::Buffer,u64)>,
    texture_bindings:BTreeMap<(usize,usize),(Arc<Texture>,Arc<wgpu::BindGroup>)>,
    submissions:std::collections::VecDeque<wgpu::SubmissionIndex>,
    upload_bytes:usize,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: BTreeMap<([u32; 6], [u32; 5]), Arc<wgpu::RenderPipeline>>,
    samplers: [wgpu::Sampler; 4],
    presentation_binding: Option<(wgpu::Id<wgpu::TextureView>, bool, wgpu::BindGroup)>,
    presenter: Option<(wgpu::BindGroupLayout, wgpu::RenderPipeline)>,
    metrics: EncodeMetrics,
    pub name: String,
    api: wgpu::Backend,
}

struct GpuTiming {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    pending: Option<std::sync::mpsc::Receiver<std::result::Result<(), wgpu::BufferAsyncError>>>,
    countdown: u8,
    pairs: u32,
    location: Option<(u32,u32)>,
    sample: Option<(u32,u32,u32)>,
}

impl GpuTiming {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gameplay GPU timing"),
            size: 16 * 256,
            usage,
            mapped_at_creation: false,
        });
        Self {
            query: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Gameplay GPU timestamps"), ty: wgpu::QueryType::Timestamp, count: 2,
            }),
            resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readback: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            pending: None,
            countdown: 0, pairs: 0, location: None, sample: None,
        }
    }

    fn collect(&mut self, period_ns: f32, api: &str) {
        let Some(receiver) = &self.pending else { return };
        match receiver.try_recv() {
            Ok(Ok(())) => {
                let (stage, area, pairs) = self.sample.take().unwrap();
                let bytes = self.readback.slice(..).get_mapped_range();
                let totals = Self::durations(&bytes[..pairs as usize * 16], period_ns);
                drop(bytes);
                self.readback.unmap();
                if let Some((draw, compose)) = totals {
                    rbo_diagnostics::line(format_args!(
                        "RBO_PROFILE {api} gameplay GPU stage={stage} area={area} batches={} draw_ms={draw:.4} compose_ms={compose:.4} frame_ms={:.4}",
                        pairs - 1, draw + compose
                    ));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            _ => {}
        }
        self.pending = None;
    }

    // Sum encoder durations, excluding gaps between queue submissions.
    fn durations(bytes: &[u8], period_ns: f32) -> Option<(f64, f64)> {
        let mut pairs = bytes.chunks_exact(16);
        let ticks = |pair: &[u8]| {
            let start = u64::from_le_bytes(pair[..8].try_into().unwrap());
            let end = u64::from_le_bytes(pair[8..].try_into().unwrap());
            end.checked_sub(start)
        };
        let compose = ticks(pairs.next_back()?)?;
        let draws = pairs.try_fold(0u64, |sum, pair| sum.checked_add(ticks(pair)?))?;
        let scale = f64::from(period_ns) / 1e6;
        Some((draws as f64 * scale, compose as f64 * scale))
    }

    fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) -> bool {
        if self.countdown != 0 { return false; }
        if self.pending.is_some() || self.pairs == 256 {
            self.countdown = 1;
            return false;
        }
        encoder.write_timestamp(&self.query, 0);
        true
    }

    fn end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.query, 1);
        encoder.resolve_query_set(&self.query, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, u64::from(self.pairs) * 16, 16);
        self.pairs += 1;
    }

    fn finish(&mut self, presented: bool) {
        let pairs = std::mem::take(&mut self.pairs);
        let Some((stage, area)) = self.location.take() else { return };
        if !presented { return; }
        if self.countdown > 0 {
            self.countdown -= 1;
            return;
        }
        if pairs < 2 { return; }
        self.countdown = 119;
        self.sample = Some((stage, area, pairs));
        let (sender, receiver) = std::sync::mpsc::channel();
        self.readback.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.pending = Some(receiver);
    }
}
#[derive(Default)]
struct EncodeMetrics {
    deferred: u64,
    since: Option<std::time::Instant>,
    flushes: u64,
    draws: u64,
    passes: u64,
    nanos: u128,
}
impl EncodeMetrics {
    fn record(&mut self, api: &str, start: std::time::Instant, draws: u64, passes: u64, deferred:bool)->bool {
        self.deferred += u64::from(deferred);
        let elapsed = start.elapsed();
        let since = *self.since.get_or_insert(start);
        self.flushes += 1;
        self.draws += draws;
        self.passes += passes;
        self.nanos += elapsed.as_nanos();
        if since.elapsed().as_secs() >= 10 {
            rbo_diagnostics::line(format_args!("RBO_PROFILE {api} CPU encode+submit: flushes={} draws={} passes={} total_ms={:.3} wall_ms={:.3} submits_in_compose={}",self.flushes,self.draws,self.passes,self.nanos as f64/1e6,since.elapsed().as_secs_f64()*1000.,self.deferred));
            *self = Self::default();
            return true;
        }
        false
    }
}
fn image(
    device: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("RBO Vulkan image"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
impl Renderer {
    crate::frontend::impl_frontend!(|r: &Self| r.quad_indices.is_some());

    fn retire_submission(&mut self,index:wgpu::SubmissionIndex){
        self.submissions.push_back(index);self.upload_bytes=0;
        // Waiting for the oldest submission also services map callbacks.
        let timed = (self.submissions.len() > 3 && self.queue_area.is_some()).then(std::time::Instant::now);
        let maintain = if self.submissions.len() > 3 {
            wgpu::Maintain::WaitForSubmissionIndex(self.submissions.pop_front().unwrap())
        } else {
            wgpu::Maintain::Poll
        };
        let empty = self.device.poll(maintain).is_queue_empty();
        if let Some(start) = timed {
            let ns = start.elapsed().as_nanos();
            self.submission_waits.0 += 1;
            self.submission_waits.1 += ns;
            self.submission_waits.2 = self.submission_waits.2.max(ns);
        }
        if empty {
            // Already completed indices need no future WaitForSubmissionIndex.
            self.submissions.clear();
        }
    }
    fn submit_uploads(&mut self,bytes:usize){
        self.upload_bytes+=bytes;
        // Batch two 8 MiB landscape uploads on Vulkan. A real scene
        // submission still flushes writes in order and resets the byte budget.
        static BATCH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let larger = self.api == wgpu::Backend::Vulkan && self.scene == Some(0)
            && *BATCH.get_or_init(|| std::env::var("RBO_UPLOAD_BATCH").as_deref() != Ok("0"));
        let limit = if larger { 16 } else { 8 };
        if self.upload_bytes>=limit*1024*1024{
            let index=self.queue.submit(std::iter::empty());self.retire_submission(index);
        }
    }
    pub fn log_storage(&self){let presentation_bytes:u64=self.movie.iter().chain(self.bezel.iter().map(|v|&v.0)).chain(self.online_frame.iter().map(|v|&v.0)).map(|t|{let s=t._image.size();u64::from(s.width)*u64::from(s.height)*4}).sum();let targets:u64=self.targets.values().map(|t|u64::from(t.width)*u64::from(t.height)*8).sum();let legacy:u64=self.targets.values().map(|t|u64::from(t.source[0])*u64::from(t.source[1])*6).sum();let textures:u64=self.textures.values().map(|t|{let s=t._image.size();u64::from(s.width)*u64::from(s.height)*4}).sum();rbo_diagnostics::line(format_args!("RBO_RENDER memory requested_target_bytes={targets} equivalent_legacy_target_bytes={legacy} requested_texture_bytes={textures} presentation_texture_bytes={presentation_bytes} targets={} textures={} native_wide={} render={}x{} note=allocation_sizes_not_resident_vram",self.targets.len(),self.textures.len(),self.presentation.wide,self.presentation.size[0],self.presentation.size[1]));}
    pub fn retained_frame_storage(&self)->u64{self.frame_vertices.as_ref().map_or(0,|v|v.1)+self.frame_uniforms.as_ref().map_or(0,|v|v.1)}



    /// One source present completes a frame, including presents skipped while
    /// minimized. Upload submission/readback and BeginScene do not delimit it.



    pub fn maximum_texture_size(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d.min(4096)
    }
    pub fn supports_depth16(&self) -> bool {
        self.adapter
            .get_texture_format_features(wgpu::TextureFormat::Depth16Unorm)
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
    }
    fn report_queue(&mut self) {
        let (waits, wait_ns, max_wait_ns) = std::mem::take(&mut self.submission_waits);
        let [rebuilt,geometry_only,identical] = std::mem::take(&mut self.plan_counts);
        if rebuilt + geometry_only + identical == 0 && self.replay_count == 0 { return; }
        let [compare_ns,rebuild_ns,reuse_ns] = std::mem::take(&mut self.queue_cost_ns);
        let (stage,area) = self.queue_area.unwrap_or_default();
        let replayed = std::mem::take(&mut self.replay_count);
        let api = self.api_label();
        rbo_diagnostics::line(format_args!("RBO_QUEUE api={api} stage={stage} area={area} replayed={replayed} rebuilt={rebuilt} geometry_only={geometry_only} identical={identical} compare_ns={compare_ns} rebuild_ns={rebuild_ns} reuse_ns={reuse_ns} waits={waits} wait_ns={wait_ns} max_wait_ns={max_wait_ns} unit=gameplay_submission"));
    }

    pub(crate) fn profile_location(&mut self, location: Option<(u32, u32)>) {
        if self.queue_area != location {
            self.report_queue();
            self.queue_area = location;
            self.invalidate_plan();
        }
        if let Some(timing) = &mut self.gpu_timing {
            timing.location = location;
            if location.is_none() {
                timing.pairs = 0;
            }
        }
    }

    // Immediately after a successful present the completed target is still
    // resident. Recompose it directly, including frames built with offscreen
    // passes, partial clears, or copies whose inputs have since changed.
    pub(crate) fn replay_scene(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        if self.scene != Some(0) || !self.commands.is_empty()
            || !self.config.as_ref().is_some_and(|config| matches!(config.present_mode,
                wgpu::PresentMode::Immediate | wgpu::PresentMode::Mailbox))
        {
            return Ok(false);
        }
        let Some(target) = self.targets.get(&id).cloned() else { return Ok(false); };
        let output = self.presentation.output(target.source, [width, height], self.scene);
        let result = self.present_view(&mut None, &target.view, target.image.size(),
            width, height, output, false);
        if let Some(timing) = &mut self.gpu_timing {
            timing.finish(matches!(result, Ok(true)));
        }
        if matches!(result, Ok(true)) { self.replay_count += 1; }
        result
    }

    pub fn present(&mut self, id: u32, width: u32, height: u32) -> Result<bool> {
        let target=self.targets.get(&id).ok_or("Vulkan presentation target missing")?.clone();
        // Keep the final scene encoder live through acquisition. Earlier
        // explicit flushes still retire in order before texture mutations.
        let mut pending = None;
        if crate::presentation::Presentation::playable(self.scene) {
            self.encode_scene(Some(&mut pending))?;
        } else {
            self.flush()?;
        }
        let output=self.presentation.output(target.source,[width,height],self.scene);
        let result=self.present_view(&mut pending,&target.view,target.image.size(),width,height,output,!crate::presentation::Presentation::playable(self.scene));
        // Timeout, minimized window or surface loss: still preserve scene writes.
        if let Some(encoder) = pending {
            let index = self.queue.submit([encoder.finish()]);
            self.retire_submission(index);
        }
        if let Some(timing) = &mut self.gpu_timing {
            timing.finish(matches!(result, Ok(true)));
        }
        self.finish_frame();
        result
    }
    /// Copy only a complete confirmed source frame. Repeated presentations
    /// never flush partial source work or advance the guest.
    pub fn capture_online_frame(&mut self, id: u32) -> Result<()> {
        self.flush()?;
        self.profile_location(None);
        let target = self.targets.get(&id).ok_or("Online presentation target missing")?.clone();
        let extent = target.image.size();
        if self.online_frame.as_ref().is_none_or(|(texture, _, _)| texture._image.size() != extent) {
            let image = image(&self.device, extent.width, extent.height, wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
            self.online_frame = Some((Arc::new(Texture { view: image.create_view(&Default::default()), _image: image }), target.source, self.scene));
        }
        let (texture, source, scene) = self.online_frame.as_mut().unwrap();
        *source = target.source;
        *scene = self.scene;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(target.image.as_image_copy(), texture._image.as_image_copy(), extent);
        let submission = self.queue.submit([encoder.finish()]);
        self.retire_submission(submission);
        self.finish_frame();
        Ok(())
    }

    pub fn present_online_frame(&mut self, width: u32, height: u32) -> Result<bool> {
        let Some((texture, source, scene)) = self.online_frame.clone() else { return Ok(false); };
        let output = self.presentation.output(source, [width, height], scene);
        self.present_view(&mut None,&texture.view,texture._image.size(), width, height, output, !crate::presentation::Presentation::playable(scene))
    }

    pub fn bezel(&mut self,w:u32,h:u32,rgba:&[u8])->Result<()>{
        let image=self.owned_image(w,h,rgba)?;self.bezel=Some((image,[w,h]));Ok(())
    }
    fn owned_image(&self,w:u32,h:u32,rgba:&[u8])->Result<Arc<Texture>>{
        if w==0||h==0||w>4096||h>4096||rgba.len()!=w as usize*h as usize*4{return Err("Invalid presentation image".into());}
        let t=image(&self.device,w,h,wgpu::TextureFormat::Rgba8Unorm,wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST);
        self.queue.write_texture(t.as_image_copy(),rgba,wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(w*4),rows_per_image:Some(h)},wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
        Ok(Arc::new(Texture{view:t.create_view(&Default::default()),_image:t}))
    }
    pub fn movie_frame(&mut self,rgba:&[u8])->Result<()>{
        if rgba.len()!=640*480*4{return Err("Movie frame must be640x480 RGBA".into());}
        if self.movie.is_none(){self.movie=Some(self.owned_image(640,480,rgba)?);}else{let t=&self.movie.as_ref().unwrap()._image;self.queue.write_texture(t.as_image_copy(),rgba,wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(640*4),rows_per_image:Some(480)},wgpu::Extent3d{width:640,height:480,depth_or_array_layers:1});}Ok(())
    }
    pub fn movie_present(&mut self,width:u32,height:u32)->Result<bool>{
        self.profile_location(None);
        self.flush()?;let t=self.movie.as_ref().ok_or("Movie frame missing")?.clone();
        let output=crate::presentation::Presentation::default().output([640,480],[width,height],None);
        self.present_view(&mut None,&t.view,t._image.size(),width,height,output,true)
    }
    pub fn movie_close(&mut self){self.movie=None;}
    fn present_view(&mut self,pending:&mut Option<wgpu::CommandEncoder>,texture_view:&wgpu::TextureView,extent:wgpu::Extent3d,width:u32,height:u32,output:([f32;4],[u32;4]),frame_bezel:bool)->Result<bool>{
        let surface = self.surface.as_ref().ok_or("Vulkan window not attached")?;
        let config = self
            .config
            .as_mut()
            .ok_or("Vulkan swapchain not configured")?;
        if width == 0 || height == 0 {
            return Ok(false);
        }
        if config.width != width || config.height != height {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
        }
        let sample = !frame_bezel && self.present_sample.as_mut().is_some_and(|count| {
            *count = (*count + 1) % 120;
            *count == 1
        });
        let start = sample.then(std::time::Instant::now);
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                surface.configure(&self.device, config);
                surface.get_current_texture().map_err(|e| e.to_string())?
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(false),
            Err(e) => return Err(e.to_string()),
        };
        let acquired = sample.then(std::time::Instant::now);
        let format=config.format;
        let view=frame.texture.create_view(&Default::default());
        // At integer pixel centers the bilinear footprint reduces to one texel.
        let [x,y,w,h] = output.0;
        let exact = x.fract() == 0. && y.fract() == 0.
            && w == extent.width as f32 && h == extent.height as f32;
        self.compose(pending.take(),texture_view,&view,format,width,height,output,frame_bezel,exact)?;
        let composed = sample.then(std::time::Instant::now);
        frame.present();
        if let (Some(start), Some(acquired), Some(composed)) = (start, acquired, composed) {
            let present_ms = composed.elapsed().as_secs_f64() * 1000.;
            rbo_diagnostics::line(format_args!(
                "RBO_PROFILE {} CPU acquire_ms={:.4} compose_submit_ms={:.4} present_ms={present_ms:.4}",
                self.api_label(),
                (acquired - start).as_secs_f64() * 1000.,
                (composed - acquired).as_secs_f64() * 1000.,
            ));
        }
        Ok(true)
    }
    /// Shared game/movie composition. Also exercised offscreen without any HWND.
    fn compose(&mut self,pending:Option<wgpu::CommandEncoder>,texture_view:&wgpu::TextureView,output_view:&wgpu::TextureView,format:wgpu::TextureFormat,width:u32,height:u32,output:([f32;4],[u32;4]),frame_bezel:bool,exact:bool)->Result<()>{
        if self.presenter.is_none() {
            let layout = self
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: None,
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                    ],
                });
            let shader=self.device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Vulkan presentation"),source:wgpu::ShaderSource::Wgsl(r#"
@group(0) @binding(0) var image:texture_2d<f32>;
@group(0) @binding(1) var filtering:sampler;
struct Out{@builtin(position) position:vec4<f32>,@location(0) uv:vec2<f32>};
@vertex fn vs(@builtin(vertex_index) id:u32)->Out{var out:Out;let x=f32((id<<1u)&2u);let y=f32(id&2u);out.position=vec4<f32>(x*2.0-1.0,1.0-y*2.0,0.0,1.0);out.uv=vec2<f32>(x,y);return out;}
@fragment fn fs(v:Out)->@location(0) vec4<f32>{return vec4<f32>(textureSampleLevel(image,filtering,v.uv,0.0).rgb,1.0);}
"#.into())});
            let pl = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[&layout],
                    push_constant_ranges: &[],
                });
            let targets = [Some(wgpu::ColorTargetState {
                format: format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })];
            let pipeline = self
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Vulkan stretch presentation"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: "vs",
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: "fs",
                        targets: &targets,
                        compilation_options: Default::default(),
                    }),
                    multiview: None,
                });
            self.presenter = Some((layout, pipeline));
        }
        let (layout, pipeline) = self.presenter.as_ref().unwrap();
        let view_id = texture_view.global_id();
        if self.presentation_binding.as_ref().is_none_or(|(id, mode, _)| *id != view_id || *mode != exact) {
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.samplers[if exact { 0 } else { 3 }]),
                    },
                ],
            });
            self.presentation_binding = Some((view_id, exact, bind));
        }
        let (_, _, bind) = self.presentation_binding.as_ref().unwrap();
        let bezel_bind=if frame_bezel{self.bezel.as_ref().map(|(t,size)|{
            let group=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Local bezel"),layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&t.view)},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(&self.samplers[3])}]});(group,*size)
        })}else{None};
        let colors = [Some(wgpu::RenderPassColorAttachment {
            view: output_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut encoder = pending.unwrap_or_else(|| self.device.create_command_encoder(&Default::default()));
        let timed = self.gpu_timing.as_mut().is_some_and(|timing| {
            timing.location.is_some() && timing.pairs > 0 && timing.begin(&mut encoder)
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Vulkan present"),
                color_attachments: &colors,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&pipeline);
            if let Some((group,size))=&bezel_bind {
                // Uniform fit of the artwork; content draws over the interior edges.
                // No horizontal squeeze, alpha edit or modification of the user's PNG.
                let v=crate::presentation::bezel_viewport(*size,[width,height]);
                pass.set_viewport(v[0],v[1],v[2],v[3],0.,1.);pass.set_bind_group(0,group,&[]);pass.draw(0..3,0..1);
            }
            let (v,c)=output;
            if bezel_bind.is_some() || v != [0.,0.,width as f32,height as f32] {
                pass.set_viewport(v[0],v[1],v[2],v[3],0.,1.);
            }
            if c != [0,0,width,height] {
                pass.set_scissor_rect(c[0],c[1],c[2],c[3]);
            }
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if timed {
            self.gpu_timing.as_mut().unwrap().end(&mut encoder);
        }
        let submission=self.queue.submit([encoder.finish()]);
        self.retire_submission(submission);
        Ok(())
    }
    pub fn new() -> Result<Self> {
        Self::with_gpu_preference(crate::modern::GpuPreference::Automatic)
    }
    pub(crate) fn with_gpu_preference(preference: crate::modern::GpuPreference) -> Result<Self> {
        Self::with_backend(preference, wgpu::Backend::Vulkan)
    }

    pub(crate) fn api_label(&self) -> &'static str {
        if self.api == wgpu::Backend::Gl { "OpenGL" } else { "Vulkan" }
    }

    pub(crate) fn with_backend(preference: crate::modern::GpuPreference, api: wgpu::Backend) -> Result<Self> {
        use crate::modern::GpuPreference;
        let (backends, label) = match api {
            wgpu::Backend::Gl => (wgpu::Backends::GL, "OpenGL"),
            wgpu::Backend::Vulkan => (wgpu::Backends::VULKAN, "Vulkan"),
            _ => return Err("Unsupported wgpu renderer backend".into()),
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let selected = match preference {
            GpuPreference::Device { vendor, device } => instance
                .enumerate_adapters(backends)
                .into_iter()
                .find(|adapter| {
                    let info = adapter.get_info();
                    info.vendor == vendor && info.device == device
                }),
            _ => None,
        };
        let adapter = selected.or_else(|| pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: match preference {
                GpuPreference::Integrated => wgpu::PowerPreference::LowPower,
                _ => wgpu::PowerPreference::HighPerformance,
            },
            force_fallback_adapter: false,
            compatible_surface: None,
        })))
        .ok_or_else(|| format!("{label} adapter unavailable. Check the graphics driver."))?;
        let info = adapter.get_info();
        if info.backend != api {
            return Err("Unexpected graphics backend".into());
        }
        let timing_feature = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let profile = std::env::var("RBO_PROFILE_GPU").as_deref() == Ok("1");
        let timing_enabled = profile && adapter.features().contains(timing_feature);
        if profile {
            rbo_diagnostics::line(format_args!("RBO_PROFILE {label} gpu_timestamps={timing_enabled} present_sampling=true"));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some(label),
                required_features: if timing_enabled { timing_feature } else { wgpu::Features::empty() },
                required_limits: if api == wgpu::Backend::Gl {
                    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())
                } else {
                    wgpu::Limits::default()
                },
            },
            None,
        ))
        .map_err(|e| e.to_string())?;
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                count: None,
            },
        ];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        // wgpu uses Y-up clip coordinates; its Vulkan translator handles Y-down.
        let source = include_str!("shaders.wgsl").replace(
            "(normalized * 2.0 - 1.0) * reciprocal",
            "vec2<f32>(normalized.x * 2.0 - 1.0, 1.0 - normalized.y * 2.0) * reciprocal",
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RBO owned fixed function"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let samplers = [0, 1, 2, 3].map(|i| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: if i & 1 != 0 {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                },
                min_filter: if i & 2 != 0 {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                },
                ..Default::default()
            })
        });
        let white_image = image(
            &device,
            1,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            white_image.as_image_copy(),
            &[255; 4],
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let white = Arc::new(Texture {
            view: white_image.create_view(&Default::default()),
            _image: white_image,
        });
        let mut state = [0; 64];
        state[19] = 2;
        state[20] = 1;
        state[23] = 4;
        state[25] = 8;
        Ok(Self {
            present_sample: profile.then_some(0),
            gpu_timing: timing_enabled.then(|| GpuTiming::new(&device)),
            quad_indices: (api == wgpu::Backend::Vulkan
                && std::env::var("RBO_GPU_QUADS").as_deref() == Ok("1")).then(|| quad_indices(&device)),
            geometry: Vec::new(),
            geometry_slots: [0; 1024],
            presentation:Default::default(),scene:None,camera:[0.,0.],resampled_copies:0,capture:None,uploaded_vertices:Vec::new(),uploaded_uniforms:Vec::new(),movie:None,online_frame:None,bezel:None,
            instance,
            adapter,
            device,
            queue,
            surface: None,
            config: None,
            targets: BTreeMap::new(),
            textures: BTreeMap::new(),
            white,
            current: 0,
            bound: None,
            state,
            viewport: [0, 0, 640, 480, 0f32.to_bits(), 1f32.to_bits()],
            linear: [false; 2],
            commands: vec![],
            frame_prepared:Vec::new(),
            scratch:FrameScratch::default(),batch_counts:[0;2],previous_queue:Vec::new(),replay_count:0,plan_counts:[0;3],submission_waits:(0,0,0),queue_cost_ns:[0;3],queue_area:None,
            frame_vertices:None,frame_uniforms:None,texture_bindings:BTreeMap::new(),submissions:Default::default(),upload_bytes:0,
            layout,
            pipeline_layout,
            shader,
            pipelines: BTreeMap::new(),
            samplers,
            presentation_binding: None,
            presenter: None,
            metrics: EncodeMetrics::default(),
            name: info.name,
            api,
        })
    }
    /// Caller owns HWND and must keep it alive until renderer/surface is dropped.
    pub unsafe fn attach_window(
        &mut self,
        hwnd: isize,
        hinstance: isize,
        width: u32,
        height: u32,
    ) -> Result<()> {
        use raw_window_handle::{
            RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
        };
        let mut window = Win32WindowHandle::new(NonZeroIsize::new(hwnd).ok_or("Null Vulkan HWND")?);
        window.hinstance = NonZeroIsize::new(hinstance);
        let surface = unsafe {
            self.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                    raw_window_handle: RawWindowHandle::Win32(window),
                })
        }
        .map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&self.adapter);
        let format = *caps
            .formats
            .iter()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .ok_or("No linear swapchain format supported by the graphics driver")?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
                wgpu::PresentMode::Immediate
            } else if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::Fifo
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: *caps.alpha_modes.first().ok_or("No surface alpha mode")?,
            view_formats: vec![],
        };
        surface.configure(&self.device, &config);
        rbo_diagnostics::line(format_args!("RBO_RENDER {} present_mode={:?}", self.api_label(), config.present_mode));
        self.config = Some(config);
        self.surface = Some(surface);
        self.log_storage();
        Ok(())
    }

    pub fn target(&mut self, id: u32, w: u32, h: u32) -> Result<()> {
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return Err("Invalid Vulkan target dimensions".into());
        }
        if self.targets.contains_key(&id) {
            return Ok(());
        }
        let source=[w,h];let[w,h]=self.presentation.extent(source);
        let img = image(
            &self.device,
            w,
            h,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = image(
            &self.device,
            w,
            h,
            wgpu::TextureFormat::Depth24PlusStencil8,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let t = Arc::new(Target {
            source,
            view: img.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            image: img,
            _depth: depth,
            width: w,
            height: h,
        });
        self.commands.push(Command::Clear(t.clone(), 7, 0));
        self.targets.insert(id, t);
        self.mark_frame_target(id);
        self.current = id;
        Ok(())
    }
    /// Allocate a copy destination without changing the current render target.

    // Match source_readback exactly, including widescreen offsets. Compute
    // the pixel indices on CPU so GPU float rounding cannot shift a column.
    fn capture_region(&mut self, src: &Target, dst: &Target, r: [u32;4], origin: [u32;2]) {
        if self.capture.is_none() {
            let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Logical surface capture"),
                source: wgpu::ShaderSource::Wgsl(include_str!("capture.wgsl").into()),
            });
            let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Logical surface capture"), layout: None,
                vertex: wgpu::VertexState { module: &shader, entry_point: "vs",
                    buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &shader, entry_point: "fs",
                    targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
                    compilation_options: Default::default() }),
                primitive: Default::default(), depth_stencil: None,
                multisample: Default::default(), multiview: None,
            });
            let table = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Capture pixel indices"), size: 281 * 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.capture = Some((pipeline, table));
        }
        let (pipeline, table) = self.capture.as_ref().unwrap();
        let [sx,sy] = self.presentation.scale();
        let mut indices = [0u8; 281 * 16];
        let mut put = |i: usize, v: u32| indices[i*4..i*4+4].copy_from_slice(&v.to_le_bytes());
        put(0, origin[0]);
        put(1, origin[1]);
        for x in r[0]..r[2] {
            put(4+(x-r[0]) as usize, (((x as f32+0.5+self.presentation.shift())*sx) as u32).min(src.width-1));
        }
        for y in r[1]..r[3] {
            put(644+(y-r[1]) as usize, (((y as f32+0.5)*sy) as u32).min(src.height-1));
        }
        self.queue.write_buffer(table, 0, &indices);
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None, layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src.view) },
                wgpu::BindGroupEntry { binding: 1, resource: table.as_entire_binding() },
            ],
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Capture region"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst.view, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_scissor_rect(origin[0], origin[1], r[2]-r[0], r[3]-r[1]);
            pass.draw(0..3, 0..1);
        }
        let submission = self.queue.submit([encoder.finish()]);
        self.retire_submission(submission);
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
            .ok_or("Unknown Vulkan copy source")?
            .clone();
        let dst = self
            .targets
            .get(&destination)
            .ok_or("Unknown Vulkan copy destination")?
            .clone();
        if source == destination
            || rect[0] < 0
            || rect[1] < 0
            || rect[2] <= rect[0]
            || rect[3] <= rect[1]
        {
            return Err("Invalid/aliasing Vulkan copy rectangle".into());
        }
        let r = rect.map(|v| v as u32);
        if r[2]>src.source[0]||r[3]>src.source[1]||origin[0].checked_add(r[2]-r[0]).is_none_or(|v|v>dst.source[0])||origin[1].checked_add(r[3]-r[1]).is_none_or(|v|v>dst.source[1]){return Err("Copy outside source logical surface".into());}
        if src.source!=dst.source&&(self.presentation.extent(src.source)!=src.source||self.presentation.extent(dst.source)!=dst.source){
            // Rare source-sized capture/thumbnail blits. Keep the common full
            // framebuffer copy on the ordered GPU path below. The source API
            // still addresses its original canvas, including gallery captures.
            let [sx,sy]=if self.presentation.renders_native(dst.source){self.presentation.scale()}else{[1.,1.]};let shift=if self.presentation.applies(dst.source){self.presentation.shift()}else{0.};
            let x0=((origin[0]as f32+shift)*sx).round()as u32;let y0=(origin[1]as f32*sy).round()as u32;let w=((origin[0]as f32+(r[2]-r[0])as f32+shift)*sx).round()as u32-x0;let h=((origin[1]+r[3]-r[1])as f32*sy).round()as u32-y0;
            if w==0||h==0||x0+w>dst.width||y0+h>dst.height{return Err("Scaled copy outside physical destination".into());}
            let started = std::time::Instant::now();
            if src.source == [640,480] && self.presentation.renders_native(src.source)
                && !self.presentation.renders_native(dst.source)
                && [w,h] == [r[2]-r[0],r[3]-r[1]] {
                self.flush()?;
                self.capture_region(&src, &dst, r, origin);
                self.resampled_copies += 1;
                return Ok(());
            }
            let pixels = self.readback(source)?;
            let read_us = started.elapsed().as_micros();
            let mut patch = Vec::with_capacity(w as usize * h as usize * 4);
            let width = r[2] - r[0];
            let height = r[3] - r[1];
            // Keep the integer nearest-neighbour mapping, computing X once per column.
            let columns: Vec<usize> = if w == width {
                Vec::new()
            } else {
                (0..w).map(|x| (u64::from(x) * u64::from(width) / u64::from(w)) as usize * 4).collect()
            };
            for y in 0..h {
                let row = r[1] + (u64::from(y) * u64::from(height) / u64::from(h)) as u32;
                let start = ((row * src.source[0] + r[0]) * 4) as usize;
                let line = &pixels[start..start + width as usize * 4];
                if columns.is_empty() {
                    patch.extend_from_slice(line);
                } else {
                    for &offset in &columns {
                        patch.extend_from_slice(&line[offset..offset + 4]);
                    }
                }
            }
            self.queue.write_texture(wgpu::ImageCopyTexture{texture:&dst.image,mip_level:0,origin:wgpu::Origin3d{x:x0,y:y0,z:0},aspect:wgpu::TextureAspect::All},&patch,wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(w*4),rows_per_image:Some(h)},wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
            self.resampled_copies += 1;
            let total_us = started.elapsed().as_micros();
            if total_us >= 2000 {
                rbo_diagnostics::line(format_args!(
                    "RBO_BLIT path=resampled source={source} destination={destination} rect={r:?} width={w} height={h} read_us={read_us} total_us={total_us}"));
            }
            return Ok(());
        }
        let(r,origin)=self.presentation.copy_rect(src.source,dst.source,r,origin)?;
        let w = r[2] - r[0];
        let h = r[3] - r[1];
        if r[2] > src.width
            || r[3] > src.height
            || origin[0].checked_add(w).is_none_or(|x| x > dst.width)
            || origin[1].checked_add(h).is_none_or(|y| y > dst.height)
        {
            return Err("Vulkan copy outside surface".into());
        }
        let complete_frame=src.source==[640,480]&&dst.source==[640,480]&&r==[0,0,src.width,src.height]&&origin==[0,0];
        self.commands.push(Command::Copy {
            source: src,
            destination: dst,
            rect: r,
            origin,
        });
        // A complete framebuffer copy initializes the destination's margins as
        // well. Later HUD draws must not erase the copied world background.
        if complete_frame{
            self.mark_frame_target(destination);
        }
        Ok(())
    }

    pub fn upload(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
        if w == 0 || h == 0 || w > 4096 || h > 4096 || rgba.len() != w as usize * h as usize * 4 {
            return Err("Vulkan texture size mismatch".into());
        }
        // Pending draws and cached bindings retain an Arc to their exact
        // texture. Only reuse an unshared allocation of the same dimensions.
        let reusable = self.textures.get(&id).filter(|texture| {
            let size = texture._image.size();
            Arc::strong_count(texture) == 1 && size.width == w && size.height == h
        });
        let replacement = if reusable.is_none() {
            Some(image(
                &self.device,
                w,
                h,
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            ))
        } else {
            None
        };
        let target = replacement.as_ref().or_else(|| reusable.map(|t| &t._image))
            .ok_or("Missing Vulkan texture allocation")?;
        self.queue.write_texture(
            target.as_image_copy(),
            rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        if let Some(t) = replacement {
            if let Some(old) = self.textures.get(&id) {
                let pointer = Arc::as_ptr(old) as usize;
                self.texture_bindings.retain(|key, _| key.0 != pointer);
            }
            self.textures.insert(id, Arc::new(Texture {
                view: t.create_view(&Default::default()),
                _image: t,
            }));
        }
        self.submit_uploads(rgba.len());
        Ok(())
    }
    fn invalidate_plan(&mut self) {
        self.previous_queue.clear();
        self.scratch.bindings.clear();
        self.scratch.pipelines.clear();
        self.scratch.batches.clear();
    }

    pub fn release_texture(&mut self, id: u32) {
        if let Some(old) = self.textures.remove(&id) {
            if self.previous_queue.iter().any(|c| matches!(c,Command::Draw{texture,..} if Arc::ptr_eq(texture,&old))) {
                self.invalidate_plan();
            }
            let pointer = Arc::as_ptr(&old) as usize;
            self.texture_bindings.retain(|key,_|key.0!=pointer);
        }
        if self.bound == Some(id) {
            self.bound = None;
        }
    }










    pub fn cached_pipeline_count(&self) -> usize {
        self.pipelines.len()
    }
    fn pipeline(&mut self, s: &[u32; 64], key: ([u32; 6], [u32; 5])) -> Result<Arc<wgpu::RenderPipeline>> {
        let stencil = key.1;
        if let Some(p) = self.pipelines.get(&key) {
            return Ok(p.clone());
        }
        let factor = |v| -> Result<wgpu::BlendFactor> {
            Ok(match v {
                1 => wgpu::BlendFactor::Zero,
                2 => wgpu::BlendFactor::One,
                4 => wgpu::BlendFactor::OneMinusSrc,
                5 => wgpu::BlendFactor::SrcAlpha,
                6 => wgpu::BlendFactor::OneMinusSrcAlpha,
                10 => wgpu::BlendFactor::OneMinusDst,
                _ => return Err(format!("Unsupported Vulkan blend factor{v}")),
            })
        };
        let component = wgpu::BlendComponent {
            src_factor: factor(s[19])?,
            dst_factor: factor(s[20])?,
            operation: wgpu::BlendOperation::Add,
        };
        let attrs = wgpu::vertex_attr_array![0=>Float32x4,1=>Unorm8x4,2=>Unorm8x4,3=>Float32x2];
        let buffers = [wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attrs,
        }];
        let targets = [Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba8Unorm,
            blend: if s[27] != 0 {
                Some(wgpu::BlendState {
                    color: component,
                    alpha: component,
                })
            } else {
                None
            },
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let compare = |value| Ok(match value {
            1 => wgpu::CompareFunction::Never,
            2 => wgpu::CompareFunction::Less,
            3 => wgpu::CompareFunction::Equal,
            4 => wgpu::CompareFunction::LessEqual,
            5 => wgpu::CompareFunction::Greater,
            6 => wgpu::CompareFunction::NotEqual,
            7 => wgpu::CompareFunction::GreaterEqual,
            8 => wgpu::CompareFunction::Always,
            _ => return Err("Vulkan depth/stencil comparison"),
        });
        let stencil_op = |value| match value {
            5 => wgpu::StencilOperation::DecrementClamp,
            _ => wgpu::StencilOperation::Keep,
        };
        let stencil = if stencil[0] == 0 {
            wgpu::StencilState::default()
        } else {
            let face = wgpu::StencilFaceState {
                compare: compare(stencil[4])?,
                fail_op: stencil_op(stencil[1]),
                depth_fail_op: stencil_op(stencil[2]),
                pass_op: stencil_op(stencil[3]),
            };
            wgpu::StencilState { front: face, back: face, read_mask: 0xff, write_mask: 0xff }
        };
        let p = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("RBO Vulkan material"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: "vertex_main",
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24PlusStencil8,
                    depth_write_enabled: s[7] != 0 && s[14] != 0,
                    depth_compare: if s[7] != 0 {
                        compare(s[23])?
                    } else {
                        wgpu::CompareFunction::Always
                    },
                    stencil,
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: "fragment_main",
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview: None,
            });
        let p = Arc::new(p);
        self.pipelines.insert(key, p.clone());
        Ok(p)
    }
    pub fn flush(&mut self) -> Result<()> {
        self.encode_scene(None)
    }
    // Build only on a plan miss. Submission still consumes live geometry,
    // clears and scissor state, independently of the simulation clock.
    fn prepare_draw_plan(&mut self, commands: &[Command], cacheable: bool,
        vertices: &mut Vec<u8>, uniforms: &mut Vec<u8>,
        batches: &mut Vec<Option<DrawBatch>>, pipelines: &mut Vec<Arc<wgpu::RenderPipeline>>,
        bindings: &mut Vec<Option<Arc<wgpu::BindGroup>>>) -> Result<()> {
        let stride = self.device.limits().min_uniform_buffer_offset_alignment.max(32) as usize;
        batches.clear();
        pipelines.clear();
        bindings.clear();
        if cacheable {
            batches.reserve(commands.len());
            bindings.reserve(commands.len());
            vertices.reserve(commands.len() * 192);
        }
        // Keep frame preparation on the submission thread. Pack vertices
        // during the same pass that assigns uniforms and checks adjacent draws.
        let mut vertex_end = 0;
        let mut batch_start = 0;
        // Effects alternate between opaque and blended draws. Keep both
        // immutable states available without changing submission order.
        let mut last_pipeline = None;
        let mut alternate_pipeline = None;
        let mut last_uniform = None;
        let mut alternate_uniform = None;
        for (index,c) in commands.iter().enumerate() {
            if let Command::Draw {
                vertices: v,
                state,
                logical_viewport: vp,
                textured,
                ..
            } = c
            {
                let begin = vertex_end;
                vertex_end += v.len() as u64;
                vertices.extend_from_slice(v);
                if index > 0 && compatible_draws(&commands[index - 1], c) {
                    let batch: &mut DrawBatch = batches[batch_start].as_mut().unwrap();
                    batch.vertices.end = vertex_end;
                    batch.command_end = index + 1;
                    batches.push(None);
                    continue;
                }
                batch_start = index;
                let words = [
                    (vp[0] as f32).to_bits(),
                    (vp[1] as f32).to_bits(),
                    (vp[2] as f32).to_bits(),
                    (vp[3] as f32).to_bits(),
                    state[15],
                    state[25],
                    state[24],
                    *textured as u32,
                ];
                let offset = match last_uniform {
                    Some((previous, offset)) if previous == words => offset,
                    _ if matches!(alternate_uniform, Some((prior, _)) if prior == words) => {
                        std::mem::swap(&mut last_uniform, &mut alternate_uniform);
                        last_uniform.unwrap().1
                    }
                    _ => {
                        let offset = uniforms.len() as u32;
                        for word in words {
                            uniforms.extend_from_slice(&word.to_le_bytes());
                        }
                        uniforms.resize(uniforms.len() + stride - 32, 0);
                        alternate_uniform = last_uniform.replace((words, offset));
                        offset
                    }
                };
                // Texture and dynamic state changes may split draws while
                // retaining the same immutable pipeline.
                let key = ([state[7], state[14], state[19], state[20], state[23], state[27]],
                           crate::frontend::stencil_key(state));
                let pipeline_index = match last_pipeline {
                    Some((previous, slot)) if previous == key => slot,
                    _ if matches!(alternate_pipeline, Some((prior, _)) if prior == key) => {
                        std::mem::swap(&mut last_pipeline, &mut alternate_pipeline);
                        last_pipeline.unwrap().1
                    }
                    _ => {
                        let slot = pipelines.len();
                        pipelines.push(self.pipeline(state, key)?);
                        alternate_pipeline = last_pipeline.replace((key, slot));
                        slot
                    }
                };
                batches.push(Some(DrawBatch {
                    pipeline_index,
                    vertices: begin..vertex_end,
                    uniform_offset: offset,
                    command_end: index + 1,
                }));
            } else {
                batches.push(None);
            }
        }
        Ok(())
    }

    fn encode_scene(&mut self, pending: Option<&mut Option<wgpu::CommandEncoder>>) -> Result<()> {
        let started = std::time::Instant::now();
        let mut commands = std::mem::take(&mut self.commands);
        if commands.is_empty() {
            self.commands=commands;
            return Ok(());
        }
        // One vertex/uniform upload per submission. Dynamic uniform offsets keep
        // every draw's state intact while bind groups and render passes are reused.
        let FrameScratch{mut vertices,mut uniforms,mut batches,mut pipelines,mut bindings}=std::mem::take(&mut self.scratch);
        // Taking the prior list invalidates it on every early error.
        let mut previous = std::mem::take(&mut self.previous_queue);
        let candidate = self.scene == Some(0) && commands.len() <= 16384 && commands.capacity() <= 32768;
        // A matching plan already proved absence of copies. Only a miss needs
        // the separate retention check; never retain imported pixel content.
        let sampled = candidate && self.queue_area.is_some();
        let compare_start = sampled.then(std::time::Instant::now);
        let mut delta = VertexDelta::default();
        let plan = if candidate { reusable_plan(&previous, &commands, &mut delta) } else { None };
        let cacheable = candidate && (plan.is_some() ||
            !commands.iter().any(|c| matches!(c, Command::Copy {..})));
        if let Some(start) = compare_start.filter(|_| cacheable) { self.queue_cost_ns[0] += start.elapsed().as_nanos(); }
        let preparation_start = (cacheable && sampled).then(std::time::Instant::now);
        vertices.clear();
        uniforms.clear();
        if cacheable {
            self.plan_counts[match plan { None => 0, Some(false) => 1, Some(true) => 2 }] += 1;
        }
        if plan.is_none() {
            self.prepare_draw_plan(&commands, cacheable, &mut vertices, &mut uniforms,
                &mut batches, &mut pipelines, &mut bindings)?;
        } else if plan == Some(false) {
            // Mutate the mirror only AFTER every resource and batch has matched.
            // Bound uploads even when unchanged NPC groups alternate with effects.
            if let Some((buffer,_)) = self.frame_vertices.as_ref()
                .filter(|_| self.uploaded_vertices.len() == delta.bytes)
            {
                let mut offset = delta.offset;
                let mut gap = 0;
                for c in &commands[delta.first..delta.end] {
                    if let Command::Draw { vertices: v, .. } = c {
                        let end = offset + v.len();
                        while gap < delta.gap_count && delta.gaps[gap].end <= offset { gap += 1; }
                        if gap == delta.gap_count || offset < delta.gaps[gap].start {
                            self.uploaded_vertices[offset..end].copy_from_slice(v);
                        }
                        offset = end;
                    }
                }
                let upload = |start: usize, end: usize| {
                    self.queue.write_buffer(buffer, start as u64, &self.uploaded_vertices[start..end]);
                };
                let mut start = delta.offset;
                for gap in &delta.gaps[..delta.gap_count] {
                    upload(start, gap.start);
                    start = gap.end;
                }
                upload(start, offset);
            } else {
                for c in &commands {
                    if let Command::Draw { vertices: v, .. } = c { vertices.extend_from_slice(v); }
                }
            }
        }
        // Queue writes execute after earlier submissions and before this draw.
        // Reuse device-local storage instead of allocating two GPU buffers/frame.
        if !vertices.is_empty(){
            let needed=vertices.len()as u64;
            if self.frame_vertices.as_ref().is_none_or(|(_,n)|*n<needed){
                let capacity=needed.next_power_of_two().max(4096);
                self.uploaded_vertices.clear();
                self.frame_vertices=Some((self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reusable vertices"),size:capacity,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}),capacity));
            }
            // Swap scratch ownership only after comparing the complete packed stream.
            if self.uploaded_vertices != vertices {
                let range = changed_upload(&self.uploaded_vertices, &vertices);
                self.queue.write_buffer(&self.frame_vertices.as_ref().unwrap().0,
                    range.start as u64, &vertices[range]);
                if vertices.capacity() <= 4 * 1024 * 1024 {
                    if self.uploaded_vertices.capacity() < vertices.len() {
                        self.uploaded_vertices.clone_from(&vertices);
                    } else {
                        std::mem::swap(&mut self.uploaded_vertices, &mut vertices);
                    }
                } else {
                    self.uploaded_vertices.clear();
                }
            }
        }
        if !uniforms.is_empty() {
            let needed=uniforms.len()as u64;
            if self.frame_uniforms.as_ref().is_none_or(|(_,n)|*n<needed){
                let capacity=needed.next_power_of_two().max(4096);
                self.texture_bindings.clear();
                self.uploaded_uniforms.clear();
                self.frame_uniforms=Some((self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reusable uniforms"),size:capacity,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}),capacity));
            }
            // Swap scratch ownership only after comparing the complete packed stream.
            if self.uploaded_uniforms != uniforms {
                let range = changed_upload(&self.uploaded_uniforms, &uniforms);
                self.queue.write_buffer(&self.frame_uniforms.as_ref().unwrap().0,
                    range.start as u64, &uniforms[range]);
                if uniforms.capacity() <= 16 * 1024 * 1024 {
                    if self.uploaded_uniforms.capacity() < uniforms.len() {
                        self.uploaded_uniforms.clone_from(&uniforms);
                    } else {
                        std::mem::swap(&mut self.uploaded_uniforms, &mut uniforms);
                    }
                } else {
                    self.uploaded_uniforms.clear();
                }
            }
        }
        let vb=self.frame_vertices.as_ref().map(|v|&v.0);
        let ub=self.frame_uniforms.as_ref().map(|v|&v.0);
        if plan.is_none() {
            bindings.resize_with(commands.len(), || None);
            let mut previous_binding = None;
            let mut index = 0;
            while index < commands.len() {
                let Some(batch) = batches[index].as_ref() else {
                    index += 1;
                    continue;
                };
                if let Command::Draw { texture, linear, .. } = &commands[index] {
                    let sampler = linear[0] as usize + 2 * linear[1] as usize;
                    let key = (Arc::as_ptr(texture) as usize, sampler);
                    if let Some((last_key, last_index)) = previous_binding {
                        if last_key == key {
                            let reused: &Option<Arc<wgpu::BindGroup>> = &bindings[last_index];
                            let bind = reused.clone();
                            bindings[index] = bind;
                            index = batch.command_end;
                            continue;
                        }
                    }
                    previous_binding = Some((key, index));
                    let bind = self.texture_bindings
                        .entry(key)
                        .or_insert_with(|| {
                            (texture.clone(),Arc::new(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                                label: Some("Vulkan frame texture"),
                                layout: &self.layout,
                                entries: &[
                                    wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: wgpu::BindingResource::TextureView(&texture.view),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 1,
                                        resource: wgpu::BindingResource::Sampler(
                                            &self.samplers[sampler],
                                        ),
                                    },
                                    wgpu::BindGroupEntry {
                                        binding: 2,
                                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                            buffer: ub.as_ref().unwrap(),
                                            offset: 0,
                                            size: std::num::NonZeroU64::new(32),
                                        }),
                                    },
                                ],
                            })))
                        })
                        .1.clone();
                    bindings[index] = Some(bind);
                }
                index = batch.command_end;
            }
        }
        if let Some(start) = preparation_start {
            self.queue_cost_ns[if plan.is_some() { 2 } else { 1 }] += start.elapsed().as_nanos();
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some(timing) = &mut self.gpu_timing {
            timing.collect(self.queue.get_timestamp_period(), if self.api == wgpu::Backend::Gl { "OpenGL" } else { "Vulkan" });
        }
        let time_gpu = self.scene == Some(0)
            && self.gpu_timing.as_mut().is_some_and(|timing| timing.begin(&mut encoder));
        let mut index = 0;
        let mut passes = 0u64;
        let mut draws = 0u64;
        while index < commands.len() {
            match &commands[index] {
                Command::Copy {
                    source,
                    destination,
                    rect,
                    origin,
                } => {
                    encoder.copy_texture_to_texture(
                        wgpu::ImageCopyTexture {
                            texture: &source.image,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: rect[0],
                                y: rect[1],
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::ImageCopyTexture {
                            texture: &destination.image,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: origin[0],
                                y: origin[1],
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: rect[2] - rect[0],
                            height: rect[3] - rect[1],
                            depth_or_array_layers: 1,
                        },
                    );
                    index += 1;
                }
                Command::Clear(t, flags, color) => {
                    let colors = [Some(wgpu::RenderPassColorAttachment {
                        view: &t.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: if flags & 1 != 0 {
                                wgpu::LoadOp::Clear(wgpu::Color {
                                    r: ((color >> 16) & 255) as f64 / 255.,
                                    g: ((color >> 8) & 255) as f64 / 255.,
                                    b: (color & 255) as f64 / 255.,
                                    a: ((color >> 24) & 255) as f64 / 255.,
                                })
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: wgpu::StoreOp::Store,
                        },
                    })];
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Vulkan clear"),
                        color_attachments: &colors,
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &t.depth,
                            depth_ops: Some(wgpu::Operations {
                                load: if flags & 2 != 0 {
                                    wgpu::LoadOp::Clear(1.)
                                } else {
                                    wgpu::LoadOp::Load
                                },
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: Some(wgpu::Operations {
                                load: if flags & 4 != 0 { wgpu::LoadOp::Clear(0xff) } else { wgpu::LoadOp::Load },
                                store: wgpu::StoreOp::Store,
                            }),
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    passes += 1;
                    index += 1;
                }
                Command::Draw { target, .. } => {
                    let colors = [Some(wgpu::RenderPassColorAttachment {
                        view: &target.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })];
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Vulkan ordered draw batch"),
                        color_attachments: &colors,
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &target.depth,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            }),
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    passes += 1;
                    let mut current_clip=None;
                    let mut current_viewport = None;
                    let mut current_pipeline: Option<&wgpu::RenderPipeline> = None;
                    let mut current_binding = None;
                    let mut stencil_reference = 0;
                    pass.set_vertex_buffer(0, vb.as_ref().unwrap().slice(..));
                    if let Some(indices) = &self.quad_indices {
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                    }
                    while let Some(Command::Draw {
                        vertices: geometry,
                        target: next,
                        viewport: v,
                        scissor: clip,
                        state,
                        ..
                    }) = commands.get(index)
                    {
                        if !Arc::ptr_eq(target, next) {
                            break;
                        }
                        let batch = batches[index].as_ref().unwrap();
                        let pipeline = pipelines[batch.pipeline_index].as_ref();
                        if !current_pipeline.is_some_and(|current| std::ptr::eq(current, pipeline)) {
                            pass.set_pipeline(pipeline);
                            current_pipeline = Some(pipeline);
                        }
                        if state[52] != 0 && stencil_reference != state[57] & 0xff {
                            stencil_reference = state[57] & 0xff;
                            pass.set_stencil_reference(stencil_reference);
                        }
                        // All scene pipelines share the same bind group layout.
                        let binding = bindings[index].as_ref().unwrap();
                        let key = (Arc::as_ptr(binding), batch.uniform_offset);
                        if current_binding != Some(key) {
                            pass.set_bind_group(0, binding.as_ref(), &[batch.uniform_offset]);
                            current_binding = Some(key);
                        }
                        let end = batch.command_end;
                        if current_viewport != Some(*v) {
                            pass.set_viewport(
                                v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32,
                                f32::from_bits(v[4]), f32::from_bits(v[5]),
                            );
                            current_viewport = Some(*v);
                        }
                        if current_clip!=Some(*clip){pass.set_scissor_rect(clip[0],clip[1],clip[2],clip[3]);current_clip=Some(*clip);}
                        let mut first = (batch.vertices.start / 32) as u32;
                        let limit = (batch.vertices.end / 32) as u32;
                        if geometry.len() == 128 {
                            debug_assert_eq!((limit-first)%4,0);
                            while first < limit {
                                let count = ((limit-first)/4).min(QUADS);
                                pass.draw_indexed(0..6*count, first as i32, 0..1);
                                first += count*4;
                            }
                        } else {
                            pass.draw(first..limit, 0..1);
                        }
                        self.batch_counts[0]+=(end-index)as u64;
                        self.batch_counts[1]+=1;
                        draws += 1;
                        index=end;
                    }
                }
            }
        }
        if time_gpu {
            self.gpu_timing.as_mut().unwrap().end(&mut encoder);
        }
        let deferred = pending.is_some();
        if let Some(slot) = pending {
            *slot = Some(encoder);
        } else {
            let submission = self.queue.submit([encoder.finish()]);
            self.retire_submission(submission);
        }
        let api = self.api_label();
        if self.metrics.record(api, started, draws, passes, deferred){self.log_storage();rbo_diagnostics::line(format_args!("RBO_RENDER reusable_frame_bytes={} cached_texture_bindings={} submitted_batches={} upload_pending_bytes={}",self.retained_frame_storage(),self.texture_bindings.len(),self.submissions.len(),self.upload_bytes));rbo_diagnostics::line(format_args!("RBO_RENDER batching source_draws={} gpu_draws={} merged={}",self.batch_counts[0],self.batch_counts[1],self.batch_counts[0]-self.batch_counts[1]));self.batch_counts=[0;2];
            self.report_queue();
        }
        // Reuse CPU staging too; release resource references after submission.
        if cacheable && batches.capacity() <= 16384 && pipelines.capacity() <= 16384
            && bindings.capacity() <= 16384 {
            std::mem::swap(&mut commands, &mut previous);
            self.previous_queue = previous;
        } else {
            batches.clear();
            pipelines.clear();
            bindings.clear();
        }
        vertices.clear();
        uniforms.clear();
        commands.clear();
        // Retain a bounded working set rather than a rare enormous frame forever.
        if vertices.capacity()>4*1024*1024{vertices=Vec::new();}
        if uniforms.capacity()>16*1024*1024{uniforms=Vec::new();}
        if commands.capacity()>16384{commands=Vec::new();}
        if batches.capacity()>16384{batches=Vec::new();}
        if pipelines.capacity()>16384{pipelines=Vec::new();}
        if bindings.capacity()>16384{bindings=Vec::new();}
        self.commands=commands;
        self.scratch=FrameScratch{vertices,uniforms,batches,pipelines,bindings};
        Ok(())
    }
    pub fn readback(&mut self, id: u32) -> Result<Vec<u8>> {
        self.flush()?;
        let t = self.targets.get(&id).ok_or("No readback target")?.clone();
        let pitch = (t.width * 4 + 255) & !255;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: pitch as u64 * t.height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            t.image.as_image_copy(),
            wgpu::ImageCopyBuffer {
                buffer: &buffer,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(t.height),
                },
            },
            wgpu::Extent3d {
                width: t.width,
                height: t.height,
                depth_or_array_layers: 1,
            },
        );
        let submission=self.queue.submit([encoder.finish()]);
        self.retire_submission(submission);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = buffer.slice(..).get_mapped_range();
        let mut out = Vec::with_capacity(t.width as usize * t.height as usize * 4);
        for row in mapped.chunks(pitch as usize) {
            out.extend_from_slice(&row[..t.width as usize * 4]);
        }
        drop(mapped);
        buffer.unmap();
        self.presentation.source_readback(t.source,out)
    }
}
#[cfg(test)]mod native_canvas_tests{
 use super::*;
 #[test]fn four_by_three_draws_single_physical_pixel_details_before_logical_capture(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(false,[1280,960]).unwrap()).unwrap();r.scene(Some(0));r.target(1,640,480).unwrap();
  assert_eq!(r.target_size(1).unwrap(),[640,480]);assert_eq!([r.targets[&1].width,r.targets[&1].height],[1280,960]);
  r.clear(3,0xff0000ff).unwrap();
  let mut stripe=vec![0u8;128];for(i,v)in stripe.chunks_exact_mut(32).enumerate(){v[..4].copy_from_slice(&(99.5f32+if i%2==0{0.}else{0.5}).to_le_bytes());v[4..8].copy_from_slice(&(-0.5f32+if i<2{0.}else{480.}).to_le_bytes());v[12..16].copy_from_slice(&1f32.to_le_bytes());v[16..20].copy_from_slice(&0xffff0000u32.to_le_bytes());}
  r.draw(&stripe).unwrap();r.ensure_target(2,1280,960).unwrap();let src=r.targets[&1].clone();let dst=r.targets[&2].clone();r.commands.push(Command::Copy{source:src,destination:dst,rect:[0,0,1280,960],origin:[0,0]});
  let pixels=r.readback(2).unwrap();for(x,color)in[(199,[0,0,255,255]),(200,[255,0,0,255]),(201,[0,0,255,255])]{let i=(400*1280+x)*4;assert_eq!(pixels[i..i+4],color,"physical x{x}");}
  assert_eq!(r.readback(1).unwrap().len(),640*480*4);
  r.ensure_target(3,640,480).unwrap();r.copy_target(1,3,[0,0,640,480],[0,0]).unwrap();assert_eq!(r.readback(1).unwrap(),r.readback(3).unwrap());
  r.ensure_target(4,16,16).unwrap();r.bind_target(4).unwrap();r.clear(3,0xff00ff00).unwrap();r.copy_target(4,3,[0,0,16,16],[10,20]).unwrap();
  let capture=r.readback(3).unwrap();let i=(20*640+10)*4;assert_eq!(capture[i..i+4],[0,255,0,255]);
 }
 #[test]fn source_capture_and_full_frame_copy_keep_logical_sizes_at_native_resolution(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(true,[1280,720]).unwrap()).unwrap();r.target(1,640,480).unwrap();assert_eq!(r.target_size(1).unwrap(),[640,480]);assert_eq!([r.targets[&1].width,r.targets[&1].height],[1280,720]);r.clear(3,0xff123456).unwrap();r.ensure_target(2,640,480).unwrap();r.copy_target(1,2,[0,0,640,480],[0,0]).unwrap();let bytes=r.readback(2).unwrap();assert_eq!(bytes.len(),640*480*4);assert!(bytes.chunks_exact(4).all(|p|p==[0x12,0x34,0x56,255]));r.ensure_target(3,32,32).unwrap();r.copy_target(1,3,[0,0,32,32],[0,0]).unwrap();assert!(r.readback(3).unwrap().chunks_exact(4).all(|p|p==[0x12,0x34,0x56,255]));
 }
}

#[cfg(test)]mod native_movie_composition_tests{
 use super::*;
 #[test]fn bezel_stays_outside_four_by_three_and_movie_texture_is_reused(){
  let mut r=Renderer::new().unwrap();r.bezel(1672,941,&[255,0,0,255].repeat(1672*941)).unwrap();r.movie_frame(&[0,0,255,255].repeat(640*480)).unwrap();let movie=r.movie.as_ref().unwrap().clone();r.movie_frame(&[0,0,255,255].repeat(640*480)).unwrap();assert!(Arc::ptr_eq(&movie,r.movie.as_ref().unwrap()));
  r.target(123,1600,900).unwrap();r.flush().unwrap();let target=r.targets.get(&123).unwrap().clone();let output=crate::presentation::Presentation::default().output([640,480],[1600,900],None);
  r.compose(None,&movie.view,&target.view,wgpu::TextureFormat::Rgba8Unorm,1600,900,output,true,false).unwrap();let pixels=r.readback(123).unwrap();
  for(x,expected)in[(2,[255,0,0,255]),(199,[255,0,0,255]),(200,[0,0,255,255]),(800,[0,0,255,255]),(1399,[0,0,255,255]),(1400,[255,0,0,255]),(1597,[255,0,0,255])]{let n=(450*1600+x)*4;assert_eq!(pixels[n..n+4],expected,"x{x}");}
  r.movie_close();assert!(r.movie.is_none());
 }
}

#[cfg(test)]mod stage_select_canvas_tests{
 use super::*;
 #[test]fn background_layer_coefficient_does_not_leak_into_following_entity_draws(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(true,[1600,900]).unwrap()).unwrap();r.scene(Some(0));r.camera([100.,1.]);r.target(1,640,480).unwrap();
  let mut entity=rectangle(100.,100.,80.,120.,0xffffffff);for v in entity.chunks_exact_mut(32){v[12..16].copy_from_slice(&0.002f32.to_le_bytes());}let source=entity.clone();
  r.draw_anchored(&entity,None).unwrap();r.draw_anchored_background(&entity,None,Some(25000.)).unwrap();r.draw_anchored(&entity,None).unwrap();
  let points:Vec<_>=r.commands.iter().filter_map(|c|if let Command::Draw{vertices,..}=c{Some(vertices)}else{None}).collect();
  assert_eq!(points.len(),3);assert_eq!(points[0],points[2]);assert_ne!(points[0],points[1]);assert_eq!(entity,source);
 }
 fn rectangle(x:f32,y:f32,w:f32,h:f32,color:u32)->Vec<u8>{let mut b=vec![0u8;128];for(i,v)in b.chunks_exact_mut(32).enumerate(){v[..4].copy_from_slice(&(x+if i%2==0{0.}else{w}).to_le_bytes());v[4..8].copy_from_slice(&(y+if i<2{0.}else{h}).to_le_bytes());v[12..16].copy_from_slice(&1f32.to_le_bytes());v[16..20].copy_from_slice(&color.to_le_bytes());}b}
 #[test]fn black_stage_select_transition_covers_both_native_side_patterns(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(true,[1600,900]).unwrap()).unwrap();r.scene(Some(6));r.target(1,640,480).unwrap();
  r.draw_anchored(&rectangle(-128.,-128.,1024.,768.,0xff00ff00),Some(9)).unwrap();
  r.draw_anchored(&rectangle(0.,0.,640.,480.,0xff000000),Some(15)).unwrap();
  r.ensure_target(2,1600,900).unwrap();let src=r.targets.get(&1).unwrap().clone();let dst=r.targets.get(&2).unwrap().clone();r.commands.push(Command::Copy{source:src,destination:dst,rect:[0,0,1600,900],origin:[0,0]});
  let pixels=r.readback(2).unwrap();for x in [0,100,199,200,800,1399,1400,1500,1599]{let n=(450*1600+x)*4;assert_eq!(pixels[n..n+4],[0,0,0,255],"x{x}");}
 }
 #[test]fn gpu_extends_the_background_while_clipping_stage_map_to_original_frame(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(true,[1600,900]).unwrap()).unwrap();r.scene(Some(6));r.target(1,640,480).unwrap();r.draw_anchored(&rectangle(-128.,-128.,1024.,768.,0xff00ff00),Some(9)).unwrap();r.draw_anchored(&rectangle(0.,0.,640.,480.,0xffff0000),None).unwrap();r.ensure_target(2,1600,900).unwrap();let src=r.targets.get(&1).unwrap().clone();let dst=r.targets.get(&2).unwrap().clone();r.commands.push(Command::Copy{source:src,destination:dst,rect:[0,0,1600,900],origin:[0,0]});let pixels=r.readback(2).unwrap();for(x,color)in[(100,[0,255,0,255]),(800,[255,0,0,255]),(1500,[0,255,0,255])]{let n=(450*1600+x)*4;assert_eq!(pixels[n..n+4],color,"x{x}");}
 }
 #[test]fn gpu_ranking_background_is_wide_and_tables_and_fades_remain_correct(){
  let mut r=Renderer::new().unwrap();r.presentation(crate::presentation::Presentation::new(true,[1600,900]).unwrap()).unwrap();r.scene(Some(10));r.target(1,640,480).unwrap();
  r.draw_anchored(&rectangle(0.,0.,1024.,512.,0xff00ff00),Some(8)).unwrap();r.draw_anchored(&rectangle(0.,0.,640.,480.,0xffff0000),Some(15)).unwrap();
  for y in [0., 432.] {
   r.draw_anchored(&rectangle(0., y, 640., 48., 0xff0000ff), Some(13)).unwrap();
  }
  r.ensure_target(2,1600,900).unwrap();let src=r.targets[&1].clone();let dst=r.targets[&2].clone();r.commands.push(Command::Copy{source:src,destination:dst,rect:[0,0,1600,900],origin:[0,0]});
  let pixels=r.readback(2).unwrap();for(x,color)in[(100,[0,255,0,255]),(800,[255,0,0,255]),(1500,[0,255,0,255])]{let i=(450*1600+x)*4;assert_eq!(pixels[i..i+4],color);}
  for y in [10, 890] {
   for x in [0, 800, 1599] {
    let i = (y * 1600 + x) * 4;
    assert_eq!(pixels[i..i + 4], [0, 0, 255, 255], "x={x}, y={y}");
   }
  }
  r.draw_anchored(&rectangle(0.,0.,640.,480.,0xff000000),Some(15)).unwrap();let src=r.targets[&1].clone();let dst=r.targets[&2].clone();r.commands.push(Command::Copy{source:src,destination:dst,rect:[0,0,1600,900],origin:[0,0]});
  let pixels=r.readback(2).unwrap();assert!(pixels.chunks_exact(4).all(|p|p==[0,0,0,255]));
 }
}

#[cfg(test)]mod storage_tests{
 use super::*;
 fn quad(color:u32)->Vec<u8>{let mut bytes=vec![0;128];for(i,v)in bytes.chunks_exact_mut(32).enumerate(){v[..4].copy_from_slice(&(if i%2==0{-0.5f32}else{15.5}).to_le_bytes());v[4..8].copy_from_slice(&(if i<2{-0.5f32}else{15.5}).to_le_bytes());v[12..16].copy_from_slice(&1f32.to_le_bytes());v[16..20].copy_from_slice(&color.to_le_bytes());}bytes}
 #[test]fn reused_buffers_preserve_submission_order_and_keep_resources_bounded(){
  let mut r=Renderer::new().unwrap();r.target(1,16,16).unwrap();r.target(2,16,16).unwrap();r.viewport([0,0,16,16,0f32.to_bits(),1f32.to_bits()]);
  for _ in 0..32{for(id,color)in[(1,0xffff0000),(2,0xff0000ff)]{r.bind_target(id).unwrap();r.draw(&quad(color)).unwrap();r.flush().unwrap();assert!(r.submissions.len()<=3);assert_eq!(r.retained_frame_storage(),8192);assert_eq!(r.texture_bindings.len(),1);}}
  assert!(r.readback(1).unwrap().chunks_exact(4).all(|p|p==[255,0,0,255]));
  assert!(r.readback(2).unwrap().chunks_exact(4).all(|p|p==[0,0,255,255]));
  r.upload(7,1,1,&[255,255,255,255]).unwrap();r.bind_texture(Some(7)).unwrap();r.draw(&quad(0xff00ff00)).unwrap();r.flush().unwrap();assert_eq!(r.texture_bindings.len(),2);
  r.release_texture(7);assert_eq!(r.texture_bindings.len(),1);
  r.upload(7,1,1,&[255,255,255,255]).unwrap();r.bind_texture(Some(7)).unwrap();r.draw(&quad(0xff00ff00)).unwrap();r.flush().unwrap();assert_eq!(r.texture_bindings.len(),2);
  assert!(r.readback(2).unwrap().chunks_exact(4).all(|p|p==[0,255,0,255]));
  // Distinct uniform state still exercises buffer growth/cache invalidation;
  // identical draws now share one uniform and intentionally avoid that growth.
  for i in 0..100{r.state(24,i).unwrap();r.draw(&quad(0xff00ff00)).unwrap();}r.flush().unwrap();assert!(r.retained_frame_storage()>8192);assert_eq!(r.texture_bindings.len(),1);
 }
 #[test]
 fn threaded_scene_preserves_order_and_owned_vertices_across_barriers() {
    let mut r = crate::modern::Renderer::new("vulkan").unwrap();
    r.target(1,16,16).unwrap();
    r.viewport([0,0,16,16,0f32.to_bits(),1f32.to_bits()]);
    r.scene_mode(Some(0),true);
    r.clear(3,0xff000000).unwrap();
    let mut pixels = quad(0xff00ff00);
    for _ in 0..513 { r.draw(&pixels).unwrap(); }
    pixels.fill(0);
    r.end_scene();
    assert!(r.readback(1).unwrap().chunks_exact(4).all(|p| p == [0,255,0,255]));
    r.clear(3,0xff000000).unwrap();
    r.draw(&quad(0xffff0000)).unwrap();
    r.draw(&quad(0xffff0000)[..96]).unwrap();
    r.scene_mode(None,false);
    assert!(r.readback(1).unwrap().chunks_exact(4).all(|p| p == [255,0,0,255]));
 }

 #[test]
 fn gameplay_queue_reuses_only_matching_resources_and_updates_geometry() {
    let mut r = Renderer::new().unwrap();
    r.target(1,16,16).unwrap();
    r.viewport([0,0,16,16,0f32.to_bits(),1f32.to_bits()]);
    r.scene(Some(0));
    for color in [0xff00ff00,0xff00ff00,0xffff0000] {
        r.draw(&quad(color)).unwrap();
        r.flush().unwrap();
    }
    assert_eq!(r.plan_counts, [1,1,1]);
    assert!(r.readback(1).unwrap().chunks_exact(4).all(|p| p == [255,0,0,255]));
    r.upload(7,1,1,&[255;4]).unwrap();
    r.bind_texture(Some(7)).unwrap();
    r.draw(&quad(0xffff0000)).unwrap();
    r.flush().unwrap();
    assert_eq!(r.plan_counts[0], 2);
    r.release_texture(7);
    assert!(r.previous_queue.is_empty());
 }

 #[test]fn repeated_sprites_share_one_uniform_and_one_ordered_gpu_draw(){
  let mut r=Renderer::new().unwrap();r.target(1,16,16).unwrap();r.viewport([0,0,16,16,0f32.to_bits(),1f32.to_bits()]);
  for _ in 0..4096{r.draw(&quad(0xff00ff00)).unwrap();}
  let p=r.readback(1).unwrap();assert!(p.chunks_exact(4).all(|v|v==[0,255,0,255]));
  assert_eq!(r.batch_counts,[4096,1]);assert_eq!(r.frame_uniforms.as_ref().unwrap().1,4096);
  let capacities=(r.commands.capacity(),r.scratch.vertices.capacity(),r.scratch.uniforms.capacity());
  for _ in 0..4096{r.draw(&quad(0xff00ff00)).unwrap();}r.flush().unwrap();
  assert_eq!((r.commands.capacity(),r.scratch.vertices.capacity(),r.scratch.uniforms.capacity()),capacities);
 }
 #[test]fn loading_uploads_are_submitted_in_bounded_batches_without_presents(){
  let mut r=Renderer::new().unwrap();let pixels=vec![255;1024*1024*4];
  for id in 1..13{r.upload(id,1024,1024,&pixels).unwrap();assert!(r.upload_bytes<8*1024*1024);assert!(r.submissions.len()<=3);r.release_texture(id);}
  assert!(r.textures.is_empty());assert!(r.texture_bindings.is_empty());
 }
}

#[cfg(test)]
mod margin_tests {
    use super::*;
    fn renderer(wide:bool)->Renderer {
        let mut r=Renderer::new().unwrap();
        r.presentation(crate::presentation::Presentation::new(wide,[1600,900]).unwrap()).unwrap();
        r.scene(Some(0));r.target(1,640,480).unwrap();
        for key in [7,14,15,27] {r.state(key,0).unwrap();}
        r
    }
    fn rectangle(r:&mut Renderer,left:f32,right:f32,color:u32) {
        let mut quad=[0u8;128];
        for(i,v)in quad.chunks_exact_mut(32).enumerate(){
            v[..4].copy_from_slice(&(if i%2==0{left-0.5}else{right-0.5}).to_le_bytes());
            v[4..8].copy_from_slice(&(if i<2{-0.5f32}else{479.5}).to_le_bytes());
            v[12..16].copy_from_slice(&1f32.to_le_bytes());
            v[16..20].copy_from_slice(&color.to_le_bytes());
        }
        // Explicit world tag avoids HUD anchoring based on a flat rectangle.
        r.draw_anchored(&quad,Some(15)).unwrap();
    }
    fn pixels(r:&mut Renderer,source:u32)->Vec<u8> {
        r.ensure_target(99,1600,900).unwrap();
        r.commands.push(Command::Copy{source:r.targets[&source].clone(),destination:r.targets[&99].clone(),rect:[0,0,1600,900],origin:[0,0]});
        r.readback(99).unwrap()
    }
    fn color(p:&[u8],x:usize)->[u8;4] {p[(450*1600+x)*4..(450*1600+x)*4+4].try_into().unwrap()}
    #[test]
    fn depth_clears_between_layers_preserve_current_wide_background() {
        let mut r=renderer(true);r.clear(3,0xffffffff).unwrap();
        rectangle(&mut r,-107.,747.,0xff00ff00);
        let saved=(r.state,r.bound,r.viewport);
        // Source411164 repeats this operation on render depth-group changes.
        for _ in 0..3 {r.clear(2,0).unwrap();}
        assert_eq!((r.state,r.bound,r.viewport),saved);
        rectangle(&mut r,300.,340.,0xffff0000);
        let p=pixels(&mut r,1);
        for x in [1,100,300,1300,1500,1598] {assert_eq!(color(&p,x),[0,255,0,255],"background at x{x}");}
        assert_eq!(color(&p,800),[255,0,0,255]);
    }
    #[test]
    fn new_frame_erases_stale_sides_once_without_erasing_later_layers() {
        let mut r=renderer(true);r.clear(3,0xffffffff).unwrap();
        rectangle(&mut r,-107.,747.,0xff00ff00);
        let _=pixels(&mut r,1); // GPU readback alone is not a source frame boundary.
        r.finish_frame();r.clear(2,0).unwrap();
        let saved=(r.state,r.bound,r.viewport);
        rectangle(&mut r,1.,639.,0xff0000ff);
        assert_eq!((r.state,r.bound,r.viewport),saved);
        for _ in 0..3 {r.clear(2,0).unwrap();}
        let p=pixels(&mut r,1);
        for x in [1,100,1500,1598] {assert_eq!(color(&p,x),[0,0,0,255],"stale margin at x{x}");}
        for x in [300,800,1300] {assert_eq!(color(&p,x),[0,0,255,255]);}
        // One rectangle pair only, despite repeated depth clears and readback.
        r.clear(2,0).unwrap();rectangle(&mut r,-107.,0.,0xffffff00);
        let p=pixels(&mut r,1);assert_eq!(color(&p,100),[255,255,0,255]);
    }
    #[test]
    fn copied_wide_frame_survives_later_hud_and_depth_clear() {
        let mut r=renderer(true);r.clear(3,0xff00ff00).unwrap();
        r.ensure_target(2,640,480).unwrap();
        r.copy_target(1,2,[0,0,640,480],[0,0]).unwrap();r.bind_target(2).unwrap();
        r.clear(2,0).unwrap();rectangle(&mut r,300.,340.,0xffff0000);
        let p=pixels(&mut r,2);
        for x in [1,100,1500,1598] {assert_eq!(color(&p,x),[0,255,0,255]);}
        assert_eq!(color(&p,800),[255,0,0,255]);
    }
    #[test]
    fn original_canvas_and_nonworld_scene_keep_depth_only_color_semantics() {
        for (wide,scene) in [(false,0),(true,2)] {
            let mut r=renderer(wide);r.scene(Some(scene));r.clear(3,0xff123456).unwrap();r.finish_frame();
            r.clear(2,0).unwrap();rectangle(&mut r,300.,340.,0xffff0000);
            let p=pixels(&mut r,1);
            for x in [1,100,1500,1598] {assert_eq!(color(&p,x),[0x12,0x34,0x56,255]);}
        }
    }
    #[test]
    fn adjacent_batch_matches_scalar_blending_and_preserves_barriers() {
        let mut grouped=renderer(true);let mut scalar=renderer(true);
        for r in [&mut grouped,&mut scalar]{r.clear(3,0xff102030).unwrap();r.state(27,1).unwrap();r.state(19,5).unwrap();r.state(20,6).unwrap();}
        for color in [0x80ff0000,0x8000ff00,0x800000ff,0x80ffffff]{
            rectangle(&mut grouped,100.,500.,color);
            scalar.clear(2,0).unwrap();rectangle(&mut scalar,100.,500.,color);
        }
        assert_eq!(pixels(&mut grouped,1),pixels(&mut scalar,1));
        assert_eq!(grouped.batch_counts,[4,1]);assert_eq!(scalar.batch_counts,[4,4]);
        // State differences cannot be merged even when target and texture match.
        grouped.finish_frame();rectangle(&mut grouped,100.,500.,0xffff0000);
        grouped.state(27,0).unwrap();rectangle(&mut grouped,100.,500.,0xff0000ff);
        assert!(!compatible_draws(&grouped.commands[grouped.commands.len()-2],&grouped.commands[grouped.commands.len()-1]));
        let capacity=grouped.scratch.vertices.capacity();assert!(capacity>0);
        grouped.flush().unwrap();assert!(grouped.scratch.vertices.capacity()>=capacity);
    }
    #[test]
    fn narrow_world_crop_fills_native_width_and_leaves_hud_and_four_by_three_unchanged(){
        for wide in [true,false]{
            let mut r=renderer(wide);r.clear(3,0xff0000ff).unwrap();
            let mut q=[0u8;128];for(i,v)in q.chunks_exact_mut(32).enumerate(){v[..4].copy_from_slice(&(if i%2==0{-0.5f32}else{639.5}).to_le_bytes());v[4..8].copy_from_slice(&(if i<2{-0.5f32}else{479.5}).to_le_bytes());v[12..16].copy_from_slice(&0.002f32.to_le_bytes());v[16..20].copy_from_slice(&0xff00ff00u32.to_le_bytes());}
            r.draw_anchored_presentation(&q,Some(15),None,Some(4./3.)).unwrap();
            let p=pixels(&mut r,1);for x in[1,100,800,1500,1598]{assert_eq!(color(&p,x),[0,255,0,255]);}
            let mut hud=q;for v in hud.chunks_exact_mut(32){v[12..16].copy_from_slice(&1f32.to_le_bytes());}
            r.draw_anchored_presentation(&hud,Some(0),None,None).unwrap();
            r.draw_anchored_presentation(&hud,Some(0),None,Some(4./3.)).unwrap();
            let n=r.commands.len();let(Command::Draw{vertices:a,..},Command::Draw{vertices:b,..})=(&r.commands[n-2],&r.commands[n-1])else{panic!()};assert_eq!(a,b);
        }
    }
}


#[cfg(test)]
mod online_presentation_tests {
    use super::*;

    #[test]
    fn cached_online_frame_is_immutable_until_next_confirmed_capture() {
        let mut renderer = Renderer::new().unwrap();
        renderer.target(1, 32, 32).unwrap();
        renderer.clear(3, 0xff123456).unwrap();
        renderer.capture_online_frame(1).unwrap();
        let cached = renderer.online_frame.as_ref().unwrap().0.clone();
        renderer.clear(3, 0xffabcdef).unwrap();
        renderer.flush().unwrap();
        renderer.ensure_target(2, 32, 32).unwrap();
        renderer.flush().unwrap();
        let copy_cached = |renderer: &mut Renderer| {
            let mut encoder = renderer.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_texture(cached._image.as_image_copy(),
                renderer.targets[&2].image.as_image_copy(), cached._image.size());
            let submission = renderer.queue.submit([encoder.finish()]);
            renderer.retire_submission(submission);
            renderer.readback(2).unwrap()
        };
        assert!(copy_cached(&mut renderer).chunks_exact(4).all(|pixel| pixel == [0x12,0x34,0x56,255]));
        renderer.capture_online_frame(1).unwrap();
        assert!(Arc::ptr_eq(&cached, &renderer.online_frame.as_ref().unwrap().0));
        assert!(copy_cached(&mut renderer).chunks_exact(4).all(|pixel| pixel == [0xab,0xcd,0xef,255]));
    }
}

#[test]
fn gpu_frame_sums_batches_and_composition_without_idle_gaps() {
    let bytes = [10u64, 30, 100, 130, 200, 210].map(u64::to_le_bytes);
    let (draw, compose) = GpuTiming::durations(bytes.as_flattened(), 1000.).unwrap();
    assert!((draw - 0.05).abs() < 1e-9);
    assert!((compose - 0.01).abs() < 1e-9);
}

#[test]
fn gpu_frame_reads_two_submissions_and_composition() {
    let mut r = Renderer::new().unwrap();
    if r.gpu_timing.is_none() { return; }
    r.scene(Some(0));
    r.target(1, 32, 32).unwrap();
    r.ensure_target(2, 32, 32).unwrap();
    for color in [0xff112233, 0xff445566] {
        r.clear(3, color).unwrap();
        r.flush().unwrap();
    }
    let source = r.targets[&1].clone();
    let output = r.targets[&2].clone();
    r.profile_location(Some((1, 1)));
    r.compose(None,&source.view, &output.view, wgpu::TextureFormat::Rgba8Unorm,
        32, 32, ([0., 0., 32., 32.], [0, 0, 32, 32]), false,true).unwrap();
    let timing = r.gpu_timing.as_mut().unwrap();
    timing.finish(true);
    assert_eq!(timing.sample, Some((1, 1, 3)));
    r.device.poll(wgpu::Maintain::Wait);
    timing.collect(r.queue.get_timestamp_period(), "Vulkan");
    assert!(timing.sample.is_none());
}


#[test]
fn combined_scene_and_composition_preserve_color() {
    let mut r = Renderer::new().unwrap();
    r.scene(Some(0));
    r.target(1,32,32).unwrap();
    r.ensure_target(2,32,32).unwrap();
    r.profile_location(Some((1,1)));
    r.clear(3,0xff123456).unwrap();
    let mut pending = None;
    r.encode_scene(Some(&mut pending)).unwrap();
    assert!(pending.is_some());
    let source = r.targets[&1].clone();
    let output = r.targets[&2].clone();
    r.compose(pending,&source.view,&output.view,wgpu::TextureFormat::Rgba8Unorm,
        32,32,([0.,0.,32.,32.],[0,0,32,32]),false,true).unwrap();
    if let Some(timing) = &mut r.gpu_timing {
        timing.finish(true);
        assert_eq!(timing.sample, Some((1,1,2)));
        r.device.poll(wgpu::Maintain::Wait);
        timing.collect(r.queue.get_timestamp_period(), "Vulkan");
        assert!(timing.sample.is_none());
    }
    assert_eq!(r.readback(1).unwrap(),r.readback(2).unwrap());
}
