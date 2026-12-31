//! Group: guest CPU effects and compiled-block dispatcher. Not an instruction interpreter.
use crate::{image::Import, services::import_request, Host, Memory, Permission, Result};
use serde::Serialize;

#[path = "rotation.rs"]
mod rotation;
#[path = "title_settings.rs"]
mod title_settings;
#[path = "player_dialogue.rs"]
mod player_dialogue;
#[path = "fixed_step.rs"]
mod fixed_step;
#[cfg(feature = "online-experiment")]
pub(crate) use fixed_step::HZ as SIMULATION_HZ;
#[cfg(feature = "online-experiment")]
pub use fixed_step::SOURCE_TICK_CHECKPOINT;
#[path = "channel_table.rs"]
mod channel_table;
#[path = "rollback_snapshot.rs"]
mod rollback_snapshot;
pub use rollback_snapshot::IsolatedSnapshot;

#[cfg(test)]
#[path = "projection_stress.rs"]
mod projection_stress;

pub const STACK_BASE: u32 = 0x70000000;
pub const STACK_SIZE: u32 = 0x10000;
pub const INITIAL_SP: u32 = STACK_BASE + 0xF000;
pub const INPUT_BASE: u32 = 0x71000000;
pub const HEAP_BASE: u32 = 0x30000000;
// Preserve the original heap addresses until the initial arena fills.
pub const HEAP_SIZE: u32 = 0x4000000;
const HEAP_OVERFLOW_BASE: u32 = 0x80000000;
const HEAP_CHUNK_SIZE: u32 = 16 * 1024 * 1024;
pub const TEB_BASE: u32 = 0x7FFDE000;
pub const OPERATOR_NEW: u32 = 0x46FE13;
pub const HANDLER_ALLOC: u32 = 0x46fe25;
pub const OPERATOR_FREE: u32 = 0x46FDE4;
static IEEE_OPERAND_SAMPLES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static IMAGE_CONVERSION_SAMPLES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[derive(Debug)]
pub enum Flow {
    Jump(u32),
    Call { target: u32, return_to: u32 },
    Return(u16),
}

#[cfg(test)]
mod keyboard_mask_guard_tests {
    use super::*;
    #[test]
    fn cached_keyboard_pointer_must_not_alias_the_mask_written_during_the_scan() {
        let mut memory=Memory::default();
        for(base,size)in[(0x480000,0x10000),(0xd70000,0x10000),(0x72000000,0x2000)]{memory.map(base,size,Permission::ReadWrite,"own keyboard alias fixture",&[]).unwrap();}
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.memory.write32(0xd7c00c,0xd7c004-32).unwrap();
        m.memory.write32(0xd7c004,0x72001000).unwrap();
        m.memory.write(0x72001000,&[0x80;256]).unwrap();
        m.regs[6]=0x484f08;m.regs[7]=0;m.budget=u64::MAX;
        let before=(m.regs,m.flags,m.pc,m.steps,m.memory.read32(0xd7c004).unwrap(),m.memory.read(m.regs[4]-8,8).unwrap().to_vec());
        assert_eq!(m.try_keyboard_mask_scan(),None);
        assert_eq!((m.regs,m.flags,m.pc,m.steps,m.memory.read32(0xd7c004).unwrap(),m.memory.read(m.regs[4]-8,8).unwrap().to_vec()),before);
    }
}

/// A service suspends execution before crossing into the host. The driver must
/// release its Machine borrow before invoking an API that can call back.
#[derive(Clone)]
pub struct PendingService {
    pub request: crate::Request,
    pc: u32,
    sp: u32,
    return_to: u32,
    cleanup: u32,
}
#[cfg(feature = "online-experiment")]
impl PendingService {
    pub(crate) fn stack_pointer(&self) -> u32 { self.sp }
    pub(crate) fn guest_location(&self) -> (u32,u32) { (self.pc,self.sp) }
    pub(crate) fn return_address(&self) -> u32 { self.return_to }
    pub(crate) fn update_snapshot_hash(&self, hash: &mut sha2::Sha256) -> Result<()> {
        use sha2::Digest;
        for value in [self.pc, self.sp, self.return_to, self.cleanup] {
            hash.update(value.to_le_bytes());
        }
        let request = serde_json::to_vec(&self.request).map_err(|error| error.to_string())?;
        hash.update((request.len() as u64).to_le_bytes());
        hash.update(request);
        Ok(())
    }
}
pub enum Suspension {
    Yielded,
    Service(PendingService),
    Stopped,
}
#[derive(Clone)]
pub struct CallbackFrame {
    regs: [u32; 8],
    flags: u32,
    pc: u32,
    fs_base: u32,
    fpu: crate::x87::X87State,
}
pub const CALLBACK_RETURN: u32 = 0xfffffff0;

/// Immutable import dispatch, preserving the first matching source entry.
/// The page bloom filter can have false positives; the exact map resolves
/// those. It cannot hide an import or redirect a compiled code address.
struct ImportLookup {
    pages:[u64;64],
    // Calls retain immutable descriptors, rather than cloning DLL/function
    // strings on every import. Arc also preserves Send across CPU workers.
    entries:std::collections::BTreeMap<u32,std::sync::Arc<Import>>,
}
impl ImportLookup {
    fn new(imports:Vec<Import>)->Self {
        let mut result=Self{pages:[0;64],entries:Default::default()};
        for import in imports {
            let page=(import.stub>>12)as usize&4095;
            result.pages[page>>6]|=1u64<<(page&63);
            result.entries.entry(import.stub).or_insert_with(||std::sync::Arc::new(import));
        }
        result
    }
    #[inline]
    fn get(&self,pc:u32)->Option<&std::sync::Arc<Import>> {
        let page=(pc>>12)as usize&4095;
        if self.pages[page>>6]&(1u64<<(page&63))==0{return None;}
        self.entries.get(&pc)
    }
}

#[cfg(test)]mod import_lookup_tests {
    use super::*;
    #[test]fn indexed_imports_match_linear_lookup_including_duplicates_and_page_collisions(){
        let mut imports=Vec::new();
        for (n,stub) in [0,0xffffffff,0x20000000,0x21000000,0x4245f0,0x20000000].into_iter().enumerate(){
            imports.push(Import{stub,slot:n as u32,library:format!("library{n}"),name:Some(format!("function{n}")),ordinal:Some(n as u16)});
        }
        let lookup=ImportLookup::new(imports.clone());let mut addresses=vec![1,0xfffffffe,0x430000,0x22000000];
        for i in &imports{addresses.extend([i.stub,i.stub.wrapping_add(1),i.stub.wrapping_sub(1),i.stub^0x01000000]);}
        let mut seed=0x12345678u32;for _ in 0..10000{seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);addresses.push(seed);}
        for pc in addresses {
            let first=imports.iter().find(|i|i.stub==pc);let indexed=lookup.get(pc);
            let fields=|i:&Import|(i.stub,i.slot,i.library.clone(),i.name.clone(),i.ordinal);
            assert_eq!(first.map(fields),indexed.map(|i|fields(i)),"address{pc:08x}");
        }
    }
    #[test]fn repeated_import_calls_share_one_immutable_descriptor_across_threads(){
        let lookup=ImportLookup::new(vec![Import{stub:0x20000000,slot:3,library:"USER32.dll".into(),name:Some("PeekMessageA".into()),ordinal:None}]);
        let first=lookup.get(0x20000000).unwrap().clone();let second=lookup.get(0x20000000).unwrap().clone();assert!(std::sync::Arc::ptr_eq(&first,&second));
        let ptr=first.library.as_ptr()as usize;let result=std::thread::spawn(move||(second.library.as_ptr()as usize,second.name.as_deref()==Some("PeekMessageA"))).join().unwrap();assert_eq!(result,(ptr,true));assert_eq!(std::sync::Arc::strong_count(&first),2);
    }
    #[test]#[ignore="explicit local microbenchmark; not a gameplay performance assertion"]
    fn import_descriptor_timing(){
        let source=Import{stub:0x20000000,slot:3,library:"USER32.dll".into(),name:Some("PeekMessageA".into()),ordinal:None};let shared=std::sync::Arc::new(source.clone());
        for round in 0..6{for mode in 0..2{let start=std::time::Instant::now();for _ in 0..100000{if mode==0{std::hint::black_box(std::hint::black_box(&source).clone());}else{std::hint::black_box(std::hint::black_box(&shared).clone());}}eprintln!("IMPORT_DESCRIPTOR round={round} shared={} ns={}",mode==1,start.elapsed().as_nanos());}}
    }
}

#[cfg(test)]mod bulk_memory_tests {
    use super::*;
    fn scalar(m:&mut Machine,width:u32,repeat:bool,fill:bool)->Result<()> {
        let mut count=if repeat{m.regs[1]}else{1};let step=if m.flags&0x400==0{width}else{0u32.wrapping_sub(width)};
        while count!=0 {m.tick(m.pc)?;
            if fill {let bytes=m.regs[0].to_le_bytes();m.memory.write(m.regs[7],&bytes[..width as usize])?;}
            else {let bytes=m.memory.read(m.regs[6],width as usize)?.to_vec();m.memory.write(m.regs[7],&bytes)?;m.regs[6]=m.regs[6].wrapping_add(step);}
            m.regs[7]=m.regs[7].wrapping_add(step);count-=1;if repeat{m.regs[1]=count;}
        }Ok(())
    }
    fn reset(m:&mut Machine,source:u32,destination:u32,count:u32,reverse:bool,budget:u64,quarantine:bool){
        m.memory=Memory::default();let data:Vec<_>=(0..256).map(|i|(i*11)as u8).collect();
        for(base,permission)in[(0x1000,Permission::ReadWrite),(0x2000,Permission::ReadWrite),(0x3000,Permission::ReadOnly),(0xffffff00,Permission::ReadWrite)]{m.memory.map(base,256,permission,"bulk fixture",&data).unwrap();}
        if quarantine{m.memory.release_range(0x2020,16).unwrap();}
        m.regs=[0xa1b2c3d4,count,0x1234,0x5678,0,0,source,destination];m.pc=0x405000;m.steps=0;m.budget=budget;m.flags=0x2d7|if reverse{0x400}else{0};
    }
    #[test]fn batched_strings_match_scalar_bytes_registers_steps_and_partial_faults(){
        let mut fast=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();let mut old=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
        for fill in [false,true]{for repeat in [false,true]{for width in [1u32,2,4]{for reverse in [false,true]{for budget in [0u64,2,u64::MAX]{for(source,destination,count,quarantine)in[
            (0x1000,0x2000,0,false),(0x1001,0x2001,32,false),(0x1000,0x1080,16,false),
            (0x1000,0x1001,32,false),(0x1001,0x1000,32,false),(0x1000,0x3000,8,false),
            (0x10fc,0x2000,8,false),(0x1000,0x20fc,8,false),(0x1000,0x201c,8,true),
            (0xfffffffc,0x2000,8,false),(0x1000,0xfffffffc,8,false),(0x10fc,0x20fc,16,false),(0x1000,0x2000,u32::MAX,false),
        ]{
            reset(&mut fast,source,destination,count,reverse,budget,quarantine);reset(&mut old,source,destination,count,reverse,budget,quarantine);
            let a=if fill{fast.stos(width,repeat)}else{fast.movs(width,repeat)};let b=scalar(&mut old,width,repeat,fill);
            assert_eq!(a,b,"fill{fill} width{width} reverse{reverse} budget{budget}");
            assert_eq!((fast.regs,fast.flags,fast.steps,fast.pc),(old.regs,old.flags,old.steps,old.pc));
            if quarantine{fast.memory.reactivate_range(0x2020,16).unwrap();old.memory.reactivate_range(0x2020,16).unwrap();}
            for base in [0x1000,0x2000,0x3000,0xffffff00]{for i in 0..256{assert_eq!(fast.memory.read8(base+i),old.memory.read8(base+i));}}
        }}}}}}
    }
}

#[derive(Debug, Serialize)]
pub struct ServiceTrace {
    pub pc: u32,
    pub request: crate::Request,
    pub result: u32,
}

/// Fixed-size live diagnostics: metadata only, never copied resource/audio buffers.
#[derive(Debug, Clone)]
pub struct RecentService {pub pc:u32,pub kind:std::mem::Discriminant<crate::Request>,pub result:u32}
// Pure numeric results only. Guest memory, alias checks, step accounting
// and stores still run on every call. Integer keys preserve signed zero.
struct TransformResult<K, const N: usize> {
    operands: K,
    control: u16,
    incoming: u16,
    outgoing: u16,
    values: [u32; N],
}

// Exact bits only. The index selects a candidate, never authorizes a hit.
// 0040F7B5. Only XYZ is read and written, leaving UV and color live.
#[derive(PartialEq)]
struct QuadInput {
    xyz: [[u32; 3]; 4],
    matrix: [u32; 15],
    origin: [i32; 2],
    scale: i32,
    threshold: u32,
    clamp: u32,
    control: u16,
    status: u16,
}
struct QuadOutput {
    input: QuadInput,
    xyz: [[u32; 3]; 4],
    status: u16,
    steps: u64,
}
type VertexResult = TransformResult<([u32;3],[u32;15],[i32;2],i32,u32,u32),4>;
type DotResult = TransformResult<([[u32;2];4],usize),1>;

type MatrixResult<const N: usize, const T: usize> =
    TransformResult<([u32; 32], [[[u8; 2]; T]; N]), N>;

impl<K: PartialEq, const N: usize> TransformResult<K, N> {
    #[inline]
    fn evaluate(
        slot: &mut Option<Self>,
        fpu: &mut crate::x87::X87State,
        operands: K,
        profiler: &mut crate::profiling::Profiler,
        compute: impl FnOnce(&mut crate::x87::X87State) -> Option<[u32; N]>,
    ) -> Option<[u32; N]> {
        debug_assert!(fpu.is_empty());
        let path = match N { 4 => 9, 1 => 10, 8 => 15, _ => 7 };
        profiler.render_attempt(path);
        let incoming = fpu.status;
        if let Some(entry) = slot {
            if entry.control == fpu.control && entry.incoming == incoming && entry.operands == operands {
                profiler.render_hit(path, N as u32);
                fpu.status = entry.outgoing;
                return Some(entry.values);
            }
        }
        let values = compute(fpu)?;
        *slot = Some(Self { operands, control: fpu.control, incoming, outgoing: fpu.status, values });
        Some(values)
    }
}

pub struct Machine {
    pub enemy_slots_base: u32,
    pub enemy_slot_count: u32,
    pub fpu: crate::x87::X87State,
    pub regs: [u32; 8],
    pub flags: u32,
    pub pc: u32,
    pub fs_base: u32,
    pub steps: u64,
    /// Host-only count of observed source gameplay updates; never a game clock.
    pub logic_updates: u64,
    logic_timestamp: Option<std::time::Instant>,
    fixed_step: fixed_step::FixedStep,
    source_tick: Option<fixed_step::SourceTick>,
    slice_left: u64,
    slice_stop: u32,
    slice_checkpoint: u32,
    qpc_frequency: u64,
    pub visual:crate::presentation::VisualState,
    pub memory: Memory,
    imports: ImportLookup,
    profiler:crate::profiling::Profiler,
    matrix_results: Box<[Option<MatrixResult<16, 4>>]>,
    projected_quads: Box<[Option<QuadOutput>]>,
    offset_quads: Box<[Option<TransformResult<([u32;8],[u32;2]),8>>]>,
    vertex_results: Box<[Option<VertexResult>]>,
    dot_results: Box<[Option<DotResult>]>,
    affine_results: [Option<MatrixResult<9,3>>;2],
    // Host scratch only, shared by the three checked 16-bit row converters.
    texture_row: Option<Box<[u8;8192]>>,
    rotations: rotation::RotationCache,
    pub services: Vec<ServiceTrace>,
    live_diagnostics:bool,
    title_settings: title_settings::State,
    services_seen:usize,
    recent_services:std::collections::VecDeque<RecentService>,
    last_source_file:Option<String>,
    last_source_file_size:Option<u32>,
    pub allocations: Vec<(u32, u32)>,
    heap_next: u32,
    heap_end: u32,
    active_allocations: std::collections::BTreeMap<u32,u32>,
    free_heap: std::collections::BTreeMap<u32,u32>,
    heap_reuses:u64,
    released_allocations: std::collections::BTreeSet<u32>,
    global_allocations: std::collections::BTreeSet<u32>,
    pub budget: u64,
    /// Explicit FOB compatibility exits, separate from CPU/service observations.
    pub fob_context_terminations: u32,
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    pub released_allocations: Vec<u32>,
    pub stop_pc: u32,
    pub registers: [u32; 8],
    pub flags: u32,
    pub steps: u64,
    pub mapped_bytes: usize,
    pub calls: usize,
    pub allocations: Vec<(u32, u32)>,
}

impl Machine {
    pub const DEBUG_ENEMY_SLOTS: u32 = 64;
    pub const AUX_NODE_BYTES: u32 = 468;
    pub const AUX_LIST_HEAD: u32 = 0x0269e6c0;
    const ORIGINAL_AUX_BASE: u32 = 40478400;
    const DEBUG_AUX_BASE: u32 = 0x71101000;

    // Free-list heads and node sizes used by 0044AF50 (mask 0xff).
    pub const SPAWN_POOLS: [(u32, u32); 4] = [
        (40152624, 100), (40068968, 148), (39827208, 128), (40131416, 1208),
    ];
    const EXTRA_POOL_BASE: u32 = 0x71110000;
    const EXTRA_POOL_SIZE: u32 = 0x10000;

    // Called once per list reset, immediately after the original head store.
    pub fn extend_spawn_pool(&mut self, index: usize) -> Result<()> {
        if self.enemy_slot_count != Self::DEBUG_ENEMY_SLOTS {
            return Ok(());
        }
        let (head, stride) = Self::SPAWN_POOLS[index];
        let base = Self::EXTRA_POOL_BASE + index as u32 * Self::EXTRA_POOL_SIZE;
        let mut next = self.memory.read32(head)?;
        for i in 0..(Self::DEBUG_ENEMY_SLOTS - 32) {
            let node = base + i * stride;
            self.memory.write32(node, next)?;
            next = node;
        }
        self.memory.write32(head, next)
    }

    pub fn auxiliary_pool_base(&self) -> u32 {
        if self.enemy_slot_count == Self::DEBUG_ENEMY_SLOTS {
            Self::DEBUG_AUX_BASE
        } else {
            Self::ORIGINAL_AUX_BASE
        }
    }

    pub fn auxiliary_pool_end(&self) -> u32 {
        self.auxiliary_pool_base() + (self.enemy_slot_count + 3) * Self::AUX_NODE_BYTES
    }

    pub fn from_image(
        mut memory: Memory,
        imports: Vec<Import>,
        command: &[u8],
        dirty: bool,
    ) -> Result<Self> {
        if command.len() > 4000 || !command.is_ascii() || command.contains(&0) {
            return Err("This initialization cut supports ASCII command line <=4000 bytes".into());
        }
        memory.map(
            STACK_BASE,
            STACK_SIZE,
            Permission::ReadWrite,
            "guest stack",
            &[],
        )?;
        let mut input = command.to_vec();
        input.push(0);
        memory.map(
            INPUT_BASE,
            0x1000,
            Permission::ReadOnly,
            "command line",
            &input,
        )?;
        memory.map(
            HEAP_BASE,
            HEAP_SIZE,
            Permission::ReadWrite,
            "bounded guest heap",
            &[],
        )?;
        memory.map(TEB_BASE, 0x1000, Permission::ReadWrite, "guest TEB", &[])?;
        memory.write32(TEB_BASE, u32::MAX)?;
        memory.write32(TEB_BASE + 4, STACK_BASE + STACK_SIZE)?;
        memory.write32(TEB_BASE + 8, STACK_BASE)?;
        memory.write32(TEB_BASE + 0x18, TEB_BASE)?;
        crate::com32::map_arena(&mut memory)?;
        let extended_slots = std::env::var_os("RBO_DEV_PORING_DEBUG").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        let (enemy_slots_base, enemy_slot_count) = if extended_slots {
            let base = 0x71100000;
            memory.map(base, 0x1000, Permission::ReadWrite, "development enemy slots", &[])?;
            memory.map(Self::DEBUG_AUX_BASE, 0x8000, Permission::ReadWrite,
                "development auxiliary pool", &[])?;
            memory.map(Self::EXTRA_POOL_BASE, Self::EXTRA_POOL_SIZE * 4,
                Permission::ReadWrite, "development spawn lists", &[])?;
            (base, Self::DEBUG_ENEMY_SLOTS)
        } else {
            (0xab1ad0, 32)
        };
        let mut machine = Self {
            enemy_slots_base,
            enemy_slot_count,
            fpu: crate::x87::X87State::default(),
            regs: [
                0x87654321, 0x10203040, 0x11223344, 0x55667788, INITIAL_SP, 0x12345678, 0xAABBCCDD,
                0xEEFF0011,
            ],
            flags: 0x202,
            pc: 0x46DBD0,
            fs_base: TEB_BASE,
            steps: 0,
            logic_updates: 0,
            logic_timestamp: None,
            fixed_step: Default::default(),
            source_tick: None,
            slice_left: 0,
            slice_stop: 0,
            slice_checkpoint: 0,
            qpc_frequency: 0,
            visual:Default::default(),
            memory,
            imports: ImportLookup::new(imports),
            profiler:Default::default(),
            matrix_results: (0..if std::env::var("RBO_MATRIX_SETS").as_deref() == Ok("0") {
                64
            } else { 512 }).map(|_| None).collect(),
            offset_quads: std::iter::repeat_with(|| None).take(512).collect(),
            projected_quads: std::iter::repeat_with(|| None).take(
                if std::env::var("RBO_ENTITY_QUADS").as_deref() == Ok("0") { 0 } else { 512 }
            ).collect(),
            vertex_results: std::iter::repeat_with(|| None).take(512).collect(),
            dot_results: std::iter::repeat_with(|| None).take(64).collect(),
            affine_results: [None,None],
            texture_row: None,
            rotations: Default::default(),
            services: vec![],
            title_settings: Default::default(),
            live_diagnostics:false,services_seen:0,recent_services:Default::default(),last_source_file:None,last_source_file_size:None,
            allocations: vec![],
            released_allocations: std::collections::BTreeSet::new(),
            global_allocations: std::collections::BTreeSet::new(),
            heap_next: HEAP_BASE,
            heap_end: HEAP_BASE + HEAP_SIZE,
            active_allocations:Default::default(),
            free_heap:Default::default(),
            heap_reuses:0,
            budget: 2000000,
            fob_context_terminations: 0,
        };
        for (i, value) in [0xFFFFFFFE, 1, 0, INPUT_BASE, 1].into_iter().enumerate() {
            machine.memory.write32(INITIAL_SP + i as u32 * 4, value)?;
        }
        if dirty {
            for i in 0..2000 {
                machine.memory.write32(0x26AB1D4 + i * 4, 0xA5A5A5A5)?;
            }
            machine.memory.write32(0x26AB01C, 0xA5A5A5A5)?;
        }
        Ok(machine)
    }
    #[inline]
    pub fn try_store_pair(&mut self, x:u32, a:u32, b:u32, last:u32) -> bool {
        if self.budget.saturating_sub(self.steps) < 2 || (x & 0xfff) > 0xff8 { return false; }
        let Ok(dst) = self.memory.writable_bytes(x,8) else { return false };
        dst[..4].copy_from_slice(&a.to_le_bytes());
        dst[4..].copy_from_slice(&b.to_le_bytes());
        self.steps += 2;
        self.pc = last;
        true
    }
    #[inline]
    pub fn try_fild_pair(&mut self, addresses: [u32;3], dst: [usize;2], first:u32, last:u32) -> Result<bool> {
        if self.budget.saturating_sub(self.steps) < 3 { return Ok(false); }
        let [a,b,c] = addresses;
        let Some([value,x,y]) = self.memory.page_triple(a,b,c) else { return Ok(false) };
        self.tick(first)?;
        self.fpu.fild32(value as i32)?;
        self.regs[dst[0]] = x;
        self.regs[dst[1]] = y;
        self.steps += 2;
        self.pc = last;
        Ok(true)
    }

    #[inline]
    pub fn try_graphics_triple(&mut self, addresses: [u32; 3], dst: [usize; 3], last: u32) -> bool {
        if self.budget.saturating_sub(self.steps) < 3 { return false; }
        let [x, y, z] = addresses;
        let Some(words) = self.memory.page_triple(x, y, z) else { return false };
        for (reg, value) in dst.into_iter().zip(words) {
            self.regs[reg] = value;
        }
        self.steps += 3;
        self.pc = last;
        true
    }

    #[inline]
    pub fn try_graphics_pair(&mut self, x:u32, y:u32, a:usize, b:usize, last:u32) -> bool {
        if self.budget.saturating_sub(self.steps) < 2 { return false; }
        let Some((first,second)) = self.memory.page_pair(x,y) else { return false };
        self.regs[a] = first;
        self.regs[b] = second;
        self.steps += 2;
        self.pc = last;
        true
    }
    #[inline]
    pub fn graphics_tick(&mut self, fits: bool, pc: u32) -> Result<()> {
        if !fits || pc == 0x4123c0 { return self.tick(pc); }
        self.pc = pc;
        self.steps += 1;
        Ok(())
    }
    #[inline]
    pub fn tick(&mut self, pc: u32) -> Result<()> {
        self.pc = pc;
        self.steps += 1;
        // Address-scoped, bounded diagnostic of the existing compiled converter.
        // Values are raw entry arguments, not inferred dimensions or acceptance.
        if pc==0x4123c0 && IMAGE_CONVERSION_SAMPLES.fetch_add(1,std::sync::atomic::Ordering::Relaxed)<64 {
            let args:Vec<_>=(1..=6).map(|index|self.regs[4].checked_add(index*4).and_then(|address|self.memory.read32(address).ok())).collect();
            eprintln!("Image conversion entry: pc={pc:08x} steps={} args={args:08x?}",self.steps);
        }
        if self.steps > self.budget {
            return Err(format!("Instruction budget exhausted at {pc:08x}; steps={} regs={:08x?} flags={:08x}",self.steps,self.regs,self.flags));
        }
        Ok(())
    }
    pub fn visual_event(&mut self,pc:u32)->Result<()>{self.visual.event(pc,&self.regs,&self.memory)}
    pub fn visual_constant(&self,pc:u32,value:u32)->u32{self.visual.constant(pc,value,&self.memory)}
    #[inline]
    pub fn visual_comparison(&self,pc:u32,value:u32)->u32{
        if !self.visual.wide || (value != 0 && value != 640f32.to_bits()) {return value;}
        self.visual.comparison(pc,value,self.memory.read32(0xd7d0c8).ok())
    }
    /// Restore adjacent registers only when the entire run is readable.
    #[inline]
    pub fn try_pop_regs<const N: usize>(&mut self, dst: [usize; N], last: u32) -> bool {
        let sp = self.regs[4];
        if !(2..=8).contains(&N) || self.budget.saturating_sub(self.steps) < N as u64
            || sp < STACK_BASE || sp > STACK_BASE + STACK_SIZE - (4 * N) as u32
            || dst.iter().any(|&i| i == 4 || i >= 8) {
            return false;
        }
        let Some((base, page)) = self.memory.clean_page(sp) else { return false };
        let Some(start) = sp.checked_sub(base) else { return false };
        let start = start as usize;
        let Some(bytes) = page.get(start..start + 4 * N) else { return false };
        for (idx, word) in dst.into_iter().zip(bytes.chunks_exact(4)) {
            self.regs[idx] = u32::from_le_bytes(word.try_into().unwrap());
        }
        self.regs[4] += (4 * N) as u32;
        self.steps += N as u64;
        self.pc = last;
        true
    }

    /// Consecutive register/immediate pushes in graphic argument setup.
    /// No operand reads ESP or memory. Bail before any write on a partial
    /// budget, unusual stack or fault so scalar ticks retain fault order.
    #[inline]
    pub fn try_push_args<const N: usize>(&mut self, values: [u32; N], last_pc: u32) -> bool {
        let sp = self.regs[4];
        if !(2..=8).contains(&N) || sp > STACK_BASE + STACK_SIZE
            || sp < STACK_BASE + (N * 4) as u32
            || self.budget.saturating_sub(self.steps) < N as u64 {
            return false;
        }
        let next = sp - (N * 4) as u32;
        let Ok(dst) = self.memory.writable_bytes(next, N * 4) else { return false };
        for (word, value) in dst.chunks_exact_mut(4).rev().zip(values) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[4] = next;
        self.steps += N as u64;
        self.pc = last_pc;
        true
    }

    /// Validate the entire register save area before changing guest state.
    /// The two incoming arguments are above the original stack pointer.
    #[inline]
    pub fn try_graphics_entry<const PC: u32>(&mut self) -> bool {
        let (locals, count, steps, last) = match PC {
            0x447720 => (776, 4, 7, 0x447737),
            0x446740 => (420, 7, 8, 0x446751),
            0x401850 => (444, 1, 5, 0x40185e),
            _ => return false,
        };
        let sp = self.regs[4];
        let size = count * 4;
        if self.budget.saturating_sub(self.steps) < steps
            || sp < STACK_BASE + locals + size || sp > STACK_BASE + STACK_SIZE {
            return false;
        }
        let next = sp - locals - size;
        let (dst, [arg1, arg2]) = if PC == 0x447720 {
            if sp > STACK_BASE + STACK_SIZE - 12 { return false; }
            let Some(frame) = self.memory.stack_frame::<2>(next, size as usize, sp + 4) else { return false };
            frame
        } else {
            let value = if PC == 0x401850 {
                let Ok(value) = self.memory.read32(0x494024) else { return false };
                value
            } else { 0 };
            let Ok(dst) = self.memory.writable_bytes(next, size as usize) else { return false };
            (dst, [value, 0])
        };
        let saved = [self.regs[3], self.regs[5], self.regs[6], self.regs[7], 500, 0, 0];
        if PC == 0x401850 {
            dst.copy_from_slice(&self.regs[6].to_le_bytes());
            self.regs[0] = arg1;
            self.regs[6] = 0;
            self.sub(arg1, 0, 32);
        } else {
            for (word, value) in dst.chunks_exact_mut(4).rev().zip(saved) {
                word.copy_from_slice(&value.to_le_bytes());
            }
            self.sub(sp, locals, 32);
            if PC == 0x447720 {
                self.regs[5] = arg1;
                self.regs[6] = arg2;
            }
        }
        self.regs[4] = next;
        self.steps += steps;
        self.pc = last;
        true
    }

    // 004483E0: [esp+4] cannot overlap either save slot. Validate all
    // addresses before committing the frame. CMP overwrites SUB/XOR flags.
    #[inline]
    pub fn try_scene_entry(&mut self) -> Option<u32> {
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 7
            || sp < STACK_BASE + 144 || sp > STACK_BASE + STACK_SIZE - 8 {
            return None;
        }
        let (dst, [node]) = self.memory.stack_frame::<1>(sp - 144, 8, sp + 4)?;
        dst[..4].copy_from_slice(&self.regs[6].to_le_bytes());
        dst[4..].copy_from_slice(&self.regs[3].to_le_bytes());
        self.regs[4] = sp - 144;
        self.regs[6] = node;
        self.regs[3] = 0;
        // CMP node,0 clears carry, auxiliary carry and overflow.
        self.flags = (self.flags & !0x8d5) | self.common(node, 32);
        self.steps += 7;
        if node != 0 && self.profiler.detailed && self.profiler.gameplay {
            self.profiler.work.scene_entries += 1;
        }
        self.pc = 0x4483f3;
        Some(if node == 0 { 0x44878e } else { 0x4483f9 })
    }

    #[inline]
    pub fn try_scene_argument(&mut self) -> bool {
        if !self.can_link_block(0x448400) || self.budget.saturating_sub(self.steps) < 6 {
            return false;
        }
        let arg = self.regs[6].wrapping_add(992);
        if !self.try_push_args([self.regs[5], self.regs[7], arg], 0x448407) {
            return false;
        }
        self.regs[5] = 1;
        self.regs[0] = arg;
        self.steps += 3;
        self.slice_left -= 1;
        true
    }

    #[inline]
    pub fn try_transform_call_args(&mut self) -> bool {
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 5
            || sp < STACK_BASE + 8 || sp > STACK_BASE + STACK_SIZE - 16 {
            return false;
        }
        let Some((dst, [b, a])) = self.memory.stack_frame::<2>(sp - 8, 8, sp + 8) else { return false };
        dst[..4].copy_from_slice(&b.to_le_bytes());
        dst[4..].copy_from_slice(&a.to_le_bytes());
        self.regs[4] = sp - 8;
        self.pc = 0x43b0af;
        self.steps += 2;
        self.regs[0] = a;
        self.regs[6] = b;
        self.steps += 2;
        true
    }

    // 00445eda..e8. Keep FLD/FMUL and FSTP on the original x87 path.
    #[inline]
    pub fn try_matrix_args(&mut self) -> bool {
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 6 || sp < STACK_BASE + 12
            || sp > STACK_BASE + STACK_SIZE - 28 { return false; }
        let Some((dst, [ebp, ebx, _, _, _, esi])) =
            self.memory.stack_frame::<6>(sp - 12, 12, sp + 4) else { return false };
        for (word, idx) in dst.chunks_exact_mut(4).zip([6, 5, 3]) {
            word.copy_from_slice(&self.regs[idx].to_le_bytes());
        }
        self.regs[3] = ebx;
        self.regs[5] = ebp;
        self.regs[6] = esi;
        self.regs[4] = sp - 12;
        self.steps += 6;
        self.pc = 0x445ee5;
        true
    }

    // 00447738..54: resolve the signed record index after the saved registers.
    // A lookup overlapping the local zero store must execute in scalar order.
    #[inline]
    pub fn try_draw_record(&mut self) -> Option<u32> {
        if self.budget.saturating_sub(self.steps) < 7 { return None; }
        let zero = self.regs[4].checked_add(16)?;
        let field = self.regs[6].wrapping_add(48);
        let disjoint = |p:u32,len:u32| p.checked_add(len).is_some_and(|end|
            end <= zero || zero.checked_add(4).is_some_and(|z| z <= p));
        if !disjoint(field,2) { return None; }
        let base = self.memory.read32(self.regs[5].wrapping_add(2028)).ok()?.wrapping_add(68);
        let index = self.memory.read16(field).ok()? as i16 as i32 as u32;
        let slot = base.wrapping_add(16).wrapping_add(index.wrapping_mul(4));
        if !disjoint(slot,4) { return None; }
        let record = self.memory.read32(slot).ok()?;
        self.memory.write32(zero,0).ok()?;
        self.regs[1] = base;
        self.regs[0] = record;
        self.sub(record,u32::MAX,32);
        self.pc = 0x447754;
        self.steps += 7;
        Some(if record == u32::MAX { 0x447756 } else { 0x447763 })
    }

    #[inline]
    pub fn try_fob_entry(&mut self) -> bool {
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 4 || sp < STACK_BASE + 268
            || sp > STACK_BASE + STACK_SIZE - 8
            || ![0x428aa6, 0x428aa7, 0x428aae].into_iter().all(|pc| self.can_link_block(pc))
            || self.slice_left < 3 { return false; }
        let Some((out, [context])) = self.memory.stack_frame::<1>(sp - 268, 8, sp + 4)
            else { return false };
        out[..4].copy_from_slice(&self.regs[7].to_le_bytes());
        out[4..].copy_from_slice(&self.regs[6].to_le_bytes());
        self.sub(sp, 260, 32);
        self.regs[4] = sp - 268;
        self.regs[6] = context;
        self.steps += 4;
        self.slice_left -= 3;
        self.pc = 0x428aae;
        true
    }

    #[inline]
    pub fn try_contact_filter(&mut self) -> Option<u32> {
        // 00444929: the two flags live eight bytes apart in a normal
        // entity record. No state may escape a rejected fast path.
        if self.budget.saturating_sub(self.steps) < 6 || !self.can_link_block(0x444933) {
            return None;
        }
        let address = self.regs[6].checked_add(0x768)?;
        let words = self.memory.read(address, 12).ok()?;
        let active = u32::from_le_bytes(words[8..12].try_into().ok()?);
        let (tested, ticks, pc) = if active == 0 {
            (active, 3, 0x444931)
        } else {
            let blocked = u32::from_le_bytes(words[..4].try_into().ok()?);
            self.slice_left -= 1;
            (blocked, 6, 0x44493b)
        };
        // TEST preserves AF in this runtime. Zero has fixed ZF and PF.
        self.regs[0] = tested;
        self.flags = (self.flags & !0x8c5) | if tested == 0 { 0x44 } else { self.common(tested, 32) };
        self.steps += ticks;
        self.pc = pc;
        Some(if active != 0 && tested == 0 { 0x44493d } else { 0x44495d })
    }

    #[inline]
    pub fn try_record_scan_entry(&mut self) -> bool {
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 7 || sp < STACK_BASE + 28
            || sp > STACK_BASE + STACK_SIZE - 8 { return false; }
        let Some((out, [record])) = self.memory.stack_frame::<1>(sp - 28, 12, sp + 4)
            else { return false };
        for (word, value) in out.chunks_exact_mut(4).zip([sp - 8, record, self.regs[7]]) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        self.sub(sp, 16, 32);
        self.regs[4] = sp - 28;
        self.regs[0] = record;
        self.regs[1] = sp - 8;
        self.steps += 7;
        self.pc = 0x4448de;
        true
    }

    // Group only ordinary loads and stores. A failed guard must leave the
    // instruction stream untouched so the scalar path can report precise faults.
    #[inline]
    pub fn try_layer_args(&mut self) -> bool {
        // 00447A56..00447A79. Read the four arguments before changing ESP.
        // The six pushed words are strictly below the input window.
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 12 || sp < STACK_BASE + 24
            || sp > STACK_BASE + STACK_SIZE - 0x120 { return false; }
        let Some((dst, [a,b,c,d])) = self.memory.stack_frame::<4>(sp-24, 24, sp+0x2c)
            else { return false };
        for (slot, val) in dst.chunks_exact_mut(4).zip([d,b,a,c,sp+0xec,sp+0x120]) {
            slot.copy_from_slice(&val.to_le_bytes());
        }
        self.regs[..3].copy_from_slice(&[a,b,d]);
        self.regs[4] = sp-24;
        self.pc = 0x447a79;
        self.steps += 12;
        true
    }

