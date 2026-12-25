//! Independent wall-clock evidence for the cooperative 120 Hz source driver
//! and the asynchronous (confirmed-frame) presentation loop.
use crate::low_rate::LowRate;
use rbo_runtime::online::{
    connection::GameConnection,
    pacing::{PacedBatch, PacingStats},
    TICKS_PER_SECOND,
};
use std::time::Duration;

fn ms(value: Duration) -> f64 { value.as_secs_f64() * 1000.0 }

#[derive(Default)]
struct Samples {
    tick_low: LowRate,
    present_low: LowRate,
    unique_low: LowRate,
    max_tick_gap: Duration,
    max_present_gap: Duration,
    short_ticks: u64,
    late_ticks: u64,
    updates: u64,
    replays: u64,
    predicted_updates: u64,
    saves: u64,
    restores: u64,
    copied_bytes: u64,
    max_replay_depth: u64,
    batch_time: Duration,
    max_batch: Duration,
    simulation: Duration,
    capture: Duration,
    restore: Duration,
    hash: Duration,
    presents: u64,
    repeat_deferred: u64,
    unique: u64,
    present_time: Duration,
}
impl Samples {
    fn observe(&mut self, batch: &PacedBatch, gap: Option<Duration>) {
        let work = &batch.work;
        self.updates += work.updates as u64;
        self.replays += work.replayed_updates as u64;
        self.predicted_updates += work.predicted_updates as u64;
        self.saves += work.saves as u64;
        self.restores += work.restores as u64;
        self.copied_bytes += work.copied_bytes as u64;
        self.max_replay_depth = self.max_replay_depth.max(work.replayed_updates as u64);
        self.batch_time += batch.cost;
        self.max_batch = self.max_batch.max(batch.cost);
        self.simulation += work.simulation_time;
        self.capture += work.capture_time;
        self.restore += work.restore_time;
        self.hash += work.hash_time;
        if let Some(gap) = gap {
            self.tick_low.add(gap, 1);
            self.max_tick_gap = self.max_tick_gap.max(gap);
            self.short_ticks += u64::from(gap.as_nanos() * TICKS_PER_SECOND as u128 * 2 < 1_000_000_000);
            self.late_ticks += u64::from(gap.as_nanos() * TICKS_PER_SECOND as u128 > 2_000_000_000);
        }
    }
    fn presented(&mut self, unique: bool, cost: Duration, gap: Option<Duration>, unique_gap: Option<Duration>) {
        self.presents += 1;
        self.unique += u64::from(unique);
        self.present_time += cost;
        if let Some(gap) = unique_gap { self.unique_low.add(gap, 1); }
        if let Some(gap) = gap {
            self.present_low.add(gap, 1);
            self.max_present_gap = self.max_present_gap.max(gap);
        }
    }
}

#[derive(Default)]
struct PeerRtt {
    last: Option<u128>,
    jitter: f64,
}

#[derive(Default)]
pub(super) struct OnlineTrace {
    interval: Samples,
    total: Samples,
    last_tick: Option<Duration>,
    last_present: Option<Duration>,
    last_unique_present: Option<Duration>,
    previous: PacingStats,
    previous_captured: u64,
    last_report: Duration,
    initial_source_updates: u64,
    last_scene: Option<u32>,
    last_source_timer: Option<(u64, u64, u32)>,
    peers: [PeerRtt; 3],
}

impl OnlineTrace {
    pub(super) fn new(initial_source_updates: u64) -> Self {
        Self { initial_source_updates, ..Default::default() }
    }

    pub(super) fn repeat_deferred(&mut self) {
        self.interval.repeat_deferred += 1;
        self.total.repeat_deferred += 1;
    }

