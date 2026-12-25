//! Bounded reference snapshot for isolated, import-free core experiments.
//! Live native sessions require a separate verified service/thread boundary.
use super::{Machine, Result};
use crate::{memory::{MemorySnapshot, SnapshotTransfer}, x87::X87State};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub struct IsolatedSnapshot {
    memory: MemorySnapshot,
    fpu: X87State,
    regs: [u32; 8],
    flags: u32,
    pc: u32,
    fs_base: u32,
    steps: u64,
    logic_updates: u64,
    slice_stop: u32,
    slice_checkpoint: u32,
    allocations: Vec<(u32, u32)>,
    heap_next: u32,
    heap_end: u32,
    active_allocations: BTreeMap<u32, u32>,
    free_heap: BTreeMap<u32, u32>,
    heap_reuses: u64,
    released_allocations: BTreeSet<u32>,
    global_allocations: BTreeSet<u32>,
    budget: u64,
    fob_context_terminations: u32,
    // Restored local execution state. Wall-clock and presentation data are
    // deliberately outside the isolated guest digest.
    fixed_step: super::fixed_step::FixedStep,
    visual: crate::presentation::VisualState,
    title_settings: super::title_settings::State,
    qpc_frequency: u64,
    services_seen: usize,
    recent_services: std::collections::VecDeque<super::RecentService>,
    last_source_file: Option<String>,
    last_source_file_size: Option<u32>,
}

impl IsolatedSnapshot {
    pub fn mapped_bytes(&self) -> usize {
        self.memory.bytes()
    }

    pub fn copied_memory(&self) -> SnapshotTransfer {
        self.memory.transfer()
    }

    pub(crate) fn worker_slots(&self) -> u16 {
        self.memory.worker_slots()
    }

