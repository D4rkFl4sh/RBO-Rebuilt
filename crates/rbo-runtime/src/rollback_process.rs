//! Cooperative source execution for the online rollback boundary.
//! Owns all guest contexts and emulated kernel objects; no OS thread or
//! native wait is copied or resumed. Unsupported host effects fail closed.
use super::{Context, Process};
use crate::online::{
    media::{MediaContext, MediaJournal, MediaObject},
    RollbackWork,
};
use crate::{
    machine::{IsolatedSnapshot, PendingService, Suspension},
    memory::SnapshotTransfer,
    services::Reply,
    Flow, Host, Machine, Request, Result,
};
use ggrs::{Config, GgrsRequest, InputStatus};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
};
use std::{net::SocketAddr, sync::Arc, time::Instant};

const HZ: u64 = crate::online::TICKS_PER_SECOND as u64;
const COUNTER_FREQUENCY: u64 = 12_000_000;
const EVENT_BASE: u32 = 0x18000000;
const THREAD_BASE: u32 = 0x19000000;
const STILL_ACTIVE: u32 = 259;
const SLICE_ACTIONS: u64 = 32;
const WORKER_SLOTS: usize = 16;
const WAIT_TIMEOUT: u32 = 258;
const WAIT_FAILED: u32 = u32::MAX;
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
struct Event {
    manual: bool,
    signaled: bool,
}

/// Guest clock origin at a reviewed shared handoff boundary. The source
/// timers keep their original frequency and advance by exactly 120 ticks/s.
#[derive(Clone, Copy)]
pub struct ClockOrigin {
    pub milliseconds: u32,
    pub media_milliseconds: u32,
    pub counter: u64,
    pub frequency: u64,
    /// Win32 SYSTEMTIME fields in source order: year, month, weekday, day,
    /// hour, minute, second, millisecond. Both origins come from the host.
    pub local_calendar: [u16; 8],
    pub utc_calendar: [u16; 8],
    /// Original CRT daylight cache result (-1, 0, or 1).
    pub timezone_status: i32,
}
impl Default for ClockOrigin {
    fn default() -> Self {
        Self {
            milliseconds: 0,
            media_milliseconds: 0,
            counter: 0,
            frequency: COUNTER_FREQUENCY,
            local_calendar: [2000, 1, 6, 1, 0, 0, 0, 0],
            utc_calendar: [2000, 1, 6, 1, 0, 0, 0, 0],
            timezone_status: 0,
        }
    }
}

impl ClockOrigin {
    pub(crate) fn validate_calendar(&self) -> Result<()> {
        advance_calendar(self.local_calendar, 0)?;
        advance_calendar(self.utc_calendar, 0)?;
        if !matches!(self.timezone_status, -1..=1) { return Err("Invalid agreed timezone status".into()); }
        Ok(())
    }
}

fn days_in_month(year: u16, month: u16) -> u16 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}

/// Advance the agreed calendar by virtual simulation time. No host clock
/// query occurs while executing or replaying a tick.
fn advance_calendar(origin: [u16; 8], elapsed_ms: u64) -> Result<[u16; 8]> {
    let [mut year, mut month, weekday, mut day, hour, minute, second, millisecond] = origin;
    if !(1601..=9999).contains(&year) || day == 0 || day > days_in_month(year, month)
        || weekday > 6 || hour > 23 || minute > 59 || second > 59 || millisecond > 999
    {
        return Err("Invalid agreed SYSTEMTIME calendar origin".into());
    }
    let time = (((u64::from(hour) * 60 + u64::from(minute)) * 60 + u64::from(second)) * 1000)
        .checked_add(u64::from(millisecond)).and_then(|value| value.checked_add(elapsed_ms))
        .ok_or("Virtual calendar overflow")?;
    const DAY_MS: u64 = 86_400_000;
    let mut days = time / DAY_MS;
    let weekday = ((u64::from(weekday) + days % 7) % 7) as u16;
    while days > u64::from(days_in_month(year, month) - day) {
        days -= u64::from(days_in_month(year, month) - day) + 1;
        day = 1;
        if month == 12 {
            if year == 9999 { return Err("Virtual calendar year overflow".into()); }
            year += 1;
            month = 1;
        } else {
            month += 1;
        }
    }
    day += days as u16;
    let time = time % DAY_MS;
    Ok([year, month, weekday, day, (time / 3_600_000) as u16,
        (time / 60_000 % 60) as u16, (time / 1000 % 60) as u16,
        (time % 1000) as u16])
}

/// Convert the agreed UTC calendar to the original CRT's signed 32-bit time_t.
fn unix_seconds(calendar: [u16; 8]) -> Result<u32> {
    let [year, month, _, day, hour, minute, second, _] = advance_calendar(calendar, 0)?;
    let days_before_year = |year: u16| {
        let y = i64::from(year) - 1;
        365 * y + y / 4 - y / 100 + y / 400
    };
    let days = days_before_year(year) - days_before_year(1970)
        + (1..month).map(|m| i64::from(days_in_month(year, m))).sum::<i64>() + i64::from(day) - 1;
    let seconds = days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
    Ok(i32::try_from(seconds).unwrap_or(-1) as u32)
}

/// A native worker that has stopped executing at a translated block or API
/// boundary. Its original stack and TEB remain mapped in the shared machine.
#[derive(Clone)]
pub struct ParkedContext {
    pub context: Context,
    pub pending: Option<PendingService>,
    pub remaining_wait_ms: Option<u32>,
}

#[derive(Clone, Default)]
pub struct ThreadHandoff {
    pub next_thread: u32,
    pub active: Vec<(u32, ParkedContext)>,
    pub completed: Vec<(u32, u32)>,
}

#[derive(Clone, Default)]
pub struct EventHandoff {
    pub next_event: u32,
    pub events: Vec<(u32, bool, bool)>,
}

#[derive(Clone, Default)]
struct Kernel {
    frame: u64,
    // Local deterministic title transition precedes the rollback epoch.
    // The absolute virtual clock and worker deadlines remain continuous.
    source_epoch: u64,
    clock: ClockOrigin,
    next_event: u32,
    next_thread: u32,
    events: BTreeMap<u32, Event>,
    // None means running. Closing the handle never terminates its worker.
    threads: BTreeMap<u32, Option<u32>>,
}

#[derive(Clone)]
struct Pending {
    service: PendingService,
    deadline: Option<u64>,
}

#[derive(Clone)]
struct Worker {
    handle: u32,
    context: Context,
    pending: Option<Pending>,
}

enum Resolution {
    Ready(Reply),
    Blocked,
    Exit(u32),
}

impl Kernel {
    fn milliseconds(&self) -> u32 {
        self.clock
            .milliseconds
            .wrapping_add(((u128::from(self.frame) * 1000) / u128::from(HZ)) as u32)
    }

    fn deadline(&self, milliseconds: u32) -> Option<u64> {
        if milliseconds == u32::MAX {
            return None;
        }
        let ticks = (u64::from(milliseconds) * HZ).div_ceil(1000);
        Some(self.frame.saturating_add(ticks))
    }

    fn wait(&mut self, handles: &[u32], wait_all: bool, deadline: Option<u64>) -> Resolution {
        if handles.is_empty()
            || handles.len() > 64
            || handles
                .iter()
                .enumerate()
                .any(|(index, handle)| handles[..index].contains(handle))
        {
            return Resolution::Ready(Reply::failure(WAIT_FAILED, 87));
        }
        let mut ready = [false; 64];
        for (index, &handle) in handles.iter().enumerate() {
            if let Some(event) = self.events.get(&handle) {
                ready[index] = event.signaled;
            } else if let Some(code) = self.threads.get(&handle) {
                ready[index] = code.is_some();
            } else {
                return Resolution::Ready(Reply::failure(WAIT_FAILED, 6));
            }
        }
        let ready = &ready[..handles.len()];
        let index = if wait_all {
            ready.iter().all(|ready| *ready).then_some(0)
        } else {
            ready.iter().position(|ready| *ready)
        };
        if let Some(index) = index {
            let selected = if wait_all {
                handles
            } else {
                &handles[index..index + 1]
            };
            for handle in selected {
                if let Some(event) = self.events.get_mut(handle) {
                    if !event.manual {
                        event.signaled = false;
                    }
                }
            }
            return Resolution::Ready(Reply::value(if wait_all { 0 } else { index as u32 }));
        }
        if deadline.is_some_and(|deadline| self.frame >= deadline) {
            Resolution::Ready(Reply::value(WAIT_TIMEOUT))
        } else {
            Resolution::Blocked
        }
    }

    fn update_hash(&self, hash: &mut Sha256) {
        hash.update(self.frame.to_le_bytes());
        hash.update(self.source_epoch.to_le_bytes());
        hash.update(self.clock.milliseconds.to_le_bytes());
        hash.update(self.clock.media_milliseconds.to_le_bytes());
        hash.update(self.clock.counter.to_le_bytes());
        hash.update(self.clock.frequency.to_le_bytes());
        hash.update(self.clock.timezone_status.to_le_bytes());
        for field in self.clock.local_calendar.into_iter().chain(self.clock.utc_calendar) {
            hash.update(field.to_le_bytes());
        }
        hash.update(self.next_event.to_le_bytes());
        hash.update(self.next_thread.to_le_bytes());
        hash.update((self.events.len() as u64).to_le_bytes());
        for (handle, event) in &self.events {
            hash.update(handle.to_le_bytes());
            hash.update([u8::from(event.manual), u8::from(event.signaled)]);
        }
        hash.update((self.threads.len() as u64).to_le_bytes());
        for (handle, code) in &self.threads {
            hash.update(handle.to_le_bytes());
            hash.update([u8::from(code.is_some())]);
            hash.update(code.unwrap_or(0).to_le_bytes());
        }
    }
}

pub(crate) const CHECKPOINT_COMPONENTS: [&str; 10] = [
    "guest", "memory", "clock_kernel", "identity_pool", "graphics", "audio", "files", "characters", "cpu", "allocator",
];

pub(crate) struct SourceCheckpoint {
    pub state: [u8; 32],
    pub components: [[u8; 32]; CHECKPOINT_COMPONENTS.len()],
    pub regions: Vec<(u32, u64, [u8; 32])>,
    pub(crate) guest: IsolatedSnapshot,
}

/// Local snapshot of the resident guest, every cooperatively scheduled
/// worker and the virtual kernel. No native handles or PCM/GPU leases.
pub struct ExecutionSnapshot {
    owner: u64,
    guest: IsolatedSnapshot,
    kernel: Kernel,
    workers: [Option<Worker>; WORKER_SLOTS],
    main_pending: Option<Pending>,
    resources: Option<crate::files::ReadOnlyFilesSnapshot>,
    characters: Option<crate::online::character::SessionCharacters>,
    media: Option<MediaJournal>,
    media_resources: Option<crate::online::resources::MediaResources>,
    source_exit_frame: Option<u64>,
}

impl ExecutionSnapshot {
    pub fn copied_memory(&self) -> SnapshotTransfer {
        self.guest.copied_memory()
    }
    pub fn frame(&self) -> u64 {
        self.kernel.frame - self.kernel.source_epoch
    }

    /// Diagnostic digest for this owned service subset. It is not yet a
    /// canonical digest of the full live game and native resource graph.
    pub fn state_hash(&self) -> Result<[u8; 32]> {
        self.hash_with_mode(false)
    }

    fn source_state_hash(&self) -> Result<[u8; 32]> {
        self.hash_with_mode(true)
    }

    fn hash_with_mode(&self, source: bool) -> Result<[u8; 32]> {
        fn pending(hash: &mut Sha256, value: &Option<Pending>) -> Result<()> {
            hash.update([u8::from(value.is_some())]);
            if let Some(value) = value {
                hash.update([u8::from(value.deadline.is_some())]);
                hash.update(value.deadline.unwrap_or(0).to_le_bytes());
                value.service.update_snapshot_hash(hash)?;
            }
            Ok(())
        }
        let mut hash = Sha256::new();
        if source {
            hash.update(b"RBO-Rebuilt cooperative source execution v1");
            hash.update(self.guest.source_state_hash());
        } else {
            hash.update(b"RBO-Rebuilt cooperative execution v2");
            hash.update(self.guest.state_hash());
        }
        self.kernel.update_hash(&mut hash);
        hash.update([u8::from(self.source_exit_frame.is_some())]);
        if let Some(frame) = self.source_exit_frame { hash.update(frame.to_le_bytes()); }
        hash.update((self.workers.iter().flatten().count() as u64).to_le_bytes());
        for worker in self.workers.iter().flatten() {
            hash.update(worker.handle.to_le_bytes());
            worker.context.update_snapshot_hash(&mut hash);
            pending(&mut hash, &worker.pending)?;
        }
        pending(&mut hash, &self.main_pending)?;
        hash.update([u8::from(self.resources.is_some())]);
        if let Some(resources) = &self.resources {
            resources.update_hash(&mut hash)?;
        }
        hash.update([u8::from(self.characters.is_some())]);
        if let Some(characters) = &self.characters {
            characters.update_hash(&mut hash);
        }
        hash.update([u8::from(self.media_resources.is_some())]);
        if let Some(resources) = &self.media_resources {
            resources.update_hash(&mut hash);
        }
        Ok(hash.finalize().into())
    }
}

