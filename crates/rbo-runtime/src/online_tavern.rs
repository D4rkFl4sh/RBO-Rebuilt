//! ON06: base-game tavern and selection boundary for the isolated online core.
//! Addresses are verified against the base executable in ONLINE_CORE_AUDIT.md.
//! The live dispatcher, character record exchange and host save services are
//! not connected until their deterministic boundaries have been verified.
use super::{session_builder_for, RollbackConfig, RollbackTiming};
use crate::{Memory, Result};
use ggrs::{Config, PlayerType, SessionBuilder};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;

const SLOT_COUNT: usize = 3;
const BUTTON_1: u16 = 0x10;
const VALID_BUTTONS: u16 = 0x3fff;
const INPUT_COUNT: u32 = 0x00d7c000;
const HISTORY_TABLE: u32 = 0x00d7bff4;
const HELD_TABLE: u32 = 0x00d7bffc;
const JOIN_SUBSTATE: u32 = 0x00497d20;
const JOIN_COUNT: u32 = 0x00497d48;
const JOIN_FLAGS: u32 = 0x00497d4c;
const SELECTION_BASE: u32 = 0x00494200;
const SELECTION_STRIDE: u32 = 0x1018;
const CHARACTER_RECORDS: u32 = 0x02657c88;
const CHARACTER_STRIDE: u32 = 0x598;
const SELECTED_INDEX: u32 = 0x0265734c;
const UNSELECTED: u32 = u32::MAX;

/// The host supplies one ordered, agreed roster before starting GGRS.
/// Host is slot zero. Each peer owns one original physical player slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TavernRoster {
    peers: Vec<SocketAddr>,
    local_slot: usize,
}

impl TavernRoster {
    pub fn new(peers: Vec<SocketAddr>, local: SocketAddr) -> Result<Self> {
        if !(1..=SLOT_COUNT).contains(&peers.len()) {
            return Err("Tavern requires one to three participants".into());
        }
        for (slot, peer) in peers.iter().enumerate() {
            if peer.port() == 0
                || peer.ip().is_unspecified()
                || peer.ip().is_multicast()
                || peers[..slot].contains(peer)
            {
                return Err("Invalid or duplicate tavern peer".into());
            }
        }
        let local_slot = peers
            .iter()
            .position(|peer| *peer == local)
            .ok_or("Local participant is missing from the host roster")?;
        Ok(Self { peers, local_slot })
    }

    pub fn local_slot(&self) -> usize {
        self.local_slot
    }

    pub fn player_count(&self) -> usize {
        self.peers.len()
    }

    pub fn builder(&self) -> Result<SessionBuilder<RollbackConfig>> {
        self.builder_with_timing(RollbackTiming::STANDARD)
    }

    pub fn builder_with_timing(
        &self,
        timing: RollbackTiming,
    ) -> Result<SessionBuilder<RollbackConfig>> {
        self.builder_for(timing)
    }

    pub fn cooperative_builder(&self, timing: RollbackTiming) -> Result<SessionBuilder<crate::threads::rollback::CooperativeConfig>> {
        self.builder_for(timing)
    }

    fn builder_for<C: Config<Input = u16, Address = SocketAddr>>(
        &self, timing: RollbackTiming,
    ) -> Result<SessionBuilder<C>> {
        let mut builder = session_builder_for(self.player_count(), timing)?;
        for (slot, &address) in self.peers.iter().enumerate() {
            let player = if slot == self.local_slot {
                PlayerType::Local
            } else {
                PlayerType::Remote(address)
            };
            builder = builder
                .add_player(player, slot)
                .map_err(|error| error.to_string())?;
        }
        Ok(builder)
    }

    /// Exactly one configured local controller provides input on this peer.
    /// Its physical controller number is independent of the agreed guest slot.
    pub fn local_input(&self, physical: [u16; SLOT_COUNT], device: usize) -> Result<(usize, u16)> {
        let bits = *physical
            .get(device)
            .ok_or("Invalid local controller slot")?;
        validate_buttons(bits)?;
        Ok((self.local_slot, bits))
    }

