//! Ordered, bounded Vulkan command capture. The worker owns no guest pointers.
//! Window operations and resource lifetime changes stay on the host thread.
use crate::{renderer::Renderer, Result};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};

const CHUNK: usize = 128;
const OUTSTANDING: usize = 2;

#[derive(Clone, Copy)]
enum Op {
    Texture(Option<u32>),
    State(u32, u32),
    Viewport([u32; 6]),
    Filter(u32, bool),
    Camera([f32; 2]),
    Clear(u32, u32),
    Draw(usize, usize, Option<u8>, Option<f32>, Option<f32>),
    Submit,
}

struct Batch {
    ops: Vec<Op>,
    bytes: Vec<u8>,
}
impl Default for Batch {
    fn default() -> Self {
        Self { ops: Vec::with_capacity(CHUNK), bytes: Vec::with_capacity(CHUNK * 128) }
    }
}
impl Batch {
    fn run(&self, r: &mut Renderer) -> Result<()> {
        for &op in &self.ops {
            match op {
                Op::Texture(id) => r.bind_texture(id)?,
                Op::State(k,v) => r.state(k,v)?,
                Op::Viewport(v) => r.viewport(v),
                Op::Filter(k,v) => r.filter(k,v),
                Op::Camera(v) => r.camera(v),
                Op::Clear(f,c) => { r.clear(f,c)?; }
                Op::Draw(start,len,player,projection,scale) => {
                    r.draw_anchored_presentation(&self.bytes[start..start+len], player, projection, scale)?;
                }
                Op::Submit => r.flush()?,
            }
        }
        Ok(())
    }
}

struct Worker {
    send: mpsc::SyncSender<Batch>,
    done: mpsc::Receiver<(Batch, Result<()>, u128)>,
    thread: std::thread::JoinHandle<()>,
}

// A synchronous lane has exclusive access during every &mut call. Only
// the optional worker requires shared ownership and locking per command.
enum Storage {
    Local(Box<Mutex<Renderer>>),
    Shared(Arc<Mutex<Renderer>>),
}
pub(crate) struct Lane {
    renderer: Storage,
    worker: Option<Worker>,
    active: bool,
    // State writes are idempotent between resource barriers.
    state: [Option<u32>;64],
    bound: Option<Option<u32>>,
    reused: u64,
    current: Batch,
    pool: Vec<Batch>,
    pending: usize,
    failure: Option<String>,
    batches: u64,
    wait_ns: u128,
    work_ns: u128,
}

impl Lane {
    pub fn new(renderer: Renderer) -> Self {
        let vulkan = renderer.api_label() == "Vulkan";
        let enabled = vulkan
            && std::env::var("RBO_RENDER_THREAD").as_deref() == Ok("1");
        let renderer = Arc::new(Mutex::new(renderer));
        let worker = if enabled {
            let gpu = Arc::clone(&renderer);
            let (send, rx) = mpsc::sync_channel::<Batch>(OUTSTANDING);
            let (tx, done) = mpsc::channel();
            std::thread::Builder::new().name("rbo-vulkan-prepare".into()).spawn(move || {
                while let Ok(mut batch) = rx.recv() {
                    let start = std::time::Instant::now();
                    let result = match gpu.lock() {
                        Ok(mut r) => batch.run(&mut r),
                        Err(_) => Err("Vulkan worker unavailable".into()),
                    };
                    let failed = result.is_err();
                    batch.ops.clear();
                    batch.bytes.clear();
                    if tx.send((batch, result, start.elapsed().as_nanos())).is_err() || failed { break; }
                }
            }).ok().map(|thread| Worker {send, done, thread})
        } else { None };
        rbo_diagnostics::line(format_args!(
            "RBO_RENDER_THREAD configured={} started={} chunk={} max_pending={}",
            enabled, worker.is_some(), CHUNK, OUTSTANDING));
        let renderer = if vulkan && !enabled && std::env::var("RBO_LOCAL_LANE").as_deref() != Ok("0") {
            match Arc::try_unwrap(renderer) {
                Ok(lock) => Storage::Local(Box::new(lock)),
                Err(shared) => Storage::Shared(shared),
            }
        } else { Storage::Shared(renderer) };
        Self { renderer, worker, active:false, state:[None;64], bound:None, reused:0, current:if enabled { Batch::default() } else { Batch { ops:Vec::new(), bytes:Vec::new() } }, pool:Vec::new(),
            pending:0, failure:None, batches:0, wait_ns:0, work_ns:0 }
    }

    // These queries never depend on pending state or texture binds.
    pub fn view(&self) -> MutexGuard<'_, Renderer> {
        let lock: &Mutex<Renderer> = match &self.renderer {
            Storage::Local(lock) => lock.as_ref(),
            Storage::Shared(lock) => lock.as_ref(),
        };
        lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn collect(&mut self) {
        let start = std::time::Instant::now();
        match self.worker.as_ref().unwrap().done.recv() {
            Ok((batch, result, ns)) => {
                self.pending -= 1;
                self.pool.push(batch);
                self.work_ns += ns;
                if let Err(e) = result { self.failure.get_or_insert(e); }
            }
            Err(_) => {
                self.pending = 0;
                self.failure.get_or_insert_with(|| "Vulkan preparation thread stopped".into());
            }
        }
        self.wait_ns += start.elapsed().as_nanos();
    }

