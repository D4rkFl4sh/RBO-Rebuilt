//! Interactive scene pacing. The original dispatcher owns input, logic and drawing.
use super::Machine;

pub(crate) const HZ: u64 = 120;
// Temporary offline throughput experiment. Restore false after benchmarking.
const UNLOCK_OFFLINE_APS: bool = false;
const MAX_STEPS: u64 = 8;
const MENU_MAX_DEBT: u64 = MAX_STEPS + 1;
const GAMEPLAY_BURST: u64 = 24;
const INPUT: u32 = 0xd7ba90 + 2 * 56;
const COUNTER: u32 = 0x269eaa0;

#[derive(Clone, Default)]
pub(super) struct FixedStep {
    scene: u32,
    frequency: u64,
    last: u64,
    last_report: u64,
    // Counter ticks scaled by HZ. One complete step costs frequency units.
    credit: u64,
    replay_deadline: Option<std::time::Instant>,
    burst: u64,
    burst_start: u64,
    update: bool,
    draw: bool,
    peak: u64,
    recovered: u64,
    discarded: u64,
    gap_discarded: u64,
    steps: u64,
    unlocked: bool,
}

impl FixedStep {
    pub(super) fn has_active_clock(&self) -> bool {
        self.frequency != 0
    }

    fn pending(&self) -> u64 {
        self.credit.checked_div(self.frequency).unwrap_or(0)
    }

    fn poll(&mut self, now: u64, frequency: u64) {
        if self.frequency == 0 {
            self.frequency = frequency;
            self.last = now;
            self.last_report = now;
            return;
        }
        let delta = now.saturating_sub(self.last);
        let had_debt = self.credit >= frequency;
        // Focus pauses are already excluded by the host. Never replay an
        // entire suspension, load or clock discontinuity as a burst of inputs.
        let gameplay = self.scene == 0;
        let gap_limit = if gameplay { frequency } else { frequency / 4 };
        if now < self.last || delta > gap_limit {
            let lost =
                ((delta as u128 * HZ as u128 + self.credit as u128) / frequency as u128) as u64;
            self.discarded += lost;
            self.gap_discarded += lost;
            if now < self.last {
                self.last_report = now;
            }
            self.credit = 0;
            self.burst = 0;
            self.update = false;
            self.draw = false;
            self.last = now;
            return;
        }
        self.last = now;
        let elapsed = delta * HZ;
        self.credit = self.credit.saturating_add(elapsed);
        if !gameplay && self.credit >= frequency * (MENU_MAX_DEBT + 1) {
            self.discarded += self.pending() - MENU_MAX_DEBT;
            self.credit = MENU_MAX_DEBT * frequency + self.credit % frequency;
        }
        self.update = self.credit >= frequency;
        if self.update {
            // Retire older debt first. An on-time step is never a recovery.
            self.recovered += u64::from(had_debt);
            self.steps += 1;
            self.credit -= frequency;
            if self.burst == 0 {
                self.burst_start = now;
            }
            self.burst += 1;
            if self.credit >= frequency {
                self.peak = self.peak.max(self.pending());
            }
        }
        // No FPS gate. Present even between ticks, except while draining
        // backlog or when the source clock is frozen. Avoid render starvation.
        // Bound work between presentations, not the number of owed gameplay ticks.
        let present_due = if gameplay {
            // On slow machines, give the renderer a turn after 100 ms of
            // sustained recovery. All outstanding credit carries forward.
            self.burst >= GAMEPLAY_BURST
                || (self.burst >= 12 && now.saturating_sub(self.burst_start) >= frequency / 10)
        } else {
            self.burst >= MAX_STEPS || (self.burst >= 2 && elapsed >= frequency)
        };
        self.draw = (delta != 0 || self.update)
            && (self.credit < frequency || present_due);
        if self.draw {
            self.burst = 0;
        }
    }

    /// Run one original simulation pass for each advancing offline timer poll.
    /// A frozen or backwards host clock still inhibits updates and drawing.
    fn poll_unlocked(&mut self, now: u64, frequency: u64) {
        self.unlocked = true;
        if self.frequency == 0 {
            self.frequency = frequency;
            self.last = now;
            self.last_report = now;
            return;
        }
        self.update = now > self.last;
        self.draw = self.update;
        self.steps += u64::from(self.update);
        if now < self.last {
            self.last_report = now;
        }
        self.last = now;
    }