    /// Replace the finalized held/next masks after the physical poll
    /// (004371ED), before original 00437750 computes button edges. Do not
    /// overwrite previous history, which must survive snapshot/reexecution.
    pub fn write_guest_poll(&self, memory: &mut Memory, inputs: &[u16]) -> Result<()> {
        if inputs.len() != self.player_count() {
            return Err("Input count does not match the agreed roster".into());
        }
        let mut masks = [0; SLOT_COUNT];
        for (index, &input) in inputs.iter().enumerate() {
            validate_buttons(input)?;
            masks[index] = input;
        }
        write_poll(memory, masks)
    }

    /// Only the original join-screen substate 4 (00408289) is eligible.
    /// Pulse Button 1 for each missing accepted slot and release all buttons
    /// once the original join flags are set. The game keeps its countdown,
    /// presentation, join count and held-button release guard.
    pub fn write_join_poll(&self, memory: &mut Memory) -> Result<()> {
        if memory.read32(JOIN_SUBSTATE)? != 4 {
            return Err("Join input requested outside the original join poll".into());
        }
        let mut joined = 0;
        let mut masks = [0; SLOT_COUNT];
        for (slot, mask) in masks.iter_mut().enumerate() {
            let flag = memory.read32(JOIN_FLAGS + slot as u32 * 4)?;
            if flag > 1 || (slot >= self.player_count() && flag != 0) {
                return Err("Guest join flags differ from the agreed roster".into());
            }
            joined += flag;
            if slot < self.player_count() && flag == 0 {
                *mask = BUTTON_1;
            }
        }
        if memory.read32(JOIN_COUNT)? != joined {
            return Err("Guest join count differs from its flags".into());
        }
        write_poll(memory, masks)
    }

    /// Connected participants may remain idle while the original tavern
    /// starts a stage with the characters that were actually confirmed.
    pub fn validate_stage_transition(&self, memory: &Memory) -> Result<()> {
        let mut active = 0;
        let mut selected_slots = [None; SLOT_COUNT];
        for slot in 0..SLOT_COUNT {
            let selected = memory.read32(SELECTED_INDEX + slot as u32 * 4)?;
            if selected == UNSELECTED { continue; }
            let identifier = memory.read32(CHARACTER_RECORDS + slot as u32 * CHARACTER_STRIDE)?;
            if slot >= self.player_count() || selected >= 15 || identifier == UNSELECTED {
                return Err("Invalid confirmed character at the tavern transition".into());
            }
            selected_slots[slot] = Some(selected + 1);
            active += 1;
        }
        if active == 0 { return Err("Original tavern entered stage selection without a character".into()); }
        rbo_diagnostics::line(format_args!("RBO_ONLINE tavern_transition connected={} active={active} local_owner={} selected_local_slots={selected_slots:?}", self.player_count(), self.local_slot() + 1));
        Ok(())
    }

    /// Each offer is attributed to its already-agreed transport participant.
    /// This builds an immutable plan before the confirmation phase.
    pub fn selection_plan(
        &self,
        offers: &[(SocketAddr, CharacterChoice)],
    ) -> Result<SelectionPlan> {
        if offers.len() != self.player_count() {
            return Err("Every participant must select a character".into());
        }
        let mut choices = [None; SLOT_COUNT];
        for &(owner, choice) in offers {
            let slot = self
                .peers
                .iter()
                .position(|peer| *peer == owner)
                .ok_or("Character offer is not from a roster participant")?;
            if choices[slot].is_some()
                || !(1..=15).contains(&choice.local_save_slot)
                || choice.record_digest == [0; 32]
            {
                return Err("Invalid or repeated character choice".into());
            }
            choices[slot] = Some(choice);
        }
        Ok(SelectionPlan {
            roster: self.clone(),
            choices,
        })
    }
}

fn validate_buttons(bits: u16) -> Result<()> {
    if bits & !VALID_BUTTONS != 0 {
        return Err("Input contains bits outside the original 14 buttons".into());
    }
    Ok(())
}