    pub(crate) fn memory_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        self.memory.update_hash(&mut hash);
        hash.finalize().into()
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_regions(&self) -> Vec<(u32, u64, [u8; 32])> {
        self.memory.checkpoint_regions()
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_span_hashes(&self, base: u32, length: u32, chunk: usize) -> Result<Vec<[u8; 16]>> {
        self.memory.checkpoint_span_hashes(base, length, chunk)
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_heap_owner(&self, address: u32) -> Option<(u32, u32)> {
        let (&base, &size) = self.active_allocations.range(..=address).next_back()?;
        (address - base < size).then_some((base, size))
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_image_references(&self, pointer: u32) -> Vec<u32> {
        self.memory.checkpoint_image_references(pointer)
    }

    /// Canonical digest of this reference state. Never send the underlying
    /// guest bytes to peers or diagnostics. Not yet a live simulation digest.
    pub fn state_hash(&self) -> [u8; 32] {
        self.hash_with_mode(false)
    }

    /// Live source agreement excludes the pre-session diagnostic history.
    /// Allocator topology, CPU state and every memory page remain compared.
    pub(crate) fn source_state_hash(&self) -> [u8; 32] {
        self.hash_with_mode(true)
    }

    fn hash_with_mode(&self, source: bool) -> [u8; 32] {
        let mut hash = Sha256::new();
        if source { hash.update(b"RBO-Rebuilt source snapshot v1"); }
        else { hash.update(b"RBO-Rebuilt isolated snapshot v2"); }
        for value in self.regs {
            hash.update(value.to_le_bytes());
        }
        for value in [self.flags, self.pc, self.fs_base, self.slice_stop,
            self.slice_checkpoint, self.heap_next, self.heap_end, self.fob_context_terminations] {
            hash.update(value.to_le_bytes());
        }
        if source {
            // The live watchdog is unlimited; finite fixture budgets still
            // compare the remaining instruction allowance.
            let remaining = if self.budget == u64::MAX { u64::MAX }
                else { self.budget.saturating_sub(self.steps) };
            hash.update(remaining.to_le_bytes());
        } else {
            for value in [self.steps, self.logic_updates, self.heap_reuses, self.budget] {
                hash.update(value.to_le_bytes());
            }
        }
        self.fpu.update_snapshot_hash(&mut hash);
        self.update_allocator_hash(&mut hash, source);
        self.memory.update_hash(&mut hash);
        hash.finalize().into()
    }
    fn update_allocator_hash(&self, hash: &mut Sha256, source: bool) {
        fn pairs(hash: &mut Sha256, count: usize, values: impl Iterator<Item = (u32, u32)>) {
            hash.update((count as u64).to_le_bytes());
            for (key, value) in values {
                hash.update(key.to_le_bytes());
                hash.update(value.to_le_bytes());
            }
        }
        if !source { pairs(hash, self.allocations.len(), self.allocations.iter().copied()); }
        pairs(hash, self.active_allocations.len(), self.active_allocations.iter().map(|(&k,&v)| (k,v)));
        pairs(hash, self.free_heap.len(), self.free_heap.iter().map(|(&k,&v)| (k,v)));
        for set in [&self.released_allocations, &self.global_allocations] {
            hash.update((set.len() as u64).to_le_bytes());
            for value in set {
                hash.update(value.to_le_bytes());
            }
        }
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_execution_hashes(&self) -> [[u8; 32]; 2] {
        let mut cpu = Sha256::new();
        for value in self.regs.into_iter().chain([self.flags, self.pc, self.fs_base,
            self.slice_stop, self.slice_checkpoint, self.fob_context_terminations]) {
            cpu.update(value.to_le_bytes());
        }
        let remaining = if self.budget == u64::MAX { u64::MAX }
            else { self.budget.saturating_sub(self.steps) };
        cpu.update(remaining.to_le_bytes());
        self.fpu.update_snapshot_hash(&mut cpu);
        let mut allocator = Sha256::new();
        allocator.update(self.heap_next.to_le_bytes());
        allocator.update(self.heap_end.to_le_bytes());
        self.update_allocator_hash(&mut allocator, true);
        [cpu.finalize().into(), allocator.finalize().into()]
    }

}

impl Machine {
    fn check_isolated_snapshot_boundary(&self) -> Result<()> {
        // An import-free fixture cannot have an outstanding host API request.
        // Live diagnostics/clock/visual state and thread contexts require their
        // own contracts before restoring a running game.
        if self.live_diagnostics || !self.imports.entries.is_empty() ||
            self.services_seen != 0 || self.slice_left != 0 ||
            self.qpc_frequency != 0 || self.fixed_step.has_active_clock() || self.visual.wide
        {
            return Err("Snapshot is currently limited to an isolated import-free core boundary".into());
        }
        Ok(())
    }

    pub fn capture_isolated_snapshot(&mut self, maximum_bytes: usize) -> Result<IsolatedSnapshot> {
        self.check_isolated_snapshot_boundary()?;
        self.capture_owned_execution(maximum_bytes, 0)
    }

    /// Only the cooperative execution owner may call this at an API/slice
    /// boundary. It owns every worker context and virtual service state.
    pub(crate) fn capture_owned_execution(&mut self, maximum_bytes: usize, worker_slots: u16) -> Result<IsolatedSnapshot> {
        if self.slice_left != 0 || self.source_tick.is_some() {
            return Err("Guest slice or synchronized source tick is still active".into());
        }
        Ok(IsolatedSnapshot {
            memory: if worker_slots == 0 {
                self.memory.capture_isolated_snapshot(maximum_bytes)?
            } else {
                self.memory.capture_owned_snapshot(maximum_bytes, worker_slots)?
            },
            fpu: self.fpu.clone(),
            regs: self.regs,
            flags: self.flags,
            pc: self.pc,
            fs_base: self.fs_base,
            steps: self.steps,
            logic_updates: self.logic_updates,
            slice_stop: self.slice_stop,
            slice_checkpoint: self.slice_checkpoint,
            allocations: self.allocations.clone(),
            heap_next: self.heap_next,
            heap_end: self.heap_end,
            active_allocations: self.active_allocations.clone(),
            free_heap: self.free_heap.clone(),
            heap_reuses: self.heap_reuses,
            released_allocations: self.released_allocations.clone(),
            global_allocations: self.global_allocations.clone(),
            budget: self.budget,
            fob_context_terminations: self.fob_context_terminations,
            fixed_step: self.fixed_step.clone(),
            visual: self.visual.clone(),
            title_settings: self.title_settings.clone(),
            qpc_frequency: self.qpc_frequency,
            services_seen: self.services_seen,
            recent_services: self.recent_services.clone(),
            last_source_file: self.last_source_file.clone(),
            last_source_file_size: self.last_source_file_size,
        })
    }

    pub fn restore_isolated_snapshot(&mut self, snapshot: &IsolatedSnapshot) -> Result<SnapshotTransfer> {
        self.check_isolated_snapshot_boundary()?;
        if snapshot.worker_slots() != 0 {
            return Err("Isolated restore cannot install worker contexts".into());
        }
        self.restore_owned_execution(snapshot, 0)
    }

    pub(crate) fn restore_owned_execution(&mut self, snapshot: &IsolatedSnapshot, current_worker_slots: u16) -> Result<SnapshotTransfer> {
        if self.slice_left != 0 { return Err("Guest slice is still active".into()); }
        self.memory.check_owned_snapshot_boundary(current_worker_slots)?;
        // Prepare allocator metadata before changing guest pages.
        let allocations = snapshot.allocations.clone();
        let active_allocations = snapshot.active_allocations.clone();
        let free_heap = snapshot.free_heap.clone();
        let released_allocations = snapshot.released_allocations.clone();
        let global_allocations = snapshot.global_allocations.clone();
        let transfer = if snapshot.worker_slots() == 0 && current_worker_slots == 0 {
            self.memory.restore_isolated_snapshot(&snapshot.memory)?
        } else {
            self.memory.restore_owned_snapshot(&snapshot.memory, current_worker_slots)?
        };
        self.fpu = snapshot.fpu.clone();
        self.regs = snapshot.regs;
        self.flags = snapshot.flags;
        self.pc = snapshot.pc;
        self.fs_base = snapshot.fs_base;
        self.steps = snapshot.steps;
        self.logic_updates = snapshot.logic_updates;
        self.slice_stop = snapshot.slice_stop;
        self.slice_checkpoint = snapshot.slice_checkpoint;
        self.allocations = allocations;
        self.heap_next = snapshot.heap_next;
        self.heap_end = snapshot.heap_end;
        self.active_allocations = active_allocations;
        self.free_heap = free_heap;
        self.heap_reuses = snapshot.heap_reuses;
        self.released_allocations = released_allocations;
        self.global_allocations = global_allocations;
        self.budget = snapshot.budget;
        self.fob_context_terminations = snapshot.fob_context_terminations;
        self.fixed_step = snapshot.fixed_step.clone();
        self.source_tick = None;
        self.visual = snapshot.visual.clone();
        self.title_settings = snapshot.title_settings.clone();
        self.qpc_frequency = snapshot.qpc_frequency;
        self.services_seen = snapshot.services_seen;
        self.recent_services = snapshot.recent_services.clone();
        self.last_source_file = snapshot.last_source_file.clone();
        self.last_source_file_size = snapshot.last_source_file_size;
        // Full service traces are diagnostics, not executable history.
        self.services.clear();
        self.rotations = Default::default();
        self.texture_row = None;
        self.profiler = Default::default();
        self.logic_timestamp = None;
        Ok(transfer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Flow, Memory, Permission};
    use std::time::Instant;

    const FRAME: u32 = 0x1000;
    const STOP: u32 = 0x1010;
    const INPUT: u32 = 0x2000;
    const STATE: u32 = 0x2004;
    const LIMIT: usize = 128 * 1024 * 1024;

    fn fixture() -> Machine {
        let mut memory = Memory::default();
        memory.map(0x2000, 0x100, Permission::ReadWrite, "synthetic simulation", &[]).unwrap();
        let mut machine = Machine::from_image(memory, vec![], b"", false).unwrap();
        machine.pc = FRAME;
        machine
    }

    // Deliberately synthetic tick. It exercises allocation, quarantine, guest
    // memory and x87 state without calling game code or native services.
    fn dispatch(machine: &mut Machine) -> Result<Flow> {
        machine.tick(FRAME)?;
        let input = machine.memory.read32(INPUT)?;
        let previous = machine.memory.read32(STATE)?;
        let address = machine.allocate(32)?;
        machine.memory.write32(address, previous ^ input)?;
        machine.memory.write32(STATE, previous.wrapping_mul(31).wrapping_add(input))?;
        machine.fpu.fld32((input as f32).to_bits())?;
        machine.fpu.fstp32()?;
        machine.regs[0] = machine.memory.read32(address)?;
        machine.release(address)?;
        machine.record_logic_update();
        Ok(Flow::Jump(STOP))
    }

    fn step(machine: &mut Machine, input: u32) {
        machine.pc = FRAME;
        machine.memory.write32(INPUT, input).unwrap();
        assert!(matches!(machine.advance(dispatch, STOP).unwrap(), super::super::Suspension::Stopped));
    }

    #[test]
    fn equal_inputs_and_restore_replay_produce_identical_core_hashes() {
        let mut left = fixture();
        let mut right = fixture();
        let started = Instant::now();
        let baseline = left.capture_isolated_snapshot(LIMIT).unwrap();
        let capture_ms = started.elapsed().as_secs_f64() * 1000.0;
        let initial_hash = baseline.state_hash();
        assert_eq!(right.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), initial_hash);
        let mut expected_ticks = Vec::new();
        for input in [1, 2, 7, 4] {
            step(&mut left, input);
            step(&mut right, input);
            let left_hash = left.capture_isolated_snapshot(LIMIT).unwrap().state_hash();
            assert_eq!(right.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), left_hash);
            expected_ticks.push(left_hash);
        }
        let expected = *expected_ticks.last().unwrap();
        step(&mut left, 99);
        assert_ne!(left.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), expected);
        let started = Instant::now();
        left.restore_isolated_snapshot(&baseline).unwrap();
        let restore_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(left.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), initial_hash);
        let mut replay_elapsed = std::time::Duration::ZERO;
        for (index, input) in [1, 2, 7, 4].into_iter().enumerate() {
            let started = Instant::now();
            step(&mut left, input);
            replay_elapsed += started.elapsed();
            assert_eq!(left.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), expected_ticks[index]);
        }
        let replay_ms = replay_elapsed.as_secs_f64() * 1000.0;
        assert_eq!(left.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), expected);
        eprintln!("isolated_snapshot mapped_bytes={} capture_ms={capture_ms:.3} restore_ms={restore_ms:.3} replay_four_ticks_ms={replay_ms:.3}", baseline.mapped_bytes());
    }

    #[test]
    fn snapshot_rejects_budget_and_native_leases_and_restores_quarantine() {
        let mut machine = fixture();
        assert!(machine.capture_isolated_snapshot(1).is_err());
        let pointer = machine.allocate(16).unwrap();
        machine.fpu.fld32(3.25f32.to_bits()).unwrap();
        machine.release(pointer).unwrap();
        let saved = machine.capture_isolated_snapshot(LIMIT).unwrap();
        assert!(machine.memory.read32(pointer).is_err());
        assert_eq!(machine.allocate(16).unwrap(), pointer);
        machine.memory.write32(pointer, 123).unwrap();
        machine.fpu.fstp32().unwrap();
        machine.restore_isolated_snapshot(&saved).unwrap();
        assert!(machine.memory.read32(pointer).is_err());
        assert_eq!(machine.fpu.fstp32().unwrap(), 3.25f32.to_bits());
        assert_eq!(machine.allocate(16).unwrap(), pointer);
        machine.memory.map_texture_lock(&[0; 4]).unwrap();
        assert!(machine.capture_isolated_snapshot(LIMIT).is_err());
        assert!(machine.restore_isolated_snapshot(&saved).is_err());
    }

    #[test]
    fn incremental_snapshot_benchmark() {
        let mut machine = fixture();
        let started = Instant::now();
        let baseline = machine.capture_isolated_snapshot(LIMIT).unwrap();
        let baseline_ms = started.elapsed().as_secs_f64() * 1000.;
        assert_eq!(baseline.copied_memory().bytes, baseline.mapped_bytes());
        eprintln!("snapshot_baseline bytes={} pages={} capture_ms={baseline_ms:.3}",
            baseline.copied_memory().bytes, baseline.copied_memory().pages);
        for (layout, stride) in [("contiguous", 1usize), ("spread", 257)] {
            for count in [1usize, 16, 64, 256, 1024] {
                let mut captures = Vec::new();
                let mut restores = Vec::new();
                let mut restore_bytes = 0;
                for run in 1..=24 {
                    for index in 0..count {
                        let page = index * stride % (super::super::HEAP_SIZE as usize / 4096);
                        machine.memory.write32(super::super::HEAP_BASE + (page * 4096) as u32, run).unwrap();
                    }
                    let start = Instant::now();
                    let changed = machine.capture_isolated_snapshot(LIMIT).unwrap();
                    captures.push(start.elapsed().as_secs_f64()*1000.);
                    assert_eq!(changed.copied_memory().pages, count);
                    assert_eq!(changed.copied_memory().bytes, count * 4096);
                    let start = Instant::now();
                    let transfer = machine.restore_isolated_snapshot(&baseline).unwrap();
                    restores.push(start.elapsed().as_secs_f64()*1000.);
                    assert_eq!(transfer.pages, count);
                    restore_bytes = transfer.bytes;
                    assert_eq!(machine.memory.read32(super::super::HEAP_BASE).unwrap(), 0);
                    std::hint::black_box(&changed);
                }
                let summarize = |mut values: Vec<f64>| {
                    values.sort_by(f64::total_cmp);
                    (values.iter().sum::<f64>() / values.len() as f64,
                        values[(values.len() * 95).div_ceil(100) - 1])
                };
                let (capture_avg, capture_p95) = summarize(captures);
                let (restore_avg, restore_p95) = summarize(restores);
                eprintln!("snapshot_incremental layout={layout} dirty_pages={count} capture_bytes={} restore_bytes={restore_bytes} capture_avg_ms={capture_avg:.3} capture_p95_ms={capture_p95:.3} restore_avg_ms={restore_avg:.3} restore_p95_ms={restore_p95:.3}", count*4096);
            }
        }
        assert_eq!(machine.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), baseline.state_hash());
    }

    #[test]
    fn retained_history_restores_nonadjacent_frames_and_branches() {
        let mut machine = fixture();
        let mut history = vec![machine.capture_isolated_snapshot(LIMIT).unwrap()];
        for frame in 1..=16u32 {
            for index in 0..8u32 {
                let page = (frame * 251 + index * 257) % 16384;
                machine.memory.write32(super::super::HEAP_BASE + page * 4096, frame).unwrap();
            }
            history.push(machine.capture_isolated_snapshot(LIMIT).unwrap());
            assert_eq!(history.last().unwrap().copied_memory().pages, 8);
        }
        let restored = machine.restore_isolated_snapshot(&history[4]).unwrap();
        assert_eq!(restored.pages, 12 * 8);
        assert_eq!(machine.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), history[4].state_hash());
        machine.memory.write32(super::super::HEAP_BASE, 999).unwrap();
        let branch = machine.capture_isolated_snapshot(LIMIT).unwrap();
        assert_eq!(branch.copied_memory().pages, 1);
        machine.restore_isolated_snapshot(&history[16]).unwrap();
        assert_eq!(machine.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), history[16].state_hash());
        machine.restore_isolated_snapshot(&branch).unwrap();
        assert_eq!(machine.memory.read32(super::super::HEAP_BASE).unwrap(), 999);
        assert_eq!(machine.capture_isolated_snapshot(LIMIT).unwrap().state_hash(), branch.state_hash());
    }
}