    #[inline]
    pub fn try_record_call_frame(&mut self) -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ENABLED.get_or_init(|| std::env::var("RBO_NATIVE_RECORD_CALL_FRAME").as_deref() != Ok("0")) {
            return false;
        }
        self.profiler.render_attempt(11);
        let sp = self.regs[4];
        let src = self.regs[6].wrapping_add(96);
        if self.budget.saturating_sub(self.steps) < 13 || sp < STACK_BASE + 20
            || sp > STACK_BASE + STACK_SIZE - 136
            || (src < sp + 136 && src.saturating_add(4) > sp - 20) { return false; }
        let Ok(arg) = self.memory.read32(src) else { return false };
        let Ok(frame) = self.memory.writable_bytes(sp - 20, 156) else { return false };
        for (offset, value) in [(148, self.regs[0]), (152, self.regs[1]),
            (16, sp + 32), (12, sp + 24), (8, sp + 84), (4, self.regs[6]),
            (0, arg), (92, self.regs[7]), (44, 1f32.to_bits())] {
            frame[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0] = sp + 24;
        self.regs[1] = sp + 84;
        self.regs[2] = arg;
        self.regs[4] = sp - 20;
        self.steps += 13;
        self.pc = 0x4477b5;
        self.profiler.render_hit(11, 13);
        true
    }