    fn report(&self, reason: &str) {
        if self.frequency != 0 {
            rbo_diagnostics::line(format_args!(
                "RBO_METRIC fixed_step reason={reason} scope=scene_cumulative scene_id={} qpc_hz={} target_aps={} fps_cap=none steps={} pending={} peak_pending={} recovered={} discarded={} gap_discarded={}",
                self.scene, self.frequency, if self.unlocked { "unlimited" } else { "120" },
                self.steps, self.pending(), self.peak, self.recovered,
                self.discarded, self.gap_discarded));
        }
    }
}

/// An agreed input frame belongs to a single original dispatcher pass.
pub(super) struct SourceTick {
    #[cfg(feature = "online-experiment")]
    masks: [u16; 3],
    draw: bool,
    scene: u32,
    phase: u8,
    owner_character_namespaces: bool,
}

#[cfg(feature = "online-experiment")]
pub const SOURCE_TICK_CHECKPOINT: u32 = 0x439e39;

#[cfg(feature = "online-experiment")]
fn supported_scene(scene: u32) -> bool {
    matches!(scene, 0 | 2 | 3 | 4 | 6 | 7 | 10 | 11)
}

impl Machine {
    #[cfg(feature = "online-experiment")]
    pub(crate) fn source_boundary_scene(&self) -> crate::Result<u32> {
        let scene = self.memory.read32(0xd7d0c8)?;
        if self.pc != SOURCE_TICK_CHECKPOINT
            || self.source_tick.is_some()
            || !supported_scene(scene)
            || self.memory.read32(0xd7d0cc)? != scene
            || self.memory.read32(INPUT)? != 1
            || self.memory.read32(0xae36e0)? != HZ as u32
        {
            return Err("Invalid synchronized source tick boundary or timer configuration".into());
        }
        Ok(scene)
    }