    fn post(&mut self) {
        if self.current.ops.is_empty() || self.failure.is_some() { return; }
        if self.pending == OUTSTANDING { self.collect(); }
        if self.failure.is_some() { return; }
        let batch = std::mem::replace(&mut self.current, self.pool.pop().unwrap_or_default());
        if self.worker.as_ref().unwrap().send.send(batch).is_ok() {
            self.pending += 1;
            self.batches += 1;
        } else {
            self.failure = Some("Vulkan preparation channel disconnected".into());
        }
    }

    fn barrier(&mut self) {
        // Only the worker path queues operations or caches bindings.
        if self.worker.is_none() { return; }
        self.state.fill(None);
        self.bound = None;
        self.post();
        while self.pending != 0 { self.collect(); }
        if self.batches >= 256 {
            rbo_diagnostics::line(format_args!("RBO_RENDER_THREAD batches={} worker_ns={} host_wait_ns={} reused_state={}",
                self.batches, self.work_ns, self.wait_ns, self.reused));
            self.reused = 0;
            self.batches = 0;
            self.work_ns = 0;
            self.wait_ns = 0;
        }
    }
    pub fn sync(&mut self) -> Result<MutexGuard<'_, Renderer>> {
        self.barrier();
        if let Some(e) = &self.failure { return Err(e.clone()); }
        Ok(self.view())
    }
    pub fn ordered(&mut self) -> MutexGuard<'_, Renderer> {
        self.barrier();
        self.view()
    }
    pub fn scene(&mut self, scene: Option<u32>, offline: bool) {
        let active = offline && scene == Some(0) && self.worker.is_some();
        if !active || !self.active { self.ordered().scene(scene); }
        self.active = active;
    }
    fn push(&mut self, op: Op) {
        if self.failure.is_some() { return; }
        self.current.ops.push(op);
        // Start the first independent vertex batch while the guest records the rest.
        if self.current.ops.len() == CHUNK || (self.pending == 0 && self.current.bytes.len() >= 4096) {
            self.post();
        }
    }
    pub fn end_scene(&mut self) {
        if self.active {
            self.push(Op::Submit);
            self.post();
        }
    }
    pub fn camera(&mut self, v: [f32;2]) {
        if let Storage::Local(lock) = &mut self.renderer {
            return lock.get_mut().unwrap_or_else(|e| e.into_inner()).camera(v);
        }
        if self.active { self.push(Op::Camera(v)); } else { self.view().camera(v); }
    }
    pub fn viewport(&mut self, v: [u32;6]) {
        if self.active { self.push(Op::Viewport(v)); } else { self.view().viewport(v); }
    }
    pub fn filter(&mut self, k:u32, v:bool) {
        if self.active { self.push(Op::Filter(k,v)); } else { self.view().filter(k,v); }
    }
    pub fn state(&mut self, k:u32, v:u32) -> Result<()> {
        if let Storage::Local(lock) = &mut self.renderer {
            return lock.get_mut().unwrap_or_else(|e| e.into_inner()).state(k,v);
        }
        if !self.active || k >= 64 { return self.sync()?.state(k,v); }
        if self.state[k as usize].replace(v) == Some(v) {
            self.reused += 1;
            return Ok(());
        }
        self.push(Op::State(k,v));
        Ok(())
    }
    pub fn bind_texture(&mut self, id:Option<u32>) -> Result<()> {
        if let Storage::Local(lock) = &mut self.renderer {
            return lock.get_mut().unwrap_or_else(|e| e.into_inner()).bind_texture(id);
        }
        if !self.active { return self.sync()?.bind_texture(id); }
        if self.bound.replace(id) == Some(id) {
            self.reused += 1;
            return Ok(());
        }
        self.push(Op::Texture(id));
        Ok(())
    }
    pub fn clear(&mut self, flags:u32, color:u32) -> Result<u32> {
        if !self.active { return self.sync()?.clear(flags,color); }
        self.push(Op::Clear(flags,color));
        Ok(0)
    }
    pub fn draw_anchored_presentation(&mut self, bytes:&[u8], player:Option<u8>,
        projection:Option<f32>, scale:Option<f32>) -> Result<()> {
        if let Storage::Local(lock) = &mut self.renderer {
            return lock.get_mut().unwrap_or_else(|e| e.into_inner())
                .draw_anchored_presentation(bytes,player,projection,scale);
        }
        if !self.active { return self.sync()?.draw_anchored_presentation(bytes,player,projection,scale); }
        if let Some(e) = &self.failure { return Err(e.clone()); }
        if !matches!(bytes.len(),96|128) { return Err("Expected three or four vertices".into()); }
        let offset = self.current.bytes.len();
        self.current.bytes.extend_from_slice(bytes);
        self.push(Op::Draw(offset,bytes.len(),player,projection,scale));
        Ok(())
    }
}
impl Drop for Lane {
    fn drop(&mut self) {
        self.barrier();
        if let Some(worker) = self.worker.take() {
            drop(worker.send);
            let _ = worker.thread.join();
        }
    }
}
