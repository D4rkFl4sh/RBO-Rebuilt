//! Experimental native thread ownership over bounded AOT contexts.
//! Source CreateThread and leased PCM buffers; thread mappings retire on entry exit.
use rbo_runtime::{
    machine::Suspension,
    threads::{Context, Process},
    Host, Result,
};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    ptr,
    sync::{atomic::{AtomicBool, AtomicU8, Ordering}, Arc, Mutex},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError},
    System::Threading::{CreateThread, GetExitCodeThread, WaitForSingleObject},
};
pub struct ThreadServiceRecord {
    pub request: rbo_runtime::Request,
    pub value: u32,
    pub writes: Vec<(u32, Vec<u8>)>,
    pub last_error: Option<u32>,
}
pub struct ThreadTrace {
    pub initial: rbo_runtime::threads::ContextSnapshot,
    pub calls: Vec<ThreadServiceRecord>,
    pub exit_code: Option<u32>,
    pub error: Option<String>,
}
type DiagnosticTrace = Arc<Mutex<ThreadTrace>>;
use rbo_runtime::threads::rollback::{ParkedContext,ThreadHandoff};
const RUNNING:u8=0;
const PARK_REQUESTED:u8=1;
const HANDOFF_COMMITTED:u8=2;
type ParkedState=Arc<Mutex<Option<ParkedContext>>>;

fn record(
    trace: &Option<DiagnosticTrace>,
    request: &rbo_runtime::Request,
    reply: &rbo_runtime::services::Reply,
) -> Result<()> {
    if let Some(trace) = trace {
        let mut trace = trace.lock().map_err(|_| "Poisoned thread diagnostic")?;
        if trace.calls.len() >= 1024 {
            return Err("Thread diagnostic record budget exhausted".into());
        }
        trace.calls.push(ThreadServiceRecord {
            request: request.clone(),
            value: reply.value,
            writes: reply
                .writes
                .iter()
                .map(|w| (w.address, w.bytes.clone()))
                .collect(),
            last_error: reply.last_error,
        });
    }
    Ok(())
}
struct Entry {
    trace: Option<DiagnosticTrace>,
    slot: u32,
    process: Arc<Process>,
    context: Context,
    stopping: Arc<AtomicBool>,
    host: Box<dyn Host + Send>,
    outcome: Arc<Mutex<Option<Result<u32>>>>,
    gate: Arc<AtomicU8>,
    parked: ParkedState,
    transferred: bool,
}
impl Drop for Entry {
    fn drop(&mut self) {
        if self.transferred { return; }
        if let Err(error) = self.process.retire_context_slot(self.slot) {
            if let Ok(mut result) = self.outcome.lock() {
                *result = Some(Err(error));
            }
        }
    }
}
struct Thread {
    trace: Option<DiagnosticTrace>,
    pointer: usize,
    outcome: Arc<Mutex<Option<Result<u32>>>>,
    parked: ParkedState,
}
pub enum CreateOutcome {
    Created { token: u32, id: u32 },
    Failed { error: u32 },
}
#[derive(Default)]
pub struct NativeThreads {
    threads: BTreeMap<u32, Thread>,
    next: u32,
    diagnostic: bool,
    completed: Vec<DiagnosticTrace>,
    retired: Vec<usize>,
    stopping: Arc<AtomicBool>,
    gate: Arc<AtomicU8>,
}
// Preserve the guest timeout and wait-all behavior while letting shutdown
// interrupt a worker blocked in an infinite Win32 wait.
enum WorkerCall { Reply(rbo_runtime::services::Reply), Shutdown, ForwardWait(u32) }
fn park_entry(entry: &mut Entry, pending: Option<rbo_runtime::machine::PendingService>, remaining: Option<u32>) -> Result<bool> {
    if entry.gate.load(Ordering::Acquire) != PARK_REQUESTED { return Ok(false); }
    *entry.parked.lock().map_err(|_| "Poisoned parked worker")? = Some(ParkedContext { context: entry.context.clone(), pending, remaining_wait_ms: remaining });
    while entry.gate.load(Ordering::Acquire) == PARK_REQUESTED && !entry.stopping.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
    }
    let committed = entry.gate.load(Ordering::Acquire) == HANDOFF_COMMITTED;
    if committed { entry.transferred = true; }
    else { entry.parked.lock().map_err(|_| "Poisoned parked worker")?.take(); }
    Ok(committed)
}

