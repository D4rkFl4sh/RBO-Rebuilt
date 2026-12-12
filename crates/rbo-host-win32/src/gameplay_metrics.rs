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

const TRACE_AREAS: [(u32, u32); 3] = [(6, 4), (8, 2), (1, 4)];
const FRAME_TRACE_LIMIT: usize = 32_768;

struct FrameSample {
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

    fn record(&mut self, now: Instant, elapsed: Duration, updates: u64, total_updates: u64) {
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
                "RBO_FRAME stage={stage} area={area} frame={} present_qpc={} interval_ns={} updates={} total_updates={}",
                index + 1,
                sample.present_qpc,
                sample.interval_ns,
                sample.updates,
                sample.total_updates,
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
        let seconds = self.elapsed.as_secs_f64();
        let [zero, one, two, more] = self.update_bins;
        rbo_diagnostics::line(format_args!("RBO_METRIC {kind} stage={} area={} frames={} updates={} measured_ms={:.3} mean_fps={:.3} mean_aps={:.3} max_present_gap_ms={:.3} low_1pct_avg_fps={:.3} low_1pct_avg_aps={:.3} aps_basis=update_interval frames_0_updates={zero} frames_1_update={one} frames_2_updates={two} frames_3plus_updates={more} reason={reason} frames_at_or_below_60fps={} low_1pct_fps_ge_100={}",key.0,key.1,self.frames,self.updates,seconds*1000.,self.frames as f64/seconds,self.updates as f64/seconds,self.max_gap.as_secs_f64()*1000.,self.low_fps.mean().unwrap_or(0.),self.low_aps.mean().unwrap_or(0.),self.at_or_below_60,self.low_fps.mean().is_some_and(|fps|fps>=100.)));
    }
}
#[derive(Default)]
pub(super) struct GameplayMetrics {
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
        self.window = Rate::default();
    }
    pub(super) fn observe(&mut self, key: Option<(u32, u32)>, now: Instant, updates: u64) {
        let Some(key) = key.filter(|&(s, a)| (1..=9).contains(&s) && (1..=64).contains(&a)) else {
            self.reset("unavailable");
            return;
        };
        if self.last.is_some_and(|(previous, _, _)| previous != key) {
            self.reset("area_boundary");
        }
        if let Some((_, previous, count)) = self.last.replace((key, now, updates)) {
            let elapsed = now.saturating_duration_since(previous);
            if let Some(delta) = updates.checked_sub(count) {
                if !elapsed.is_zero() {
                    if let Some(index) = TRACE_AREAS.iter().position(|&area| area == key) {
                        if let Some(trace) = &mut self.frame_traces[index] {
                            trace.record(now, elapsed, delta, updates);
                        }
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
