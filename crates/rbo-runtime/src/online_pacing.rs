//! Monotonic 120 Hz scheduling for isolated online sessions.
//! The offline fixed timestep remains the owner of normal gameplay pacing.
use super::{IsolatedRollback, RollbackConfig, RollbackWork, TICKS_PER_SECOND};
use crate::{Machine, Result};
use ggrs::{Config, Frame, GgrsEvent, GgrsRequest, P2PSession, SessionState};
use std::time::{Duration, Instant};

// The simulation advances at most one new tick per pump. Wall deadlines
// missed during a load or network stall are rebased without skipping any
// agreed simulation frame; rollback reexecution remains unrestricted.
const TICK_UNITS: u128 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct PacingStats {
    pub completed: u64,
    /// Exclusive frontier of confirmed inputs already applied by the guest.
    pub applied_confirmed: u64,
    pub recovered: u64,
    pub pending: u64,
    pub peak_pending: u64,
    pub rebased_deadlines: u64,
    pub rebased_wall_time: Duration,
    pub stalled_attempts: u64,
    pub blocked_polls: u64,
    pub wait_recommendations: u64,
    pub recommended_wait_frames: u64,
    pub network_interruptions: u64,
    pub network_resumptions: u64,
    pub media_commands: u64,
    pub media_time: Duration,
}

/// Wall time is accounted for separately from completed session frames. A
/// stalled or replay-only batch cannot retire a tick. Retain the sampled
/// local input for that frame until the session actually advances.
#[derive(Default)]
pub struct OnlinePacer {
    last_elapsed: Duration,
    schedule_offset: u128,
    frame_limit: Option<u64>,
    wait_until: Duration,
    retained_input: Option<u16>,
    blocked_confirmation: Option<ggrs::Frame>,
    failed: bool,
    stats: PacingStats,
}

pub struct PacedBatch {
    pub frame: u64,
    pub net_advance: bool,
    pub work: RollbackWork,
    pub cost: Duration,
}

impl OnlinePacer {
    pub fn stats(&self) -> &PacingStats {
        &self.stats
    }

    pub fn tick_due(&self, elapsed: Duration) -> bool {
        self.target(elapsed, self.frame_limit.unwrap_or(u64::MAX)) > self.stats.completed
    }

    fn target(&self, elapsed: Duration, frame_limit: u64) -> u64 {
        let units = elapsed.as_nanos() * TICKS_PER_SECOND as u128;
        (units.saturating_sub(self.schedule_offset) / TICK_UNITS)
            .min(u128::from(frame_limit)) as u64
    }

    pub(crate) fn record_media(&mut self, commands: usize, elapsed: Duration) {
        self.stats.media_commands += commands as u64;
        self.stats.media_time += elapsed;
    }

    fn account(&mut self, elapsed: Duration, frame_limit: u64) -> Result<()> {
        if elapsed < self.last_elapsed {
            return Err("Online pacing clock moved backwards".into());
        }
        if self.frame_limit.is_some_and(|limit| limit != frame_limit) {
            return Err("Online session frame limit changed after starting".into());
        }
        self.frame_limit = Some(frame_limit);
        self.last_elapsed = elapsed;
        let target = self.target(elapsed, frame_limit);
        if target < self.stats.completed {
            return Err("Online target precedes completed frames".into());
        }
        let pending = target - self.stats.completed;
        self.stats.peak_pending = self.stats.peak_pending.max(pending);
        let active_units = u128::from(self.stats.completed + 1) * TICK_UNITS;
        let elapsed_units = elapsed.as_nanos() * TICKS_PER_SECOND as u128;
        let lateness = elapsed_units.saturating_sub(self.schedule_offset).saturating_sub(active_units);
        if pending > 0 && lateness >= TICK_UNITS / 2 {
            // A long load or network wait must not turn into seconds of
            // accelerated gameplay. Preserve tick numbering and all input
            // history, but start the next wall deadline one period from now.
            self.schedule_offset = elapsed_units - active_units;
            self.stats.rebased_deadlines += pending - 1;
            self.stats.rebased_wall_time = Duration::from_nanos(
                (self.schedule_offset / TICKS_PER_SECOND as u128).min(u128::from(u64::MAX)) as u64,
            );
        }
        self.stats.pending = pending.min(1);
        Ok(())
    }