fn invoke_worker(entry: &mut Entry, request: &rbo_runtime::Request, remaining: Option<u32>) -> Result<WorkerCall> {
    use rbo_runtime::Request;
    let timeout = match request {
        Request::WaitForSingle { milliseconds, .. } | Request::WaitForMultiple { milliseconds, .. } => remaining.unwrap_or(*milliseconds),
        _ => return entry.host.invoke(request).map(WorkerCall::Reply),
    };
    if remaining.is_none() && timeout<=25 && entry.gate.load(Ordering::Acquire)==RUNNING {return entry.host.invoke(request).map(WorkerCall::Reply);}
    let deadline = (timeout != u32::MAX).then(|| Instant::now() + Duration::from_millis(timeout.into()));
    let mut request = request.clone();
    loop {
        if entry.stopping.load(Ordering::Acquire) { return Ok(WorkerCall::Shutdown); }
        let left = deadline.map_or(u32::MAX, |end| end.saturating_duration_since(Instant::now()).as_nanos().div_ceil(1_000_000).min(u32::MAX as u128) as u32);
        if entry.gate.load(Ordering::Acquire) == PARK_REQUESTED { return Ok(WorkerCall::ForwardWait(left)); }
        let milliseconds = left.min(25);
        match &mut request {
            Request::WaitForSingle { milliseconds: limit, .. } | Request::WaitForMultiple { milliseconds: limit, .. } => *limit = milliseconds,
            _ => unreachable!(),
        }
        let reply = entry.host.invoke(&request)?;
        if reply.value != 258 || deadline.is_some_and(|end| Instant::now() >= end) { return Ok(WorkerCall::Reply(reply)); }
    }
}