    pub(super) fn observe(&mut self, batch: PacedBatch, elapsed: Duration) {
        let gap = if batch.net_advance {
            self.last_tick.replace(elapsed).map(|last| elapsed.saturating_sub(last))
        } else { None };
        self.interval.observe(&batch, gap);
        self.total.observe(&batch, gap);
        if batch.work.restores != 0 || batch.cost >= Duration::from_millis(100) {
            rbo_diagnostics::line(format_args!(
                "RBO_ONLINE batch frame={} elapsed_ms={:.3} advanced={} predicted_updates={} restores={} replayed_updates={} saves={} copied_bytes={} batch_ms={:.3} simulation_ms={:.3} capture_ms={:.3} restore_ms={:.3} hash_ms={:.3}",
                batch.frame, ms(elapsed), batch.net_advance, batch.work.predicted_updates,
                batch.work.restores, batch.work.replayed_updates, batch.work.saves,
                batch.work.copied_bytes, ms(batch.cost), ms(batch.work.simulation_time),
                ms(batch.work.capture_time), ms(batch.work.restore_time), ms(batch.work.hash_time),
            ));
        }
    }

    pub(super) fn presented(&mut self, unique: bool, cost: Duration, elapsed: Duration) {
        let gap = self.last_present.replace(elapsed).map(|last| elapsed.saturating_sub(last));
        let unique_gap = if unique {
            self.last_unique_present.replace(elapsed).map(|last| elapsed.saturating_sub(last))
        } else { None };
        self.interval.presented(unique, cost, gap, unique_gap);
        self.total.presented(unique, cost, gap, unique_gap);
    }

    pub(super) fn report_due(&self, elapsed: Duration) -> bool {
        elapsed.saturating_sub(self.last_report) >= Duration::from_secs(1)
    }

