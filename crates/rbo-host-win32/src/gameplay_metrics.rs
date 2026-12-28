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

const TRACE_AREAS: [(u32, u32); 4] = [(1, 1), (6, 4), (8, 2), (1, 4)];
const FRAME_TRACE_LIMIT: usize = 32_768;

// One outer driver on this thread. Nested callbacks stay inside the
// service that invoked them. A Present boundary invalidates open timers.
#[derive(Default, Clone, Copy)]
struct Costs {
    ns: [u64;7],
    sampled: [u64;6],
    detailed_frames: u64,
    detailed_guest: u64,
    peak: (u64,u32),
    frames: u64,
    outside: u64,
}

thread_local! {
    static COSTS: std::cell::RefCell<Costs> = std::cell::RefCell::new(Costs::default());
    static DETAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(super) struct Phase(u64,usize,u32,Instant);
impl Phase {
    pub(super) fn start(index:usize, pc:u32) -> Self {
        Self(EPOCH.get(),index,pc,Instant::now())
    }
    // After area entry, timing one frame per 17 keeps the two additional
    // counter reads off the hot path for most frames.
    pub(super) fn detailed() -> bool { DETAIL.get() }
    pub(super) fn entries(times:[u64;6]) {
        COSTS.with_borrow_mut(|c| {
            c.detailed_frames = 1;
            for (sum,value) in c.sampled.iter_mut().zip(times) { *sum += value; }
        });
    }
    pub(super) fn finish(self) {
        if self.0 != EPOCH.get() { return; }
        let ns = self.3.elapsed().as_nanos() as u64;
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
            let [a,b,c,d,e,f] = self.sampled.map(|v| v as f64 * unit);
            let remainder = self.detailed_guest.saturating_sub(self.sampled.iter().sum()) as f64 * unit;
            rbo_diagnostics::line(format_args!(
                "RBO_ENTRY {kind} stage={} area={} measured_frames={} guest_ms={:.5} affine_ms={a:.5} matrix_ms={b:.5} vertices_ms={c:.5} rotation_ms={d:.5} scratch_ms={e:.5} offsets_ms={f:.5} other_guest_ms={remainder:.5}",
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
#[derive(Default)]
struct Rate {
    costs: Costs,
    main: MainTime,
    low_fps:crate::low_rate::LowRate,
    low_aps:crate::low_rate::LowRate,
    frames: u64,
    at_or_below_60: u64,
    updates: u64,
    elapsed: Duration,
    max_gap: Duration,
    update_bins: [u64; 4],
}
impl Rate {
    fn record(&mut self, elapsed: Duration, updates: u64) {
        self.low_fps.add(elapsed,1);
        self.frames += 1;
        self.at_or_below_60 += u64::from(crate::low_rate::at_or_below_60(elapsed));
        self.update_bins[updates.min(3) as usize] += 1;
        self.updates += updates;
        self.elapsed += elapsed;
        self.max_gap = self.max_gap.max(elapsed);
    }
    fn report(&self, key: (u32, u32), kind: &str, reason: &str) {
        if self.elapsed.is_zero() {
            return;
        }
        self.costs.report(key,kind);
        let m = &self.main;
        if m.frames > 0 {
            let n = m.frames as f64;
            let k = m.present_frames.max(1) as f64;
            rbo_diagnostics::line(format_args!(
                "RBO_MAIN {kind} stage={} area={} frames={} wall_ms={:.5} cpu_ms={:.5} cycles_avg={:.0} vulkan_frames={} renderer_present_ms={:.5} outside_present_ms={:.5} reason={reason}",
                key.0,key.1,m.frames,m.wall.as_secs_f64()*1000./n,m.ticks as f64/10000./n,
                m.cycles as f64/n,m.present_frames,m.present.as_secs_f64()*1000./k,m.outside.as_secs_f64()*1000./k));
        }
        let seconds = self.elapsed.as_secs_f64();
        let [zero, one, two, more] = self.update_bins;
        rbo_diagnostics::line(format_args!("RBO_METRIC {kind} stage={} area={} frames={} updates={} measured_ms={:.3} mean_fps={:.3} mean_aps={:.3} max_present_gap_ms={:.3} low_1pct_avg_fps={:.3} low_1pct_avg_aps={:.3} aps_basis=update_interval frames_0_updates={zero} frames_1_update={one} frames_2_updates={two} frames_3plus_updates={more} reason={reason} frames_at_or_below_60fps={} low_1pct_fps_ge_100={}",key.0,key.1,self.frames,self.updates,seconds*1000.,self.frames as f64/seconds,self.updates as f64/seconds,self.max_gap.as_secs_f64()*1000.,self.low_fps.mean().unwrap_or(0.),self.low_aps.mean().unwrap_or(0.),self.at_or_below_60,self.low_fps.mean().is_some_and(|fps|fps>=100.)));
    }
}
#[derive(Default)]
pub(super) struct GameplayMetrics {
    stamp: Option<ThreadStamp>,
    last: Option<((u32, u32), Instant, u64)>,
    tick_last: Option<((u32,u32), Instant)>,
    window: Rate,
    totals: BTreeMap<(u32, u32), Rate>,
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
        if let Some((key, _, _)) = self.last.take() {
            self.window.report(key, "gameplay_area", reason);
        }
        DETAIL.set(false);
        self.stamp = None;
        self.window = Rate::default();
    }
    #[cfg(test)]
    fn observe(&mut self, key: Option<(u32, u32)>, now: Instant, updates: u64) {
        self.observe_timed(key, now, updates, None);
    }
    pub(super) fn observe_timed(&mut self, key: Option<(u32, u32)>, now: Instant, updates: u64, present: Option<Duration>) {
        let mut costs = Costs::boundary();
        let Some(key) = key.filter(|&(s, a)| (1..=9).contains(&s) && (1..=64).contains(&a)) else {
            self.reset("unavailable");
            return;
        };
        if self.last.is_some_and(|(previous, _, _)| previous != key) {
            self.reset("area_boundary");
        }
        // Cover the entry hitch (previously frame 11), then decimate.
        DETAIL.set(self.last.is_none() || self.totals.get(&key).is_none_or(|r| r.frames < 16)
            || EPOCH.get() % 17 == 0);
        let previous_stamp = self.stamp;
        self.stamp = thread_stamp();
        let cost = previous_stamp.zip(self.stamp).and_then(|(a,b)| {
            if a.id != b.id { return None; }
            Some((b.cycles.checked_sub(a.cycles)?, b.ticks.checked_sub(a.ticks)?))
        });
        if let Some((_, previous, count)) = self.last.replace((key, now, updates)) {
            let elapsed = now.saturating_duration_since(previous);
            if let Some(delta) = updates.checked_sub(count) {
                if !elapsed.is_zero() {
                    if let Some(index) = TRACE_AREAS.iter().position(|&area| area == key) {
                        if let Some(trace) = &mut self.frame_traces[index] {
                            trace.record(now, elapsed, delta, updates, cost.map(|c| c.0), present);
                        }
                    }
                    if let Some(dt) = present.filter(|&dt| dt <= elapsed && costs.ns[0] != 0) {
                        costs.outside = (elapsed-dt).as_nanos() as u64;
                        costs.frames = 1;
                        self.window.costs.merge(costs);
                        self.totals.entry(key).or_default().costs.merge(costs);
                        if elapsed >= Duration::from_millis(16) {
                            costs.report(key,"slow_frame");
                        }
                    }
                    if let Some((cycles,ticks)) = cost {
                        self.window.main.add(cycles,ticks,elapsed,present);
                        self.totals.entry(key).or_default().main.add(cycles,ticks,elapsed,present);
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
            self.window.report(key, "gameplay_area", "interval");
            self.window = Rate::default();
        }
    }
    pub(super) fn finish(&mut self) {
        self.reset("session_end");
        for (key, rate) in &self.totals {
            rate.report(*key, "gameplay_area_summary", "session_end");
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
    fn costs_partition_frames_and_keep_entries_inside_guest_time() {
        let mut m = GameplayMetrics::default();
        let now = Instant::now();
        m.observe_timed(Some((1,1)),now,0,None);
        assert!(Phase::detailed());
        COSTS.with_borrow_mut(|c| c.ns = [4000000,10000,90000,0,0,0,0]);
        Phase::entries([300000,0,500000,0,0,0]);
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
    assert_eq!((rate.frames, rate.updates), (6, 15));
}