/// GGRS state is the complete owned execution, including pending waits
/// and worker registers, rather than only the resident CPU/memory image.
pub struct CooperativeConfig;

impl Config for CooperativeConfig {
    type Input = u16;
    type State = Arc<ExecutionSnapshot>;
    type Address = SocketAddr;
}

/// One owner executes each original guest context in ascending worker
/// slot order, one bounded compiled slice at a time. A parked wait is guest state, so
/// rollback can restore both its pending service and its virtual deadline.
/// The live native host is not installed in this owner.
pub struct RollbackExecution {
    owner: u64,
    process: Process,
    kernel: Kernel,
    workers: [Option<Worker>; WORKER_SLOTS],
    main_pending: Option<Pending>,
    resources: Option<crate::files::ReadOnlyFiles>,
    characters: Option<crate::online::character::SessionCharacters>,
    source_roster: Option<crate::online::tavern::TavernRoster>,
    media: Option<MediaJournal>,
    media_resources: Option<crate::online::resources::MediaResources>,
    media_confirmed_before: u64,
    character_confirmed_before: u64,
    media_failed: bool,
    source_exit_frame: Option<u64>,
    failed: bool,
}

fn worker_slots(workers: &[Option<Worker>; WORKER_SLOTS]) -> Result<u16> {
    let mut slots = 0u16;
    for (slot, worker) in workers.iter().enumerate() {
        if let Some(worker) = worker {
            if worker.context.slot()? as usize != slot {
                return Err("Cooperative worker context is in the wrong slot".into());
            }
            slots |= 1 << slot;
        }
    }
    Ok(slots)
}

impl RollbackExecution {
    pub fn new(machine: Machine, dispatch: fn(&mut Machine) -> Result<Flow>) -> Result<Self> {
        machine.memory.check_owned_snapshot_boundary(0)?;
        if machine.service_count() != 0 {
            return Err(
                "Cooperative execution must own services from the initial guest boundary".into(),
            );
        }
        Ok(Self {
            owner: NEXT_OWNER.fetch_add(1, Ordering::Relaxed),
            process: Process::new(machine, dispatch),
            kernel: Kernel::default(),
            workers: std::array::from_fn(|_| None),
            main_pending: None,
            resources: None,
            characters: None,
            source_roster: None,
            media: None,
            media_resources: None,
            media_confirmed_before: 0,
            character_confirmed_before: 0,
            media_failed: false,
            source_exit_frame: None,
            failed: false,
        })
    }

    /// Adopt contexts after every native worker has exited its OS entry point
    /// and transferred its guest mappings. The caller retains the source
    /// dispatcher and must supply the agreed clock and event state.
    pub fn adopt_shared(
        machine: crate::shared::SharedMachine,
        dispatch: fn(&mut Machine) -> Result<Flow>,
        threads: ThreadHandoff,
        events: EventHandoff,
        clock: ClockOrigin,
    ) -> Result<Self> {
        if clock.frequency == 0
            || threads.next_thread > 0x1000000
            || events.next_event > 0x1000000
            || events.events.len() > 128
        {
            return Err("Invalid cooperative handoff kernel state".into());
        }
        clock.validate_calendar()?;
        let mut kernel = Kernel {
            clock,
            next_thread: threads.next_thread,
            next_event: events.next_event,
            ..Default::default()
        };
        let mut workers: [Option<Worker>; WORKER_SLOTS] = std::array::from_fn(|_| None);
        for (handle, manual, signaled) in events.events {
            if handle
                .checked_sub(EVENT_BASE)
                .is_none_or(|index| index >= kernel.next_event)
                || kernel
                    .events
                    .insert(handle, Event { manual, signaled })
                    .is_some()
            {
                return Err("Invalid/duplicate transferred event handle".into());
            }
        }
        for (handle, code) in threads.completed {
            if handle
                .checked_sub(THREAD_BASE)
                .is_none_or(|index| index >= kernel.next_thread)
                || kernel.threads.insert(handle, Some(code)).is_some()
            {
                return Err("Invalid/duplicate completed thread handle".into());
            }
        }
        for (handle, parked) in threads.active {
            if handle
                .checked_sub(THREAD_BASE)
                .is_none_or(|index| index >= kernel.next_thread)
                || kernel.threads.insert(handle, None).is_some()
            {
                return Err("Invalid/duplicate transferred thread handle".into());
            }
            let slot = parked.context.slot()? as usize;
            if workers[slot].is_some() {
                return Err("Duplicate transferred worker slot".into());
            }
            let pending = match (parked.pending, parked.remaining_wait_ms) {
                (None, None) => None,
                (Some(service), Some(remaining))
                    if parked.context.matches_pending(&service)
                        && matches!(
                            service.request,
                            Request::WaitForSingle { .. }
                                | Request::WaitForMultiple { .. }
                                | Request::Sleep { .. }
                        ) =>
                {
                    Some(Pending {
                        service,
                        deadline: kernel.deadline(remaining),
                    })
                }
                _ => return Err("Transferred worker is outside a supported pending wait".into()),
            };
            workers[slot] = Some(Worker {
                handle,
                context: parked.context,
                pending,
            });
        }
        machine
            .try_borrow_mut()?
            .memory
            .check_owned_snapshot_boundary(worker_slots(&workers)?)?;
        Ok(Self {
            owner: NEXT_OWNER.fetch_add(1, Ordering::Relaxed),
            process: Process::from_shared(machine, dispatch),
            kernel,
            workers,
            main_pending: None,
            resources: None,
            characters: None,
            source_roster: None,
            media: None,
            media_resources: None,
            media_confirmed_before: 0,
            character_confirmed_before: 0,
            media_failed: false,
            source_exit_frame: None,
            failed: false,
        })
    }

    /// Attach a read-only source resource registry before guest execution.
    /// Save files and mutable host configuration remain outside this service.
    pub fn with_resources(mut self, mut resources: crate::files::ReadOnlyFiles) -> Result<Self> {
        if self.failed || self.kernel.frame != 0 || self.resources.is_some() {
            return Err("Resource registry must be installed before cooperative execution".into());
        }
        resources.enable_rollback()?;
        self.resources = Some(resources);
        Ok(self)
    }

    /// Install the agreed immutable session character namespace before the
    /// source tavern/selection loader begins opening its virtual slots.
    pub fn with_characters(
        mut self,
        characters: crate::online::character::SessionCharacters,
    ) -> Result<Self> {
        if self.failed || self.kernel.frame != 0 || self.characters.is_some() {
            return Err("Session character files require the initial boundary".into());
        }
        self.characters = Some(characters);
        Ok(self)
    }

    /// Validate actual selected characters against the connected roster.
    pub fn with_source_roster(mut self, roster: crate::online::tavern::TavernRoster) -> Result<Self> {
        if self.failed || self.frame() != 0 || self.source_roster.is_some() || self.characters.is_none() {
            return Err("Source roster requires the initial session character namespace".into());
        }
        self.source_roster = Some(roster);
        Ok(self)
    }

    pub fn with_source_selection(self, plan: crate::online::tavern::SelectionPlan) -> Result<Self> {
        self.with_source_roster(plan.roster().clone())
    }

    /// Establish existing media objects at the initial execution boundary. The
    /// host retains the native pointers. The journal owns speculative effects.
    pub fn with_media(mut self, objects: BTreeMap<u32, MediaObject>) -> Result<Self> {
        if self.failed || self.kernel.frame != 0 || self.media.is_some() {
            return Err("Media registry must be installed at the initial boundary".into());
        }
        {
            let machine = self.process.machine.try_borrow_mut()?;
            for (&object, kind) in &objects {
                let vtable = match kind {
                    MediaObject::DrawRoot => crate::com32::VTABLE,
                    MediaObject::SoundRoot => crate::com32::SOUND_VTABLE,
                    MediaObject::SoundNotify => crate::com32::SOUND_NOTIFY_VTABLE,
                    MediaObject::Device => crate::com32::D3D_DEVICE_VTABLE,
                    MediaObject::Surface => crate::com32::SURFACE_VTABLE,
                    MediaObject::SoundBuffer => crate::com32::SOUND_BUFFER_VTABLE,
                };
                if machine.memory.read32(object)? != vtable {
                    return Err("Media object does not match guest vtable".into());
                }
            }
        }
        self.media = Some(MediaJournal::new(objects)?);
        Ok(self)
    }

    /// Attach writable texture/PCM shadows to the existing native identities.
    pub fn with_media_resources(
        mut self,
        resources: crate::online::resources::MediaResources,
    ) -> Result<Self> {
        if self.failed || self.frame() != 0 || self.media_resources.is_some() {
            return Err("Media shadows require the initial boundary".into());
        }
        self.media
            .as_ref()
            .ok_or("Media command registry missing")?
            .check_resources(&resources)?;
        resources.validate_shadows(&self.process.machine.try_borrow_mut()?.memory)?;
        self.media_resources = Some(resources);
        Ok(self)
    }

    /// Enter the source Start Game title branch after the live owner has
    /// transferred its media, workers and agreed lobby state. The native
    /// dispatcher must relinquish the suspended title service to this owner.
    pub fn begin_tavern(
        &mut self,
        pending: PendingService,
        permit: crate::online::connection::TavernStartPermit,
    ) -> Result<()> {
        if self.failed || self.frame() != 0 || self.main_pending.is_some() {
            return Err("Online tavern requires the initial cooperative boundary".into());
        }
        self.process
            .machine
            .try_borrow_mut()?
            .complete_online_tavern(pending, permit)
    }

    pub fn initialize_online_title_seed(&mut self) -> Result<()> {
        if self.failed || self.kernel.frame != 0 || self.main_pending.is_some() {
            return Err("Invalid online seed boundary".into());
        }
        let clock = self.kernel.clock;
        let startup_time = unix_seconds(clock.utc_calendar)?;
        self.process.machine.try_borrow_mut()?
            .initialize_online_title_seed(clock, startup_time)?;
        self.synchronize_title_audio_at(self.kernel.frame)
    }

    pub fn apply_online_character_system(&mut self, words: [u32; 12]) -> Result<()> {
        if self.failed || self.kernel.frame != 0 || self.main_pending.is_some() {
            return Err("Invalid online character system boundary".into());
        }
        self.process.machine.try_borrow_mut()?.apply_online_character_system(words)
    }

    fn synchronize_title_audio_at(&mut self, frame: u64) -> Result<()> {
        if let Some(resources) = &mut self.media_resources {
            let commands = resources.synchronize_title_audio_cursors();
            if !commands.is_empty() {
                let journal = self.media.as_mut().ok_or("Missing title media journal")?;
                for command in commands {
                    journal.enqueue(frame, &command, MediaContext::default())?;
                }
            }
        }
        Ok(())
    }

    /// Submit only fully confirmed ticks to the native backend on its owner
    /// thread. GGRS confirmed_frame is inclusive; before is exclusive.
    /// Native commands are never issued during a speculative tick or restore.
    pub fn confirm_media(
        &mut self,
        before: u64,
        invoke: impl FnMut(&Request, MediaContext) -> Result<Reply>,
    ) -> Result<usize> {
        if self.failed || before < self.media_confirmed_before || before > self.frame() {
            return Err("Invalid native media confirmation frontier".into());
        }
        let Some(media) = self.media.as_mut() else {
            return Ok(0);
        };
        self.failed = true;
        self.media_failed = true;
        let count = media.flush(self.kernel.source_epoch.checked_add(before).ok_or("Media frontier overflow")?, invoke)?;
        self.media_failed = false;
        self.media_confirmed_before = before;
        self.failed = false;
        Ok(count)
    }