    pub(super) fn report(
        &mut self, elapsed: Duration, stats: &PacingStats, connection: &GameConnection,
        source_updates: u64, scene: Option<u32>, location: Option<(u32, u32)>,
        source_timer: Option<(u64, u64, u32)>, captured: u64, final_report: bool,
    ) {
        let interval = elapsed.saturating_sub(self.last_report);
        if !final_report && interval < Duration::from_secs(1) { return; }
        let seconds = interval.as_secs_f64();
        let ticks = stats.completed - self.previous.completed;
        let frames = captured - self.previous_captured;
        let logic = source_updates.saturating_sub(self.initial_source_updates);
        let simulated_ms = stats.completed as f64 * 1000.0 / TICKS_PER_SECOND as f64;
        let wall_target = (elapsed.saturating_sub(stats.rebased_wall_time).as_nanos() * TICKS_PER_SECOND as u128 / 1_000_000_000)
            .min(u128::from(i32::MAX as u64)) as u64;
        let wall_pending = wall_target.saturating_sub(stats.completed);
        let scope = if final_report { "final_interval" } else { "interval" };
        let (stage, area) = location.map_or((0, 0), |v| v);
        let rate = |count: u64| if seconds > 0.0 { count as f64 / seconds } else { 0.0 };
        rbo_diagnostics::line(format_args!(
            "RBO_ONLINE pacing scope={scope} scene_start={:?} scene_end={scene:?} stage={stage} area={area} wall_ms={:.3} simulated_ms={simulated_ms:.3} drift_ms={:.3} interval_ms={:.3} ticks={} source_logic_updates={logic} logic_minus_ticks={} confirmed={} net_confirmed={} pending={} wall_pending={wall_pending} peak_pending={} recovered={} recovered_interval={} rebased_deadlines={} rebased_interval={} rebased_wall_ms={:.3} aps={:.2} interval_aps={:.2} speed_ratio={:.4} low_1pct_avg_aps={:.2} longest_tick_gap_ms={:.3} short_tick_intervals={} late_tick_intervals={} stalled_attempts={} blocked_polls={} wait_recommendations={} wait_frames={} interruptions={} resumptions={}",
            self.last_scene, ms(elapsed), ms(elapsed)-simulated_ms, ms(interval),
            stats.completed, i128::from(logic)-i128::from(stats.completed),
            stats.applied_confirmed, connection.session.confirmed_frame(), stats.pending,
            stats.peak_pending, stats.recovered, stats.recovered-self.previous.recovered,
            stats.rebased_deadlines, stats.rebased_deadlines-self.previous.rebased_deadlines,
            ms(stats.rebased_wall_time),
            stats.completed as f64 / elapsed.as_secs_f64().max(f64::EPSILON), rate(ticks),
            rate(ticks) / TICKS_PER_SECOND as f64, self.interval.tick_low.mean().unwrap_or(0.0),
            ms(self.interval.max_tick_gap), self.interval.short_ticks, self.interval.late_ticks,
            stats.stalled_attempts-self.previous.stalled_attempts, stats.blocked_polls-self.previous.blocked_polls,
            stats.wait_recommendations-self.previous.wait_recommendations,
            stats.recommended_wait_frames-self.previous.recommended_wait_frames,
            stats.network_interruptions-self.previous.network_interruptions,
            stats.network_resumptions-self.previous.network_resumptions,
        ));
        if let Some((counter, frequency, configured_hz)) = source_timer {
            let elapsed_counter_ms = self.last_source_timer
                .filter(|&(_, prior_frequency, _)| frequency != 0 && prior_frequency == frequency)
                .and_then(|(prior, _, _)| counter.checked_sub(prior))
                .map(|delta| delta as f64 * 1000.0 / frequency as f64);
            let delta = elapsed_counter_ms.map_or("na".into(), |value| format!("{value:.3}"));
            let ratio = elapsed_counter_ms.filter(|_| seconds > 0.0)
                .map_or("na".into(), |value| format!("{:.4}", value / ms(interval)));
            rbo_diagnostics::line(format_args!(
                "RBO_ONLINE clock frame={} source_qpc_counter={counter} source_qpc_hz={frequency} configured_aps={configured_hz} source_qpc_delta_ms={delta} source_qpc_wall_ratio={ratio}",
                stats.completed,
            ));
        }
        let work = &self.interval;
        rbo_diagnostics::line(format_args!(
            "RBO_ONLINE rollback scope={scope} frame={} executed_updates={} replayed_updates={} predicted_updates={} saves={} restores={} max_replay_depth={} copied_bytes={} batch_ms={:.3} max_batch_ms={:.3} simulation_ms={:.3} capture_ms={:.3} restore_ms={:.3} hash_ms={:.3} confirmed_commands={} confirmed_media_ms={:.3}",
            stats.completed, work.updates, work.replays, work.predicted_updates, work.saves, work.restores,
            work.max_replay_depth, work.copied_bytes, ms(work.batch_time), ms(work.max_batch),
            ms(work.simulation), ms(work.capture), ms(work.restore), ms(work.hash),
            stats.media_commands-self.previous.media_commands, ms(stats.media_time-self.previous.media_time),
        ));
        rbo_diagnostics::line(format_args!(
            "RBO_ONLINE presentation scope={scope} frame={} captured_source_frames={frames} presented={} unique_presented={} repeated_presented={} fps={:.2} source_fps={:.2} unique_fps={:.2} low_1pct_avg_unique_fps={:.2} low_1pct_avg_fps={:.2} longest_present_gap_ms={:.3} presentation_ms={:.3} repeat_deferred_for_simulation={}",
            stats.completed, work.presents, work.unique, work.presents-work.unique,
            rate(work.presents), rate(frames), rate(work.unique), work.unique_low.mean().unwrap_or(0.0), work.present_low.mean().unwrap_or(0.0),
            ms(work.max_present_gap), ms(work.present_time), work.repeat_deferred,
        ));
        if connection.roster.player_count() == 1 {
            rbo_diagnostics::line(format_args!("RBO_ONLINE network frame={} mode=solo ping_ms=na rtt_jitter_ms=na peers=0", stats.completed));
        } else {
            for slot in 0..connection.roster.player_count() {
                if slot == connection.roster.local_slot() { continue; }
                let Ok(network) = connection.session.network_stats(slot) else {
                    rbo_diagnostics::line(format_args!("RBO_ONLINE network frame={} peer_slot={} stats=unavailable", stats.completed, slot+1));
                    continue;
                };
                let peer = &mut self.peers[slot];
                if let Some(previous) = peer.last {
                    let delta = network.ping.abs_diff(previous) as f64;
                    peer.jitter += (delta-peer.jitter)/16.0;
                }
                peer.last = Some(network.ping);
                rbo_diagnostics::line(format_args!(
                    "RBO_ONLINE network frame={} peer_slot={} ping_ms={} rtt_jitter_ms={:.3} jitter_basis=rtt_sample_delta send_queue={} kbps_sent={} local_frames_behind={} remote_frames_behind={}",
                    stats.completed, slot+1, network.ping, peer.jitter,
                    network.send_queue_len, network.kbps_sent, network.local_frames_behind, network.remote_frames_behind,
                ));
            }
        }
        if final_report {
            let total = &self.total;
            let seconds = elapsed.as_secs_f64().max(f64::EPSILON);
            rbo_diagnostics::line(format_args!(
                "RBO_ONLINE summary ticks={} confirmed={} pending={} recovered={} rebased_deadlines={} rebased_wall_ms={:.3} aps={:.2} low_1pct_avg_aps={:.2} fps={:.2} low_1pct_avg_fps={:.2} captured_source_frames={captured} unique_presented={} repeated_presented={} unique_fps={:.2} low_1pct_avg_unique_fps={:.2} predicted_updates={} rollback_loads={} replayed_updates={} max_replay_depth={} longest_tick_gap_ms={:.3} longest_present_gap_ms={:.3} wall_ms={:.3} simulated_ms={simulated_ms:.3}",
                stats.completed, stats.applied_confirmed, stats.pending, stats.recovered,
                stats.rebased_deadlines, ms(stats.rebased_wall_time),
                stats.completed as f64 / seconds, total.tick_low.mean().unwrap_or(0.0),
                total.presents as f64 / seconds, total.present_low.mean().unwrap_or(0.0),
                total.unique, total.presents-total.unique, total.unique as f64 / seconds, total.unique_low.mean().unwrap_or(0.0), total.predicted_updates, total.restores,
                total.replays, total.max_replay_depth, ms(total.max_tick_gap), ms(total.max_present_gap), ms(elapsed),
            ));
        }
        self.previous = *stats;
        self.previous_captured = captured;
        self.last_report = elapsed;
        self.last_scene = scene;
        self.last_source_timer = source_timer;
        self.interval = Samples::default();
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use rbo_runtime::online::RollbackWork;

    #[test]
    fn reexecution_and_repeated_presents_have_separate_counters() {
        let mut trace = OnlineTrace::new(90);
        trace.observe(PacedBatch {
            frame: 1, net_advance: true, cost: Duration::from_millis(2),
            work: RollbackWork { updates: 1, ..Default::default() },
        }, Duration::from_millis(8));
        trace.observe(PacedBatch {
            frame: 1, net_advance: false, cost: Duration::from_millis(3),
            work: RollbackWork { updates: 2, replayed_updates: 2, restores: 1, ..Default::default() },
        }, Duration::from_millis(12));
        trace.observe(PacedBatch {
            frame: 2, net_advance: true, cost: Duration::from_millis(1),
            work: RollbackWork { updates: 1, ..Default::default() },
        }, Duration::from_millis(16));
        trace.presented(true, Duration::from_millis(1), Duration::from_millis(9));
        trace.presented(false, Duration::from_millis(1), Duration::from_millis(11));
        trace.presented(false, Duration::from_millis(1), Duration::from_millis(13));
        assert_eq!(trace.total.updates, 4);
        assert_eq!(trace.total.replays, 2);
        assert_eq!(trace.total.restores, 1);
        assert_eq!(trace.total.tick_low.mean(), Some(125.0));
        assert_eq!(trace.total.presents, 3);
        assert_eq!(trace.total.unique, 1);
        assert_eq!(trace.total.present_low.mean(), Some(500.0));
        trace.presented(true, Duration::from_millis(1), Duration::from_millis(17));
        assert_eq!(trace.total.unique_low.mean(), Some(125.0));
    }
}