    #[inline]
    pub fn try_scene_child_args(&mut self) -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ENABLED.get_or_init(|| std::env::var("RBO_NATIVE_SCENE_CHILD_ARGS").as_deref() != Ok("0")) {
            return false;
        }
        self.profiler.render_attempt(12);
        let sp = self.regs[4];
        let src = self.regs[6].wrapping_add(160);
        if self.budget.saturating_sub(self.steps) < 7 || sp < STACK_BASE + 16
            || sp > STACK_BASE + STACK_SIZE - 164 { return false; }
        let Some((low,high)) = src.checked_add(4).and_then(|end| self.memory.page_pair(src,end))
            else { return false };
        let Some((dst, [parent])) = self.memory.stack_frame::<1>(sp - 16, 16, sp + 160)
            else { return false };
        for (word, value) in dst.chunks_exact_mut(4).zip([self.regs[0], parent, low, high]) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[1] = parent;
        self.regs[2] = low;
        self.regs[4] = sp - 16;
        self.steps += 7;
        self.pc = 0x448434;
        self.profiler.render_hit(12, 7);
        true
    }

    #[inline]
    pub fn try_actor_coordinates(&mut self) -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ENABLED.get_or_init(|| std::env::var("RBO_NATIVE_ACTOR_COORDINATES").as_deref() != Ok("0")) {
            return false;
        }
        self.profiler.render_attempt(13);
        let sp = self.regs[4];
        let src = self.regs[6].wrapping_add(108);
        if self.budget.saturating_sub(self.steps) < 4 || sp < STACK_BASE
            || sp > STACK_BASE + STACK_SIZE - 52
            || (src < sp + 52 && src.saturating_add(12) > sp + 44) { return false; }
        let Some((x,y)) = src.checked_add(8).and_then(|end| self.memory.page_pair(src,end))
            else { return false };
        let Ok(dst) = self.memory.writable_bytes(sp + 44, 8) else { return false };
        dst[..4].copy_from_slice(&self.regs[1].to_le_bytes());
        dst[4..].copy_from_slice(&self.regs[2].to_le_bytes());
        self.regs[1] = x;
        self.regs[5] = y;
        self.steps += 4;
        self.pc = 0x446798;
        self.profiler.render_hit(13, 4);
        true
    }

    // 00447763 through the last argument store. Combine the two setup spans before CALL. All
    // reads precede stores only for disjoint, fully validated source ranges.
    #[inline]
    pub fn try_draw_record_batch(&mut self) -> bool {
        static ENABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ENABLE.get_or_init(|| ["RBO_RECORD_BATCH","RBO_NATIVE_RECORD_CALL_FRAME"]
            .iter().all(|k| std::env::var(*k).as_deref() != Ok("0"))) { return false; }
        let sp = self.regs[4];
        let src = self.regs[6];
        if self.budget.saturating_sub(self.steps) < 25 || sp < STACK_BASE + 20
            || sp > STACK_BASE + STACK_SIZE - 136 || src > u32::MAX - 100
            || (src < sp + 136 && src + 100 > sp - 20) { return false; }
        let Ok(base) = self.memory.read32(self.regs[1].wrapping_add(4016)) else {return false};
        let Ok(data) = self.memory.read(src,100) else {return false};
        let word = |i:usize| u32::from_le_bytes(data[i..i+4].try_into().unwrap());
        let [x,y,z,w,arg] = [0,4,12,16,96].map(word);
        let index = self.regs[0];
        let record = base.wrapping_add(index.wrapping_mul(92));
        let Ok(frame) = self.memory.writable_bytes(sp-20,156) else {return false};
        for (i,v) in [(52,1f32.to_bits()),(112,x),(116,y),(148,z),(152,w),
            (16,sp+32),(12,sp+24),(8,sp+84),(4,src),(0,arg),(92,record),(44,1f32.to_bits())] {
            frame[i..i+4].copy_from_slice(&v.to_le_bytes());
        }
        self.sub(index.wrapping_mul(24),index,32);
        self.regs[7]=record;
        self.regs[0]=sp+24;
        self.regs[1]=sp+84;
        self.regs[2]=arg;
        self.regs[4]=sp-20;
        self.steps+=25;
        self.pc=0x4477b5;
        self.profiler.render_attempt(11);
        self.profiler.render_hit(11,25);
        true
    }

    // 00447763..0044778e. The first stack write precedes two source
    // loads, so decline aliased inputs before making any guest changes.
    #[inline]
    pub fn try_record_fields(&mut self) -> bool {
        let sp = self.regs[4];
        let src = self.regs[6];
        if self.budget.saturating_sub(self.steps) < 12 || sp < STACK_BASE
            || sp > STACK_BASE + STACK_SIZE - 100 || src > u32::MAX - 20
            || (src < sp + 100 && src + 20 > sp + 32) { return false; }
        let Ok(table) = self.memory.read32(self.regs[1].wrapping_add(4016)) else { return false };
        let Ok(words) = self.memory.read(src, 20) else { return false };
        let word = |i: usize| u32::from_le_bytes(words[i..i+4].try_into().unwrap());
        let (x, y, z, w) = (word(0), word(4), word(12), word(16));
        let Ok(out) = self.memory.writable_bytes(sp + 32, 68) else { return false };
        out[..4].copy_from_slice(&1f32.to_le_bytes());
        out[60..64].copy_from_slice(&x.to_le_bytes());
        out[64..].copy_from_slice(&y.to_le_bytes());
        let index = self.regs[0];
        let offset = self.sub(index.wrapping_mul(24), index, 32);
        self.regs[7] = table.wrapping_add(offset.wrapping_mul(4));
        self.regs[0] = z;
        self.regs[1] = w;
        self.regs[2] = y;
        self.pc = 0x44778b;
        self.steps += 12;
        true
    }

    // 00446773..00446785. Keep FILD and the following FSTP in source order.
    #[inline]
    pub fn try_actor_fields(&mut self) -> Result<bool> {
        let src = self.regs[6];
        let sp = self.regs[4];
        if self.budget.saturating_sub(self.steps) < 5 || src > u32::MAX - 132
            || sp < STACK_BASE || sp > STACK_BASE + STACK_SIZE - 44
            || (src + 128 < sp + 44 && src + 132 > sp + 40) { return Ok(false); }
        let Some(page) = self.memory.clean_page(src + 44) else { return Ok(false) };
        let [Some(v), Some(x), Some(y), Some(z)] =
            [44, 120, 124, 128].map(|offset| Memory::page_word(page, src + offset))
            else { return Ok(false) };
        self.tick(0x446773)?;
        self.fpu.fild32(v as i32)?;
        self.regs[2] = x;
        self.regs[1] = y;
        self.steps += 3;
        self.pc = 0x44677c;
        self.memory.write32(sp + 40, x)?;
        self.regs[2] = z;
        self.steps += 1;
        self.pc = 0x446780;
        Ok(true)
    }

    // Both argument paths stop at the CALL. The dispatcher owns the return
    // address and may suspend before entering 00412C30.
    #[inline]
    pub fn try_draw_argument<const FIRST:bool>(&mut self) -> bool {
        if self.budget.saturating_sub(self.steps) < 4 { return false; }
        let src = if FIRST {
            let Ok(p) = self.memory.read32(self.regs[4].wrapping_add(452)) else { return false };
            p
        } else { self.regs[6] };
        let Ok(arg) = self.memory.read32(src.wrapping_add(if FIRST {80} else {84})) else { return false };
        if self.push32(arg).is_err() { return false; }
        if FIRST {
            self.regs[6]=src;
            self.regs[0]=arg;
            self.pc=0x446763;
        } else {
            self.regs[1]=arg;
            self.regs[7]=self.regs[0];
            self.pc=0x44676e;
        }
        self.steps+=4;
        true
    }

    // Verified POP/POP/POP/[XOR EAX,EAX]/POP/ADD ESP/RET tails.
    // A failed aggregate read falls through to the exact scalar fault point.
    #[inline]
    pub fn try_graphics_return<const LOCALS:u32,const ZERO:bool,const SWAP:bool>(&mut self, last:u32) -> bool {
        let ticks = if ZERO { 7 } else { 6 };
        if self.budget.saturating_sub(self.steps) < ticks { return false; }
        let sp = self.regs[4];
        let Ok(words) = self.memory.read(sp,16) else { return false };
        let at = |i:usize| u32::from_le_bytes(words[i..i+4].try_into().unwrap());
        self.regs[7] = at(0);
        self.regs[if SWAP {5} else {6}] = at(4);
        self.regs[if SWAP {6} else {5}] = at(8);
        self.regs[3] = at(12);
        // ADD replaces all status bits written by XOR, including parity.
        if ZERO { self.regs[0] = 0; }
        self.regs[4] = self.add(sp.wrapping_add(16),LOCALS,32);
        self.steps += ticks;
        self.pc = last;
        true
    }

    #[inline]
    pub fn push32(&mut self, v: u32) -> Result<()> {
        let sp = self.regs[4].wrapping_sub(4);
        self.memory.write32(sp, v)?;
        self.regs[4] = sp;
        Ok(())
    }
    #[inline]
    pub fn pop32(&mut self) -> Result<u32> {
        let v = self.memory.read32(self.regs[4])?;
        self.regs[4] = self.regs[4].wrapping_add(4);
        Ok(v)
    }
    #[inline]
    fn common(&self, r: u32, width: u32) -> u32 {
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let r = r & mask;
        ((r as u8).count_ones() % 2 == 0) as u32 * 4
            + (r == 0) as u32 * 64
            + ((r >> (width - 1)) & 1) * 128
    }
    #[inline]
    pub fn add(&mut self, a: u32, b: u32, width: u32) -> u32 {
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let a = a & mask;
        let b = b & mask;
        let sum = u64::from(a) + u64::from(b);
        let r = sum as u32 & mask;
        self.flags = (self.flags & !0x8D5)
            | self.common(r, width)
            | ((sum > u64::from(mask)) as u32)
            | (((a ^ b ^ r) >> 4) & 1) * 16
            | (((!(a ^ b) & (a ^ r)) >> (width - 1)) & 1) * 2048;
        r
    }
    #[inline]
    pub fn sub(&mut self, a: u32, b: u32, width: u32) -> u32 {
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let a = a & mask;
        let b = b & mask;
        let r = a.wrapping_sub(b) & mask;
        self.flags = (self.flags & !0x8D5)
            | self.common(r, width)
            | ((a < b) as u32)
            | (((a ^ b ^ r) >> 4) & 1) * 16
            | ((((a ^ b) & (a ^ r)) >> (width - 1)) & 1) * 2048;
        r
    }
    #[inline]
    pub fn logic(&mut self, r: u32, width: u32) -> u32 {
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let r = r & mask;
        self.flags = (self.flags & !0x8C5) | self.common(r, width);
        r
    }
    #[inline]
    pub fn inc(&mut self, a: u32, width: u32) -> u32 {
        let carry = self.flags & 1;
        let r = self.add(a, 1, width);
        self.flags = (self.flags & !1) | carry;
        r
    }
    #[inline]
    pub fn dec(&mut self, a: u32, width: u32) -> u32 {
        let carry = self.flags & 1;
        let r = self.sub(a, 1, width);
        self.flags = (self.flags & !1) | carry;
        r
    }
    pub fn sbb(&mut self, a: u32, b: u32, width: u32) -> u32 {
        let borrow = self.flags & 1;
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let a = a & mask;
        let b = b & mask;
        let r = a.wrapping_sub(b).wrapping_sub(borrow) & mask;
        self.flags = (self.flags & !0x8D5)
            | self.common(r, width)
            | ((u64::from(a) < u64::from(b) + u64::from(borrow)) as u32)
            | (((a ^ b ^ r) >> 4) & 1) * 16
            | ((((a ^ b) & (a ^ r)) >> (width - 1)) & 1) * 2048;
        r
    }
    pub fn adc(&mut self, a: u32, b: u32, width: u32) -> u32 {
        let carry = self.flags & 1;
        let mask = if width == 32 {
            u32::MAX
        } else {
            (1 << width) - 1
        };
        let a = a & mask;
        let b = b & mask;
        let sum = u64::from(a) + u64::from(b) + u64::from(carry);
        let r = sum as u32 & mask;
        self.flags = (self.flags & !0x8d5)
            | self.common(r, width)
            | (sum > u64::from(mask)) as u32
            | (((a ^ b ^ r) >> 4) & 1) * 16
            | (((!(a ^ b) & (a ^ r)) >> (width - 1)) & 1) * 2048;
        r
    }
    pub fn mul32(&mut self, operand: u32) {
        let value = u64::from(self.regs[0]) * u64::from(operand);
        self.regs[0] = value as u32;
        self.regs[2] = (value >> 32) as u32;
        let overflow = self.regs[2] != 0;
        self.flags = (self.flags & !0x801) | overflow as u32 | ((overflow as u32) << 11);
    }
    /// One-operand signed IMUL writes the full EDX:EAX product. Only CF/OF
    /// are defined; other flags retain the runtime's deterministic convention.
    pub fn imul_wide32(&mut self, operand: u32) {
        let a = self.regs[0];
        self.regs[0] = self.imul32(a, operand);
        self.regs[2] = ((i64::from(a as i32) * i64::from(operand as i32)) >> 32) as u32;
    }
    pub fn imul32(&mut self, a: u32, b: u32) -> u32 {
        let product = i64::from(a as i32) * i64::from(b as i32);
        let low = product as u32;
        let overflow = product != i64::from(low as i32);
        self.flags = (self.flags & !0x801) | overflow as u32 | ((overflow as u32) << 11);
        low
    }
    pub fn div32(&mut self, operand: u32, signed: bool) -> Result<()> {
        if operand == 0 {
            return Err("Guest divide-by-zero; SEH delivery not implemented".into());
        }
        let dividend = (u64::from(self.regs[2]) << 32) | u64::from(self.regs[0]);
        let (quotient, remainder) = if signed {
            let dividend = dividend as i64;
            let divisor = i64::from(operand as i32);
            let quotient = dividend
                .checked_div(divisor)
                .ok_or("Guest signed division overflow")?;
            let quotient = i32::try_from(quotient).map_err(|_| "Guest IDIV quotient overflow")?;
            (quotient as u32, (dividend % divisor) as i32 as u32)
        } else {
            let divisor = u64::from(operand);
            let quotient =
                u32::try_from(dividend / divisor).map_err(|_| "Guest DIV quotient overflow")?;
            (quotient, (dividend % divisor) as u32)
        };
        self.regs[0] = quotient;
        self.regs[2] = remainder;
        Ok(())
    }
    pub fn rcr32(&mut self, a: u32, count: u32) -> u32 {
        let n = count & 31;
        if n == 0 {
            return a;
        }
        let wide = (u64::from(self.flags & 1) << 32) | u64::from(a);
        let mask = (1u64 << 33) - 1;
        let rotated = ((wide >> n) | (wide << (33 - n))) & mask;
        let result = rotated as u32;
        let of = if n == 1 {
            (((result >> 31) ^ (result >> 30)) & 1) * 2048
        } else {
            self.flags & 2048
        };
        self.flags = (self.flags & !0x801) | ((rotated >> 32) as u32 & 1) | of;
        result
    }
    pub fn sar32(&mut self, a: u32, count: u32) -> u32 {
        let n = count & 31;
        if n == 0 {
            return a;
        }
        let result = ((a as i32) >> n) as u32;
        let of = if n == 1 { 0 } else { self.flags & 2048 };
        self.flags = (self.flags & !0x8c5) | self.common(result, 32) | ((a >> (n - 1)) & 1) | of;
        result
    }
    /// Batch a reviewed empty-slot loop, retaining scalar fallback for active
    /// slots, faults and short budgets. No callbacks/services occur in this
    /// loop. Count, pointer and data are read-only during the skipped entries.
    pub fn scan_empty_i32_slots(&mut self,count_address:u32,pointer_address:u32,index:usize,value:usize,pointer:usize,last_pc:u32,head:u32,exit:u32)->Option<u32>{
        self.scan_frame_slots::<false>(count_address, pointer_address, index, value, pointer, last_pc, head, exit)
    }

    /// Continue the reviewed 0045CAC9 loop. Reuse the lookup even when the
    /// current entry is live. Empty runs still use the original scan.
    pub fn try_frame_slot(&mut self) -> Option<u32> {
        self.scan_frame_slots::<true>(self.regs[6].wrapping_add(8), self.regs[6].wrapping_add(12),
            7, 0, 2, 0x45cb7b, 0x45cac9, 0x45cb81)
    }

    fn scan_frame_slots<const INCLUDE_LIVE_SLOT: bool>(
        &mut self, count_address: u32, pointer_address: u32, index: usize, value: usize,
        pointer: usize, last_pc: u32, head: u32, exit: u32,
    ) -> Option<u32> {
        if index>=8||value>=8||pointer>=8||index==value||index==pointer||value==pointer{return None;}
        let start=self.regs[index];let count=self.memory.read32(count_address).ok()?;
        if start>i32::MAX as u32||count>i32::MAX as u32||start>=count{return None;}
        let base=self.memory.read32(pointer_address).ok()?;
        let address=base.checked_add(start.checked_mul(4)?)?;
        let max=(count-start).min(256);
        let bytes=self.memory.read(address,(max*4)as usize).ok()?;
        if INCLUDE_LIVE_SLOT {
            let slot = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            if slot != u32::MAX {
                let steps = self.steps.checked_add(4)?;
                if steps > self.budget {
                    return None;
                }
                self.regs[value] = slot;
                self.regs[pointer] = base;
                self.sub(slot, u32::MAX, 32);
                self.steps = steps;
                if self.profiler.gameplay { self.profiler.work.live_slots += 1; }
                self.pc = 0x45cad2;
                return Some(0x45cad8);
            }
        }
        // Four empty slots at a time, then the exact first nonempty lane.
        let prefix = bytes.chunks_exact(16).take_while(|v| *v == [255;16]).count()*16;
        let n = (prefix/4 + bytes[prefix..].chunks_exact(4)
            .take_while(|v| *v == [255;4]).count()) as u32;
        if n<4{return None;}
        let steps=self.steps.checked_add(u64::from(n)*8)?;if steps>self.budget{return None;}
        self.steps=steps;self.pc=last_pc;self.regs[pointer]=base;self.regs[value]=count;self.regs[index]=start+n;
        self.sub(start+n,count,32);
        Some(if start+n<count{head}else{exit})
    }
    /// Reviewed 32-byte record loop: skip only records with no pending slots.
    /// Keep the scalar loop for active records, overlap, faults or short budgets.
    /// EAX is the source row limit, ESI the byte offset, EBX must be zero.
    /// All memory checks precede effects, including both original stack writes.
    pub fn scan_empty_records32(&mut self,base_address:u32,index_address:u32,offset_address:u32,last_pc:u32,head:u32,exit:u32)->Option<u32>{
        let base = self.memory.read32(base_address).ok()?;
        self.scan_empty_records_from_base(base, base_address, index_address, offset_address, last_pc, head, exit)
    }

    fn scan_empty_records_from_base(&mut self, base: u32, base_address: u32, index_address: u32,
        offset_address: u32, last_pc: u32, head: u32, exit: u32) -> Option<u32> {
        if self.regs[3]!=0{return None;}
        let limit = self.regs[0];
        if offset_address != index_address.checked_add(4)? { return None; }
        let cursor = self.memory.read(index_address, 8).ok()?;
        let index = u32::from_le_bytes(cursor[..4].try_into().unwrap());
        let offset = self.regs[6];
        if limit > i32::MAX as u32 || index >= limit ||
            u32::from_le_bytes(cursor[4..].try_into().unwrap()) != offset { return None; }
        let max=(limit-index).min(256);let span=max.checked_mul(32)?;
        let start=base.checked_add(offset)?;let end=start.checked_add(span)?;
        let next_offset=offset.checked_add(span)?;
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        if !disjoint(index_address,8,base_address,4)||!disjoint(index_address,8,start,span){return None;}
        // The only write is the checked cursor commit below.
        let bytes=self.memory.read(start,(end-start)as usize).ok()?;
        let n=bytes.chunks_exact(32).take_while(|r|i32::from_le_bytes(r[8..12].try_into().unwrap())<=0).count()as u32;
        if n<4{return None;}
        let steps=self.steps.checked_add(u64::from(n)*13)?;if steps>self.budget{return None;}
        let next_index=index+n;let next_offset=if n==max{next_offset}else{offset+n*32};
        let mut output=[0u8;8];output[..4].copy_from_slice(&next_index.to_le_bytes());output[4..].copy_from_slice(&next_offset.to_le_bytes());
        self.memory.write(index_address,&output).ok()?;
        self.steps=steps;self.pc=last_pc;self.regs[1]=next_index;self.regs[6]=next_offset;self.regs[7]=0;
        self.sub(next_index,limit,32);
        Some(if next_index<limit{head}else{exit})
    }
    /// Extend the reviewed record loop to allocated tables containing only -1.
    /// Positive slot counts still perform all original logical instruction ticks;
    /// only host dispatch and repeated checked reads are combined. Never skip an
    /// active callback. Bound each table and reject stack/input aliasing or faults.
    pub fn scan_idle_records32(&mut self,base_address:u32,limit_address:u32,index_address:u32,offset_address:u32,last_pc:u32,head:u32,exit:u32)->Option<u32>{
        self.scan_frame_records32::<false>(base_address, limit_address, index_address,
            offset_address, last_pc, head, exit)
    }

    /// 0045CAB6 and the first live slot at 0045CAC9. The callback itself
    /// still runs through the original blocks and sees the same guest state.
    pub fn try_frame_record_head(&mut self) -> Option<u32> {
        let stack = self.regs[4];
        self.scan_frame_records32::<true>(
            0x269a584, 0x269a580, stack.wrapping_add(20), stack.wrapping_add(24),
            0x45cb9c, 0x45cab6, 0x45cba2,
        )
    }

    fn scan_frame_records32<const INCLUDE_LIVE_HEAD: bool>(
        &mut self, base_address: u32, limit_address: u32, index_address: u32,
        offset_address: u32, last_pc: u32, head: u32, exit: u32,
    ) -> Option<u32> {
        let first_base = self.memory.read32(base_address).ok()?;
        let first = first_base.checked_add(self.regs[6])?;
        let count_address = first.checked_add(8)?;
        // 0045CAB6: the signed count and slot pointer are adjacent. If the
        // pair straddles mappings keep the original individual reads.
        let header = self.memory.read(count_address, 8).ok();
        let count = match header {
            Some(h) => i32::from_le_bytes(h[..4].try_into().unwrap()),
            None => self.memory.read32(count_address).ok()? as i32,
        };
        if count > 0 {
            if !INCLUDE_LIVE_HEAD && count > 4096 {
                return None;
            }
            let pointer = match header {
                Some(h) => u32::from_le_bytes(h[4..].try_into().unwrap()),
                None => self.memory.read32(first.checked_add(12)?).ok()?,
            };
            let slot = self.memory.read32(pointer).ok()?;
            if slot != u32::MAX {
                if !INCLUDE_LIVE_HEAD || count <= self.regs[3] as i32 {
                    return None;
                }
                let steps = self.steps.checked_add(9)?;
                if steps > self.budget {
                    return None;
                }
                // The final CMP overwrites all arithmetic flags from XOR,
                // ADD and the signed count comparison.
                self.sub(slot, u32::MAX, 32);
                self.regs[0] = slot;
                self.regs[1] = first_base;
                self.regs[2] = pointer;
                self.regs[6] = first;
                self.regs[7] = 0;
                self.steps = steps;
                if self.profiler.gameplay { self.profiler.work.live_slots += 1; }
                self.pc = 0x45cad2;
                return Some(0x45cad8);
            }
            if count > 4096 {
                return None;
            }
        }
        // A positive first count can never start a run of empty rows.
        if count <= 0 {
            if let Some(next)=self.scan_empty_records_from_base(first_base,base_address,index_address,offset_address,last_pc,head,exit){return Some(next);}
        }
        if self.regs[3]!=0{return None;}
        let limit=self.regs[0];let index=self.memory.read32(index_address).ok()?;
        if limit>i32::MAX as u32||index>=limit||self.memory.read32(limit_address).ok()?!=limit{return None;}
        let offset=self.regs[6];
        if self.memory.read32(offset_address).ok()?!=offset||offset_address!=index_address.checked_add(4)?{return None;}
        let max=(limit-index).min(256);let span=max.checked_mul(32)?;let start=first;
        start.checked_add(span)?;offset.checked_add(span)?;
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        if !disjoint(index_address,8,base_address,4)||!disjoint(index_address,8,limit_address,4)||!disjoint(index_address,8,start,span){return None;}
        self.memory.validate_write(index_address,8).ok()?;
        let records=self.memory.read(start,span as usize).ok()?;
        let(mut n,mut ticks,mut last_pointer,mut last_index)=(0u32,0u64,self.regs[2],0u32);
        for row in records.chunks_exact(32){
            let count=i32::from_le_bytes(row[8..12].try_into().unwrap());
            let(extra,pointer,new_index)=if count>0{
                let count=count as u32;if count>4096{break;}
                let pointer=u32::from_le_bytes(row[12..16].try_into().unwrap());let size=count.checked_mul(4)?;
                if pointer.checked_add(size).is_none()||!disjoint(index_address,8,pointer,size){break;}
                let Ok(slots)=self.memory.read(pointer,size as usize)else{break;};
                // Compare a whole contiguous sentinel run with one bounded slice.
                const IDLE: [u8; 4096 * 4] = [0xff; 4096 * 4];
                if slots != &IDLE[..size as usize] {break;}
                (14+u64::from(count)*8,Some(pointer),count)
            }else{(13,None,0)};
            let candidate=ticks.checked_add(extra)?;
            if self.steps.checked_add(candidate).is_none_or(|v|v>self.budget){break;}
            ticks=candidate;n+=1;if let Some(pointer)=pointer{last_pointer=pointer;}last_index=new_index;
        }
        if n<4{return None;}
        let next_index=index+n;let next_offset=offset+n*32;let mut output=[0u8;8];output[..4].copy_from_slice(&next_index.to_le_bytes());output[4..].copy_from_slice(&next_offset.to_le_bytes());
        self.memory.write(index_address,&output).ok()?;
        self.steps+=ticks;self.pc=last_pc;self.regs[0]=limit;self.regs[1]=next_index;self.regs[2]=last_pointer;self.regs[6]=next_offset;self.regs[7]=last_index;self.sub(next_index,limit,32);
        Some(if next_index<limit{head}else{exit})
    }
    /// Reviewed437191..4371AB +416670: poll one keyboard binding without
    /// intermediate dispatcher visits. No cached input: read the live key byte.
    /// Commit only after all reads, stack permissions, aliases and budget pass.
    pub fn try_binding_key(&mut self)->Option<u32>{
        let steps=self.steps.checked_add(13)?;if steps>self.budget{return None;}
        let index=self.regs[3].wrapping_add(self.regs[6]);
        let key_address=self.regs[0].wrapping_add(index.wrapping_mul(4)).wrapping_sub(56);
        let object=self.memory.read32(0xd7c00c).ok()?;
        let key=self.memory.read32(key_address).ok()?;
        let keys=self.memory.read32(object.wrapping_add(32)).ok()?;
        let address=keys.wrapping_add(key);
        let pressed=self.memory.read8(address).ok()? as u32&128;
        let base=self.memory.read32(0xd7bff8).ok()?;
        let stack=self.regs[4].checked_sub(8)?;
        let disjoint=|p:u32,n:u32|u64::from(stack)+8<=u64::from(p)||u64::from(p)+u64::from(n)<=u64::from(stack);
        for(p,n)in[(0xd7c00c,4),(key_address,4),(object.wrapping_add(32),4),(address,1),(0xd7bff8,4)]{if !disjoint(p,n){return None;}}
        self.memory.validate_write(stack,8).ok()?;
        let mut bytes=[0u8;8];bytes[..4].copy_from_slice(&0x4371a4u32.to_le_bytes());bytes[4..].copy_from_slice(&key.to_le_bytes());
        self.memory.write(stack,&bytes).ok()?;
        self.regs[0]=base;self.regs[1]=key;self.regs[2]=index;
        self.logic(pressed,32);self.steps=steps;self.pc=0x4371ab;
        Some(if pressed==0{0x4371c7}else{0x4371ad})
    }
    /// Batch only inactive0/keyboard1 entries; pressed keys and device2 retain
    /// source dispatch. Read live inputs every invocation, never cache presses.
    pub fn try_inactive_bindings(&mut self)->Option<u32>{
        let start=self.regs[6];if start>=14{return None;}
        let sp=self.regs[4];let cursor=sp.checked_add(16)?;let stack=sp.checked_sub(8)?;
        let base=self.regs[0];if self.memory.read32(0xd7bff8).ok()?!=base{return None;}
        let offset=self.memory.read32(cursor).ok()?;
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        let safe=|a:u32,n:u32|disjoint(a,n,cursor,4)&&disjoint(a,n,stack,8);
        if !safe(0xd7bff8,4)||!safe(0xd7c00c,4){return None;}
        self.memory.validate_write(cursor,4).ok()?;
        // Use one checked table read for consecutive tags when possible.
        // If the full span crosses a mapping or aliases the pending writes,
        // retain the per-entry checks so the usable prefix can still run.
        let tag_base = base.checked_add(offset)?;
        let tag_bytes = (14 - start) * 4;
        let tags = safe(tag_base, tag_bytes)
            .then(|| self.memory.read(tag_base, tag_bytes as usize).ok()).flatten();
        // 00437162: resolve keyboard bytes once per scan, never across
        // updates. A fragmented or aliased table keeps scalar validation.
        // Key codes are consecutive just like tags. Resolve them only on the
        // first keyboard tag. Keep a checked single-key path for split spans.
        let mut key_span = None;
        let mut key_states = None;
        let mut key_table = None;
        let(mut count,mut ticks,mut last_value,mut last_key)=(0u32,0u64,0u32,None);
        for i in start..14{
            let tag_offset = (i - start) * 4;
            let tag = if let Some(tags) = tags {
                let offset = tag_offset as usize;
                u32::from_le_bytes(tags[offset..offset + 4].try_into().unwrap())
            } else {
                let address = tag_base.checked_add(tag_offset)?;
                if !safe(address, 4) { return None; }
                self.memory.read32(address).ok()?
            };
            match tag {
                0=>{last_value=0;ticks+=10;},
                1=>{
                    if key_span.is_none() {
                        let address = base.checked_add(self.regs[3].checked_add(start)?.checked_mul(4)?)?.checked_sub(56)?;
                        key_span = Some((address, safe(address, tag_bytes)
                            .then(|| self.memory.read(address, tag_bytes as usize).ok()).flatten()));
                    }
                    let (address, codes) = key_span?;
                    let key = if let Some(codes) = codes {
                        let pos = tag_offset as usize;
                        u32::from_le_bytes(codes[pos..pos + 4].try_into().unwrap())
                    } else {
                        let address = address.checked_add(tag_offset)?;
                        if !safe(address, 4) { return None; }
                        self.memory.read32(address).ok()?
                    };
                    if key > 255 { return None; }
                    let table = if let Some(table) = key_table {
                        table
                    } else {
                        let object = self.memory.read32(0xd7c00c).ok()?.checked_add(32)?;
                        if !safe(object, 4) { return None; }
                        let table = self.memory.read32(object).ok()?;
                        key_table = Some(table);
                        if safe(table, 256) && table.checked_add(255).is_some() {
                            key_states = self.memory.read(table, 256).ok();
                        }
                        table
                    };
                    let state = if let Some(states) = key_states {
                        states[key as usize]
                    } else {
                        let address = table.checked_add(key)?;
                        if !safe(address, 1) { return None; }
                        self.memory.read8(address).ok()?
                    };
                    if state & 128 != 0 { break; }
                    last_key=Some(key);last_value=key;ticks+=25;
                },_=>break,
            }count+=1;
        }
        if count<2{return None;}
        let steps=self.steps.checked_add(ticks)?;if steps>self.budget{return None;}
        let next=offset.checked_add(count*4)?;
        if let Some(key)=last_key{
            self.memory.validate_write(stack,8).ok()?;
            let mut bytes=[0;8];bytes[..4].copy_from_slice(&0x4371a4u32.to_le_bytes());bytes[4..].copy_from_slice(&key.to_le_bytes());
            self.memory.write(stack,&bytes).ok()?;
        }
        self.memory.write32(cursor,next).ok()?;self.regs[1]=last_value;self.regs[2]=next;self.regs[6]=start+count;
        self.sub(start+count,14,32);self.steps=steps;self.pc=0x4371d6;
        Some(if start+count<14{0x437162}else{0x4371d8})
    }
    /// Pure412A79 RGBA packing loop; final pixel executes scalar to preserve
    /// every live register/flag. The four source lookup tables remain authoritative.
    pub fn try_direct_pack_row16(&mut self)->bool{
        let n=self.regs[6];if !(4..=4096).contains(&n){return false;}
        let Some(steps)=self.steps.checked_add(u64::from(n-1)*17)else{return false;};if steps.checked_add(17).is_none_or(|v|v>self.budget){return false;}
        let(src,dst)=(self.regs[0],self.regs[1]);
        let disjoint=|a:u32,x:u32,b:u32,y:u32|u64::from(a)+u64::from(x)<=u64::from(b)||u64::from(b)+u64::from(y)<=u64::from(a);
        if !disjoint(src,n*4,dst,n*2){return false;}
        let tables=[0x809132,0x808f32,0x808d32,0x809332];
        if tables.iter().any(|a|!disjoint(*a,512,dst,n*2)){return false;}
        if self.memory.validate_write(dst,(n*2)as usize).is_err(){return false;}
        let Ok(input)=self.memory.read(src,(n*4)as usize)else{return false;};
        let Ok(table)=self.memory.read(0x808d32,2048) else {return false;};
        let output = &mut self.texture_row.get_or_insert_with(|| Box::new([0;8192]))[..(n as usize-1)*2];
        channel_table::pack_row(output, input, table, None, true);
        if self.memory.write(dst,output).is_err(){return false;}
        self.regs[0]+=4*(n-1);self.regs[1]+=2*(n-1);self.regs[6]=1;self.steps=steps;self.pc=0x412ab8;true
    }
    /// Reviewed412897 row: sourceRGBA32 to the source's own16-bit lookup tables.
    /// Leave the final pixel scalar to preserve registers, flags and stack bytes.
    pub fn try_upload_row16(&mut self)->bool{
        let sp=self.regs[4];let start=self.regs[6];let end=self.regs[3];
        let Some(n)=end.checked_sub(start)else{return false;};if !(4..=4096).contains(&n){return false;}
        if self.steps.checked_add(u64::from(n)*63).is_none_or(|v|v>self.budget){return false;}
        let Some(top)=sp.checked_add(0x8f8)else{return false;};let Some(bottom)=sp.checked_sub(44)else{return false;};
        let read=|off:u32|sp.checked_add(off).and_then(|a|self.memory.read32(a).ok());
        if read(0x8f4)!=Some(2){return false;}
        let(Some(src),Some(width))=(read(0x8d0),read(0x8dc))else{return false;};
        let Some(offset)=self.regs[5].checked_mul(width).and_then(|v|v.checked_add(start)).and_then(|v|v.checked_mul(4))else{return false;};
        let Some(src)=src.checked_add(offset)else{return false;};let dst=self.regs[7];
        let disjoint=|a:u32,n:u32,b:u32,m:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(m)<=u64::from(a);
        if !disjoint(src,n*4,bottom,top-bottom)||!disjoint(dst,n*2,bottom,top-bottom)||!disjoint(src,n*4,dst,n*2){return false;}
        if self.memory.read(bottom,(top-bottom)as usize).is_err()||self.memory.validate_write(bottom,84).is_err()||self.memory.validate_write(dst,(n*2)as usize).is_err(){return false;}
        let Ok(table)=self.memory.read(sp+0xc6,2048)else{return false;};let Ok(input)=self.memory.read(src,(n*4)as usize)else{return false;};
        let output = &mut self.texture_row.get_or_insert_with(|| Box::new([0;8192]))[..(n as usize-1)*2];
        channel_table::pack_row(output, input, table, None, false);
        if self.memory.write(dst,output).is_err(){return false;}
        self.regs[6]+=n-1;self.regs[7]+=2*(n-1);self.steps+=u64::from(n-1)*63;self.pc=0x412927;true
    }
    // Checked source image blit. Keep the final scalar pixel for registers, flags and stack.
    pub fn try_blit_row16(&mut self)->bool{
        let sp=self.regs[4];let start=self.regs[6];let end=self.regs[3];
        let Some(n)=end.checked_sub(start)else{return false;};if !(4..=4096).contains(&n){return false;}
        let Some(top)=sp.checked_add(0x8e8)else{return false;};
        let Some(bottom)=sp.checked_sub(52)else{return false;};
        // 00412531: the complete stack interval is a precondition of the
        // fast path. Read its arguments and channel table from that same
        // checked span. Do not keep references across a guest store.
        let Ok(frame) = self.memory.read(bottom, (top - bottom) as usize) else { return false; };
        let stack = &frame[52..];
        let word = |offset: usize| u32::from_le_bytes(stack[offset..offset + 4].try_into().unwrap());
        let format = word(0x8e4);
        let ticks: u64 = match format {
            0 => 63, 1 => 67, 2 => 63, 3 => 78, _ => return false,
        };
        if self.steps.checked_add(u64::from(n) * ticks.max(67)).is_none_or(|v|v>self.budget) {
            return false;
        }
        // Format 3 additionally pushes EBX, EBP and EDI. Preserve the
        // scalar fallback on inaccessible stack, wrap or output aliasing.
        let bottom = if format == 3 {
            let Some(low) = sp.checked_sub(64) else { return false; };
            low
        } else { bottom };
        let dst = self.regs[7];
        let disjoint = |a:u32,n:u32,b:u32,m:u32| u64::from(a)+u64::from(n)<=u64::from(b)
            || u64::from(b)+u64::from(m)<=u64::from(a);
        if !disjoint(dst,n*2,bottom,top-bottom)
            || self.memory.validate_write(bottom, (sp + 40 - bottom) as usize).is_err()
            || self.memory.validate_write(dst,(n*2)as usize).is_err() { return false; }
        let width = end;
        let Some(offset) = self.regs[5].checked_mul(width).and_then(|v| v.checked_add(start)) else { return false; };
        let src = word(0x8cc);
        let span = |base:u32, size:u32| {
            if !disjoint(base,size,bottom,top-bottom) || !disjoint(base,size,dst,n*2) {
                return None;
            }
            self.memory.read(base,size as usize).ok()
        };
        let table = &stack[0xc2..0xc2 + 2048];
        let output = &mut self.texture_row.get_or_insert_with(|| Box::new([0;8192]))[..(n as usize-1)*2];
        if format == 0 {
            let Some(address) = offset.checked_mul(4).and_then(|i| src.checked_add(i)) else { return false; };
            let Some(input) = span(address, n*4) else { return false; };
            channel_table::pack_row(output, input, table, None, true);
        } else {
            let Some(address) = src.checked_add(offset) else { return false; };
            let Some(input) = span(address, n) else { return false; };
            let Some(colors) = span(word(0x8e0), if format == 2 { 3 } else { 1024 }) else { return false; };
            match format {
                1 => channel_table::pack_row(output, input, table, Some(colors), true),
                2 => channel_table::pack_alpha_row(output, colors, None, input, table),
                _ => {
                    let Some(alpha_base) = word(0x8dc).checked_mul(width)
                        .and_then(|size| address.checked_add(size)) else { return false; };
                    let Some(alpha) = span(alpha_base, n) else { return false; };
                    channel_table::pack_alpha_row(output, colors, Some(input), alpha, table);
                }
            }
        }
        if self.memory.write(dst,output).is_err(){return false;}
        self.regs[6]+=n-1;self.regs[7]+=2*(n-1);self.steps+=u64::from(n-1)*ticks;self.pc=0x4125c0;true
    }
    /// Pure zero-tag scan emitted only for a reviewed input-binding loop.
    /// Inactive entries have no service calls or guest writes except the cursor.
    /// Keep all scalar effects for active tags, aliases, faults and short budgets.
    pub fn scan_zero_u32_tags(&mut self,base:u32,cursor_address:u32,index:usize,value:usize,scratch:usize,limit:u32,last_pc:u32,head:u32,exit:u32)->Option<u32>{
        if index>=8||value>=8||scratch>=8||index==value||index==scratch||value==scratch{return None;}
        let start=self.regs[index];if start>=limit||limit>i32::MAX as u32{return None;}
        let offset=self.memory.read32(cursor_address).ok()?;let count=(limit-start).min(256);let bytes=count.checked_mul(4)?;
        let address=base.checked_add(offset)?;address.checked_add(bytes)?;offset.checked_add(bytes)?;
        if !(u64::from(cursor_address)+4<=u64::from(address)||u64::from(address)+u64::from(bytes)<=u64::from(cursor_address)){return None;}
        self.memory.validate_write(cursor_address,4).ok()?;
        let data=self.memory.read(address,bytes as usize).ok()?;let n=data.chunks_exact(4).take_while(|v|*v==[0;4]).count()as u32;
        if n<2{return None;}
        let steps=self.steps.checked_add(u64::from(n)*10)?;if steps>self.budget{return None;}
        let next=offset+n*4;self.memory.write32(cursor_address,next).ok()?;
        self.steps=steps;self.pc=last_pc;self.regs[value]=0;self.regs[scratch]=next;self.regs[index]=start+n;self.sub(start+n,limit,32);
        Some(if start+n<limit{head}else{exit})
    }
    /// Group: source43721A..437245 keyboard-mask scan, including416670.
    /// Cache only immutable disjoint inputs. Keep the source path on short
    /// budgets, aliases, unsupported indices or faults. All source registers,
    /// flags, steps and the two residual CALL/argument stack words are retained.
    pub fn try_keyboard_mask_scan(&mut self) -> Option<u32> {
        const TABLE: u32 = 0x484f08;
        const END: u32 = 0x484f54;
        const OBJECT: u32 = 0xd7c00c;
        const MASK: u32 = 0xd7c004;
        let cursor = self.regs[6];
        let offset = cursor.checked_sub(TABLE)?;
        if cursor >= END || offset % 4 != 0 || self.regs[7] != offset / 4 { return None; }
        let remaining = ((END - cursor) / 4) as usize;
        let stack = self.regs[4].checked_sub(8)?;
        let disjoint = |a:u32,n:u32,b:u32,k:u32| u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        let object = self.memory.read32(OBJECT).ok()?.checked_add(32)?;
        let keys = self.memory.read32(object).ok()?;
        if !disjoint(stack,8,MASK,4) { return None; }
        for (address, size) in [(cursor,remaining as u32*4),(OBJECT,4),(object,4)] {
            if !disjoint(stack,8,address,size) || !disjoint(MASK,4,address,size) { return None; }
        }
        self.memory.validate_write(stack,8).ok()?;
        // All 19 codes are adjacent. Snapshot neither the keys nor the
        // bindings across polls. Fragmented tables keep individual reads.
        let codes = self.memory.read(cursor, remaining * 4).ok();
        let states = (disjoint(stack,8,keys,256) && disjoint(MASK,4,keys,256))
            .then(|| self.memory.read(keys, 256).ok()).flatten();
        let mut last_key=0; let mut last_pressed=false; let mut pressed_mask=0u32;
        let mut steps=remaining as u64*15;
        for i in 0..remaining {
            let key = match codes {
                Some(data) => u32::from_le_bytes(data[4*i..4*i+4].try_into().unwrap()),
                None => self.memory.read32(cursor+i as u32*4).ok()?,
            };
            if key > 255 { return None; }
            let state = match states {
                Some(data) => data[key as usize],
                None => {
                    let address = keys.checked_add(key)?;
                    if !disjoint(stack,8,address,1) || !disjoint(MASK,4,address,1) { return None; }
                    self.memory.read8(address).ok()?
                }
            };
            let pressed = state & 0x80 != 0;
            if pressed { pressed_mask |= 1u32 << (self.regs[7]+i as u32); steps+=4; }
            last_key=key; last_pressed=pressed;
        }
        let final_steps=self.steps.checked_add(steps)?;
        if final_steps>self.budget { return None; }
        let mask=if pressed_mask!=0 {
            self.memory.validate_write(MASK,4).ok()?;
            Some(self.memory.read32(MASK).ok()? | pressed_mask)
        }else{None};
        // All checks completed before the first visible effect.
        let mut scratch=[0u8;8];scratch[..4].copy_from_slice(&0x437228u32.to_le_bytes());scratch[4..].copy_from_slice(&last_key.to_le_bytes());
        self.memory.write(stack,&scratch).ok()?;
        if let Some(value)=mask { self.memory.write32(MASK,value).ok()?; }
        self.regs[0]=if last_pressed{1<<18}else{0};
        self.regs[1]=if last_pressed{18}else{last_key};self.regs[2]=last_key;
        self.regs[6]=END;self.regs[7]=19;self.sub(END,END,32);
        self.steps=final_steps;self.pc=0x437245;Some(0x437247)
    }
    /// 0045F936..0045F957. Marshal the counter just returned by the host.
    /// Preserve the clock read, actual CALL, comparisons and scheduling.
    pub fn try_counter_args(&mut self) -> bool {
        const CLOCK: u32 = 0x269eaa0;
        let Some(steps) = self.steps.checked_add(14) else { return false; };
        if steps > self.budget { return false; }
        let sp = self.regs[4];
        let Some(stack) = sp.checked_sub(24) else { return false; };
        let Some(arg) = sp.checked_add(8) else { return false; };
        let Ok(timer) = self.memory.read32(arg) else { return false; };
        let Some(fields) = timer.checked_add(8) else { return false; };
        // Source fields are read between pushes and after writing CLOCK.
        let overlaps = |base: u32, len: u32| {
            u64::from(fields) < u64::from(base) + u64::from(len)
                && u64::from(base) < u64::from(fields) + 16
        };
        if overlaps(stack, 24) || overlaps(CLOCK, 8) { return false; }
        let Ok(data) = self.memory.read(fields, 16) else { return false; };
        let word = |i: usize| u32::from_le_bytes(data[i..i+4].try_into().unwrap());
        let words = [word(8), word(12), word(0), word(4), self.regs[0], self.regs[2]];
        let Some((args, clock)) = self.memory.distinct_write_spans((stack, 24), (CLOCK, 8))
            else { return false; };
        for (dst, value) in args.chunks_exact_mut(4).zip(words) {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        clock.copy_from_slice(&args[16..]);
        self.regs[0] = words[0];
        self.regs[1] = words[2];
        self.regs[2] = words[1];
        self.regs[4] = stack;
        self.regs[6] = timer;
        self.steps = steps;
        self.pc = 0x45f957;
        true
    }

    /// 0045F9C0..0045F9CF. Save registers in source order and branch
    /// on the original interval, including the zero-interval path.
    pub fn try_counter_entry(&mut self) -> Option<u32> {
        let steps = self.steps.checked_add(8)?;
        if steps > self.budget { return None; }
        let sp = self.regs[4];
        let stack = sp.checked_sub(12)?;
        let interval = self.memory.read(sp.checked_add(12)?, 8).ok()?;
        let lo = u32::from_le_bytes(interval[..4].try_into().unwrap());
        let hi = u32::from_le_bytes(interval[4..].try_into().unwrap());
        let saves = self.memory.writable_bytes(stack, 12).ok()?;
        for (dst, value) in saves.chunks_exact_mut(4).zip([self.regs[7], self.regs[6], self.regs[3]]) {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[4] = stack;
        self.regs[3] = lo;
        self.regs[7] = hi;
        self.regs[0] = self.logic(lo | hi, 32);
        self.steps = steps;
        self.pc = 0x45f9cf;
        Some(if lo | hi != 0 { 0x45f9da } else { 0x45f9d1 })
    }

    /// 0045F9DA..0045F9F3 compares a counter with an interval-adjusted copy.
    /// Preserve both CMP flag results and the original branch instruction count.
    pub fn try_counter_interval_compare(&mut self) -> Option<u32> {
        let address = self.regs[4].checked_add(16)?;
        let words = self.memory.read(address, 8).ok()?;
        let low = u32::from_le_bytes(words[..4].try_into().unwrap());
        let high = u32::from_le_bytes(words[4..].try_into().unwrap());
        let (sum_low, carry) = low.overflowing_add(self.regs[3]);
        let sum_high = high.wrapping_add(self.regs[7]).wrapping_add(u32::from(carry));

        let (ticks, last_pc, target) = match (high as i32).cmp(&(sum_high as i32)) {
            std::cmp::Ordering::Less => (8, 0x45f9ec, 0x45fa1b),
            std::cmp::Ordering::Greater => (9, 0x45f9ee, 0x45f9f4),
            std::cmp::Ordering::Equal => {
                (11, 0x45f9f2, if low <= sum_low { 0x45fa1b } else { 0x45f9f4 })
            }
        };
        let steps = self.steps.checked_add(ticks)?;
        if steps > self.budget {
            return None;
        }
        if ticks == 11 {
            self.sub(low, sum_low, 32);
        } else {
            self.sub(high, sum_high, 32);
        }
        self.regs[0] = sum_high;
        self.regs[1] = sum_low;
        self.regs[2] = high;
        self.regs[6] = low;
        self.steps = steps;
        self.pc = last_pc;
        Some(target)
    }

    /// 004461F6..00446248: collect visible render records in original
    /// order, preserving the special-record pointer and source accounting.
    pub fn try_collect_render_records(&mut self) -> Option<u32> {
        self.profiler.render_attempt(0);
        const HEAD: u32 = 0x4461f6;
        const EXIT: u32 = 0x44624a;
        let index = self.regs[6];
        let source = self.regs[1];
        let count_address = self.regs[0];
        let output = self.regs[7];
        let special = self.regs[5];
        if index >= 40 || source < 0x38
            || [self.slice_stop, self.slice_checkpoint].into_iter().any(|pc| pc > HEAD && pc < EXIT) { return None; }
        let initial_count = self.memory.read32(count_address).ok()?;
        if initial_count > index { return None; }
        let source_start = source - 0x10;
        let source_length = ((39 - index) * 0x5c + 0x15) as usize;
        let destination = output.checked_add(initial_count * 12)?;
        let max_output = ((40 - index) * 12) as usize;
        let spans = [(source_start, source_length), (destination, max_output), (count_address, 4), (special, 4)];
        for (i, &(address, bytes)) in spans.iter().enumerate() {
            let end = u64::from(address) + bytes as u64;
            if end > u64::from(u32::MAX) || spans[..i].iter().any(|&(other, size)| {
                u64::from(address) < u64::from(other) + size as u64 && u64::from(other) < end
            }) { return None; }
        }
        let data = self.memory.read(source_start, source_length).ok()?;
        let mut collected = [0u8; 40 * 12];
        let mut count = initial_count;
        let mut next_index = index;
        let mut steps = self.steps;
        let mut remaining = self.slice_left;
        let mut last_edx = self.regs[2];
        let mut last_ebx = self.regs[3];
        let mut last_special = None;
        static LAYERS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let group_layers = *LAYERS.get_or_init(|| std::env::var("RBO_LAYER_BATCH").as_deref() != Ok("0"));
        while next_index < 40 {
            let offset = ((next_index - index) * 0x5c) as usize;
            // Consume four consecutive inactive layer slots of a background
            // actor at once. Same 7 ticks/slot and one link between slots.
            if group_layers && next_index <= 36 && self.slice_stop != HEAD && self.slice_checkpoint != HEAD
                && self.budget.saturating_sub(steps) >= 28 {
                let actions = 7 + u64::from(next_index != index);
                if remaining >= actions && (0..4).all(|j| {
                    let at = offset + 12 + j * 0x5c;
                    data[at..at+4] == [0;4]
                }) {
                    last_edx = 0;
                    next_index += 4;
                    steps += 28;
                    remaining -= actions;
                    continue;
                }
            }
            let record = &data[offset..offset + 0x15];
            let flag = u32::from_le_bytes(record[12..16].try_into().ok()?);
            let occupied = u32::from_le_bytes(record[16..20].try_into().ok()?);
            let tag = u32::from_le_bytes(record[..4].try_into().ok()?);
            let (cost, blocks) = if flag == 0 { (7, 1) } else if occupied == 0 { (9, 2) }
                else if tag == 0xffff { (14, 4) } else { (29, 4) };
            let actions = blocks + u64::from(next_index != index);
            let new_steps = steps.checked_add(cost)?;
            if new_steps > self.budget || remaining < actions { break; }
            last_edx = flag;
            if flag != 0 && occupied != 0 {
                let pointer = source.checked_add((next_index - index) * 0x5c)?.checked_sub(0x38)?;
                if tag == 0xffff {
                    last_edx = pointer;
                    last_special = Some(pointer);
                } else {
                    let key = (u32::from(record[20]) << 8) + next_index;
                    let offset = ((count - initial_count) * 12) as usize;
                    collected[offset..offset + 4].copy_from_slice(&next_index.to_le_bytes());
                    collected[offset + 4..offset + 8].copy_from_slice(&pointer.to_le_bytes());
                    collected[offset + 8..offset + 12].copy_from_slice(&key.to_le_bytes());
                    count += 1;
                    last_edx = count;
                    last_ebx = key;
                }
            }
            steps = new_steps;
            remaining -= actions;
            next_index += 1;
            if self.slice_stop == HEAD || self.slice_checkpoint == HEAD { break; }
        }
        if next_index == index { return None; }
        let next_source = source.checked_add((next_index - index) * 0x5c)?;
        let written = ((count - initial_count) * 12) as usize;
        if written != 0 {
            self.memory.validate_write(destination, written).ok()?;
            self.memory.validate_write(count_address, 4).ok()?;
        }
        if last_special.is_some() { self.memory.validate_write(special, 4).ok()?; }
        if written != 0 {
            self.memory.write(destination, &collected[..written]).ok()?;
            self.memory.write32(count_address, count).ok()?;
        }
        if let Some(pointer) = last_special { self.memory.write32(special, pointer).ok()?; }
        self.regs[1] = next_source;
        self.regs[2] = last_edx;
        self.regs[3] = last_ebx;
        self.regs[6] = next_index;
        self.sub(next_index, 40, 32);
        self.steps = steps;
        self.slice_left = remaining;
        self.pc = 0x446248;
        self.profiler.render_hit(0, next_index - index);
        if self.profiler.gameplay {
            self.profiler.work.visible_records += u64::from(count - initial_count);
        }
        Some(if next_index == 40 { EXIT } else { HEAD })
    }

    /// 00446260..004462DF: bounded passes of the original render-record sort.
    /// Keep its signed comparison, immediate swaps (including ties), scratch
    /// record and register/flag state. Stop at pass boundaries within the slice.
    pub fn try_sort_render_records(&mut self) -> Option<u32> {
        self.profiler.render_attempt(1);
        const SCRATCH: u32 = 0x25fb550;
        const HEAD: u32 = 0x446260;
        const EXIT: u32 = 0x4462e5;
        let count = self.regs[1];
        let index = self.regs[6];
        let base = self.regs[7];
        let count_address = self.regs[0];
        let stack_slot = self.regs[4].checked_add(0x20)?;
        if !(2..=40).contains(&count) || index == 0 || index >= count
            || self.memory.read32(count_address).ok()? != count
            || self.memory.read32(stack_slot).ok()? != index
            || [self.slice_stop, self.slice_checkpoint].into_iter().any(|pc| pc > HEAD && pc < EXIT) {
            return None;
        }
        let length = ((count - index + 1) * 12) as usize;
        let spans = [(base, length), (count_address, 4), (stack_slot, 4), (SCRATCH, 12)];
        for (i, &(address, bytes)) in spans.iter().enumerate() {
            let end = u64::from(address) + bytes as u64;
            if end > u64::from(u32::MAX) || spans[..i].iter().any(|&(other, size)| {
                u64::from(address) < u64::from(other) + size as u64 && u64::from(other) < end
            }) { return None; }
        }
        let mut storage = [0u8; 40 * 12];
        let records = &mut storage[..length];
        records.copy_from_slice(self.memory.read(base, length).ok()?);
        let mut steps = self.steps;
        let mut remaining = self.slice_left;
        let mut next_index = index;
        let mut last_swap = None;
        let mut last_ebp = self.regs[5];
        // Only the initialized prefix is replayed. Reuse it across all rows.
        let mut changes = [(0usize, [0u8; 12]); 39];
        while next_index < count {
            let start = ((next_index - index) * 12) as usize;
            let row = &mut records[start..];
            let mut first: [u8; 12] = row[..12].try_into().ok()?;
            let mut first_key = i32::from_le_bytes(first[8..12].try_into().ok()?);
            let mut swaps = 0usize;
            let mut ebp = 0;
            for (j, record) in row[12..].chunks_exact(12).enumerate() {
                let key = i32::from_le_bytes(record[8..12].try_into().ok()?);
                ebp = key as u32;
                if first_key > key {
                    ebp = u32::from_le_bytes(record[4..8].try_into().ok()?);
                    changes[swaps] = ((j + 1) * 12, first);
                    swaps += 1;
                    first.copy_from_slice(record);
                    first_key = key;
                }
            }
            let comparisons = u64::from(count - next_index);
            let new_steps = steps.checked_add(12 + 9 * comparisons + 23 * swaps as u64)?;
            let actions = 2 + 2 * comparisons + swaps as u64 + u64::from(next_index != index);
            if new_steps > self.budget || remaining < actions { break; }
            if swaps != 0 {
                row[..12].copy_from_slice(&first);
                for &(offset, bytes) in &changes[..swaps] {
                    row[offset..offset + 12].copy_from_slice(&bytes);
                }
                last_swap = Some(changes[swaps - 1].1);
            }
            steps = new_steps;
            remaining -= actions;
            last_ebp = ebp;
            next_index += 1;
            // A requested loop-head checkpoint must still be observable.
            if self.slice_stop == HEAD || self.slice_checkpoint == HEAD { break; }
        }
        if next_index == index { return None; }
        self.memory.validate_write(stack_slot, 4).ok()?;
        if let Some(scratch) = last_swap {
            self.memory.validate_write(base, length).ok()?;
            self.memory.validate_write(SCRATCH, 12).ok()?;
            self.memory.write(base, records).ok()?;
            self.memory.write(SCRATCH, &scratch).ok()?;
        }
        self.memory.write32(stack_slot, next_index).ok()?;
        self.regs[1] = count;
        self.regs[2] = next_index - 1;
        self.regs[3] = count - 1;
        self.regs[5] = last_ebp;
        self.regs[6] = next_index;
        self.regs[7] = base + 12 * (next_index - index);
        self.sub(next_index - 1, count - 1, 32);
        self.steps = steps;
        self.slice_left = remaining;
        self.pc = 0x4462df;
        self.profiler.render_hit(1, next_index - index);
        Some(if next_index < count { HEAD } else { EXIT })
    }

    /// 0044908F..004490B6 computes reciprocal depth for source vertices.
    /// Batch an uninterrupted prefix while retaining every observed compare,
    /// rounding result and guest instruction/action boundary.
    pub fn try_render_reciprocal_depth(&mut self) -> Option<u32> {
        if crate::x87::compare_f64_active() { return None; }
        self.profiler.render_attempt(2);
        const HEAD: u32 = 0x44908f;
        const EXIT: u32 = 0x4490b8;
        let address = self.regs[1];
        let count = self.regs[2];
        if count == 0 || count > i32::MAX as u32 || self.slice_left < 2
            || [self.slice_stop, self.slice_checkpoint].into_iter().any(|pc| pc > HEAD && pc < EXIT)
            || self.memory.read32(0x47a274).ok()? != 0x3f800000
            || self.memory.read32(0x47a280).ok()? != 0 {
            return None;
        }
        let max_count = count.min(32).min((self.slice_left.saturating_add(1) / 3).min(32) as u32);
        // The loop observes its own head when the caller requests that boundary.
        let max_count = if self.slice_stop == HEAD || self.slice_checkpoint == HEAD { 1 } else { max_count };
        let base = address.checked_sub(4)?;
        let length = ((max_count - 1) * 32 + 8) as usize;
        let end = u64::from(base) + length as u64;
        if end > u64::from(u32::MAX) || (base < 0x47a284 && end > 0x47a274) { return None; }
        let data = self.memory.read(base, length).ok()?;
        let mut results = [0u32; 32];
        let mut fpu = self.fpu.clone();
        let mut steps = self.steps;
        let mut remaining = self.slice_left;
        let mut compared = 0u16;
        let mut completed = 0u32;
        for i in 0..max_count {
            let offset = (i * 32) as usize;
            let depth = u32::from_le_bytes(data[offset..offset + 4].try_into().ok()?);
            let next_steps = steps.checked_add(if depth & 0x7fff_ffff == 0 { 10 } else { 11 })?;
            let actions = if i == 0 { 2 } else { 3 };
            if next_steps > self.budget || remaining < actions { break; }
            let Some((result, compare, final_status)) = fpu.try_reciprocal_depth32(depth) else { break; };
            results[i as usize] = result;
            compared = compare;
            fpu.status = final_status;
            steps = next_steps;
            remaining -= actions;
            completed += 1;
        }
        if completed == 0 { return None; }
        let output_bytes = ((completed - 1) * 32 + 4) as usize;
        let output = self.memory.writable_bytes(address, output_bytes).ok()?;
        for i in 0..completed as usize {
            let offset = i * 32;
            output[offset..offset + 4].copy_from_slice(&results[i].to_le_bytes());
        }
        self.regs[0] = (self.regs[0] & 0xffff0000) | u32::from(compared);
        self.fpu.status = fpu.status;
        self.regs[1] = self.add(address.wrapping_add((completed - 1) * 32), 32, 32);
        self.regs[2] = self.dec(count - completed + 1, 32);
        self.steps = steps;
        self.slice_left = remaining;
        self.pc = 0x4490b6;
        self.profiler.render_hit(2, completed);
        Some(if self.regs[2] == 0 { EXIT } else { HEAD })
    }

    /// Both reviewed FOB opcode prefixes contain only reads until the final
    /// CMP/Jcc. Preflight the four pointer reads and opcode, then commit the
    /// exact x86 registers, flags and skipped block/instruction counts.
    pub fn try_fob_opcode<const STACK: bool>(&mut self) -> Option<u32> {
        self.profiler.render_attempt(4);
        let (head, branch, limit, inside, outside) = if STACK {
            (0x427b60, 0x427b78, 27, 0x427b7e, 0x427c11)
        } else {
            (0x428ada, 0x428af3, 25, 0x428af9, 0x428dd5)
        };
        let steps = self.steps.checked_add(8)?;
        if steps > self.budget || self.slice_left < 7
            || [self.slice_stop, self.slice_checkpoint].into_iter().any(|pc| pc > head && pc <= branch) {
            return None;
        }
        // FOB contexts may share the globals page. Keep the borrow local to
        // this opcode so script writes and page releases are visible next time.
        let globals = self.memory.clean_page(0xab6b64)?;
        let program_slot = Memory::page_word(globals, 0xab6b64)?;
        let offset_slot = Memory::page_word(globals, 0xab2244)?;
        let local_pair = || Some((
            Memory::page_word(globals, program_slot)?,
            Memory::page_word(globals, offset_slot)?,
        ));
        let (program, offset) = local_pair().or_else(||
            self.memory.read_word_pair(program_slot, offset_slot).ok())?;
        let pc = program.wrapping_add(offset);
        // Program bytes normally live outside the globals page.
        let opcode = u32::from(self.memory.read16(pc).ok()?);
        if STACK {
            self.regs[0] = opcode;
            self.regs[1] = program;
            self.regs[2] = offset;
        } else {
            self.regs[0] = program;
            self.regs[1] = program_slot;
            self.regs[2] = opcode;
            self.regs[7] = offset;
        }
        // CMP replaces every status bit written by the preceding XOR.
        // Cache only decoded CMP flags, never script memory or a guest pointer.
        // Both opcode ranges fit in six bits. Unknown words take the scalar path.
        const fn cmp_flags(limit: u32) -> [u32; 64] {
            let mut table = [0; 64];
            let mut a = 0u32;
            while a < 64 {
                let r = a.wrapping_sub(limit);
                table[a as usize] = (a < limit) as u32
                    | (((r as u8).count_ones() % 2 == 0) as u32 * 4)
                    | ((a ^ limit ^ r) & 16)
                    | ((r == 0) as u32 * 64)
                    | ((r >> 31) * 128);
                a += 1;
            }
            table
        }
        static NORMAL: [u32; 64] = cmp_flags(25);
        static NESTED: [u32; 64] = cmp_flags(27);
        if opcode < 64 {
            let flags = if STACK { &NESTED } else { &NORMAL };
            self.flags = (self.flags & !0x8d5) | flags[opcode as usize];
        } else {
            self.sub(opcode, limit, 32);
        }
        if self.profiler.gameplay { self.profiler.work.opcodes += 1; }
        self.steps = steps;
        self.slice_left -= 7;
        self.pc = branch;
        self.profiler.render_hit(4, 8);
        Some(if opcode > limit { outside } else { inside })
    }

    /// 0043BEAE..0043BEBC. Walk a bounded prefix of the original linked
    /// records. Only the head slot is written by this loop. If it aliases
    /// any link read, or any read fails, use the original scalar path.
    pub fn try_entity_link_walk(&mut self) -> Option<u32> {
        self.profiler.render_attempt(5);
        const HEAD: u32 = 0x43beae;
        const EXIT: u32 = 0x43bebe;
        let boundaries = [self.slice_stop, self.slice_checkpoint];
        if boundaries.into_iter().any(|pc| pc > HEAD && pc < EXIT) { return None; }
        let max = self.slice_left.saturating_add(1).min(64)
            .min(self.budget.saturating_sub(self.steps) / 6);
        let max = if boundaries.contains(&HEAD) { max.min(1) } else { max };
        if max == 0 { return None; }
        let slot = self.regs[1].wrapping_add(4);
        let disjoint = |address: u32| u64::from(address) + 4 <= u64::from(slot)
            || u64::from(slot) + 4 <= u64::from(address);
        let first = self.memory.read32(slot).ok()?.wrapping_add(20);
        if !disjoint(first) { return None; }
        // Keep the cursor and page in locals until the single head-slot commit.
        let mut page = self.memory.clean_page(first);
        let mut current = page.and_then(|view| crate::Memory::page_word(view, first))
            .or_else(|| self.memory.read32(first).ok())?;
        let mut next;
        let mut completed = 0;
        loop {
            let link = current.wrapping_add(20);
            if !disjoint(link) { return None; }
            next = match page.and_then(|view| crate::Memory::page_word(view, link)) {
                Some(word) => word,
                None => {
                    page = self.memory.clean_page(link);
                    page.and_then(|view| Memory::page_word(view, link))
                        .or_else(|| self.memory.read32(link).ok())?
                }
            };
            completed += 1;
            if next == 0 || completed == max { break; }
            current = next;
        }
        self.memory.write32(slot, current).ok()?;
        self.regs[2] = current;
        self.regs[6] = next;
        self.logic(next, 32);
        self.steps += completed * 6;
        self.slice_left -= completed - 1;
        self.pc = 0x43bebc;
        self.profiler.render_hit(5, completed as u32);
        if self.profiler.gameplay { self.profiler.work.nodes += completed; }
        Some(if next == 0 { EXIT } else { HEAD })
    }

    /// 0044690B..00446926. Batch only inside the slice so checkpoints remain
    /// interruptible. The two finite x87 adds share one environment and one
    /// checked XY span. Multiplication by one is exact for eligible inputs.
    #[inline]
    pub fn try_vertex_offset(&mut self) -> Option<u32> {
        if crate::x87::compare_f64_active() { return None; }
        self.profiler.render_attempt(3);
        if self.regs[1] >= 8 {
            if let Some(next) = self.try_vertex_offsets::<16>() {
                self.profiler.render_hit(3, 8);
                return Some(next);
            }
        }
        if let Some(next) = self.try_vertex_offsets::<8>() {
            self.profiler.render_hit(3, 4);
            return Some(next);
        }
        let steps = self.steps.checked_add(9)?;
        if steps > self.budget || !self.fpu.is_empty() { return None; }
        let dst = self.regs[0];
        const OFFSETS: u32 = 0x47a284;
        // The second offset is read after the first store in the source.
        if dst < OFFSETS + 8 && u64::from(dst) + 8 > u64::from(OFFSETS) { return None; }
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let origin = self.memory.read(OFFSETS, 8).ok()?;
        let (x,y) = (word(&origin[4..]), word(&origin[..4]));
        let out = self.memory.writable_bytes(dst,8).ok()?;
        const ONE:u32 = 0x3f800000;
        let [a,b] = self.fpu.try_product_rows32(&[
            [[word(&out[..4]),ONE],[x,ONE]],
            [[word(&out[4..]),ONE],[y,ONE]],
        ])?;
        out[..4].copy_from_slice(&a.to_le_bytes());
        out[4..].copy_from_slice(&b.to_le_bytes());
        let (next,carry) = dst.overflowing_add(32);
        self.regs[0] = next;
        self.flags = (self.flags & !1) | u32::from(carry);
        self.regs[1] = self.dec(self.regs[1],32);
        self.pc = 0x446926;
        self.steps = steps;
        Some(if self.regs[1] == 0 {0x446928} else {0x44690b})
    }

    /// Process consecutive XY pairs with one checked region and x87 setup.
    /// The original loop head remains observable at slice/checkpoint boundaries.
    fn try_vertex_offsets<const ROWS: usize>(&mut self) -> Option<u32> {
        const HEAD: u32 = 0x44690b;
        const EXIT: u32 = 0x446928;
        const OFFSETS: u32 = 0x47a284;
        const ONE: u32 = 0x3f800000;
        let count = (ROWS / 2) as u32;
        let span = (ROWS / 2 - 1) * 32 + 8;
        if self.regs[1] < count || self.regs[1] > i32::MAX as u32 || self.slice_left < u64::from(count - 1)
            || [self.slice_stop, self.slice_checkpoint].into_iter().any(|pc| (HEAD..EXIT).contains(&pc))
            || !self.fpu.is_empty() {
            return None;
        }
        let steps = self.steps.checked_add(u64::from(count) * 9)?;
        if steps > self.budget { return None; }
        let base = self.regs[0];
        let next = base.checked_add(count * 32)?;
        if base < OFFSETS + 8 && base + span as u32 > OFFSETS { return None; }
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let origin = self.memory.read(OFFSETS, 8).ok()?;
        let offsets = [word(&origin[4..]), word(&origin[..4])];
        let data = self.memory.writable_bytes(base, span).ok()?;
        let rows: [[[u32; 2]; 2]; ROWS] = std::array::from_fn(|row| {
            let at = row / 2 * 32 + row % 2 * 4;
            [[word(&data[at..at + 4]), ONE], [offsets[row % 2], ONE]]
        });
        // 0044690B: cache XY only after the original bounds, alias and
        // checkpoint guards. Color, UV, depth and guest stores stay live.
        let results = if ROWS == 8 && self.fpu.control & 0x3f == 0x3f {
            let xy: [u32;8] = std::array::from_fn(|i| rows[i][0][0]);
            let hash = xy[0] ^ xy[1].rotate_left(13) ^ xy[6].rotate_left(7) ^ xy[7].rotate_left(21);
            let index = (hash.wrapping_mul(0x9e3779b1) >> 23) as usize;
            let out = TransformResult::evaluate(&mut self.offset_quads[index],
                &mut self.fpu, (xy, offsets), &mut self.profiler, |fpu| {
                    let pairs: [[[u32;2];2];8] = std::array::from_fn(|i| rows[i]);
                    fpu.try_product_rows32(&pairs)
                })?;
            std::array::from_fn(|i| out[i])
        } else {
            self.fpu.try_product_rows32(&rows)?
        };
        for (row, result) in results.into_iter().enumerate() {
            let at = row / 2 * 32 + row % 2 * 4;
            data[at..at + 4].copy_from_slice(&result.to_le_bytes());
        }
        self.regs[0] = next;
        self.flags &= !1; // The final ADD cannot carry when next was checked.
        self.regs[1] = self.dec(self.regs[1] - (count - 1), 32);
        self.pc = 0x446926;
        self.steps = steps;
        self.slice_left -= u64::from(count - 1);
        Some(if self.regs[1] == 0 { EXIT } else { HEAD })
    }

    /// 0040F7B5..0040F8AC. One object span, one matrix and one set of
    /// projection constants. Commit only whole vertices. Each consumes three
    /// linked blocks, including the conditional depth load and final JNE.
    pub fn try_vertex_group(&mut self) -> Option<u32> {
        if crate::x87::compare_f64_active() { return None; }
        self.profiler.render_attempt(8);
        let max_batch = if self.regs[6] >= 8 { 8 } else { 4 };
        let action_capacity = self.slice_left.saturating_add(1) / 3;
        let instruction_capacity = self.budget.saturating_sub(self.steps) / 78;
        let n = u64::from(self.regs[6]).min(max_batch)
            .min(action_capacity).min(instruction_capacity) as usize;
        if n == 0 || !self.fpu.is_empty() || self.slice_left < (3*n-1) as u64
            || self.steps.checked_add(78*n as u64)? > self.budget
            || [self.slice_stop,self.slice_checkpoint].into_iter().any(|v| (0x40f7b5..0x40f8ad).contains(&v)) {
            return None;
        }
        let (src,dst) = (self.regs[2],self.regs[1]);
        let span = 32*(n-1)+12;
        src.checked_add(32*n as u32)?;
        let end = dst.checked_add(32*n as u32)?;
        let matrix = self.memory.read32(10695488).ok()?;
        for (p,len) in [(src,span),(matrix,60),(10695488,4),(4694656,4),(4694708,4),(8429224,8),(10670164,4)] {
            if u64::from(dst) < u64::from(p)+len as u64 && u64::from(p) < u64::from(dst)+span as u64 { return None; }
        }
        let word = |b:&[u8],i:usize| u32::from_le_bytes(b[4*i..4*i+4].try_into().unwrap());
        let mat = self.memory.read(matrix,60).ok()?;
        let m: [u32;15] = std::array::from_fn(|i| word(mat,i));
        let origins = self.memory.read(8429224,8).ok()?;
        let origin = [word(origins,1) as i32,word(origins,0) as i32];
        let scale = self.memory.read32(10670164).ok()? as i32;
        let threshold = self.memory.read32(4694656).ok()?;
        let clamp = self.memory.read32(4694708).ok()?;
        let input = self.memory.read(src,span).ok()?;
        let mut result = [[0u32;3];8];
        let mut fpu = crate::x87::X87State::default();
        fpu.control = self.fpu.control;
        fpu.status = self.fpu.status;
        let mut steps = 0;
        // Reuse an entire unchanged sprite, never its address alone. The same
        // preflight, writable span, registers and slice accounting apply on a hit.
        let candidate = if n == 4 && !self.projected_quads.is_empty() {
            self.profiler.render_attempt(14);
            let xyz = std::array::from_fn(|i| std::array::from_fn(|j| word(&input[32*i..],j)));
            let key = QuadInput { xyz, matrix:m, origin, scale, threshold, clamp,
                control:fpu.control, status:fpu.status };
            // Equivalent meshes in different guest buffers share a candidate.
            let hash = xyz[3][0].rotate_left(13) ^ m[12].rotate_left(7) ^ m[13]
                ^ xyz[0][0].rotate_left(19) ^ xyz[0][1];
            let index = (hash.wrapping_mul(0x9e3779b1) >> 23) as usize;
            let alternate = index ^ 1;
            let index = if self.projected_quads[index].as_ref().is_some_and(|s| s.input != key)
                && self.projected_quads[alternate].as_ref().is_none_or(|s| s.input == key) {
                alternate
            } else { index };
            if let Some(saved) = self.projected_quads[index].as_ref().filter(|s| s.input == key) {
                result[..4].copy_from_slice(&saved.xyz);
                steps = saved.steps;
                fpu.status = saved.status;
                self.profiler.render_hit(14,4);
            }
            Some((index,key))
        } else { None };
        if steps == 0 {
        for (i,out) in result[..n].iter_mut().enumerate() {
            let b = &input[32*i..];
            let (x,y,z) = (word(b,0),word(b,1),word(b,2));
            let hash = (x ^ y.rotate_left(11) ^ z.rotate_left(22) ^ m[12].rotate_left(5)
                ^ m[13].rotate_left(17) ^ m[0].rotate_left(9) ^ m[5].rotate_left(25))
                .wrapping_mul(0x9e37_79b1);
            let [px,py,d,clip] = TransformResult::evaluate(
                &mut self.vertex_results[(hash >> 23) as usize], &mut fpu,
                ([x,y,z],m,origin,scale,threshold,clamp), &mut self.profiler, |fpu| {
                    // Exact operand order from the digest-checked body, including
                    // the two single-precision stores before perspective division.
                    let rows = [
                        [[m[4],y],[m[8],z],[x,m[0]]],
                        [[m[5],y],[m[1],x],[m[9],z]],
                        [[m[6],y],[m[2],x],[m[10],z]],
                    ];
                    let [u,v,d] = fpu.try_vertex_transform32(&rows,m[14],threshold)?;
                    let clipped = fpu.status & 0x4000 != 0;
                    let depth = if clipped { clamp } else { d };
                    if depth & 0x7f800000 == 0x7f800000 { return None; }
                    fpu.fld32(depth).ok()?;
                    let [px,py] = fpu.try_project_translated32(origin,[u,v],scale,[m[12],m[13]],m[14])?;
                    Some([px,py,d,u32::from(clipped)])
                })?;
            *out = [px,py,d];
            steps += 77 + u64::from(clip);
        }
        if let Some((index,input)) = candidate {
            self.projected_quads[index] = Some(QuadOutput { input, steps,
                xyz: [result[0],result[1],result[2],result[3]], status:fpu.status });
        }
        }
        let output = self.memory.writable_bytes(dst,span).ok()?;
        for (v,words) in output.chunks_mut(32).zip(result) {
            for (slot,value) in v.chunks_exact_mut(4).zip(words) { slot.copy_from_slice(&value.to_le_bytes()); }
        }
        self.fpu.status = fpu.status;
        self.regs[0] = matrix;
        self.regs[1] = end;
        self.regs[2] += n as u32 * 32;
        self.logic(0,8); // TEST clears overflow and carry. DEC defines the other flags.
        self.regs[6] = self.dec(self.regs[6] - (n as u32 - 1),32);
        self.pc = 0x40f8a7;
        self.steps += steps;
        self.slice_left -= (3*n-1) as u64;
        self.profiler.render_hit(8,n as u32);
        self.profiler.dot_hits(2*n as u64);
        Some(if self.regs[6] == 0 { 0x40f8ad } else { 0x40f7b5 })
    }

    /// 0040F825..0040F8A5: both phases use the same matrix pointer,
    /// origins, scale and coordinate pair. Disallow all output aliases before
    /// retaining the rounded intermediate locally instead of storing it.
    #[inline]
    pub fn try_project_translated32(&mut self, y_origin: u32, scale: u32, reload: u32) -> bool {
        if crate::x87::compare_f64_active() { return false; }
        let Some(steps) = self.steps.checked_add(40) else { return false; };
        if steps > self.budget { return false; }
        let dst = self.regs[1];
        let Ok(matrix) = self.memory.read32(reload) else { return false; };
        let Some(translation) = matrix.checked_add(48) else { return false; };
        for (addr, len) in [(y_origin, 8u64), (scale, 4), (reload, 4), (translation, 12)] {
            if u64::from(dst) < u64::from(addr) + len && u64::from(addr) < u64::from(dst) + 8 {
                return false;
            }
        }
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let Ok(o) = self.memory.read(y_origin, 8) else { return false; };
        let origins = [word(&o[4..]) as i32, word(&o[..4]) as i32];
        let Ok(scale) = self.memory.read32(scale) else { return false; };
        let Ok(t) = self.memory.read(translation, 12) else { return false; };
        let shift = [word(&t[..4]), word(&t[4..8])];
        let divisor = word(&t[8..]);
        let Ok(out) = self.memory.writable_bytes(dst, 8) else { return false; };
        let coords = [word(&out[..4]), word(&out[4..])];
        let Some([x, y]) = self.fpu.try_project_translated32(origins, coords, scale as i32, shift, divisor)
            else { return false; };
        out[..4].copy_from_slice(&x.to_le_bytes());
        out[4..].copy_from_slice(&y.to_le_bytes());
        let (next, carry) = dst.overflowing_add(32);
        self.regs[0] = matrix;
        self.regs[1] = next;
        self.regs[2] = self.regs[2].wrapping_add(32);
        self.flags = (self.flags & !1) | u32::from(carry);
        self.regs[6] = self.dec(self.regs[6], 32);
        self.steps = steps;
        self.pc = 0x40f8a5;
        true
    }

    /// Reviewed 0040F825..0040F863. Preflight both axes before committing
    /// either one. The scalar path handles aliasing and partial budgets.
    #[inline]
    pub fn try_project_xy32(&mut self, y_origin: u32, scale: u32, reload: u32) -> Result<bool> {
        if crate::x87::compare_f64_active() { return Ok(false); }
        self.try_project_vertex_xy32::<false>(self.regs[1], y_origin, scale, reload)
    }

    /// Reviewed 0040F74D..0040F788 projects the source vertex in EDX and
    /// pops its depth before the original loop branch.
    #[inline]
    pub fn try_project_source_xy32(&mut self, y_origin: u32, scale: u32) -> Result<bool> {
        if crate::x87::compare_f64_active() { return Ok(false); }
        self.try_project_vertex_xy32::<true>(self.regs[2], y_origin, scale, 0)
    }

    #[inline]
    fn try_project_vertex_xy32<const SOURCE_VERTEX: bool>(
        &mut self, dst: u32, y_origin: u32, scale: u32, reload: u32,
    ) -> Result<bool> {
        let overlaps = |p: u32, n: u64| {
            u64::from(dst) < u64::from(p) + n && u64::from(p) < u64::from(dst) + 8
        };
        if self.steps.checked_add(20).is_none_or(|s| s > self.budget)
            || overlaps(y_origin, 8) || overlaps(scale, 4)
            || (!SOURCE_VERTEX && overlaps(reload, 4))
        {
            return Ok(false);
        }
        let Ok(origins) = self.memory.read(y_origin, 8) else { return Ok(false) };
        let oy = i32::from_le_bytes(origins[..4].try_into().unwrap());
        let ox = i32::from_le_bytes(origins[4..].try_into().unwrap());
        let Ok(scale) = self.memory.read32(scale) else { return Ok(false) };
        let matrix = if SOURCE_VERTEX {
            self.regs[0]
        } else {
            let Ok(matrix) = self.memory.read32(reload) else { return Ok(false) };
            matrix
        };
        let Ok(out) = self.memory.writable_bytes(dst, 8) else { return Ok(false) };
        let x = u32::from_le_bytes(out[..4].try_into().unwrap());
        let y = u32::from_le_bytes(out[4..].try_into().unwrap());
        let Some([x, y]) = self.fpu.try_project_xy32::<SOURCE_VERTEX>([ox, oy], [x, y], scale as i32) else {
            return Ok(false);
        };
        out[..4].copy_from_slice(&x.to_le_bytes());
        out[4..].copy_from_slice(&y.to_le_bytes());
        let (next_dst, carry) = dst.overflowing_add(32);
        if SOURCE_VERTEX {
            self.regs[1] = self.regs[1].wrapping_add(32);
            self.regs[2] = next_dst;
            self.pc = 0x40f787;
        } else {
            self.regs[0] = matrix;
            self.regs[2] = self.regs[2].wrapping_add(32);
            self.regs[1] = next_dst;
            self.pc = 0x40f862;
        }
        // DEC overwrites every arithmetic flag from the final ADD except CF.
        self.flags = (self.flags & !1) | u32::from(carry);
        self.regs[6] = self.dec(self.regs[6], 32);
        self.steps += 20;
        Ok(true)
    }

    /// Reviewed perspective prefixes; all preconditions precede effects so
    /// unsupported operands, memory and short budgets retain scalar behavior.
    pub fn try_project_axis32(&mut self,pcs:&[u32],origin:u32,coordinate:u32,scale:u32,reload:Option<u32>,horizontal:bool)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        if pcs.len() != (if horizontal { 11 } else { 9 })
            || self.steps.checked_add(pcs.len() as u64).is_none_or(|s| s > self.budget)
        { return Ok(false); }
        let Ok(origin) = self.memory.read32(origin) else { return Ok(false); };
        let Ok(scale) = self.memory.read32(scale) else { return Ok(false); };
        if reload.is_some_and(|a| self.memory.read32(a).is_err()) { return Ok(false); }
        // 0040F825/45: one checked read-modify-write per coordinate. Reload
        // after the store since the source pointer may overlap this word.
        let Ok(dst) = self.memory.writable_bytes(coordinate, 4) else { return Ok(false); };
        let value = u32::from_le_bytes(dst[..].try_into().unwrap());
        let Some(result) = self.fpu.try_project_axis32(origin as i32, value, scale as i32)
            else { return Ok(false); };
        dst.copy_from_slice(&result.to_le_bytes());
        if horizontal{self.regs[2]=self.add(self.regs[2],32,32);self.regs[1]=self.add(self.regs[1],32,32);self.regs[6]=self.dec(self.regs[6],32);}else if let Some(address)=reload{self.regs[0]=self.memory.read32(address)?;}
        self.steps+=pcs.len()as u64;self.pc=*pcs.last().unwrap();Ok(true)
    }
    /// Reviewed 0040F866..0040F8A6, after the original depth pop.
    #[inline]
    pub fn try_project_offsets32(&mut self, origin: u32, scale: u32, reload: u32) -> Result<bool> {
        if crate::x87::compare_f64_active() { return Ok(false); }
        let destination = self.regs[1].wrapping_sub(32);
        let Some(translation) = self.regs[0].checked_add(48) else { return Ok(false) };
        let Some(steps) = self.steps.checked_add(19) else { return Ok(false) };
        let overlaps_destination = |address: u32, length: u64| {
            u64::from(destination) < u64::from(address) + length
                && u64::from(address) < u64::from(destination) + 8
        };
        if steps > self.budget
            || [(origin, 4), (scale, 4), (reload, 4), (translation, 12)]
                .into_iter().any(|(address, length)| overlaps_destination(address, length))
            || self.memory.read32(reload).ok() != Some(self.regs[0])
        {
            return Ok(false);
        }
        let Ok(origin) = self.memory.read32(origin) else { return Ok(false) };
        let Ok(scale) = self.memory.read32(scale) else { return Ok(false) };
        let Ok(matrix) = self.memory.read(translation, 12) else { return Ok(false) };
        let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap());
        let translations = [word(&matrix[..4]), word(&matrix[4..8])];
        let divisor = word(&matrix[8..]);
        let Ok(output) = self.memory.writable_bytes(destination, 8) else { return Ok(false) };
        let coordinates = [word(&output[..4]), word(&output[4..])];
        let Some([x, y]) = self.fpu.try_project_offsets32(origin as i32, translations, divisor, scale as i32, coordinates)
        else { return Ok(false) };
        output[..4].copy_from_slice(&x.to_le_bytes());
        output[4..].copy_from_slice(&y.to_le_bytes());
        self.steps = steps;
        self.pc = 0x40f8a5;
        Ok(true)
    }

    /// Checked source translation/projection contribution. Reads precede the
    /// store, and an optional pointer reload follows it, preserving aliases.
    pub fn try_project_offset32(&mut self,pcs:&[u32],origin:u32,translation:u32,divisor:u32,scale:u32,coordinate:u32,reload:Option<u32>)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        if !matches!(pcs.len(),9|10)||self.steps.checked_add(pcs.len()as u64).is_none_or(|n|n>self.budget)||!self.fpu.is_empty()||self.memory.validate_write(coordinate,4).is_err(){return Ok(false);}
        let mut values=[0u32;5];
        for(i,address)in[origin,translation,divisor,scale,coordinate].into_iter().enumerate(){let Ok(value)=self.memory.read32(address)else{return Ok(false);};values[i]=value;}
        if reload.is_some_and(|address|self.memory.read32(address).is_err()){return Ok(false);}
        let Some(result)=self.fpu.try_project_offset32(values[0]as i32,values[1],values[2],values[3]as i32,values[4])else{return Ok(false);};
        self.memory.write32(coordinate,result)?;
        if let Some(address)=reload{self.regs[0]=self.memory.read32(address)?;}
        self.steps+=pcs.len()as u64;self.pc=*pcs.last().unwrap();Ok(true)
    }
    /// Diagnostic counters for bounded probes; these do not control game flow.
    // Separate initialization samples from the rolling ten-second profile.
    pub fn profile_load_boundary(&mut self, begin: bool, scene: u32) {
        let (hashes, bytes, reused, elapsed) = self.memory.profile_texture_hashes(begin);
        let (copies, copied, copy_time) = self.memory.take_snapshot_stats();
        self.profiler.load_boundary(begin, scene);
        if !begin {
            rbo_diagnostics::line(format_args!(
                "RBO_PROFILE init_texture_snapshot scene_id={} copies={} bytes={} copy_ms={:.3}",
                scene, copies, copied, copy_time.as_secs_f64() * 1000.0));
            rbo_diagnostics::line(format_args!(
                "RBO_PROFILE init_sha256 scene_id={} hashes={} bytes={} prefix_bytes_reused={} hash_ms={:.3}",
                scene, hashes, bytes, reused, elapsed.as_secs_f64() * 1000.0));
        }
    }
    pub fn set_profile_owners(&mut self, owners: &'static [(u32,u32)]) {
        self.profiler.set_owners(owners);
    }

    pub fn profile_gameplay(&mut self, enabled: bool) {
        self.profiler.gameplay = enabled;
        if !enabled { self.profiler.logic_start = None; }
    }

    pub fn finish_profile_slice(&mut self) -> &mut crate::FrameWork {
        // Host services may re-enter this machine. Exclude nested work from
        // guest samples while keeping the whole update's wall clock open.
        self.profiler.gameplay = false;
        &mut self.profiler.work
    }

    pub fn profile_graphics_entries(&mut self, enabled:bool) {
        self.profiler.detailed = enabled;
    }
    #[inline(always)]
    pub fn profile_draw_child(&mut self, target: u32, run: impl FnOnce(&mut Self) -> Result<Flow>) -> Result<Flow> {
        if !self.profiler.detailed || !self.profiler.gameplay {
            return run(self);
        }
        // Sample independently of the game's RNG and the block sampler.
        let seed = self.profiler.draw_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.profiler.draw_seed = seed;
        if seed >> 29 != 0 { return run(self); }
        self.time_draw_child(target, run)
    }

    #[cold]
    #[inline(never)]
    fn time_draw_child(&mut self, target: u32, run: impl FnOnce(&mut Self) -> Result<Flow>) -> Result<Flow> {
        let start = std::time::Instant::now();
        let flow = run(self);
        self.profiler.work.dispatch_children.push((target, start.elapsed().as_nanos() as u64));
        flow
    }

    pub fn take_graphics_times(&mut self) -> [u64;21] {
        std::mem::take(&mut self.profiler.graphics_ns)
    }
    pub fn dot_statistics(&self)->[u64;2]{self.profiler.dot_counts()}
    /// Group: reviewed CRT numeric conversion. Preserve the existing checked
    /// FISTP64 arithmetic, both control words, all16stack bytes and final flags.
    /// Partial budgets/faults retain the complete source implementation.
    #[inline]
    pub fn try_truncate_i64_frame(&mut self,pcs:&[u32;16])->Result<bool>{
        Ok(self.truncate_frame::<false>(pcs[15], None).is_some())
    }

    /// 0047010C: read the return address in the same checked stack span
    /// as the four temporary words. A split frame uses the old RET path.
    #[inline]
    pub fn try_truncate_return(&mut self) -> Option<u32> {
        self.truncate_frame::<true>(0x470132, None)
    }

    /// Fuse an already counted direct CALL with the reviewed CRT conversion
    /// and RET. Commit the pushed return address along with the local frame.
    #[inline]
    pub fn try_truncate_call(&mut self, return_to: u32) -> bool {
        self.profiler.render_attempt(6);
        if self.slice_left == 0 || [self.slice_stop,self.slice_checkpoint].into_iter()
            .any(|pc| (0x47010c..0x470133).contains(&pc)) { return false; }
        if self.truncate_frame::<true>(0x470132, Some(return_to)).is_none() { return false; }
        self.slice_left -= 1;
        self.profiler.render_hit(6, 16);
        true
    }

    #[inline]
    fn truncate_frame<const RETURN: bool>(&mut self, last: u32, call_return: Option<u32>) -> Option<u32> {
        if self.steps.checked_add(16).is_none_or(|n| n > self.budget) { return None; }
        let sp = self.regs[4].checked_sub(if call_return.is_some() {4} else {0})?;
        let frame = sp.checked_sub(16)?;
        let Ok(bytes) = self.memory.writable_bytes(frame, if RETURN { 20 } else { 16 }) else { return None; };
        let control = self.fpu.control;
        let Some(value) = self.fpu.try_truncate_pop() else { return None; };
        bytes[..8].copy_from_slice(&value.to_le_bytes());
        // Write both control words and saved EBP in one contiguous store.
        let saved = u64::from(control | 0x0c00) | (u64::from(control) << 16)
            | (u64::from(self.regs[5]) << 32);
        bytes[8..16].copy_from_slice(&saved.to_le_bytes());
        let next = if let Some(return_to) = call_return {
            bytes[16..20].copy_from_slice(&return_to.to_le_bytes());
            return_to
        } else if RETURN {
            u32::from_le_bytes(bytes[16..20].try_into().unwrap())
        } else { 0 };
        // The following TEST replaces every ADD flag except AF in the guest
        // model. The ADD's low nibble adds 4 and carries at 12 or above.
        // TEST always has bits 2 and 3 set, so ZF is clear. For the
        // usual 037f control word the result is 0f (even parity).
        let test = (control >> 8) as u8 | 12;
        let common = if test == 15 { 4 } else { self.common(u32::from(test), 8) };
        self.flags = (self.flags & !0x8d5) | common | (u32::from(sp & 15 < 4) << 4);
        self.regs[0]=value as u32;self.regs[2]=(value>>32)as u32;self.steps+=16;self.pc=last;
        if RETURN { self.regs[4] = sp.wrapping_add(4); }
        Some(next)
    }
    /// Group: source vertex transform/depth clipping. Cache only disjoint
    /// inputs; retain original ordered X/Y sums and extended depth comparison.
    /// Every rejected guard leaves virtual state unchanged for scalar fallback.
    #[inline(always)]
    pub fn try_vertex_depth32(&mut self,pcs:&[u32;35],plan:&impl crate::x87::MatrixPlan<3,3>,matrix_pointer:u32,threshold:u32)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        if !self.fpu.is_empty()||self.steps.checked_add(35).is_none_or(|n|n>self.budget){return Ok(false);}
        let(source,destination)=(self.regs[2],self.regs[1]);
        let Ok(matrix)=self.memory.read32(matrix_pointer)else{return Ok(false);};
        let disjoint=|a:u32,an:u32,b:u32,bn:u32|u64::from(a)+u64::from(an)<=u64::from(b)||u64::from(b)+u64::from(bn)<=u64::from(a);
        if !disjoint(destination,12,source,12)||!disjoint(destination,12,matrix,60)||!disjoint(destination,12,matrix_pointer,4)||!disjoint(destination,12,threshold,4){return Ok(false);}
        // 0040F7B5: decode only the operands selected by the vertex plan.
        // The generated constant indices fold into fixed byte offsets.
        let Ok(source_bytes) = self.memory.read(source, 12) else { return Ok(false) };
        let Ok(matrix_bytes) = self.memory.read(matrix, 60) else { return Ok(false) };
        let source_words = source_bytes.as_chunks::<4>().0;
        let matrix_words = matrix_bytes.as_chunks::<4>().0;
        let translation = u32::from_le_bytes(matrix_words[14]);
        let Ok(threshold)=self.memory.read32(threshold)else{return Ok(false);};
        let mut rows = [[[0u32; 2]; 3]; 3];
        for (row, expression) in rows.iter_mut().zip(plan.indices()) {
            for (values, pair) in row.iter_mut().zip(expression) {
                for (value, &index) in values.iter_mut().zip(pair) {
                    *value = u32::from_le_bytes(match index {
                        0..=2 => source_words[index as usize],
                        16..=30 => matrix_words[(index - 16) as usize],
                        _ => return Ok(false),
                    });
                }
            }
        }
        let Ok(destination_bytes) = self.memory.writable_bytes(destination, 12) else {
            return Ok(false);
        };
        let Some(values) = self.fpu.try_vertex_transform32(&rows, translation, threshold) else {
            return Ok(false);
        };
        for (word, value) in destination_bytes.chunks_exact_mut(4).zip(values) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=(matrix&0xffff0000)|u32::from(self.fpu.status);
        self.logic((self.regs[0]>>8)&64,8);self.steps+=35;self.pc=pcs[34];
        self.profiler.dot_hits(2);Ok(true)
    }
    // 00410590 / 00410430: both read two padded 3x3 matrices. Keep the
    // complete 44-byte access checks but never decode guest padding. Flatten
    // the fixed plan so constant plans can fold and dynamic plans use one
    // reduction instead of a branch per operand.
    #[inline(always)]
    fn affine_inputs(&self, left: u32, right: u32, plan: &[[[u8; 2]; 3]; 9]) -> Option<[u32; 32]> {
        let valid = plan.as_flattened().as_flattened().iter().fold(true, |ok, &i| {
            ok & (i < 32) & ((i & 15) < 11) & ((i & 3) != 3)
        });
        if !valid { return None; }
        let mut input = [0u32; 32];
        for (base, offset) in [(left, 0), (right, 16)] {
            if offset == 16 && left == right {
                input.copy_within(..16, 16);
                break;
            }
            let data = self.memory.read(base, 44).ok()?;
            let words = data.as_chunks::<4>().0;
            for row in [0, 4, 8] {
                let values: [[u8; 4]; 3] = words[row..row + 3].try_into().unwrap();
                input[offset + row..offset + row + 3]
                    .copy_from_slice(&values.map(u32::from_le_bytes));
            }
        }
        Some(input)
    }

    /// Group: affine matrix expressions. The reviewed source writes a3x3
    /// portion of matrices with four-word row strides. Preserve padding and
    /// source product order; only batch disjoint, fully accessible spans.
    #[inline(always)]
    pub fn try_affine3x3_products32(&mut self,pcs:&[u32;85],plan:&impl crate::x87::MatrixPlan<9,3>)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        Ok(self.affine3x3_batch::<false>(pcs,plan)?.is_some())
    }

    #[inline(always)]
    pub fn try_affine3x3_return(&mut self,pcs:&[u32;85],plan:&impl crate::x87::MatrixPlan<9,3>)->Result<Option<u32>>{
        if crate::x87::compare_f64_active() { return Ok(None); }
        self.affine3x3_batch::<true>(pcs,plan)
    }

    #[inline(always)]
    fn affine3x3_batch<const RET: bool>(&mut self,pcs:&[u32;85],plan:&impl crate::x87::MatrixPlan<9,3>)->Result<Option<u32>>{
        if !self.fpu.is_empty()||self.steps.checked_add(85).is_none_or(|n|n>self.budget){return Ok(None);}
        // Fold the RET read into the argument lookup only on disjoint frames.
        let sp = self.regs[4];
        let Some(base) = sp.checked_add(if RET { 0 } else { 4 }) else { return Ok(None); };
        let Ok(frame) = self.memory.read(base, if RET { 16 } else { 12 }) else { return Ok(None); };
        let word = |v: &[u8]| u32::from_le_bytes(v.try_into().unwrap());
        let arguments = &frame[frame.len()-12..];
        let destination = word(&arguments[..4]);
        let left = word(&arguments[4..8]);
        let right = word(&arguments[8..]);
        let next = if RET {
            if u64::from(destination) < u64::from(sp)+4 && u64::from(sp) < u64::from(destination)+44 {
                return Ok(None);
            }
            word(&frame[..4])
        } else { 0 };
        let disjoint=|a:u32,b:u32|u64::from(a)+44<=u64::from(b)||u64::from(b)+44<=u64::from(a);
        if !disjoint(destination,left)||!disjoint(destination,right){return Ok(None);}
        let Some(inputs) = self.affine_inputs(left, right, plan.indices()) else { return Ok(None); };
        let Ok(output) = self.memory.writable_bytes(destination, 44) else {
            return Ok(None);
        };
        // A failed calculation leaves the FPU intact. On success the checked
        // mutable span makes the remaining stores infallible.
        let Some(values) = TransformResult::evaluate(
            &mut self.affine_results[0], &mut self.fpu, (inputs, *plan.indices()),
            &mut self.profiler, |fpu| fpu.try_matrix_product_rows32::<9, 3>(&inputs,plan)) else {
            return Ok(None);
        };
        for (i, value) in values.into_iter().enumerate() {
            let offset = (i / 3 * 4 + i % 3) * 4;
            output[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=left;self.regs[1]=right;self.regs[2]=destination;
        self.steps+=85;self.pc=pcs[84];self.profiler.dot_hits(9);
        if RET { self.regs[4] = sp.wrapping_add(4); }
        Ok(Some(next))
    }
    /// Group: source410430..41052C scratch matrix. Destination copy is
    /// checked independently, including aliases and final FLD/FSTP status.
    /// Only the disjoint, bounded84-instruction computation is batched.
    #[inline(always)]
    pub fn try_scratch_affine3x3(&mut self,pcs:&[u32;84],plan:&impl crate::x87::MatrixPlan<9,3>)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        const SCRATCH:u32=0x808ccc;
        if !self.fpu.is_empty()||self.steps.checked_add(84).is_none_or(|n|n>self.budget){return Ok(false);}
        let Some(arguments)=self.regs[4].checked_add(4)else{return Ok(false);};
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        if !disjoint(SCRATCH,44,arguments,12){return Ok(false);}
        let Ok(args)=self.memory.read(arguments,12)else{return Ok(false);};
        let word=|b:&[u8]|u32::from_le_bytes(b.try_into().unwrap());
        let destination=word(&args[..4]);let left=word(&args[4..8]);let right=word(&args[8..]);
        if !disjoint(SCRATCH,44,left,44)||!disjoint(SCRATCH,44,right,44){return Ok(false);}
        let Some(input) = self.affine_inputs(left, right, plan.indices()) else { return Ok(false); };
        let Ok(output) = self.memory.writable_bytes(SCRATCH, 44) else {
            return Ok(false);
        };
        let Some(values) = TransformResult::evaluate(
            &mut self.affine_results[1], &mut self.fpu, (input, *plan.indices()),
            &mut self.profiler, |fpu| fpu.try_matrix_product_rows32::<9, 3>(&input,plan)) else {
            return Ok(false);
        };
        for (i, value) in values.into_iter().enumerate() {
            let offset = (i / 3 * 4 + i % 3) * 4;
            output[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=destination;self.regs[1]=right;
        self.steps+=84;self.pc=pcs[83];self.profiler.dot_hits(9);Ok(true)
    }
    /// 00410532..00410582: after the scratch product, copy the three
    /// visible rows. Padded words must retain their destination values.
    pub fn try_affine_copy_return(&mut self) -> bool {
        const SRC: u32 = 0x808ccc;
        let dst = self.regs[0];
        let Some(steps) = self.steps.checked_add(19) else { return false; };
        if steps > self.budget || dst.abs_diff(SRC) < 44 || !self.fpu.is_empty()
            || self.fpu.wait().is_err() { return false; }
        let Ok(source) = self.memory.read(SRC, 44) else { return false; };
        let first = u32::from_le_bytes(source[..4].try_into().unwrap());
        // The leading FLD/FSTP is exact except for special operands.
        if first & 0x7fffffff != 0 && matches!((first >> 23) & 255, 0 | 255) { return false; }
        let mut rows = [0u8; 44];
        rows.copy_from_slice(source);
        let Ok(output) = self.memory.writable_bytes(dst, 44) else { return false; };
        for start in [0, 16, 32] {
            output[start..start+12].copy_from_slice(&rows[start..start+12]);
        }
        self.fpu.status &= !0x200;
        self.regs[1] = u32::from_le_bytes(rows[36..40].try_into().unwrap());
        self.regs[2] = u32::from_le_bytes(rows[40..44].try_into().unwrap());
        self.pc = 0x410582;
        self.steps = steps;
        true
    }

    /// Group: checked matrix expressions. Read each disjoint input matrix once,
    /// then evaluate the reviewed source operand order at guest x87 precision.
    /// Aliases, partial budgets, exceptional operands or inaccessible spans
    /// leave virtual state untouched and retain the original scalar lowering.
    #[inline(always)]
    pub fn try_matrix4x4_products32(&mut self,pcs:&[u32;196],plan:&impl crate::x87::MatrixPlan<16,4>)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        Ok(self.matrix4x4_batch::<false>(pcs,plan)?.is_some())
    }

    #[inline(always)]
    pub fn try_matrix4x4_return(&mut self,pcs:&[u32;196],plan:&impl crate::x87::MatrixPlan<16,4>)->Result<Option<u32>>{
        if crate::x87::compare_f64_active() { return Ok(None); }
        self.matrix4x4_batch::<true>(pcs,plan)
    }

    #[inline(always)]
    fn matrix4x4_batch<const RET: bool>(&mut self,pcs:&[u32;196],plan:&impl crate::x87::MatrixPlan<16,4>)->Result<Option<u32>>{
        if !self.fpu.is_empty() || self.steps.checked_add(196).is_none_or(|n|n>self.budget){return Ok(None);}
        // Fold the RET read into the argument lookup only on disjoint frames.
        let sp = self.regs[4];
        let Some(base) = sp.checked_add(if RET { 0 } else { 4 }) else { return Ok(None); };
        let Ok(frame) = self.memory.read(base, if RET { 16 } else { 12 }) else { return Ok(None); };
        let word = |v: &[u8]| u32::from_le_bytes(v.try_into().unwrap());
        let arguments = &frame[frame.len()-12..];
        let destination = word(&arguments[..4]);
        let left = word(&arguments[4..8]);
        let right = word(&arguments[8..]);
        let next = if RET {
            if u64::from(destination) < u64::from(sp)+4 && u64::from(sp) < u64::from(destination)+64 {
                return Ok(None);
            }
            word(&frame[..4])
        } else { 0 };
        let disjoint=|a:u32,b:u32|u64::from(a)+64<=u64::from(b)||u64::from(b)+64<=u64::from(a);
        if !disjoint(destination,left)||!disjoint(destination,right){return Ok(None);}
        let mut inputs = [0u32; 32];
        let Ok(left_bytes) = self.memory.read(left, 64) else { return Ok(None); };
        for (dst, bytes) in inputs[..16].iter_mut().zip(left_bytes.chunks_exact(4)) {
            *dst = word(bytes);
        }
        if left == right {
            inputs.copy_within(..16, 16);
        } else {
            let Ok(right_bytes) = self.memory.read(right, 64) else { return Ok(None); };
            for (dst, bytes) in inputs[16..].iter_mut().zip(right_bytes.chunks_exact(4)) {
                *dst = word(bytes);
            }
        }
        // 004101D0: the row kernel commits status only on success. Keep the
        // checked write span through the calculation, with no second lookup.
        let Ok(output) = self.memory.writable_bytes(destination, 64) else { return Ok(None); };
        // Mix translation and basis from both matrices. Collisions only evict:
        // evaluate still compares every operand, plan index, control and status.
        let hash = inputs[0] ^ inputs[5].rotate_left(9) ^ inputs[12].rotate_left(16)
            ^ inputs[13].rotate_left(3) ^ inputs[16].rotate_left(17)
            ^ inputs[28].rotate_left(7) ^ inputs[29].rotate_left(13);
        // Retain frequent parent transforms across different actors. Selection
        // only affects eviction. Full plan, operands and x87 status still match.
        let slot = hash.wrapping_mul(0x9e3779b9) >> (32 - self.matrix_results.len().trailing_zeros());
        let Some(values) = TransformResult::evaluate(
            &mut self.matrix_results[slot as usize],
            &mut self.fpu,
            (inputs, *plan.indices()),
            &mut self.profiler,
            |fpu| fpu.try_matrix_product_rows32::<16, 4>(&inputs, plan),
        ) else { return Ok(None); };
        for (dst, value) in output.chunks_exact_mut(4).zip(values) {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=left;self.regs[1]=right;self.regs[2]=destination;
        self.steps+=196;self.pc=pcs[195];
        self.profiler.dot_hits(16);
        if RET { self.regs[4] = sp.wrapping_add(4); }
        Ok(Some(next))
    }
    /// Checked fast path emitted for a complete, uninterrupted floating-point
    /// expression. None operands denote exact1.0, used for a direct FADD term.
    /// Failed preconditions leave all observable CPU/memory/FPU state untouched.
    // Generated AOT callers supply constant instruction lists and term counts.
    // Expose this small checked kernel to cross-crate optimization so those
    // structural guards can fold without removing dynamic memory/FPU checks.
    #[inline]
    pub fn try_dot32(&mut self,pcs:&[u32],terms:&[[Option<u32>;2]],destination:u32)->Result<bool>{
        if crate::x87::compare_f64_active() { return Ok(false); }
        let hit=self.try_dot32_inner(pcs,terms,destination)?;self.profiler.dot(hit);Ok(hit)
    }
    #[inline]
    fn try_dot32_inner(&mut self,pcs:&[u32],terms:&[[Option<u32>;2]],destination:u32)->Result<bool>{
        if !(2..=4).contains(&terms.len()) || pcs.is_empty() || pcs.len()>12 || pcs.contains(&0x4123c0)
            || self.steps.checked_add(pcs.len()as u64).is_none_or(|s|s>self.budget)
            || !self.fpu.is_empty(){return Ok(false);}
        let mut values=[[0u32;2];4];
        for (i,pair) in terms.iter().enumerate() {
            if let [Some(x),Some(y)] = *pair {
                if let Some((a,b)) = self.memory.page_pair(x,y) {
                    values[i] = [a,b];
                    continue;
                }
            }
            for (j,address) in pair.iter().enumerate() {
                values[i][j]=match address{Some(a)=>match self.memory.read32(*a){Ok(v)=>v,Err(_)=>return Ok(false)},None=>0x3f800000};
            }
        }
        // Physically checked after the input reads so an alias still sees the
        // original word. A failed preflight has no effects before scalar fallback.
        let Ok(destination_bytes) = self.memory.writable_bytes(destination, 4) else {
            return Ok(false);
        };
        // Vary the candidate with both factors, even for a fixed left matrix.
        let hash = pcs[0] ^ values[0][0].rotate_right(16) ^ values[0][1].rotate_left(7);
        let index = (hash.wrapping_mul(0x9e37_79b1) >> 26) as usize;
        let Some([value]) = TransformResult::evaluate(
            &mut self.dot_results[index], &mut self.fpu, (values,terms.len()), &mut self.profiler,
            |fpu| fpu.try_sum_products32(&values[..terms.len()]).map(|v| [v])) else {
            return Ok(false);
        };
        destination_bytes.copy_from_slice(&value.to_le_bytes());
        self.steps += pcs.len() as u64;
        self.pc = *pcs.last().unwrap();
        Ok(true)
    }
    #[inline]
    pub fn fst32(&mut self, destination: u32) -> Result<()> {
        let fpu = &mut self.fpu;
        let pc = self.pc;
        self.memory.store_x87_word(destination, || {
            if crate::x87::compare_f64_active() {
                fpu.traced_store32(false, pc, destination)
            } else {
                fpu.fst32()
            }
        })
    }
    pub fn load_x87_control(&mut self, address: u32) -> Result<()> {
        let next = self.memory.read16(address)?;
        let previous = self.fpu.control;
        if next != previous {
            rbo_diagnostics::line(format_args!(
                "RBO_X87_CONTROL pc={:08x} updates={} before={previous:04x} after={next:04x}",
                self.pc, self.logic_updates));
        }
        self.fpu.control = next;
        Ok(())
    }

    pub fn fmul32(&mut self, address: u32) -> Result<()> {
        let value=self.memory.read32(address)?;
        let exponent=value>>23&255;
        if (exponent==255 || (exponent==0 && value&0x7fffff!=0))
            && IEEE_OPERAND_SAMPLES.fetch_add(1,std::sync::atomic::Ordering::Relaxed)<16 {
            eprintln!("x87 IEEE operand: pc={:08x}, address={address:08x}, m32={value:08x}, st0={:020x}, cw={:04x}",
                self.pc,self.fpu.top_bits()?,self.fpu.control);
        }
        self.fpu.multiply32(value).map_err(|error|format!("{error}; operand address={address:08x}, bits={value:08x}"))
    }
    #[inline]
    pub fn fstp32(&mut self, destination: u32) -> Result<()> {
        let fpu = &mut self.fpu;
        let pc = self.pc;
        self.memory.store_x87_word(destination, || {
            if crate::x87::compare_f64_active() {
                fpu.traced_store32(true, pc, destination)
            } else {
                fpu.fstp32()
            }
        })
    }
    pub fn fst64(&mut self, destination: u32, pop: bool) -> Result<()> {
        self.memory.validate_write(destination,8)?;
        let value=self.fpu.store64(pop)?;
        self.memory.write(destination,&value.to_le_bytes())
    }
    pub fn imul8(&mut self, operand: u32) {
        let product = i16::from(self.regs[0] as u8 as i8) * i16::from(operand as u8 as i8);
        self.regs[0] = (self.regs[0] & 0xFFFF0000) | u32::from(product as u16);
        let overflow = product != i16::from(product as i8);
        self.flags = (self.flags & !0x801) | overflow as u32 | ((overflow as u32) << 11);
    }
    pub fn shl(&mut self, a: u32, count: u32) -> u32 {
        let n = count & 31;
        if n == 0 {
            return a;
        }
        let r = a << n;
        let carry = (a >> (32 - n)) & 1;
        let of = if n == 1 {
            (((r >> 31) & 1) ^ carry) * 2048
        } else {
            self.flags & 2048
        };
        self.flags = (self.flags & !0x8C5) | self.common(r, 32) | carry | of;
        r
    }
    pub fn shr(&mut self, a: u32, count: u32) -> Result<u32> {
        let n = count & 31;
        if n == 0 {
            return Ok(a);
        }
        if n > 31 {
            return Err("Unsupported SHR count".into());
        }
        let r = a >> n;
        let of = if n == 1 {
            ((a >> 31) & 1) * 2048
        } else {
            self.flags & 2048
        };
        self.flags = (self.flags & !0x8C5) | self.common(r, 32) | ((a >> (n - 1)) & 1) | of;
        Ok(r)
    }
    /// Source pixel conversion: 8/16-bit logical shifts, count masked to5 bits.
    /// AF and OF(count>1), CF(count>=width) are undefined and retained.
    pub fn shift_narrow(&mut self, a: u32, count: u32, width: u32, left: bool) -> Result<u32> {
        if ![8, 16].contains(&width) {
            return Err("Invalid narrow shift width".into());
        }
        let mask = (1u32 << width) - 1;
        let a = a & mask;
        let n = count & 31;
        if n == 0 {
            return Ok(a);
        }
        let result = if left { (a << n) & mask } else { a >> n };
        let carry = if n < width {
            if left {
                (a >> (width - n)) & 1
            } else {
                (a >> (n - 1)) & 1
            }
        } else {
            self.flags & 1
        };
        let of = if n == 1 {
            if left {
                (((result >> (width - 1)) & 1) ^ carry) * 2048
            } else {
                ((a >> (width - 1)) & 1) * 2048
            }
        } else {
            self.flags & 2048
        };
        self.flags = (self.flags & !0x8c5) | self.common(result, width) | carry | of;
        Ok(result)
    }
    pub fn shr8(&mut self, a: u32, count: u32) -> u32 {
        let a = a & 255;
        let n = count & 31;
        if n == 0 {
            return a;
        }
        let result = a >> n;
        let carry = if n <= 8 { (a >> (n - 1)) & 1 } else { 0 };
        let overflow = if n == 1 {
            ((a >> 7) & 1) * 2048
        } else {
            self.flags & 2048
        };
        // AF and OF(count>1) are architecturally undefined and retained. CF for
        // count>=8 is undefined; deterministic last shifted bit/zero retained.
        self.flags = (self.flags & !0x8c5) | self.common(result, 8) | carry | overflow;
        result
    }
    fn bulk_span(&self,width:u32,repeat:bool)->Option<(u32,u64)> {
        // Do not batch reverse copies, diagnostic entries, wrapped byte counts
        // or budget failures: the scalar path preserves their exact effects.
        if !repeat || self.flags&0x400!=0 || self.pc==0x4123c0 || !matches!(width,1|2|4){return None;}
        let bytes=self.regs[1].checked_mul(width)?;
        let steps=self.steps.checked_add(u64::from(self.regs[1]))?;
        if bytes==0 || steps>self.budget{return None;}
        Some((bytes,steps))
    }
    pub fn movs(&mut self, width: u32, repeat: bool) -> Result<()> {
        if let Some((bytes,steps))=self.bulk_span(width,repeat) {
            if self.memory.try_copy_disjoint(self.regs[6],self.regs[7],bytes) {
                self.steps=steps;self.regs[6]=self.regs[6].wrapping_add(bytes);self.regs[7]=self.regs[7].wrapping_add(bytes);self.regs[1]=0;return Ok(());
            }
        }
        let mut count = if repeat { self.regs[1] } else { 1 };
        let step = if self.flags & 0x400 == 0 {
            width
        } else {
            0u32.wrapping_sub(width)
        };
        while count != 0 {
            self.tick(self.pc)?;
            match width {
                1=>{let value=self.memory.read8(self.regs[6])?;self.memory.write8(self.regs[7],value)?;}
                2=>{let value=self.memory.read16(self.regs[6])?;self.memory.write16(self.regs[7],value)?;}
                4=>{let value=self.memory.read32(self.regs[6])?;self.memory.write32(self.regs[7],value)?;}
                _=>{let bytes=self.memory.read(self.regs[6],width as usize)?.to_vec();self.memory.write(self.regs[7],&bytes)?;}
            }
            self.regs[6] = self.regs[6].wrapping_add(step);
            self.regs[7] = self.regs[7].wrapping_add(step);
            count -= 1;
            if repeat {
                self.regs[1] = count;
            }
        }
        Ok(())
    }
    /// CMPSD / REPE CMPSD: compare source minus destination, honor DF and
    /// preserve the precise register/flag effects of completed iterations.
    pub fn cmps32(&mut self, repeat_equal: bool) -> Result<()> {
        self.cmps(4,repeat_equal)
    }
    pub fn cmps8(&mut self, repeat_equal: bool) -> Result<()> {
        self.cmps(1,repeat_equal)
    }
    fn cmps(&mut self, width: u32, repeat_equal: bool) -> Result<()> {
        let mut count = if repeat_equal { self.regs[1] } else { 1 };
        let step = if self.flags & 0x400 == 0 {
            width
        } else {
            0u32.wrapping_sub(width)
        };
        while count != 0 {
            self.tick(self.pc)?;
            let source = if width==1 {u32::from(self.memory.read8(self.regs[6])?)} else {self.memory.read32(self.regs[6])?};
            let destination = if width==1 {u32::from(self.memory.read8(self.regs[7])?)} else {self.memory.read32(self.regs[7])?};
            self.sub(source, destination, width*8);
            self.regs[6] = self.regs[6].wrapping_add(step);
            self.regs[7] = self.regs[7].wrapping_add(step);
            count -= 1;
            if repeat_equal {
                self.regs[1] = count;
                if self.flags & 64 == 0 {
                    break;
                }
            }
        }
        Ok(())
    }
    pub fn scasb(&mut self, repeat_ne: bool) -> Result<()> {
        let mut count = if repeat_ne { self.regs[1] } else { 1 };
        let step = if self.flags & 0x400 == 0 { 1 } else { u32::MAX };
        while count != 0 {
            self.tick(self.pc)?;
            let b = self.memory.read8(self.regs[7])?;
            self.sub(self.regs[0] & 255, u32::from(b), 8);
            self.regs[7] = self.regs[7].wrapping_add(step);
            count -= 1;
            if repeat_ne {
                self.regs[1] = count;
                if self.flags & 64 != 0 {
                    break;
                }
            }
        }
        Ok(())
    }
    pub fn stosd(&mut self, repeat: bool) -> Result<()> {
        self.stos(4, repeat)
    }
    pub fn stosb(&mut self, repeat: bool) -> Result<()> {
        self.stos(1, repeat)
    }
    pub fn stosw(&mut self, repeat: bool) -> Result<()> {
        self.stos(2, repeat)
    }
    fn stos(&mut self, width: u32, repeat: bool) -> Result<()> {
        if let Some((bytes,steps))=self.bulk_span(width,repeat) {
            let pattern=self.regs[0].to_le_bytes();
            if self.memory.try_fill_pattern(self.regs[7],bytes,&pattern[..width as usize]) {
                self.steps=steps;self.regs[7]=self.regs[7].wrapping_add(bytes);self.regs[1]=0;return Ok(());
            }
        }
        let mut count = if repeat { self.regs[1] } else { 1 };
        let step = if self.flags & 0x400 == 0 {
            width
        } else {
            0u32.wrapping_sub(width)
        };
        while count != 0 {
            self.tick(self.pc)?;
            if width == 1 {
                self.memory.write8(self.regs[7], self.regs[0] as u8)?;
            } else if width == 2 {
                self.memory.write(self.regs[7], &(self.regs[0] as u16).to_le_bytes())?;
            } else {
                self.memory.write32(self.regs[7], self.regs[0])?;
            }
            self.regs[7] = self.regs[7].wrapping_add(step);
            count -= 1;
            if repeat {
                self.regs[1] = count;
            }
        }
        Ok(())
    }
    /// Metadata only; called at the previous high-water mark or on exhaustion.
    /// Retain enough evidence to distinguish one large request from cumulative
    /// use/quarantined frees, without dumping file contents or guest memory.
    fn heap_diagnostic(&self, size:u32, reserved:u32)->String {
        let requested:u64=self.allocations.iter().map(|&(_,n)|u64::from(n)).sum();
        let live:u64=self.active_allocations.values().map(|&n|u64::from(n)).sum();
        let released=requested-live;
        let reusable:u64=self.free_heap.values().map(|&n|u64::from(n)).sum();
        let recent:Vec<_>=self.allocations.iter().rev().take(6).copied().collect();
        let last_file=self.last_source_file.as_ref();
        let last_file_size=self.last_source_file_size;
        format!("request={size} reserved={reserved} mapped={} guest_address_bits=32 live_requested={live} released_requested={released} reusable={reusable} reuses={} allocations={} released_allocations={} caller={:08x} recent={recent:?} last_file={last_file:?} last_file_size={last_file_size:?}",
            self.memory.mapped_bytes(),self.heap_reuses,self.allocations.len(),self.released_allocations.len(),self.memory.read32(self.regs[4]).unwrap_or(0))
    }
    /// Remove stale bytes outside the requested size of current heap
    /// lifetimes. The allocator reserves 16-byte aligned spans, while the
    /// guest owns only the requested bytes. No live payload is changed.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn clear_online_heap_padding(&mut self) -> Result<usize> {
        let mut cleared = 0;
        for (&base, &size) in &self.active_allocations {
            let reserved = size.max(1).checked_add(15).ok_or("Heap extent overflow")? & !15;
            let padding = (reserved - size) as usize;
            if padding != 0 && self.memory.read(base + size, padding)?.iter().any(|&byte| byte != 0) {
                self.memory.write(base + size, &[0; 16][..padding])?;
                cleared += padding;
            }
        }
        Ok(cleared)
    }

    fn allocate(&mut self, size: u32) -> Result<u32> {
        let reserved = size.max(1).checked_add(15).ok_or("Heap request overflow")? & !15;
        if let Some((&address,&available))=self.free_heap.iter().find(|&(_,&len)|len>=reserved) {
            self.memory.reactivate_range(address,reserved)?;
            self.free_heap.remove(&address);
            if available>reserved {self.free_heap.insert(address+reserved,available-reserved);}
            let retired:Vec<_>=self.released_allocations.range(address..address+reserved).copied().collect();
            for pointer in retired {self.released_allocations.remove(&pointer);}
            self.active_allocations.insert(address,size);
            self.allocations.push((address,size));self.heap_reuses+=1;
            if self.heap_reuses==1 {eprintln!("Guest heap reused released storage: {}",self.heap_diagnostic(size,reserved));}
            return Ok(address);
        }
        if reserved > self.heap_end - self.heap_next {
            self.grow_heap(reserved)?;
        }
        let end = self.heap_next + reserved;
        let result = self.heap_next;
        self.heap_next = end;
        self.allocations.push((result, size));
        self.active_allocations.insert(result,size);
        Ok(result)
    }
    fn grow_heap(&mut self, reserved: u32) -> Result<()> {
        // A gap keeps free blocks from coalescing across separately mapped arenas.
        let base = (u64::from(self.heap_end) + 0x10000)
            .max(u64::from(HEAP_OVERFLOW_BASE));
        // heap_end is a guest one-past pointer and must fit in u32.
        let capacity = u64::from(u32::MAX).saturating_sub(base);
        if u64::from(reserved) > capacity {
            return Err(format!("Guest heap exhausted: {}", self.heap_diagnostic(reserved, reserved)));
        }
        let chunk = u64::from(reserved.max(HEAP_CHUNK_SIZE)).min(capacity) as u32;
        self.memory.map(base as u32, chunk, Permission::ReadWrite, "heap overflow", &[])?;
        self.heap_next = base as u32;
        self.heap_end = self.heap_next + chunk;
        Ok(())
    }
    fn release(&mut self, pointer: u32) -> Result<()> {
        if pointer == 0 {
            return Ok(());
        }
        let size=*self.active_allocations.get(&pointer).ok_or_else(||if self.released_allocations.contains(&pointer){"Repeated guest release is unsupported"}else{"Release of unknown/interior guest pointer is unsupported"}.to_string())?;
        let reserved = size
            .max(1)
            .checked_add(15)
            .ok_or("Release extent overflow")?
            & !15;
        self.memory.release_range(pointer, reserved)?;
        self.active_allocations.remove(&pointer);
        // API ownership expires with this lifetime, even if the common CRT
        // release boundary is used. It must not authorize a later GlobalFree
        // against an unrelated operator-new allocation at the same address.
        self.global_allocations.remove(&pointer);
        self.released_allocations.insert(pointer);
        let mut base=pointer;let mut len=reserved;
        if let Some((&previous,&bytes))=self.free_heap.range(..pointer).next_back() {
            if previous+bytes==pointer {base=previous;len+=bytes;self.free_heap.remove(&previous);}
        }
        if let Some((&next,&bytes))=self.free_heap.range(base..).next() {
            if base+len==next {len+=bytes;self.free_heap.remove(&next);}
        }
        self.free_heap.insert(base,len);
        Ok(())
    }
    pub fn advance(
        &mut self,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        stop: u32,
    ) -> Result<Suspension> {
        self.advance_slice(dispatch, stop, u64::MAX)
    }
    pub fn advance_slice(
        &mut self,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        stop: u32,
        actions: u64,
    ) -> Result<Suspension> {
        self.advance_slice_to_checkpoint(dispatch, stop, stop, actions)
    }
    /// Observe a caller-selected boundary without executing or skipping its first
    /// instruction. Both the real stop and this extra checkpoint remain active.
    /// No trace instruction, service, guest clock or instruction budget is added.
    pub fn advance_slice_to_checkpoint(
        &mut self,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        stop: u32,
        checkpoint: u32,
        actions: u64,
    ) -> Result<Suspension> {
        // Restore host x87 before every service, yield, checkpoint, error or panic.
        let result = rbo_numeric_x87::compiled_slice(|| self.advance_cpu_slice(dispatch, stop, checkpoint, actions));
        self.slice_left = 0;
        result
    }
    /// Generated links must stop before a callback, checkpoint or slice end.
    #[inline(always)]
    pub fn can_link_block(&self, next: u32) -> bool {
        self.slice_left != 0 && next != self.slice_stop && next != self.slice_checkpoint
    }

    /// Only for generated jumps to ordinary compiled blocks.
    /// Preserve the outer dispatcher's action count and both stop boundaries.
    #[inline(always)]
    pub fn link_block(&mut self, next: u32) -> bool {
        if !self.can_link_block(next) {
            return false;
        }
        self.slice_left -= 1;
        self.pc = next;
        true
    }

    /// Enter a reviewed direct call while preserving the guest stack and slice boundaries.
    #[inline(always)]
    pub fn link_call(&mut self, target: u32, return_to: u32) -> Result<bool> {
        if !self.can_link_block(target) {
            return Ok(false);
        }
        self.push32(return_to)?;
        self.slice_left -= 1;
        self.pc = target;
        Ok(true)
    }

    // Keep owner lookup, timing and sample storage out of the ordinary dispatch loop.
    #[inline(never)]
    fn profile_dispatch(
        &mut self,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        pc: u32,
        sample: Option<std::time::Instant>,
        sampled: bool,
    ) -> Result<Flow> {
        let owner = sampled.then(|| self.profiler.owner(pc));
        let slot = if self.profiler.detailed || sampled {
            self.profiler.graphics_slot(pc, owner)
        } else {
            None
        };
        // Only on detailed, sampled residual calls. Match live enemy pointers
        // before timing. A register match is a hint, not an ownership claim.
        let entity = if sampled && self.profiler.detailed && slot.is_none() {
            let refs = [self.regs[1],self.regs[6],self.regs[7]];
            self.memory.read(self.enemy_slots_base, self.enemy_slot_count.min(64) as usize * 4)
                .ok().and_then(|bytes| {
                    let mut hits = bytes.chunks_exact(4).enumerate().filter_map(|(i,b)| {
                        let ptr = u32::from_le_bytes(b.try_into().ok()?);
                        (ptr != 0 && refs.contains(&ptr)).then_some(i as u32)
                    });
                    let first = hits.next()?;
                    hits.next().is_none().then_some(first)
                })
        } else { None };
        let timer = (sampled || slot.is_some())
            .then(|| sample.unwrap_or_else(std::time::Instant::now));
        let result = dispatch(self);
        if let Some(start) = timer {
            let ns = start.elapsed().as_nanos() as u64;
            if self.profiler.detailed {
                if let Some(i) = slot {
                    self.profiler.graphics_ns[i] += ns;
                }
            }
            if let Some(owner) = owner {
                let during_logic = self.profiler.logic_start.is_some();
                self.profiler.work.samples.push((owner, ns, slot.is_none(), during_logic));
                if let Some(index) = entity {
                    self.profiler.work.residual_slots.push((index,owner,ns));
                }
            }
        }
        if let Some(start) = sample {
            self.profiler.end(pc, start);
        }
        result
    }

    fn advance_cpu_slice(&mut self,dispatch:fn(&mut Machine)->Result<Flow>,stop:u32,checkpoint:u32,actions:u64)->Result<Suspension>{
        self.slice_left = actions;
        self.slice_stop = stop;
        self.slice_checkpoint = checkpoint;
        while self.pc != stop && self.pc != checkpoint {
            if self.slice_left == 0 {
                return Ok(Suspension::Yielded);
            }
            self.slice_left -= 1;
            // Gated gameplay update, including services and slice boundaries.
            if self.pc == 0x436010 && self.profiler.gameplay {
                static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                if *TRACE.get_or_init(|| std::env::var("RBO_HYBRID_REPLAY").as_deref() == Ok("1")) {
                    self.trace_replay_entities();
                }
                if self.profiler.detailed {
                    self.profiler.work.enemy_count = self.memory
                        .read(self.enemy_slots_base, self.enemy_slot_count as usize * 4)
                        .ok().map(|bytes| bytes.chunks_exact(4)
                            .filter(|word| *word != [0, 0, 0, 0]).count() as u32);
                }
                self.profiler.logic_start = Some(std::time::Instant::now());
            } else if self.pc == 0x439533 {
                if let Some(start) = self.profiler.logic_start.take() {
                    self.profiler.work.logic_ns.push(start.elapsed().as_nanos() as u64);
                }
            }
            if matches!(self.pc, title_settings::HOST_PROBE | title_settings::JOIN_PROBE) {
                if !self.live_diagnostics || self.memory.read32(self.regs[4])? != 0x46c13b {
                    return Err("Invalid Online menu service boundary".into());
                }
                return Ok(Suspension::Service(PendingService {
                    request: crate::Request::OnlineProbe { hosting: self.pc == title_settings::HOST_PROBE },
                    pc: self.pc,
                    sp: self.regs[4],
                    return_to: 0x46c13b,
                    cleanup: 0,
                }));
            }
            if self.pc == OPERATOR_FREE {
                self.tick(self.pc)?;
                let pointer = self.memory.read32(self.regs[4] + 4)?;
                self.release(pointer)?;
                self.record_service(ServiceTrace {
                    pc: self.pc,
                    request: crate::Request::ReleaseAllocation { pointer },
                    result: self.regs[0],
                });
                self.pc = self.pop32()?;
                continue;
            }
            if self.pc == OPERATOR_NEW || self.pc == HANDLER_ALLOC {
                if self.pc == HANDLER_ALLOC && self.memory.read32(self.regs[4] + 8)? > 1 {
                    return Err("Allocation handler policy outside observed 0/1 contract".into());
                }
                self.tick(self.pc)?;
                let size = self.memory.read32(self.regs[4] + 4)?;
                self.regs[0] = self.allocate(size)?;
                self.pc = self.pop32()?;
                continue;
            }
            if let Some(import) = self.imports.get(self.pc).cloned() {
                self.tick(self.pc)?;
                if import.library.eq_ignore_ascii_case("KERNEL32.dll")
                    && import.name.as_deref() == Some("GlobalAlloc")
                {
                    let flags = self.memory.read32(self.regs[4] + 4)?;
                    let size = self.memory.read32(self.regs[4] + 8)?;
                    if flags & !0x40 != 0 {
                        return Err(
                            "Only fixed GlobalAlloc, optional zero-init, is implemented".into()
                        );
                    }
                    let pointer = self.allocate(size)?;
                    if flags&0x40!=0 && size!=0 {self.memory.write(pointer,&vec![0;size as usize])?;}
                    self.global_allocations.insert(pointer);
                    self.record_service(ServiceTrace {
                        pc: self.pc,
                        request: crate::Request::GlobalAlloc { flags, size },
                        result: pointer,
                    });
                    self.regs[0] = pointer;
                    self.pc = self.pop32()?;
                    self.regs[4] += 8;
                    continue;
                }
                if import.library.eq_ignore_ascii_case("KERNEL32.dll")
                    && import.name.as_deref() == Some("GlobalFree")
                {
                    let pointer = self.memory.read32(self.regs[4] + 4)?;
                    if pointer != 0 {
                        if !self.global_allocations.contains(&pointer) {
                            return Err("GlobalFree requires a live fixed global allocation".into());
                        }
                        self.release(pointer)?;
                        self.global_allocations.remove(&pointer);
                    }
                    self.record_service(ServiceTrace {
                        pc: self.pc,
                        request: crate::Request::ReleaseAllocation { pointer },
                        result: 0,
                    });
                    self.regs[0] = 0;
                    self.pc = self.pop32()?;
                    self.regs[4] += 4;
                    continue;
                }
                let (request, cleanup) = import_request(
                    self,
                    &import.library,
                    if import.library.eq_ignore_ascii_case("DSOUND.dll")
                        && import.ordinal == Some(11)
                    {
                        Some("DirectSoundCreate8")
                    } else {
                        import.name.as_deref()
                    },
                )?;
                // Validate the return slot before a host effect, and retain its
                // value across nested callbacks without holding guest references.
                let return_to = self.memory.read32(self.regs[4])?;
                return Ok(Suspension::Service(PendingService {
                    request,
                    pc: self.pc,
                    sp: self.regs[4],
                    return_to,
                    cleanup,
                }));
            }
            let pc = self.pc;
            let sample = self.profiler.start();
            let sampled = self.profiler.sample_function();
            let result = if !sampled && !self.profiler.detailed && sample.is_none() {
                dispatch(self)
            } else {
                self.profile_dispatch(dispatch, pc, sample, sampled)
            };
            let flow = result.map_err(|e| format!("AOT fault at {:08x}: {e}", self.pc))?;
            match flow {
                Flow::Jump(next) => self.pc = next,
                Flow::Call { target, return_to } => {
                    self.push32(return_to)?;
                    self.pc = target;
                }
                Flow::Return(cleanup) => {
                    self.pc = self.pop32()?;
                    self.regs[4] = self.regs[4].wrapping_add(u32::from(cleanup));
                }
            }
        }
        Ok(Suspension::Stopped)
    }
    pub fn complete_service(
        &mut self,
        pending: PendingService,
        reply: crate::services::Reply,
    ) -> Result<()> {
        if self.pc != pending.pc || self.regs[4] != pending.sp {
            return Err("Service resumed with a different guest frame".into());
        }
        for write in &reply.writes {
            self.memory
                .validate_write(write.address, write.bytes.len())?;
        }
        if reply.last_error.is_some() {
            self.memory.validate_write(self.fs_base + 0x34, 4)?;
        }
        for write in &reply.writes {
            self.memory.write(write.address, &write.bytes)?;
        }
        if let Some(error) = reply.last_error {
            self.memory.write32(self.fs_base + 0x34, error)?;
        }
        // Cache the exact clock denominator once, before timer initialization
        // truncates it to whole counter ticks per update.
        if self.qpc_frequency == 0 && reply.value != 0 {
            if let crate::Request::PerformanceFrequency { destination } = &pending.request {
                if let Some(w) = reply.writes.iter().find(|w| w.address == *destination && w.bytes.len() == 8) {
                    self.qpc_frequency = u64::from_le_bytes(w.bytes.as_slice().try_into().unwrap());
                }
            }
        }
        self.record_service(ServiceTrace {
            pc: pending.pc,
            request: pending.request,
            result: reply.value,
        });
        self.regs[0] = reply.value;
        self.pc = pending.return_to;
        self.regs[4] = pending.sp.wrapping_add(4).wrapping_add(pending.cleanup);
        Ok(())
    }
    /// Callback effects persist in memory/services; interrupted CPU state is
    /// restored even on failure. The shared step budget also covers reentry.
    pub fn begin_callback(&mut self, target: u32, args: &[u32]) -> Result<CallbackFrame> {
        if args.len() > 64 {
            return Err("Callback argument limit exceeded".into());
        }
        let saved = CallbackFrame {
            regs: self.regs,
            flags: self.flags,
            pc: self.pc,
            fs_base: self.fs_base,
            fpu: self.fpu.clone(),
        };
        let bytes = (args.len() as u32 + 1) * 4;
        let frame = self.regs[4]
            .checked_sub(bytes)
            .ok_or("Callback stack wraps")?;
        self.memory.validate_write(frame, bytes as usize)?;
        for &arg in args.iter().rev() {
            self.push32(arg)?;
        }
        self.push32(CALLBACK_RETURN)?;
        self.pc = target;
        Ok(saved)
    }
    pub fn end_callback(&mut self, frame: CallbackFrame, completed: bool) -> Result<u32> {
        let result = self.regs[0];
        let balanced = self.pc == CALLBACK_RETURN && self.regs[4] == frame.regs[4];
        self.regs = frame.regs;
        self.flags = frame.flags;
        self.pc = frame.pc;
        self.fs_base = frame.fs_base;
        self.fpu = frame.fpu;
        if completed && !balanced {
            return Err("Callback did not return with balanced stdcall stack".into());
        }
        Ok(result)
    }
    pub fn run(
        &mut self,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        stop: u32,
        host: &mut dyn Host,
    ) -> Result<RunReport> {
        loop {
            match self.advance(dispatch, stop)? {
                Suspension::Yielded => continue,
                Suspension::Stopped => return Ok(self.report()),
                Suspension::Service(pending) => {
                    let reply = host.invoke(&pending.request)?;
                    self.complete_service(pending, reply)?;
                }
            }
        }
    }
    /// Long interactive sessions retain only64 recent service metadata entries.
    /// Bounded differential/probe sessions keep their original complete traces.
    // The next timer poll suspends for a host clock service before another
    // scene update can start. Capture the call time, not the suspension time.
    pub fn record_logic_update(&mut self) {
        self.logic_updates = self.logic_updates.saturating_add(1);
        if self.live_diagnostics { self.logic_timestamp = Some(std::time::Instant::now()); }
    }
    // Partial replay fingerprint. Keep addresses out of the digest and
    // preserve slot order. An unreadable object invalidates the sample.
    fn trace_replay_entities(&self) {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut active = 0;
        let mut errors = 0;
        for index in 0..self.enemy_slot_count {
            match self.memory.read32(self.enemy_slots_base + index * 4) {
                Ok(0) => continue,
                Ok(ptr) => match self.memory.read(ptr, 128) {
                    Ok(bytes) => {
                        active += 1;
                        hash.update(index.to_le_bytes());
                        hash.update(bytes);
                    }
                    Err(_) => errors += 1,
                },
                Err(_) => errors += 1,
            }
        }
        rbo_diagnostics::line(format_args!(
            "RBO_HYBRID_REPLAY update={} active={active} errors={errors} digest={:x}",
            self.logic_updates, hash.finalize()));
    }

    pub fn take_logic_timestamp(&mut self) -> Option<std::time::Instant> {
        self.logic_timestamp.take()
    }
    pub fn enable_live_diagnostics(&mut self){self.live_diagnostics=true;self.services=Vec::new();}
    pub fn recent_services(&self)->&std::collections::VecDeque<RecentService>{&self.recent_services}
    #[cfg(feature = "online-experiment")]
    pub(crate) fn import_name(&self, address: u32) -> Option<&str> {
        self.imports.get(address).and_then(|import| import.name.as_deref())
    }
    pub fn service_count(&self)->usize{self.services_seen}
    fn record_service(&mut self,trace:ServiceTrace){
        self.services_seen=self.services_seen.saturating_add(1);
        match &trace.request{crate::Request::OpenRead{path,..}=>self.last_source_file=Some(path.chars().take(260).collect()),crate::Request::FileSize{..}=>self.last_source_file_size=Some(trace.result),_=>{}}
        if self.live_diagnostics{
            if self.recent_services.len()==64{self.recent_services.pop_front();}
            self.recent_services.push_back(RecentService{pc:trace.pc,kind:std::mem::discriminant(&trace.request),result:trace.result});
        }else{self.services.push(trace);}
    }
    pub fn report(&self) -> RunReport {
        RunReport {
            released_allocations: self.released_allocations.iter().copied().collect(),
            stop_pc: self.pc,
            registers: self.regs,
            flags: self.flags,
            steps: self.steps,
            mapped_bytes: self.memory.mapped_bytes(),
            calls: self.services_seen,
            allocations: self.allocations.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_saves_and_restores_without_partial_budget_writes() {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let sp = m.regs[4];
        for i in [3, 5, 6] { m.regs[i] = i as u32; }
        let before = m.regs;
        for (offset, value) in [(4, 15), (8, 13), (24, 16)] {
            m.memory.write32(sp + offset, value).unwrap();
        }
        m.budget = m.steps + 5;
        assert!(!m.try_matrix_args());
        assert_eq!(before, m.regs);
        m.budget += 1;
        assert!(m.try_matrix_args());
        assert_eq!([m.regs[3], m.regs[5], m.regs[6]], [13, 15, 16]);
        assert!(!m.try_pop_regs([6, 5, 3], 123));
        m.budget += 3;
        assert!(!m.try_pop_regs([6, 4, 3], 123));
        assert!(m.try_pop_regs([6, 5, 3], 123));
        assert_eq!(before, m.regs);
        assert_eq!((m.steps, m.pc), (m.budget, 123));
    }

    #[test]
    fn fused_draw_record_matches_separate_spans() {
        for index in [0, 1, 17, 0x80000000, u32::MAX] {
            let mut a = Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
            let mut b = Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
            let sp = STACK_BASE+8192;
            for m in [&mut a,&mut b] {
                m.regs[4]=sp;
                m.regs[0]=index;
                m.regs[1]=STACK_BASE;
                m.regs[6]=STACK_BASE+256;
                m.memory.write32(STACK_BASE+4016,0xfffffef0).unwrap();
                for i in 0..25 { m.memory.write32(STACK_BASE+256+i*4,i+11).unwrap(); }
                m.budget=m.steps+25;
            }
            b.budget-=1;
            assert!(!b.try_draw_record_batch());
            b.budget+=1;
            assert!(a.try_record_fields() && a.try_record_call_frame());
            assert!(b.try_draw_record_batch());
            assert_eq!((a.pc,a.steps,a.flags,a.regs),(b.pc,b.steps,b.flags,b.regs));
            assert_eq!(a.memory.read(sp-20,156).unwrap(),b.memory.read(sp-20,156).unwrap());
        }
    }
    #[test]
    fn record_fields_preserve_alias_and_budget_fallback() {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let sp = m.regs[4];
        m.regs[0] = u32::MAX;
        m.regs[1] = STACK_BASE;
        m.regs[6] = sp + 32;
        m.budget = m.steps + 12;
        let before = (m.regs, m.steps, m.pc, m.flags);
        assert!(!m.try_record_fields());
        assert_eq!(before, (m.regs, m.steps, m.pc, m.flags));
        m.regs[6] = STACK_BASE + 256;
        m.memory.write32(STACK_BASE + 4016, 1000).unwrap();
        for (offset, value) in [(0, 1), (4, 2), (12, 3), (16, 4)] {
            m.memory.write32(STACK_BASE + 256 + offset, value).unwrap();
        }
        m.budget -= 1;
        assert!(!m.try_record_fields());
        m.budget += 1;
        assert!(m.try_record_fields());
        assert_eq!([m.regs[0], m.regs[1], m.regs[2], m.regs[7]], [3, 4, 2, 908]);
        assert_eq!(m.memory.read32(sp + 32).unwrap(), 1f32.to_bits());
        assert_eq!(m.memory.read_word_pair(sp + 92, sp + 96).unwrap(), (1, 2));
        assert_eq!((m.steps, m.pc), (m.budget, 0x44778b));
    }

    #[test]
    fn scene_entry_matches_scalar_and_declines_short_budget() {
        for node in [0, 1, 0x80000000, u32::MAX] {
            let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
            m.regs[3] = 17;
            m.regs[6] = 29;
            let sp = m.regs[4];
            m.memory.write32(sp + 4, node).unwrap();
            let regs = m.regs;
            m.budget = m.steps + 6;
            assert_eq!(m.try_scene_entry(), None);
            assert_eq!(m.regs, regs);
            let mut scalar = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
            scalar.flags = m.flags;
            scalar.sub(sp, 136, 32);
            scalar.logic(0, 32);
            scalar.sub(node, 0, 32);
            m.budget += 1;
            assert_eq!(m.try_scene_entry(), Some(if node == 0 { 0x44878e } else { 0x4483f9 }));
            assert_eq!(m.flags, scalar.flags);
            assert_eq!(m.steps, m.budget);
            assert_eq!(m.regs[4], sp - 144);
            assert_eq!(m.memory.read32(sp - 144).unwrap(), 29);
            assert_eq!(m.memory.read32(sp - 140).unwrap(), 17);
            assert_eq!((m.regs[3], m.regs[6]), (0, node));
        }
    }

    #[test]
    fn cached_matrix_replays_status_only_for_identical_inputs() {
        let mut cache = None;
        let mut fpu = crate::x87::X87State::default();
        let mut profiler = crate::profiling::Profiler::default();
        let mut key = ([0u32; 32], [[[0u8; 2]; 4]; 16]);
        let result = MatrixResult::<16, 4>::evaluate(&mut cache, &mut fpu, key, &mut profiler, |state| {
            state.status = 0x4020;
            Some([1; 16])
        });
        assert_eq!(result, Some([1; 16]));
        assert_eq!(MatrixResult::<16, 4>::evaluate(&mut cache, &mut fpu, key, &mut profiler, |_| None), None);
        fpu.status = 0;
        assert_eq!(MatrixResult::<16, 4>::evaluate(&mut cache, &mut fpu, key, &mut profiler, |_| panic!()), result);
        assert_eq!(fpu.status, 0x4020);
        fpu.status = 0;
        key.0[0] = 0x8000_0000;
        assert_eq!(MatrixResult::<16, 4>::evaluate(&mut cache, &mut fpu, key, &mut profiler, |_| None), None);
    }

    #[test]
    fn linked_blocks_respect_slices_checkpoints_and_instruction_faults() {
        fn dispatch(m: &mut Machine) -> Result<Flow> {
            m.regs[0] += 1;
            loop {
                m.tick(m.pc)?;
                let next = m.pc + 1;
                if next == 105 || !m.link_block(next) { return Ok(Flow::Jump(next)); }
            }
        }
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        m.pc = 100;
        m.regs[0] = 0;
        m.budget = 4;
        assert!(matches!(m.advance_slice_to_checkpoint(dispatch, 105, 104, 2).unwrap(), Suspension::Yielded));
        assert_eq!((m.pc, m.steps, m.regs[0]), (102, 2, 1));
        for (stop, check) in [(105, 103), (104, 105)] {
            assert!(matches!(m.advance_slice_to_checkpoint(dispatch, stop, check, 9).unwrap(), Suspension::Stopped));
            assert_eq!(m.pc, stop.min(check));
        }
        m.pc = 100;
        m.budget = 5;
        assert!(m.advance_slice_to_checkpoint(dispatch, 105, 105, 9).is_err());
        assert_eq!((m.pc, m.steps), (101, 6));
    }

    #[test]
    fn byte_compare_stops_at_mismatch_and_preserves_precise_fault_and_zero_count() {
        let mut memory=Memory::default();
        memory.map(0x500000,3,crate::Permission::ReadOnly,"compare source",&[1,2,3]).unwrap();
        memory.map(0x600000,3,crate::Permission::ReadOnly,"compare destination",&[1,4,3]).unwrap();
        memory.map(0x610000,1,crate::Permission::ReadOnly,"short compare destination",&[1]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.regs[6]=0xdead0000;m.regs[7]=0xbeef0000;m.regs[1]=0;m.flags=0xad7;
        m.cmps8(true).unwrap();assert_eq!((m.regs[6],m.regs[7],m.flags),(0xdead0000,0xbeef0000,0xad7));
        m.regs[6]=0x500000;m.regs[7]=0x600000;m.regs[1]=3;m.flags=0x202;
        m.cmps8(true).unwrap();assert_eq!((m.regs[6],m.regs[7],m.regs[1]),(0x500002,0x600002,1));
        assert_eq!(m.flags&65,1);
        m.regs[6]=0x500002;m.regs[7]=0x600002;m.regs[1]=3;m.flags=0x602;
        m.cmps8(true).unwrap();assert_eq!((m.regs[6],m.regs[7],m.regs[1]),(0x500000,0x600000,1));
        assert_eq!(m.flags&0x441,0x401);
        m.regs[6]=0x500000;m.regs[7]=0x610000;m.regs[1]=3;m.flags=0x202;
        assert!(m.cmps8(true).is_err());assert_eq!((m.regs[6],m.regs[7],m.regs[1]),(0x500001,0x610001,2));
        assert_eq!(m.flags&64,64);
    }
    #[test]
    fn double_store_validates_eight_bytes_before_popping_the_fpu() {
        let mut memory=Memory::default();
        memory.map(0x600000,8,crate::Permission::ReadWrite,"double destination",&[]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.fpu.fld64(1.5f64.to_bits()).unwrap();let status=m.fpu.status;
        assert!(m.fst64(0x600001,true).is_err());assert_eq!(m.fpu.len(),1);assert_eq!(m.fpu.status,status);
        assert_eq!(m.memory.read(0x600000,8).unwrap(),&[0;8]);
        m.fst64(0x600000,true).unwrap();assert!(m.fpu.is_empty());
        assert_eq!(m.memory.read(0x600000,8).unwrap(),&1.5f64.to_bits().to_le_bytes());
    }
    #[test]
    fn word_fill_preserves_flags_direction_and_completed_iterations_on_fault() {
        let mut memory=Memory::default();
        memory.map(0x600000,4,crate::Permission::ReadWrite,"short word destination",&[]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.regs[0]=0xabcd1234;m.regs[7]=0x600000;m.regs[1]=3;m.flags=0x2d7;
        assert!(m.stosw(true).is_err());
        assert_eq!((m.regs[7],m.regs[1],m.flags),(0x600004,1,0x2d7));
        assert_eq!(m.memory.read(0x600000,4).unwrap(),&[0x34,0x12,0x34,0x12]);
        m.regs[0]=0xffee;m.regs[7]=0x600002;m.regs[1]=2;m.flags=0x6d7;
        m.stosw(true).unwrap();
        assert_eq!((m.regs[7],m.regs[1],m.flags),(0x5ffffe,0,0x6d7));
        assert_eq!(m.memory.read(0x600000,4).unwrap(),&[0xee,0xff,0xee,0xff]);
        m.regs[7]=0xdead0000;m.stosw(true).unwrap();assert_eq!(m.regs[7],0xdead0000);
    }
    #[test]
    fn signed_wide_multiply_preserves_high_half_and_defined_overflow() {
        let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
        for (a,b,high,low,overflow) in [
            (1,u32::MAX,u32::MAX,u32::MAX,false),
            (0x80000000,u32::MAX,0,0x80000000,true),
            (0x80000000,0x80000000,0x40000000,0,true),
            (0x7fffffff,2,0,0xfffffffe,true),
            (0x80000000,1,u32::MAX,0x80000000,false),
            (u32::MAX,u32::MAX,0,1,false),
        ] {
            m.regs[0]=a;m.regs[1]=0x12345678;m.regs[2]=0xdeadbeef;
            m.flags=0x602 | if overflow {0} else {0x801};
            m.imul_wide32(b);
            assert_eq!((m.regs[2],m.regs[0]),(high,low));
            assert_eq!(m.flags&0x801,if overflow {0x801} else {0});
            assert_eq!(m.flags&0x602,0x602);
            assert_eq!(m.regs[1],0x12345678);
        }
    }

    #[test]
    fn word_copy_preserves_flags_direction_zero_count_and_precise_fault_state() {
        let mut memory=Memory::default();
        memory.map(0x500000,6,crate::Permission::ReadOnly,"source",&[1,2,3,4,5,6]).unwrap();
        memory.map(0x600000,4,crate::Permission::ReadWrite,"short destination",&[]).unwrap();
        memory.map(0x610000,6,crate::Permission::ReadWrite,"reverse destination",&[]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.flags=0xad7;m.regs[6]=0xdead0000;m.regs[7]=0xbeef0000;m.regs[1]=0;
        m.movs(2,true).unwrap();
        assert_eq!((m.regs[6],m.regs[7],m.flags),(0xdead0000,0xbeef0000,0xad7));
        m.regs[6]=0x500000;m.regs[7]=0x600000;m.regs[1]=3;m.flags=0x2d7;
        assert!(m.movs(2,true).is_err());
        assert_eq!((m.regs[6],m.regs[7],m.regs[1],m.flags),(0x500004,0x600004,1,0x2d7));
        assert_eq!(m.memory.read(0x600000,4).unwrap(),&[1,2,3,4]);
        m.regs[6]=0x500004;m.regs[7]=0x610004;m.regs[1]=3;m.flags=0x6d7;
        m.movs(2,true).unwrap();
        assert_eq!(m.memory.read(0x610000,6).unwrap(),&[1,2,3,4,5,6]);
        assert_eq!((m.regs[6],m.regs[7],m.regs[1],m.flags),(0x4ffffe,0x60fffe,0,0x6d7));
    }
    #[test]
    fn repeated_compare_zero_count_and_fault_keep_precise_completed_iteration_state() {
        let mut memory = Memory::default();
        memory
            .map(
                0x500000,
                4,
                crate::Permission::ReadOnly,
                "source",
                &7u32.to_le_bytes(),
            )
            .unwrap();
        memory
            .map(
                0x600000,
                4,
                crate::Permission::ReadOnly,
                "destination",
                &7u32.to_le_bytes(),
            )
            .unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        m.regs[6] = 0xdead0000;
        m.regs[7] = 0xbeef0000;
        m.regs[1] = 0;
        m.flags = 0xad7;
        m.cmps32(true).unwrap();
        assert_eq!(m.flags, 0xad7);
        assert_eq!(m.regs[6], 0xdead0000);
        m.regs[6] = 0x500000;
        m.regs[7] = 0x600000;
        m.regs[1] = 2;
        m.flags = 0x202;
        assert!(m.cmps32(true).is_err());
        assert_eq!(m.regs[6], 0x500004);
        assert_eq!(m.regs[7], 0x600004);
        assert_eq!(m.regs[1], 1);
        assert_eq!(m.flags & 0x8d5, 0x44); // Final completed subtraction:7-7.
    }
    #[test]
    fn fixed_global_allocation_free_and_double_free_are_checked() {
        let imports = [("GlobalAlloc", 0x20000000), ("GlobalFree", 0x20000010)]
            .into_iter()
            .map(|(name, stub)| Import {
                stub,
                slot: 0,
                library: "KERNEL32.dll".into(),
                name: Some(name.into()),
                ordinal: None,
            })
            .collect();
        let mut m = Machine::from_image(Memory::default(), imports, b"", false).unwrap();
        let dispatch =
            |_: &mut Machine| -> Result<Flow> { Err("Unexpected compiled dispatch".into()) };
        m.pc = 0x20000000;
        m.memory.write32(INITIAL_SP, 0x40404040).unwrap();
        m.memory.write32(INITIAL_SP + 4, 0x40).unwrap();
        m.memory.write32(INITIAL_SP + 8, 8).unwrap();
        assert!(matches!(
            m.advance(dispatch, 0x40404040).unwrap(),
            Suspension::Stopped
        ));
        let pointer = m.regs[0];
        assert_eq!(m.memory.read(pointer, 8).unwrap(), [0; 8]);
        m.pc = 0x20000010;
        m.regs[4] = INITIAL_SP;
        m.memory.write32(INITIAL_SP + 4, pointer).unwrap();
        assert!(matches!(
            m.advance(dispatch, 0x40404040).unwrap(),
            Suspension::Stopped
        ));
        assert_eq!(m.regs[0], 0);
        assert!(m.memory.read8(pointer).is_err());
        m.pc = 0x20000010;
        m.regs[4] = INITIAL_SP;
        assert!(m.advance(dispatch, 0x40404040).is_err());
    }
    #[test]
    fn bounded_release_checks_lifetime_and_keeps_other_allocations_live() {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let first = m.allocate(72).unwrap();
        let second = m.allocate(8).unwrap();
        m.memory.write32(first, 0x1234).unwrap();
        m.memory.write32(second, 0x5678).unwrap();
        assert!(m.release(first + 1).is_err());
        assert_eq!(m.memory.read32(first).unwrap(), 0x1234);
        m.release(first).unwrap();
        assert!(m.memory.read32(first).is_err());
        assert!(m.memory.write32(first, 0).is_err());
        assert!(m.release(first).is_err());
        assert_eq!(m.memory.read32(second).unwrap(), 0x5678);
        m.release(0).unwrap();
        assert_eq!(m.report().released_allocations, vec![first]);
    }
    #[test]
    fn scene_heap_grows_on_demand_and_preserves_quarantine() {
        let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
        m.memory.map(HEAP_BASE+HEAP_SIZE,16,Permission::ReadOnly,"own heap boundary canary",&[0x5a;16]).unwrap();
        let first=m.allocate(40*1024*1024).unwrap();
        assert_eq!(first,HEAP_BASE);assert_eq!(first&15,0);
        m.memory.write32(first,0x12345678).unwrap();
        m.memory.write32(first+40*1024*1024-4,0x87654321).unwrap();
        let second=m.allocate(HEAP_SIZE-40*1024*1024).unwrap();
        assert_eq!(second,first+40*1024*1024);
        m.memory.write32(second,0xabcddcba).unwrap();
        m.memory.write8(HEAP_BASE+HEAP_SIZE-1,0x7e).unwrap();
        assert_eq!(m.memory.read32(first).unwrap(),0x12345678);
        assert_eq!(m.memory.read32(second-4).unwrap(),0x87654321);
        let overflow = m.allocate(16).unwrap();
        assert_eq!(overflow, HEAP_OVERFLOW_BASE);
        m.memory.write32(overflow, 0xfeedbeef).unwrap();
        let before = (m.heap_next, m.heap_end, m.memory.mapped_bytes());
        assert!(m.allocate(0x80000000).unwrap_err().contains("Guest heap exhausted"));
        assert!(m.allocate(u32::MAX).is_err());
        assert_eq!((m.heap_next, m.heap_end, m.memory.mapped_bytes()), before);
        m.release(overflow).unwrap();
        assert!(m.memory.read8(overflow).is_err());
        assert_eq!(m.allocate(16).unwrap(), overflow);
        assert_eq!(m.memory.read32(overflow).unwrap(), 0xfeedbeef);
        m.release(first).unwrap();assert!(m.memory.read8(first).is_err());
        assert_eq!(m.allocate(40*1024*1024).unwrap(),first);
        assert_eq!(m.memory.read32(first).unwrap(),0x12345678);
        assert_eq!(m.memory.read32(second).unwrap(),0xabcddcba);
        assert_eq!(m.memory.read8(HEAP_BASE+HEAP_SIZE-1).unwrap(),0x7e);
        assert_eq!(m.memory.read(HEAP_BASE+HEAP_SIZE,16).unwrap(),[0x5a;16]);
        assert!(m.memory.mapped_bytes()<128*1024*1024);
    }
    #[test]
    fn released_heap_blocks_split_coalesce_and_use_current_lifetime_sizes() {
        let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
        let a=m.allocate(32).unwrap();let b=m.allocate(64).unwrap();let c=m.allocate(32).unwrap();
        m.memory.write32(c,0x12345678).unwrap();
        m.release(b).unwrap();m.release(a).unwrap();
        assert_eq!(m.free_heap.get(&a),Some(&96));assert!(m.release(b).is_err());
        let reused=m.allocate(80).unwrap();assert_eq!(reused,a);
        assert_eq!(m.free_heap.get(&(a+80)),Some(&16));
        assert!(m.memory.read8(a+79).is_ok());assert!(m.memory.read8(a+80).is_err());
        assert!(m.release(b).is_err()); // Old base is now interior to a live allocation.
        m.release(reused).unwrap();assert!(m.memory.read8(a+79).is_err());
        assert_eq!(m.free_heap.get(&a),Some(&96));
        assert_eq!(m.allocate(96).unwrap(),a);assert_eq!(m.active_allocations.get(&a),Some(&96));
        assert_eq!(m.memory.read32(c).unwrap(),0x12345678);
        m.release(c).unwrap();m.release(a).unwrap();assert_eq!(m.free_heap.get(&a),Some(&128));
        let mut high_water=m.heap_next;
        for _ in 0..10000 {let p=m.allocate(16384).unwrap();m.release(p).unwrap();high_water=high_water.max(m.heap_next);}
        assert!(high_water<HEAP_BASE+32768);assert!(m.heap_reuses>=10000);
    }
    #[cfg(feature = "online-experiment")]
    #[test]
    fn online_heap_padding_preserves_requested_bytes_and_released_lifetimes() {
        let mut machine = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let first = machine.allocate(50).unwrap();
        let second = machine.allocate(17).unwrap();
        machine.memory.write(first, &[0x55; 64]).unwrap();
        machine.memory.write(second, &[0x66; 32]).unwrap();
        machine.release(second).unwrap();
        assert_eq!(machine.clear_online_heap_padding().unwrap(), 14);
        assert_eq!(machine.memory.read(first, 50).unwrap(), &[0x55; 50]);
        assert_eq!(machine.memory.read(first + 50, 14).unwrap(), &[0; 14]);
        assert!(machine.memory.read(second, 1).is_err());
        assert_eq!(machine.clear_online_heap_padding().unwrap(), 0);
    }

    #[test]
    fn global_zero_init_is_applied_again_when_a_freed_block_is_reused() {
        let imports=vec![Import{stub:0x20000000,slot:0,library:"KERNEL32.dll".into(),name:Some("GlobalAlloc".into()),ordinal:None}];
        let mut m=Machine::from_image(Memory::default(),imports,b"",false).unwrap();
        let first=m.allocate(16).unwrap();m.memory.write32(first,0xdeadbeef).unwrap();m.release(first).unwrap();
        m.pc=0x20000000;m.memory.write32(INITIAL_SP,0x40404040).unwrap();
        m.memory.write32(INITIAL_SP+4,0x40).unwrap();m.memory.write32(INITIAL_SP+8,16).unwrap();
        m.advance(|_|Err("No compiled call expected".into()),0x40404040).unwrap();
        assert_eq!(m.regs[0],first);assert_eq!(m.memory.read(first,16).unwrap(),[0;16]);
        assert_eq!(m.regs[4],INITIAL_SP+12);assert!(m.global_allocations.contains(&first));
    }
    #[test]
    fn global_handle_ownership_does_not_survive_a_different_allocation_lifetime() {
        let imports=vec![Import{stub:0x20000000,slot:0,library:"KERNEL32.dll".into(),name:Some("GlobalFree".into()),ordinal:None}];
        let mut m=Machine::from_image(Memory::default(),imports,b"",false).unwrap();
        let old=m.allocate(16).unwrap();m.global_allocations.insert(old);m.release(old).unwrap();
        assert!(!m.global_allocations.contains(&old));assert_eq!(m.allocate(16).unwrap(),old);
        m.pc=0x20000000;m.memory.write32(INITIAL_SP,0x40404040).unwrap();m.memory.write32(INITIAL_SP+4,old).unwrap();
        assert!(m.advance(|_|Err("No compiled call expected".into()),0x40404040).is_err());
        assert_eq!(m.active_allocations.get(&old),Some(&16));assert!(m.memory.read32(old).is_ok());
    }
    #[test]
    fn division_faults_leave_registers_and_flags_unchanged() {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        m.regs[0] = 0;
        m.regs[2] = 1;
        let before = (m.regs, m.flags);
        assert!(m.div32(1, false).is_err());
        assert_eq!((m.regs, m.flags), before);
        assert!(m.div32(0, false).is_err());
        assert_eq!((m.regs, m.flags), before);
        m.regs[0] = 0;
        m.regs[2] = 0x80000000;
        let before = (m.regs, m.flags);
        assert!(m.div32(u32::MAX, true).is_err());
        assert_eq!((m.regs, m.flags), before);
        m.regs[0] = u32::MAX;
        m.regs[2] = 0x12345678;
        m.div32(0x7fffffff, true).unwrap();
        assert_eq!((m.regs[0], m.regs[2]), (0x2468acf2, 0x2468acf1));
    }
    fn synthetic_callback(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        if m.pc != 0x401000 {
            return Err("Unknown synthetic target".into());
        }
        // A callback may use the FPU; the interrupted caller's state must survive.
        m.fpu.control = 0x0f7f;
        m.fpu.fild32(1)?;
        m.fpu.fidiv32(3)?;
        m.fpu.fstp32()?;
        let sp = m.regs[4];
        let value = m
            .memory
            .read32(sp + 4)?
            .wrapping_add(m.memory.read32(sp + 8)?);
        m.memory.write32(STACK_BASE, value)?;
        m.regs[0] = value;
        Ok(Flow::Return(8))
    }
    #[test]
    fn suspended_service_allows_nested_callback_and_restores_interrupted_frame() {
        let import = Import {
            stub: 0x20000000,
            slot: 0,
            library: "WINMM.dll".into(),
            name: Some("timeGetTime".into()),
            ordinal: None,
        };
        let mut m = Machine::from_image(Memory::default(), vec![import], b"", false).unwrap();
        m.pc = 0x20000000;
        m.memory.write32(INITIAL_SP, 0x40404040).unwrap();
        let Suspension::Service(pending) = m.advance(synthetic_callback, 0x40404040).unwrap()
        else {
            panic!("Expected suspended service")
        };
        let original = (m.regs, m.flags, m.pc, m.fs_base);
        m.fpu.control = 0x027f;
        m.fpu.fild32(42).unwrap();
        let original_fpu = (
            m.fpu.control,
            m.fpu.status,
            m.fpu.top_bits().unwrap(),
            m.fpu.len(),
        );
        let outer = m.begin_callback(0x401000, &[17, 25]).unwrap();
        let inner_state = (m.regs, m.pc);
        let inner = m.begin_callback(0x401000, &[u32::MAX, 2]).unwrap();
        m.advance(synthetic_callback, CALLBACK_RETURN).unwrap();
        assert_eq!(m.end_callback(inner, true).unwrap(), 1);
        assert_eq!((m.regs, m.pc), inner_state);
        m.advance(synthetic_callback, CALLBACK_RETURN).unwrap();
        assert_eq!(m.end_callback(outer, true).unwrap(), 42);
        assert_eq!((m.regs, m.flags, m.pc, m.fs_base), original);
        assert_eq!(
            (
                m.fpu.control,
                m.fpu.status,
                m.fpu.top_bits().unwrap(),
                m.fpu.len()
            ),
            original_fpu
        );
        assert_eq!(m.memory.read32(STACK_BASE).unwrap(), 42);
        m.complete_service(pending, crate::services::Reply::value(123))
            .unwrap();
        assert_eq!(m.pc, 0x40404040);
        assert_eq!(m.regs[4], INITIAL_SP + 4);
        assert_eq!(m.regs[0], 123);
    }
    #[test]
    fn callback_faults_restore_cpu_and_service_patches_are_validated_together() {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let before = (m.regs, m.pc, m.flags);
        let saved = m.begin_callback(0xdead0000, &[1, 2]).unwrap();
        assert!(m.advance(synthetic_callback, CALLBACK_RETURN).is_err());
        m.end_callback(saved, false).unwrap();
        assert_eq!((m.regs, m.pc, m.flags), before);
        let saved = m.begin_callback(0x401000, &[1, 2]).unwrap();
        assert!(m
            .end_callback(saved, true)
            .unwrap_err()
            .contains("balanced"));
        assert_eq!((m.regs, m.pc, m.flags), before);
        let pending = PendingService {
            request: crate::Request::TimeGetTime,
            pc: m.pc,
            sp: m.regs[4],
            return_to: 0x1234,
            cleanup: 0,
        };
        let reply = crate::services::Reply {
            value: 1,
            last_error: None,
            writes: vec![
                crate::services::Write {
                    address: STACK_BASE,
                    bytes: vec![9],
                },
                crate::services::Write {
                    address: 0x1234,
                    bytes: vec![9],
                },
            ],
        };
        assert!(m.complete_service(pending, reply).is_err());
        assert_eq!(m.memory.read8(STACK_BASE).unwrap(), 0);
        assert_eq!((m.regs, m.pc, m.flags), before);
    }
    #[test]
    fn arithmetic_boundaries_and_inc_carry() {
        let mut memory = Memory::default();
        memory
            .map(
                0x400000,
                0x22B0000,
                Permission::ReadWrite,
                "synthetic image",
                &[],
            )
            .unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        assert_eq!(m.add(u32::MAX, 1, 32), 0);
        assert_eq!(m.flags & 0x8d5, 0x55);
        assert_eq!(m.sub(0x80000000, 1, 32), 0x7fffffff);
        assert_ne!(m.flags & 2048, 0);
        m.flags |= 1;
        assert_eq!(m.inc(0xff, 8), 0);
        assert_eq!(m.flags & 1, 1);
    }
}

#[cfg(test)]mod conversion_frame_tests{
 use super::*;
 #[test]
 fn fused_truncate_call_matches_push_callee_return() {
     for value in [-500.75f32,-1.,0.,1.5,10000.125] {
         for alignment in [0,4,8,12] {
             let (mut a,mut b)=(Machine::from_image(Memory::default(),vec![],b"",false).unwrap(),Machine::from_image(Memory::default(),vec![],b"",false).unwrap());
             for m in [&mut a,&mut b] {
                 m.regs=[0x12345678;8];m.regs[4]=INITIAL_SP-alignment;
                 m.flags=0xad7;m.steps=1;m.budget=17;m.slice_left=1;
                 m.fpu.fld32(value.to_bits()).unwrap();
             }
             b.push32(0x401234).unwrap();b.slice_left-=1;
             assert_eq!(b.try_truncate_return(),Some(0x401234));
             assert!(a.try_truncate_call(0x401234));
             assert_eq!((a.regs,a.flags,a.pc,a.steps,a.slice_left,a.fpu.status),(b.regs,b.flags,b.pc,b.steps,b.slice_left,b.fpu.status));
             assert_eq!(a.memory.read(INITIAL_SP-alignment-20,20),b.memory.read(INITIAL_SP-alignment-20,20));
         }
     }
     let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
     m.fpu.fld32(1.5f32.to_bits()).unwrap();m.slice_left=1;m.budget=16;m.slice_checkpoint=0x47010c;
     assert!(!m.try_truncate_call(0x401234));assert_eq!(m.fpu.len(),1);assert_eq!(m.steps,0);
 }
 #[test]
 #[ignore = "isolated CPU throughput"]
 fn bench_fused_truncate_call() {
     use std::hint::black_box;
     let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
     for fast in [false,true,true,false] {
         let start=std::time::Instant::now();
         for i in 0..500_000 {
             m.steps=0;m.budget=16;m.slice_left=1;m.fpu.fld32((i as f32*0.317-20000.).to_bits()).unwrap();
             let m=black_box(&mut m);
             if fast {assert!(m.try_truncate_call(0x401234));}
             else {m.push32(0x401234).unwrap();m.slice_left-=1;assert_eq!(m.try_truncate_return(),Some(0x401234));}
         }
         eprintln!("conversion CALL fused={fast} ns={:.2}",start.elapsed().as_nanos() as f64/500_000.0);
     }
 }
 #[test]fn truncate_frame_retains_guard_failures_control_words_and_saved_bp(){
  let mut memory=Memory::default();memory.map(0x2000,32,Permission::ReadOnly,"read only frame",&[]).unwrap();let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();let pcs=[0x470132;16];
  for scenario in 0..7{
   m.regs=[0x12345678;8];m.regs[4]=INITIAL_SP;m.flags=0xad7;m.pc=0x47010c;m.steps=0;m.budget=u64::MAX;m.fpu=Default::default();m.fpu.control=0x027f;m.fpu.fld32(1.5f32.to_bits()).unwrap();m.memory.write(INITIAL_SP-16,&[0x5a;16]).unwrap();
   match scenario{0=>m.budget=15,1=>m.regs[4]=8,2=>m.regs[4]=0x2010,3=>m.memory.release_range(INITIAL_SP-2,2).unwrap(),4=>{m.fpu.control=0x025f;m.fpu.status|=0x20;},5=>m.fpu=Default::default(),6=>{},_=>unreachable!()}
   let before=(m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len());let hit=m.try_truncate_i64_frame(&pcs).unwrap();
   if scenario==6{assert!(hit);let b=m.memory.read(INITIAL_SP-16,16).unwrap();assert_eq!(&b[..8],&1u64.to_le_bytes());assert_eq!(&b[8..10],&0x0e7fu16.to_le_bytes());assert_eq!(&b[10..12],&0x027fu16.to_le_bytes());assert_eq!(&b[12..],&0x12345678u32.to_le_bytes());assert_eq!((m.regs[4],m.regs[5],m.regs[0],m.regs[2],m.fpu.control,m.fpu.len(),m.steps),(INITIAL_SP,0x12345678,1,0,0x027f,0,16));}
   else{assert!(!hit,"scenario{scenario}");assert_eq!((m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len()),before);}
   if scenario==3{m.memory.reactivate_range(INITIAL_SP-2,2).unwrap();}
  }
 }
}

#[cfg(test)]mod vertex_depth_machine_tests{
 use super::*;
 #[test]
 fn object_span_matches_ordered_vertex_blocks() {
    fn fixture(control:u16) -> Machine {
        let mut mem=Memory::default();
        for (addr,len) in [(0x1000,512),(4694656,56),(8429224,8),(10670164,4),(10695488,4)] {
            mem.map(addr,len,Permission::ReadWrite,"geometry",&[]).unwrap();
        }
        let mut m=Machine::from_image(mem,vec![],b"",false).unwrap();
        m.regs[1]=0x1100;
        m.regs[2]=0x1080;
        m.regs[6]=4;
        m.slice_left=11;
        m.budget=312;
        m.fpu.control=control;
        m.flags=0xad7;
        for (a,v) in [(10695488,0x1000),(4694656,3f32.to_bits()),(4694708,1f32.to_bits()),
            (8429224,240),(8429228,320),(10670164,256)] { m.memory.write32(a,v).unwrap(); }
        for i in 0..15 { m.memory.write32(0x1000+4*i,1f32.to_bits()).unwrap(); }
        for i in 0..4 {
            m.memory.write32(0x1080+i*32,(i as f32*1.21).to_bits()).unwrap();
            m.memory.write32(0x1084+i*32,0.125f32.to_bits()).unwrap();
        }
        m
    }
    let plan=[[[20,1],[24,2],[0,16]],[[21,1],[17,0],[25,2]],[[22,1],[18,0],[26,2]]];
    for control in [0x007f,0x027f,0x037f,0x077f,0x0b7f,0x0f7f] {
        let mut a=fixture(control);
        let mut b=fixture(control);
        b.slice_checkpoint=0x40f825;
        assert_eq!(b.try_vertex_group(),None);
        b.slice_checkpoint=0;
        assert_eq!(b.try_vertex_group(),Some(0x40f8ad));
        // Reuse the exact cached entry in a fresh machine. A live color must
        // survive the XYZ write even when object locations match.
        let mut again = fixture(control);
        std::mem::swap(&mut again.projected_quads, &mut b.projected_quads);
        again.memory.write32(0x1110,0x12345678).unwrap();
        assert_eq!(again.try_vertex_group(),Some(0x40f8ad));
        assert_eq!(again.memory.read32(0x1110).unwrap(),0x12345678);
        assert_eq!((again.regs,again.steps,again.flags,again.fpu.status),
                   (b.regs,b.steps,b.flags,b.fpu.status));
        for i in 0..4 {
            assert_eq!(again.memory.read(0x1100+i*32,12).unwrap(),b.memory.read(0x1100+i*32,12).unwrap());
        }
        for _ in 0..4 {
            assert!(a.try_vertex_depth32(&[0;35],&plan,10695488,4694656).unwrap());
            let clipped=a.flags&64==0;
            let depth=a.memory.read32(if clipped {4694708} else {a.regs[1]+8}).unwrap();
            a.fpu.fld32(depth).unwrap();
            a.steps+=1+u64::from(clipped);
            assert!(a.try_project_translated32(8429224,10670164,10695488));
            a.tick(0x40f8a7).unwrap();
        }
        assert_eq!((a.regs,a.flags,a.steps,a.pc,a.fpu.status),(b.regs,b.flags,b.steps,b.pc,b.fpu.status));
        assert_eq!(a.memory.read(0x1100,128).unwrap(),b.memory.read(0x1100,128).unwrap());
        assert_eq!(b.slice_left,0);
    }
 }
 #[test]fn vertex_batch_guards_aliases_quarantine_budget_and_metadata_without_effects(){
  let mut memory=Memory::default();memory.map(0x1000,512,Permission::ReadWrite,"parameters",&[]).unwrap();let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();let pcs=[0x40f818;35];
  let plan=[[[16,0],[17,1],[18,2]],[[20,0],[21,1],[22,2]],[[24,0],[25,1],[26,2]]];
  for scenario in 0..12{
   m.regs=[7;8];m.regs[1]=0x10c0;m.regs[2]=0x1080;m.flags=0xad7;m.pc=0x40f7b5;m.steps=0;m.budget=u64::MAX;m.fpu=Default::default();m.fpu.status=0x6f20;
   for i in 0..128{m.memory.write32(0x1000+i*4,1f32.to_bits()).unwrap();}m.memory.write32(0x11f0,0x1000).unwrap();
   let mut candidate=plan;
   match scenario{0=>m.budget=34,1=>m.regs[1]=m.regs[2],2=>m.regs[1]=0x1000,3=>m.regs[1]=0x11f0,4=>m.regs[1]=0x11f4,5=>m.memory.write32(0x11f4,0x7fc12345).unwrap(),6=>m.regs[2]=0xfffffff0,7=>m.memory.write32(0x11f0,0xfffffff0).unwrap(),8=>m.memory.release_range(0x1084,4).unwrap(),9=>m.fpu.fild32(7).unwrap(),10=>candidate[2][2][1]=31,11=>{},_=>unreachable!()}
   let before=(m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics());let output=m.memory.read(0x10c0,12).unwrap().to_vec();
   let hit=m.try_vertex_depth32(&pcs,&candidate,0x11f0,0x11f4).unwrap();
   if scenario==11{assert!(hit);assert_eq!((m.steps,m.pc,m.fpu.status,m.fpu.len()),(35,pcs[34],0x2820,0));assert_eq!(m.regs[0],0x2820);assert_eq!(m.memory.read32(0x10c0).unwrap(),3f32.to_bits());assert_eq!(m.memory.read32(0x10c8).unwrap(),4f32.to_bits());}
   else{assert!(!hit,"scenario{scenario}");assert_eq!((m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics()),before);assert_eq!(m.memory.read(0x10c0,12).unwrap(),output);}
   if scenario==8{m.memory.reactivate_range(0x1084,4).unwrap();}
  }
 }
}

#[cfg(test)]mod projection_offset_machine_tests{
 use super::*;
 #[test]fn offset_kernel_preserves_failed_guards_and_post_store_pointer_reload(){
  let mut memory=Memory::default();memory.map(0x1000,256,Permission::ReadWrite,"parameters",&[]).unwrap();memory.map(0x2000,4,Permission::ReadOnly,"readonly coordinate",&3f32.to_le_bytes()).unwrap();let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();let pcs=[0x40f866;10];
  for scenario in 0..10{
   m.regs=[7;8];m.flags=0xad7;m.pc=0x40f866;m.steps=0;m.budget=u64::MAX;m.fpu=Default::default();m.fpu.status=0x6f20;
   for(i,value)in[1,2f32.to_bits(),2f32.to_bits(),4,3f32.to_bits()].into_iter().enumerate(){m.memory.write32(0x1000+i as u32*4,value).unwrap();}
   let mut coordinate=0x1010;let mut reload=Some(coordinate);
   match scenario{0=>m.budget=9,1=>reload=Some(0xfffffff0),2=>coordinate=0x2000,3=>m.memory.release_range(0x1004,4).unwrap(),4=>m.fpu.fild32(7).unwrap(),5=>m.fpu.control=0x035f,6=>m.memory.write32(0x1008,0).unwrap(),7=>m.memory.write32(0x1004,0x7f800000).unwrap(),8=>m.memory.write32(0x1008,1).unwrap(),9=>{},_=>unreachable!()}
   let before=(m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len());
   let hit=m.try_project_offset32(&pcs,0x1000,0x1004,0x1008,0x100c,coordinate,reload).unwrap();
   if scenario==9{assert!(hit);assert_eq!(m.memory.read32(0x1010).unwrap(),6f32.to_bits());assert_eq!(m.regs[0],6f32.to_bits());assert_eq!((m.steps,m.pc,m.flags,m.fpu.status,m.fpu.len()),(10,pcs[9],0xad7,0x6d20,0));}
   else{assert!(!hit,"scenario{scenario}");assert_eq!((m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len()),before);assert_eq!(m.memory.read32(0x1010).unwrap(),3f32.to_bits());}
   if scenario==3{m.memory.reactivate_range(0x1004,4).unwrap();}
  }
 }
}

#[cfg(test)]mod matrix_batch_tests{
 use super::*;
 #[test]fn affine_batch_keeps_padding_and_rejects_unsafe_or_partial_cases(){
  let mut memory=Memory::default();memory.map(0x1000,256,Permission::ReadWrite,"matrices",&[]).unwrap();memory.map(0x2000,64,Permission::ReadOnly,"read only",&[]).unwrap();
  let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();let pcs=std::array::from_fn(|i|0x410590+i as u32);let plan=[[[0,16],[1,17],[2,18]];9];
  for scenario in 0..11{
   m.fpu=Default::default();m.regs=[7;8];m.regs[4]=INITIAL_SP;m.pc=0x410590;m.steps=0;m.budget=u64::MAX;m.flags=0xad7;
   for i in 0..64{m.memory.write32(0x1000+i*4,1f32.to_bits()).unwrap();}
   for(i,value)in[0x1080,0x1000,0x1040].into_iter().enumerate(){m.memory.write32(INITIAL_SP+4+i as u32*4,value).unwrap();}
   let mut candidate_plan=plan;
   match scenario{0=>m.budget=84,1=>m.memory.write32(INITIAL_SP+4,0x1000).unwrap(),2=>m.memory.write32(INITIAL_SP+8,0xfffffff0).unwrap(),3=>m.memory.write32(INITIAL_SP+4,0x2000).unwrap(),4=>m.memory.release_range(0x1010,4).unwrap(),5=>m.memory.write32(0x1000,0x7f800000).unwrap(),6=>candidate_plan[8][2][1]=31,7=>{m.fpu.control=0x037e;m.fpu.status=1;},8=>m.fpu.fild32(1).unwrap(),9=>m.memory.write32(INITIAL_SP+4,0xfffffff0).unwrap(),10=>{},_=>unreachable!()}
   let before=(m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics());let output=m.memory.read(0x1080,64).unwrap().to_vec();
   let hit=m.try_affine3x3_products32(&pcs,&candidate_plan).unwrap();
   if scenario==10{
    assert!(hit);assert_eq!((m.steps,m.pc),(85,pcs[84]));
    for i in 0..16{let expected=if i<11&&i%4!=3{3f32.to_bits()}else{1f32.to_bits()};assert_eq!(m.memory.read32(0x1080+i*4).unwrap(),expected);}
   }else{
    assert!(!hit,"scenario{scenario}");assert_eq!((m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics()),before);assert_eq!(m.memory.read(0x1080,64).unwrap(),output);
   }
   if scenario==4{m.memory.reactivate_range(0x1010,4).unwrap();}
  }
 }
 #[test]
 fn matrix_words_are_committed_in_plan_order_with_unaligned_output() {
     let mut mem = Memory::default();
     mem.map(0x1000, 256, Permission::ReadWrite, "transforms", &[0x55; 256]).unwrap();
     let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
     m.regs[4] = INITIAL_SP;
     m.budget = 196;
     for (i, v) in [0x1081, 0x1000, 0x1040].into_iter().enumerate() {
         m.memory.write32(INITIAL_SP + 4 + i as u32 * 4, v).unwrap();
     }
     for i in 0..16 {
         m.memory.write32(0x1000 + i * 4, (i as f32 + 1.0).to_bits()).unwrap();
         m.memory.write32(0x1040 + i * 4, if i % 5 == 0 { 1f32.to_bits() } else { 0 }).unwrap();
     }
     let plan = std::array::from_fn(|i| std::array::from_fn(|j| {
         [(i / 4 * 4 + j) as u8, (16 + j * 4 + i % 4) as u8]
     }));
     assert!(m.try_matrix4x4_products32(&[0x4103e3; 196], &plan).unwrap());
     assert_eq!(m.memory.read(0x1081, 64).unwrap(), m.memory.read(0x1000, 64).unwrap());
     assert_eq!((m.memory.read8(0x1080).unwrap(), m.memory.read8(0x10c1).unwrap()), (0x55, 0x55));
     assert_eq!((m.steps, m.pc, m.dot_statistics()), (196, 0x4103e3, [16, 16]));
 }
 #[test]fn matrix_batch_rejects_unsafe_or_partial_cases_without_virtual_effects(){
  let mut memory=Memory::default();memory.map(0x1000,256,Permission::ReadWrite,"matrices",&[]).unwrap();memory.map(0x2000,64,Permission::ReadOnly,"read only",&[]).unwrap();
  let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();let pcs=std::array::from_fn(|i|0x410000+i as u32);let plan=[[[0,16],[1,17],[2,18],[3,19]];16];
  for scenario in 0..10{
   m.fpu=Default::default();m.regs=[7;8];m.regs[4]=INITIAL_SP;m.pc=0x410000;m.steps=0;m.budget=u64::MAX;m.flags=0xad7;
   for i in 0..64{m.memory.write32(0x1000+i*4,1f32.to_bits()).unwrap();}
   for(i,value)in[0x1080,0x1000,0x1040].into_iter().enumerate(){m.memory.write32(INITIAL_SP+4+i as u32*4,value).unwrap();}
   let mut candidate_plan=plan;
   match scenario{0=>m.budget=195,1=>m.memory.write32(INITIAL_SP+4,0x1000).unwrap(),2=>m.memory.write32(INITIAL_SP+8,0xfffffff0).unwrap(),3=>m.memory.write32(INITIAL_SP+4,0x2000).unwrap(),4=>m.memory.release_range(0x1010,4).unwrap(),5=>m.memory.write32(0x1000,0x7f800000).unwrap(),6=>candidate_plan[15][3][1]=32,7=>{m.fpu.control=0x037e;m.fpu.status=1;},8=>m.fpu.fild32(1).unwrap(),9=>m.memory.write32(INITIAL_SP+4,0xfffffff0).unwrap(),_=>unreachable!()}
   let before=(m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics());let output=m.memory.read(0x1080,64).unwrap().to_vec();
   assert!(!m.try_matrix4x4_products32(&pcs,&candidate_plan).unwrap(),"scenario{scenario}");
   assert_eq!((m.regs,m.flags,m.pc,m.steps,m.fpu.control,m.fpu.status,m.fpu.len(),m.dot_statistics()),before);assert_eq!(m.memory.read(0x1080,64).unwrap(),output);
   if scenario==4{m.memory.reactivate_range(0x1010,4).unwrap();}
  }
 }
}