pub(crate) fn write_poll(memory: &mut Memory, masks: [u16; SLOT_COUNT]) -> Result<()> {
    if memory.read32(INPUT_COUNT)? != SLOT_COUNT as u32 {
        return Err("Expected three initialized guest input records".into());
    }
    let table = memory.read32(HISTORY_TABLE)?;
    let held = memory.read32(HELD_TABLE)?;
    let mut records = [0; SLOT_COUNT];
    // Check all read/write spans and reject aliased guest pointers before
    // mutating anything. Full history records are eight bytes each.
    let mut spans = [
        (HISTORY_TABLE, 16),
        (table, 12),
        (held, 12),
        (0, 8),
        (0, 8),
        (0, 8),
    ];
    for (slot, record) in records.iter_mut().enumerate() {
        *record = memory.read32(
            table
                .checked_add(slot as u32 * 4)
                .ok_or("Input table overflow")?,
        )?;
        spans[3 + slot].0 = *record;
    }
    for (index, &(address, size)) in spans.iter().enumerate() {
        if address == 0
            || address % 4 != 0
            || (u64::from(address) < 0xd7c008 && u64::from(address) + size as u64 > 0xd7c004)
            || spans[..index].iter().any(|&(other, length)| {
                u64::from(address) < u64::from(other) + length as u64
                    && u64::from(other) < u64::from(address) + size as u64
            })
        {
            return Err("Aliased or invalid guest input records".into());
        }
        memory.read(address, size)?;
    }
    memory.validate_write(held, 12)?;
    for &record in &records {
        memory.validate_write(record.checked_add(4).ok_or("Input record overflow")?, 4)?;
    }
    for (slot, mask) in masks.into_iter().enumerate() {
        memory.write32(held + slot as u32 * 4, u32::from(mask))?;
        memory.write32(records[slot] + 4, u32::from(mask))?;
    }
    Ok(())
}

