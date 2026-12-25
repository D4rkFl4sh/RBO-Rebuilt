//! Controlled, wall-clock-paced ON07 benchmark. No game data or real peers.
use super::{
    pacing::{OnlinePacer, PacedBatch},
    tavern::TavernRoster,
    *,
};
use crate::{
    machine::{HEAP_BASE, HEAP_SIZE},
    Memory, Permission,
};
use ggrs::{Message, NonBlockingSocket, P2PSession, SessionState};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, thread};

const STATE: u32 = 0x2000;
const LIMIT: usize = 128 * 1024 * 1024;
const SECONDS: u64 = 4;
const FRAMES: u64 = SECONDS * TICKS_PER_SECOND as u64;
const DIRTY_PAGES: usize = 64;

#[derive(Clone, Copy)]
struct Profile {
    name: &'static str,
    delay_ms: u64,
    jitter_ms: u64,
    loss_per_mille: u64,
    prediction: usize,
    input_delay: usize,
    dirty_pages: usize,
}

const CLEAN: Profile = Profile {
    name: "clean",
    delay_ms: 0,
    jitter_ms: 0,
    loss_per_mille: 0,
    prediction: PREDICTION_WINDOW,
    input_delay: INPUT_DELAY,
    dirty_pages: DIRTY_PAGES,
};
const MODERATE: Profile = Profile {
    name: "moderate",
    delay_ms: 20,
    jitter_ms: 5,
    loss_per_mille: 10,
    ..CLEAN
};
const HARSH: Profile = Profile {
    name: "harsh",
    delay_ms: 50,
    jitter_ms: 20,
    loss_per_mille: 50,
    ..CLEAN
};
const TUNED: Profile = Profile {
    name: "harsh_tuned",
    prediction: RollbackTiming::HIGH_LATENCY.prediction,
    input_delay: RollbackTiming::HIGH_LATENCY.input_delay,
    ..HARSH
};
const STRESS: Profile = Profile {
    name: "stress",
    delay_ms: 90,
    jitter_ms: 25,
    loss_per_mille: 80,
    prediction: 20,
    input_delay: 6,
    dirty_pages: 256,
};

struct Packet {
    from: SocketAddr,
    sent_at: Instant,
    due_at: Instant,
    message: Message,
}

struct Network {
    profile: Profile,
    rng: u64,
    queues: BTreeMap<SocketAddr, Vec<Packet>>,
    sent: u64,
    dropped: u64,
    delays: Vec<f64>,
    previous_delays: BTreeMap<(SocketAddr, SocketAddr), f64>,
    jitter: Vec<f64>,
}

impl Network {
    fn new() -> Self {
        Self {
            profile: CLEAN,
            rng: 0x5a17_b49d_936f_0123,
            queues: BTreeMap::new(),
            sent: 0,
            dropped: 0,
            delays: Vec::new(),
            previous_delays: BTreeMap::new(),
            jitter: Vec::new(),
        }
    }

    fn random(&mut self) -> u64 {
        // Fixed xorshift seed; wall-clock poll timing may vary between runs.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn start_profile(&mut self, profile: Profile) {
        self.profile = profile;
        self.sent = 0;
        self.dropped = 0;
        self.delays.clear();
        self.previous_delays.clear();
        self.jitter.clear();
    }
}

struct ImpairedSocket {
    address: SocketAddr,
    network: Rc<RefCell<Network>>,
}

impl NonBlockingSocket<SocketAddr> for ImpairedSocket {
    fn send_to(&mut self, message: &Message, destination: &SocketAddr) {
        let mut network = self.network.borrow_mut();
        network.sent += 1;
        let profile = network.profile;
        if network.random() % 1000 < profile.loss_per_mille {
            network.dropped += 1;
            return;
        }
        let span = profile.jitter_ms * 2 + 1;
        let jitter = (network.random() % span) as i64 - profile.jitter_ms as i64;
        let delay = Duration::from_millis((profile.delay_ms as i64 + jitter).max(0) as u64);
        let sent_at = Instant::now();
        network
            .queues
            .entry(*destination)
            .or_default()
            .push(Packet {
                from: self.address,
                sent_at,
                due_at: sent_at + delay,
                message: message.clone(),
            });
    }