    /// Extract each local character write exactly once, after the agreed
    /// simulation frontier. Restored snapshots discard the committed prefix.
    pub fn take_confirmed_character_saves(&mut self, before: u64) -> Result<Vec<crate::online::character::CharacterSaveUpdate>> {
        if self.failed || before < self.character_confirmed_before || before > self.frame() {
            return Err("Invalid character save confirmation frontier".into());
        }
        let absolute = self.kernel.source_epoch.checked_add(before).ok_or("Character frontier overflow")?;
        let owner = self.source_roster.as_ref().map(|roster| roster.local_slot());
        self.character_confirmed_before = before;
        match (&mut self.characters, owner) {
            (Some(characters), Some(owner)) => Ok(characters.take_confirmed(absolute, owner)),
            _ => Ok(Vec::new()),
        }
    }

    pub fn frame(&self) -> u64 {
        self.kernel.frame - self.kernel.source_epoch
    }

    pub fn source_exit_confirmed(&self, confirmed_before: u64) -> bool {
        self.source_exit_frame.is_some_and(|frame| frame < confirmed_before)
    }

    pub fn read32(&self, address: u32) -> Result<u32> {
        self.process.read32(address)
    }

    /// Only a verified simulation input adapter should write here. No
    /// external native services are invoked, and snapshots track the stores.
    pub fn prepare_input(
        &mut self,
        apply: impl FnOnce(&mut crate::Memory) -> Result<()>,
    ) -> Result<()> {
        if self.failed || self.main_pending.is_some() {
            return Err("Input must be prepared at a completed tick boundary".into());
        }
        apply(&mut self.process.machine.try_borrow_mut()?.memory)
    }

    pub fn capture(&mut self, maximum_bytes: usize) -> Result<ExecutionSnapshot> {
        if self.failed {
            return Err("Execution failed; restore a valid checkpoint first".into());
        }
        let slots = worker_slots(&self.workers)?;
        if let Some(resources) = &self.media_resources {
            resources.validate_shadows(&self.process.machine.try_borrow_mut()?.memory)?;
        }
        let guest = self
            .process
            .machine
            .try_borrow_mut()?
            .capture_owned_execution(maximum_bytes, slots)?;
        Ok(ExecutionSnapshot {
            owner: self.owner,
            guest,
            kernel: self.kernel.clone(),
            workers: self.workers.clone(),
            main_pending: self.main_pending.clone(),
            resources: self
                .resources
                .as_ref()
                .map(crate::files::ReadOnlyFiles::capture_rollback)
                .transpose()?,
            characters: self.characters.clone(),
            media: self.media.clone(),
            media_resources: self.media_resources.clone(),
            source_exit_frame: self.source_exit_frame,
        })
    }

    pub fn restore(&mut self, snapshot: &ExecutionSnapshot) -> Result<SnapshotTransfer> {
        if self.media_failed
            || snapshot.owner != self.owner
            || snapshot.frame() < self.media_confirmed_before
            || snapshot.frame() < self.character_confirmed_before
            || snapshot.media.is_some() != self.media.is_some()
            || snapshot.media_resources.is_some() != self.media_resources.is_some()
            || snapshot.characters.is_some() != self.characters.is_some()
            || snapshot.guest.worker_slots() != worker_slots(&snapshot.workers)?
        {
            return Err(
                "Checkpoint belongs to another execution or has invalid worker mappings".into(),
            );
        }
        let current_slots = worker_slots(&self.workers)?;
        self.failed = true;
        self.process
            .machine
            .try_borrow_mut()?
            .memory
            .check_owned_snapshot_boundary(current_slots)?;
        match (&mut self.resources, &snapshot.resources) {
            (Some(resources), Some(saved)) => resources.restore_rollback(saved)?,
            (None, None) => {}
            _ => return Err("Resource registry differs from the cooperative checkpoint".into()),
        }

        let transfer = self
            .process
            .machine
            .try_borrow_mut()?
            .restore_owned_execution(&snapshot.guest, current_slots)?;
        self.kernel = snapshot.kernel.clone();
        self.workers = snapshot.workers.clone();
        self.main_pending = snapshot.main_pending.clone();
        self.characters = snapshot.characters.clone();
        if let Some(characters) = &mut self.characters {
            characters.discard_confirmed(self.kernel.source_epoch + self.character_confirmed_before);
        }
        self.media = snapshot.media.clone();
        self.media_resources = snapshot.media_resources.clone();
        if let Some(resources) = &self.media_resources {
            resources.validate_shadows(&self.process.machine.try_borrow_mut()?.memory)?;
        }
        if let Some(media) = self.media.as_mut() {
            media.discard_confirmed(self.kernel.source_epoch + self.media_confirmed_before);
        }
        self.source_exit_frame = snapshot.source_exit_frame;
        self.failed = false;
        Ok(transfer)
    }

    fn pending(&self, service: PendingService) -> Pending {
        let deadline = match &service.request {
            Request::Sleep { milliseconds }
            | Request::WaitForSingle { milliseconds, .. }
            | Request::WaitForMultiple { milliseconds, .. } => self.kernel.deadline(*milliseconds),
            _ => None,
        };
        Pending { service, deadline }
    }

    fn resolve(&mut self, pending: &Pending) -> Result<Resolution> {
        if let Some(characters) = self.characters.as_mut() {
            if let Request::FormatCharacterDataPath {destination,index} = &pending.service.request {
                if characters.has_owner_namespaces() {
                    let machine = self.process.machine.try_borrow_mut()?;
                    let reply = characters.format_owner_path(&machine.memory, pending.service.stack_pointer(), pending.service.return_address(), machine.regs[6], *destination, *index)?;
                    return Ok(Resolution::Ready(reply));
                }
            }
            if let Some(reply) = characters.invoke_at(&pending.service.request, self.kernel.frame)? {
                return Ok(Resolution::Ready(reply));
            }
        }
        if let Some(resources) = self.media_resources.as_mut() {
            let resolved = {
                let mut machine = self.process.machine.try_borrow_mut()?;
                resources.invoke(&mut machine.memory, &pending.service.request, |handle| {
                    self.kernel.events.contains_key(&handle)
                })?
            };
            if let Some(result) = resolved {
                for handle in result.signaled {
                    if let Some(event) = self.kernel.events.get_mut(&handle) {
                        event.signaled = true;
                    }
                }
                if let Some(command) = result.command {
                    self.media
                        .as_mut()
                        .ok_or("Media journal missing")?
                        .enqueue(self.kernel.frame, &command, MediaContext::default())?
                        .ok_or("Media upload command unsupported")?;
                }
                return Ok(Resolution::Ready(result.reply));
            }
        }
        let reply = match &pending.service.request {
            Request::FormatDemoReplay { destination, index } =>
                crate::services::format_demo_replay(*destination, *index)?,
            Request::FormatTitleBackground { destination, index } =>
                crate::services::format_title_background(*destination, *index)?,
            Request::FormatIntroCaution { destination, index } =>
                crate::services::format_intro_caution(*destination, *index)?,
            Request::FormatCharacterSkillName { destination, index } =>
                crate::services::format_character_skill_name(*destination, *index)?,
            Request::FormatCharacterDataPath { destination, index } =>
                crate::services::format_character_data_path(*destination, *index)?,
            Request::FormatSoundEffectPath { destination, stem } =>
                crate::services::format_sound_effect_path(*destination, stem)?,
            Request::FormatTwoStrings { destination, first, second } =>
                crate::services::format_two_strings(*destination, first, second)?,
            Request::RenamePathExtension { address, path, extension } =>
                crate::services::rename_ascii_path_extension(*address, path, extension)?,
            Request::UppercaseString { address, bytes }
                if bytes.is_ascii() && bytes.len() < 4096 && !bytes.contains(&0) => {
                    let mut uppercase = bytes.to_ascii_uppercase();
                    uppercase.push(0);
                    Reply::with_bytes(*address, *address, uppercase)
                }
            Request::LocalTime { destination } | Request::SystemTime { destination } => {
                let origin = if matches!(pending.service.request, Request::LocalTime { .. }) {
                    self.kernel.clock.local_calendar
                } else {
                    self.kernel.clock.utc_calendar
                };
                let elapsed = u64::try_from(u128::from(self.kernel.frame) * 1000 / u128::from(HZ))
                    .map_err(|_| "Virtual calendar elapsed time overflow")?;
                let time = advance_calendar(origin, elapsed)?;
                Reply::with_bytes(0, *destination, time.into_iter().flat_map(u16::to_le_bytes).collect())
            }
            // 00471492 only inspects the return status, daylight month
            // and daylight bias. Keep the agreed CRT daylight result stable
            // over the session; this contract is specific to that call site.
            Request::TimeZoneInformation { destination } if pending.service.return_address() == 0x471498 => {
                let mut bytes = vec![0; 172];
                let status = self.kernel.clock.timezone_status;
                if status == 1 {
                    bytes[154..156].copy_from_slice(&1u16.to_le_bytes());
                    bytes[168..172].copy_from_slice(&(-60i32).to_le_bytes());
                }
                Reply::with_bytes(match status { -1 => u32::MAX, 1 => 2, _ => 0 }, *destination, bytes)
            }
            Request::TickCount => Reply::value(self.kernel.milliseconds()),
            Request::TimeGetTime => Reply::value(
                self.kernel
                    .clock
                    .media_milliseconds
                    .wrapping_add(((u128::from(self.kernel.frame) * 1000) / u128::from(HZ)) as u32),
            ),
            Request::PerformanceFrequency { destination } => Reply::with_bytes(
                1,
                *destination,
                self.kernel.clock.frequency.to_le_bytes().to_vec(),
            ),
            Request::PerformanceCounter { destination } => {
                let counter = self.kernel.clock.counter.wrapping_add(
                    ((u128::from(self.kernel.frame) * u128::from(self.kernel.clock.frequency))
                        / u128::from(HZ)) as u64,
                );
                Reply::with_bytes(1, *destination, counter.to_le_bytes().to_vec())
            }
            // The Windows owner pumps real messages outside rollback. A local
            // focus or resize event must never mutate shared guest state.
            Request::PeekMessage { window, remove, .. }
                if matches!(*window, 0 | 0x10004) && *remove <= 1 => Reply::value(0),
            Request::GetActiveWindow => Reply::value(0x10004),
            // 00413E4C translates the zero client origin for the final
            // presentation rectangle. Vulkan presents to its own HWND and
            // ignores the desktop offset. Keep the shared source canvas at
            // the logical origin, independent of each peer's window position.
            Request::ClientPointToScreen { window: 0x10004, destination, point: [0, 0] }
                if pending.service.return_address() == 0x413e52 =>
            {
                Reply::with_bytes(1, *destination, vec![0; 8])
            }
            Request::GetClientRectangle { window: 0x10004, destination } =>
                Reply::with_bytes(1, *destination, [0i32, 0, 640, 480].into_iter().flat_map(i32::to_le_bytes).collect()),
            Request::SetRectangle { destination, coordinates } =>
                Reply::with_bytes(1, *destination, coordinates.iter().flat_map(|coordinate| coordinate.to_le_bytes()).collect()),

            Request::GetLastError { value } => Reply::value(*value),
            Request::Sleep { .. } => {
                if !pending
                    .deadline
                    .is_some_and(|deadline| self.kernel.frame >= deadline)
                {
                    return Ok(Resolution::Blocked);
                }
                Reply::value(0)
            }
            Request::CreateEvent {
                manual_reset,
                initial_state,
                name,
            } => {
                if name.is_some() {
                    return Err(
                        "Named native events require an additional rollback contract".into(),
                    );
                }
                if self.kernel.events.len() >= 128 {
                    return Err("Virtual event handle budget exhausted".into());
                }
                let handle = EVENT_BASE
                    .checked_add(self.kernel.next_event)
                    .filter(|handle| *handle < THREAD_BASE)
                    .ok_or("Virtual event identity overflow")?;
                self.kernel.next_event += 1;
                self.kernel.events.insert(
                    handle,
                    Event {
                        manual: *manual_reset,
                        signaled: *initial_state,
                    },
                );
                Reply::failure(handle, 0)
            }
            Request::SetEvent { handle } => match self.kernel.events.get_mut(handle) {
                Some(event) => {
                    event.signaled = true;
                    Reply::value(1)
                }
                None => Reply::failure(0, 6),
            },
            Request::WaitForSingle { handle, .. } => {
                return Ok(self.kernel.wait(&[*handle], false, pending.deadline))
            }
            Request::WaitForMultiple {
                handles, wait_all, ..
            } => return Ok(self.kernel.wait(handles, *wait_all, pending.deadline)),
            Request::CreateAotThread {
                entry,
                parameter,
                id_address,
            } => {
                if *id_address != 0 {
                    self.process
                        .machine
                        .try_borrow_mut()?
                        .memory
                        .validate_write(*id_address, 4)?;
                }
                let token = THREAD_BASE
                    .checked_add(self.kernel.next_thread)
                    .filter(|token| *token < 0x1a000000)
                    .ok_or("Virtual thread identity overflow")?;
                let Some(context) = self.process.try_create_context_auto(*entry, *parameter)?
                else {
                    return Ok(Resolution::Ready(Reply::failure(0, 8)));
                };
                let slot = context.slot()? as usize;
                self.kernel.next_thread += 1;
                self.kernel.threads.insert(token, None);
                self.workers[slot] = Some(Worker {
                    handle: token,
                    context,
                    pending: None,
                });
                if *id_address == 0 {
                    Reply::value(token)
                } else {
                    Reply::with_bytes(token, *id_address, token.to_le_bytes().to_vec())
                }
            }
            Request::GetAotThreadExitCode {
                handle,
                destination,
            } => match self.kernel.threads.get(handle) {
                Some(code) => Reply::with_bytes(
                    1,
                    *destination,
                    code.unwrap_or(STILL_ACTIVE).to_le_bytes().to_vec(),
                ),
                None => Reply::failure(0, 6),
            },
            Request::ExitThread { code } => return Ok(Resolution::Exit(*code)),
            Request::OpenRead { path, .. } => {
                if !crate::files::ReadOnlyFiles::is_rollback_asset(path) {
                    return Err(
                        format!("Mutable or unreviewed file requires a separate online service: {}",
                            if path.starts_with(".\\") && !path.contains("..") { path.as_str() } else { "<local-path>" }),
                    );
                }
                self.resources
                    .as_mut()
                    .ok_or("No read-only resource registry installed")?
                    .invoke(&pending.service.request)?
            }
            Request::ReadFile { .. } | Request::FileSize { .. } | Request::SeekFile { .. } => self
                .resources
                .as_mut()
                .ok_or("No read-only resource registry installed")?
                .invoke(&pending.service.request)?,
            Request::CloseHandle { handle }
                if self
                    .resources
                    .as_ref()
                    .is_some_and(|files| files.owns_rollback_handle(*handle)) =>
            {
                self.resources
                    .as_mut()
                    .unwrap()
                    .invoke(&pending.service.request)?
            }
            Request::CloseHandle { handle } => {
                if self.kernel.events.remove(handle).is_some()
                    || self.kernel.threads.remove(handle).is_some()
                {
                    Reply::value(1)
                } else {
                    Reply::failure(0, 6)
                }
            }
            _ => {
                if let Some(media) = self.media.as_mut() {
                    let context = {
                        let machine = self.process.machine.try_borrow_mut()?;
                        let metadata = if machine.visual.wide
                            && matches!(
                                pending.service.request,
                                Request::Direct3DIndexedQuad { .. }
                                    | Request::Direct3DIndexedTriangle { .. }
                            ) {
                            let address = pending
                                .service
                                .stack_pointer()
                                .checked_add(16)
                                .ok_or("Visual draw stack overflow")?;
                            machine.visual.metadata(machine.memory.read32(address)?)
                        } else {
                            Default::default()
                        };
                        MediaContext {
                            scene: machine.memory.read32(0xd7d0c8).ok(),
                            camera: machine.visual.camera,
                            metadata,
                        }
                    };
                    if let Some(reply) =
                        media.enqueue(self.kernel.frame, &pending.service.request, context)?
                    {
                        return Ok(Resolution::Ready(reply));
                    }
                }
                let address = pending.service.guest_location().0;
                let machine = self.process.machine.try_borrow_mut()?;
                let name = machine.import_name(address)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{:?}", std::mem::discriminant(&pending.service.request)));
                return Err(format!(
                    "Native service has no rollback contract: {name} at {address:08x}, return {:08x}",
                    pending.service.return_address(),
                ));
            }
        };
        Ok(Resolution::Ready(reply))
    }