unsafe extern "system" fn start(pointer: *mut c_void) -> u32 {
    // SAFETY: CreateThread receives one Box ownership; callback executes once.
    let mut entry = unsafe { Box::from_raw(pointer as *mut Entry) };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
        while !entry.stopping.load(Ordering::Acquire) {
            if park_entry(&mut entry,None,None)? { return Ok(0); }
            match entry.process.advance(&mut entry.context)? {
                Suspension::Yielded => std::thread::yield_now(),
                Suspension::Stopped => return Ok(entry.context.result()),
                Suspension::Service(pending) => {
                    if let rbo_runtime::Request::ExitThread { code } = pending.request {
                        record(
                            &entry.trace,
                            &pending.request,
                            &rbo_runtime::services::Reply::value(code),
                        )?;
                        return Ok(code);
                    }
                    let mut remaining = None;
                    let reply = loop {
                        match invoke_worker(&mut entry, &pending.request, remaining)? {
                            WorkerCall::Reply(reply) => break Some(reply),
                            WorkerCall::Shutdown => break None,
                            WorkerCall::ForwardWait(left) => {
                                if park_entry(&mut entry,Some(pending.clone()),Some(left))? { return Ok(0); }
                                remaining = Some(left);
                            }
                        }
                    };
                    let Some(reply) = reply else { break };
                    if entry.stopping.load(Ordering::Acquire) { break; }
                    record(&entry.trace, &pending.request, &reply)?;
                    entry.process.complete(&mut entry.context, pending, reply)?;
                }
            }
        }
        entry.host.worker_failed("Session shutdown");
        Ok(0)
    }))
    .unwrap_or_else(|_| Err("Panic in native AOT thread".into()));
    if let Err(message)=&result {
        eprintln!("AOT worker failed: {message}");
        entry.host.worker_failed(message);
    }
    if entry.transferred { return 0; }
    let code = result.as_ref().copied().unwrap_or(0xc0000001);
    if let Some(trace) = &entry.trace {
        if let Ok(mut trace) = trace.lock() {
            trace.exit_code = Some(code);
            trace.error = result.as_ref().err().cloned();
        }
    }
    if let Ok(mut outcome) = entry.outcome.lock() {
        *outcome = Some(result);
    }
    code
}
impl NativeThreads {
    pub(crate) fn has_native_contexts(&self) -> bool {
        !self.threads.is_empty() || !self.retired.is_empty()
    }
    /// Pause native guest workers cooperatively. No SuspendThread or copied
    /// OS stack is involved. A cancelled handoff resumes the same pending wait.
    pub fn park_for_rollback(&mut self, timeout: Duration) -> Result<ThreadHandoff> {
        self.reap_retired();
        if !self.retired.is_empty() || self.stopping.load(Ordering::Acquire) || self.gate.load(Ordering::Acquire)!=RUNNING {
            return Err("Native worker registry cannot enter rollback handoff".into());
        }
        let deadline=Instant::now()+timeout;
        // Let every cancelled previous pause clear its published context.
        loop {
            let mut clear=true;
            for thread in self.threads.values() { clear &= thread.parked.lock().map_err(|_|"Poisoned parked worker")?.is_none(); }
            if clear { break; }
            if Instant::now()>=deadline { return Err("Previous native worker pause has not resumed".into()); }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.gate.store(PARK_REQUESTED,Ordering::Release);
        let result=(|| {
            loop {
                if let Some(handoff)=self.parked_snapshot()? { return Ok(handoff); }
                if Instant::now()>=deadline { return Err("Native worker did not reach a transferable boundary".into()); }
                std::thread::sleep(Duration::from_millis(1));
            }
        })();
        if result.is_err() { self.cancel_rollback_park(); }
        result
    }
    fn parked_snapshot(&self)->Result<Option<ThreadHandoff>> {
        let mut handoff=ThreadHandoff{next_thread:self.next,..Default::default()};
        for (&token,thread) in &self.threads {
            if let Some(context)=thread.parked.lock().map_err(|_|"Poisoned parked worker")?.as_ref() {
                handoff.active.push((token,context.clone()));
            } else if unsafe {WaitForSingleObject(thread.pointer as _,0)}==0 {
                handoff.completed.push((token,self.exit_code(token)?));
            } else { return Ok(None); }
        }
        Ok(Some(handoff))
    }
    pub(crate) fn is_parked_for_rollback(&self) -> bool { self.gate.load(Ordering::Acquire)==PARK_REQUESTED && self.parked_snapshot().ok().flatten().is_some() }
    pub fn cancel_rollback_park(&self) {
        let _=self.gate.compare_exchange(PARK_REQUESTED,RUNNING,Ordering::AcqRel,Ordering::Acquire);
    }
    /// Commit only after the caller has checked the parked guest/resource
    /// boundary. OS entries exit without retiring the transferred VM slots.
    pub fn commit_rollback_park(&mut self, timeout: Duration) -> Result<ThreadHandoff> {
        if self.gate.load(Ordering::Acquire)!=PARK_REQUESTED { return Err("Native workers are not parked".into()); }
        let handoff=self.parked_snapshot()?.ok_or("Native worker park incomplete")?;
        self.gate.store(HANDOFF_COMMITTED,Ordering::Release);
        let deadline=Instant::now()+timeout;
        for thread in self.threads.values() {
            let remaining=deadline.saturating_duration_since(Instant::now()).as_millis().min(u32::MAX as u128) as u32;
            if unsafe {WaitForSingleObject(thread.pointer as _,remaining)}!=0 { return Err("Native worker handoff did not exit its OS entry".into()); }
        }
        for (_,thread) in std::mem::take(&mut self.threads) { unsafe {CloseHandle(thread.pointer as _); } }
        Ok(handoff)
    }

    pub fn enable_diagnostics(&mut self) -> Result<()> {
        if !self.threads.is_empty() {
            return Err("Enable thread diagnostics before creation".into());
        }
        self.diagnostic = true;
        Ok(())
    }
    pub fn take_completed_traces(&mut self) -> Result<Vec<ThreadTrace>> {
        std::mem::take(&mut self.completed)
            .into_iter()
            .map(|t| {
                Arc::try_unwrap(t)
                    .map_err(|_| "Diagnostic worker is still alive".to_string())?
                    .into_inner()
                    .map_err(|_| "Poisoned completed thread trace".to_string())
            })
            .collect()
    }
    pub fn owns(&self, token: u32) -> bool {
        self.threads.contains_key(&token)
    }
    pub fn create(
        &mut self,
        process: Arc<Process>,
        context: Context,
        host: Box<dyn Host + Send>,
    ) -> Result<(u32, u32)> {
        match self.create_api(process, context, host)? {
            CreateOutcome::Created { token, id } => Ok((token, id)),
            CreateOutcome::Failed { error } => Err(format!("CreateThread failed: {error}")),
        }
    }
    pub fn create_api(
        &mut self,
        process: Arc<Process>,
        context: Context,
        host: Box<dyn Host + Send>,
    ) -> Result<CreateOutcome> {
        self.reap_retired();
        let slot = context.slot()?;
        if self.gate.load(Ordering::Acquire) != RUNNING { process.retire_context_slot(slot)?; return Err("Native worker creation during rollback handoff".into()); }
        if self.threads.len() >= 16 || self.next >= 0x1000000 {
            process.retire_context_slot(slot)?;
            return Ok(CreateOutcome::Failed { error: 8 });
        }
        let token = 0x19000000 + self.next;
        self.next += 1;
        let outcome = Arc::new(Mutex::new(None));
        let trace = if self.diagnostic {
            Some(Arc::new(Mutex::new(ThreadTrace {
                initial: context.diagnostic_snapshot(),
                calls: vec![],
                exit_code: None,
                error: None,
            })))
        } else {
            None
        };
        let parked = Arc::new(Mutex::new(None));
        let entry = Box::new(Entry {
            trace: trace.clone(),
            slot,
            process,
            context,
            stopping: self.stopping.clone(),
            host,
            outcome: outcome.clone(),
            gate:self.gate.clone(),
            parked:parked.clone(),
            transferred:false,
        });
        let pointer = Box::into_raw(entry);
        let mut id = 0;
        // Native default stack, no security attributes, immediate start only.
        let handle =
            unsafe { CreateThread(ptr::null(), 0, Some(start), pointer.cast(), 0, &mut id) };
        if handle.is_null() {
            // Preserve the OS error before any cleanup/Drop can call Win32.
            let error = unsafe { GetLastError() };
            unsafe {
                drop(Box::from_raw(pointer));
            }
            return Ok(CreateOutcome::Failed { error });
        }
        self.threads.insert(
            token,
            Thread {
                trace,
                pointer: handle as usize,
                outcome,
                parked,
            },
        );
        Ok(CreateOutcome::Created { token, id })
    }
    pub fn exit_code(&self, token: u32) -> Result<u32> {
        let thread = self
            .threads
            .get(&token)
            .ok_or("Unknown/released native AOT thread")?;
        let mut code = 0;
        if unsafe { GetExitCodeThread(thread.pointer as _, &mut code) } == 0 {
            return Err(format!("GetExitCodeThread failed: {}", unsafe {
                GetLastError()
            }));
        }
        if let Some(Err(error)) = &*thread
            .outcome
            .lock()
            .map_err(|_| "Poisoned thread outcome")?
        {
            return Err(error.clone());
        }
        Ok(code)
    }
    pub fn wait(&self, token: u32, milliseconds: u32) -> Result<u32> {
        let thread = self
            .threads
            .get(&token)
            .ok_or("Unknown/released native AOT thread")?;
        let result = unsafe { WaitForSingleObject(thread.pointer as _, milliseconds) };
        if result == u32::MAX {
            return Err(format!("Thread wait failed: {}", unsafe { GetLastError() }));
        }
        if result == 0 {
            self.exit_code(token)?;
        }
        Ok(result)
    }
    pub fn close(&mut self, token: u32) -> Result<()> {
        let thread = self
            .threads
            .remove(&token)
            .ok_or("Unknown/released native AOT thread")?;
        // Release the guest token immediately but retain the OS handle
        // until the worker has released its VM and audio leases.
        self.retired.push(thread.pointer);
        self.reap_retired();
        if let Some(trace) = thread.trace {
            self.completed.push(trace);
        }
        Ok(())
    }

    fn reap_retired(&mut self) {
        self.retired.retain(|&handle| {
            if unsafe { WaitForSingleObject(handle as _, 0) } == 0 {
                unsafe { CloseHandle(handle as _) };
                false
            } else {
                true
            }
        });
    }

    pub(crate) fn shutdown(&mut self) -> Result<()> {
        self.stopping.store(true, Ordering::Release);
        self.cancel_rollback_park();
        let deadline = Instant::now() + Duration::from_secs(2);
        for handle in self.threads.values().map(|thread| thread.pointer).chain(self.retired.iter().copied()) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if unsafe { WaitForSingleObject(handle as _, remaining.as_millis() as u32) } != 0 {
                return Err("Timed out releasing a native x86 worker during shutdown".into());
            }
        }
        self.reap_retired();
        Ok(())
    }
}
impl Drop for NativeThreads {
    fn drop(&mut self) {
        self.cancel_rollback_park();
        for handle in self.threads.values().map(|thread| thread.pointer).chain(self.retired.iter().copied()) {
            unsafe { CloseHandle(handle as _) };
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rbo_runtime::{Flow, Machine, Memory};
    #[test]
    fn worker_error_notifies_host_once_and_preserves_original_failure() {
        struct FailingHost(Arc<std::sync::atomic::AtomicUsize>);
        impl Host for FailingHost {
            fn invoke(&mut self,_:&rbo_runtime::Request)->Result<rbo_runtime::services::Reply>{Err("Unexpected service".into())}
            fn worker_failed(&mut self,message:&str){assert!(message.contains("synthetic decoder failure"));self.0.fetch_add(1,std::sync::atomic::Ordering::SeqCst);}
        }
        fn fail(_:&mut Machine)->Result<Flow>{Err("synthetic decoder failure".into())}
        let process=Arc::new(Process::new(Machine::from_image(Memory::default(),vec![],b"",false).unwrap(),fail));
        let count=Arc::new(std::sync::atomic::AtomicUsize::new(0));let context=process.create_context_auto(0x401000,0).unwrap();let mut threads=NativeThreads::default();
        let (token,_)=threads.create(process,context,Box::new(FailingHost(count.clone()))).unwrap();
        assert!(threads.wait(token,2000).unwrap_err().contains("synthetic decoder failure"));assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),1);threads.close(token).unwrap();
    }
    fn worker(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        if m.pc != 0x401000 {
            return Err("Unregistered thread target".into());
        }
        m.regs[0] = m.memory.read32(m.regs[4] + 4)?;
        Ok(Flow::Return(4))
    }
    #[test]
    fn native_thread_runs_aot_context_and_reports_exact_exit_and_lifetime() {
        let process = Arc::new(Process::new(
            Machine::from_image(Memory::default(), vec![], b"", false).unwrap(),
            worker,
        ));
        let context = process.create_context(0, 0x401000, 0x81234567).unwrap();
        let mut threads = NativeThreads::default();
        let (token, id) = threads
            .create(
                process,
                context,
                Box::new(crate::NativeHost::new(None).unwrap()),
            )
            .unwrap();
        assert_ne!(id, 0);
        assert_eq!(threads.wait(token, 1000).unwrap(), 0);
        assert_eq!(threads.exit_code(token).unwrap(), 0x81234567);
        threads.close(token).unwrap();
        assert!(threads.exit_code(token).is_err());
        assert!(threads.close(token).is_err());
    }
    #[test]
    fn creation_budget_returns_api_failure_and_retires_unstarted_context() {
        let process = Arc::new(Process::new(
            Machine::from_image(Memory::default(), vec![], b"", false).unwrap(),
            worker,
        ));
        let baseline = process.shared_machine().borrow().memory.mapped_bytes();
        let mut threads = NativeThreads::default();
        threads.next = 0x1000000;
        let context = process.create_context_auto(0x401000, 0).unwrap();
        assert!(matches!(
            threads
                .create_api(
                    process.clone(),
                    context,
                    Box::new(crate::NativeHost::new(None).unwrap())
                )
                .unwrap(),
            CreateOutcome::Failed { error: 8 }
        ));
        assert_eq!(
            process.shared_machine().borrow().memory.mapped_bytes(),
            baseline
        );
        assert!(threads.threads.is_empty());
    }
    #[test]
    fn more_than_sixteen_sequential_workers_reuse_slots_without_stale_memory() {
        let process = Arc::new(Process::new(
            Machine::from_image(Memory::default(), vec![], b"", false).unwrap(),
            worker,
        ));
        let baseline = process.shared_machine().borrow().memory.mapped_bytes();
        let mut threads = NativeThreads::default();
        for i in 0..50 {
            let context = process.create_context_auto(0x401000, i).unwrap();
            assert_eq!(context.slot().unwrap(), 0);
            let (token, _) = threads
                .create(
                    process.clone(),
                    context,
                    Box::new(crate::NativeHost::new(None).unwrap()),
                )
                .unwrap();
            assert_eq!(threads.wait(token, 1000).unwrap(), 0);
            assert_eq!(threads.exit_code(token).unwrap(), i);
            threads.close(token).unwrap();
            let shared = process.shared_machine();
            let m = shared.borrow();
            assert_eq!(m.memory.mapped_bytes(), baseline);
            assert!(m.memory.read32(0x6000f000).is_err());
            assert!(m.memory.read32(0x68000000).is_err());
        }
    }
    #[test]
    fn untranslated_thread_target_surfaces_error_instead_of_success() {
        let process = Arc::new(Process::new(
            Machine::from_image(Memory::default(), vec![], b"", false).unwrap(),
            worker,
        ));
        let context = process.create_context(0, 0xdeadbeef, 0).unwrap();
        let mut threads = NativeThreads::default();
        let (token, _) = threads
            .create(
                process,
                context,
                Box::new(crate::NativeHost::new(None).unwrap()),
            )
            .unwrap();
        assert!(threads.wait(token, 1000).is_err());
        assert!(threads.exit_code(token).is_err());
        threads.close(token).unwrap();
    }
    fn waiting_worker(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        match m.pc {
            0x402000 => {
                let event = m.memory.read32(m.regs[4] + 4)?;
                m.push32(5000)?;
                m.push32(event)?;
                Ok(Flow::Call {
                    target: 0x20000000,
                    return_to: 0x402010,
                })
            }
            0x402010 => Ok(Flow::Return(4)),
            _ => Err("Unknown wait worker".into()),
        }
    }
    #[test]
    fn native_waiting_worker_handoff_restores_original_context_and_event() {
        use rbo_runtime::{image::Import,shared::SharedMachine,Request,threads::rollback::{RollbackExecution,ClockOrigin}};
        fn dispatch(machine:&mut Machine)->Result<Flow>{
            if matches!(machine.pc,0x401000|0x401004){machine.record_logic_update();return Ok(Flow::Jump(0x401004));}
            waiting_worker(machine)
        }
        let mut host=crate::NativeHost::new(None).unwrap();
        let event=host.invoke(&Request::CreateEvent{manual_reset:false,initial_state:false,name:None}).unwrap().value;
        let imports=vec![Import{stub:0x20000000,slot:0,library:"KERNEL32.dll".into(),name:Some("WaitForSingleObject".into()),ordinal:None}];
        let mut resident=Machine::from_image(Memory::default(),imports,b"",false).unwrap();resident.pc=0x401000;
        let machine=SharedMachine::new(resident);
        let process=Arc::new(Process::from_shared(machine.clone(),dispatch));let context=process.create_context(0,0x402000,event).unwrap();
        let worker_host=host.experimental_thread_host().unwrap();
        let mut threads=NativeThreads::default();
        let (token,_)=threads.create(process,context,Box::new(worker_host)).unwrap();
        // Wait until the native guest has reached its source wait call.
        std::thread::sleep(Duration::from_millis(30));
        let parked=threads.park_for_rollback(Duration::from_secs(2)).unwrap();assert_eq!(parked.active.len(),1);assert_eq!(parked.active[0].0,token);
        assert!(parked.active[0].1.pending.is_some());
        threads.cancel_rollback_park();
        let parked=threads.park_for_rollback(Duration::from_secs(2)).unwrap();assert_eq!(parked.active.len(),1);
        host.invoke(&Request::SetEvent{handle:event}).unwrap();
        let events=host.snapshot_online_events().unwrap();assert!(events.events.iter().any(|e|e.0==event&&e.2));
        let handoff=threads.commit_rollback_park(Duration::from_secs(2)).unwrap();
        let mut execution=RollbackExecution::adopt_shared(machine,dispatch,handoff,events,ClockOrigin::default()).unwrap();
        let checkpoint=execution.capture(128*1024*1024).unwrap();
        execution.advance_tick(0x401004,32).unwrap();
        let expected=execution.capture(128*1024*1024).unwrap().state_hash().unwrap();
        execution.restore(&checkpoint).unwrap();execution.advance_tick(0x401004,32).unwrap();
        assert_eq!(execution.capture(128*1024*1024).unwrap().state_hash().unwrap(),expected);
    }

