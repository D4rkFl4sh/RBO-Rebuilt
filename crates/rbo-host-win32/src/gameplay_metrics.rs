//! Read-only Stage/Area measurements, independent of the scene-wide average.
//! Source4302B0/4302C0 selects the displayed Stage;4305E0/4621D7 selects Area.
//! No interval crossing an area, load, movie or minimization is attributed.
use rbo_runtime::Memory;
use std::{
    collections::BTreeMap,
    io::{self, Write},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

const TRACE_AREAS: [(u32, u32); 5] = [(1, 1), (6, 1), (6, 4), (8, 2), (1, 4)];
const FRAME_TRACE_LIMIT: usize = 32_768;

// One outer driver on this thread. Nested callbacks stay inside the
// service that invoked them. A Present boundary invalidates open timers.
#[derive(Default, Clone, Copy)]
struct Costs {
    ns: [u64;7],
    sampled: [u64;21],
    detailed_frames: u64,
    detailed_guest: u64,
    peak: (u64,u32),
    frames: u64,
    outside: u64,
}

#[derive(Default)]
struct Breakdown {
    children: BTreeMap<u32, (u64, u64)>,
    // sampled dispatches, elapsed ns, ns outside existing entry buckets
    functions: BTreeMap<u32, (u64,u64,u64)>,
    services: BTreeMap<(u32, &'static str), (u64,u64)>,
    logic: Vec<u64>,
    logic_count: u64,
    logic_sum: u64,
    logic_max: u64,
    nodes: u64,
    opcodes: u64,
    live_slots: u64,
    enemy_count: Option<u32>,
    residual_slots: Vec<(u32,u32,u64)>,
    read_requested: u64,
    logic_functions: BTreeMap<u32, u64>,
    scene_entries: u64,
    visible_records: u64,
    draws: u64,
}

impl Breakdown {
    fn merge(&mut self, frame: &Self, residual: &mut [u64; 17]) {
        for (&pc, &(calls, ns)) in &frame.children {
            let entry = self.children.entry(pc).or_default();
            entry.0 += calls;
            entry.1 += ns;
        }
        for (&pc, &(count, ns, other)) in &frame.functions {
            let entry = self.functions.entry(pc).or_default();
            entry.0 += count;
            entry.1 += ns;
            entry.2 += other;
            if other != 0 {
                let slot = match pc {
                    0x411490=>0,0x464c70=>1,0x448a90=>2,0x40fad0=>3,
                    0x4121f0=>4,0x440550=>5,0x40fa00=>6,0x411070=>7,
                    0x43ced0=>8,0x427960=>9,
                    0x427d50 => 10, 0x426d90 => 11, 0x40fc00 => 12,
                    0x411a58 => 13, 0x426a50 => 14, 0x428aa0 => 15,
                    _ => 16,
                };
                residual[slot] += other;
            }
        }
        for (&pc, &(count, ns)) in &frame.services {
            let entry = self.services.entry(pc).or_default();
            entry.0 += count;
            entry.1 += ns;
        }
        for &ns in &frame.logic {
            self.logic_count += 1;
            self.logic_sum += ns;
            self.logic_max = self.logic_max.max(ns);
        }
    }

    fn report(&self, (stage,area): (u32,u32), costs: &Costs) {
        for (&target, &(calls, ns)) in &self.children {
            rbo_diagnostics::line(format_args!(
                "RBO_DRAW_CHILD stage={stage} area={area} parent=00447720 target={target:08x} sampled_calls={calls} sampled_linked_ns={ns} sample_rate=0.125 estimated_ms_per_detailed_frame={:.6}",
                8.0 * ns as f64 / costs.detailed_frames.max(1) as f64 / 1e6));
        }
        let other_ns = costs.detailed_guest.saturating_sub(costs.sampled.iter().sum());
        let other_ms = other_ns as f64 * 1e-6 / costs.detailed_frames.max(1) as f64;
        let mut rows: Vec<_> = self.functions.iter().collect();
        rows.sort_unstable_by_key(|&(&pc,&(_,ns,_))| (std::cmp::Reverse(ns),pc));
        let mut residual = rows.iter().copied().filter(|(_,v)| v.2 != 0).collect::<Vec<_>>();
        residual.sort_unstable_by_key(|&(&pc,&(_,_,ns))| (std::cmp::Reverse(ns),pc));
        let other_total = self.functions.values().map(|v| v.2).sum::<u64>().max(1);
        if !residual.is_empty() {
            for (rank, (&pc, &(samples, _, ns))) in residual.iter().copied().take(30).enumerate() {
                let share = ns as f64 / other_total as f64;
                rbo_diagnostics::line(format_args!(
                    "RBO_OTHER_FUNCTION stage={stage} area={area} rank={} function={pc:08x} samples={samples} other_sample_ns={ns} other_pct={:.3} estimated_other_ms={:.6}",
                    rank + 1, 100.0 * share, other_ms * share));
            }
            let top = residual.iter().take(10).map(|(pc,v)| format!("{pc:08x}:{}",v.2))
                .collect::<Vec<_>>().join(",");
            let tail = residual.iter().skip(10).map(|(_,v)| v.2).sum::<u64>();
            rbo_diagnostics::line(format_args!(
                "RBO_OTHER_SUMMARY stage={stage} area={area} other_guest_ms={other_ms:.5} sampled_ns={other_total} top_ns={top} tail_ns={tail}"));
        }
        for (rank, (&pc,&(samples,ns,other))) in rows.into_iter().take(30).enumerate() {
            rbo_diagnostics::line(format_args!(
                "RBO_FUNCTION stage={stage} area={area} rank={} function={pc:08x} samples={samples} sampled_ns={ns} avg_dispatch_ns={} other_sample_ns={other} other_pct={:.3} estimated_other_ms={:.6} mean_stride=256",
                rank+1, ns/samples, 100.0*other as f64/other_total as f64,
                other_ms * other as f64 / other_total as f64));
        }
        for (&(pc,name),&(calls,ns)) in &self.services {
            rbo_diagnostics::line(format_args!(
                "RBO_SERVICE stage={stage} area={area} pc={pc:08x} name={name} calls={calls} total_ns={ns} avg_ns={}", ns/calls));
        }
        let count = self.logic_count;
        if count != 0 {
            rbo_diagnostics::line(format_args!(
                "RBO_UPDATE stage={stage} area={area} count={count} avg_ns={} max_ns={}",
                self.logic_sum/count, self.logic_max));
        }
    }
}

thread_local! {
    static WORK: std::cell::RefCell<Breakdown> = std::cell::RefCell::new(Breakdown::default());
    static ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static COSTS: std::cell::RefCell<Costs> = std::cell::RefCell::new(Costs::default());
    static DETAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(super) struct Phase(u64,usize,u32,Instant,&'static str);
impl Phase {
    pub(super) fn active() -> bool { ACTIVE.get() }

    pub(super) fn collect(work: &mut rbo_runtime::FrameWork) {
        if work.enemy_count.is_none() && work.scene_entries == 0 && work.dispatch_children.is_empty() && work.samples.is_empty() && work.logic_ns.is_empty() && work.nodes == 0
            && work.opcodes == 0 && work.live_slots == 0 && work.visible_records == 0 {
            return;
        }
        WORK.with_borrow_mut(|frame| {
            for (target, ns) in work.dispatch_children.drain(..) {
                let entry = frame.children.entry(target).or_default();
                entry.0 += 1;
                entry.1 += ns;
            }
            frame.residual_slots.append(&mut work.residual_slots);
            for (pc, ns, other, during_logic) in work.samples.drain(..) {
                if during_logic && DETAIL.get() {
                    *frame.logic_functions.entry(pc).or_default() += ns;
                }
                let entry = frame.functions.entry(pc).or_default();
                entry.0 += 1;
                entry.1 += ns;
                if other { entry.2 += ns; }
            }
            if let Some(count) = work.enemy_count.take() { frame.enemy_count = Some(count); }
            frame.scene_entries += std::mem::take(&mut work.scene_entries);
            frame.logic.append(&mut work.logic_ns);
            frame.nodes += std::mem::take(&mut work.nodes);
            frame.opcodes += std::mem::take(&mut work.opcodes);
            frame.live_slots += std::mem::take(&mut work.live_slots);
            frame.visible_records += std::mem::take(&mut work.visible_records);
        });
    }
    pub(super) fn start(index:usize, pc:u32) -> Self {
        Self(EPOCH.get(),index,pc,Instant::now(),"unclassified")
    }

    pub(super) fn service(index: usize, pc: u32, request: &rbo_runtime::Request) -> Self {
        use rbo_runtime::Request;
        let mut phase = Self::start(index, pc);
        if let Request::ReadFile { count, .. } = request {
            WORK.with_borrow_mut(|frame| frame.read_requested += u64::from(*count));
        }
        if matches!(index,4 | 6) {
            phase.4 = match request {
                Request::ReadFile { .. } => "read",
                Request::OpenRead { .. } => "open",
                Request::SeekFile { .. } => "seek",
                Request::FileSize { .. } => "size",
                Request::PerformanceCounter { .. } => "counter",
                Request::TimeGetTime => "time",
                Request::TickCount => "tick",
                Request::GetInputDeviceState { .. } => "input",
                Request::ReleaseAllocation { .. } => "free",
                Request::CloseHandle { .. } => "close",
                Request::Direct3DBindTexture { .. } => "bind_texture",
                Request::Direct3DBindRenderTarget { .. } => "bind_target",
                Request::Direct3DRenderState { .. } => "render_state",
                Request::Direct3DTextureState { .. } => "texture_state",
                Request::Direct3DScene { .. } => "scene",
                Request::Direct3DSetTransform { .. } => "transform",
                Request::DrawSurfaceRelease { .. } => "surface_release",
                Request::DrawSurfaceClearBlack { .. } => "surface_clear",
                _ => "unclassified",
            };
        }
        phase
    }
    // After area entry, timing one frame per 17 keeps the two additional
    // counter reads off the hot path for most frames.
    pub(super) fn detailed() -> bool { DETAIL.get() }
    pub(super) fn entries(times:[u64;21]) {
        COSTS.with_borrow_mut(|c| {
            c.detailed_frames = 1;
            for (sum,value) in c.sampled.iter_mut().zip(times) { *sum += value; }
        });
    }
    pub(super) fn finish(self) {
        if self.0 != EPOCH.get() { return; }
        let ns = self.3.elapsed().as_nanos() as u64;
        if ACTIVE.get() && matches!(self.1, 2 | 4 | 6) {
            WORK.with_borrow_mut(|frame| {
                if self.1 == 2 { frame.draws += 1; }
                else {
                    let entry = frame.services.entry((self.2,self.4)).or_default();
                    entry.0 += 1;
                    entry.1 += ns;
                }
            });
        }
        COSTS.with_borrow_mut(|c| {
            c.ns[self.1] += ns;
            c.peak = c.peak.max((ns,self.2));
        });
    }
}

impl Costs {
    fn boundary() -> Self {
        EPOCH.set(EPOCH.get().wrapping_add(1));
        let mut c = COSTS.with(|v| v.take());
        if c.detailed_frames != 0 { c.detailed_guest = c.ns[0]; }
        c
    }
    fn merge(&mut self, c:Self) {
        for (sum,x) in self.ns.iter_mut().zip(c.ns) { *sum += x; }
        for (sum,x) in self.sampled.iter_mut().zip(c.sampled) { *sum += x; }
        self.detailed_frames += c.detailed_frames;
        self.detailed_guest += c.detailed_guest;
        self.frames += c.frames;
        self.outside += c.outside;
        self.peak = self.peak.max(c.peak);
    }
    fn report(&self, key:(u32,u32), kind:&str) {
        if self.frames == 0 { return; }
        let scale = 1e-6/self.frames as f64;
        let [guest,yields,draw,texture,files,audio,other] = self.ns.map(|x| x as f64*scale);
        let residual = (self.outside as f64-self.ns.iter().sum::<u64>() as f64)*scale;
        if self.detailed_frames > 0 {
            let unit = 1e-6 / self.detailed_frames as f64;
            let [a,b,c,d,e,f,scan,pc4300,pc465f,pc4108,fob,node,draw_list,transform,geometry,dispatch,projection,setup,update,objects,scene] = self.sampled.map(|v| v as f64 * unit);
            let remainder = self.detailed_guest.saturating_sub(self.sampled.iter().sum()) as f64 * unit;
            rbo_diagnostics::line(format_args!(
                "RBO_ENTRY {kind} stage={} area={} measured_frames={} guest_ms={:.5} affine_ms={a:.5} matrix_ms={b:.5} vertices_ms={c:.5} rotation_ms={d:.5} scratch_ms={e:.5} offsets_ms={f:.5} pc44ace0_ms={scan:.5} pc4300xx_ms={pc4300:.5} pc465fxx_ms={pc465f:.5} pc4108xx_ms={pc4108:.5} fob_ms={fob:.5} node_ms={node:.5} pc4470e0_ms={draw_list:.5} pc43af10_ms={transform:.5} pc446740_ms={geometry:.5} pc447720_ms={dispatch:.5} pc40f6c0_ms={projection:.5} pc43b0a0_ms={setup:.5} pc401850_ms={update:.5} pc4448d0_ms={objects:.5} pc4483e0_ms={scene:.5} other_guest_ms={remainder:.5}",
                key.0,key.1,self.detailed_frames,self.detailed_guest as f64 * unit));
        }
        rbo_diagnostics::line(format_args!(
            "RBO_COST {kind} stage={} area={} frames={} outside_ms={:.5} guest_ms={guest:.5} yield_ms={yields:.5} indexed_draw_ms={draw:.5} texture_ms={texture:.5} file_ms={files:.5} audio_ms={audio:.5} other_service_ms={other:.5} residual_ms={residual:.5} peak_ms={:.5} peak_entry={:08x}",
            key.0,key.1,self.frames,self.outside as f64*scale,self.peak.0 as f64*1e-6,self.peak.1));
    }
}

// CPU time is quantized by Windows. Report it over a window, and use
// cycle deltas (never converted using a nominal clock) for individual frames.
#[derive(Clone, Copy)]
struct ThreadStamp { id: u32, cycles: u64, ticks: u64 }

fn thread_stamp() -> Option<ThreadStamp> {
    use windows_sys::Win32::{Foundation::{FILETIME, GetLastError, SetLastError},
        System::{Threading::{GetCurrentThread, GetCurrentThreadId, GetThreadTimes},
                 WindowsProgramming::QueryThreadCycleTime}};
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    let mut cycles = 0;
    // SAFETY: current-thread pseudo handle and distinct live output buffers.
    unsafe {
        let saved = GetLastError();
        let thread = GetCurrentThread();
        let id = GetCurrentThreadId();
        let ok = QueryThreadCycleTime(thread, &mut cycles) != 0
            && GetThreadTimes(thread, &mut created, &mut exited, &mut kernel, &mut user) != 0;
        SetLastError(saved);
        ok.then_some(ThreadStamp { id, cycles, ticks: ticks(kernel) + ticks(user) })
    }
}

#[derive(Default)]
struct MainTime {
    frames: u64, cycles: u64, ticks: u64, wall: Duration,
    present: Duration, present_frames: u64, outside: Duration,
}
impl MainTime {
    fn add(&mut self, cycles: u64, ticks: u64, elapsed: Duration, present: Option<Duration>) {
        self.frames += 1;
        self.cycles += cycles;
        self.ticks += ticks;
        self.wall += elapsed;
        if let Some(dt) = present.filter(|&d| d <= elapsed) {
            self.present_frames += 1;
            self.present += dt;
            self.outside += elapsed - dt;
        }
    }
}

struct FrameSample {
    cycles: Option<u64>,
    present: Option<Duration>,
    present_qpc: i64,
    interval_ns: u64,
    updates: u64,
    total_updates: u64,
}

struct FrameTrace {
    frequency: u64,
    samples: Vec<FrameSample>,
    dropped: u64,
}

impl FrameTrace {
    fn enabled() -> Option<Self> {
        if std::env::var_os("RBO_FRAME_DIAGNOSTICS").as_deref()
            != Some(std::ffi::OsStr::new("1"))
        {
            return None;
        }
        let mut frequency = 0;
        // SAFETY: The API writes one i64 to this live local.
        if unsafe { QueryPerformanceFrequency(&mut frequency) } == 0 || frequency <= 0 {
            return None;
        }
        Some(Self {
            frequency: frequency as u64,
            samples: Vec::new(),
            dropped: 0,
        })
    }

    fn record(&mut self, now: Instant, elapsed: Duration, updates: u64, total_updates: u64, cycles: Option<u64>, present: Option<Duration>) {
        if self.samples.len() == FRAME_TRACE_LIMIT {
            self.dropped += 1;
            return;
        }
        if self.samples.is_empty() {
            self.samples.reserve_exact(FRAME_TRACE_LIMIT);
        }
        let mut counter = 0;
        // SAFETY: The API writes one i64 to this live local.
        if unsafe { QueryPerformanceCounter(&mut counter) } == 0 {
            self.dropped += 1;
            return;
        }
        // Other metrics may run after the present timestamp but before this call.
        // Use the QPC clock to recover the timestamp at the supplied Instant.
        let delay_ns = now.elapsed().as_nanos();
        let delay_ticks = delay_ns * u128::from(self.frequency) / 1_000_000_000;
        self.samples.push(FrameSample {
            cycles, present,
            present_qpc: counter.saturating_sub(delay_ticks.min(i64::MAX as u128) as i64),
            interval_ns: elapsed.as_nanos().min(u64::MAX as u128) as u64,
            updates,
            total_updates,
        });
    }

    fn report(&self, (stage, area): (u32, u32), mut output: impl Write) -> io::Result<()> {
        if self.samples.is_empty() && self.dropped == 0 {
            return Ok(());
        }
        writeln!(
            output,
            "RBO_FRAME_TRACE stage={stage} area={area} clock=qpc qpc_hz={} frames={} dropped={}",
            self.frequency,
            self.samples.len(),
            self.dropped,
        )?;
        for (index, sample) in self.samples.iter().enumerate() {
            writeln!(
                output,
                "RBO_FRAME stage={stage} area={area} frame={} present_qpc={} interval_ns={} updates={} total_updates={} main_cycles={} renderer_present_ns={}",
                index + 1,
                sample.present_qpc,
                sample.interval_ns,
                sample.updates,
                sample.total_updates,
                sample.cycles.map(i128::from).unwrap_or(-1),
                sample.present.map(|d| d.as_nanos() as i128).unwrap_or(-1),
            )?;
        }
        output.flush()
    }
}

pub(super) fn location(memory: &Memory) -> Option<(u32, u32)> {
    if !matches!(memory.read32(0xd7d0c8).ok()?, 0 | 1) {
        return None;
    }
    let index = memory.read32(0xc1d688).ok()?;
    if index >= 10 {
        return None;
    }
    let stage = memory.read32(0x4830c0 + index * 4).ok()?;
    let area = memory.read32(0xaf036c).ok()?;
    if stage >= 9 || area >= 64 {
        return None;
    }
    Some((stage + 1, area + 1))
}
const ENTITY_TARGETS: [u32; 6] = [0x447720, 0x4483e0, 0x446740, 0x445ed0, 0x446000, 0x4460e0];
#[derive(Default)]
struct Rate {
    entity_children: [(u64, u64); 6],
    other_functions: BTreeMap<u32, u64>,
    logic_functions: BTreeMap<u32, u64>,
    // Cohorts of detailed frames, not synthetic time attributed to individual NPCs.
    density: [(u64,u64,u64,u64,u64); 4],
    // Exact occupancy and tick count on detailed frames only.
    residual_load: BTreeMap<(u64,u64), (u64,u64,u64,u64)>,
    by_slot: BTreeMap<(u32,u32),(u64,u64)>,
    enemy_samples: u64,
    enemy_sum: u64,
    enemy_peak: u32,
    multi_update_peak: (u64, u64, u64, u32),
    // Wall clock for timed update spans and CPU time for host graphics.
    update_timing: (u64, u64),
    render_timing: [(u64, u64, u64, u64); 4],
    scene_entries: u64,
    entity_work: [u64; 6],
    costs: Costs,
    main: MainTime,
    low_fps:crate::low_rate::LowRate,
    low_aps:crate::low_rate::LowRate,
    frames: u64,
    at_or_below_60: u64,
    updates: u64,
    elapsed: Duration,
    max_gap: Duration,
    replays: u64,
    non_replay_low: crate::low_rate::LowRate,
    // Compare the same residual owners in each opening window, independent
    // of changes in the overall top 30. Raw ns are sampled, not wall time.
    residual_ns: [u64; 17],
    update_bins: [u64; 4],
    bin_time: [Duration; 4],
}
impl Rate {
    fn record(&mut self, elapsed: Duration, updates: u64) {
        self.low_fps.add(elapsed,1);
        self.frames += 1;
        self.at_or_below_60 += u64::from(crate::low_rate::at_or_below_60(elapsed));
        self.update_bins[updates.min(3) as usize] += 1;
        self.bin_time[updates.min(3) as usize] += elapsed;
        self.updates += updates;
        self.elapsed += elapsed;
        self.max_gap = self.max_gap.max(elapsed);
    }
    fn report(&self, key: (u32, u32), kind: &str, reason: &str) {
        if self.elapsed.is_zero() {
            return;
        }
        let seconds = self.elapsed.as_secs_f64();
        if kind == "gameplay_area" && self.costs.detailed_frames > 0 {
            let [slots, records, nodes, ops, logic, ticks] = self.entity_work;
            let mut slots_ranked: Vec<_> = self.by_slot.iter().collect();
            slots_ranked.sort_unstable_by_key(|&(_, &(_,ns))| std::cmp::Reverse(ns));
            for (&(slot,owner),&(calls,ns)) in slots_ranked.into_iter().take(12) {
                rbo_diagnostics::line(format_args!(
                    "RBO_OTHER_SLOT stage={} area={} reason={reason} slot={slot} function={owner:08x} samples={calls} sampled_ns={ns} basis=unique_register_match",key.0,key.1));
            }
            for (label,&(frames,occupied,records,residual,entries)) in
                ["0-5","6-15","16-30","31+"].iter().zip(&self.density) {
                if frames != 0 {
                    rbo_diagnostics::line(format_args!(
                        "RBO_OTHER_DENSITY stage={} area={} reason={reason} occupied={label} samples={frames} slot_samples={occupied} visible_records={records} scene_entries={entries} residual_ns={residual} other_guest_ms={:.5} ns_per_record={}",
                        key.0,key.1,residual as f64/frames as f64/1e6,residual.checked_div(records).unwrap_or(0)));
                }
            }
            for (&(enemies,steps), &(frames,ns,records,logic_ns)) in &self.residual_load {
                rbo_diagnostics::line(format_args!(
                    "RBO_OTHER_LOAD stage={} area={} reason={reason} enemies={enemies} updates={steps} samples={frames} residual_ns={ns} visible_records={records} logic_ns={logic_ns} other_guest_ms={:.5} ns_per_slot={} ns_per_update={}",
                    key.0,key.1,ns as f64 / frames as f64 / 1e6,
                    ns.checked_div(frames * enemies).unwrap_or(0),
                    ns.checked_div(frames.saturating_mul(steps)).unwrap_or(0)));
            }
            let mut logic_owners: Vec<_> = self.logic_functions.iter().collect();
            logic_owners.sort_unstable_by_key(|&(&pc, &ns)| (std::cmp::Reverse(ns), pc));
            for (&pc, &ns) in logic_owners.into_iter().take(12) {
                rbo_diagnostics::line(format_args!(
                    "RBO_LOGIC_PHASE stage={} area={} reason={reason} function={pc:08x} sampled_ns={ns}",
                    key.0, key.1));
            }
            let mut owners: Vec<_> = self.other_functions.iter().collect();
            owners.sort_unstable_by_key(|&(&pc, &ns)| (std::cmp::Reverse(ns), pc));
            let total = self.other_functions.values().sum::<u64>().max(1);
            let residual = self.costs.detailed_guest.saturating_sub(self.costs.sampled.iter().sum());
            let ms = residual as f64 / self.costs.detailed_frames as f64 / 1e6;
            for (&pc, &ns) in owners.into_iter().take(15) {
                rbo_diagnostics::line(format_args!(
                    "RBO_OTHER_PHASE stage={} area={} reason={reason} function={pc:08x} sampled_ns={ns} estimated_ms={:.5}",
                    key.0, key.1, ms * ns as f64 / total as f64));
            }
            rbo_diagnostics::line(format_args!(
                "RBO_ENEMY_WINDOW stage={} area={} reason={reason} samples={} mean_occupied={:.2} peak_occupied={} scene_entries={}",
                key.0, key.1, self.enemy_samples, self.enemy_sum as f64 / self.enemy_samples.max(1) as f64,
                self.enemy_peak, self.scene_entries));
            rbo_diagnostics::line(format_args!(
                "RBO_ENTITY_WINDOW stage={} area={} reason={reason} detailed={} live_slot_visits={slots} visible_records={records} walked_nodes={nodes} fob_opcodes={ops} logic_ticks={ticks} logic_ns={logic}",
                key.0, key.1, self.costs.detailed_frames));
            for (target, (calls, ns)) in ENTITY_TARGETS.into_iter().zip(self.entity_children) {
                if calls > 0 {
                    rbo_diagnostics::line(format_args!(
                        "RBO_ENTITY_FUNCTION stage={} area={} reason={reason} target={target:08x} samples={calls} ns_per_dispatch={}",
                        key.0, key.1, ns / calls));
                }
            }
        }
        rbo_diagnostics::line(format_args!(
            "RBO_PRESENT {kind} stage={} area={} reason={reason} frames={} replayed={} non_replay_fps={:.3} replay_fps={:.3} render_only={} updates={} non_replay_low_1pct={:.3}",
            key.0,key.1,self.frames,self.replays,(self.frames-self.replays) as f64/seconds,
            self.replays as f64/seconds,self.update_bins[0].saturating_sub(self.replays),self.updates,self.non_replay_low.mean().unwrap_or(0.)));
        self.costs.report(key,kind);
        if kind == "gameplay_area" {
            let (updates, ns) = self.update_timing;
            if updates > 0 {
                rbo_diagnostics::line(format_args!(
                    "RBO_UPDATE_TIME stage={} area={} reason={reason} sampled_updates={updates} mean_span_ms={:.5}",
                    key.0, key.1, ns as f64 / updates as f64 / 1e6));
            }
            for (i, (frames, draw_ns, texture_ns, present_ns)) in self.render_timing.into_iter().enumerate() {
                if frames == 0 { continue; }
                let unit = 1e-6 / frames as f64;
                let bucket = ["no_update_new", "no_update_repeat", "update_new", "update_repeat"][i];
                rbo_diagnostics::line(format_args!(
                    "RBO_RENDER_TIME stage={} area={} reason={reason} bucket={bucket} frames={frames} draw_host_ms={:.5} texture_host_ms={:.5} present_ms={:.5}",
                    key.0, key.1, draw_ns as f64 * unit, texture_ns as f64 * unit,
                    present_ns as f64 * unit));
            }
        }
        if kind == "gameplay_area" && self.multi_update_peak.0 > 0 {
            let (elapsed_us, updates, guest_us, peak_entry) = self.multi_update_peak;
            rbo_diagnostics::line(format_args!(
                "RBO_UPDATE_PEAK stage={} area={} reason={reason} elapsed_us={elapsed_us} updates={updates} guest_us={guest_us} peak_entry={peak_entry:08x}",
                key.0, key.1));
        }
        if self.residual_ns.iter().any(|&v| v > 0) {
            let [a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,tail] = self.residual_ns;
            rbo_diagnostics::line(format_args!(
                "RBO_OTHER_WINDOW stage={} area={} reason={reason} pc411490_ns={a} pc464c70_ns={b} pc448a90_ns={c} pc40fad0_ns={d} pc4121f0_ns={e} pc440550_ns={f} pc40fa00_ns={g} pc411070_ns={h} pc43ced0_ns={i} pc427960_ns={j} pc427d50_ns={k} pc426d90_ns={l} pc40fc00_ns={m} pc411a58_ns={n} pc426a50_ns={o} pc428aa0_ns={p} tail_ns={tail} unit=sampled_dispatch",
                key.0,key.1));
        }
        let m = &self.main;
        if m.frames > 0 {
            let n = m.frames as f64;
            let k = m.present_frames.max(1) as f64;
            rbo_diagnostics::line(format_args!(
                "RBO_MAIN {kind} stage={} area={} frames={} wall_ms={:.5} cpu_ms={:.5} cycles_avg={:.0} vulkan_frames={} renderer_present_ms={:.5} outside_present_ms={:.5} reason={reason}",
                key.0,key.1,m.frames,m.wall.as_secs_f64()*1000./n,m.ticks as f64/10000./n,
                m.cycles as f64/n,m.present_frames,m.present.as_secs_f64()*1000./k,m.outside.as_secs_f64()*1000./k));
        }
        let [zero, one, two, more] = self.update_bins;
        // A tick can leave the pixels unchanged, and a render-only frame
        // can animate the HUD. Keep this distinct from command equality.
        let [idle,single,double,multi] = std::array::from_fn(|i|
            self.bin_time[i].as_secs_f64() * 1000. / self.update_bins[i].max(1) as f64);
        rbo_diagnostics::line(format_args!(
            "RBO_CADENCE {kind} stage={} area={} reason={reason} presented_fps={:.3} updated_fps={:.3} render_only_fps={:.3} mean_0_ms={idle:.4} mean_1_ms={single:.4} mean_2_ms={double:.4} mean_3plus_ms={multi:.4}",
            key.0,key.1,self.frames as f64/seconds,(self.frames-zero) as f64/seconds,zero as f64/seconds));
        rbo_diagnostics::line(format_args!("RBO_METRIC {kind} stage={} area={} frames={} updates={} measured_ms={:.3} mean_fps={:.3} mean_aps={:.3} max_present_gap_ms={:.3} low_1pct_avg_fps={:.3} low_1pct_avg_aps={:.3} aps_basis=update_interval frames_0_updates={zero} frames_1_update={one} frames_2_updates={two} frames_3plus_updates={more} reason={reason} frames_at_or_below_60fps={} low_1pct_fps_ge_100={}",key.0,key.1,self.frames,self.updates,seconds*1000.,self.frames as f64/seconds,self.updates as f64/seconds,self.max_gap.as_secs_f64()*1000.,self.low_fps.mean().unwrap_or(0.),self.low_aps.mean().unwrap_or(0.),self.at_or_below_60,self.low_fps.mean().is_some_and(|fps|fps>=100.)));
    }
}
#[derive(Default)]
pub(super) struct GameplayMetrics {
    stamp: Option<ThreadStamp>,
    last: Option<((u32, u32), Instant, u64)>,
    tick_last: Option<((u32,u32), Instant)>,
    non_replay_last: Option<Instant>,
    opening_done: bool,
    window: Rate,
    totals: BTreeMap<(u32, u32), Rate>,
    breakdown: BTreeMap<(u32,u32), Breakdown>,
    frame_traces: [Option<FrameTrace>; TRACE_AREAS.len()],
}
impl GameplayMetrics {
    pub(super) fn enable_frame_trace(&mut self) {
        self.frame_traces = TRACE_AREAS.map(|_| FrameTrace::enabled());
    }

    pub(super) fn logic_tick(&mut self, key: Option<(u32,u32)>, at: Instant) {
        let Some(key) = key else { self.tick_last = None; return; };
        if self.last.is_some_and(|(previous,_,_)| previous != key) {
            self.reset("area_boundary");
        }
        if let Some((previous,last)) = self.tick_last.replace((key,at)) {
            if previous == key {
                let dt = at.saturating_duration_since(last);
                self.window.low_aps.add(dt,1);
                self.totals.entry(key).or_default().low_aps.add(dt,1);
            }
        }
    }
    pub(super) fn reset(&mut self, reason: &str) {
        self.tick_last = None;
        self.non_replay_last = None;
        if let Some((key, _, _)) = self.last.take() {
            self.window.report(key, "gameplay_area", reason);
        }
        ACTIVE.set(false);
        WORK.with(|work| work.take());
        DETAIL.set(false);
        self.stamp = None;
        self.opening_done = false;
        self.window = Rate::default();
    }
    #[cfg(test)]
    fn observe(&mut self, key: Option<(u32, u32)>, now: Instant, updates: u64) {
        self.observe_timed(key, now, updates, None);
    }
    pub(super) fn observe_timed(&mut self, key: Option<(u32, u32)>, now: Instant, updates: u64, present: Option<Duration>) {
        self.observe_submission(key,now,updates,present,false);
    }
    pub(super) fn observe_submission(&mut self,key:Option<(u32,u32)>,now:Instant,updates:u64,present:Option<Duration>,replay:bool) {
        let mut costs = Costs::boundary();
        let frame = WORK.with(|work| work.take());
        let Some(key) = key.filter(|&(s, a)| (1..=9).contains(&s) && (1..=64).contains(&a)) else {
            self.reset("unavailable");
            return;
        };
        if self.last.is_some_and(|(previous, _, _)| previous != key) {
            self.reset("area_boundary");
        }
        ACTIVE.set(true);
        // Cover the entry hitch (previously frame 11), then decimate.
        DETAIL.set(self.last.is_none() || self.totals.get(&key).is_none_or(|r| r.frames < 16)
            || EPOCH.get() % 17 == 0);
        let previous_stamp = self.stamp;
        self.stamp = thread_stamp();
        let cost = previous_stamp.zip(self.stamp).and_then(|(a,b)| {
            if a.id != b.id { return None; }
            Some((b.cycles.checked_sub(a.cycles)?, b.ticks.checked_sub(a.ticks)?))
        });
        // Include time spent on intervening blits in the next scene interval.
        // Never stitch samples across a pause, area change or counter reset.
        let scene_gap = if replay { None } else {
            self.non_replay_last.replace(now).map(|at| now.saturating_duration_since(at))
        };
        if let Some((_, previous, count)) = self.last.replace((key, now, updates)) {
            let elapsed = now.saturating_duration_since(previous);
            if let Some(delta) = updates.checked_sub(count) {
                if !elapsed.is_zero() {
                    if let Some(index) = TRACE_AREAS.iter().position(|&area| area == key) {
                        if let Some(trace) = &mut self.frame_traces[index] {
                            trace.record(now, elapsed, delta, updates, cost.map(|c| c.0), present);
                        }
                    }
                    if let Some(dt) = present.filter(|&dt| dt <= elapsed) {
                        let bucket = usize::from(delta != 0) * 2 + usize::from(replay);
                        let render = &mut self.window.render_timing[bucket];
                        render.0 += 1;
                        render.1 += costs.ns[2];
                        render.2 += costs.ns[3];
                        render.3 += dt.as_nanos() as u64;
                    }
                    if let Some(dt) = present.filter(|&dt| dt <= elapsed && costs.ns[0] != 0) {
                        if costs.detailed_frames > 0 {
                            self.window.update_timing.0 += frame.logic.len() as u64;
                            self.window.update_timing.1 += frame.logic.iter().sum::<u64>();
                        }
                        costs.outside = (elapsed-dt).as_nanos() as u64;
                        costs.frames = 1;
                        // Always report large stalls. Throttle verbose traces on
                        // sustained slow frames while retaining every aggregate.
                        let trace_slow = elapsed >= Duration::from_millis(33)
                            || (elapsed >= Duration::from_millis(16) && self.window.costs.frames % 16 == 0);
                        if trace_slow && elapsed < Duration::from_millis(50) {
                            let (service_pc, service_ns) = frame.services.iter()
                                .map(|(&(pc,_),&(_,ns))| (pc,ns)).max_by_key(|pair| pair.1).unwrap_or_default();
                            let (hot_pc, hot_ns) = frame.functions.iter()
                                .map(|(&pc,&(_,ns,_))| (pc,ns)).max_by_key(|pair| pair.1).unwrap_or_default();
                            rbo_diagnostics::line(format_args!(
                                "RBO_WORK stage={} area={} total_updates={updates} updates={delta} logic_ns={:?} walked_nodes={} live_slot_visits={} visible_records={} fob_opcodes={} indexed_draws={} service_pc={service_pc:08x} service_ns={service_ns} sampled_function={hot_pc:08x} sampled_ns={hot_ns}",
                                key.0,key.1,frame.logic,frame.nodes,frame.live_slots,frame.visible_records,frame.opcodes,frame.draws));
                        }
                        self.breakdown.entry(key).or_default().merge(&frame,&mut self.window.residual_ns);
                        if costs.detailed_frames > 0 {
                            let work = &mut self.window.entity_work;
                            work[0] += frame.live_slots;
                            work[1] += frame.visible_records;
                            work[2] += frame.nodes;
                            work[3] += frame.opcodes;
                            work[4] += frame.logic.iter().sum::<u64>();
                            work[5] += frame.logic.len() as u64;
                            if let Some(count) = frame.enemy_count {
                                let group = match count { 0..=5=>0,6..=15=>1,16..=30=>2,_=>3 };
                                let bucket = &mut self.window.density[group];
                                bucket.0 += 1;
                                bucket.1 += u64::from(count);
                                bucket.2 += frame.visible_records;
                                let residual = costs.detailed_guest.saturating_sub(costs.sampled.iter().sum());
                                bucket.3 += residual;
                                let load = self.window.residual_load.entry((u64::from(count),delta)).or_default();
                                load.0 += 1;
                                load.1 += residual;
                                load.2 += frame.visible_records;
                                load.3 += frame.logic.iter().sum::<u64>();
                                bucket.4 += frame.scene_entries;
                                self.window.enemy_samples += 1;
                                self.window.enemy_sum += u64::from(count);
                                self.window.enemy_peak = self.window.enemy_peak.max(count);
                            }
                            for &(index,pc,ns) in &frame.residual_slots {
                                let pair = self.window.by_slot.entry((index,pc)).or_default();
                                pair.0 += 1;
                                pair.1 += ns;
                            }
                            self.window.scene_entries += frame.scene_entries;
                            for (&pc, &ns) in &frame.logic_functions {
                                *self.window.logic_functions.entry(pc).or_default() += ns;
                            }
                            for (&pc, &(calls, ns, other)) in &frame.functions {
                                if other > 0 {
                                    *self.window.other_functions.entry(pc).or_default() += other;
                                }
                                if let Some(i) = ENTITY_TARGETS.iter().position(|&v| v == pc) {
                                    let child = &mut self.window.entity_children[i];
                                    child.0 += calls;
                                    child.1 += ns;
                                }
                            }
                        }
                        if delta >= 3 {
                            self.window.multi_update_peak = self.window.multi_update_peak.max((
                                elapsed.as_micros() as u64, delta, costs.ns[0] / 1000, costs.peak.1));
                        }
                        self.window.costs.merge(costs);
                        self.totals.entry(key).or_default().costs.merge(costs);
                        if trace_slow {
                            {
                                let (stage, area) = key;
                                // Report sampled CPU time separately from the exact
                                // residual. Unmeasured frames have no exact breakdown.
                                let mut top = [(0u64, 0u32); 3];
                                let mut total = 0u64;
                                for (&pc, &(_, _, ns)) in &frame.functions {
                                    total += ns;
                                    if ns > top[2].0 {
                                        top[2] = (ns, pc);
                                        top.sort_unstable_by(|a,b| b.cmp(a));
                                    }
                                }
                                let [(t1,p1),(t2,p2),(t3,p3)] = top;
                                rbo_diagnostics::line(format_args!(
                                    "RBO_OTHER stage={stage} area={area} total_updates={updates} detailed={} sampled_other_ns={total} top1={p1:08x}:{t1} top2={p2:08x}:{t2} top3={p3:08x}:{t3}",
                                    costs.detailed_frames));
                                rbo_diagnostics::line(format_args!(
                                    "RBO_HITCH stage={stage} area={area} total_updates={updates} updates={delta} elapsed_us={} present_us={} guest_us={} peak_entry={:08x} file_us={} texture_us={} close_us={} read_requested_bytes={}",
                                    elapsed.as_micros(),dt.as_micros(),costs.ns[0]/1000,costs.peak.1,
                                    costs.ns[4]/1000,costs.ns[3]/1000,
                                    frame.services.iter().filter(|((_,name),_)| *name=="close")
                                        .map(|(_,(_,ns))| *ns).sum::<u64>()/1000,frame.read_requested));
                            }
                            if elapsed < Duration::from_millis(50) || self.window.costs.frames % 16 == 0 {
                                costs.report(key,"slow_frame");
                            }
                        }
                    }
                    if let Some((cycles,ticks)) = cost {
                        self.window.main.add(cycles,ticks,elapsed,present);
                        self.totals.entry(key).or_default().main.add(cycles,ticks,elapsed,present);
                    }
                    if replay {
                        self.window.replays += 1;
                        self.totals.entry(key).or_default().replays += 1;
                    } else if let Some(gap) = scene_gap {
                        self.window.non_replay_low.add(gap,1);
                        self.totals.entry(key).or_default().non_replay_low.add(gap,1);
                    }
                    self.window.record(elapsed, delta);
                    self.totals.entry(key).or_default().record(elapsed, delta);
                }
            } else {
                self.reset("counter_reset");
                self.last = Some((key, now, updates));
            }
        }
        if self.window.elapsed >= Duration::from_secs(10) {
            let reason = if self.opening_done { "interval" } else { "opening_10s" };
            self.window.report(key, "gameplay_area", reason);
            self.opening_done = true;
            self.window = Rate::default();
        }
    }
    pub(super) fn finish(&mut self) {
        self.reset("session_end");
        rbo_runtime::x87::report_f64_totals();
        for (key, rate) in &self.totals {
            rate.report(*key, "gameplay_area_summary", "session_end");
            if let Some(detail) = self.breakdown.get(key) { detail.report(*key, &rate.costs); }
        }
        for (area, trace) in TRACE_AREAS.into_iter().zip(&mut self.frame_traces) {
            if let Some(trace) = trace.take() {
                let mut records = Vec::new();
                if trace.report(area, &mut records).is_ok() && !records.is_empty() {
                    rbo_diagnostics::write(records);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_is_not_a_second_scene_interval() {
        let mut m = GameplayMetrics::default();
        let start = Instant::now();
        let key = Some((1,1));
        m.observe_timed(key,start,0,None);
        m.observe_submission(key,start+Duration::from_millis(2),0,None,true);
        m.observe_timed(key,start+Duration::from_millis(8),1,None);
        assert_eq!((m.window.frames,m.window.replays,m.window.updates),(2,1,1));
        assert_eq!(m.window.non_replay_low.mean(),Some(125.0));
        m.reset("test");
        assert!(m.non_replay_last.is_none());
    }

    #[test]
    fn costs_partition_frames_and_keep_entries_inside_guest_time() {
        let mut m = GameplayMetrics::default();
        let now = Instant::now();
        m.observe_timed(Some((1,1)),now,0,None);
        assert!(Phase::detailed());
        COSTS.with_borrow_mut(|c| c.ns = [4000000,10000,90000,0,0,0,0]);
        let mut times = [0; 21];
        times[0] = 300000;
        times[2] = 500000;
        Phase::entries(times);
        m.observe_timed(Some((1,1)),now+Duration::from_millis(6),1,Some(Duration::from_micros(400)));
        let c = m.window.costs;
        assert_eq!((c.frames,c.detailed_frames,c.detailed_guest,c.outside),(1,1,4000000,5600000));
        assert_eq!(c.sampled[2],500000);
        assert_eq!(c.outside-c.ns.iter().sum::<u64>(),1500000);
        m.observe_timed(Some((1,2)),now+Duration::from_millis(12),2,None);
        assert_eq!(m.window.costs.frames,0);
    }

    #[test]
    fn service_crossing_present_is_not_counted_twice() {
        Costs::boundary();
        let call = Phase::start(2,0x1234);
        Costs::boundary();
        call.finish();
        assert_eq!(Costs::boundary().ns,[0;7]);
    }

    #[test]
    fn main_time_partitions_only_matching_present_intervals() {
        let mut m = MainTime::default();
        m.add(100, 20, Duration::from_millis(6), Some(Duration::from_millis(2)));
        m.add(200, 30, Duration::from_millis(3), None);
        m.add(300, 40, Duration::from_millis(1), Some(Duration::from_millis(5)));
        assert_eq!((m.frames,m.cycles,m.ticks,m.present_frames), (3,600,90,1));
        assert_eq!(m.wall, Duration::from_millis(10));
        assert_eq!(m.present, Duration::from_millis(2));
        assert_eq!(m.outside, Duration::from_millis(4));
    }
    #[test]
    fn low_aps_uses_update_intervals_even_when_frames_repeat_or_batch() {
        let start=Instant::now();
        let key=Some((6,4));
        for fps in [30,60,120,240,480] {
            let mut m=GameplayMetrics::default();
            for i in 0..=480 {
                let at=start+Duration::from_secs_f64(i as f64/480.);
                if i%4==0 { m.logic_tick(key,at); }
                if i%(480/fps)==0 { m.observe(key,at,i/4); }
            }
            let low=m.totals[&(6,4)].low_aps.mean().unwrap();
            assert!((low-120.).abs()<0.001);
            m.reset("pause");
            m.logic_tick(key,start+Duration::from_secs(10));
            m.logic_tick(key,start+Duration::from_millis(10025));
            assert!((m.window.low_aps.mean().unwrap()-40.).abs()<0.001);
            m.logic_tick(Some((6,5)),start+Duration::from_secs(20));
            m.logic_tick(Some((6,5)),start+Duration::from_millis(20010));
            assert_eq!(m.totals[&(6,5)].low_aps.mean(),Some(100.));
        }
    }
    #[test]
    fn stage_six_area_four_does_not_inherit_other_areas_loads_or_counter_resets() {
        let t = Instant::now();
        let mut m = GameplayMetrics::default();
        m.observe(Some((6, 3)), t, 0);
        m.observe(Some((6, 3)), t + Duration::from_secs(1), 120);
        m.observe(Some((6, 4)), t + Duration::from_secs(20), 1000);
        m.observe(Some((6, 4)), t + Duration::from_secs(22), 1080);
        assert_eq!(m.totals[&(6, 3)].updates, 120);
        assert_eq!(m.totals[&(6, 4)].updates, 80);
        assert_eq!(m.totals[&(6, 4)].elapsed, Duration::from_secs(2));
        m.reset("load");
        m.observe(Some((6, 4)), t + Duration::from_secs(40), 9000);
        m.observe(Some((6, 4)), t + Duration::from_secs(41), 9120);
        assert_eq!(m.totals[&(6, 4)].updates, 200);
        assert_eq!(m.totals[&(6, 4)].elapsed, Duration::from_secs(3));
        m.observe(Some((6, 4)), t + Duration::from_secs(42), 0);
        m.observe(Some((6, 4)), t + Duration::from_secs(43), 118);
        assert_eq!(m.totals[&(6, 4)].updates, 318);
        assert_eq!(m.totals[&(6, 4)].elapsed, Duration::from_secs(4));
        m.observe(None, t + Duration::from_secs(100), 9999);
        assert_eq!(m.totals.len(), 2);
    }
    #[test]
    fn labels_follow_original_display_mapping_including_both_one_based_increments() {
        let mut m = Memory::default();
        for (base, size) in [
            (0xd70000, 0x10000),
            (0xc10000, 0x10000),
            (0x480000, 0x10000),
            (0xaf0000, 0x10000),
        ] {
            m.map(
                base,
                size,
                rbo_runtime::Permission::ReadWrite,
                "own location fixture",
                &[],
            )
            .unwrap();
        }
        m.write32(0xd7d0c8, 0).unwrap();
        m.write32(0xc1d688, 2).unwrap();
        m.write32(0x4830c0 + 8, 5).unwrap();
        m.write32(0xaf036c, 3).unwrap();
        assert_eq!(location(&m), Some((6, 4)));
        let before = m.read(0xaf0000, 0x10000).unwrap().to_vec();
        for scene in [2, 4, 6, 255] {
            m.write32(0xd7d0c8, scene).unwrap();
            assert_eq!(location(&m), None);
        }
        m.write32(0xd7d0c8, 1).unwrap();
        m.write32(0xc1d688, u32::MAX).unwrap();
        assert_eq!(location(&m), None);
        assert_eq!(m.read(0xaf0000, 0x10000).unwrap(), before);
    }
}

#[test]
fn update_bins_count_presents_not_ticks() {
    let mut rate = Rate::default();
    for n in [0, 1, 2, 2, 3, 7] { rate.record(Duration::from_millis(16), n); }
    assert_eq!(rate.update_bins, [1, 1, 2, 2]);
    assert_eq!(rate.bin_time, [16,16,32,32].map(Duration::from_millis));
    assert_eq!((rate.frames, rate.updates), (6, 15));
}
