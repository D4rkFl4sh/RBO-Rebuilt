//! Experimental bridge between GGRS and the isolated guest snapshot boundary.
//! Each GGRS frame is exactly one 120 Hz simulation update.
use crate::{machine::IsolatedSnapshot, Machine, Result};
use ggrs::{Config, Frame, GgrsRequest, InputStatus, SessionBuilder};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

pub const TICKS_PER_SECOND: usize = crate::machine::SIMULATION_HZ as usize;
pub const PREDICTION_WINDOW: usize = 8;
pub const INPUT_DELAY: usize = 2;

#[cfg(test)]
#[path = "online_network_benchmark.rs"]
mod network_benchmark;
#[path = "online_pacing.rs"]
pub mod pacing;
#[path = "online_connection.rs"]
pub mod connection;
#[path = "online_tavern.rs"]
pub mod tavern;
#[path = "online_media.rs"]
pub mod media;
#[path = "online_resources.rs"]
pub mod resources;
#[path = "online_character.rs"]
pub mod character;

pub struct RollbackConfig;

impl Config for RollbackConfig {
    // Original 14 button bits; tavern routes them to agreed guest slots.
    type Input = u16;
    type State = Arc<IsolatedSnapshot>;
    type Address = SocketAddr;
}

/// Chosen by every participant before session start. Changing these values
/// mid-session would alter the input history and prediction contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackTiming {
    pub prediction: usize,
    pub input_delay: usize,
}

impl RollbackTiming {
    pub const STANDARD: Self = Self {
        prediction: PREDICTION_WINDOW,
        input_delay: INPUT_DELAY,
    };
    pub const HIGH_LATENCY: Self = Self {
        prediction: 14,
        input_delay: 4,
    };
    pub const HEAVY_LOAD: Self = Self {
        prediction: 20,
        input_delay: 12,
    };
}

pub fn session_builder(players: usize) -> Result<SessionBuilder<RollbackConfig>> {
    session_builder_with_timing(players, RollbackTiming::STANDARD)
}

pub fn session_builder_with_timing(
    players: usize,
    timing: RollbackTiming,
) -> Result<SessionBuilder<RollbackConfig>> {
    session_builder_for(players, timing)
}

pub(crate) fn session_builder_for<C: Config<Input = u16, Address = SocketAddr>>(
    players: usize,
    timing: RollbackTiming,
) -> Result<SessionBuilder<C>> {
    if !(1..=3).contains(&players) {
        return Err("Rollback requires one to three player slots".into());
    }
    // GGRS 0.11.1 maintains a 128-entry input ring. Keep the prediction
    // horizon and delayed inputs within it and leave space for the next tick.
    if timing.prediction == 0
        || timing.input_delay > timing.prediction
        || timing.prediction.saturating_add(timing.input_delay) >= 127
    {
        return Err("Invalid online prediction window or input delay".into());
    }
    SessionBuilder::new()
        .with_num_players(players)
        .with_max_prediction_window(timing.prediction)
        .with_input_delay(timing.input_delay)
        .with_fps(TICKS_PER_SECOND)
        .map_err(|error| error.to_string())
}

#[derive(Default, Debug)]
pub struct RollbackWork {
    pub saves: usize,
    pub restores: usize,
    pub updates: usize,
    pub replayed_updates: usize,
    pub predicted_updates: usize,
    pub copied_bytes: usize,
    pub capture_time: Duration,
    pub restore_time: Duration,
    pub hash_time: Duration,
    pub simulation_time: Duration,
}

/// Owns one isolated simulation. A failed request invalidates the bridge:
/// GGRS has already advanced its bookkeeping and requests cannot be retried.
pub struct IsolatedRollback {
    machine: Machine,
    frame: Frame,
    players: usize,
    maximum_bytes: usize,
    diagnostic_checksums: bool,
    failed: bool,
}

impl IsolatedRollback {
    pub fn new(
        mut machine: Machine,
        players: usize,
        maximum_bytes: usize,
        diagnostic_checksums: bool,
    ) -> Result<Self> {
        session_builder(players)?;
        // Establish the full page baseline before the first scheduled tick.
        machine.capture_isolated_snapshot(maximum_bytes)?;
        Ok(Self {
            machine,
            frame: 0,
            players,
            maximum_bytes,
            diagnostic_checksums,
            failed: false,
        })
    }

