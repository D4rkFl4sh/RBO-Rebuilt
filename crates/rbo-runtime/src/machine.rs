//! Group: guest CPU effects and compiled-block dispatcher. Not an instruction interpreter.
use crate::{image::Import, services::import_request, Host, Memory, Permission, Result};
use serde::Serialize;

pub const STACK_BASE: u32 = 0x70000000;
pub const STACK_SIZE: u32 = 0x10000;
pub const INITIAL_SP: u32 = STACK_BASE + 0xF000;
pub const INPUT_BASE: u32 = 0x71000000;
pub const HEAP_BASE: u32 = 0x30000000;
// Start Game resource loading exceeds the earlier 32 MiB startup-only budget.
// Keep a finite nonoverlapping 64 MiB arena, still within Memory's 128 MiB
// aggregate mapping limit. Only explicitly released ranges may be reused.
pub const HEAP_SIZE: u32 = 0x4000000;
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
pub struct PendingService {
    pub request: crate::Request,
    pc: u32,
    sp: u32,
    return_to: u32,
    cleanup: u32,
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
#[derive(Debug)]
pub struct RecentService {pub pc:u32,pub kind:std::mem::Discriminant<crate::Request>,pub result:u32}
pub struct Machine {
    pub fpu: crate::x87::X87State,
    pub regs: [u32; 8],
    pub flags: u32,
    pub pc: u32,
    pub fs_base: u32,
    pub steps: u64,
    /// Host-only count of observed source gameplay updates; never a game clock.
    pub logic_updates: u64,
    pub visual:crate::presentation::VisualState,
    pub memory: Memory,
    imports: ImportLookup,
    profiler:crate::profiling::Profiler,
    pub services: Vec<ServiceTrace>,
    live_diagnostics:bool,
    services_seen:usize,
    recent_services:std::collections::VecDeque<RecentService>,
    last_source_file:Option<String>,
    last_source_file_size:Option<u32>,
    pub allocations: Vec<(u32, u32)>,
    heap_next: u32,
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
        let mut machine = Self {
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
            visual:Default::default(),
            memory,
            imports: ImportLookup::new(imports),
            profiler:Default::default(),
            services: vec![],
            live_diagnostics:false,services_seen:0,recent_services:Default::default(),last_source_file:None,last_source_file_size:None,
            allocations: vec![],
            released_allocations: std::collections::BTreeSet::new(),
            global_allocations: std::collections::BTreeSet::new(),
            heap_next: HEAP_BASE,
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
    pub fn visual_comparison(&self,pc:u32,value:u32)->u32{
        if !self.visual.wide{return value;}
        self.visual.comparison(pc,value,self.memory.read32(0xd7d0c8).ok())
    }
    pub fn push32(&mut self, v: u32) -> Result<()> {
        let sp = self.regs[4].wrapping_sub(4);
        self.memory.write32(sp, v)?;
        self.regs[4] = sp;
        Ok(())
    }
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
        if index>=8||value>=8||pointer>=8||index==value||index==pointer||value==pointer{return None;}
        let start=self.regs[index];let count=self.memory.read32(count_address).ok()?;
        if start>i32::MAX as u32||count>i32::MAX as u32||start>=count{return None;}
        let base=self.memory.read32(pointer_address).ok()?;
        let address=base.checked_add(start.checked_mul(4)?)?;
        let max=(count-start).min(256);
        let bytes=self.memory.read(address,(max*4)as usize).ok()?;
        let n=bytes.chunks_exact(4).take_while(|v|*v==[255,255,255,255]).count()as u32;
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
        if self.regs[3]!=0{return None;}
        let limit=self.regs[0];let index=self.memory.read32(index_address).ok()?;
        if limit>i32::MAX as u32||index>=limit{return None;}
        let base=self.memory.read32(base_address).ok()?;let offset=self.regs[6];
        if self.memory.read32(offset_address).ok()?!=offset{return None;}
        let max=(limit-index).min(256);let span=max.checked_mul(32)?;
        let start=base.checked_add(offset)?;let end=start.checked_add(span)?;
        let next_offset=offset.checked_add(span)?;
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        if offset_address!=index_address.checked_add(4)?||!disjoint(index_address,8,base_address,4)||!disjoint(index_address,8,start,span){return None;}
        self.memory.validate_write(index_address,8).ok()?;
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
        // Hot active records must fall back immediately. Avoid probing a whole
        // inactive batch twice when its very first callback is already live.
        let first_base=self.memory.read32(base_address).ok()?;
        let first=first_base.checked_add(self.regs[6])?;
        let count=self.memory.read32(first.checked_add(8)?).ok()? as i32;
        if count>0{
            if count>4096{return None;}
            let pointer=self.memory.read32(first.checked_add(12)?).ok()?;
            if self.memory.read32(pointer).ok()?!=u32::MAX{return None;}
        }
        if let Some(next)=self.scan_empty_records32(base_address,index_address,offset_address,last_pc,head,exit){return Some(next);}
        if self.regs[3]!=0{return None;}
        let limit=self.regs[0];let index=self.memory.read32(index_address).ok()?;
        if limit>i32::MAX as u32||index>=limit||self.memory.read32(limit_address).ok()?!=limit{return None;}
        let base=self.memory.read32(base_address).ok()?;let offset=self.regs[6];
        if self.memory.read32(offset_address).ok()?!=offset||offset_address!=index_address.checked_add(4)?{return None;}
        let max=(limit-index).min(256);let span=max.checked_mul(32)?;let start=base.checked_add(offset)?;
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
                if !slots.chunks_exact(4).all(|v|v==[255,255,255,255]){break;}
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
        let(mut count,mut ticks,mut last_value,mut last_key)=(0u32,0u64,0u32,None);
        for i in start..14{
            let address=base.checked_add(offset)?.checked_add((i-start)*4)?;
            if !safe(address,4){return None;}
            match self.memory.read32(address).ok()?{
                0=>{last_value=0;ticks+=10;},
                1=>{
                    let object=self.memory.read32(0xd7c00c).ok()?.checked_add(32)?;
                    let key_address=base.checked_add(self.regs[3].checked_add(i)?.checked_mul(4)?)?.checked_sub(56)?;
                    if !safe(object,4)||!safe(key_address,4){return None;}
                    let key=self.memory.read32(key_address).ok()?;if key>255{return None;}
                    let keys=self.memory.read32(object).ok()?.checked_add(key)?;if !safe(keys,1){return None;}
                    if self.memory.read8(keys).ok()?&128!=0{break;}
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
        let mut lut=[[0u16;256];4];for(c,address)in tables.iter().enumerate(){let Ok(data)=self.memory.read(*address,512)else{return false;};for(i,b)in data.chunks_exact(2).enumerate(){lut[c][i]=u16::from_le_bytes([b[0],b[1]]);}}
        let mut output=Vec::with_capacity((n as usize-1)*2);for p in input.chunks_exact(4).take(n as usize-1){let v=lut[0][p[0]as usize]|lut[1][p[1]as usize]|lut[2][p[2]as usize]|lut[3][p[3]as usize];output.extend_from_slice(&v.to_le_bytes());}
        if self.memory.write(dst,&output).is_err(){return false;}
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
        let mut output=Vec::with_capacity((n as usize-1)*2);
        for pixel in input.chunks_exact(4).take(n as usize-1){let mut packed=0u16;for c in 0..4{let i=c*512+pixel[c]as usize*2;packed|=u16::from_le_bytes([table[i],table[i+1]]);}output.extend_from_slice(&packed.to_le_bytes());}
        if self.memory.write(dst,&output).is_err(){return false;}
        self.regs[6]+=n-1;self.regs[7]+=2*(n-1);self.steps+=u64::from(n-1)*63;self.pc=0x412927;true
    }
    // Checked source image blit, directBGRA32 or indexed palette; final pixel scalar.
    pub fn try_blit_row16(&mut self)->bool{
        let sp=self.regs[4];let start=self.regs[6];let end=self.regs[3];
        let Some(n)=end.checked_sub(start)else{return false;};if !(4..=4096).contains(&n){return false;}
        if self.steps.checked_add(u64::from(n)*67).is_none_or(|v|v>self.budget){return false;}
        let Some(top)=sp.checked_add(0x8e8)else{return false;};let Some(bottom)=sp.checked_sub(52)else{return false;};
        let read=|off:u32|sp.checked_add(off).and_then(|a|self.memory.read32(a).ok());
        if !matches!(read(0x8e4),Some(0|1)){return false;}
        let(Some(src),Some(width))=(read(0x8cc),Some(end))else{return false;};
        let format=read(0x8e4).unwrap();let ticks=if format==0{63}else{67};
        let Some(offset)=self.regs[5].checked_mul(width).and_then(|v|v.checked_add(start)).and_then(|v|v.checked_mul(if format==0{4}else{1}))else{return false;};
        let Some(src)=src.checked_add(offset)else{return false;};let dst=self.regs[7];
        let disjoint=|a:u32,n:u32,b:u32,m:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(m)<=u64::from(a);
        if !disjoint(src,n*if format==0{4}else{1},bottom,top-bottom)||!disjoint(dst,n*2,bottom,top-bottom)||!disjoint(src,n*if format==0{4}else{1},dst,n*2){return false;}
        if self.memory.read(bottom,(top-bottom)as usize).is_err()||self.memory.validate_write(bottom,92).is_err()||self.memory.validate_write(dst,(n*2)as usize).is_err(){return false;}
        let Ok(table)=self.memory.read(sp+0xc2,2048)else{return false;};let Ok(input)=self.memory.read(src,(n*if format==0{4}else{1})as usize)else{return false;};
        let palette=if format==1{
            let Some(p)=read(0x8e0)else{return false;};
            if !disjoint(p,1024,bottom,top-bottom)||!disjoint(p,1024,dst,n*2){return false;}
            let Ok(bytes)=self.memory.read(p,1024)else{return false;};Some(bytes)
        }else{None};
        let mut output=Vec::with_capacity((n as usize-1)*2);
        for i in 0..n as usize-1{
            let pixel=if let Some(p)=palette{let index=input[i]as usize;[p[index*4],p[index*4+1],p[index*4+2],if index==0{0}else{255}]}else{[input[i*4+2],input[i*4+1],input[i*4],input[i*4+3]]};
            let mut packed=0u16;for c in 0..4{let k=c*512+pixel[c]as usize*2;packed|=u16::from_le_bytes([table[k],table[k+1]]);}output.extend_from_slice(&packed.to_le_bytes());
        }
        if self.memory.write(dst,&output).is_err(){return false;}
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
        let mut last_key=0; let mut last_pressed=false; let mut pressed_mask=0u32;
        let mut steps=remaining as u64*15;
        for i in 0..remaining {
            let key=self.memory.read32(cursor+i as u32*4).ok()?;
            if key>255 { return None; }
            let address=keys.checked_add(key)?;
            if !disjoint(stack,8,address,1)||!disjoint(MASK,4,address,1) { return None; }
            let pressed=self.memory.read8(address).ok()? & 0x80 != 0;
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
    /// Reviewed perspective prefixes; all preconditions precede effects so
    /// unsupported operands, memory and short budgets retain scalar behavior.
    pub fn try_project_axis32(&mut self,pcs:&[u32],origin:u32,coordinate:u32,scale:u32,reload:Option<u32>,horizontal:bool)->Result<bool>{
        if pcs.len()!=if horizontal{11}else{9}||self.steps.checked_add(pcs.len()as u64).is_none_or(|s|s>self.budget)||self.memory.validate_write(coordinate,4).is_err(){return Ok(false);}
        let Ok(origin)=self.memory.read32(origin)else{return Ok(false);};let Ok(value)=self.memory.read32(coordinate)else{return Ok(false);};let Ok(scale)=self.memory.read32(scale)else{return Ok(false);};
        if let Some(address)=reload{if self.memory.read32(address).is_err(){return Ok(false);}}
        let Some(result)=self.fpu.try_project_axis32(origin as i32,value,scale as i32)else{return Ok(false);};
        self.memory.write32(coordinate,result)?;
        if horizontal{self.regs[2]=self.add(self.regs[2],32,32);self.regs[1]=self.add(self.regs[1],32,32);self.regs[6]=self.dec(self.regs[6],32);}else if let Some(address)=reload{self.regs[0]=self.memory.read32(address)?;}
        self.steps+=pcs.len()as u64;self.pc=*pcs.last().unwrap();Ok(true)
    }
    /// Checked source translation/projection contribution. Reads precede the
    /// store, and an optional pointer reload follows it, preserving aliases.
    pub fn try_project_offset32(&mut self,pcs:&[u32],origin:u32,translation:u32,divisor:u32,scale:u32,coordinate:u32,reload:Option<u32>)->Result<bool>{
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
    pub fn dot_statistics(&self)->[u64;2]{self.profiler.dot_counts()}
    /// Group: reviewed CRT numeric conversion. Preserve the existing checked
    /// FISTP64 arithmetic, both control words, all16stack bytes and final flags.
    /// Partial budgets/faults retain the complete source implementation.
    pub fn try_truncate_i64_frame(&mut self,pcs:&[u32;16])->Result<bool>{
        if self.steps.checked_add(16).is_none_or(|n|n>self.budget)||self.fpu.wait().is_err(){return Ok(false);}
        let Some(frame)=self.regs[4].checked_sub(16)else{return Ok(false);};
        if self.memory.validate_write(frame,16).is_err(){return Ok(false);}
        let mut candidate=self.fpu.clone();let control=candidate.control;let truncate=control|0x0c00;
        candidate.control=truncate;let Ok(value)=candidate.fistp64()else{return Ok(false);};candidate.control=control;
        let mut bytes=[0u8;16];bytes[..8].copy_from_slice(&value.to_le_bytes());bytes[8..10].copy_from_slice(&truncate.to_le_bytes());bytes[10..12].copy_from_slice(&control.to_le_bytes());bytes[12..].copy_from_slice(&self.regs[5].to_le_bytes());
        self.memory.write(frame,&bytes)?;
        self.add(self.regs[4]-4,0xfffffff4,32);self.logic(u32::from(control>>8)|12,8);
        self.fpu=candidate;self.regs[0]=value as u32;self.regs[2]=(value>>32)as u32;self.steps+=16;self.pc=pcs[15];Ok(true)
    }
    /// Group: source vertex transform/depth clipping. Cache only disjoint
    /// inputs; retain original ordered X/Y sums and extended depth comparison.
    /// Every rejected guard leaves virtual state unchanged for scalar fallback.
    pub fn try_vertex_depth32(&mut self,pcs:&[u32;35],plan:&[[[u8;2];3];3],matrix_pointer:u32,threshold:u32)->Result<bool>{
        if !self.fpu.is_empty()||self.steps.checked_add(35).is_none_or(|n|n>self.budget){return Ok(false);}
        let(source,destination)=(self.regs[2],self.regs[1]);
        let Ok(matrix)=self.memory.read32(matrix_pointer)else{return Ok(false);};
        let disjoint=|a:u32,an:u32,b:u32,bn:u32|u64::from(a)+u64::from(an)<=u64::from(b)||u64::from(b)+u64::from(bn)<=u64::from(a);
        if !disjoint(destination,12,source,12)||!disjoint(destination,12,matrix,60)||!disjoint(destination,12,matrix_pointer,4)||!disjoint(destination,12,threshold,4){return Ok(false);}
        let mut inputs=[0u32;32];
        for(base,index,length)in[(source,0,12),(matrix,16,60)]{
            let Ok(bytes)=self.memory.read(base,length)else{return Ok(false);};
            for(i,bytes)in bytes.chunks_exact(4).enumerate(){inputs[index+i]=u32::from_le_bytes(bytes.try_into().unwrap());}
        }
        let Ok(threshold)=self.memory.read32(threshold)else{return Ok(false);};
        let Ok(destination_bytes) = self.memory.writable_bytes(destination, 12) else {
            return Ok(false);
        };
        let mut rows = [[[0u32; 2]; 3]; 3];
        for (row, expression) in rows.iter_mut().zip(plan) {
            for (values, pair) in row.iter_mut().zip(expression) {
                for (value, &index) in values.iter_mut().zip(pair) {
                    if !(index < 3 || (16..31).contains(&index)) {
                        return Ok(false);
                    }
                    *value = inputs[usize::from(index)];
                }
            }
        }
        let Some(values) = self.fpu.try_vertex_transform32(&rows, inputs[30], threshold) else {
            return Ok(false);
        };
        for (word, value) in destination_bytes.chunks_exact_mut(4).zip(values) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=(matrix&0xffff0000)|u32::from(self.fpu.status);
        self.logic((self.regs[0]>>8)&64,8);self.steps+=35;self.pc=pcs[34];
        for _ in 0..2{self.profiler.dot(true);}Ok(true)
    }
    /// Group: affine matrix expressions. The reviewed source writes a3x3
    /// portion of matrices with four-word row strides. Preserve padding and
    /// source product order; only batch disjoint, fully accessible spans.
    pub fn try_affine3x3_products32(&mut self,pcs:&[u32;85],plan:&[[[u8;2];3];9])->Result<bool>{
        if !self.fpu.is_empty()||self.steps.checked_add(85).is_none_or(|n|n>self.budget){return Ok(false);}
        let Some(arguments)=self.regs[4].checked_add(4)else{return Ok(false);};
        let Ok(arguments)=self.memory.read(arguments,12)else{return Ok(false);};
        let word=|bytes:&[u8]|u32::from_le_bytes(bytes.try_into().unwrap());
        let destination=word(&arguments[..4]);let left=word(&arguments[4..8]);let right=word(&arguments[8..12]);
        let disjoint=|a:u32,b:u32|u64::from(a)+44<=u64::from(b)||u64::from(b)+44<=u64::from(a);
        if !disjoint(destination,left)||!disjoint(destination,right){return Ok(false);}
        let mut inputs = [0u32; 32];
        for(base,index)in[(left,0),(right,16)]{
            let Ok(bytes)=self.memory.read(base,44)else{return Ok(false);};
            for(i,bytes)in bytes.chunks_exact(4).enumerate(){inputs[index+i]=word(bytes);}
        }
        let mut rows=[[[0u32;2];3];9];
        for(i,expression)in plan.iter().enumerate(){
            for(j,pair)in expression.iter().enumerate(){for(k,&index)in pair.iter().enumerate(){
                if index>=32||index%16>=11||index%4==3{return Ok(false);}
                rows[i][j][k]=inputs[usize::from(index)];
            }}
        }
        let Ok(output) = self.memory.writable_bytes(destination, 44) else {
            return Ok(false);
        };
        // A failed calculation leaves the FPU intact. On success the checked
        // mutable span makes the remaining stores infallible.
        let Some(values) = self.fpu.try_product_rows32(&rows) else {
            return Ok(false);
        };
        for (i, value) in values.into_iter().enumerate() {
            let offset = (i / 3 * 4 + i % 3) * 4;
            output[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=left;self.regs[1]=right;self.regs[2]=destination;
        self.steps+=85;self.pc=pcs[84];for _ in 0..9{self.profiler.dot(true);}Ok(true)
    }
    /// Group: source410430..41052C scratch matrix. Destination copy remains in
    /// the source, including every alias/fault and its final FLD/FSTP status.
    /// Only the disjoint, bounded84-instruction computation is batched.
    pub fn try_scratch_affine3x3(&mut self,pcs:&[u32;84],plan:&[[[u8;2];3];9])->Result<bool>{
        const SCRATCH:u32=0x808ccc;
        if !self.fpu.is_empty()||self.steps.checked_add(84).is_none_or(|n|n>self.budget){return Ok(false);}
        let Some(arguments)=self.regs[4].checked_add(4)else{return Ok(false);};
        let disjoint=|a:u32,n:u32,b:u32,k:u32|u64::from(a)+u64::from(n)<=u64::from(b)||u64::from(b)+u64::from(k)<=u64::from(a);
        if !disjoint(SCRATCH,44,arguments,12){return Ok(false);}
        let Ok(args)=self.memory.read(arguments,12)else{return Ok(false);};
        let word=|b:&[u8]|u32::from_le_bytes(b.try_into().unwrap());
        let destination=word(&args[..4]);let left=word(&args[4..8]);let right=word(&args[8..]);
        if !disjoint(SCRATCH,44,left,44)||!disjoint(SCRATCH,44,right,44){return Ok(false);}
        let mut input=[0u32;32];
        for(base,index)in[(left,0),(right,16)]{
            let Ok(bytes)=self.memory.read(base,44)else{return Ok(false);};
            for(i,b)in bytes.chunks_exact(4).enumerate(){input[index+i]=word(b);}
        }
        let mut rows=[[[0u32;2];3];9];
        for(i,expression)in plan.iter().enumerate(){for(j,pair)in expression.iter().enumerate(){for(k,&index)in pair.iter().enumerate(){
            if index>=32||index%16>=11||index%4==3{return Ok(false);}
            rows[i][j][k]=input[usize::from(index)];
        }}}
        let Ok(output) = self.memory.writable_bytes(SCRATCH, 44) else {
            return Ok(false);
        };
        let Some(values) = self.fpu.try_product_rows32(&rows) else {
            return Ok(false);
        };
        for (i, value) in values.into_iter().enumerate() {
            let offset = (i / 3 * 4 + i % 3) * 4;
            output[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0]=destination;self.regs[1]=right;
        self.steps+=84;self.pc=pcs[83];for _ in 0..9{self.profiler.dot(true);}Ok(true)
    }
    /// Group: checked matrix expressions. Read each disjoint input matrix once,
    /// then evaluate the reviewed source operand order at guest x87 precision.
    /// Aliases, partial budgets, exceptional operands or inaccessible spans
    /// leave virtual state untouched and retain the original scalar lowering.
    pub fn try_matrix4x4_products32(&mut self,pcs:&[u32;196],plan:&[[[u8;2];4];16])->Result<bool>{
        if !self.fpu.is_empty() || self.steps.checked_add(196).is_none_or(|n|n>self.budget){return Ok(false);}
        let Some(arguments)=self.regs[4].checked_add(4)else{return Ok(false);};
        let Ok(arguments)=self.memory.read(arguments,12)else{return Ok(false);};
        let word=|bytes:&[u8]|u32::from_le_bytes(bytes.try_into().unwrap());
        let destination=word(&arguments[..4]);let left=word(&arguments[4..8]);let right=word(&arguments[8..12]);
        let disjoint=|a:u32,b:u32|u64::from(a)+64<=u64::from(b)||u64::from(b)+64<=u64::from(a);
        if !disjoint(destination,left)||!disjoint(destination,right)||self.memory.validate_write(destination,64).is_err(){return Ok(false);}
        let(mut inputs,mut output)=([0u32;32],[0u8;64]);
        for(base,index)in[(left,0),(right,16)]{
            let Ok(bytes)=self.memory.read(base,64)else{return Ok(false);};
            for(i,bytes)in bytes.chunks_exact(4).enumerate(){inputs[index+i]=word(bytes);}
        }
        let mut candidate=self.fpu.clone();
        let mut rows=[[[0u32;2];4];16];
        for(i,expression)in plan.iter().enumerate(){
            for(j,pair)in expression.iter().enumerate(){for(k,&index)in pair.iter().enumerate(){
                let Some(&value)=inputs.get(usize::from(index))else{return Ok(false);};rows[i][j][k]=value;
            }}
        }
        let Some(values)=candidate.try_product_rows32(&rows)else{return Ok(false);};
        for(i,value)in values.into_iter().enumerate(){output[i*4..i*4+4].copy_from_slice(&value.to_le_bytes());}
        // No callback or guest memory mutation occurs between checking spans
        // and this write. Commit only after every expression was supported.
        self.memory.write(destination,&output)?;self.fpu=candidate;
        self.regs[0]=left;self.regs[1]=right;self.regs[2]=destination;
        self.steps+=196;self.pc=pcs[195];
        for _ in 0..16{self.profiler.dot(true);}
        Ok(true)
    }
    /// Checked fast path emitted for a complete, uninterrupted floating-point
    /// expression. None operands denote exact1.0, used for a direct FADD term.
    /// Failed preconditions leave all observable CPU/memory/FPU state untouched.
    // Generated AOT callers supply constant instruction lists and term counts.
    // Expose this small checked kernel to cross-crate optimization so those
    // structural guards can fold without removing dynamic memory/FPU checks.
    #[inline]
    pub fn try_dot32(&mut self,pcs:&[u32],terms:&[[Option<u32>;2]],destination:u32)->Result<bool>{
        let hit=self.try_dot32_inner(pcs,terms,destination)?;self.profiler.dot(hit);Ok(hit)
    }
    #[inline]
    fn try_dot32_inner(&mut self,pcs:&[u32],terms:&[[Option<u32>;2]],destination:u32)->Result<bool>{
        if !(2..=4).contains(&terms.len()) || pcs.is_empty() || pcs.len()>12 || pcs.contains(&0x4123c0)
            || self.steps.checked_add(pcs.len()as u64).is_none_or(|s|s>self.budget)
            || !self.fpu.is_empty(){return Ok(false);}
        let mut values=[[0u32;2];4];
        for(i,pair)in terms.iter().enumerate(){for(j,address)in pair.iter().enumerate(){
            values[i][j]=match address{Some(a)=>match self.memory.read32(*a){Ok(v)=>v,Err(_)=>return Ok(false)},None=>0x3f800000};
        }}
        // Physically checked after the input reads so an alias still sees the
        // original word. A failed preflight has no effects before scalar fallback.
        let Ok(destination_bytes) = self.memory.writable_bytes(destination, 4) else {
            return Ok(false);
        };
        let Some(value) = self.fpu.try_sum_products32(&values[..terms.len()]) else {
            return Ok(false);
        };
        destination_bytes.copy_from_slice(&value.to_le_bytes());
        self.steps += pcs.len() as u64;
        self.pc = *pcs.last().unwrap();
        Ok(true)
    }
    pub fn fst32(&mut self, destination: u32) -> Result<()> {
        self.memory.validate_write(destination, 4)?;
        let value = self.fpu.fst32()?;
        self.memory.write32(destination, value)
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
    pub fn fstp32(&mut self, destination: u32) -> Result<()> {
        self.memory.validate_write(destination, 4)?;
        let value = self.fpu.fstp32()?;
        self.memory.write32(destination, value)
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
        format!("request={size} reserved={reserved} used={} capacity={HEAP_SIZE} live_requested={live} released_requested={released} reusable={reusable} reuses={} allocations={} released_allocations={} caller={:08x} recent={recent:?} last_file={last_file:?} last_file_size={last_file_size:?}",
            self.heap_next-HEAP_BASE,self.heap_reuses,self.allocations.len(),self.released_allocations.len(),self.memory.read32(self.regs[4]).unwrap_or(0))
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
        let end = self
            .heap_next
            .checked_add(reserved)
            .ok_or("Heap request wraps")?;
        if end > HEAP_BASE + HEAP_SIZE {
            return Err(format!("Bounded heap exhausted; allocation failure path not yet implemented; {}",self.heap_diagnostic(size,reserved)));
        }
        // One diagnostic per monotonic run, not a per-allocation log. Do not
        // claim that a capacity increase proves absence of a guest leak.
        if self.heap_next < HEAP_BASE+0x2000000 && end >= HEAP_BASE+0x2000000 {
            eprintln!("Guest heap reached previous32MiB budget: {}",self.heap_diagnostic(size,reserved));
        }
        let result = self.heap_next;
        self.heap_next = end;
        self.allocations.push((result, size));
        self.active_allocations.insert(result,size);
        Ok(result)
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
        rbo_numeric_x87::compiled_slice(||self.advance_cpu_slice(dispatch,stop,checkpoint,actions))
    }
    fn advance_cpu_slice(&mut self,dispatch:fn(&mut Machine)->Result<Flow>,stop:u32,checkpoint:u32,mut actions:u64)->Result<Suspension>{
        while self.pc != stop && self.pc != checkpoint {
            if actions == 0 {
                return Ok(Suspension::Yielded);
            }
            actions -= 1;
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
            let pc=self.pc;let sample=self.profiler.start();
            let result=dispatch(self);
            if let Some(start)=sample{self.profiler.end(pc,start);}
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
    pub fn enable_live_diagnostics(&mut self){self.live_diagnostics=true;self.services=Vec::new();}
    pub fn recent_services(&self)->&std::collections::VecDeque<RecentService>{&self.recent_services}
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
    fn scene_heap_crosses_startup_budget_but_preserves_finite_limit_and_quarantine() {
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
        let before=(m.heap_next,m.allocations.clone(),m.regs,m.flags);
        let error=m.allocate(16).unwrap_err();
        for field in ["request=16","reserved=16","used=67108864","capacity=67108864","live_requested=67108864","released_requested=0","allocations=2","released_allocations=0"] {
            assert!(error.contains(field),"Missing {field}: {error}");
        }
        assert_eq!((m.heap_next,m.allocations.clone(),m.regs,m.flags),before);
        assert!(m.allocate(u32::MAX).is_err());
        assert_eq!(m.allocations.len(),2);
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
 #[test]fn perspective_prefix_rejects_short_budgets_and_invalid_memory_without_effects(){
  for scenario in 0..5{let mut mem=Memory::default();mem.map(0x1000,32,Permission::ReadWrite,"projection globals",&[]).unwrap();mem.map(0x2000,32,if scenario==1{Permission::ReadOnly}else{Permission::ReadWrite},"coordinate",&0x3f800000u32.to_le_bytes()).unwrap();let mut m=Machine::from_image(mem,vec![],b"",false).unwrap();m.memory.write32(0x1000,320).unwrap();m.memory.write32(0x1004,256).unwrap();m.fpu.fld32(if scenario==4{0}else{0x3f800000}).unwrap();m.regs[1]=0x2000;m.regs[2]=0xfffffff0;m.regs[6]=3;m.flags=0x2d7;m.budget=if scenario==0{10}else{100};if scenario==2{m.memory.release_range(0x1004,4).unwrap();}
   let before=(m.regs,m.pc,m.flags,m.steps,m.fpu.status,m.fpu.top_bits().unwrap());let pcs:Vec<_>=(0..11).map(|n|0x400000+n).collect();let hit=m.try_project_axis32(&pcs,0x1000,if scenario==3{0xfffffff0}else{0x2000},0x1004,None,true).unwrap();assert!(!hit);assert_eq!((m.regs,m.pc,m.flags,m.steps,m.fpu.status,m.fpu.top_bits().unwrap()),before);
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
 #[test]fn key_batch_rejects_budget_and_alias_without_effects(){
  for alias in[false,true]{let mut m=make(4,128);if alias{m.regs[4]=0x4008;}else{m.budget=12;}
   let before=(m.regs,m.flags,m.steps,m.pc);assert!(m.try_binding_key().is_none());assert_eq!((m.regs,m.flags,m.steps,m.pc),before);
  }
 }
}