    /// Execute one worker slice, or retry its captured logical wait. Keep
    /// the worker registered even if a request is rejected.
    fn worker_round(&mut self) -> Result<bool> {
        let mut progressed = false;
        for slot in 0..WORKER_SLOTS {
            let Some(mut worker) = self.workers[slot].take() else {
                continue;
            };
            let handle = worker.handle;
            let outcome = (|| -> Result<Option<u32>> {
                if worker.pending.is_none() {
                    match self
                        .process
                        .advance_owned(&mut worker.context, SLICE_ACTIONS)?
                    {
                        Suspension::Yielded => {
                            progressed = true;
                            return Ok(None);
                        }
                        Suspension::Stopped => return Ok(Some(worker.context.result())),
                        Suspension::Service(service) => {
                            worker.pending = Some(self.pending(service))
                        }
                    }
                }
                let pending = worker.pending.as_ref().unwrap();
                match self.resolve(pending)? {
                    Resolution::Blocked => Ok(None),
                    Resolution::Ready(reply) => {
                        let pending = worker.pending.take().unwrap();
                        self.process
                            .complete(&mut worker.context, pending.service, reply)?;
                        progressed = true;
                        Ok(None)
                    }
                    Resolution::Exit(code) => Ok(Some(code)),
                }
            })();
            match outcome {
                Ok(Some(code)) => {
                    if let Err(error) = self.process.retire_context_slot(worker.context.slot()?) {
                        self.workers[slot] = Some(worker);
                        return Err(error);
                    }
                    if let Some(state) = self.kernel.threads.get_mut(&handle) {
                        *state = Some(code);
                    }
                    progressed = true;
                }
                Ok(None) => {
                    self.workers[slot] = Some(worker);
                }
                Err(error) => {
                    self.workers[slot] = Some(worker);
                    return Err(error);
                }
            }
        }
        Ok(progressed)
    }

    /// Advance the original resident dispatcher from its current PC to an
    /// explicitly reviewed tick checkpoint. The caller must provide the
    /// correct source boundary. The virtual clock retires exactly one 120 Hz
    /// tick only after the guest has recorded exactly one logic update.
    pub fn advance_tick(&mut self, checkpoint: u32, maximum_rounds: usize) -> Result<()> {
        self.drive_to_checkpoint(checkpoint, maximum_rounds, true)
    }

    /// Finish the already-entered title update after original Start Game.
    /// This partial dispatch does not consume a new GGRS frame.
    pub fn finish_title_start(&mut self, maximum_rounds: usize) -> Result<()> {
        if self.frame() != 0 || self.process.machine.try_borrow_mut()?.pc != 0x46c0c1 {
            return Err("Source title continuation is not at its original Start Game branch".into());
        }
        self.drive_to_checkpoint(crate::machine::SOURCE_TICK_CHECKPOINT, maximum_rounds, false)
    }

    /// Multiplayer starts at the original tavern initialization boundary,
    /// after the local title has been torn down. Do not synchronize the
    /// arbitrary frame of the animated title the player used to open Online.
    /// All prelude media stays speculative until the start agreement succeeds.
    pub fn finish_online_title_prelude(&mut self, maximum_rounds: usize) -> Result<()> {
        if self.failed || self.kernel.frame != 0 || self.kernel.source_epoch != 0 {
            return Err("Invalid synchronized title prelude boundary".into());
        }
        for _ in 0..180 {
            {
                let mut machine = self.process.machine.try_borrow_mut()?;
                match machine.source_boundary_scene()? {
                    4 => {
                        self.kernel.source_epoch = self.kernel.frame;
                        let cleared = machine.memory.clear_released_at_online_start()?;
                        let padding = machine.clear_online_heap_padding()?;
                        machine.clear_online_title_local_state()?;
                        drop(machine);
                        self.synchronize_title_audio_at(self.kernel.frame.saturating_sub(1))?;
                        rbo_diagnostics::line(format_args!("RBO_ONLINE title_prelude ticks={} scene=4 cleared_released_bytes={cleared} cleared_heap_padding={padding}", self.kernel.frame));
                        return Ok(());
                    }
                    2 => {
                        // The title is being left, so no user-local input or
                        // optional title draws participate in the prelude.
                        machine.begin_source_tick([0; 3], false)?;
                        if self.characters.as_ref().is_some_and(|characters| characters.has_owner_namespaces()) {
                            machine.use_owner_character_namespaces();
                        }
                    }
                    _ => return Err("Online prelude left the title without entering the tavern".into()),
                }
            }
            self.advance_tick(crate::machine::SOURCE_TICK_CHECKPOINT, maximum_rounds)?;
            self.process.machine.try_borrow_mut()?.finish_source_tick()?;
        }
        Err("Original title transition did not reach the tavern within 180 ticks".into())
    }

    fn drive_to_checkpoint(&mut self, checkpoint: u32, maximum_rounds: usize, complete_tick: bool) -> Result<()> {
        if self.failed {
            return Err("Execution failed; restore a valid checkpoint first".into());
        }
        self.failed = true;
        let previous = self.process.machine.try_borrow_mut()?.logic_updates;
        for round in 0..maximum_rounds {
            let mut progressed = false;
            if self.main_pending.is_none() {
                let service = {
                    let mut machine = self.process.machine.try_borrow_mut()?;
                    let resuming = round == 0 && machine.pc == checkpoint;
                    let stop = if resuming { u32::MAX } else { checkpoint };
                    machine.advance_slice(
                        self.process.dispatch,
                        stop,
                        if resuming { 1 } else { SLICE_ACTIONS },
                    )?
                };
                match service {
                    Suspension::Yielded => progressed = true,
                    Suspension::Service(service) => self.main_pending = Some(self.pending(service)),
                    Suspension::Stopped => {}
                }
            }
            if let Some(pending) = self.main_pending.take() {
                if complete_tick && matches!(pending.service.request, Request::DestroyWindow { window: 0x10004 })
                    && pending.service.return_address() == 0x439e86
                {
                    // The source has finished its final logic update. Record
                    // termination in rollback state before touching the host
                    // window. Predictions can still restore an earlier tick.
                    let mut machine = self.process.machine.try_borrow_mut()?;
                    if previous.checked_add(1) != Some(machine.logic_updates) {
                        return Err("Source exit did not finish its logic tick".into());
                    }
                    machine.complete_service(pending.service, Reply::value(1))?;
                    machine.finish_source_exit()?;
                    self.source_exit_frame = Some(self.frame());
                    self.kernel.frame = self.kernel.frame.checked_add(1).ok_or("Virtual clock overflow")?;
                    self.failed = false;
                    return Ok(());
                }
                match self.resolve(&pending) {
                    Ok(Resolution::Ready(reply)) => {
                        self.process
                            .machine
                            .try_borrow_mut()?
                            .complete_service(pending.service, reply)?;
                        progressed = true;
                    }
                    Ok(Resolution::Blocked) => self.main_pending = Some(pending),
                    Ok(Resolution::Exit(_)) => {
                        return Err("Resident thread exit is outside a gameplay tick".into())
                    }
                    Err(error) => {
                        self.main_pending = Some(pending);
                        return Err(error);
                    }
                }
            }
            progressed |= self.worker_round()?;
            let machine = self.process.machine.try_borrow_mut()?;
            let expected = previous.checked_add(u64::from(complete_tick)).ok_or("Logic update overflow")?;
            if machine.logic_updates > expected {
                return Err("Guest exceeded the expected logical updates before its checkpoint".into());
            }
            if machine.pc == checkpoint && self.main_pending.is_none() {
                if machine.logic_updates != expected {
                    return Err("Guest checkpoint did not complete its expected logic updates".into());
                }
                if !complete_tick {
                    self.failed = false;
                    return Ok(());
                }
                if let Some(resources) = self.media_resources.as_mut() {
                    for handle in resources.advance() {
                        if let Some(event) = self.kernel.events.get_mut(&handle) {
                            event.signaled = true;
                        }
                    }
                }
                self.kernel.frame = self
                    .kernel
                    .frame
                    .checked_add(1)
                    .ok_or("Virtual clock overflow")?;
                self.failed = false;
                return Ok(());
            }
            drop(machine);
            if !progressed {
                return Err("Resident wait cannot complete at the current virtual tick".into());
            }
        }
        Err("Cooperative tick exceeded its slice budget".into())
    }

    /// The initial transport barrier includes the complete execution hash,
    /// including virtual clock origins, original timer memory and input history.
    pub fn source_start_checkpoint(&mut self, maximum_bytes: usize) -> Result<[u8; 32]> {
        Ok(self.source_start_report(maximum_bytes)?.state)
    }