    /// The original timer's paused QPC sample and configured logic rate.
    /// Diagnostics read it only at the resident execution boundary.
    #[cfg(feature = "online-experiment")]
    pub fn source_timer_sample(&self) -> Option<(u64, u64, u32)> {
        let counter = u64::from_le_bytes(self.memory.read(COUNTER, 8).ok()?.try_into().ok()?);
        Some((counter, self.qpc_frequency, self.memory.read32(0xae36e0).ok()?))
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn begin_source_tick(&mut self, masks: [u16; 3], draw: bool) -> crate::Result<()> {
        let scene = self.source_boundary_scene()?;
        if masks.iter().any(|mask| mask & !0x3fff != 0) {
            return Err("Invalid synchronized source controller mask".into());
        }
        self.source_tick = Some(SourceTick { masks, draw, scene, phase: 0, owner_character_namespaces: false });
        Ok(())
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn use_owner_character_namespaces(&mut self) {
        if let Some(tick) = &mut self.source_tick { tick.owner_character_namespaces = true; }
    }

    /// Different online players can select the same local slot number.
    /// The original conflict check still applies in offline/shared sessions.
    fn owner_character_namespaces(&self) -> bool {
        self.source_tick.as_ref().is_some_and(|tick| tick.owner_character_namespaces)
    }

    /// Source comparisons at 00405AC7 and 00405C2E compare slot numbers
    /// across players. The latter refreshes previews of a shared slot.
    /// Separate namespaces make those comparisons unequal.
    #[inline]
    pub fn resolve_character_slot_conflict(&mut self) {
        if self.owner_character_namespaces() { self.flags &= !64; }
    }

    /// Replace the physical poll at the original main-loop call site only.
    /// The original scene update still calculates edges and advances history.
    pub fn source_input_poll(&mut self) -> crate::Result<bool> {
        #[cfg(feature = "online-experiment")]
        if let Some(tick) = &mut self.source_tick {
            if tick.phase != 0 {
                return Err("Repeated synchronized physical poll".into());
            }
            // Raw keyboard shortcuts are outside the agreed controller masks.
            // Clear the original physical-only word instead of retaining a
            // local pre-handoff key. 00437810 still releases its history.
            self.memory.validate_write(0xd7c004, 4)?;
            crate::online::tavern::write_poll(&mut self.memory, tick.masks)?;
            self.memory.write32(0xd7c004, 0)?;
            tick.phase = 1;
            return Ok(true);
        }
        Ok(false)
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn finish_source_exit(&mut self) -> crate::Result<()> {
        let tick = self.source_tick.take().ok_or("Missing synchronized exit tick")?;
        if tick.phase < 3 || self.pc != 0x439e86 {
            return Err("Source exit outside the reviewed main-loop termination".into());
        }
        Ok(())
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn finish_source_tick(&mut self) -> crate::Result<()> {
        let tick = self.source_tick.take().ok_or("Missing synchronized source tick")?;
        let scene = self.memory.read32(0xd7d0c8)?;
        if tick.phase < 3 || self.pc != SOURCE_TICK_CHECKPOINT
            || !supported_scene(scene) || self.memory.read32(0xd7d0cc)? != scene
        {
            return Err("Source scene did not reach the next synchronized checkpoint".into());
        }
        Ok(())
    }
}

impl Machine {
    pub fn finish_gameplay_timer(&mut self, reason: &str) {
        if self.fixed_step.frequency != 0 {
            self.fixed_step.discarded += self.fixed_step.pending();
            self.fixed_step.credit = 0;
            self.fixed_step.report(reason);
            self.fixed_step = FixedStep::default();
        }
    }

    /// Only offline gameplay can coalesce host handoffs while paying tick debt.
    pub fn recovering_offline_ticks(&self) -> bool {
        self.source_tick.is_none() && self.fixed_step.scene == 0
            && self.fixed_step.frequency != 0
            && self.fixed_step.credit >= self.fixed_step.frequency
    }

    /// Time available to replay a finished offline scene before the next update.
    pub fn offline_replay_deadline(&self) -> Option<std::time::Instant> {
        if self.source_tick.is_some() || self.fixed_step.scene != 0 { return None; }
        self.fixed_step.replay_deadline
    }

    /// 0043253A after the original poll. Override EAX only at verified sites.
    pub fn gameplay_timer_gate(&mut self) -> crate::Result<()> {
        self.gameplay_timer_gate_with_limit(!UNLOCK_OFFLINE_APS)
    }

    fn gameplay_timer_gate_with_limit(&mut self, capped: bool) -> crate::Result<()> {
        let caller = self.memory.read32(self.regs[4].wrapping_add(4))?;
        // Return addresses in 004394E0. Scene 8 (logos) keeps all three
        // original gates. Scene 9 (opening) never enters this wrapper.
        enum Gate {
            Input,
            Logic,
            Draw,
        }
        use Gate::*;
        let (scene, gate) = match caller {
            0x4394fc => (0, Input),
            0x439521 => (0, Logic),
            0x4395a7 => (0, Draw),
            0x4395c5 => (2, Input),
            0x4395eb => (2, Logic),
            0x439672 => (2, Draw),
            0x43996c => (3, Input),
            0x439992 => (3, Logic),
            0x4399dc => (3, Draw),
            0x4397c5 => (4, Input),
            0x4397ea => (4, Logic),
            0x439847 => (4, Draw),
            0x439865 => (6, Input),
            0x43988a => (6, Logic),
            0x4398d4 => (6, Draw),
            0x4398f2 => (7, Input),
            0x439918 => (7, Logic),
            0x43994e => (7, Draw),
            0x439728 => (10, Input),
            0x43974e => (10, Logic),
            0x4397a7 => (10, Draw),
            0x4399fa => (11, Input),
            0x439a1c => (11, Logic),
            0x439a4e => (11, Draw),
            _ => {
                if self.source_tick.is_some() {
                    return Err("Unreviewed timer gate within a synchronized tick".into());
                }
                self.finish_gameplay_timer("scene_exit");
                return Ok(());
            }
        };
        if let Some(tick) = &mut self.source_tick {
            if tick.scene != scene {
                return Err("Source scene changed within its gated update".into());
            }
            match gate {
                Input if tick.phase == 1 => { tick.phase = 2; self.regs[0] = 1; }
                Logic if tick.phase == 2 => { tick.phase = 3; self.regs[0] = 1; }
                Draw if tick.phase == 3 => {
                    tick.phase = 4;
                    // The source still decides when a departing scene draws.
                    if self.memory.read32(0xd7d0cc)? == scene {
                        self.regs[0] = u32::from(tick.draw);
                    }
                }
                _ => return Err("Unexpected synchronized timer gate order".into()),
            }
            return Ok(());
        }
        if self.fixed_step.scene != scene {
            self.finish_gameplay_timer("scene_change");
        }
        match gate {
            Input => {
                // 0045F7A8 stores QPC frequency divided by the requested rate.
                // Use the unrounded service reply with 0045F936's paused QPC.
                let freq = self.qpc_frequency;
                if self.fixed_step.frequency == 0 {
                    if !(HZ..=u64::MAX / (HZ + MENU_MAX_DEBT)).contains(&freq)
                        || self.memory.read32(INPUT)? != 1
                        || self.memory.read32(0xae36e0)? != HZ as u32
                    {
                        return Ok(());
                    }
                }
                let now = u64::from_le_bytes(self.memory.read(COUNTER, 8)?.try_into().unwrap());
                if capped {
                    self.fixed_step.poll(now, freq);
                } else {
                    self.fixed_step.poll_unlocked(now, freq);
                }
                self.fixed_step.scene = scene;
                let clock = &mut self.fixed_step;
                clock.replay_deadline = if capped && scene == 0 && clock.draw
                    // A completed render-only pass is also safe to present
                    // again until the next tick. Never borrow time from debt.
                    && clock.credit < freq {
                    let remaining = (freq - clock.credit) as f64 / freq as f64 / HZ as f64;
                    Some(std::time::Instant::now() + std::time::Duration::from_secs_f64(remaining))
                } else { None };
                if now.saturating_sub(self.fixed_step.last_report) >= freq * 10 {
                    self.fixed_step.report("interval");
                    self.fixed_step.last_report = now;
                }
                self.regs[0] = self.fixed_step.update as u32;
            }
            Logic if self.fixed_step.frequency != 0 => {
                self.regs[0] = self.fixed_step.update as u32;
            }
            Draw if self.fixed_step.frequency != 0 => {
                if self.memory.read32(0xd7d0cc)? != scene {
                    self.finish_gameplay_timer("transition");
                } else {
                    self.regs[0] = self.fixed_step.draw as u32;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Memory, Permission};

    #[test]
    fn exact_rates_with_fractional_period_and_stalled_presents() {
        let freq = 10_000_003;
        for fps in [5, 10, 15, 20, 30, 40, 60, 120, 144, 240] {
            let mut s = FixedStep::default();
            let (mut updates, mut draws) = (0, 0);
            for frame in 0..=fps * 10 {
                let now = frame * freq / fps;
                for _ in 0..=GAMEPLAY_BURST {
                    s.poll(now, freq);
                    updates += u32::from(s.update);
                    draws += u32::from(s.draw);
                    if !s.update {
                        break;
                    }
                }
            }
            assert_eq!(updates, 1200);

            if fps >= 120 {
                assert_eq!(draws as u64, fps * 10);
                // At 120 Hz floor rounding leaves the clock one update behind
                // between whole seconds. Each exact second delivers two
                // steps, one of which is drained on the next pass.
                assert_eq!(s.recovered, if fps == 120 { 10 } else { 0 });
                assert_eq!(s.discarded, 0);
            }
        }
    }

    #[test]
    fn at_display_deadlines_present_once_after_catching_up() {
        let freq = 10_000_000u64;
        for fps in [5, 10, 15, 20, 30, 60] {
            let mut s = FixedStep::default();
            s.poll(0, freq);
            for frame in 1..=fps * 10 {
                let now = (frame * freq).div_ceil(fps);
                for step in 1..=HZ / fps {
                    s.poll(now, freq);
                    assert!(s.update);
                    assert_eq!(s.draw, step == HZ / fps);
                }
                s.poll(now, freq);
                assert!(!s.update && !s.draw);
            }
        }
    }

    #[test]
    fn slow_recovery_preserves_tick_credit() {
        let mut clock = FixedStep::default();
        clock.poll(0, 12000);
        for i in 0..12 {
            clock.poll(4000 + i * 120, 12000);
            assert_eq!(clock.draw, i == 11);
        }
        assert_eq!(clock.steps * 12000 + clock.credit, 5320 * HZ);
        assert_eq!(clock.discarded, 0);
    }

    #[test]
    fn gameplay_carries_slow_frames_across_draws() {
        let mut s = FixedStep::default();
        s.poll(0, 12000);
        for i in 1..=40 {
            s.poll(4000, 12000);
            assert!(s.update);
            assert_eq!(s.draw, i == 24 || i == 40);
        }
        assert_eq!((s.steps, s.pending(), s.discarded), (40, 0, 0));
        for i in 1..=120 {
            s.poll(4000 + i * 200, 12000);
            assert_eq!(s.steps + s.pending(), 40 + i * 2);
        }
        assert_eq!((s.pending(), s.discarded), (120, 0));
    }

    #[test]
    fn menu_debt_counts_once_and_separates_suspensions() {
        let mut s = FixedStep::default();
        s.scene = 2;
        s.poll(0, 12000);
        s.poll(400, 12000);
        assert_eq!(
            (s.pending(), s.peak, s.recovered, s.discarded),
            (3, 3, 0, 0)
        );
        for _ in 0..3 {
            s.poll(400, 12000);
        }
        assert_eq!((s.pending(), s.recovered, s.steps), (0, 3, 4));
        s.poll(1600, 12000);
        assert_eq!((s.pending(), s.peak, s.discarded), (8, 8, 3));
        s.poll(13600, 12000);
        assert_eq!(
            (s.pending(), s.recovered, s.discarded, s.gap_discarded),
            (0, 3, 131, 128)
        );
    }

    #[test]
    fn menu_stable_clock_pause_discontinuity_and_overload() {
        let mut s = FixedStep::default();
        s.scene = 2;
        s.poll(0, 12000);
        s.poll(50, 12000);
        for _ in 0..100 {
            s.poll(50, 12000);
            assert!(!s.update && !s.draw);
        }
        s.poll(100, 12000);
        assert!(s.update && s.draw);
        s.poll(200, 12000);
        assert!(s.update && s.draw);
        for now in [5000, 0] {
            s.poll(now, 12000);
            assert!(!s.update && !s.draw);
        }
        for i in 1..=8 {
            s.poll(i * 200, 12000);
            assert!(s.update);
            assert_eq!(s.draw, i % 2 == 0);
        }
        for _ in 0..MENU_MAX_DEBT {
            s.poll(1600, 12000);
        }
        assert!(!s.update && !s.draw);
    }

    #[cfg(feature = "online-experiment")]
    #[test]
    fn synchronized_source_poll_and_timer_follow_scene_transitions() {
        let mut memory = Memory::default();
        for (base, size) in [(0xd7bff4, 20), (0xd7d0c8, 8), (0x700000, 128), (INPUT, 4), (0xae36e0, 4)] {
            memory.map(base, size, Permission::ReadWrite, "source tick fixture", &[]).unwrap();
        }
        let mut machine = Machine::from_image(memory, vec![], b"", false).unwrap();
        machine.pc = SOURCE_TICK_CHECKPOINT;
        machine.memory.write32(INPUT, 1).unwrap();
        machine.memory.write32(0xae36e0, 120).unwrap();
        machine.memory.write32(0xd7bff4, 0x700000).unwrap();
        machine.memory.write32(0xd7bffc, 0x700010).unwrap();
        machine.memory.write32(0xd7c000, 3).unwrap();
        for slot in 0..3 {
            machine.memory.write32(0x700000 + 4 * slot, 0x700020 + 8 * slot).unwrap();
            machine.memory.write32(0x700020 + 8 * slot, 0x20).unwrap();
        }
        let gate = |machine: &mut Machine, caller| {
            machine.memory.write32(machine.regs[4] + 4, caller).unwrap();
            machine.regs[0] = 0;
            machine.gameplay_timer_gate().unwrap();
            machine.regs[0]
        };
        for (scene, next, input, logic, draw) in [
            (2, 4, 0x4395c5, 0x4395eb, 0x439672),
            (4, 6, 0x4397c5, 0x4397ea, 0x439847),
            (6, 0, 0x439865, 0x43988a, 0x4398d4),
            (0, 0, 0x4394fc, 0x439521, 0x4395a7),
        ] {
            machine.memory.write32(0xd7d0c8, scene).unwrap();
            machine.memory.write32(0xd7d0cc, scene).unwrap();
            machine.begin_source_tick([0x10, 0x2000, 0], true).unwrap();
            assert!(!machine.owner_character_namespaces());
            machine.flags = 64;
            if scene == 4 { machine.use_owner_character_namespaces(); assert!(machine.owner_character_namespaces()); }
            machine.resolve_character_slot_conflict();
            assert_eq!(machine.flags & 64, if scene == 4 {0} else {64});
            machine.memory.write32(0xd7c004, 1).unwrap();
            assert!(machine.source_input_poll().unwrap());
            assert_eq!(machine.memory.read32(0xd7c004).unwrap(), 0);
            for (slot, mask) in [0x10, 0x2000, 0].into_iter().enumerate() {
                let slot = slot as u32;
                assert_eq!(machine.memory.read32(0x700010 + 4 * slot).unwrap(), mask);
                assert_eq!(machine.memory.read32(0x700024 + 8 * slot).unwrap(), mask);
                assert_eq!(machine.memory.read32(0x700020 + 8 * slot).unwrap(), 0x20);
            }
            assert_eq!(gate(&mut machine, input), 1);
            assert_eq!(gate(&mut machine, logic), 1);
            machine.memory.write32(0xd7d0cc, next).unwrap();
            assert_eq!(gate(&mut machine, draw), u32::from(scene == next));
            machine.memory.write32(0xd7d0c8, next).unwrap();
            machine.finish_source_tick().unwrap();
            assert!(!machine.owner_character_namespaces());
            machine.flags=64;machine.resolve_character_slot_conflict();assert_eq!(machine.flags&64,64);
            assert!(!machine.source_input_poll().unwrap());
        }
        let mut draws = 0;
        for frame in 0..120 {
            machine.begin_source_tick([0; 3], frame % 2 == 0).unwrap();
            assert!(machine.source_input_poll().unwrap());
            assert_eq!(gate(&mut machine, 0x4394fc), 1);
            assert_eq!(gate(&mut machine, 0x439521), 1);
            draws += gate(&mut machine, 0x4395a7);
            machine.finish_source_tick().unwrap();
        }
        assert_eq!(draws, 60);
        machine.begin_source_tick([0; 3], true).unwrap();
        assert!(machine.finish_source_tick().is_err());
        assert!(machine.begin_source_tick([0x4000, 0, 0], true).is_err());
        machine.memory.write32(0xae36e0, 60).unwrap();
        assert!(machine.begin_source_tick([0; 3], true).is_err());
    }

    #[test]
    fn wrapper_uses_gameplay_sites_only_and_honors_transition() {
        let mut mem = Memory::default();
        for (base, size) in [(INPUT, 56), (COUNTER, 8), (0xae36d8, 12), (0xd7d0cc, 4)] {
            mem.map(base, size, Permission::ReadWrite, "timer fixture", &[])
                .unwrap();
        }
        let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
        m.memory.write32(INPUT, 1).unwrap();
        // Actual guest timer period is 100, not the QPC frequency 12000.
        m.memory.write32(INPUT + 32, 100).unwrap();
        let pending = super::super::PendingService {
            request: crate::Request::PerformanceFrequency {
                destination: INPUT + 40,
            },
            pc: m.pc,
            sp: m.regs[4],
            return_to: m.pc,
            cleanup: 0,
        };
        m.complete_service(
            pending,
            crate::services::Reply::with_bytes(1, INPUT + 40, 12000u64.to_le_bytes().to_vec()),
        )
        .unwrap();
        assert_eq!(m.qpc_frequency, 12000);
        m.memory.write32(0xae36e0, 120).unwrap();
        m.memory.write32(0xae36d8, 60).unwrap();
        let gate = |m: &mut Machine, caller, original| {
            m.memory.write32(m.regs[4] + 4, caller).unwrap();
            m.regs[0] = original;
            m.gameplay_timer_gate_with_limit(true).unwrap();
            m.regs[0]
        };
        assert_eq!(gate(&mut m, 0x4394fc, 1), 0);
        m.memory.write32(COUNTER, 50).unwrap();
        assert_eq!(gate(&mut m, 0x4394fc, 1), 0);
        assert_eq!(gate(&mut m, 0x439521, 1), 0);
        assert_eq!(gate(&mut m, 0x4395a7, 0), 1);
        m.memory.write32(COUNTER, 400).unwrap();
        for i in 1..=4 {
            assert_eq!(gate(&mut m, 0x4394fc, 0), 1);
            assert_eq!(gate(&mut m, 0x439521, 0), 1);
            assert_eq!(gate(&mut m, 0x4395a7, 1), u32::from(i == 4));
        }
        m.memory.write32(0xd7d0cc, 2).unwrap();
        assert_eq!(gate(&mut m, 0x4395a7, 1), 1);
        assert_eq!(m.fixed_step.frequency, 0);
        for (scene, input, logic, draw) in [
            (2, 0x4395c5, 0x4395eb, 0x439672),
            (3, 0x43996c, 0x439992, 0x4399dc),
            (4, 0x4397c5, 0x4397ea, 0x439847),
            (6, 0x439865, 0x43988a, 0x4398d4),
            (7, 0x4398f2, 0x439918, 0x43994e),
            (10, 0x439728, 0x43974e, 0x4397a7),
            (11, 0x4399fa, 0x439a1c, 0x439a4e),
        ] {
            m.memory.write32(0xd7d0cc, scene).unwrap();
            let base = scene * 10000;
            m.memory.write32(COUNTER, base).unwrap();
            assert_eq!(gate(&mut m, input, 1), 0);
            m.memory.write32(COUNTER, base + 50).unwrap();
            assert_eq!(gate(&mut m, input, 1), 0);
            assert_eq!(gate(&mut m, logic, 1), 0);
            assert_eq!(gate(&mut m, draw, 0), 1);
            m.memory.write32(COUNTER, base + 100).unwrap();
            assert_eq!(gate(&mut m, input, 0), 1);
            assert_eq!(gate(&mut m, logic, 0), 1);
            assert_eq!(gate(&mut m, draw, 0), 1);
            assert_eq!(m.fixed_step.steps, 1);
        }
        for caller in [0x439690, 0x4396b6, 0x43970a] {
            for original in [0, 1] {
                assert_eq!(gate(&mut m, caller, original), original);
            }
        }
        assert_eq!(m.fixed_step.frequency, 0);
        m.memory.write32(INPUT, 0).unwrap();
        assert_eq!(gate(&mut m, 0x4394fc, 1), 1);
        assert_eq!(gate(&mut m, 0x439521, 1), 1);

        // The temporary uncapped path uses the same reviewed call sites.
        m.memory.write32(INPUT, 1).unwrap();
        m.memory.write32(0xd7d0cc, 0).unwrap();
        m.memory.write32(COUNTER, 100).unwrap();
        m.memory.write32(m.regs[4] + 4, 0x4394fc).unwrap();
        m.gameplay_timer_gate_with_limit(false).unwrap();
        assert_eq!(m.regs[0], 0);
        m.memory.write32(COUNTER, 101).unwrap();
        m.gameplay_timer_gate_with_limit(false).unwrap();
        assert_eq!(m.regs[0], 1);
        assert!(m.fixed_step.unlocked);
        assert_eq!(m.fixed_step.steps, 1);
        m.memory.write32(m.regs[4] + 4, 0x439521).unwrap();
        m.gameplay_timer_gate_with_limit(false).unwrap();
        assert_eq!(m.regs[0], 1);
        m.memory.write32(m.regs[4] + 4, 0x4395a7).unwrap();
        m.gameplay_timer_gate_with_limit(false).unwrap();
        assert_eq!(m.regs[0], 1);
        m.memory.write32(m.regs[4] + 4, 0x4394fc).unwrap();
        m.gameplay_timer_gate_with_limit(false).unwrap();
        assert_eq!(m.regs[0], 0);
    }
}