    fn receive_all_messages(&mut self) -> Vec<(SocketAddr, Message)> {
        let now = Instant::now();
        let mut network = self.network.borrow_mut();
        let queued = network.queues.remove(&self.address).unwrap_or_default();
        let (mut ready, pending): (Vec<_>, Vec<_>) =
            queued.into_iter().partition(|packet| packet.due_at <= now);
        if !pending.is_empty() {
            network.queues.insert(self.address, pending);
        }
        ready.sort_unstable_by_key(|packet| packet.due_at);
        ready
            .into_iter()
            .map(|packet| {
                let elapsed = now.duration_since(packet.sent_at).as_secs_f64() * 1000.;
                network.delays.push(elapsed);
                if let Some(previous) = network
                    .previous_delays
                    .insert((packet.from, self.address), elapsed)
                {
                    network.jitter.push((elapsed - previous).abs());
                }
                (packet.from, packet.message)
            })
            .collect()
    }
}

#[derive(Default)]
struct Metrics {
    batch_ms: Vec<f64>,
    rollback_ms: Vec<f64>,
    capture_ms: Vec<f64>,
    restore_ms: Vec<f64>,
    replayed: usize,
    restores: usize,
    max_depth: usize,
    max_copied_bytes: usize,
    total_copied_bytes: usize,
    completed_at_deadlines: Vec<u64>,
    completion_ms: Vec<f64>,
}

impl Metrics {
    fn record(&mut self, batch: PacedBatch, elapsed: Duration) {
        let cost = batch.cost.as_secs_f64() * 1000.;
        self.batch_ms.push(cost);
        if batch.work.restores != 0 {
            self.rollback_ms.push(cost);
            self.restore_ms
                .push(batch.work.restore_time.as_secs_f64() * 1000.);
        }
        if batch.work.saves != 0 {
            self.capture_ms
                .push(batch.work.capture_time.as_secs_f64() * 1000.);
        }
        if batch.net_advance {
            self.completion_ms.push(elapsed.as_secs_f64() * 1000.);
        }
        self.replayed += batch.work.replayed_updates;
        self.restores += batch.work.restores;
        self.max_depth = self.max_depth.max(batch.work.replayed_updates);
        self.max_copied_bytes = self.max_copied_bytes.max(batch.work.copied_bytes);
        self.total_copied_bytes += batch.work.copied_bytes;
    }
}

struct Peer {
    session: P2PSession<RollbackConfig>,
    bridge: IsolatedRollback,
    pacer: OnlinePacer,
    metrics: Metrics,
}

fn fixture(players: usize) -> IsolatedRollback {
    let mut memory = Memory::default();
    memory
        .map(STATE, 4096, Permission::ReadWrite, "network benchmark", &[])
        .unwrap();
    let machine = Machine::from_image(memory, vec![], b"", false).unwrap();
    IsolatedRollback::new(machine, players, LIMIT, false).unwrap()
}

fn input(frame: u64, slot: usize) -> u16 {
    // Change input every tick to exercise misprediction. Neutral tail allows
    // pending confirmations to settle before checking the final state.
    if frame + 40 >= FRAMES {
        0
    } else {
        ((frame * 73 + slot as u64 * 997 + 1) & 0x3fff) as u16
    }
}

fn tick(machine: &mut Machine, buttons: &[u16], dirty_pages: usize) -> Result<()> {
    let mut value = machine.memory.read32(STATE)?;
    for &button in buttons {
        value = value.wrapping_mul(31).wrapping_add(u32::from(button));
    }
    value = value.wrapping_add(machine.logic_updates as u32 + 1);
    machine.memory.write32(STATE, value)?;
    for index in 0..dirty_pages {
        let page = (index * 257) % (HEAP_SIZE as usize / 4096);
        machine
            .memory
            .write32(HEAP_BASE + (page * 4096) as u32, value ^ index as u32)?;
    }
    machine.record_logic_update();
    Ok(())
}