#[cfg(test)]mod dot_machine_tests{
    use super::*;
    fn scalar(m:&mut Machine,pcs:&[u32],terms:&[[Option<u32>;2]],destination:u32)->Result<()>{
        let mut index=0;
        for(n,pair)in terms.iter().enumerate(){
            for(j,a)in pair.iter().enumerate(){m.tick(pcs[index])?;index+=1;let v=match a{Some(a)=>m.memory.read32(*a)?,None=>0x3f800000};if j==0{m.fpu.fld32(v)?;}else{m.fpu.multiply32(v)?;}}
            if n>0{m.tick(pcs[index])?;index+=1;m.fpu.binary_register(1,0,crate::x87::Binary::Add,false,true)?;}
        }
        m.tick(pcs[index])?;m.fstp32(destination)
    }
    fn make()->Machine{let mut mem=Memory::default();mem.map(0x1000,256,Permission::ReadWrite,"input",&[]).unwrap();mem.map(0x2000,16,Permission::ReadWrite,"output",&[]).unwrap();mem.map(0x3000,16,Permission::ReadOnly,"readonly output",&[]).unwrap();Machine::from_image(mem,vec![],b"",false).unwrap()}
    fn stack(f:&crate::x87::X87State)->Vec<u128>{let mut f=f.clone();f.control|=0x3f;let mut out=vec![];while !f.is_empty(){out.push(f.top_bits().unwrap());f.discard_top().unwrap();}out}
    #[test]fn expression_fast_path_preserves_budget_faults_aliasing_and_fallback_effects(){
        let mut old=make();let mut new=make();let mut cases=0;let mut hits=0;
        for n in 2..=4{for scenario in 0..10{for budget in 0..=14{
            let mut terms=vec![];for i in 0..n{terms.push([Some(0x1000+i as u32*8),Some(0x1004+i as u32*8)]);}
            let destination=match scenario{1=>0x1000,2=>0x3000,3=>0xdeadbeef,_=>0x2000};
            if scenario==4{terms[n-1][1]=Some(0x10ff);}if scenario==5{terms[n-1][1]=Some(0x1020);}
            let pcs:Vec<_>=(0..n*3).map(|i|0x600000+i as u32*4).collect();
            for m in[&mut old,&mut new]{m.regs=[0xa1b2c3d4;8];m.flags=0xad7;m.pc=0x5ffff0;m.steps=0;m.budget=budget;m.fpu=Default::default();m.fpu.control=if scenario==7{0x035f}else{0x027f};
                for i in 0..16{m.memory.write32(0x1000+i*4,(i as f32*0.5-3.0).to_bits()).unwrap();}m.memory.write32(0x2000,0xabcdef01).unwrap();
                if scenario==5{m.memory.release_range(0x1020,4).unwrap();}if scenario==6{m.fpu.fild32(7).unwrap();}if scenario==8{m.memory.write32(0x1000,0x7f800000).unwrap();}if scenario==9{m.memory.write32(0x1000,1).unwrap();}
            }
            let expected=scalar(&mut old,&pcs,&terms,destination);let actual=match new.try_dot32(&pcs,&terms,destination){Ok(true)=>{hits+=1;Ok(())},Ok(false)=>scalar(&mut new,&pcs,&terms,destination),Err(e)=>Err(e)};
            assert_eq!(actual,expected,"scenario{scenario} budget{budget} terms{n}");assert_eq!((new.regs,new.flags,new.pc,new.steps,new.fpu.control,new.fpu.status),(old.regs,old.flags,old.pc,old.steps,old.fpu.control,old.fpu.status));assert_eq!(stack(&new.fpu),stack(&old.fpu));
            if scenario==5{new.memory.reactivate_range(0x1020,4).unwrap();old.memory.reactivate_range(0x1020,4).unwrap();}
            for(base,len)in[(0x1000,256),(0x2000,16),(0x3000,16)]{assert_eq!(new.memory.read(base,len).unwrap(),old.memory.read(base,len).unwrap());}cases+=1;
        }}}assert_eq!(cases,450);assert!(hits>0);
    }
}