    pub(crate) fn source_start_report(&mut self, maximum_bytes: usize) -> Result<SourceCheckpoint> {
        if self.frame() != 0 || self.main_pending.is_some() || self.failed {
            return Err("Source Start requires a fresh synchronized boundary".into());
        }
        {
            let machine = self.process.machine.try_borrow_mut()?;
            let scene = machine.source_boundary_scene()?;
            if !matches!(scene, 2 | 4 | 6)
            {
                return Err("Source Start has not reached a reviewed scene checkpoint".into());
            }
        }
        let snapshot = self.capture(maximum_bytes)?;
        let mut kernel = Sha256::new();
        snapshot.kernel.update_hash(&mut kernel);
        let kernel: [u8; 32] = kernel.finalize().into();
        let mut media = Sha256::new();
        if let Some(resources) = &snapshot.media_resources {
            resources.update_hash(&mut media);
            resources.log_checkpoint_objects();
        }
        let media: [u8; 32] = media.finalize().into();
        let guest = snapshot.guest.source_state_hash();
        let memory = snapshot.guest.memory_digest();
        let state = snapshot.source_state_hash()?;
        // Report only digest prefixes, not saves, paths, or guest contents.
        rbo_diagnostics::line(format_args!(
            "RBO_ONLINE start_checkpoint state={:02x?} guest={:02x?} memory={:02x?} clock_kernel={:02x?} media={:02x?}",
            &state[..8], &guest[..8], &memory[..8], &kernel[..8], &media[..8]));
        let mut files = Sha256::new();
        if let Some(resources) = &snapshot.resources { resources.update_hash(&mut files)?; }
        let mut characters = Sha256::new();
        if let Some(resources) = &snapshot.characters { resources.update_hash(&mut characters); }
        let [identity, graphics, audio] = snapshot.media_resources.as_ref().map_or_else(
            || [Sha256::digest([]).into(); 3], |resources| resources.checkpoint_hashes(),
        );
        let [cpu, allocator] = snapshot.guest.checkpoint_execution_hashes();
        Ok(SourceCheckpoint {
            state,
            components: [guest, memory, kernel, identity, graphics, audio, files.finalize().into(), characters.finalize().into(), cpu, allocator],
            regions: snapshot.guest.checkpoint_regions(),
            guest: snapshot.guest,
        })
    }

