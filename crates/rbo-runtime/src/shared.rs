//! Shared checked Machine ownership. Wait for other OS threads, but reject a
//! same-thread recursive borrow before locking. Guards cannot cross threads.
use crate::{Machine, Result};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex, MutexGuard},
};
thread_local! {static OWNED:RefCell<BTreeSet<usize>>=const{RefCell::new(BTreeSet::new())};}
#[derive(Clone)]
pub struct SharedMachine {
    inner: Arc<Mutex<Machine>>,
}
pub struct MachineGuard<'a> {
    guard: MutexGuard<'a, Machine>,
    key: usize,
}
impl Deref for MachineGuard<'_> {
    type Target = Machine;
    fn deref(&self) -> &Machine {
        &self.guard
    }
}
impl DerefMut for MachineGuard<'_> {
    fn deref_mut(&mut self) -> &mut Machine {
        &mut self.guard
    }
}
impl Drop for MachineGuard<'_> {
    fn drop(&mut self) {
        OWNED.with(|o| {
            o.borrow_mut().remove(&self.key);
        });
    }
}
impl SharedMachine {
    pub fn new(machine: Machine) -> Self {
        Self {
            inner: Arc::new(Mutex::new(machine)),
        }
    }
    // Unlike Mutex::try_lock, contention on another thread waits until its CPU
    // slice restored the resident context. A callback must not fail just because
    // a worker happened to be executing. No guard may cross a native API/wait.
    pub fn try_borrow_mut(&self) -> Result<MachineGuard<'_>> {
        let key = Arc::as_ptr(&self.inner) as usize;
        if OWNED.with(|o| o.borrow().contains(&key)) {
            return Err("Recursive same-thread Machine borrow".into());
        }
        let guard = self.inner.lock().map_err(|_| "Poisoned shared Machine")?;
        OWNED.with(|o| {
            o.borrow_mut().insert(key);
        });
        Ok(MachineGuard { guard, key })
    }
    pub fn borrow_mut(&self) -> MachineGuard<'_> {
        self.try_borrow_mut()
            .expect("Exclusive checked Machine borrow")
    }
    pub fn borrow(&self) -> MachineGuard<'_> {
        self.borrow_mut()
    }
    pub fn try_into_inner(self) -> Result<Machine> {
        Arc::try_unwrap(self.inner)
            .map_err(|_| "Shared Machine still owned by another context")?
            .into_inner()
            .map_err(|_| "Poisoned shared Machine".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn another_os_threads_borrow_waits_instead_of_reporting_recursion() {
        use std::{sync::mpsc, time::Duration};
        let shared = SharedMachine::new(
            Machine::from_image(crate::Memory::default(), vec![], b"", false).unwrap(),
        );
        let (held, ready) = mpsc::channel();
        let (release, go) = mpsc::channel();
        let writer = shared.clone();
        let worker = std::thread::spawn(move || {
            let mut guard = writer.borrow_mut();
            guard
                .memory
                .write32(crate::machine::STACK_BASE, 41)
                .unwrap();
            held.send(()).unwrap();
            go.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        ready.recv_timeout(Duration::from_secs(2)).unwrap();
        let reader = shared.clone();
        let (observed, receive) = mpsc::channel();
        let observer = std::thread::spawn(move || {
            let result = reader
                .try_borrow_mut()
                .and_then(|m| m.memory.read32(crate::machine::STACK_BASE));
            observed.send(result).unwrap();
        });
        let early = receive.recv_timeout(Duration::from_millis(20));
        release.send(()).unwrap();
        worker.join().unwrap();
        observer.join().unwrap();
        assert!(matches!(early, Err(mpsc::RecvTimeoutError::Timeout)));
        assert_eq!(
            receive
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .unwrap(),
            41
        );
    }
    #[test]
    fn recursive_borrow_fails_before_lock_and_clone_keeps_memory_alive() {
        let shared = SharedMachine::new(
            Machine::from_image(crate::Memory::default(), vec![], b"", false).unwrap(),
        );
        {
            let _guard = shared.borrow_mut();
            assert!(shared.try_borrow_mut().is_err());
        }
        let copy = shared.clone();
        assert!(copy.clone().try_into_inner().is_err());
        copy.borrow_mut()
            .memory
            .write32(crate::machine::STACK_BASE, 77)
            .unwrap();
        drop(copy);
        assert_eq!(
            shared
                .try_into_inner()
                .unwrap()
                .memory
                .read32(crate::machine::STACK_BASE)
                .unwrap(),
            77
        );
    }
}