fn p(values: &[f64], percentile: usize) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[(sorted.len() * percentile).div_ceil(100).saturating_sub(1)]
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn run(players: usize, profile: Profile) {
    let addresses: Vec<SocketAddr> = (0..players)
        .map(|slot| format!("127.0.0.1:{}", 44000 + slot).parse().unwrap())
        .collect();
    let network = Rc::new(RefCell::new(Network::new()));
    let mut peers = Vec::new();
    for &address in &addresses {
        let roster = TavernRoster::new(addresses.clone(), address).unwrap();
        let socket = ImpairedSocket {
            address,
            network: network.clone(),
        };
        peers.push(Peer {
            session: roster
                .builder_with_timing(RollbackTiming {
                    prediction: profile.prediction,
                    input_delay: profile.input_delay,
                })
                .unwrap()
                .start_p2p_session(socket)
                .unwrap(),
            bridge: fixture(players),
            pacer: OnlinePacer::default(),
            metrics: Metrics::default(),
        });
    }
    // Clean handshake, then apply the selected data-phase transport profile.
    for _ in 0..100 {
        for peer in &mut peers {
            peer.session.poll_remote_clients();
        }
        if peers
            .iter()
            .all(|peer| peer.session.current_state() == SessionState::Running)
        {
            break;
        }
    }
    assert!(peers
        .iter()
        .all(|peer| peer.session.current_state() == SessionState::Running));
    network.borrow_mut().start_profile(profile);
    let start = Instant::now();
    let mut next_deadline = 1;
    let mut ping = Vec::new();
    let mut max_frame_skew = 0;
    let mut end_elapsed = Duration::ZERO;
    while start.elapsed() < Duration::from_secs(SECONDS + 5) {
        for (slot, peer) in peers.iter_mut().enumerate() {
            peer.pacer
                .pump(
                    &mut peer.session,
                    &mut peer.bridge,
                    slot,
                    start.elapsed(),
                    FRAMES,
                    |frame| input(frame, slot),
                    |machine, buttons| tick(machine, buttons, profile.dirty_pages),
                    |batch| peer.metrics.record(batch, start.elapsed()),
                )
                .unwrap();
        }
        let min_frame = peers
            .iter()
            .map(|peer| peer.pacer.stats().completed)
            .min()
            .unwrap();
        let max_frame = peers
            .iter()
            .map(|peer| peer.pacer.stats().completed)
            .max()
            .unwrap();
        max_frame_skew = max_frame_skew.max(max_frame - min_frame);
        while next_deadline <= SECONDS && start.elapsed() >= Duration::from_secs(next_deadline) {
            for (local, peer) in peers.iter_mut().enumerate() {
                peer.metrics
                    .completed_at_deadlines
                    .push(peer.pacer.stats().completed);
                for remote in 0..players {
                    if local != remote {
                        if let Ok(stats) = peer.session.network_stats(remote) {
                            if stats.ping > 0 {
                                ping.push(stats.ping as f64);
                            }
                        }
                    }
                }
            }
            next_deadline += 1;
        }
        if min_frame == FRAMES && end_elapsed.is_zero() {
            end_elapsed = start.elapsed();
        }
        if next_deadline > SECONDS
            && min_frame == FRAMES
            && peers
                .iter()
                .all(|peer| peer.session.confirmed_frame() >= FRAMES as Frame - 1)
        {
            break;
        }
        thread::sleep(Duration::from_micros(500));
    }
    let min_completed = peers
        .iter()
        .map(|peer| peer.pacer.stats().completed)
        .min()
        .unwrap();
    let mut reference = fixture(players);
    for frame in 0..FRAMES {
        let buttons: Vec<_> = (0..players)
            .map(|slot| {
                if frame < profile.input_delay as u64 {
                    0
                } else {
                    input(frame - profile.input_delay as u64, slot)
                }
            })
            .collect();
        tick(&mut reference.machine, &buttons, profile.dirty_pages).unwrap();
    }
    let expected = reference
        .machine
        .capture_isolated_snapshot(LIMIT)
        .unwrap()
        .state_hash();
    let equal = peers.iter_mut().all(|peer| {
        peer.bridge
            .machine
            .capture_isolated_snapshot(LIMIT)
            .unwrap()
            .state_hash()
            == expected
    });
    let completed_at_deadline = peers
        .iter()
        .map(|peer| *peer.metrics.completed_at_deadlines.last().unwrap_or(&0))
        .min()
        .unwrap();
    let worst_second = peers
        .iter()
        .flat_map(|peer| {
            let mut previous = 0;
            peer.metrics
                .completed_at_deadlines
                .iter()
                .map(move |&completed| {
                    let delta = completed - previous;
                    previous = completed;
                    delta
                })
        })
        .min()
        .unwrap_or(0);
    let collect = |get: fn(&Metrics) -> &Vec<f64>| {
        peers
            .iter()
            .flat_map(|peer| get(&peer.metrics).iter().copied())
            .collect::<Vec<_>>()
    };
    let batch_ms = collect(|m| &m.batch_ms);
    let rollback_ms = collect(|m| &m.rollback_ms);
    let capture_ms = collect(|m| &m.capture_ms);
    let restore_ms = collect(|m| &m.restore_ms);
    let gaps: Vec<_> = peers
        .iter()
        .flat_map(|peer| {
            peer.metrics
                .completion_ms
                .windows(2)
                .map(|window| window[1] - window[0])
        })
        .collect();
    let net = network.borrow();
    let replayed = peers
        .iter()
        .map(|peer| peer.metrics.replayed)
        .sum::<usize>();
    let restores = peers
        .iter()
        .map(|peer| peer.metrics.restores)
        .sum::<usize>();
    let max_depth = peers
        .iter()
        .map(|peer| peer.metrics.max_depth)
        .max()
        .unwrap();
    let peak_pending = peers
        .iter()
        .map(|peer| peer.pacer.stats().peak_pending)
        .max()
        .unwrap();
    let stalls = peers
        .iter()
        .map(|peer| peer.pacer.stats().stalled_attempts)
        .sum::<u64>();
    let blocked_polls = peers
        .iter()
        .map(|peer| peer.pacer.stats().blocked_polls)
        .sum::<u64>();
    let recovered = peers
        .iter()
        .map(|peer| peer.pacer.stats().recovered)
        .sum::<u64>();
    let waits = peers
        .iter()
        .map(|peer| peer.pacer.stats().wait_recommendations)
        .sum::<u64>();
    let max_copy = peers
        .iter()
        .map(|peer| peer.metrics.max_copied_bytes)
        .max()
        .unwrap();
    let total_copy = peers
        .iter()
        .map(|peer| peer.metrics.total_copied_bytes)
        .sum::<usize>();
    eprintln!(
        "ON07 profile={} players={players} pred={} delay_ticks={} dirty={} sent={} dropped={} loss_pct={:.2} one_way_avg={:.2} one_way_p95={:.2} jitter_avg={:.2} ping_avg={:.2} aps_min={:.2} worst_second={worst_second} gap_p99_ms={:.2} replayed={replayed} restores={restores} depth={max_depth} rollback_p95_ms={:.3} rollback_max_ms={:.3} batch_p95_ms={:.3} capture_p95_ms={:.3} restore_p95_ms={:.3} stalls={stalls} blocked_polls={blocked_polls} recovered={recovered} waits={waits} peak_pending={peak_pending} skew={max_frame_skew} max_copy_kib={} total_copy_mib={:.2} completion_s={:.3} completed={min_completed} final_match={equal}",
        profile.name, profile.prediction, profile.input_delay, profile.dirty_pages,
        net.sent, net.dropped, net.dropped as f64 * 100. / net.sent as f64,
        mean(&net.delays), p(&net.delays, 95), mean(&net.jitter), mean(&ping),
        completed_at_deadline as f64 / SECONDS as f64, p(&gaps, 99),
        p(&rollback_ms, 95), p(&rollback_ms, 100), p(&batch_ms, 95),
        p(&capture_ms, 95), p(&restore_ms, 95), max_copy / 1024,
        total_copy as f64 / 1048576., end_elapsed.as_secs_f64(),
    );
    assert_eq!(
        min_completed, FRAMES,
        "session failed to recover its pending ticks"
    );
    assert!(equal, "final state diverged from confirmed reference");
}

#[test]
#[ignore = "wall-clock network benchmark; run explicitly with one test thread"]
fn on07_network_benchmark() {
    for players in [2, 3] {
        for profile in [CLEAN, MODERATE, HARSH, TUNED] {
            run(players, profile);
        }
    }
    run(3, STRESS);
    run(
        3,
        Profile {
            name: "stress_delay10",
            input_delay: 10,
            ..STRESS
        },
    );
    run(
        3,
        Profile {
            name: "stress_delay12",
            prediction: RollbackTiming::HEAVY_LOAD.prediction,
            input_delay: RollbackTiming::HEAVY_LOAD.input_delay,
            ..STRESS
        },
    );
}