    fn retire(&mut self, advanced: bool) {
        if advanced {
            self.stats.recovered += u64::from(self.stats.pending > 1);
            self.stats.completed += 1;
            self.stats.pending -= 1;
            self.retained_input = None;
        } else {
            self.stats.stalled_attempts += 1;
        }
    }

    fn events<C: Config>(&mut self, session: &mut P2PSession<C>, elapsed: Duration) -> Result<()> {
        for event in session.events() {
            match event {
                GgrsEvent::Disconnected { .. } => {
                    return Err("Online participant disconnected".into())
                }
                GgrsEvent::DesyncDetected { frame, local_checksum, remote_checksum, .. } =>
                    return Err(format!("Online checksum mismatch frame={frame} local={local_checksum:032x} remote={remote_checksum:032x}")),
                GgrsEvent::NetworkInterrupted { disconnect_timeout, .. } => {
                    self.stats.network_interruptions += 1;
                    rbo_diagnostics::line(format_args!("RBO_ONLINE network_event=interrupted frame={} disconnect_timeout_ms={disconnect_timeout}", self.stats.completed));
                }
                GgrsEvent::NetworkResumed { .. } => {
                    self.stats.network_resumptions += 1;
                    rbo_diagnostics::line(format_args!("RBO_ONLINE network_event=resumed frame={}", self.stats.completed));
                }
                GgrsEvent::WaitRecommendation { skip_frames } => {
                    self.stats.wait_recommendations += 1;
                    self.stats.recommended_wait_frames += u64::from(skip_frames);
                    // Polling continues during the recommended wait. Missed
                    // wall deadlines are rebased, preserving all game frames.
                    let wait =
                        Duration::from_secs_f64(f64::from(skip_frames) / TICKS_PER_SECOND as f64);
                    self.wait_until = self.wait_until.max(elapsed.saturating_add(wait));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Pump from a monotonic session clock started after synchronization.
    /// frame_limit is a fixed upper bound (the benchmark supplies its exact
    /// target). No wall time is consumed by reexecution.
    pub fn pump(
        &mut self,
        session: &mut P2PSession<RollbackConfig>,
        bridge: &mut IsolatedRollback,
        local_handle: usize,
        elapsed: Duration,
        frame_limit: u64,
        sample: impl FnMut(u64) -> u16,
        mut tick: impl FnMut(&mut Machine, &[u16]) -> Result<()>,
        observe: impl FnMut(PacedBatch),
    ) -> Result<()> {
        self.pump_requests(
            session,
            bridge.frame(),
            local_handle,
            elapsed,
            frame_limit,
            sample,
            |requests, frame| bridge.apply(requests, frame, &mut tick),
            observe,
        )
    }

    /// The same pacer can drive the cooperative execution owner, whose GGRS
    /// state contains all guest thread contexts and virtual services.
    pub fn pump_requests<C: Config<Input = u16>>(
        &mut self,
        session: &mut P2PSession<C>,
        execution_frame: Frame,
        local_handle: usize,
        elapsed: Duration,
        frame_limit: u64,
        mut sample: impl FnMut(u64) -> u16,
        mut apply: impl FnMut(Vec<GgrsRequest<C>>, Frame) -> Result<RollbackWork>,
        mut observe: impl FnMut(PacedBatch),
    ) -> Result<()> {
        if self.failed {
            return Err("Online pacer is invalid after a session error".into());
        }
        self.failed = true;
        if session.current_state() != SessionState::Running
            || i64::from(session.current_frame()) != self.stats.completed as i64
            || session.current_frame() != execution_frame
        {
            return Err("Online pacer requires a synchronized session at its current frame".into());
        }
        self.account(elapsed, frame_limit)?;
        session.poll_remote_clients();
        self.events(session, elapsed)?;
        // After GGRS refuses to advance because its prediction horizon is
        // exhausted, polling still services retransmissions. Until the
        // minimum confirmed frame changes there is no new simulation tick
        // to retire; avoid repeating snapshot requests on every poll.
        if self.blocked_confirmation == Some(session.confirmed_frame()) {
            self.stats.blocked_polls += 1;
            self.failed = false;
            return Ok(());
        }
        self.blocked_confirmation = None;
        let attempts = self.stats.pending;
        for _ in 0..attempts {
            if elapsed < self.wait_until {
                break;
            }
            let before = session.current_frame();
            let buttons = *self
                .retained_input
                .get_or_insert_with(|| sample(self.stats.completed));
            let started = Instant::now();
            session
                .add_local_input(local_handle, buttons)
                .map_err(|error| error.to_string())?;
            // Network confirmation can advance during a poll without the guest
            // having corrected old predictions. Commit external effects only
            // after the GGRS request batch has successfully been applied. Read
            // the frontier before advance_frame's internal poll for a safe,
            // conservative lower bound on its reconciliation work.
            let confirmed_before = session.confirmed_frame();
            let requests = session.advance_frame().map_err(|error| error.to_string())?;
            let work = apply(requests, session.current_frame())?;
            let confirmed = (i64::from(confirmed_before) + 1).max(0) as u64;
            self.stats.applied_confirmed = self
                .stats
                .applied_confirmed
                .max(confirmed.min(session.current_frame() as u64));
            let advanced = session.current_frame() != before;
            self.retire(advanced);
            observe(PacedBatch {
                frame: self.stats.completed,
                net_advance: advanced,
                work,
                cost: started.elapsed(),
            });
            self.events(session, elapsed)?;
            if !advanced {
                let confirmed = session.confirmed_frame();
                let frames_ahead = before - confirmed.max(0);
                if frames_ahead >= session.max_prediction() as i32 {
                    self.blocked_confirmation = Some(confirmed);
                }
                break;
            }
        }
        self.failed = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_deadlines_do_not_retire_simulation_ticks() {
        let mut clock = OnlinePacer::default();
        assert!(!clock.tick_due(Duration::from_nanos(8_333_333)));
        assert!(clock.tick_due(Duration::from_nanos(8_333_334)));
        clock.account(Duration::from_nanos(8_333_334), 3).unwrap();
        clock.retire(true);
        for nanos in [9_000_000, 12_000_000, 16_666_666] {
            assert!(!clock.tick_due(Duration::from_nanos(nanos)));
        }
        assert!(clock.tick_due(Duration::from_nanos(16_666_667)));
        assert_eq!(clock.stats.completed, 1);
    }

    #[test]
    fn long_stalls_rebase_wall_deadlines_without_skipping_simulation_frames() {
        let mut clock = OnlinePacer::default();
        clock.account(Duration::from_secs(1), 1000).unwrap();
        assert_eq!(clock.stats.pending, 1);
        assert_eq!(clock.stats.peak_pending, 120);
        assert_eq!(clock.stats.rebased_deadlines, 119);
        for _ in 0..4 {
            clock.retire(false);
        }
        assert_eq!(clock.stats.completed, 0);
        assert_eq!(clock.stats.pending, 1);
        clock.retire(true);
        assert_eq!(clock.stats.completed, 1);
        assert!(!clock.tick_due(Duration::from_millis(1008)));
        assert!(clock.tick_due(Duration::from_nanos(1_008_333_334)));
        clock.account(Duration::from_nanos(1_008_333_334), 1000).unwrap();
        clock.retire(true);
        assert_eq!(clock.stats.completed, 2);
        assert_eq!(clock.stats.pending, 0);
        clock.account(Duration::from_secs(2), 1000).unwrap();
        assert_eq!(clock.stats.pending, 1);
        clock.retire(true);
        assert_eq!(clock.stats.completed, 3);
        assert!(!clock.tick_due(Duration::from_millis(2008)));
        assert!(clock.account(Duration::from_secs(1), 1000).is_err());
        assert!(clock.account(Duration::from_secs(2), 240).is_err());
    }

    #[test]
    fn steady_clock_delivers_120_ticks_per_second_and_late_single_tick_resumes_normally() {
        let mut clock = OnlinePacer::default();
        for frame in 1..=120 {
            let elapsed = Duration::from_nanos((frame * 1_000_000_000u64).div_ceil(120));
            clock.account(elapsed, 1000).unwrap();
            assert_eq!(clock.stats.pending, 1);
            clock.retire(true);
        }
        assert_eq!(clock.stats.completed, 120);
        assert_eq!(clock.stats.rebased_wall_time, Duration::ZERO);
        clock.account(Duration::from_millis(1015), 1000).unwrap();
        clock.retire(true);
        assert!(!clock.tick_due(Duration::from_millis(1023)));
        assert!(clock.tick_due(Duration::from_millis(1024)));
        assert_eq!(clock.stats.completed, 121);
    }
}