#[cfg(test)]mod empty_slot_scan_tests {
 use super::*;
 fn snapshot(m:&Machine)->([u32;8],u32,u64,u32,u16,u16){(m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status)}
 #[test]fn scan_preserves_exact_iteration_ticks_flags_registers_and_fallback(){
  let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();
  m.memory.map(0x1000,32,Permission::ReadWrite,"record",&[]).unwrap();m.memory.map(0x2000,2048,Permission::ReadWrite,"slots",&[255;2048]).unwrap();
  for count in [0u32,1,3,4,8,256,300]{for start in [0u32,1,3]{for active in [None,Some(0),Some(3),Some(7),Some(255)]{for budget in [0u64,7,8,24,32,2047,2048,u64::MAX]{
   m.memory.write(0x2000,&[255;2048]).unwrap();if let Some(i)=active{m.memory.write32(0x2000+i*4,17).unwrap();}
   m.memory.write32(0x1008,count).unwrap();m.memory.write32(0x100c,0x2000).unwrap();m.regs=[1,2,3,4,5,6,7,start];m.flags=0xed7;m.steps=0;m.pc=0x400000;m.budget=budget;let before=snapshot(&m);
   let result=m.scan_empty_i32_slots(0x1008,0x100c,7,0,2,0x400007,0x400000,0x400008);
   if let Some(next)=result {
    let n=m.regs[7]-start;let actual=snapshot(&m);m.regs=before.0;m.flags=before.1;m.steps=before.2;m.pc=before.3;
    for _ in 0..n {
     m.tick(0x400000).unwrap();m.regs[2]=m.memory.read32(0x100c).unwrap();m.tick(0x400001).unwrap();m.regs[0]=m.memory.read32(m.regs[2]+m.regs[7]*4).unwrap();m.tick(0x400002).unwrap();m.sub(m.regs[0],u32::MAX,32);m.tick(0x400003).unwrap();
     m.tick(0x400004).unwrap();m.regs[0]=m.memory.read32(0x1008).unwrap();m.tick(0x400005).unwrap();m.regs[7]=m.regs[7].wrapping_add(1);m.tick(0x400006).unwrap();m.sub(m.regs[7],m.regs[0],32);m.tick(0x400007).unwrap();
    }
    assert_eq!(actual,snapshot(&m));assert_eq!(next,if m.regs[7]<count{0x400000}else{0x400008});
   }else{assert_eq!(snapshot(&m),before);}
  }}}}
  m.memory.release_range(0x2010,4).unwrap();m.memory.write32(0x1008,32).unwrap();m.regs[7]=0;let before=snapshot(&m);assert!(m.scan_empty_i32_slots(0x1008,0x100c,7,0,2,7,1,2).is_none());assert_eq!(snapshot(&m),before);
 }
}