    #[test]
    fn shutdown_joins_blocked_worker_after_guest_closes_its_handle() {
        use rbo_runtime::{image::Import, shared::SharedMachine, Request};
        use std::sync::mpsc;

        struct WaitingHost(Option<mpsc::Sender<()>>);
        impl Host for WaitingHost {
            fn invoke(&mut self, request: &Request) -> Result<rbo_runtime::services::Reply> {
                let Request::WaitForSingle { milliseconds, .. } = request else {
                    return Err("Unexpected request in shutdown fixture".into());
                };
                if let Some(ready) = self.0.take() {
                    ready.send(()).map_err(|error| error.to_string())?;
                }
                std::thread::sleep(Duration::from_millis((*milliseconds).into()));
                Ok(rbo_runtime::services::Reply::value(258))
            }
        }
        let imports = vec![Import {
            stub: 0x20000000, slot: 0, library: "KERNEL32.dll".into(),
            name: Some("WaitForSingleObject".into()), ordinal: None,
        }];
        let machine = SharedMachine::new(Machine::from_image(Memory::default(), imports, b"", false).unwrap());
        let process = Arc::new(Process::from_shared(machine.clone(), waiting_worker));
        let context = process.create_context(0, 0x402000, 1).unwrap();
        let (ready, waiting) = mpsc::channel();
        let mut threads = NativeThreads::default();
        let (token, _) = threads.create(process, context, Box::new(WaitingHost(Some(ready)))).unwrap();
        waiting.recv_timeout(Duration::from_secs(1)).unwrap();
        threads.close(token).unwrap();
        assert!(!threads.owns(token));
        threads.shutdown().unwrap();
        assert!(machine.try_into_inner().is_ok());
    }