    pub fn frame(&self) -> Frame {
        self.frame
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Fulfill requests in order, on the simulation thread. Hashing the full
    /// guest state is intentionally opt-in for the isolated sync test.
    pub fn apply(
        &mut self,
        requests: Vec<GgrsRequest<RollbackConfig>>,
        expected_frame: Frame,
        mut tick: impl FnMut(&mut Machine, &[u16]) -> Result<()>,
    ) -> Result<RollbackWork> {
        if self.failed {
            return Err("Rollback session is invalid after a failed request".into());
        }
        self.failed = true;
        let previous_frame = self.frame;
        if expected_frame < previous_frame || expected_frame > previous_frame.saturating_add(1) {
            return Err(
                "A session advance must retain or advance exactly one simulation tick".into(),
            );
        }
        let mut work = RollbackWork::default();
        for request in requests {
            match request {
                GgrsRequest::SaveGameState { cell, frame } => {
                    if frame != self.frame {
                        return Err(format!(
                            "Snapshot frame mismatch: {frame} != {}",
                            self.frame
                        ));
                    }
                    let started = Instant::now();
                    let snapshot = self.machine.capture_isolated_snapshot(self.maximum_bytes)?;
                    work.capture_time += started.elapsed();
                    work.copied_bytes += snapshot.copied_memory().bytes;
                    work.saves += 1;
                    let checksum = if self.diagnostic_checksums {
                        let started = Instant::now();
                        let hash = snapshot.state_hash();
                        work.hash_time += started.elapsed();
                        Some(u128::from_le_bytes(hash[..16].try_into().unwrap()))
                    } else {
                        None
                    };
                    cell.save(frame, Some(Arc::new(snapshot)), checksum);
                }
                GgrsRequest::LoadGameState { cell, frame } => {
                    if frame < 0 || frame > self.frame {
                        return Err("Invalid rollback frame".into());
                    }
                    let snapshot = cell.load().ok_or("Missing rollback snapshot")?;
                    let started = Instant::now();
                    let transfer = self.machine.restore_isolated_snapshot(&snapshot)?;
                    work.restore_time += started.elapsed();
                    work.copied_bytes += transfer.bytes;
                    work.restores += 1;
                    self.frame = frame;
                }
                GgrsRequest::AdvanceFrame { inputs } => {
                    if inputs.len() != self.players
                        || inputs
                            .iter()
                            .any(|(_, status)| *status == InputStatus::Disconnected)
                    {
                        return Err("Invalid or disconnected rollback player slots".into());
                    }
                    work.predicted_updates += usize::from(inputs.iter().any(|(_, status)| *status == InputStatus::Predicted));
                    let mut buttons = [0; 3];
                    for (slot, (input, _)) in inputs.into_iter().enumerate() {
                        buttons[slot] = input;
                    }
                    let started = Instant::now();
                    let previous_updates = self.machine.logic_updates;
                    tick(&mut self.machine, &buttons[..self.players])?;
                    if previous_updates.checked_add(1) != Some(self.machine.logic_updates) {
                        return Err(
                            "Each rollback frame must execute exactly one logic update".into()
                        );
                    }
                    work.simulation_time += started.elapsed();
                    work.updates += 1;
                    if self.frame < previous_frame {
                        work.replayed_updates += 1;
                    }
                    self.frame = self.frame.checked_add(1).ok_or("Rollback frame overflow")?;
                }
            }
        }
        if self.frame != expected_frame {
            return Err(format!(
                "Rollback ended at {}, expected {expected_frame}",
                self.frame
            ));
        }
        self.failed = false;
        Ok(work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Memory, Permission};
    use ggrs::{Message, NonBlockingSocket, SessionState};
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeMap,
        rc::Rc,
    };

    const STATE: u32 = 0x2000;
    const LIMIT: usize = 128 * 1024 * 1024;

    fn fixture(players: usize, checksums: bool) -> IsolatedRollback {
        let mut memory = Memory::default();
        memory
            .map(STATE, 4096, Permission::ReadWrite, "rollback fixture", &[])
            .unwrap();
        let machine = Machine::from_image(memory, vec![], b"", false).unwrap();
        IsolatedRollback::new(machine, players, LIMIT, checksums).unwrap()
    }

    fn tick(machine: &mut Machine, inputs: &[u16]) -> Result<()> {
        let mut value = machine.memory.read32(STATE)?;
        for &input in inputs {
            value = value.wrapping_mul(31).wrapping_add(u32::from(input));
        }
        machine.memory.write32(STATE, value)?;
        machine.record_logic_update();
        Ok(())
    }

    fn input(frame: usize, slot: usize) -> u16 {
        if frame < 112 {
            (frame * (slot + 1) + slot + 1) as u16
        } else {
            0
        }
    }

    #[test]
    fn ggrs_checksums_survive_reexecution() {
        for players in [2, 3] {
            let mut bridge = fixture(players, true);
            let mut session = session_builder(players)
                .unwrap()
                .with_check_distance(2)
                .start_synctest_session()
                .unwrap();
            let mut replayed = 0;
            for frame in 0..6 {
                for slot in 0..players {
                    session.add_local_input(slot, input(frame, slot)).unwrap();
                }
                let requests = session.advance_frame().unwrap();
                let work = bridge
                    .apply(requests, session.current_frame(), tick)
                    .unwrap();
                replayed += work.replayed_updates;
            }
            assert_eq!(bridge.frame(), 6);
            assert!(replayed > 0);
        }
    }

    type PacketQueues = Rc<RefCell<BTreeMap<SocketAddr, Vec<(SocketAddr, Message)>>>>;

    struct MemorySocket {
        address: SocketAddr,
        queues: PacketQueues,
        hold: Rc<Cell<bool>>,
    }

    impl NonBlockingSocket<SocketAddr> for MemorySocket {
        fn send_to(&mut self, msg: &Message, addr: &SocketAddr) {
            self.queues
                .borrow_mut()
                .entry(*addr)
                .or_default()
                .push((self.address, msg.clone()));
        }

        fn receive_all_messages(&mut self) -> Vec<(SocketAddr, Message)> {
            if self.hold.get() {
                return Vec::new();
            }
            self.queues
                .borrow_mut()
                .remove(&self.address)
                .unwrap_or_default()
        }
    }

    #[test]
    fn ggrs_three_peers_correct_delayed_inputs_over_120_ticks() {
        let addresses: Vec<SocketAddr> = (1..=3)
            .map(|port| format!("127.0.0.1:{}", 42000 + port).parse().unwrap())
            .collect();
        let queues = PacketQueues::default();
        let hold = Rc::new(Cell::new(false));
        let mut peers = Vec::new();
        for &address in &addresses {
            let roster = tavern::TavernRoster::new(addresses.clone(), address).unwrap();
            let builder = roster.builder().unwrap();
            let socket = MemorySocket {
                address,
                queues: queues.clone(),
                hold: hold.clone(),
            };
            peers.push((
                builder.start_p2p_session(socket).unwrap(),
                fixture(3, false),
            ));
        }
        for _ in 0..100 {
            for (session, _) in &mut peers {
                session.poll_remote_clients();
            }
            if peers
                .iter()
                .all(|(session, _)| session.current_state() == SessionState::Running)
            {
                break;
            }
        }
        assert!(peers
            .iter()
            .all(|(session, _)| session.current_state() == SessionState::Running));

        let mut replayed = 0;
        let mut timings = Vec::new();
        for frame in 0..120 {
            // Withhold incoming messages for four ticks, then deliver them.
            hold.set((5..9).contains(&frame));
            for (local, (session, bridge)) in peers.iter_mut().enumerate() {
                let start = Instant::now();
                session.add_local_input(local, input(frame, local)).unwrap();
                let requests = session.advance_frame().unwrap();
                let work = bridge
                    .apply(requests, session.current_frame(), tick)
                    .unwrap();
                replayed += work.replayed_updates;
                timings.push(start.elapsed().as_secs_f64() * 1000.);
                assert_eq!(bridge.frame(), (frame + 1) as Frame);
            }
        }
        assert!(replayed > 0);
        let mut reference = fixture(3, false);
        for frame in 0..120 {
            let buttons = std::array::from_fn::<_, 3, _>(|slot| {
                if frame < INPUT_DELAY {
                    0
                } else {
                    input(frame - INPUT_DELAY, slot)
                }
            });
            tick(&mut reference.machine, &buttons).unwrap();
        }
        let expected = reference
            .machine
            .capture_isolated_snapshot(LIMIT)
            .unwrap()
            .state_hash();
        for (_, bridge) in &mut peers {
            assert_eq!(
                bridge
                    .machine
                    .capture_isolated_snapshot(LIMIT)
                    .unwrap()
                    .state_hash(),
                expected
            );
        }
        timings.sort_by(f64::total_cmp);
        eprintln!(
            "ON05 three peers: updates=360 replayed={replayed} p95_ms={:.3} max_ms={:.3}",
            timings[(timings.len() * 95).div_ceil(100) - 1],
            timings.last().unwrap()
        );
    }

    #[test]
    fn ggrs_failed_request_invalidates_bridge() {
        assert!(session_builder(1).is_ok());
        assert!(session_builder(4).is_err());
        assert!(session_builder_with_timing(
            2,
            RollbackTiming {
                prediction: 0,
                input_delay: 0
            }
        )
        .is_err());
        assert!(session_builder_with_timing(
            2,
            RollbackTiming {
                prediction: 8,
                input_delay: 9
            }
        )
        .is_err());
        assert!(session_builder_with_timing(
            2,
            RollbackTiming {
                prediction: 100,
                input_delay: 40
            }
        )
        .is_err());
        assert!(session_builder_with_timing(3, RollbackTiming::HIGH_LATENCY).is_ok());
        assert!(session_builder_with_timing(3, RollbackTiming::HEAVY_LOAD).is_ok());
        let mut bridge = fixture(2, false);
        assert!(bridge.apply(vec![], 1, tick).is_err());
        assert!(bridge.apply(vec![], 0, tick).is_err());
        let mut bridge = fixture(2, false);
        let requests = vec![GgrsRequest::AdvanceFrame {
            inputs: vec![(0, InputStatus::Confirmed); 2],
        }];
        assert!(bridge.apply(requests, 1, |_, _| Ok(())).is_err());
    }
}
