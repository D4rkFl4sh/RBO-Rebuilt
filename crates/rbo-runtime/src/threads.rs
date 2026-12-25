//! Shared process/context boundary for source CreateThread and PCM worker.
//! CPU/FPU/FS/stack per thread; memory, allocator and services shared under a lock.
//! A slice is one compiled block/API boundary, not an x86 scheduling guarantee.
use crate::shared::SharedMachine;
use crate::{
    machine::{PendingService, Suspension},
    services::Reply,
    Flow, Machine, Result,
};
pub(crate) const RETURN: u32 = 0xffffffe0;
#[cfg(feature = "online-experiment")]
#[path = "rollback_process.rs"]
pub mod rollback;
#[derive(serde::Serialize)]
pub struct ContextSnapshot {
    pub registers: [u32; 8],
    pub flags: u32,
    pub pc: u32,
    pub fs: u32,
    pub control: u16,
}
#[derive(Clone)]
pub struct Context {
    regs: [u32; 8],
    flags: u32,
    pc: u32,
    fs: u32,
    fpu: crate::x87::X87State,
}
impl Context {
    fn capture(m: &Machine) -> Self {
        Self {
            regs: m.regs,
            flags: m.flags,
            pc: m.pc,
            fs: m.fs_base,
            fpu: m.fpu.clone(),
        }
    }
    fn install(&self, m: &mut Machine) {
        m.regs = self.regs;
        m.flags = self.flags;
        m.pc = self.pc;
        m.fs_base = self.fs;
        m.fpu = self.fpu.clone();
    }
    pub fn diagnostic_snapshot(&self) -> ContextSnapshot {
        ContextSnapshot {
            registers: self.regs,
            flags: self.flags,
            pc: self.pc,
            fs: self.fs,
            control: self.fpu.control,
        }
    }
    /// Stable owned slot identity captured before the native thread starts.
    pub fn slot(&self) -> Result<u32> {
        let delta = self
            .fs
            .checked_sub(0x68000000)
            .ok_or("Context has no owned TEB")?;
        if delta % 0x2000 != 0 || delta / 0x2000 >= 16 {
            return Err("Context TEB outside thread slots".into());
        }
        Ok(delta / 0x2000)
    }
    #[cfg(feature = "online-experiment")]
    pub(crate) fn update_snapshot_hash(&self, hash: &mut sha2::Sha256) {
        use sha2::Digest;
        for value in self.regs { hash.update(value.to_le_bytes()); }
        for value in [self.flags, self.pc, self.fs] { hash.update(value.to_le_bytes()); }
        self.fpu.update_snapshot_hash(hash);
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn matches_pending(&self, pending: &PendingService) -> bool {
        pending.guest_location() == (self.pc,self.regs[4])
    }

    pub fn result(&self) -> u32 {
        self.regs[0]
    }
}
pub struct Process {
    machine: SharedMachine,
    dispatch: fn(&mut Machine) -> Result<Flow>,
}
impl Process {
    pub fn new(machine: Machine, dispatch: fn(&mut Machine) -> Result<Flow>) -> Self {
        Self {
            machine: SharedMachine::new(machine),
            dispatch,
        }
    }
    pub fn from_shared(machine: SharedMachine, dispatch: fn(&mut Machine) -> Result<Flow>) -> Self {
        Self { machine, dispatch }
    }
    pub fn shared_machine(&self) -> SharedMachine {
        self.machine.clone()
    }
    pub fn create_context(&self, index: u32, entry: u32, parameter: u32) -> Result<Context> {
        let mut m = self.machine.try_borrow_mut()?;
        Self::create_context_locked(&mut m, index, entry, parameter)
    }
    pub fn create_context_auto(&self, entry: u32, parameter: u32) -> Result<Context> {
        self.try_create_context_auto(entry, parameter)?
            .ok_or_else(|| "Concurrent thread slot budget exhausted".into())
    }
    pub fn try_create_context_auto(&self, entry: u32, parameter: u32) -> Result<Option<Context>> {
        let mut m = self.machine.try_borrow_mut()?;
        let Some(index) = (0..16).find(|i| m.memory.thread_slot_available(*i)) else {
            return Ok(None);
        };
        Self::create_context_locked(&mut m, index, entry, parameter).map(Some)
    }
    /// Called by the native entry owner only after its final slice/API returns.
    /// It must never be called while that context is still running.
    pub fn retire_context_slot(&self, index: u32) -> Result<()> {
        self.machine
            .try_borrow_mut()?
            .memory
            .retire_thread_slot(index)
    }
    fn create_context_locked(
        m: &mut Machine,
        index: u32,
        entry: u32,
        parameter: u32,
    ) -> Result<Context> {
        let (stack, teb) = m.memory.map_thread_slot(index)?;
        for (offset, value) in [(0, u32::MAX), (4, stack + 0x10000), (8, stack), (0x18, teb)] {
            m.memory.write32(teb + offset, value)?;
        }
        let mut context = Context::capture(m);
        context.pc = entry;
        context.fs = teb;
        context.fpu = Default::default();
        // Raw Win32 CreateThread entry, measured with no CRT startup and varied
        // parent PC/RC on x86/x64: masked exceptions, PC53, round-nearest.
        // Do not inherit creator CW or use the architectural FNINIT PC64 value.
        context.fpu.control = 0x027f;
        context.regs[4] = stack + 0xf000;
        m.memory.write32(context.regs[4], RETURN)?;
        m.memory.write32(context.regs[4] + 4, parameter)?;
        Ok(context)
    }
    pub fn advance(&self, context: &mut Context) -> Result<Suspension> {
        self.advance_owned(context, 1)
    }