/// Selection metadata only. The digest identifies a locally validated record;
/// its actual field schema and remote validation are separate live work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterChoice {
    /// Original tavern exposes indices 0..14, stored in files 01..15.
    pub local_save_slot: u8,
    pub record_digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionPlan {
    roster: TavernRoster,
    choices: [Option<CharacterChoice>; SLOT_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterSource {
    Local {
        save_slot: u8,
        record_digest: [u8; 32],
    },
    Remote {
        owner_slot: usize,
        record_digest: [u8; 32],
    },
}

impl CharacterChoice {
    /// Only use after the original character loader has validated the local
    /// save. The offer contains a digest and slot identity, no raw save data.
    pub fn from_loaded(memory: &Memory, slot: usize, local_save_slot: u8) -> Result<Self> {
        if slot >= SLOT_COUNT || !(1..=15).contains(&local_save_slot) {
            return Err("Invalid original character slot".into());
        }
        let address = CHARACTER_RECORDS + slot as u32 * CHARACTER_STRIDE;
        if memory.read32(address)? == UNSELECTED {
            return Err("No character loaded in this slot".into());
        }
        let record_digest = Sha256::digest(memory.read(address, CHARACTER_STRIDE as usize)?).into();
        Ok(Self {
            local_save_slot,
            record_digest,
        })
    }
}

impl SelectionPlan {
    /// Virtual guest indices are the participant slots (0, 1, 2).
    /// Two peers selecting their own chr_data01.sav therefore remain distinct.
    pub fn source(&self, virtual_index: u8) -> Result<CharacterSource> {
        let slot = usize::from(virtual_index);
        let choice = self
            .choices
            .get(slot)
            .copied()
            .flatten()
            .ok_or("Unknown session character")?;
        if slot == self.roster.local_slot {
            Ok(CharacterSource::Local {
                save_slot: choice.local_save_slot,
                record_digest: choice.record_digest,
            })
        } else {
            Ok(CharacterSource::Remote {
                owner_slot: slot,
                record_digest: choice.record_digest,
            })
        }
    }

    /// Preserve the compatibility helper for the explicit-offer fixtures.
    pub fn validate_stage_transition(&self, memory: &Memory) -> Result<()> {
        self.roster.validate_stage_transition(memory)
    }

    pub(crate) fn roster(&self) -> &TavernRoster { &self.roster }

    /// Guest selection navigation uses the existing local indices. At the
    /// original confirmation seam 00407335, after the owner record is loaded,
    /// temporarily present its unique session index to 00405AA0 / 0044E720.
    /// The caller executes the original confirmation and uses finish below.
    /// The record must have passed the original loader or a future equivalent
    /// validation boundary. Check its digest against the agreed choice.
    pub fn begin_confirmation(
        &self,
        memory: &mut Memory,
        slot: usize,
    ) -> Result<PendingConfirmation> {
        self.begin_confirmation_with_namespace(memory, slot, false)
    }

    /// When opening the session character namespace, the source menu browses
    /// virtual slots 0..2. The original confirmation uses that same index.
    pub fn begin_session_confirmation(&self, memory: &mut Memory, slot: usize) -> Result<PendingConfirmation> {
        self.begin_confirmation_with_namespace(memory, slot, true)
    }

    fn begin_confirmation_with_namespace(&self, memory: &mut Memory, slot: usize, session_files: bool) -> Result<PendingConfirmation> {
        let choice = self
            .choices
            .get(slot)
            .copied()
            .flatten()
            .ok_or("Unoccupied character slot")?;
        let base = SELECTION_BASE + slot as u32 * SELECTION_STRIDE;
        let cursor = if session_files { slot as u32 } else { u32::from(choice.local_save_slot - 1) };
        if CharacterChoice::from_loaded(memory, slot, choice.local_save_slot)? != choice {
            return Err("Loaded character differs from the agreed record".into());
        }
        if memory.read32(base + 4)? != slot as u32
            || memory.read32(base + 0x44)? != 1
            || memory.read32(base + 0x4c)? != cursor
            || memory.read32(SELECTED_INDEX + slot as u32 * 4)? != UNSELECTED
        {
            return Err("Guest selection is not at the agreed confirmation boundary".into());
        }
        for other in 0..SLOT_COUNT {
            let selected = memory.read32(SELECTED_INDEX + other as u32 * 4)?;
            if selected != UNSELECTED
                && (other >= self.roster.player_count() || selected != other as u32)
            {
                return Err("Guest selected indices are inconsistent with the session".into());
            }
        }
        memory.write32(base + 0x4c, slot as u32)?;
        Ok(PendingConfirmation { slot, cursor })
    }
}

/// Completion is explicitly checked against the original selected-index table.
/// Restore the local browsing index immediately after the original index store
/// (00407367) or rejection (00407343). Its selected-index table retains the
/// unique session index. A malformed completion must invalidate the online session.
#[must_use]
pub struct PendingConfirmation {
    slot: usize,
    cursor: u32,
}

impl PendingConfirmation {
    pub fn finish(self, memory: &mut Memory) -> Result<bool> {
        let selected = memory.read32(SELECTED_INDEX + self.slot as u32 * 4)?;
        let address = SELECTION_BASE + self.slot as u32 * SELECTION_STRIDE + 0x4c;
        if memory.read32(address)? != self.slot as u32 {
            return Err("Guest changed the session selection index".into());
        }
        if selected != self.slot as u32 && selected != UNSELECTED {
            return Err("Guest confirmed an unexpected character index".into());
        }
        memory.write32(address, self.cursor)?;
        Ok(selected != UNSELECTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::IsolatedRollback;
    use crate::{Machine, Permission};

    const TABLE: u32 = 0x2000;
    const HELD: u32 = 0x2010;
    const HISTORY: u32 = 0x2020;

    fn peers() -> Vec<SocketAddr> {
        (0..3)
            .map(|slot| format!("127.0.0.1:{}", 43000 + slot).parse().unwrap())
            .collect()
    }

    fn fixture() -> Memory {
        let mut memory = Memory::default();
        for (address, size) in [
            (TABLE, 0x100),
            (HISTORY_TABLE, 16),
            (JOIN_SUBSTATE, 0x40),
            (SELECTION_BASE, SELECTION_STRIDE * 3),
            (SELECTED_INDEX, 12),
            (CHARACTER_RECORDS, CHARACTER_STRIDE * 3),
        ] {
            memory
                .map(
                    address,
                    size,
                    Permission::ReadWrite,
                    "online tavern fixture",
                    &[],
                )
                .unwrap();
        }
        memory.write32(HISTORY_TABLE, TABLE).unwrap();
        memory.write32(HELD_TABLE, HELD).unwrap();
        memory.write32(INPUT_COUNT, 3).unwrap();
        memory.write32(JOIN_SUBSTATE, 4).unwrap();
        for slot in 0..3 {
            memory
                .write32(TABLE + slot * 4, HISTORY + slot * 8)
                .unwrap();
            let base = SELECTION_BASE + slot * SELECTION_STRIDE;
            memory.write32(base + 4, slot).unwrap();
            memory.write32(base + 0x44, 1).unwrap();
            memory.write32(base + 0x4c, 6).unwrap();
            memory
                .write32(SELECTED_INDEX + slot * 4, UNSELECTED)
                .unwrap();
            memory
                .write32(CHARACTER_RECORDS + slot * CHARACTER_STRIDE, slot + 1)
                .unwrap();
        }
        memory
    }

    fn held(memory: &Memory) -> [u32; 3] {
        std::array::from_fn(|slot| memory.read32(HELD + slot as u32 * 4).unwrap())
    }

    #[test]
    fn ggrs_roster_routes_one_controller_to_each_agreed_slot() {
        let addresses = peers();
        for count in [1, 2, 3] {
            for local in 0..count {
                let roster =
                    TavernRoster::new(addresses[..count].to_vec(), addresses[local]).unwrap();
                assert_eq!(roster.local_input([1, 2, 4], 2).unwrap(), (local, 4));
                let mut memory = fixture();
                memory.write32(HISTORY, 0x20).unwrap();
                memory.write32(HISTORY + 16, 0x80).unwrap();
                roster
                    .write_guest_poll(&mut memory, &[1, 2, 4][..count])
                    .unwrap();
                assert_eq!(held(&memory), [1, if count >= 2 { 2 } else { 0 }, if count == 3 { 4 } else { 0 }]);
                assert_eq!(memory.read32(HISTORY).unwrap(), 0x20);
                assert_eq!(memory.read32(HISTORY + 16).unwrap(), 0x80);
                assert_eq!(
                    memory.read32(HISTORY + 20).unwrap(),
                    if count == 3 { 4 } else { 0 }
                );
                assert!(roster.local_input([0, 0, 0x8000], 2).is_err());
            }
        }
        assert!(TavernRoster::new(vec![addresses[0], addresses[0]], addresses[0]).is_err());
        assert!(TavernRoster::new(addresses[..2].to_vec(), addresses[2]).is_err());
    }

    #[test]
    fn join_pulses_and_release_follow_original_flags() {
        let addresses = peers();
        for count in [1, 2, 3] {
            let roster = TavernRoster::new(addresses[..count].to_vec(), addresses[0]).unwrap();
            let mut memory = fixture();
            roster.write_join_poll(&mut memory).unwrap();
            assert_eq!(held(&memory), [16, if count >= 2 { 16 } else { 0 }, if count == 3 { 16 } else { 0 }]);
            // Simulate observations after the original join handler, without
            // synthesizing those state changes in the adapter itself.
            memory.write32(JOIN_FLAGS, 1).unwrap();
            memory.write32(JOIN_COUNT, 1).unwrap();
            roster.write_join_poll(&mut memory).unwrap();
            assert_eq!(held(&memory)[0], 0);
            for slot in 0..count {
                memory.write32(JOIN_FLAGS + slot as u32 * 4, 1).unwrap();
            }
            memory.write32(JOIN_COUNT, count as u32).unwrap();
            roster.write_join_poll(&mut memory).unwrap();
            assert_eq!(held(&memory), [0; 3]);
            memory.write32(JOIN_SUBSTATE, 5).unwrap();
            assert!(roster.write_join_poll(&mut memory).is_err());
        }
    }

    #[test]
    fn malformed_poll_does_not_partially_write() {
        let addresses = peers();
        let roster = TavernRoster::new(addresses[..2].to_vec(), addresses[0]).unwrap();
        let mut memory = fixture();
        roster.write_guest_poll(&mut memory, &[1, 2]).unwrap();
        assert!(roster.write_guest_poll(&mut memory, &[4, 0x8000]).is_err());
        memory.write32(TABLE + 8, INPUT_COUNT).unwrap();
        assert!(roster.write_guest_poll(&mut memory, &[4, 8]).is_err());
        assert_eq!(held(&memory), [1, 2, 0]);
        assert_eq!(memory.read32(HISTORY + 4).unwrap(), 1);
    }

    #[test]
    fn same_local_save_slot_maps_to_unique_session_indices() {
        let addresses = peers();
        for count in [2, 3] {
            let mut memory = fixture();
            let offers: Vec<_> = (0..count)
                .rev()
                .map(|slot| {
                    (
                        addresses[slot],
                        CharacterChoice::from_loaded(&memory, slot, 7).unwrap(),
                    )
                })
                .collect();
            for local in 0..count {
                let roster =
                    TavernRoster::new(addresses[..count].to_vec(), addresses[local]).unwrap();
                let plan = roster.selection_plan(&offers).unwrap();
                for slot in 0..count {
                    let source = plan.source(slot as u8).unwrap();
                    assert_eq!(
                        matches!(source, CharacterSource::Local { save_slot: 7, .. }),
                        slot == local
                    );
                }
            }
            let roster = TavernRoster::new(addresses[..count].to_vec(), addresses[0]).unwrap();
            assert!(roster.selection_plan(&offers[..count - 1]).is_err());
            let plan = roster.selection_plan(&offers).unwrap();
            assert!(plan.validate_stage_transition(&memory).is_err());
            let mut wrong = offers.clone();
            wrong[0].0 = wrong[1].0;
            assert!(roster.selection_plan(&wrong).is_err());
            // The first attempt is rejected by the original handler.
            assert!(!plan
                .begin_confirmation(&mut memory, 0)
                .unwrap()
                .finish(&mut memory)
                .unwrap());
            assert_eq!(memory.read32(SELECTION_BASE + 0x4c).unwrap(), 6);
            for slot in 0..count {
                let address = SELECTION_BASE + slot as u32 * SELECTION_STRIDE + 0x4c;
                let pending = plan.begin_confirmation(&mut memory, slot).unwrap();
                assert_eq!(memory.read32(address).unwrap(), slot as u32);
                // Stand-in for the original 0044E720 storage call, independently
                // checked by the read-only executable probe.
                memory
                    .write32(SELECTED_INDEX + slot as u32 * 4, slot as u32)
                    .unwrap();
                assert!(pending.finish(&mut memory).unwrap());
                assert_eq!(memory.read32(address).unwrap(), 6);
            }
            assert!(plan.source(count as u8).is_err());
            for slot in count..SLOT_COUNT {
                memory
                    .write32(
                        CHARACTER_RECORDS + slot as u32 * CHARACTER_STRIDE,
                        UNSELECTED,
                    )
                    .unwrap();
            }
            plan.validate_stage_transition(&memory).unwrap();
            // A connected guest is allowed to browse or remain idle.
            for slot in 1..count { memory.write32(SELECTED_INDEX + slot as u32 * 4, UNSELECTED).unwrap(); }
            memory.write32(SELECTED_INDEX, 9).unwrap();
            plan.validate_stage_transition(&memory).unwrap();
            memory.write32(SELECTED_INDEX, UNSELECTED).unwrap();
            assert!(plan.validate_stage_transition(&memory).is_err());
            memory.write32(CHARACTER_RECORDS + 4, 9).unwrap();
            assert!(plan.begin_confirmation(&mut memory, 0).is_err());
        }
    }

    #[test]
    fn rollback_delivers_guest_inputs_in_slot_order() {
        let addresses = peers();
        for count in [2, 3] {
            let roster =
                TavernRoster::new(addresses[..count].to_vec(), addresses[count - 1]).unwrap();
            let machine = Machine::from_image(fixture(), vec![], b"", false).unwrap();
            let mut rollback =
                IsolatedRollback::new(machine, count, 128 * 1024 * 1024, false).unwrap();
            let mut session = roster
                .builder()
                .unwrap()
                .with_check_distance(2)
                .start_synctest_session()
                .unwrap();
            for _ in 0..120 {
                for slot in 0..count {
                    session.add_local_input(slot, 1 << slot).unwrap();
                }
                rollback
                    .apply(
                        session.advance_frame().unwrap(),
                        session.current_frame(),
                        |machine, buttons| {
                            roster.write_guest_poll(&mut machine.memory, buttons)?;
                            machine.record_logic_update();
                            Ok(())
                        },
                    )
                    .unwrap();
            }
            assert_eq!(rollback.frame(), 120);
            assert_eq!(
                held(&rollback.machine().memory),
                [1, 2, if count == 3 { 4 } else { 0 }]
            );
        }
    }
}