#[cfg(test)]mod empty_record_scan_tests{
 use super::*;
 fn snapshot(m:&Machine)->([u32;8],u32,u64,u32,u16,u16){(m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status)}
 fn make()->Machine{let mut m=Machine::from_image(Memory::default(),vec![],b"",false).unwrap();m.memory.map(0x1000,16,Permission::ReadWrite,"pointer",&[]).unwrap();m.memory.map(0x2000,16384,Permission::ReadWrite,"rows",&[]).unwrap();m}
 fn scalar(m:&mut Machine,n:u32,index:u32,offset:u32){for _ in 0..n{
  m.tick(0x45cab6).unwrap();m.regs[1]=m.memory.read32(0x1000).unwrap();m.tick(0x45cabc).unwrap();m.regs[7]=m.logic(0,32);m.tick(0x45cabe).unwrap();m.regs[6]=m.add(m.regs[6],m.regs[1],32);m.tick(0x45cac0).unwrap();m.sub(m.memory.read32(m.regs[6]+8).unwrap(),m.regs[3],32);m.tick(0x45cac3).unwrap();
  m.tick(0x45cb86).unwrap();m.regs[1]=m.memory.read32(index).unwrap();m.tick(0x45cb8a).unwrap();m.regs[6]=m.memory.read32(offset).unwrap();m.tick(0x45cb8e).unwrap();m.regs[1]=m.inc(m.regs[1],32);m.tick(0x45cb8f).unwrap();m.regs[6]=m.add(m.regs[6],32,32);m.tick(0x45cb92).unwrap();m.sub(m.regs[1],m.regs[0],32);m.tick(0x45cb94).unwrap();m.memory.write32(index,m.regs[1]).unwrap();m.tick(0x45cb98).unwrap();m.memory.write32(offset,m.regs[6]).unwrap();m.tick(0x45cb9c).unwrap();
 }}
 #[test]
 fn native_layer_args_match_scalar_order() {
     let mut m = make();
     let sp = INITIAL_SP - 0x200;
     m.regs[4] = sp;
     m.steps = 0;
     for (i, word) in [11u32,22,33,44].into_iter().enumerate() {
         m.memory.write32(sp + 0x2c + i as u32 * 4, word).unwrap();
     }
     m.budget = 11;
     let before = snapshot(&m);
     assert!(!m.try_layer_args());
     assert_eq!(snapshot(&m), before);
     m.budget = 12;
     assert!(m.try_layer_args());
     assert_eq!((m.pc,m.steps,m.regs[4]), (0x447a79,12,sp-24));
     assert_eq!(&m.regs[..3], &[11,22,44]);
     for word in [44,22,11,33,sp+0xec,sp+0x120] {
         assert_eq!(m.pop32().unwrap(), word);
     }
 }

 #[test]
 fn contact_filter_preserves_flags_and_slice_boundaries() {
     for active in [0, 1, u32::MAX] {
         for blocked in [0, 1, 0x80000000] {
             let mut m = make();
             m.regs[6] = 0x2000 - 0x768;
             m.memory.write32(0x2000, blocked).unwrap();
             m.memory.write32(0x2008, active).unwrap();
             m.steps = 0;
             m.slice_left = 2;
             m.budget = 6;
             m.slice_checkpoint = 0x444933;
             let before = snapshot(&m);
             assert_eq!(m.try_contact_filter(), None);
             assert_eq!(snapshot(&m), before);
             m.slice_checkpoint = 0;
             m.budget = 5;
             assert_eq!(m.try_contact_filter(), None);
             m.budget = 6;
             let mut reference = make();
             reference.flags = m.flags;
             reference.logic(active, 32);
             if active != 0 { reference.logic(blocked, 32); }
             let next = if active != 0 && blocked == 0 { 0x44493d } else { 0x44495d };
             assert_eq!(m.try_contact_filter(), Some(next));
             assert_eq!(m.flags, reference.flags);
             assert_eq!(m.regs[0], if active == 0 { 0 } else { blocked });
             assert_eq!((m.steps, m.slice_left, m.pc), if active == 0 {
                 (3, 2, 0x444931)
             } else { (6, 1, 0x44493b) });
         }
     }
 }

 #[test]fn record_scan_matches_scalar_cpu_stack_flags_and_budgets(){
  let(mut old,mut new)=(make(),make());let index=INITIAL_SP-64;let offset=index+4;let mut hits=0;
  for count in[0u32,1,3,4,8,256,300]{for start in[0u32,1]{for active in[None,Some(0),Some(3),Some(255)]{for budget in[0u64,12,13,51,52,3328,u64::MAX]{
   for m in[&mut old,&mut new]{m.memory.write(0x2000,&[0;16384]).unwrap();m.memory.write32(0x1000,0x2000).unwrap();m.memory.write32(index,start).unwrap();m.memory.write32(offset,start*32).unwrap();for row in 0..count{if row%2==0{m.memory.write32(0x2008+row*32,u32::MAX).unwrap();}}if let Some(row)=active{m.memory.write32(0x2008+row*32,1).unwrap();}m.regs=[count,0x1111,0x2222,0,INITIAL_SP-84,0x5555,start*32,0x7777];m.flags=0xed7;m.pc=0x45cab6;m.steps=0;m.budget=budget;}
   let before=snapshot(&new);let memory=new.memory.read(index,8).unwrap().to_vec();let result=new.scan_empty_records32(0x1000,index,offset,0x45cb9c,0x45cab6,0x45cba2);
   if let Some(next)=result{hits+=1;let n=new.regs[1]-start;scalar(&mut old,n,index,offset);assert_eq!(snapshot(&new),snapshot(&old));assert_eq!(new.memory.read(index,8).unwrap(),old.memory.read(index,8).unwrap());assert_eq!(next,if new.regs[1]<count{0x45cab6}else{0x45cba2});}else{assert_eq!(snapshot(&new),before);assert_eq!(new.memory.read(index,8).unwrap(),memory);}
  }}}}assert!(hits>0);
 }
 #[test]fn record_scan_falls_back_without_effects_for_alias_wrap_quarantine_and_permissions(){
  for scenario in 0..7{let mut m=make();let(mut index,mut offset)=(INITIAL_SP-64,INITIAL_SP-60);m.memory.write32(0x1000,0x2000).unwrap();m.memory.write32(index,0).unwrap();m.memory.write32(offset,0).unwrap();m.regs=[8,2,3,0,INITIAL_SP-84,5,0,7];m.budget=u64::MAX;
   match scenario{0=>{index=0x2000;offset=index+4;},1=>{index=0x1000;offset=index+4;},2=>{m.memory.release_range(0x2028,4).unwrap();},3=>{m.memory.write32(0x1000,0xfffffff0).unwrap();},4=>{m.memory.map(0x7000,8,Permission::ReadOnly,"readonly slots",&[]).unwrap();index=0x7000;offset=index+4;},5=>{m.regs[3]=1;},6=>{m.regs[6]=u32::MAX;},_=>unreachable!()}
   let before=snapshot(&m);let bytes=m.memory.read(index,8).unwrap().to_vec();assert!(m.scan_empty_records32(0x1000,index,offset,0x45cb9c,0x45cab6,0x45cba2).is_none());assert_eq!(snapshot(&m),before);assert_eq!(m.memory.read(index,8).unwrap(),bytes);
  }
 }
}