    pub(crate) fn advance_owned(&self, context: &mut Context, actions: u64) -> Result<Suspension> {
        self.with_context(context, |m| m.advance_slice(self.dispatch, RETURN, actions))
    }
    // A worker slice must not leave its CPU installed for the resident/UI
    // context. Only CPU state is restored: shared memory/allocator/budget and
    // service effects persist. Native APIs are invoked after this lock expires.
    fn with_context<T>(
        &self,
        context: &mut Context,
        run: impl FnOnce(&mut Machine) -> Result<T>,
    ) -> Result<T> {
        let mut m = self.machine.try_borrow_mut()?;
        let resident = Context::capture(&m);
        context.install(&mut m);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut m)));
        *context = Context::capture(&m);
        resident.install(&mut m);
        result
            .unwrap_or_else(|_| Err("Panic in compiled thread slice; resident CPU restored".into()))
    }
    pub fn complete(
        &self,
        context: &mut Context,
        pending: PendingService,
        reply: Reply,
    ) -> Result<()> {
        self.with_context(context, |m| m.complete_service(pending, reply))
    }
    pub fn read32(&self, address: u32) -> Result<u32> {
        self.machine.try_borrow_mut()?.memory.read32(address)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Permission;
    use std::sync::{Arc, Mutex};
    #[test]
    fn win32_thread_entry_precision_is_pc53_independent_of_creator_rounding_and_precision() {
        let p = Process::new(
            Machine::from_image(crate::Memory::default(), vec![], b"", false).unwrap(),
            worker,
        );
        for (i, parent) in [0x007f, 0x0a7f, 0x0f7f].iter().enumerate() {
            p.machine.borrow_mut().fpu.control = *parent;
            let child = p.create_context(i as u32, 0x401000, 0).unwrap();
            assert_eq!(child.fpu.control, 0x027f);
            assert_eq!(p.machine.borrow().fpu.control, *parent);
        }
    }
    fn resident(process: &Process) -> ([u32; 8], u32, u32, u32, u16, u16) {
        let m = process.machine.borrow();
        (
            m.regs,
            m.pc,
            m.flags,
            m.fs_base,
            m.fpu.control,
            m.fpu.status,
        )
    }
    #[test]
    fn worker_yield_error_and_panic_restore_resident_cpu_without_rolling_back_shared_memory() {
        fn disturbed(m: &mut Machine) -> Result<Flow> {
            m.tick(m.pc)?;
            m.regs[0] = 9;
            m.flags = 0xad7;
            m.fs_base = 0x68001000;
            m.fpu.control = 0x0f7f;
            m.fpu.status = 0x120;
            m.memory.write32(0x500000, 9)?;
            match m.pc {
                0x404000 => Ok(Flow::Jump(0x404010)),
                0x404010 => Err("Own worker failure fixture".into()),
                0x404020 => panic!("Own caught worker panic fixture"),
                _ => Err("Uncompiled fixture".into()),
            }
        }
        let mut memory = crate::Memory::default();
        memory
            .map(0x500000, 4, Permission::ReadWrite, "shared", &[])
            .unwrap();
        let p = Process::new(
            Machine::from_image(memory, vec![], b"", false).unwrap(),
            disturbed,
        );
        let initial = resident(&p);
        let mut context = p.create_context(0, 0x404000, 0).unwrap();
        assert!(matches!(
            p.advance(&mut context).unwrap(),
            Suspension::Yielded
        ));
        assert_eq!(resident(&p), initial);
        assert_eq!(context.regs[0], 9);
        assert_eq!(context.fpu.control, 0xf7f);
        assert!(p
            .advance(&mut context)
            .err()
            .unwrap()
            .contains("worker failure"));
        assert_eq!(resident(&p), initial);
        assert_eq!(p.read32(0x500000).unwrap(), 9);
        let mut panics = p.create_context(1, 0x404020, 0).unwrap();
        assert!(p
            .advance(&mut panics)
            .err()
            .unwrap()
            .contains("resident CPU restored"));
        assert_eq!(resident(&p), initial); // Lock is usable, not poisoned.
    }
    #[test]
    fn completing_worker_service_preserves_resident_registers_pc_fs_and_fpu() {
        use crate::image::Import;
        let imports = vec![Import {
            stub: 0x20000000,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some("WaitForSingleObject".into()),
            ordinal: None,
        }];
        let p = Process::new(
            Machine::from_image(crate::Memory::default(), imports, b"", false).unwrap(),
            event_worker,
        );
        let initial = resident(&p);
        let mut context = p.create_context(0, 0x402000, 0).unwrap();
        let pending = loop {
            match p.advance(&mut context).unwrap() {
                Suspension::Service(s) => break s,
                Suspension::Yielded => assert_eq!(resident(&p), initial),
                _ => panic!("No fixture service"),
            }
        };
        p.complete(&mut context, pending, Reply::value(77)).unwrap();
        assert_eq!(context.result(), 77);
        assert_eq!(resident(&p), initial);
    }
    fn worker(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        match m.pc {
            0x401000 => {
                m.push32(4)?;
                Ok(Flow::Call {
                    target: crate::machine::OPERATOR_NEW,
                    return_to: 0x401008,
                })
            }
            0x401008 => {
                m.regs[4] += 4;
                let parameter = m.memory.read32(m.regs[4] + 4)?;
                let pointer = m.regs[0];
                m.memory.write32(pointer, parameter)?;
                m.memory.write32(0x500000, pointer)?;
                m.fpu.control = 0x0f7f;
                Ok(Flow::Jump(0x401010))
            }
            0x401010 => {
                m.regs[0] = m.memory.read32(m.memory.read32(0x500000)?)?;
                Ok(Flow::Return(4))
            }
            _ => Err("Unregistered diagnostic AOT target".into()),
        }
    }
    #[test]
    fn os_threads_share_guest_data_and_allocator_but_keep_cpu_stacks_separate() {
        let mut memory = crate::Memory::default();
        memory
            .map(0x500000, 4, Permission::ReadWrite, "own shared scalar", &[])
            .unwrap();
        let m = Machine::from_image(memory, vec![], b"", false).unwrap();
        let process = Arc::new(Process::new(m, worker));
        let mut first = process.create_context(0, 0x401000, 123).unwrap();
        let mut second = process.create_context(1, 0x401010, 0).unwrap();
        let before = (second.regs, second.fs, second.fpu.control);
        while first.pc != 0x401010 {
            assert!(matches!(
                process.advance(&mut first).unwrap(),
                Suspension::Yielded
            ));
        }
        let pointer = process.read32(0x500000).unwrap();
        assert!(pointer >= crate::machine::HEAP_BASE);
        assert_eq!(process.read32(pointer).unwrap(), 123);
        let p = process.clone();
        let second = std::thread::spawn(move || {
            while !matches!(p.advance(&mut second).unwrap(), Suspension::Stopped) {}
            second
        })
        .join()
        .unwrap();
        assert_eq!(second.result(), 123);
        assert_eq!(second.fs, before.1);
        assert_eq!(second.fpu.control, before.2);
        assert_ne!(first.regs[4], second.regs[4]);
        while !matches!(process.advance(&mut first).unwrap(), Suspension::Stopped) {}
        assert_eq!(first.result(), 123);
        assert_eq!(first.fpu.control, 0x0f7f);
    }
    fn event_worker(m: &mut Machine) -> Result<Flow> {
        m.tick(m.pc)?;
        match m.pc {
            0x402000 => {
                m.push32(1000)?;
                m.push32(0x18000000)?;
                Ok(Flow::Call {
                    target: 0x20000000,
                    return_to: 0x402010,
                })
            }
            0x403000 => {
                m.push32(0x18000000)?;
                Ok(Flow::Call {
                    target: 0x20000010,
                    return_to: 0x403010,
                })
            }
            0x402010 | 0x403010 => Ok(Flow::Return(4)),
            _ => Err("Unknown event diagnostic block".into()),
        }
    }
    #[test]
    fn host_wait_releases_shared_execution_before_other_context_signals() {
        use crate::{image::Import, Request};
        use std::sync::{mpsc, Condvar};
        let imports = [
            ("WaitForSingleObject", 0x20000000),
            ("SetEvent", 0x20000010),
        ]
        .into_iter()
        .map(|(name, stub)| Import {
            stub,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some(name.into()),
            ordinal: None,
        })
        .collect();
        let process = Arc::new(Process::new(
            Machine::from_image(crate::Memory::default(), imports, b"", false).unwrap(),
            event_worker,
        ));
        let mut waiter = process.create_context(0, 0x402000, 0).unwrap();
        let mut producer = process.create_context(1, 0x403000, 0).unwrap();
        let event = Arc::new((Mutex::new(false), Condvar::new()));
        let (waiting, ready) = mpsc::channel();
        let p = process.clone();
        let e = event.clone();
        let thread = std::thread::spawn(move || loop {
            match p.advance(&mut waiter).unwrap() {
                Suspension::Yielded => {}
                Suspension::Stopped => return waiter,
                Suspension::Service(pending) => {
                    assert!(matches!(
                        pending.request,
                        Request::WaitForSingle {
                            handle: 0x18000000,
                            milliseconds: 1000
                        }
                    ));
                    waiting.send(()).unwrap();
                    let lock = e.0.lock().unwrap();
                    let (lock, timeout) = e
                        .1
                        .wait_timeout_while(lock, std::time::Duration::from_secs(1), |signaled| {
                            !*signaled
                        })
                        .unwrap();
                    assert!(!timeout.timed_out() && *lock);
                    p.complete(&mut waiter, pending, Reply::value(0)).unwrap();
                }
            }
        });
        ready.recv().unwrap();
        loop {
            match process.advance(&mut producer).unwrap() {
                Suspension::Yielded => {}
                Suspension::Stopped => break,
                Suspension::Service(pending) => {
                    assert!(matches!(
                        pending.request,
                        Request::SetEvent { handle: 0x18000000 }
                    ));
                    *event.0.lock().unwrap() = true;
                    event.1.notify_one();
                    process
                        .complete(&mut producer, pending, Reply::value(1))
                        .unwrap();
                }
            }
        }
        assert_eq!(thread.join().unwrap().result(), 0);
        assert_eq!(producer.result(), 1);
    }
    #[test]
    fn service_reply_cannot_resume_another_threads_stack() {
        use crate::image::Import;
        let imports = vec![Import {
            stub: 0x20000000,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some("WaitForSingleObject".into()),
            ordinal: None,
        }];
        let process = Process::new(
            Machine::from_image(crate::Memory::default(), imports, b"", false).unwrap(),
            event_worker,
        );
        let mut first = process.create_context(0, 0x402000, 0).unwrap();
        let mut second = process.create_context(1, 0x402000, 0).unwrap();
        assert!(matches!(
            process.advance(&mut first).unwrap(),
            Suspension::Yielded
        ));
        assert!(matches!(
            process.advance(&mut second).unwrap(),
            Suspension::Yielded
        ));
        let Suspension::Service(pending) = process.advance(&mut first).unwrap() else {
            panic!("Expected wait")
        };
        let before = (second.regs, second.pc, second.flags);
        assert!(process
            .complete(&mut second, pending, Reply::value(0))
            .is_err());
        assert_eq!((second.regs, second.pc, second.flags), before);
    }
}