    /// Fulfill GGRS requests on the same cooperatively owned execution.
    /// Replay follows the identical source dispatch and virtual kernel path.
    /// The checkpoint is a reviewed source tick boundary, not a render frame.
    pub fn apply_requests(
        &mut self,
        requests: Vec<GgrsRequest<CooperativeConfig>>,
        expected_frame: ggrs::Frame,
        checkpoint: u32,
        maximum_rounds: usize,
        maximum_bytes: usize,
        players: usize,
        diagnostic_checksums: bool,
        mut apply_inputs: impl FnMut(&mut crate::Memory, &[u16]) -> Result<()>,
    ) -> Result<RollbackWork> {
        if self.failed {
            return Err("Cannot apply rollback requests to a failed execution".into());
        }
        let prior = self.frame();
        let result = (|| {
            if !(1..=3).contains(&players)
                || expected_frame < 0
                || (expected_frame as u64) < prior
                || (expected_frame as u64) > prior + 1
            {
                return Err("Invalid cooperative session frame or player count".into());
            }
            let mut work = RollbackWork::default();
            for request in requests {
                match request {
                    GgrsRequest::SaveGameState { cell, frame } => {
                        if frame < 0 || frame as u64 != self.frame() {
                            return Err("Cooperative save frame mismatch".into());
                        }
                        let start = Instant::now();
                        let snapshot = self.capture(maximum_bytes)?;
                        work.capture_time += start.elapsed();
                        work.saves += 1;
                        work.copied_bytes += snapshot.copied_memory().bytes;
                        // Compare every confirmed source frame in multiplayer.
                        // The snapshot already shares immutable page digests.
                        let source_checksum = checkpoint == crate::machine::SOURCE_TICK_CHECKPOINT
                            && players > 1;
                        let checksum = if diagnostic_checksums || source_checksum {
                            let start = Instant::now();
                            let digest = if checkpoint == crate::machine::SOURCE_TICK_CHECKPOINT {
                                snapshot.source_state_hash()?
                            } else {
                                snapshot.state_hash()?
                            };
                            work.hash_time += start.elapsed();
                            Some(u128::from_le_bytes(digest[..16].try_into().unwrap()))
                        } else {
                            None
                        };
                        cell.save(frame, Some(Arc::new(snapshot)), checksum);
                    }
                    GgrsRequest::LoadGameState { cell, frame } => {
                        if frame < 0 || (frame as u64) > self.frame() {
                            return Err("Invalid cooperative rollback frame".into());
                        }
                        let snapshot = cell.load().ok_or("Missing cooperative checkpoint")?;
                        if snapshot.frame() != frame as u64 {
                            return Err("Cooperative checkpoint frame mismatch".into());
                        }
                        let start = Instant::now();
                        let copied = self.restore(&snapshot)?;
                        work.restore_time += start.elapsed();
                        work.restores += 1;
                        work.copied_bytes += copied.bytes;
                    }
                    GgrsRequest::AdvanceFrame { inputs } => {
                        if inputs.len() != players
                            || inputs
                                .iter()
                                .any(|(_, status)| *status == InputStatus::Disconnected)
                        {
                            return Err("Invalid cooperative input slots".into());
                        }
                        let predicted = inputs.iter().any(|(_, status)| *status == InputStatus::Predicted);
                        work.predicted_updates += usize::from(predicted);
                        if self.source_exit_frame.is_some() {
                            // A terminal speculative frame is inert until the
                            // confirmation frontier reaches it or rollback
                            // restores the still-running game.
                            self.kernel.frame = self.kernel.frame.checked_add(1).ok_or("Virtual clock overflow")?;
                            continue;
                        }
                        let mut buttons = [0; 3];
                        for (slot, (input, _)) in inputs.into_iter().enumerate() {
                            buttons[slot] = input;
                        }
                        let start = Instant::now();
                        if self.frame() < prior {
                            work.replayed_updates += 1;
                        }
                        let source_tick = checkpoint == crate::machine::SOURCE_TICK_CHECKPOINT;
                        let source_scene = if source_tick {
                            let mut machine = self.process.machine.try_borrow_mut()?;
                            let scene = machine.memory.read32(0xd7d0c8)?;
                            // Allow a fresh source image at every agreed tick.
                            // Native presentation is independent of this gate.
                            machine.begin_source_tick(buttons, true)?;
                            if self.characters.as_ref().is_some_and(|characters| characters.has_owner_namespaces()) {
                                machine.use_owner_character_namespaces();
                            }
                            Some(scene)
                        } else {
                            self.prepare_input(|memory| apply_inputs(memory, &buttons[..players]))?;
                            None
                        };
                        self.advance_tick(checkpoint, maximum_rounds)?;
                        if source_tick && self.source_exit_frame.is_none() {
                            let mut machine = self.process.machine.try_borrow_mut()?;
                            machine.finish_source_tick()?;
                            if source_scene == Some(4) && machine.memory.read32(0xd7d0c8)? == 6 {
                                if let Some(roster) = &self.source_roster {
                                    roster.validate_stage_transition(&machine.memory)?;
                                }
                            }
                        }
                        work.simulation_time += start.elapsed();
                        work.updates += 1;
                    }
                }
            }
            if self.frame() != expected_frame as u64 {
                return Err("Cooperative session ended at a different frame".into());
            }
            Ok(work)
        })();
        if result.is_err() {
            self.failed = true;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{image::Import, Memory, Permission};
    const DATA: u32 = 0x500000;
    const INITIAL: u32 = 0x401000;
    const CHECKPOINT: u32 = 0x401100;
    const FINISH: u32 = 0x401110;
    const CREATE_EVENT: u32 = 0x20000000;
    const CREATE_THREAD: u32 = 0x20000010;
    const WAIT: u32 = 0x20000020;
    const SET: u32 = 0x20000030;
    const SLEEP: u32 = 0x20000040;
    const TIME: u32 = 0x20000050;
    const LIMIT: usize = 128 * 1024 * 1024;

    #[test]
    fn source_start_agreement_includes_original_timer_and_input_state() {
        let make = || {
            let mut memory = crate::Memory::default();
            memory.map(0xd7d0c8, 8, crate::Permission::ReadWrite, "source scene", &[]).unwrap();
            memory.map(0xd7bff4, 16, crate::Permission::ReadWrite, "source inputs", &[]).unwrap();
            memory.write32(0xd7d0c8, 4).unwrap();
            memory.write32(0xd7d0cc, 4).unwrap();
            memory.map(0xd7ba90 + 112, 4, crate::Permission::ReadWrite, "source timer", &[]).unwrap();
            memory.map(0xae36e0, 4, crate::Permission::ReadWrite, "source timer rate", &[]).unwrap();
            memory.write32(0xd7ba90 + 112, 1).unwrap();
            memory.write32(0xae36e0, 120).unwrap();
            let mut machine = Machine::from_image(memory, vec![], b"", false).unwrap();
            machine.pc = crate::machine::SOURCE_TICK_CHECKPOINT;
            RollbackExecution::new(machine, dispatch).unwrap()
        };
        let mut first = make();
        let mut second = make();
        let expected = first.source_start_checkpoint(LIMIT).unwrap();
        assert_eq!(second.source_start_checkpoint(LIMIT).unwrap(), expected);
        // Live peers may have spent vastly different time in the title.
        first.process.machine.try_borrow_mut().unwrap().budget = u64::MAX;
        {
            let mut machine = second.process.machine.try_borrow_mut().unwrap();
            machine.budget = u64::MAX;
            machine.steps = 123456;
            machine.logic_updates = 1000;
        }
        let expected = first.source_start_checkpoint(LIMIT).unwrap();
        assert_eq!(second.source_start_checkpoint(LIMIT).unwrap(), expected);
        assert_ne!(first.capture(LIMIT).unwrap().state_hash().unwrap(),
            second.capture(LIMIT).unwrap().state_hash().unwrap());
        second.kernel.clock.counter = 1;
        assert_ne!(second.source_start_checkpoint(LIMIT).unwrap(), expected);
        second.kernel.clock = first.kernel.clock;
        second.prepare_input(|memory| memory.write32(0xd7bff4, 0x1234)).unwrap();
        assert_ne!(second.source_start_checkpoint(LIMIT).unwrap(), expected);
        second.prepare_input(|memory| memory.write32(0xd7d0cc, 6)).unwrap();
        assert!(second.source_start_checkpoint(LIMIT).is_err());

        first.kernel.clock.milliseconds = u32::MAX - 499;
        for frame in 0..=120 {
            first.kernel.frame = frame;
            assert_eq!(first.kernel.milliseconds(), (u32::MAX - 499).wrapping_add((frame * 1000 / 120) as u32));
        }
        assert_eq!(first.kernel.milliseconds(), 500);
    }

    fn call(machine: &mut Machine, target: u32, args: &[u32], return_to: u32) -> Result<Flow> {
        for &argument in args.iter().rev() {
            machine.push32(argument)?;
        }
        Ok(Flow::Call { target, return_to })
    }

    fn dispatch(machine: &mut Machine) -> Result<Flow> {
        machine.tick(machine.pc)?;
        match machine.pc {
            INITIAL => call(machine, CREATE_EVENT, &[0, 0, 0, 0], INITIAL + 4),
            0x401004 => {
                machine.memory.write32(DATA, machine.regs[0])?;
                call(
                    machine,
                    CREATE_THREAD,
                    &[0, 0, 0x417f20, DATA, 0, DATA + 8],
                    INITIAL + 8,
                )
            }
            0x401008 => {
                machine.memory.write32(DATA + 4, machine.regs[0])?;
                Ok(Flow::Jump(FINISH))
            }
            CHECKPOINT => {
                if machine.memory.read32(DATA + 16)? != 0 {
                    let handle = machine.memory.read32(DATA)?;
                    call(machine, SET, &[handle], FINISH)
                } else {
                    Ok(Flow::Jump(FINISH))
                }
            }
            FINISH => {
                machine.record_logic_update();
                Ok(Flow::Jump(CHECKPOINT))
            }
            0x417f20 => {
                let handle = machine.memory.read32(DATA)?;
                call(machine, WAIT, &[handle, u32::MAX], 0x417f24)
            }
            0x417f24 => {
                machine.memory.write32(DATA + 20, 1)?;
                machine.fpu.fld32(0x41200000)?;
                call(machine, SLEEP, &[10], 0x417f28)
            }
            0x417f28 => call(machine, TIME, &[], 0x417f2c),
            0x417f2c => {
                machine.memory.write32(DATA + 24, machine.regs[0])?;
                let value = machine.fpu.fstp32()?;
                machine.memory.write32(DATA + 28, value)?;
                machine.regs[0] = 42;
                Ok(Flow::Return(4))
            }
            _ => Err("Unexpected cooperative fixture instruction".into()),
        }
    }

    #[test]
    fn predicted_source_exit_is_reversible_until_confirmed() {
        const DESTROY: u32 = 0x200007e0;
        const ENTRY: u32 = crate::machine::SOURCE_TICK_CHECKPOINT;
        fn exit_dispatch(machine: &mut Machine) -> Result<Flow> {
            assert_eq!(machine.pc, ENTRY);
            assert!(machine.source_input_poll()?);
            for caller in [0x4394fc, 0x439521] {
                machine.memory.write32(machine.regs[4] + 4, caller)?;
                machine.gameplay_timer_gate()?;
                assert_eq!(machine.regs[0], 1);
            }
            machine.record_logic_update();
            if machine.memory.read32(0x700010)? & 0x10 != 0 {
                return call(machine, DESTROY, &[0x10004], 0x439e86);
            }
            machine.memory.write32(machine.regs[4] + 4, 0x4395a7)?;
            machine.gameplay_timer_gate()?;
            Ok(Flow::Jump(ENTRY))
        }
        let mut memory = Memory::default();
        for (base, size) in [(0xd7bff4, 20), (0xd7d0c8, 8), (0x700000, 128),
            (0xd7ba90 + 112, 4), (0xae36e0, 4)] {
            memory.map(base, size, Permission::ReadWrite, "source exit fixture", &[]).unwrap();
        }
        memory.write32(0xd7ba90 + 112, 1).unwrap();
        memory.write32(0xae36e0, 120).unwrap();
        memory.write32(0xd7bff4, 0x700000).unwrap();
        memory.write32(0xd7bffc, 0x700010).unwrap();
        memory.write32(0xd7c000, 3).unwrap();
        for slot in 0..3 {
            memory.write32(0x700000 + slot * 4, 0x700020 + slot * 8).unwrap();
        }
        let imports = vec![Import { stub: DESTROY, slot: 0, library: "USER32.dll".into(),
            name: Some("DestroyWindow".into()), ordinal: None }];
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = ENTRY;
        let mut execution = RollbackExecution::new(machine, exit_dispatch).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.apply_requests(vec![GgrsRequest::AdvanceFrame { inputs: vec![(0x10, InputStatus::Predicted)] }],
            1, ENTRY, 32, LIMIT, 1, false, |_, _| Ok(())).unwrap();
        assert!(!execution.source_exit_confirmed(0));
        assert!(execution.source_exit_confirmed(1));
        let terminal = execution.capture(LIMIT).unwrap();
        assert_ne!(terminal.state_hash().unwrap(), before.state_hash().unwrap());
        execution.restore(&before).unwrap();
        execution.apply_requests(vec![GgrsRequest::AdvanceFrame { inputs: vec![(0, InputStatus::Confirmed)] }],
            1, ENTRY, 32, LIMIT, 1, false, |_, _| Ok(())).unwrap();
        assert!(!execution.source_exit_confirmed(1));
        execution.restore(&terminal).unwrap();
        assert!(execution.source_exit_confirmed(1));
    }

    #[test]
    fn source_offscreen_surface_create_copy_release_replays_and_reuses_identity() {
        use crate::online::{media::MediaObject, resources::MediaResources};
        const ROOT: u32 = crate::com32::OBJECT_BASE;
        const SOURCE: u32 = ROOT + 4;
        const CREATED: u32 = ROOT + 8;
        const CREATE: u32 = crate::com32::STUB_BASE + 6 * 16;
        const COPY: u32 = crate::com32::SURFACE_STUB_BASE + 7 * 16;
        const RELEASE: u32 = crate::com32::SURFACE_STUB_BASE + 2 * 16;
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, CREATE, &[ROOT, DATA, DATA + 128, 0], 0x4134c0),
                0x4134c0 => {
                    assert_eq!(machine.regs[0], 0);
                    let id = machine.memory.read32(DATA + 128)?;
                    assert_eq!(id, CREATED);
                    call(machine, COPY, &[id, 0, 0, SOURCE, DATA + 256, 0x10], 0x434a30)
                }
                0x434a30 => call(machine, RELEASE, &[CREATED], 0x4349f4),
                0x4349f4 => call(machine, CREATE, &[ROOT, DATA, DATA + 128, 0], FINISH),
                FINISH => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected offscreen fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "offscreen fixture", &[]).unwrap();
        for (offset, value) in [(0, 124), (4, 7), (8, 480), (12, 640), (104, 0x4040),
            (256, 0), (260, 0), (264, 640), (268, 480)] {
            memory.write32(DATA + offset, value).unwrap();
        }
        let imports = crate::com32::imports().into_iter().chain(crate::com32::surface_imports()).collect();
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.memory.write32(ROOT, crate::com32::VTABLE).unwrap();
        machine.memory.write32(SOURCE, crate::com32::SURFACE_VTABLE).unwrap();
        machine.pc = CHECKPOINT;
        let mut resources = MediaResources::default();
        resources.set_identity_pool(2, Vec::new()).unwrap();
        let mut execution = RollbackExecution::new(machine, dispatch).unwrap()
            .with_media(BTreeMap::from([(ROOT, MediaObject::DrawRoot), (SOURCE, MediaObject::Surface)])).unwrap()
            .with_media_resources(resources).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.read32(DATA + 128).unwrap(), CREATED);
        assert_eq!(execution.read32(CREATED).unwrap(), crate::com32::SURFACE_VTABLE);
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
        let mut order = Vec::new();
        assert_eq!(execution.confirm_media(1, |request, _| {
            order.push(match request {
                Request::OnlineSurfaceCreate { object: CREATED, .. } => "create",
                Request::DrawSurfaceCopy { object: CREATED, source: SOURCE, .. } => "copy",
                Request::OnlineSurfaceRelease { object: CREATED } => "release",
                _ => panic!("Unexpected resource command: {request:?}"),
            });
            Ok(Reply::value(0))
        }).unwrap(), 4);
        assert_eq!(order, ["create", "copy", "release", "create"]);
    }

    #[test]
    fn source_save_wrapper_writes_and_restores_session_files() {
        use crate::online::character::{fixture, SessionCharacters};
        const CREATE: u32 = 0x20000330;
        const WRITE: u32 = 0x20000340;
        const CLOSE: u32 = 0x20000350;
        const READ: u32 = 0x20000360;
        const OPENED: u32 = 0x42350d;
        const WRITTEN: u32 = 0x423575;
        const CLOSED: u32 = 0x423590;
        const READ_OPENED: u32 = 0x4234df;
        const READ_DONE: u32 = 0x423545;
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, CREATE, &[DATA, 0x40000000, 2, 0, 2, 0x10000080, 0], OPENED),
                OPENED => {
                    let handle = machine.regs[0];
                    machine.memory.write32(DATA + 64, handle)?;
                    call(machine, WRITE, &[handle, DATA + 128, 512, DATA + 68, 0], WRITTEN)
                }
                WRITTEN => {
                    assert_eq!(machine.regs[0], 1);
                    let handle = machine.memory.read32(DATA + 64)?;
                    call(machine, CLOSE, &[handle], CLOSED)
                }
                CLOSED => call(machine, CREATE, &[DATA, 0x80000000, 1, 0, 3, 0x80, 0], READ_OPENED),
                READ_OPENED => call(machine, READ, &[machine.regs[0], DATA + 1024, 512, DATA + 72, 0], READ_DONE),
                READ_DONE => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected save fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "source save fixture", &[]).unwrap();
        memory.write(DATA, b".\\Data\\SaveData\\Replay.rep\0").unwrap();
        memory.write(DATA + 128, &[0xa5; 512]).unwrap();
        let imports = [(CREATE, "CreateFileA"), (WRITE, "WriteFile"), (CLOSE, "CloseHandle"), (READ, "ReadFile")]
            .into_iter().map(|(stub, name)| Import {
                stub, slot: 0, library: "KERNEL32.dll".into(), name: Some(name.into()), ordinal: None,
            }).collect();
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = CHECKPOINT;
        let mut execution = RollbackExecution::new(machine, dispatch).unwrap()
            .with_characters(SessionCharacters::new(vec![fixture(42, 7)]).unwrap()).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        {
            let guest = execution.process.machine.try_borrow_mut().unwrap();
            assert_eq!(guest.memory.read32(DATA + 68).unwrap(), 512);
            assert_eq!(guest.memory.read32(DATA + 72).unwrap(), 512);
            assert_eq!(guest.memory.read(DATA + 1024, 512).unwrap(), [0xa5; 512]);
        }
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
    }

    #[test]
    fn owner_progress_survives_confirmed_ticks_and_duplicate_local_slots() {
        use crate::online::character::{fixture,record_digest,SessionCharacters,FILE_BYTES};
        use crate::online::connection::CharacterOffer;
        use crate::online::tavern::TavernRoster;
        const FORMAT: u32=0x46fed7;
        const CREATE:u32=0x20000330;
        const WRITE:u32=0x20000340;
        const CLOSE:u32=0x20000350;
        const OPENED:u32=0x42350d;
        const WRITTEN:u32=0x423575;
        const CLOSED:u32=0x423590;
        fn dispatch(machine:&mut Machine)->Result<Flow> {
            match machine.pc {
                CHECKPOINT => {
                    machine.memory.write32(DATA+64,0)?;
                    Ok(Flow::Jump(INITIAL))
                }
                INITIAL => {
                    let owner=machine.memory.read32(DATA+64)?;
                    let original_sp=machine.regs[4];
                    machine.memory.write32(DATA+68,original_sp)?;
                    // 0044EB18 source writer frame, immediately before the
                    // checked formatter's three cdecl arguments and CALL.
                    let sp=original_sp-1760;
                    machine.regs[4]=sp;
                    machine.memory.write32(sp+1744,owner)?;
                    machine.memory.write32(sp+1748,14)?;
                    call(machine,FORMAT,&[DATA+128,DATA,15],0x44eb2c)
                }
                0x44eb2c => {
                    machine.regs[4]=machine.memory.read32(DATA+68)?;
                    let owner=machine.memory.read32(DATA+64)?;
                    let expected=format!(r".\Data\SaveData\chr_data{:02}.sav",owner*15+15);
                    assert_eq!(machine.memory.c_string(DATA+128,64)?,expected.as_bytes());
                    call(machine,CREATE,&[DATA+128,0x40000000,2,0,2,0x10000080,0],OPENED)
                }
                OPENED => {
                    let handle=machine.regs[0];let owner=machine.memory.read32(DATA+64)?;
                    machine.memory.write32(DATA+72,handle)?;
                    call(machine,WRITE,&[handle,DATA+512+owner*FILE_BYTES as u32,FILE_BYTES as u32,DATA+76,0],WRITTEN)
                }
                WRITTEN => {
                    assert_eq!(machine.regs[0],1);
                    let handle=machine.memory.read32(DATA+72)?;
                    call(machine,CLOSE,&[handle],CLOSED)
                }
                CLOSED => {
                    assert_eq!(machine.regs[0],1);
                    let next=machine.memory.read32(DATA+64)?+1;
                    if next<machine.memory.read32(DATA+80)? {
                        machine.memory.write32(DATA+64,next)?;Ok(Flow::Jump(INITIAL))
                    } else {machine.record_logic_update();Ok(Flow::Jump(CHECKPOINT))}
                }
                _=>Err("Unexpected owner progress fixture instruction".into())
            }
        }
        for players in [2usize,3] {
            let peers:Vec<_>=(0..players).map(|owner| format!("127.0.0.1:{}",24000+owner).parse().unwrap()).collect();
            let catalogs:Vec<Vec<CharacterOffer>>=(0..players).map(|owner| (1..=15).map(|save_slot| CharacterOffer {
                save_slot,bytes:fixture(owner as u32*100+u32::from(save_slot),9)}).collect()).collect();
            for local in 0..players {
                let mut memory=Memory::default();memory.map(DATA,8192,Permission::ReadWrite,"owner progress fixture",&[]).unwrap();
                memory.write(DATA,b".\\Data\\SaveData\\chr_data%02d.sav\0").unwrap();
                memory.write32(DATA+80,players as u32).unwrap();
                for owner in 0..players {
                    memory.write(DATA+512+owner as u32*FILE_BYTES as u32,&fixture(900+owner as u32,21)).unwrap();
                }
                let mut imports:Vec<_>=[(CREATE,"CreateFileA"),(WRITE,"WriteFile"),(CLOSE,"CloseHandle")].into_iter().map(|(stub,name)| Import{stub,slot:0,library:"KERNEL32.dll".into(),name:Some(name.into()),ordinal:None}).collect();
                imports.push(Import{stub:FORMAT,slot:0,library:"RBOCRT".into(),name:Some("FormatTitleBackground".into()),ordinal:None});
                let mut machine=Machine::from_image(memory,imports,b"",false).unwrap();machine.pc=CHECKPOINT;
                let roster=TavernRoster::new(peers.clone(),peers[local]).unwrap();
                let mut execution=RollbackExecution::new(machine,dispatch).unwrap()
                    .with_characters(SessionCharacters::with_owner_catalogs(&catalogs).unwrap()).unwrap()
                    .with_source_roster(roster).unwrap();
                let before=execution.capture(LIMIT).unwrap();
                execution.advance_tick(CHECKPOINT,64).unwrap();
                assert!(execution.take_confirmed_character_saves(0).unwrap().is_empty());
                let speculative=execution.capture(LIMIT).unwrap();
                execution.restore(&before).unwrap();
                execution.advance_tick(CHECKPOINT,64).unwrap();
                assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(),speculative.state_hash().unwrap());
                let changes=execution.take_confirmed_character_saves(1).unwrap();
                assert_eq!(changes.len(),1);
                assert_eq!((changes[0].owner,changes[0].slot),(local,15));
                assert_eq!(changes[0].previous,Some(record_digest(&catalogs[local][14].bytes).unwrap()));
                assert_eq!(record_digest(&changes[0].bytes).unwrap(),record_digest(&fixture(900+local as u32,21)).unwrap());
                execution.restore(&speculative).unwrap();
                assert!(execution.take_confirmed_character_saves(1).unwrap().is_empty());
                assert!(execution.restore(&before).is_err());
            }
        }
    }

    #[test]
    fn source_stencil_clear_replays_the_d16_hresult_and_confirms_it() {
        const DEVICE: u32 = crate::com32::OBJECT_BASE;
        const CLEAR: u32 = crate::com32::D3D_DEVICE_STUB + 10 * 16;
        const INVALID_CALL: u32 = 0x8876086c;
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, CLEAR, &[DEVICE, 0, 0, 4, 0, 0x3f800000, 0xff], 0x40f1d6),
                0x40f1d6 => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected stencil clear fixture instruction".into()),
            }
        }
        let mut machine = Machine::from_image(Memory::default(), crate::com32::d3d_device_imports(), b"", false).unwrap();
        machine.memory.write32(DEVICE, crate::com32::D3D_DEVICE_VTABLE).unwrap();
        machine.pc = CHECKPOINT;
        let mut execution = RollbackExecution::new(machine, dispatch).unwrap()
            .with_media(BTreeMap::from([(DEVICE, MediaObject::Device)])).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.process.machine.try_borrow_mut().unwrap().regs[0], INVALID_CALL);
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
        assert_eq!(execution.confirm_media(1, |request, _| {
            assert!(matches!(request, Request::Direct3DClear { flags: 4, stencil: 0xff, .. }));
            Ok(Reply::value(INVALID_CALL))
        }).unwrap(), 1);
    }

    #[test]
    fn source_device_caps_replay_from_checkpoint() {
        use crate::online::{media::MediaObject, resources::MediaResources};
        const DEVICE: u32 = crate::com32::OBJECT_BASE;
        const CAPS: u32 = crate::com32::D3D_DEVICE_STUB + 3 * 16;
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, CAPS, &[DEVICE, DATA], 0x40e2c1),
                0x40e2c1 => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected capability fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "caps fixture", &[]).unwrap();
        memory.write8(DATA + 236, 0x77).unwrap();
        let mut machine = Machine::from_image(memory, crate::com32::d3d_device_imports(), b"", false).unwrap();
        machine.memory.write32(DEVICE, crate::com32::D3D_DEVICE_VTABLE).unwrap();
        machine.pc = CHECKPOINT;
        let mut descriptor = [0u8; 236];
        descriptor[132..136].copy_from_slice(&4096u32.to_le_bytes());
        let mut resources = MediaResources::default();
        resources.insert_device_caps(DEVICE, descriptor).unwrap();
        let mut execution = RollbackExecution::new(machine, dispatch).unwrap()
            .with_media(BTreeMap::from([(DEVICE, MediaObject::Device)])).unwrap()
            .with_media_resources(resources).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        {
            let guest = execution.process.machine.try_borrow_mut().unwrap();
            assert_eq!(guest.memory.read(DATA, 236).unwrap(), descriptor);
            assert_eq!(guest.memory.read8(DATA + 236).unwrap(), 0x77);
            assert_eq!(guest.regs[0], 0);
        }
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
    }

    #[test]
    fn source_path_rename_replays_without_native_file_effects() {
        const RENAME: u32 = 0x20000040;
        fn path_dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, RENAME, &[DATA, DATA + 512], 0x46c830),
                0x46c830 => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected path fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "path fixture", &[]).unwrap();
        memory.write(DATA, b"Data.old\\synthetic.img\0").unwrap();
        memory.write(DATA + 512, b".fob\0").unwrap();
        memory.write8(DATA + 24, 0x77).unwrap();
        let imports = vec![Import { stub: RENAME, slot: 0, library: "SHLWAPI.dll".into(),
            name: Some("PathRenameExtensionA".into()), ordinal: None }];
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = CHECKPOINT;
        let mut execution = RollbackExecution::new(machine, path_dispatch).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        {
            let guest = execution.process.machine.try_borrow_mut().unwrap();
            assert_eq!(guest.memory.c_string(DATA, 260).unwrap(), b"Data.old\\synthetic.fob");
            assert_eq!(guest.memory.read8(DATA + 24).unwrap(), 0x77);
            assert_eq!(guest.regs[0], 1);
        }
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
    }

    #[test]
    fn virtual_calendar_crosses_leap_day_and_restores_both_time_services() {
        assert_eq!(
            advance_calendar([2024, 2, 3, 28, 23, 59, 59, 999], 1).unwrap(),
            [2024, 2, 4, 29, 0, 0, 0, 0],
        );
        assert_eq!(
            advance_calendar([2100, 2, 0, 28, 23, 59, 59, 999], 1).unwrap(),
            [2100, 3, 1, 1, 0, 0, 0, 0],
        );
        assert_eq!(
            advance_calendar([2026, 12, 4, 31, 23, 59, 59, 999], 1).unwrap(),
            [2027, 1, 5, 1, 0, 0, 0, 0],
        );
        assert!(advance_calendar([2025, 2, 0, 29, 0, 0, 0, 0], 0).is_err());
        assert_eq!(unix_seconds([1970, 1, 4, 1, 0, 0, 0, 0]).unwrap(), 0);
        assert_eq!(unix_seconds([2000, 1, 6, 1, 0, 0, 0, 0]).unwrap(), 946684800);
        assert_eq!(unix_seconds([2040, 1, 0, 1, 0, 0, 0, 0]).unwrap(), u32::MAX);

        const LOCAL_TIME: u32 = 0x20000470;
        const SYSTEM_TIME: u32 = 0x20000480;
        const TIME_ZONE: u32 = 0x20000490;
        fn calendar_dispatch(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, LOCAL_TIME, &[DATA], 0x4344b5),
                0x4344b5 => call(machine, SYSTEM_TIME, &[DATA + 16], 0x4344ba),
                0x4344ba => call(machine, TIME_ZONE, &[DATA + 32], 0x471498),
                0x471498 => {
                    assert_eq!(machine.regs[0], 2);
                    assert_eq!(machine.memory.read16(DATA + 32 + 154)?, 1);
                    assert_ne!(machine.memory.read32(DATA + 32 + 168)?, 0);
                    Ok(Flow::Jump(FINISH))
                }
                FINISH => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected calendar fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "calendar fixture", &[]).unwrap();
        let imports = [(LOCAL_TIME, "GetLocalTime"), (SYSTEM_TIME, "GetSystemTime"), (TIME_ZONE, "GetTimeZoneInformation")]
            .into_iter().map(|(stub, name)| Import {
                stub, slot: 0, library: "KERNEL32.dll".into(), name: Some(name.into()), ordinal: None,
            }).collect();
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = CHECKPOINT;
        let mut execution = RollbackExecution::new(machine, calendar_dispatch).unwrap();
        execution.kernel.clock.local_calendar = [2024, 2, 3, 28, 23, 59, 59, 992];
        execution.kernel.clock.utc_calendar = [2024, 2, 4, 29, 2, 59, 59, 992];
        execution.kernel.clock.timezone_status = 1;
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        let expected = [2024u16, 2, 4, 29, 0, 0, 0, 0, 2024, 2, 4, 29, 3, 0, 0, 0]
            .into_iter().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(execution.process.machine.try_borrow_mut().unwrap().memory.read(DATA, 32).unwrap(), expected);
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
    }

    #[test]
    fn source_presentation_geometry_is_deterministic_across_restore() {
        const CLIENT_TO_SCREEN: u32 = 0x200005e0;
        const GET_CLIENT_RECT: u32 = 0x20000850;
        const SET_RECT: u32 = 0x20000630;
        fn present(machine: &mut Machine) -> Result<Flow> {
            match machine.pc {
                CHECKPOINT => call(machine, CLIENT_TO_SCREEN, &[0x10004, DATA], 0x413e52),
                0x413e52 => call(machine, GET_CLIENT_RECT, &[0x10004, DATA + 8], 0x413e63),
                0x413e63 => call(machine, SET_RECT, &[DATA + 24, 0, 0, 640, 480], 0x413e8c),
                0x413e8c => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected geometry fixture instruction".into()),
            }
        }
        let mut memory = Memory::default();
        memory.map(DATA, 4096, Permission::ReadWrite, "presentation geometry fixture", &[]).unwrap();
        let imports = [
            (CLIENT_TO_SCREEN, "ClientToScreen"),
            (GET_CLIENT_RECT, "GetClientRect"),
            (SET_RECT, "SetRect"),
        ].into_iter().map(|(stub, name)| Import {
            stub, slot: 0, library: "USER32.dll".into(), name: Some(name.into()), ordinal: None,
        }).collect();
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = CHECKPOINT;
        let mut execution = RollbackExecution::new(machine, present).unwrap();
        let before = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        let expected = [0i32, 0, 0, 0, 640, 480, 0, 0, 640, 480]
            .into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>();
        {
            let machine = execution.process.machine.try_borrow_mut().unwrap();
            assert_eq!(machine.memory.read(DATA, expected.len()).unwrap(), expected);
            assert_eq!(machine.regs[0], 1);
        }
        let after = execution.capture(LIMIT).unwrap().state_hash().unwrap();
        execution.restore(&before).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert_eq!(execution.capture(LIMIT).unwrap().state_hash().unwrap(), after);
    }

    fn fixture() -> RollbackExecution {
        let mut memory = Memory::default();
        memory
            .map(
                DATA,
                4096,
                Permission::ReadWrite,
                "cooperative fixture",
                &[],
            )
            .unwrap();
        let imports = [
            (CREATE_EVENT, "CreateEventA"),
            (CREATE_THREAD, "CreateThread"),
            (WAIT, "WaitForSingleObject"),
            (SET, "SetEvent"),
            (SLEEP, "Sleep"),
            (TIME, "GetTickCount"),
        ]
        .into_iter()
        .map(|(stub, name)| Import {
            stub,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some(name.into()),
            ordinal: None,
        })
        .collect();
        let mut machine = Machine::from_image(memory, imports, b"", false).unwrap();
        machine.pc = INITIAL;
        RollbackExecution::new(machine, dispatch).unwrap()
    }

    fn step(execution: &mut RollbackExecution, signal: bool) {
        execution
            .prepare_input(|memory| memory.write32(DATA + 16, u32::from(signal)))
            .unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
    }

    #[test]
    fn cooperative_media_commit_is_ordered_and_irreversible_after_native_failure() {
        fn dispatch_media(machine: &mut Machine) -> Result<Flow> {
            machine.tick(machine.pc)?;
            match machine.pc {
                CHECKPOINT => call(
                    machine,
                    crate::com32::SOUND_BUFFER_STUB + 12 * 16,
                    &[crate::com32::OBJECT_BASE, 0, 0, 0],
                    FINISH,
                ),
                FINISH => {
                    machine.record_logic_update();
                    Ok(Flow::Jump(CHECKPOINT))
                }
                _ => Err("Unexpected media fixture PC".into()),
            }
        }
        let mut machine = Machine::from_image(
            Memory::default(),
            crate::com32::sound_buffer_imports(),
            b"",
            false,
        )
        .unwrap();
        machine.pc = CHECKPOINT;
        machine
            .memory
            .write32(crate::com32::OBJECT_BASE, crate::com32::SOUND_BUFFER_VTABLE)
            .unwrap();
        let mut execution = RollbackExecution::new(machine, dispatch_media)
            .unwrap()
            .with_media(BTreeMap::from([(
                crate::com32::OBJECT_BASE,
                MediaObject::SoundBuffer,
            )]))
            .unwrap();
        let initial = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        let one = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        let mut plays = 0;
        execution
            .confirm_media(1, |request, _| {
                assert!(matches!(request, Request::PlaySoundBufferOnce { .. }));
                plays += 1;
                Ok(Reply::value(0))
            })
            .unwrap();
        assert!(execution.restore(&initial).is_err());
        execution.restore(&one).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        execution
            .confirm_media(2, |_, _| {
                plays += 1;
                Ok(Reply::value(0))
            })
            .unwrap();
        assert_eq!(plays, 2);
        let two = execution.capture(LIMIT).unwrap();
        execution.advance_tick(CHECKPOINT, 32).unwrap();
        assert!(execution
            .confirm_media(3, |_, _| Err("native sink failed".into()))
            .is_err());
        assert!(execution.restore(&two).is_err());
    }

    #[test]
    fn rollback_restores_waiting_worker_fpu_stack_and_virtual_kernel() {
        let mut execution = fixture();
        step(&mut execution, false);
        let waiting = execution.capture(LIMIT).unwrap();
        assert_eq!(waiting.frame(), 1);
        assert_eq!(waiting.guest.worker_slots(), 1);
        assert!(matches!(
            waiting.workers[0]
                .as_ref()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .service
                .request,
            Request::WaitForSingle { .. }
        ));
        let waiting_digest = waiting.state_hash().unwrap();
        step(&mut execution, true);
        let sleeping = execution.capture(LIMIT).unwrap();
        assert!(matches!(
            sleeping.workers[0]
                .as_ref()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .service
                .request,
            Request::Sleep { .. }
        ));
        assert_eq!(
            sleeping.workers[0]
                .as_ref()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .deadline,
            Some(3)
        );
        let sleeping_digest = sleeping.state_hash().unwrap();
        for _ in 0..5 {
            step(&mut execution, false);
        }
        assert!(execution.workers[0].is_none());
        assert_eq!(execution.kernel.threads.get(&THREAD_BASE), Some(&Some(42)));
        assert_eq!(execution.read32(DATA + 28).unwrap(), 0x41200000);
        let expected = execution.capture(LIMIT).unwrap().state_hash().unwrap();

        // Restore an exited worker's old TEB/stack, held FPU value and wait.
        execution.restore(&sleeping).unwrap();
        assert_eq!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            sleeping_digest
        );
        for _ in 0..5 {
            step(&mut execution, false);
        }
        assert_eq!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            expected
        );

        execution.restore(&waiting).unwrap();
        assert_eq!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            waiting_digest
        );
        for _ in 0..6 {
            step(&mut execution, false);
        }
        assert!(execution.workers[0].is_some());
        assert_ne!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            expected
        );
        execution.restore(&waiting).unwrap();
        step(&mut execution, true);
        for _ in 0..5 {
            step(&mut execution, false);
        }
        assert_eq!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            expected
        );
    }

    #[test]
    fn cooperative_snapshot_timing_with_waiting_worker() {
        let mut execution = fixture();
        step(&mut execution, false);
        let baseline = execution.capture(LIMIT).unwrap();
        let digest = baseline.state_hash().unwrap();
        for dirty_pages in [64usize, 256] {
            let mut capture_ms = Vec::new();
            let mut restore_ms = Vec::new();
            let mut payload = 0;
            for run in 1..=24u32 {
                execution
                    .prepare_input(|memory| {
                        for page in 0..dirty_pages {
                            memory.write32(
                                crate::machine::HEAP_BASE + ((page * 257 % 16384) * 4096) as u32,
                                run,
                            )?;
                        }
                        Ok(())
                    })
                    .unwrap();
                let started = Instant::now();
                let snapshot = execution.capture(LIMIT).unwrap();
                capture_ms.push(started.elapsed().as_secs_f64() * 1000.);
                payload = snapshot.copied_memory().bytes;
                let started = Instant::now();
                execution.restore(&baseline).unwrap();
                restore_ms.push(started.elapsed().as_secs_f64() * 1000.);
            }
            capture_ms.sort_by(f64::total_cmp);
            restore_ms.sort_by(f64::total_cmp);
            eprintln!("live-contract snapshot workers=1 dirty_pages={dirty_pages} bytes={payload} capture_p95_ms={:.3} restore_p95_ms={:.3}",
                capture_ms[22], restore_ms[22]);
        }
        assert_eq!(
            execution.capture(LIMIT).unwrap().state_hash().unwrap(),
            digest
        );
    }

    #[test]
    fn virtual_events_and_timeouts_follow_deterministic_wait_order() {
        let mut kernel = Kernel::default();
        kernel.events.insert(
            EVENT_BASE,
            Event {
                manual: false,
                signaled: true,
            },
        );
        kernel.events.insert(
            EVENT_BASE + 1,
            Event {
                manual: true,
                signaled: false,
            },
        );
        assert!(matches!(
            kernel.wait(&[EVENT_BASE, EVENT_BASE + 1], true, None),
            Resolution::Blocked
        ));
        assert!(kernel.events[&EVENT_BASE].signaled);
        kernel.events.get_mut(&(EVENT_BASE + 1)).unwrap().signaled = true;
        assert!(
            matches!(kernel.wait(&[EVENT_BASE, EVENT_BASE + 1], true, None), Resolution::Ready(reply) if reply.value == 0)
        );
        assert!(!kernel.events[&EVENT_BASE].signaled);
        assert!(kernel.events[&(EVENT_BASE + 1)].signaled);
        let deadline = kernel.deadline(10);
        kernel.frame = 1;
        assert!(matches!(
            kernel.wait(&[EVENT_BASE], false, deadline),
            Resolution::Blocked
        ));
        kernel.frame = 2;
        assert!(
            matches!(kernel.wait(&[EVENT_BASE], false, deadline), Resolution::Ready(reply) if reply.value == WAIT_TIMEOUT)
        );
        kernel.frame = 120;
        assert_eq!(kernel.milliseconds(), 1000);
    }

    #[test]
    fn paced_cooperative_peers_recover_remote_input_and_worker_state() {
        use crate::online::{pacing::OnlinePacer, tavern::TavernRoster};
        use ggrs::{Message, NonBlockingSocket, SessionState};
        use std::{
            cell::{Cell, RefCell},
            rc::Rc,
            time::Duration,
        };
        type Queues = Rc<RefCell<BTreeMap<SocketAddr, Vec<(SocketAddr, Message)>>>>;
        struct Socket {
            address: SocketAddr,
            queues: Queues,
            hold: Rc<Cell<bool>>,
        }
        impl NonBlockingSocket<SocketAddr> for Socket {
            fn send_to(&mut self, message: &Message, destination: &SocketAddr) {
                self.queues
                    .borrow_mut()
                    .entry(*destination)
                    .or_default()
                    .push((self.address, message.clone()));
            }
            fn receive_all_messages(&mut self) -> Vec<(SocketAddr, Message)> {
                if self.hold.get() {
                    Vec::new()
                } else {
                    self.queues
                        .borrow_mut()
                        .remove(&self.address)
                        .unwrap_or_default()
                }
            }
        }

        for players in [2, 3] {
            let addresses: Vec<SocketAddr> = (0..players)
                .map(|slot| format!("127.0.0.1:{}", 46000 + slot).parse().unwrap())
                .collect();
            let queues = Queues::default();
            let hold = Rc::new(Cell::new(false));
            let mut peers = Vec::new();
            for &address in &addresses {
                let roster = TavernRoster::new(addresses.clone(), address).unwrap();
                let socket = Socket {
                    address,
                    queues: queues.clone(),
                    hold: hold.clone(),
                };
                let session = roster
                    .cooperative_builder(crate::online::RollbackTiming::STANDARD)
                    .unwrap()
                    .start_p2p_session(socket)
                    .unwrap();
                let mut execution = fixture();
                execution.capture(LIMIT).unwrap(); // full baseline outside the clock
                peers.push((session, execution, OnlinePacer::default()));
            }
            for _ in 0..100 {
                for (session, _, _) in &mut peers {
                    session.poll_remote_clients();
                }
                if peers
                    .iter()
                    .all(|(session, _, _)| session.current_state() == SessionState::Running)
                {
                    break;
                }
            }
            assert!(peers
                .iter()
                .all(|(session, _, _)| session.current_state() == SessionState::Running));
            let start = Instant::now();
            let mut replayed = 0;
            while start.elapsed() < Duration::from_secs(4) {
                let elapsed = start.elapsed();
                hold.set((Duration::from_millis(10)..Duration::from_millis(50)).contains(&elapsed));
                for (slot, (session, execution, pacer)) in peers.iter_mut().enumerate() {
                    let frame = execution.frame() as ggrs::Frame;
                    pacer
                        .pump_requests(
                            session,
                            frame,
                            slot,
                            start.elapsed(),
                            120,
                            |frame| u16::from(frame == 1 && slot == 1),
                            |requests, expected| {
                                execution.apply_requests(
                                    requests,
                                    expected,
                                    CHECKPOINT,
                                    32,
                                    LIMIT,
                                    players,
                                    false,
                                    |memory, inputs| {
                                        memory.write32(
                                            DATA + 16,
                                            u32::from(inputs.iter().any(|&input| input != 0)),
                                        )
                                    },
                                )
                            },
                            |batch| replayed += batch.work.replayed_updates,
                        )
                        .unwrap();
                }
                if peers.iter().all(|(session, _, pacer)| {
                    pacer.stats().completed == 120 && session.confirmed_frame() >= 119
                }) {
                    break;
                }
                std::thread::sleep(Duration::from_micros(500));
            }
            let elapsed = start.elapsed();
            assert!(replayed > 0);
            let mut reference = fixture();
            for frame in 0..120 {
                step(&mut reference, frame == 3);
            }
            let expected = reference.capture(LIMIT).unwrap().state_hash().unwrap();
            for (_, execution, pacer) in &mut peers {
                assert_eq!(pacer.stats().completed, 120);
                assert_eq!(pacer.stats().pending, 0);
                assert_eq!(
                    execution.capture(LIMIT).unwrap().state_hash().unwrap(),
                    expected
                );
                assert_eq!(execution.kernel.threads.get(&THREAD_BASE), Some(&Some(42)));
            }
            eprintln!("cooperative paced peers={players} ticks=120 elapsed_ms={:.3} replayed={replayed} match=true", elapsed.as_secs_f64()*1000.);
        }
    }

    #[test]
    fn ggrs_reexecutes_a_guest_with_waiting_and_retired_workers() {
        for players in [2, 3] {
            let mut execution = fixture();
            let mut session = crate::online::session_builder_for::<CooperativeConfig>(
                players,
                crate::online::RollbackTiming::STANDARD,
            )
            .unwrap()
            .with_check_distance(2)
            .start_synctest_session()
            .unwrap();
            let mut replayed = 0;
            for frame in 0..8 {
                for slot in 0..players {
                    session
                        .add_local_input(slot, u16::from(frame == 0 && slot == 1))
                        .unwrap();
                }
                let requests = session.advance_frame().unwrap();
                let work = execution
                    .apply_requests(
                        requests,
                        session.current_frame(),
                        CHECKPOINT,
                        32,
                        LIMIT,
                        players,
                        true,
                        |memory, inputs| {
                            memory.write32(
                                DATA + 16,
                                u32::from(inputs.iter().any(|&input| input != 0)),
                            )
                        },
                    )
                    .unwrap();
                replayed += work.replayed_updates;
            }
            assert_eq!(execution.frame(), 8);
            assert!(replayed > 0);
            assert!(execution.workers[0].is_none());
            assert_eq!(execution.kernel.threads.get(&THREAD_BASE), Some(&Some(42)));
        }
    }
}