#[cfg(test)]mod idle_record_scan_tests{
 use super::*;
 fn make()->Machine{let mut mem=Memory::default();mem.map(0x1000,16,Permission::ReadWrite,"globals",&[]).unwrap();mem.map(0x2000,256,Permission::ReadWrite,"records",&[]).unwrap();mem.map(0x4000,1024,Permission::ReadWrite,"slots",&[255;1024]).unwrap();let mut m=Machine::from_image(mem,vec![],b"",false).unwrap();m.memory.write32(0x1000,0x2000).unwrap();m.memory.write32(0x1004,8).unwrap();for i in 0..8{m.memory.write32(0x2008+i*32,1).unwrap();m.memory.write32(0x200c+i*32,0x4000+i*4).unwrap();}let index=INITIAL_SP-64;m.memory.write32(index,0).unwrap();m.memory.write32(index+4,0).unwrap();m.regs=[8,2,3,0,INITIAL_SP-84,5,0,7];m.flags=0xed7;m.budget=u64::MAX;m}
 fn snapshot(m:&Machine)->([u32;8],u32,u64,u32,u16,u16){(m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status)}
 #[test]fn idle_records_reject_active_alias_quarantine_invalid_bounds_and_short_budget(){
  for scenario in 0..9{let mut m=make();let index=INITIAL_SP-64;
   match scenario{0=>m.memory.write32(0x4000,17).unwrap(),1=>m.memory.write32(0x200c,index).unwrap(),2=>m.memory.release_range(0x4000,4).unwrap(),3=>{m.memory.write32(0x200c,0x1004).unwrap();},4=>m.budget=87,5=>m.memory.write32(0x1004,7).unwrap(),6=>m.memory.write32(0x2008,4097).unwrap(),7=>{m.memory.write32(0x2008,8).unwrap();m.memory.write32(0x200c,0xfffffff0).unwrap();},8=>m.memory.write32(index+4,32).unwrap(),_=>unreachable!()}
   let before=snapshot(&m);let stack=m.memory.read(index,8).unwrap().to_vec();assert!(m.scan_idle_records32(0x1000,0x1004,index,index+4,0x45cb9c,0x45cab6,0x45cba2).is_none(),"scenario{scenario}");assert_eq!(snapshot(&m),before);assert_eq!(m.memory.read(index,8).unwrap(),stack);
  }
 }
 #[test]
 #[ignore = "isolated idle record CPU benchmark"]
 fn bench_idle_records() {
     let mut m = make();
     let index = INITIAL_SP - 64;
     for count in [1, 32] {
         for i in 0..8 {
             m.memory.write32(0x2008+i*32,count).unwrap();
             m.memory.write32(0x200c+i*32,0x4000+i*count*4).unwrap();
         }
         let mut times = Vec::new();
         for _ in 0..11 {
             let start=std::time::Instant::now();
             for _ in 0..50000 {
                 m.regs[6]=0;
                 m.memory.write(index,&[0;8]).unwrap();
                 assert_eq!(std::hint::black_box(&mut m).scan_idle_records32(
                     0x1000,0x1004,index,index+4,0x45cb9c,0x45cab6,0x45cba2),Some(0x45cba2));
             }
             times.push(start.elapsed().as_nanos()/50000);
         }
         times.sort_unstable();
         println!("8 idle records x {count} slots, median ns={}",times[5]);
     }
 }
 #[test]fn idle_records_budget_stop_keeps_last_accepted_pointer_and_tick_count(){
  let mut m=make();let index=INITIAL_SP-64;m.budget=88;
  let next=m.scan_idle_records32(0x1000,0x1004,index,index+4,0x45cb9c,0x45cab6,0x45cba2);assert_eq!(next,Some(0x45cab6));assert_eq!(m.steps,88);assert_eq!(m.pc,0x45cb9c);assert_eq!(m.regs,[8,4,0x400c,0,INITIAL_SP-84,5,128,1]);assert_eq!(m.memory.read32(index).unwrap(),4);assert_eq!(m.memory.read32(index+4).unwrap(),128);
 }
}

#[cfg(test)]mod live_diagnostic_tests{
 use super::*;
 #[test]fn live_service_history_stays_bounded_and_preserves_cpu_results_and_file_context(){
  let(mut full,mut live)=(Machine::from_image(Memory::default(),vec![],b"",false).unwrap(),Machine::from_image(Memory::default(),vec![],b"",false).unwrap());live.enable_live_diagnostics();
  for m in[&mut full,&mut live]{m.record_service(ServiceTrace{pc:0x401000,request:crate::Request::OpenRead{path:"Data/own.bin".into(),share:1,flags:0x80},result:7});m.record_service(ServiceTrace{pc:0x401001,request:crate::Request::FileSize{handle:7,high:0},result:123});}
  for n in 0..100000{for m in[&mut full,&mut live]{m.record_service(ServiceTrace{pc:0x401002,request:crate::Request::Sleep{milliseconds:0},result:n});}}
  assert_eq!(live.services.len(),0);assert_eq!(live.recent_services.len(),64);assert!(live.recent_services.capacity()<=128);assert_eq!(full.services.len(),100002);assert_eq!(live.report().calls,full.report().calls);assert_eq!(live.last_source_file.as_deref(),Some("Data/own.bin"));assert_eq!(live.last_source_file_size,Some(123));assert_eq!(live.recent_services.back().unwrap().result,99999);assert_eq!((live.regs,live.pc,live.flags,live.steps,live.fpu.control,live.fpu.status),(full.regs,full.pc,full.flags,full.steps,full.fpu.control,full.fpu.status));
 }
}

#[cfg(test)]mod zero_tag_scan_tests{
 use super::*;
 fn make()->Machine{let mut mem=Memory::default();mem.map(0x1000,16,Permission::ReadWrite,"cursor",&[]).unwrap();mem.map(0x2000,256,Permission::ReadWrite,"tags",&[]).unwrap();Machine::from_image(mem,vec![],b"",false).unwrap()}
 fn snapshot(m:&Machine)->([u32;8],u32,u64,u32,u16,u16){(m.regs,m.flags,m.steps,m.pc,m.fpu.control,m.fpu.status)}
 #[test]fn zero_tag_runs_keep_scalar_cursor_register_flags_steps_and_budget_effects(){
  let(mut old,mut new)=(make(),make());let mut hits=0;
  for start in[0u32,1,12,13,14]{for active in[None,Some(0),Some(1),Some(3),Some(13)]{for budget in[0u64,9,10,19,20,130,140,u64::MAX]{
   for m in[&mut old,&mut new]{m.memory.write(0x2000,&[0;256]).unwrap();m.memory.write32(0x1000,8+start*4).unwrap();if let Some(i)=active{m.memory.write32(0x2008+i*4,2).unwrap();}m.regs=[0x2000,1,2,3,4,5,start,7];m.pc=0x437162;m.steps=0;m.budget=budget;m.flags=0xed7;}
   let before=snapshot(&new);let cursor=new.memory.read32(0x1000).unwrap();let result=new.scan_zero_u32_tags(0x2000,0x1000,6,1,2,14,0x4371d6,0x437162,0x4371d8);
   if let Some(next)=result{hits+=1;let n=new.regs[6]-start;for _ in 0..n{
    old.tick(0x437162).unwrap();old.regs[1]=old.memory.read32(0x1000).unwrap();old.tick(0x437166).unwrap();old.regs[1]=old.memory.read32(old.regs[0]+old.regs[1]).unwrap();old.tick(0x437169).unwrap();old.regs[1]=old.sub(old.regs[1],0,32);old.tick(0x43716c).unwrap();old.tick(0x4371c7).unwrap();old.regs[2]=old.memory.read32(0x1000).unwrap();old.tick(0x4371cb).unwrap();old.regs[6]=old.inc(old.regs[6],32);old.tick(0x4371cc).unwrap();old.regs[2]=old.add(old.regs[2],4,32);old.tick(0x4371cf).unwrap();old.sub(old.regs[6],14,32);old.tick(0x4371d2).unwrap();old.memory.write32(0x1000,old.regs[2]).unwrap();old.tick(0x4371d6).unwrap();
   }assert_eq!(snapshot(&new),snapshot(&old));assert_eq!(new.memory.read32(0x1000).unwrap(),old.memory.read32(0x1000).unwrap());assert_eq!(next,if new.regs[6]<14{0x437162}else{0x4371d8});}else{assert_eq!(snapshot(&new),before);assert_eq!(new.memory.read32(0x1000).unwrap(),cursor);}
  }}}assert!(hits>0);
 }
 #[test]fn zero_tag_scan_retains_fault_and_alias_fallback_without_effects(){
  for scenario in 0..4{let mut m=make();m.regs[6]=0;m.memory.write32(0x1000,0).unwrap();m.budget=u64::MAX;
   let base=match scenario{0=>{m.memory.release_range(0x2004,4).unwrap();0x2000},1=>0x1000,2=>u32::MAX-4,3=>{m.budget=19;0x2000},_=>unreachable!()};let before=snapshot(&m);assert!(m.scan_zero_u32_tags(base,0x1000,6,1,2,14,0x4371d6,0x437162,0x4371d8).is_none());assert_eq!(snapshot(&m),before);assert_eq!(m.memory.read32(0x1000).unwrap(),0);
  }
 }
}

#[cfg(test)]mod projection_guard_tests{
 use super::*;
 #[test]
 fn projection_reloads_the_updated_coordinate_when_aliased() {
     let mut mem = Memory::default();
     mem.map(0x1000, 16, Permission::ReadWrite, "projection", &[]).unwrap();
     let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
     m.memory.write32(0x1000, 10).unwrap();
     m.memory.write32(0x1004, 4).unwrap();
     m.memory.write32(0x1008, 12f32.to_bits()).unwrap();
     m.fpu.fld32(2f32.to_bits()).unwrap();
     m.budget = 9;
     assert!(m.try_project_axis32(&[0x40f845; 9], 0x1000, 0x1008, 0x1004, Some(0x1008), false).unwrap());
     assert_eq!(m.regs[0], 14f32.to_bits());
     assert_eq!(m.memory.read32(0x1008).unwrap(), m.regs[0]);
     assert_eq!((m.steps, m.fpu.len()), (9, 1));
 }
 #[test]fn perspective_prefix_rejects_short_budgets_and_invalid_memory_without_effects(){
  for scenario in 0..5{let mut mem=Memory::default();mem.map(0x1000,32,Permission::ReadWrite,"projection globals",&[]).unwrap();mem.map(0x2000,32,if scenario==1{Permission::ReadOnly}else{Permission::ReadWrite},"coordinate",&0x3f800000u32.to_le_bytes()).unwrap();let mut m=Machine::from_image(mem,vec![],b"",false).unwrap();m.memory.write32(0x1000,320).unwrap();m.memory.write32(0x1004,256).unwrap();m.fpu.fld32(if scenario==4{0}else{0x3f800000}).unwrap();m.regs[1]=0x2000;m.regs[2]=0xfffffff0;m.regs[6]=3;m.flags=0x2d7;m.budget=if scenario==0{10}else{100};if scenario==2{m.memory.release_range(0x1004,4).unwrap();}
   let before=(m.regs,m.pc,m.flags,m.steps,m.fpu.status,m.fpu.top_bits().unwrap());let pcs:Vec<_>=(0..11).map(|n|0x400000+n).collect();let hit=m.try_project_axis32(&pcs,0x1000,if scenario==3{0xfffffff0}else{0x2000},0x1004,None,true).unwrap();assert!(!hit);assert_eq!((m.regs,m.pc,m.flags,m.steps,m.fpu.status,m.fpu.top_bits().unwrap()),before);
  }
 }
}

#[cfg(test)]
mod fob_and_entity_tests {
    use super::*;

    fn fixture() -> Machine {
        let mut memory = Memory::default();
        memory.map(0xab0000, 0x10000, Permission::ReadWrite, "FOB globals", &[]).unwrap();
        memory.map(0x10000, 0x10000, Permission::ReadWrite, "records", &[]).unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        m.memory.write32(0xab6b64, 0x10000).unwrap();
        m.memory.write32(0xab2244, 0x10004).unwrap();
        m.memory.write32(0x10000, 0x10100).unwrap();
        m.memory.write32(0x10004, 6).unwrap();
        m.budget = 10000;
        m.slice_left = 1000;
        m
    }

    fn scalar_fob<const STACK: bool>(m: &mut Machine) -> u32 {
        let pcs = if STACK {
            [0x427b60,0x427b65,0x427b6b,0x427b6d,0x427b6f,0x427b71,0x427b75,0x427b78]
        } else {
            [0x428ada,0x428ae0,0x428ae6,0x428ae8,0x428aea,0x428aec,0x428af0,0x428af3]
        };
        let (base, offset) = if STACK {(0,2)} else {(1,2)};
        m.tick(pcs[0]).unwrap(); m.regs[base] = m.memory.read32(0xab6b64).unwrap();
        assert!(m.link_block(pcs[1])); m.tick(pcs[1]).unwrap(); m.regs[offset] = m.memory.read32(0xab2244).unwrap();
        let (program, cursor, code) = if STACK {(1,2,0)} else {(0,7,2)};
        assert!(m.link_block(pcs[2])); m.tick(pcs[2]).unwrap(); m.regs[program] = m.memory.read32(m.regs[base]).unwrap();
        assert!(m.link_block(pcs[3])); m.tick(pcs[3]).unwrap(); m.regs[cursor] = m.memory.read32(m.regs[offset]).unwrap();
        assert!(m.link_block(pcs[4])); m.tick(pcs[4]).unwrap(); m.regs[code] = m.logic(0,32);
        assert!(m.link_block(pcs[5])); m.tick(pcs[5]).unwrap(); m.regs[code] = u32::from(m.memory.read16(m.regs[program].wrapping_add(m.regs[cursor])).unwrap());
        assert!(m.link_block(pcs[6])); m.tick(pcs[6]).unwrap(); m.sub(m.regs[code], if STACK {27} else {25},32);
        assert!(m.link_block(pcs[7])); m.tick(pcs[7]).unwrap();
        if STACK {if m.flags & 65 == 0 {0x427c11} else {0x427b7e}}
        else if m.flags & 65 == 0 {0x428dd5} else {0x428af9}
    }

    #[test]
    fn fob_prefix_matches_scalar_and_respects_boundaries() {
        fn compare<const STACK:bool>() {
            for opcode in (0u16..=64).chain([65535]) {
                let (mut a,mut b) = (fixture(),fixture());
                for m in [&mut a,&mut b] {
                    m.regs = [0x12345678;8]; m.flags=0xad7;
                    m.memory.write16(0x10106,opcode).unwrap();
                }
                assert_eq!(a.try_fob_opcode::<STACK>(),Some(scalar_fob::<STACK>(&mut b)));
                assert_eq!((a.regs,a.flags,a.steps,a.pc,a.slice_left),(b.regs,b.flags,b.steps,b.pc,b.slice_left));
            }
        }
        compare::<true>(); compare::<false>();
        let mut m=fixture(); m.slice_left=6;
        assert!(m.try_fob_opcode::<false>().is_none());
        m.slice_left=7; m.slice_checkpoint=0x428aec;
        assert!(m.try_fob_opcode::<false>().is_none());
        m.slice_checkpoint=0; m.memory.write32(0x10000,0x123).unwrap();
        assert!(m.try_fob_opcode::<false>().is_none());
        assert_eq!((m.steps,m.slice_left),(0,7));
    }

    fn chain(m: &mut Machine, count:u32) {
        m.regs[1]=0x10200;
        m.memory.write32(0x10204,0x11000).unwrap();
        for n in 0..count {
            m.memory.write32(0x11000+n*32+20, if n+1==count {0} else {0x11000+(n+1)*32}).unwrap();
        }
    }
    fn scalar_node(m:&mut Machine) -> u32 {
        m.tick(0x43beae).unwrap();m.regs[2]=m.memory.read32(m.regs[1]+4).unwrap();
        m.tick(0x43beb1).unwrap();m.regs[2]=m.memory.read32(m.regs[2]+20).unwrap();
        m.tick(0x43beb4).unwrap();m.memory.write32(m.regs[1]+4,m.regs[2]).unwrap();
        m.tick(0x43beb7).unwrap();m.regs[6]=m.memory.read32(m.regs[2]+20).unwrap();
        m.tick(0x43beba).unwrap();m.logic(m.regs[6],32);
        m.tick(0x43bebc).unwrap();if m.regs[6]==0 {0x43bebe} else {0x43beae}
    }
    #[test]
    #[ignore = "isolated CPU throughput, not gameplay FPS"]
    fn bench_fob_and_entities() {
        use std::hint::black_box;
        let mut m=fixture();chain(&mut m,512);
        m.memory.write16(0x10106,13).unwrap();
        for fast in [false,true,true,false] {
            let start=std::time::Instant::now();
            for _ in 0..500_000 {
                m.steps=0;m.slice_left=1000;
                let m=black_box(&mut m);
                black_box(if fast {m.try_fob_opcode::<false>().unwrap()} else {scalar_fob::<false>(m)});
            }
            eprintln!("FOB fast={fast} ns/op={:.2}",start.elapsed().as_nanos() as f64/500_000.0);
            let start=std::time::Instant::now();
            for _ in 0..2_000 {
                m.steps=0;m.slice_left=1000;m.regs[1]=0x10200;m.memory.write32(0x10204,0x11000).unwrap();
                let mut next=0x43beae;
                let mut first=true;
                while next==0x43beae {
                    if fast {next=m.try_entity_link_walk().unwrap();}
                    else if first {next=scalar_node(&mut m);}
                    else {
                        // Existing AOT backedge forwards the next link.
                        m.tick(0x43beae).unwrap();m.tick(0x43beb1).unwrap();m.regs[2]=m.regs[6];
                        m.tick(0x43beb4).unwrap();m.memory.write32(m.regs[1]+4,m.regs[2]).unwrap();
                        m.tick(0x43beb7).unwrap();m.regs[6]=m.memory.read32(m.regs[2]+20).unwrap();
                        m.tick(0x43beba).unwrap();m.logic(m.regs[6],32);m.tick(0x43bebc).unwrap();
                        next=if m.regs[6]==0 {0x43bebe}else{0x43beae};
                    }
                    first=false;
                    if next==0x43beae {assert!(m.link_block(next));}
                }
                black_box(m.regs[2]);
            }
            eprintln!("entity fast={fast} ns/node={:.2}",start.elapsed().as_nanos() as f64/(2_000.0*511.0));
        }
    }

    #[test]
    fn graphic_push_batch_matches_scalar_stack_and_rejects_short_budget() {
        let mut batch = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let mut scalar = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        let values = [1, 0xabcdef01, 0xffffffff, 7];
        let sp = batch.regs[4];
        batch.budget = batch.steps + 3;
        assert!(!batch.try_push_args(values, 0x43af18));
        assert_eq!(batch.regs[4], sp);
        assert_eq!(batch.steps, scalar.steps);
        batch.budget = batch.steps + 4;
        scalar.budget = batch.budget;
        for (pc, v) in [0x43af10, 0x43af11, 0x43af16, 0x43af18].into_iter().zip(values) {
            scalar.tick(pc).unwrap();
            scalar.push32(v).unwrap();
        }
        assert!(batch.try_push_args(values, 0x43af18));
        assert_eq!((batch.pc,batch.steps,batch.regs,batch.flags),
                   (scalar.pc,scalar.steps,scalar.regs,scalar.flags));
        assert_eq!(batch.memory.read(sp-16,16).unwrap(), scalar.memory.read(sp-16,16).unwrap());
    }

    #[test]
    fn entity_walk_preserves_head_flags_budgets_and_fault_fallback() {
        for length in [2,5,17,512] {
            for budget in [0,2,15,64] {
                let (mut a,mut b)=(fixture(),fixture());
                for m in [&mut a,&mut b] {chain(m,length);m.slice_left=budget;m.flags=0xad7;}
                let next=a.try_entity_link_walk().unwrap();
                let mut expected=scalar_node(&mut b);
                while b.steps<a.steps {b.slice_left-=1;expected=scalar_node(&mut b);}
                assert_eq!(next,expected);
                assert_eq!((a.regs,a.flags,a.steps,a.pc,a.slice_left),(b.regs,b.flags,b.steps,b.pc,b.slice_left));
                assert_eq!(a.memory.read32(0x10204),b.memory.read32(0x10204));
            }
        }
        let mut m=fixture();chain(&mut m,5);m.slice_checkpoint=0x43beb4;
        assert!(m.try_entity_link_walk().is_none());
        m.slice_checkpoint=0;m.memory.write32(0x11000+20,0x101f0).unwrap();
        assert!(m.try_entity_link_walk().is_none());
        assert_eq!(m.memory.read32(0x10204).unwrap(),0x11000);
    }
}

#[cfg(test)]
mod vertex_offset_tests {
    use super::*;
    fn fixture() -> Machine {
        let mut memory = Memory::default();
        memory.map(0x1800, 256, Permission::ReadWrite, "vertex", &[]).unwrap();
        memory.map(0x47a284,8,Permission::ReadWrite,"offsets",&[]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.memory.write32(0x47a284,448f32.to_bits()).unwrap();
        m.memory.write32(0x47a288,320f32.to_bits()).unwrap();
        m
    }

    #[test]
    #[ignore = "isolated CPU microbenchmark, not gameplay FPS"]
    fn bench_vertex_offset() {
        use std::hint::black_box;
        let mut m=fixture();
        m.budget=u64::MAX;
        let count=200_000;
        for fast in [false,true,true,false,true,false] {
            let start=std::time::Instant::now();
            rbo_numeric_x87::compiled_slice(|| {
                for n in 0..count {
                    let m=black_box(&mut m);
                    m.regs[0]=0x1800;
                    m.regs[1]=4;
                    m.memory.write32(0x1800,((n%512) as f32-255.25).to_bits()).unwrap();
                    m.memory.write32(0x1804,((n%256) as f32-100.75).to_bits()).unwrap();
                    if fast {
                        black_box(m.try_vertex_offset().unwrap());
                    } else {
                        // Previous lowering: scalar X, generated two-term Y.
                        m.tick(0x44690b).unwrap();
                        m.fpu.fld32(m.memory.read32(m.regs[0]).unwrap()).unwrap();
                        m.tick(0x44690d).unwrap();
                        m.fpu.add32(m.memory.read32(0x47a288).unwrap()).unwrap();
                        m.tick(0x446913).unwrap();
                        m.regs[0]=m.add(m.regs[0],32,32);
                        m.tick(0x446916).unwrap();
                        m.regs[1]=m.dec(m.regs[1],32);
                        m.tick(0x446917).unwrap();
                        m.fstp32(m.regs[0]-32).unwrap();
                        let y=m.regs[0]-28;
                        assert!(m.try_dot32(&[0x44691a,0x44691d,0x446923],&[[Some(y),None],[Some(0x47a284),None]],y).unwrap());
                        m.tick(0x446926).unwrap();
                        black_box(m.flags & 64);
                    }
                }
            });
            eprintln!("paired={fast} ns/vertex={:.2}",start.elapsed().as_nanos() as f64/count as f64);
        }
    }

    #[test]
    fn batched_offsets_match_individual_offsets() {
        for count in [4u32, 8] {
            for control in [0x007f, 0x027f, 0x037f, 0x077f, 0x0b7f, 0x0f7f] {
                let (mut reference, mut batch) = (fixture(), fixture());
                for m in [&mut reference, &mut batch] {
                    m.fpu.control = control;
                    m.fpu.status = 0x4700;
                    m.flags = 0xad7;
                    m.budget = 9 * u64::from(count);
                    m.regs[0] = 0x1800;
                    m.regs[1] = count;
                    for i in 0..count*8 {
                        m.memory.write32(0x1800 + 4*i, (i as f32 * 0.317 - 18.25).to_bits()).unwrap();
                    }
                }
                for _ in 0..count { reference.try_vertex_offset().unwrap(); }
                if count == 4 {
                    let mut warm = fixture();
                    warm.fpu.control = control;
                    warm.fpu.status = batch.fpu.status;
                    warm.regs = batch.regs;
                    warm.budget = batch.budget;
                    warm.slice_left = 3;
                    for i in 0..32 {
                        let address = 0x1800 + 4*i;
                        warm.memory.write32(address, batch.memory.read32(address).unwrap()).unwrap();
                    }
                    assert_eq!(warm.try_vertex_offset(), Some(0x446928));
                    std::mem::swap(&mut warm.offset_quads, &mut batch.offset_quads);
                }
                batch.slice_left = u64::from(count - 1);
                assert_eq!(batch.try_vertex_offset(), Some(0x446928));
                assert_eq!(batch.memory.read(0x1800,count as usize * 32).unwrap(), reference.memory.read(0x1800,count as usize * 32).unwrap());
                assert_eq!((batch.regs,batch.flags,batch.steps,batch.pc,batch.fpu.status,batch.slice_left),
                    (reference.regs,reference.flags,reference.steps,reference.pc,reference.fpu.status,0));
            }
        }
        let mut m = fixture();
        m.regs[0] = 0x1800;
        m.regs[1] = 4;
        m.budget = 36;
        m.slice_left = 3;
        m.slice_checkpoint = 0x44690b;
        assert!(m.try_vertex_offsets::<8>().is_none());
        m.slice_checkpoint = 0;
        m.memory.write32(0x1864, f32::NAN.to_bits()).unwrap();
        assert!(m.try_vertex_offsets::<8>().is_none());
        assert_eq!((m.regs[0],m.regs[1],m.steps,m.slice_left),(0x1800,4,0,3));
    }

    #[test]
    #[ignore = "isolated CPU microbenchmark, not gameplay FPS"]
    fn bench_four_offsets() {
        use std::hint::black_box;
        let mut m = fixture();
        for batch in [false,true,true,false] {
            let start = std::time::Instant::now();
            rbo_numeric_x87::compiled_slice(|| {
                for n in 0..100_000 {
                    m.regs[0] = 0x1800;
                    m.regs[1] = 4;
                    m.steps = 0;
                    m.budget = 36;
                    m.slice_left = if batch {3} else {0};
                    for i in 0..4 {
                        m.memory.write32(0x1800 + i*32, (n as f32 % 512.0 - 250.0).to_bits()).unwrap();
                        m.memory.write32(0x1804 + i*32, (i as f32 - 1.125).to_bits()).unwrap();
                    }
                    for _ in 0..if batch {1} else {4} { black_box(m.try_vertex_offset().unwrap()); }
                }
            });
            eprintln!("batch={batch} ns/vertex={:.2}", start.elapsed().as_nanos() as f64 / 400_000.0);
        }
    }

    #[test]
    fn paired_offsets_match_scalar_x87_and_cpu_effects() {
        let mut m=fixture();
        for pc in [0,0x200,0x300] {
            for rc in [0,0x400,0x800,0xc00] {
                for (count,x,y) in [(1,-320f32,-448f32),(2,0.000013,-0.001),(0,0.0,-0.0),(4,-8192.25,1.11111)] {
                    m.fpu=Default::default();
                    m.fpu.control=0x7f|pc|rc;
                    m.fpu.status=0x4700;
                    m.flags=0xad7;
                    m.steps=0;
                    m.budget=9;
                    m.regs[0]=0x1800;
                    m.regs[1]=count;
                    m.memory.write32(0x1800,x.to_bits()).unwrap();
                    m.memory.write32(0x1804,y.to_bits()).unwrap();
                    let mut reference=m.fpu.clone();
                    let expected=[(x,320f32),(y,448f32)].map(|(value,offset)| {
                        reference.fld32(value.to_bits()).unwrap();
                        reference.add32(offset.to_bits()).unwrap();
                        reference.fstp32().unwrap()
                    });
                    m.add(0x1800,32,32);m.dec(count,32);
                    let expected_flags=m.flags;
                    m.flags=0xad7;
                    assert_eq!(m.try_vertex_offset(),Some(if count==1 {0x446928} else {0x44690b}));
                    assert_eq!([m.memory.read32(0x1800).unwrap(),m.memory.read32(0x1804).unwrap()],expected);
                    assert_eq!((m.fpu.status,m.fpu.len()),(reference.status,0));
                    assert_eq!((m.flags,m.steps,m.pc,m.regs[0],m.regs[1]),(expected_flags,9,0x446926,0x1820,count.wrapping_sub(1)));
                }
            }
        }
        m.steps=0;
        for (dst,budget) in [(0x47a284,9),(0x1800,8),(0x1800,9)] {
            m.regs[0]=dst;
            m.budget=budget;
            m.memory.write32(0x1804,f32::NAN.to_bits()).unwrap();
            let before=(m.regs,m.flags,m.fpu.status,m.memory.read32(dst).unwrap());
            assert_eq!(m.try_vertex_offset(),None);
            assert_eq!((m.regs,m.flags,m.fpu.status,m.memory.read32(dst).unwrap()),before);
        }
    }
}

#[cfg(test)]
mod counter_entry_tests {
    use super::*;
    use crate::{Memory, Permission};