    #[test]
    fn native_thread_host_waits_on_event_shared_with_main_host() {
        use rbo_runtime::{image::Import, Request};
        let mut host = crate::NativeHost::new(None).unwrap();
        let event = host
            .invoke(&Request::CreateEvent {
                manual_reset: false,
                initial_state: false,
                name: None,
            })
            .unwrap()
            .value;
        let imports = vec![Import {
            stub: 0x20000000,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some("WaitForSingleObject".into()),
            ordinal: None,
        }];
        let process = Arc::new(Process::new(
            Machine::from_image(Memory::default(), imports, b"", false).unwrap(),
            waiting_worker,
        ));
        let context = process.create_context(0, 0x402000, event).unwrap();
        let mut threads = NativeThreads::default();
        let (token, _) = threads
            .create(
                process,
                context,
                Box::new(host.experimental_thread_host().unwrap()),
            )
            .unwrap();
        assert_eq!(threads.wait(token, 0).unwrap(), 258);
        assert_eq!(threads.exit_code(token).unwrap(), 259);
        assert_eq!(
            host.invoke(&Request::SetEvent { handle: event })
                .unwrap()
                .value,
            1
        );
        assert_eq!(threads.wait(token, 1000).unwrap(), 0);
        assert_eq!(threads.exit_code(token).unwrap(), 0);
        threads.close(token).unwrap();
        assert_eq!(
            host.invoke(&Request::CloseHandle { handle: event })
                .unwrap()
                .value,
            1
        );
    }
}