    fn fixture(lo: u32, hi: u32) -> Machine {
        let mut memory = Memory::default();
        memory.map(0x1000, 4096, Permission::ReadWrite, "stack", &[]).unwrap();
        memory.map(0x269e000, 4096, Permission::ReadWrite, "clock", &[]).unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        m.regs = [0xabcdef01, 1, 0x98765432, 3, 0x1800, 5, 6, 7];
        m.flags = 0xed7;
        m.budget = 22;
        m.memory.write32(0x1808, 0x1100).unwrap();
        for (addr, value) in [(0x1108, lo), (0x110c, hi), (0x1110, 9), (0x1114, 10)] {
            m.memory.write32(addr, value).unwrap();
        }
        m
    }

    #[test]
    fn preserve_timer_args_pushes_clock_flags_and_branch() {
        for (lo, hi) in [(0, 0), (1, 0), (0, 1), (u32::MAX, 0x80000000)] {
            let mut m = fixture(lo, hi);
            assert!(m.try_counter_args());
            assert_eq!(m.regs, [9, lo, 10, 3, 0x17e8, 5, 0x1100, 7]);
            assert_eq!((m.pc, m.steps, m.flags), (0x45f957, 14, 0xed7));
            assert_eq!(m.memory.read(0x269eaa0, 8).unwrap(), m.memory.read(0x17f8, 8).unwrap());
            m.push32(0x45f95c).unwrap();
            let target = m.try_counter_entry().unwrap();
            assert_eq!(target, if (lo | hi) == 0 { 0x45f9d1 } else { 0x45f9da });
            assert_eq!(m.regs, [lo | hi, lo, 10, lo, 0x17d8, 5, 0x1100, hi]);
            assert_eq!((m.pc, m.steps), (0x45f9cf, 22));
            assert_eq!(m.flags & 64 != 0, (lo | hi) == 0);
            for (i, word) in [7, 0x1100, 3, 0x45f95c, 9, 10, lo, hi, 0xabcdef01, 0x98765432]
                .into_iter().enumerate() {
                assert_eq!(m.memory.read32(0x17d8 + 4 * i as u32).unwrap(), word);
            }
        }
    }

    #[test]
    fn reject_alias_wrap_and_short_budget_before_writing() {
        for timer in [0x17e0, 0x269ea98, u32::MAX, 0x1100] {
            let mut m = fixture(1, 2);
            m.memory.write32(0x1808, timer).unwrap();
            if timer == 0x1100 { m.budget = 13; }
            let before = (m.regs, m.pc, m.flags, m.steps);
            let bytes = m.memory.read(0x17e8, 24).unwrap().to_vec();
            assert!(!m.try_counter_args());
            m.budget = 7;
            assert_eq!(m.try_counter_entry(), None);
            assert_eq!(before, (m.regs, m.pc, m.flags, m.steps));
            assert_eq!(m.memory.read(0x17e8, 24).unwrap(), bytes.as_slice());
            assert_eq!(m.memory.read32(0x269eaa0).unwrap(), 0);
        }
    }
}

#[cfg(test)]mod binding_batch_tests{
 use super::*;
 fn make(key:u32,pressed:u8)->Machine{
  let mut memory=Memory::default();for p in[0x1000,0x2000,0x3000,0x4000,0xd7b000,0xd7c000]{memory.map(p,4096,Permission::ReadWrite,"own key fixture",&[]).unwrap();}
  let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();m.regs=[0x2000,1,2,42,0x1800,5,3,7];m.pc=0x437191;m.flags=0xed7;m.budget=100;
  m.memory.write32(0xd7c00c,0x3000).unwrap();m.memory.write32(0x3020,0x4000).unwrap();m.memory.write32(0x2000+45*4-56,key).unwrap();m.memory.write8(0x4000+key,pressed).unwrap();m.memory.write32(0xd7bff8,0x2000).unwrap();m
 }
 #[test]fn key_batch_matches_source_registers_flags_steps_and_residual_stack(){
  for key in[0,4,75,255]{for pressed in[0u8,1,127,128,255]{let mut m=make(key,pressed);let mut old=make(key,pressed);
   let next=m.try_binding_key().unwrap();
   old.tick(0x437191).unwrap();old.regs[1]=old.memory.read32(0xd7c00c).unwrap();
   old.tick(0x437197).unwrap();old.regs[2]=old.regs[3].wrapping_add(old.regs[6]);
   old.tick(0x43719a).unwrap();old.regs[0]=old.memory.read32(old.regs[0]+old.regs[2]*4-56).unwrap();
   old.tick(0x43719e).unwrap();old.push32(old.regs[0]).unwrap();old.tick(0x43719f).unwrap();old.push32(0x4371a4).unwrap();
   old.tick(0x416670).unwrap();old.regs[0]=old.memory.read32(old.regs[1]+32).unwrap();old.tick(0x416673).unwrap();old.regs[1]=old.memory.read32(old.regs[4]+4).unwrap();
   old.tick(0x416677).unwrap();old.regs[0]=(old.regs[0]&!255)|old.memory.read8(old.regs[0]+old.regs[1]).unwrap()as u32;
   old.tick(0x41667a).unwrap();old.regs[0]=old.logic(old.regs[0]&128,32);
   old.tick(0x41667f).unwrap();old.pop32().unwrap();old.regs[4]+=4;
   old.tick(0x4371a4).unwrap();old.logic(old.regs[0],32);old.tick(0x4371a6).unwrap();old.regs[0]=old.memory.read32(0xd7bff8).unwrap();old.tick(0x4371ab).unwrap();
   assert_eq!((m.regs,m.flags,m.steps,m.pc),(old.regs,old.flags,old.steps,old.pc));assert_eq!(m.memory.read(0x17f8,8).unwrap(),old.memory.read(0x17f8,8).unwrap());assert_eq!(next,if pressed&128==0{0x4371c7}else{0x4371ad});
  }}
 }
 #[test]
 fn inactive_binding_scan_preserves_prefix_when_full_span_is_unavailable() {
     for split in [false, true] {
         let mut m = make(4, 0);
         m.memory.write32(0x1810, 0).unwrap();
         for (offset, value) in [(0, 1), (4, 1), (8, 2), (128, 5)] {
             m.memory.write32(0x2000 + offset, value).unwrap();
         }
         if split {
             m.memory.release_range(0x2028, 4).unwrap();
         }
         assert_eq!(m.try_inactive_bindings(), Some(0x437162));
         assert_eq!((m.steps, m.pc, m.regs[1], m.regs[2], m.regs[6]),
             (50, 0x4371d6, 5, 8, 5));
         assert_eq!(m.memory.read32(0x1810).unwrap(), 8);
         assert_eq!(m.memory.read32(0x17fc).unwrap(), 5);
     }
 }
 #[test]
 fn inactive_bindings_stop_before_pressed_key_with_full_or_split_table() {
     for split in [None, Some(0x4080), Some(0x2088)] {
         let mut m = make(4, 0);
         m.memory.write32(0x1810, 0).unwrap();
         for (offset, value) in [(0, 1), (4, 1), (8, 1), (128, 5), (132, 255)] {
             m.memory.write32(0x2000 + offset, value).unwrap();
         }
         if let Some(address) = split { m.memory.release_range(address, 4).unwrap(); }
         m.memory.write8(0x40ff, 128).unwrap();
         assert_eq!(m.try_inactive_bindings(), Some(0x437162));
         assert_eq!((m.steps, m.regs[6], m.regs[1]), (50, 5, 5));
         assert_eq!(m.memory.read32(0x1810).unwrap(), 8);
         assert_eq!(m.memory.read32(0x17fc).unwrap(), 5);
     }
 }
 #[test]fn key_batch_rejects_budget_and_alias_without_effects(){
  for alias in[false,true]{let mut m=make(4,128);if alias{m.regs[4]=0x4008;}else{m.budget=12;}
   let before=(m.regs,m.flags,m.steps,m.pc);assert!(m.try_binding_key().is_none());assert_eq!((m.regs,m.flags,m.steps,m.pc),before);
  }
 }
}

#[cfg(test)]
mod render_sort_tests {
    use super::*;
    const BASE: u32 = 0x600000;
    const COUNT: u32 = 0x600400;
    const SCRATCH: u32 = 0x25fb550;
    const HEAD: u32 = 0x446260;
    const EXIT: u32 = 0x4462e5;

    fn fixture() -> Machine {
        let mut memory = Memory::default();
        memory.map(BASE, 4096, Permission::ReadWrite, "sort fixture", &[]).unwrap();
        memory.map(SCRATCH, 12, Permission::ReadWrite, "sort scratch", &[]).unwrap();
        Machine::from_image(memory, vec![], b"", false).unwrap()
    }

    #[test]
    fn fild_pair_preserves_budget_and_signed_conversion() {
        let mut m = fixture();
        m.memory.write32(BASE, (-7i32) as u32).unwrap();
        m.memory.write32(BASE+4, 22).unwrap();
        m.memory.write32(BASE+8, 33).unwrap();
        let before = (m.regs, m.flags, m.steps, m.pc);
        let fields = [BASE, BASE+4, BASE+8];
        m.budget = m.steps + 2;
        assert!(!m.try_fild_pair(fields,[2,1],10,16).unwrap());
        assert_eq!((m.regs, m.flags, m.steps, m.pc), before);
        m.budget += 1;
        assert!(!m.try_fild_pair([BASE,BASE+4,BASE+65536],[2,1],10,16).unwrap());
        assert!(m.try_fild_pair(fields,[2,1],10,16).unwrap());
        assert_eq!((m.regs[2],m.regs[1],m.steps,m.pc),(22,33,before.2+3,16));
        m.fstp32(BASE+12).unwrap();
        assert_eq!(m.memory.read32(BASE+12).unwrap(),(-7f32).to_bits());
    }

    #[test]
    fn graphics_triple_declines_partial_budget_and_page_crossing() {
        let mut m = fixture();
        let before = (m.regs, m.flags, m.steps, m.pc);
        m.budget = m.steps + 2;
        assert!(!m.try_graphics_triple([BASE + 8, BASE + 4, BASE], [0, 1, 2], 42));
        m.budget += 1;
        assert!(!m.try_graphics_triple([BASE + 8, BASE + 4, BASE + 65536], [0, 1, 2], 42));
        assert_eq!((m.regs, m.flags, m.steps, m.pc), before);
    }

    #[test]
    fn record_lookup_preserves_signed_index_and_alias_fallback() {
        let mut m = fixture();
        m.regs[4] = BASE+256;
        m.regs[5] = BASE;
        m.regs[6] = BASE+64;
        m.budget = m.steps+14;
        m.memory.write32(BASE+2028,BASE+1024).unwrap();
        m.memory.write16(BASE+112,0xffff).unwrap();
        m.memory.write32(BASE+1024+68+12,u32::MAX).unwrap();
        m.memory.write32(BASE+272,99).unwrap();
        assert_eq!(m.try_draw_record(),Some(0x447756));
        assert_eq!(m.memory.read32(BASE+272).unwrap(),0);
        assert_eq!(m.regs[1],BASE+1024+68);
        m.memory.write32(BASE+2028,BASE+272-68-12).unwrap();
        let before=(m.regs,m.flags,m.steps,m.pc);
        assert_eq!(m.try_draw_record(),None);
        assert_eq!((m.regs,m.flags,m.steps,m.pc),before);
    }

    #[test]
    fn graphics_return_and_store_respect_short_budgets() {
        let mut m = fixture();
        m.regs[4]=BASE;
        m.budget=m.steps+1;
        assert!(!m.try_store_pair(BASE,1,2,3));
        assert_eq!(m.memory.read32(BASE).unwrap(),0);
        m.budget=m.steps+4;
        assert!(m.try_store_pair(BASE,1,2,3));
        assert!(m.try_store_pair(BASE+8,3,4,5));
        let before=(m.regs,m.flags,m.pc,m.steps);
        assert!(!m.try_graphics_return::<776,true,false>(0x447762));
        assert_eq!((m.regs,m.flags,m.pc,m.steps),before);
        m.budget+=7;
        assert!(m.try_graphics_return::<776,true,false>(0x447762));
        assert_eq!([m.regs[7],m.regs[6],m.regs[5],m.regs[3]],[1,2,3,4]);
        assert_eq!(m.regs[4],BASE+16+776);
        assert_eq!(m.steps,m.budget);
    }

    #[test]
    fn graphics_pair_preserves_partial_budget_and_fault_boundaries() {
        let mut m = fixture();
        m.memory.write32(BASE, 21).unwrap();
        m.memory.write32(BASE+4, 42).unwrap();
        let before = (m.steps,m.pc,m.regs,m.flags);
        m.budget = m.steps + 1;
        assert!(!m.try_graphics_pair(BASE, BASE+4, 2, 1, 0x446779));
        m.budget += 1;
        assert!(!m.try_graphics_pair(BASE, BASE+4095, 2, 1, 0x446779));
        assert_eq!(before,(m.steps,m.pc,m.regs,m.flags));
        assert!(m.try_graphics_pair(BASE, BASE+4, 2, 1, 0x446779));
        assert_eq!((m.regs[2],m.regs[1],m.pc,m.steps,m.flags),(21,42,0x446779,before.0+2,before.3));
        assert!(m.graphics_tick(false,0x44677c).is_err());
        assert_eq!(m.pc,0x44677c);
    }

    fn prepare(machine: &mut Machine, records: &[[u32; 3]]) {
        let count = records.len() as u32;
        machine.regs = [COUNT, count, count - 1, 0, INITIAL_SP - 64, 0, 1, BASE];
        machine.flags = 0xad7;
        machine.steps = 0;
        machine.budget = u64::MAX;
        machine.slice_left = 1_000_000;
        machine.slice_stop = EXIT;
        machine.slice_checkpoint = 0;
        machine.memory.write32(COUNT, count).unwrap();
        machine.memory.write32(machine.regs[4] + 0x20, 1).unwrap();
        machine.memory.write(SCRATCH, &[0x55; 12]).unwrap();
        let output = machine.memory.writable_bytes(BASE, records.len() * 12).unwrap();
        for (bytes, record) in output.chunks_exact_mut(12).zip(records) {
            for (word, value) in bytes.chunks_exact_mut(4).zip(record) { word.copy_from_slice(&value.to_le_bytes()); }
        }
    }

    // Scalar reference reproduces the original instruction sequence, memory
    // traffic, and final flags. The benchmark excludes fixture reset time.
    fn scalar_pass(m: &mut Machine) -> u32 {
        m.tick(0x446260).unwrap(); m.sub(m.regs[6], m.regs[1], 32);
        m.tick(0x446262).unwrap(); m.regs[2] = m.regs[6];
        m.tick(0x446264).unwrap();
        m.tick(0x446266).unwrap(); m.regs[1] = m.regs[7] + 12;
        m.slice_left -= 1;
        loop {
            m.slice_left -= 1;
            m.tick(0x446269).unwrap(); m.regs[3] = m.memory.read32(m.regs[7] + 8).unwrap();
            m.tick(0x44626c).unwrap(); m.regs[5] = m.memory.read32(m.regs[1] + 8).unwrap();
            m.tick(0x44626f).unwrap(); m.sub(m.regs[3], m.regs[5], 32);
            m.tick(0x446271).unwrap();
            if (m.regs[3] as i32) > (m.regs[5] as i32) {
                m.slice_left -= 1;
                m.tick(0x446273).unwrap(); m.regs[6] = m.regs[7];
                m.tick(0x446275).unwrap(); m.regs[3] = m.memory.read32(m.regs[6]).unwrap();
                m.tick(0x446277).unwrap(); m.memory.write32(SCRATCH, m.regs[3]).unwrap();
                m.tick(0x44627d).unwrap(); m.regs[3] = m.memory.read32(m.regs[6] + 4).unwrap();
                m.tick(0x446280).unwrap(); m.memory.write32(SCRATCH + 4, m.regs[3]).unwrap();
                m.tick(0x446286).unwrap(); m.regs[3] = m.regs[7];
                m.tick(0x446288).unwrap(); m.regs[6] = m.memory.read32(m.regs[6] + 8).unwrap();
                m.tick(0x44628b).unwrap(); m.memory.write32(SCRATCH + 8, m.regs[6]).unwrap();
                m.tick(0x446291).unwrap(); m.regs[6] = m.regs[1];
                m.tick(0x446293).unwrap(); m.regs[5] = m.memory.read32(m.regs[6]).unwrap();
                m.tick(0x446295).unwrap(); m.memory.write32(m.regs[3], m.regs[5]).unwrap();
                m.tick(0x446297).unwrap(); m.regs[5] = m.memory.read32(m.regs[6] + 4).unwrap();
                m.tick(0x44629a).unwrap(); m.memory.write32(m.regs[3] + 4, m.regs[5]).unwrap();
                m.tick(0x44629d).unwrap(); m.regs[6] = m.memory.read32(m.regs[6] + 8).unwrap();
                m.tick(0x4462a0).unwrap(); m.memory.write32(m.regs[3] + 8, m.regs[6]).unwrap();
                m.tick(0x4462a3).unwrap(); m.regs[3] = m.memory.read32(SCRATCH).unwrap();
                m.tick(0x4462a9).unwrap(); m.regs[6] = m.regs[1];
                m.tick(0x4462ab).unwrap(); m.memory.write32(m.regs[6], m.regs[3]).unwrap();
                m.tick(0x4462ad).unwrap(); m.regs[3] = m.memory.read32(SCRATCH + 4).unwrap();
                m.tick(0x4462b3).unwrap(); m.memory.write32(m.regs[6] + 4, m.regs[3]).unwrap();
                m.tick(0x4462b6).unwrap(); m.regs[3] = m.memory.read32(SCRATCH + 8).unwrap();
                m.tick(0x4462bc).unwrap(); m.memory.write32(m.regs[6] + 8, m.regs[3]).unwrap();
                m.tick(0x4462bf).unwrap(); m.regs[6] = m.memory.read32(m.regs[4] + 0x20).unwrap();
            }
            m.slice_left -= 1;
            m.tick(0x4462c3).unwrap(); m.regs[3] = m.memory.read32(m.regs[0]).unwrap();
            m.tick(0x4462c5).unwrap(); m.regs[2] = m.inc(m.regs[2], 32);
            m.tick(0x4462c6).unwrap(); m.regs[1] = m.add(m.regs[1], 12, 32);
            m.tick(0x4462c9).unwrap(); m.sub(m.regs[2], m.regs[3], 32);
            m.tick(0x4462cb).unwrap();
            if m.regs[2] >= m.regs[3] { break; }
        }
        m.slice_left -= 1;
        m.tick(0x4462cd).unwrap(); m.regs[1] = m.memory.read32(m.regs[0]).unwrap();
        m.tick(0x4462cf).unwrap(); m.regs[6] = m.inc(m.regs[6], 32);
        m.tick(0x4462d0).unwrap(); m.regs[7] = m.add(m.regs[7], 12, 32);
        m.tick(0x4462d3).unwrap(); m.memory.write32(m.regs[4] + 0x20, m.regs[6]).unwrap();
        m.tick(0x4462d7).unwrap(); m.regs[2] = m.regs[6] - 1;
        m.tick(0x4462da).unwrap(); m.regs[3] = m.regs[1] - 1;
        m.tick(0x4462dd).unwrap(); m.sub(m.regs[2], m.regs[3], 32);
        m.tick(0x4462df).unwrap();
        if m.regs[2] < m.regs[3] { HEAD } else { EXIT }
    }

    fn records(count: usize, variant: u32) -> Vec<[u32; 3]> {
        (0..count as u32).map(|i| [i, i ^ 0x12345678, match variant {
            0 => i, 1 => count as u32 - i, 2 => ((i * 17) % 11).wrapping_sub(5), _ => 7,
        }]).collect()
    }

    #[test]
    fn render_sort_preserves_source_state() {
        let mut reference = fixture(); let mut optimized = fixture();
        for count in [2, 3, 9, 20, 40] {
            for variant in 0..4 {
                let input = records(count, variant);
                prepare(&mut reference, &input); prepare(&mut optimized, &input);
                loop {
                    let actual = optimized.try_sort_render_records().unwrap();
                    let mut expected = scalar_pass(&mut reference);
                    while reference.regs[6] < optimized.regs[6] {
                        reference.slice_left -= 1; // linked loop head
                        expected = scalar_pass(&mut reference);
                    }
                    assert_eq!(actual, expected);
                    assert_eq!(optimized.regs, reference.regs);
                    assert_eq!((optimized.flags, optimized.steps, optimized.pc, optimized.slice_left), (reference.flags, reference.steps, reference.pc, reference.slice_left));
                    assert_eq!(optimized.memory.read(BASE, count * 12).unwrap(), reference.memory.read(BASE, count * 12).unwrap());
                    assert_eq!(optimized.memory.read(SCRATCH, 12).unwrap(), reference.memory.read(SCRATCH, 12).unwrap());
                    if expected == EXIT { break; }
                }
            }
        }
        let partial = records(40, 1);
        prepare(&mut optimized, &partial); prepare(&mut reference, &partial);
        optimized.slice_left = 256; reference.slice_left = 256;
        assert_eq!(optimized.try_sort_render_records(), Some(HEAD));
        scalar_pass(&mut reference);
        while reference.regs[6] < optimized.regs[6] { reference.slice_left -= 1; scalar_pass(&mut reference); }
        assert_eq!(optimized.regs, reference.regs);
        assert_eq!((optimized.steps, optimized.slice_left), (reference.steps, reference.slice_left));
        assert_eq!(optimized.memory.read(BASE, 480).unwrap(), reference.memory.read(BASE, 480).unwrap());
        prepare(&mut optimized, &records(40, 1));
        optimized.slice_checkpoint = 0x446269;
        let regs = optimized.regs;
        assert_eq!(optimized.try_sort_render_records(), None);
        assert_eq!(optimized.regs, regs);
        optimized.slice_checkpoint = 0;
        optimized.budget = 1;
        assert_eq!(optimized.try_sort_render_records(), None);
        assert_eq!(optimized.steps, 0);
    }

    #[test]
    #[ignore = "explicit release timing benchmark"]
    fn bench_render_sort_512() {
        use std::time::{Duration, Instant};
        let mut reference = fixture(); let mut optimized = fixture();
        let mut scalar = Duration::ZERO; let mut native = Duration::ZERO;
        for i in 0..512 {
            let input = records(40, i % 4);
            prepare(&mut reference, &input);
            let start = Instant::now();
            while scalar_pass(&mut reference) != EXIT {}
            scalar += start.elapsed();
            prepare(&mut optimized, &input);
            let start = Instant::now();
            while optimized.try_sort_render_records().unwrap() != EXIT {}
            native += start.elapsed();
            assert_eq!(optimized.memory.read(BASE, 480).unwrap(), reference.memory.read(BASE, 480).unwrap());
        }
        eprintln!("render_sort_512 scalar={:.3}ms optimized={:.3}ms speedup={:.2}x", scalar.as_secs_f64()*1000., native.as_secs_f64()*1000., scalar.as_secs_f64()/native.as_secs_f64());
    }
    fn depth_fixture() -> Machine {
        let mut machine = fixture();
        machine.memory.map(0x47a274, 16, Permission::ReadWrite, "reciprocal constants", &[]).unwrap();
        machine.memory.write32(0x47a274, 0x3f800000).unwrap();
        machine
    }

    fn prepare_depth(machine: &mut Machine, variant: u32) {
        machine.regs = [0xdeadbeef, BASE + 12, 40, 0, INITIAL_SP, 0, 0, 0];
        machine.flags = 0xad7;
        machine.steps = 0;
        machine.slice_left = 1_000_000;
        machine.slice_stop = 0x4490b8;
        machine.slice_checkpoint = 0;
        machine.fpu = Default::default();
        for i in 0..40 {
            let depth = if (i + variant) % 5 == 0 { 0.0 } else { (i as f32 - 20.0) / 3.0 };
            machine.memory.write32(BASE + i * 32 + 8, depth.to_bits()).unwrap();
        }
    }

    fn scalar_depth(m: &mut Machine) -> u32 {
        let address = m.regs[1];
        m.tick(0x44908f).unwrap(); m.fpu.fld32(m.memory.read32(address - 4).unwrap()).unwrap();
        m.tick(0x449092).unwrap(); m.fpu.compare32_pop(m.memory.read32(0x47a280).unwrap()).unwrap();
        m.tick(0x449098).unwrap(); m.regs[0] = (m.regs[0] & 0xffff0000) | u32::from(m.fpu.status);
        m.tick(0x44909a).unwrap(); m.logic((m.regs[0] >> 8) & 0x40, 8);
        m.tick(0x44909d).unwrap();
        m.slice_left -= 1;
        if m.fpu.status & 0x4000 != 0 {
            m.tick(0x44909f).unwrap(); m.memory.write32(address, 0x3f800000).unwrap();
            m.tick(0x4490a5).unwrap();
        } else {
            m.tick(0x4490a7).unwrap(); m.fpu.fld32(m.memory.read32(0x47a274).unwrap()).unwrap();
            m.tick(0x4490ad).unwrap(); m.fpu.divide32(m.memory.read32(address - 4).unwrap()).unwrap();
            m.tick(0x4490b0).unwrap(); m.fstp32(address).unwrap();
        }
        m.slice_left -= 1;
        m.tick(0x4490b2).unwrap(); m.regs[1] = m.add(address, 32, 32);
        m.tick(0x4490b5).unwrap(); m.regs[2] = m.dec(m.regs[2], 32);
        m.tick(0x4490b6).unwrap();
        if m.regs[2] == 0 { 0x4490b8 } else { 0x44908f }
    }

    #[test]
    fn render_reciprocal_preserves_source_state() {
        let mut reference = depth_fixture(); let mut optimized = depth_fixture();
        rbo_numeric_x87::compiled_slice(|| {
            for variant in 0..5 {
                prepare_depth(&mut reference, variant); prepare_depth(&mut optimized, variant);
                loop {
                    let actual = optimized.try_render_reciprocal_depth().unwrap();
                    let mut expected = scalar_depth(&mut reference);
                    while reference.regs[2] > optimized.regs[2] {
                        reference.slice_left -= 1;
                        expected = scalar_depth(&mut reference);
                    }
                    assert_eq!(actual, expected);
                    assert_eq!(optimized.regs, reference.regs);
                    assert_eq!((optimized.flags, optimized.steps, optimized.pc, optimized.slice_left, optimized.fpu.status), (reference.flags, reference.steps, reference.pc, reference.slice_left, reference.fpu.status));
                    assert_eq!(optimized.memory.read(BASE, 1280).unwrap(), reference.memory.read(BASE, 1280).unwrap());
                    if expected == 0x4490b8 { break; }
                }
            }
            prepare_depth(&mut reference, 0); prepare_depth(&mut optimized, 0);
            reference.slice_left = 8; optimized.slice_left = 8;
            assert_eq!(optimized.try_render_reciprocal_depth(), Some(0x44908f));
            scalar_depth(&mut reference);
            while reference.regs[2] > optimized.regs[2] { reference.slice_left -= 1; scalar_depth(&mut reference); }
            assert_eq!((optimized.regs, optimized.flags, optimized.steps, optimized.slice_left, optimized.fpu.status), (reference.regs, reference.flags, reference.steps, reference.slice_left, reference.fpu.status));
            prepare_depth(&mut optimized, 0);
            optimized.memory.write32(BASE + 3 * 32 + 8, 1).unwrap();
            assert_eq!(optimized.try_render_reciprocal_depth(), Some(0x44908f));
            assert_eq!(optimized.regs[2], 37);
            let before = optimized.regs;
            assert_eq!(optimized.try_render_reciprocal_depth(), None);
            assert_eq!(optimized.regs, before);
        });
    }

    #[test]
    #[ignore = "explicit release timing benchmark"]
    fn bench_render_reciprocal_512() {
        use std::time::{Duration, Instant};
        let mut reference = depth_fixture(); let mut optimized = depth_fixture();
        let mut scalar = Duration::ZERO; let mut native = Duration::ZERO;
        rbo_numeric_x87::compiled_slice(|| {
            for variant in 0..512 {
                prepare_depth(&mut reference, variant);
                let start = Instant::now();
                while scalar_depth(&mut reference) != 0x4490b8 {}
                scalar += start.elapsed();
                prepare_depth(&mut optimized, variant);
                let start = Instant::now();
                while optimized.try_render_reciprocal_depth().unwrap() != 0x4490b8 {}
                native += start.elapsed();
                assert_eq!(optimized.memory.read(BASE, 1280).unwrap(), reference.memory.read(BASE, 1280).unwrap());
            }
        });
        eprintln!("render_reciprocal_512 scalar={:.3}ms optimized={:.3}ms speedup={:.2}x", scalar.as_secs_f64()*1000., native.as_secs_f64()*1000., scalar.as_secs_f64()/native.as_secs_f64());
    }

    const COLLECT_SOURCE: u32 = 0x610000;
    const COLLECT_SPECIAL: u32 = COUNT + 4;
    fn collect_fixture() -> Machine {
        let mut machine = fixture();
        machine.memory.map(COLLECT_SOURCE, 40 * 0x5c, Permission::ReadWrite, "render source records", &[]).unwrap();
        machine
    }
    #[test]
    fn inactive_layers_respect_head_stop_and_partial_budget() {
        for (checkpoint,budget,count) in [(0x4461f6,280,1),(0,28,4),(0,35,5),(0,280,40)] {
            let mut m=collect_fixture();
            prepare_collect(&mut m,0);
            m.memory.write(COLLECT_SOURCE,&[0;40*0x5c]).unwrap();
            m.slice_checkpoint=checkpoint;
            m.budget=budget;
            assert!(m.try_collect_render_records().is_some());
            assert_eq!(m.regs[6],count);
            assert_eq!(m.steps,7*u64::from(count));
            assert_eq!(m.slice_left,1_000_001-2*u64::from(count));
        }
    }
    fn prepare_collect(machine: &mut Machine, variant: u32) {
        machine.regs = [COUNT, COLLECT_SOURCE + 0x38, 0, 0xabc123, INITIAL_SP, COLLECT_SPECIAL, 0, BASE];
        machine.flags = 0xad7;
        machine.steps = 0;
        machine.slice_left = 1_000_000;
        machine.slice_stop = 0x44624a;
        machine.slice_checkpoint = 0;
        machine.memory.write32(COUNT, 0).unwrap();
        machine.memory.write32(COLLECT_SPECIAL, 0).unwrap();
        machine.memory.write(BASE, &[0x55; 480]).unwrap();
        for index in 0..40 {
            let record = COLLECT_SOURCE + index * 0x5c;
            let kind = (index + variant) % 4;
            machine.memory.write32(record + 0x34, u32::from(kind != 0)).unwrap();
            machine.memory.write32(record + 0x38, u32::from(kind != 1)).unwrap();
            machine.memory.write32(record + 0x28, if kind == 2 { 0xffff } else { index }).unwrap();
            machine.memory.write8(record + 0x3c, (index * 13) as u8).unwrap();
        }
    }
    fn scalar_collect(m: &mut Machine) -> u32 {
        let address = m.regs[1];
        m.tick(0x4461f6).unwrap(); m.regs[2] = m.memory.read32(address - 4).unwrap();
        m.tick(0x4461f9).unwrap(); m.logic(m.regs[2], 32);
        m.tick(0x4461fb).unwrap();
        if m.regs[2] != 0 {
            m.slice_left -= 1;
            m.tick(0x4461fd).unwrap(); let occupied = m.memory.read32(address).unwrap(); m.sub(occupied, 0, 32);
            m.tick(0x446200).unwrap();
            if occupied != 0 {
                m.slice_left -= 1;
                m.tick(0x446202).unwrap(); let tag = m.memory.read32(address - 0x10).unwrap(); m.sub(tag, 0xffff, 32);
                m.tick(0x446209).unwrap();
                m.slice_left -= 1;
                if tag == 0xffff {
                    m.tick(0x44620b).unwrap(); m.regs[2] = address - 0x38;
                    m.tick(0x44620e).unwrap(); m.memory.write32(m.regs[5], m.regs[2]).unwrap();
                    m.tick(0x446211).unwrap();
                } else {
                    m.tick(0x446213).unwrap(); m.regs[2] = m.memory.read32(m.regs[0]).unwrap();
                    m.tick(0x446215).unwrap(); m.regs[3] = address - 0x38;
                    m.tick(0x446218).unwrap(); m.regs[2] *= 3;
                    m.tick(0x44621b).unwrap(); m.memory.write32(m.regs[7] + 4*m.regs[2], m.regs[6]).unwrap();
                    m.tick(0x44621e).unwrap(); m.regs[2] = m.memory.read32(m.regs[0]).unwrap();
                    m.tick(0x446220).unwrap(); m.regs[2] *= 3;
                    m.tick(0x446223).unwrap(); m.memory.write32(m.regs[7] + 4*m.regs[2] + 4, m.regs[3]).unwrap();
                    m.tick(0x446227).unwrap(); m.regs[2] = m.logic(0, 32);
                    m.tick(0x446229).unwrap(); m.regs[2] = u32::from(m.memory.read8(address+4).unwrap());
                    m.tick(0x44622c).unwrap(); m.regs[3] = m.regs[2];
                    m.tick(0x44622e).unwrap(); m.regs[2] = m.memory.read32(m.regs[0]).unwrap();
                    m.tick(0x446230).unwrap(); m.regs[3] <<= 8;
                    m.tick(0x446233).unwrap(); m.regs[2] *= 3;
                    m.tick(0x446236).unwrap(); m.regs[3] = m.add(m.regs[3], m.regs[6], 32);
                    m.tick(0x446238).unwrap(); m.memory.write32(m.regs[7] + 4*m.regs[2] + 8, m.regs[3]).unwrap();
                    m.tick(0x44623c).unwrap(); m.regs[2] = m.memory.read32(m.regs[0]).unwrap();
                    m.tick(0x44623e).unwrap(); m.regs[2] = m.inc(m.regs[2], 32);
                    m.tick(0x44623f).unwrap(); m.memory.write32(m.regs[0], m.regs[2]).unwrap();
                }
            }
        }
        m.slice_left -= 1;
        m.tick(0x446241).unwrap(); m.regs[6] = m.inc(m.regs[6], 32);
        m.tick(0x446242).unwrap(); m.regs[1] = m.add(m.regs[1], 0x5c, 32);
        m.tick(0x446245).unwrap(); m.sub(m.regs[6], 40, 32);
        m.tick(0x446248).unwrap();
        if m.regs[6] == 40 { 0x44624a } else { 0x4461f6 }
    }
    #[test]
    fn render_collection_preserves_source_state() {
        let mut reference = collect_fixture(); let mut optimized = collect_fixture();
        for variant in 0..4 {
            for budget in [256, 1_000_000] {
                prepare_collect(&mut reference, variant); prepare_collect(&mut optimized, variant);
                reference.slice_left = budget; optimized.slice_left = budget;
                let actual = optimized.try_collect_render_records().unwrap();
                let mut expected = scalar_collect(&mut reference);
                while reference.regs[6] < optimized.regs[6] { reference.slice_left -= 1; expected = scalar_collect(&mut reference); }
                assert_eq!(actual, expected);
                assert_eq!((optimized.regs, optimized.flags, optimized.pc, optimized.steps, optimized.slice_left), (reference.regs, reference.flags, reference.pc, reference.steps, reference.slice_left));
                assert_eq!(optimized.memory.read(BASE, 480).unwrap(), reference.memory.read(BASE, 480).unwrap());
                assert_eq!(optimized.memory.read(COUNT, 8).unwrap(), reference.memory.read(COUNT, 8).unwrap());
            }
        }
    }
    #[test]
    #[ignore = "explicit release timing benchmark"]
    fn bench_render_collection_512() {
        use std::time::{Duration, Instant};
        let mut reference = collect_fixture(); let mut optimized = collect_fixture();
        let mut scalar = Duration::ZERO; let mut native = Duration::ZERO;
        for variant in 0..512 {
            prepare_collect(&mut reference, variant);
            let start = Instant::now();
            while scalar_collect(&mut reference) != 0x44624a {}
            scalar += start.elapsed();
            prepare_collect(&mut optimized, variant);
            let start = Instant::now();
            while optimized.try_collect_render_records().unwrap() != 0x44624a {}
            native += start.elapsed();
            assert_eq!(optimized.memory.read(BASE, 480).unwrap(), reference.memory.read(BASE, 480).unwrap());
        }
        eprintln!("render_collection_512 scalar={:.3}ms optimized={:.3}ms speedup={:.2}x", scalar.as_secs_f64()*1000., native.as_secs_f64()*1000., scalar.as_secs_f64()/native.as_secs_f64());
    }

}
