//! Group: owned event handles and synchronous waits. No guest pointer is native.
use rbo_runtime::{services::Reply, Request, Result};
use std::{
    collections::BTreeMap,
    ptr,
    sync::{Arc, Mutex},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError},
    System::Threading::{CreateEventA, SetEvent, WaitForMultipleObjects, WaitForSingleObject},
};
#[derive(Default)]
pub(super) struct EventState {
    handles: BTreeMap<u32, usize>,
    modes: BTreeMap<u32,(bool,bool)>,
    next: u32,
}
impl Drop for EventState {
    fn drop(&mut self) {
        for handle in self.handles.values() {
            unsafe {
                CloseHandle(*handle as _);
            }
        }
    }
}
// A wait owns duplicate references so another host cannot close its native HANDLE.
// Concurrent source CloseHandle while waiting has no asserted compatibility contract.
pub(crate) struct WaitHandles(pub(crate) Vec<windows_sys::Win32::Foundation::HANDLE>);
impl Drop for WaitHandles {
    fn drop(&mut self) {
        for handle in &self.0 {
            unsafe {
                CloseHandle(*handle);
            }
        }
    }
}
// Sendable ownership of kernel event references (events are not thread-affine).
pub(crate) struct AudioEvents(pub(crate) Vec<usize>);
impl Drop for AudioEvents {
    fn drop(&mut self) {
        for handle in &self.0 {
            unsafe {
                CloseHandle(*handle as _);
            }
        }
    }
}
fn duplicate_wait_handles(pointers: &[usize]) -> Result<WaitHandles> {
    use windows_sys::Win32::{
        Foundation::{DuplicateHandle, DUPLICATE_SAME_ACCESS},
        System::Threading::GetCurrentProcess,
    };
    let mut handles = WaitHandles(vec![]);
    let process = unsafe { GetCurrentProcess() };
    for pointer in pointers {
        let mut duplicate = ptr::null_mut();
        if unsafe {
            DuplicateHandle(
                process,
                *pointer as _,
                process,
                &mut duplicate,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        } == 0
        {
            return Err(format!("Wait handle duplication failed: {}", unsafe {
                GetLastError()
            }));
        }
        handles.0.push(duplicate);
    }
    Ok(handles)
}
fn failure(value: u32, error: u32) -> Reply {
    Reply {
        value,
        last_error: Some(error),
        writes: vec![],
    }
}
#[derive(Clone, Default)]
pub(super) struct Events {
    inner: Arc<Mutex<EventState>>,
}
impl Events {
    /// Call only while the guest workers are parked. Preserve auto-reset
    /// signals while sampling them; named/external events are outside the
    /// owned deterministic event namespace.
    pub(crate) fn snapshot_for_rollback(&self)->Result<rbo_runtime::threads::rollback::EventHandoff> {
        let state=self.inner.lock().map_err(|_|"Poisoned event registry")?;
        let mut handoff=rbo_runtime::threads::rollback::EventHandoff{next_event:state.next,events:Vec::with_capacity(state.handles.len())};
        for (&token,&pointer) in &state.handles {
            let &(manual,named)=state.modes.get(&token).ok_or("Missing event mode")?;
            if named { return Err("Named native event cannot be transferred".into()); }
            let result=unsafe{WaitForSingleObject(pointer as _,0)};
            let signaled=match result {0=>true,258=>false,_=>return Err("Cannot sample native event".into())};
            if signaled&&!manual&&unsafe{SetEvent(pointer as _)}==0 {return Err("Cannot restore sampled auto-reset event".into());}
            handoff.events.push((token,manual,signaled));
        }
        Ok(handoff)
    }
    // Retained by a sound buffer until its notifications are replaced or the
    // buffer is released; a guest CloseHandle cannot invalidate native callbacks.
    pub(crate) fn duplicate_for_audio(&self, tokens: &[u32]) -> Result<AudioEvents> {
        let state = self.inner.lock().map_err(|_| "Poisoned event registry")?;
        let pointers = tokens
            .iter()
            .map(|h| {
                state
                    .handles
                    .get(h)
                    .copied()
                    .ok_or_else(|| "Unknown sound notification event".to_string())
            })
            .collect::<Result<Vec<_>>>()?;
        let mut duplicated = duplicate_wait_handles(&pointers)?;
        Ok(AudioEvents(
            duplicated.0.drain(..).map(|h| h as usize).collect(),
        ))
    }
    pub(super) fn owns(&self, handle: u32) -> bool {
        self.inner
            .lock()
            .map(|state| state.handles.contains_key(&handle))
            .unwrap_or(false)
    }
    pub(super) fn invoke(&mut self, request: &Request) -> Result<Reply> {
        let mut state = self.inner.lock().map_err(|_| "Poisoned event registry")?;
        match request {
            Request::CreateEvent {
                manual_reset,
                initial_state,
                name,
            } => {
                if state.handles.len() >= 128 {
                    return Err("Event handle budget exhausted".into());
                }
                let name = match name {
                    Some(bytes) => {
                        if bytes.len() >= 4096 || bytes.contains(&0) {
                            return Err("Invalid event name".into());
                        }
                        let mut b = bytes.clone();
                        b.push(0);
                        Some(b)
                    }
                    None => None,
                };
                let handle = unsafe {
                    CreateEventA(
                        ptr::null(),
                        *manual_reset as i32,
                        *initial_state as i32,
                        name.as_ref().map_or(ptr::null(), |b| b.as_ptr()),
                    )
                };
                let error = unsafe { GetLastError() };
                if handle.is_null() {
                    return Ok(failure(0, error));
                }
                let token = 0x18000000 + state.next;
                state.next = state.next.checked_add(1).ok_or("Event identity overflow")?;
                state.handles.insert(token, handle as usize);
                state.modes.insert(token, (*manual_reset,name.is_some()));
                Ok(failure(token, error))
            }
            Request::SetEvent { handle } => {
                let Some(pointer) = state.handles.get(handle).copied() else {
                    return Ok(failure(0, 6));
                };
                let result = unsafe { SetEvent(pointer as _) };
                if result == 0 {
                    Ok(failure(0, unsafe { GetLastError() }))
                } else {
                    Ok(Reply::value(result as u32))
                }
            }
            Request::WaitForSingle {
                handle,
                milliseconds,
            } => {
                let Some(pointer) = state.handles.get(handle).copied() else {
                    return Ok(failure(u32::MAX, 6));
                };
                let handles = duplicate_wait_handles(&[pointer])?;
                drop(state);
                let value = unsafe { WaitForSingleObject(handles.0[0], *milliseconds) };
                if value == u32::MAX {
                    Ok(failure(value, unsafe { GetLastError() }))
                } else {
                    Ok(Reply::value(value))
                }
            }
            Request::WaitForMultiple {
                handles,
                wait_all,
                milliseconds,
            } => {
                if handles.is_empty() || handles.len() > 64 {
                    return Ok(failure(u32::MAX, 87));
                }
                let mut native = vec![];
                for token in handles {
                    let Some(pointer) = state.handles.get(token) else {
                        return Ok(failure(u32::MAX, 6));
                    };
                    native.push(*pointer);
                }
                let handles = duplicate_wait_handles(&native)?;
                drop(state);
                let value = unsafe {
                    WaitForMultipleObjects(
                        handles.0.len() as u32,
                        handles.0.as_ptr(),
                        *wait_all as i32,
                        *milliseconds,
                    )
                };
                if value == u32::MAX {
                    Ok(failure(value, unsafe { GetLastError() }))
                } else {
                    Ok(Reply::value(value))
                }
            }
            Request::CloseHandle { handle } => {
                let Some(pointer) = state.handles.remove(handle) else {
                    return Ok(failure(0, 6));
                };
                let value = unsafe { CloseHandle(pointer as _) };
                if value == 0 {
                    state.handles.insert(*handle, pointer);
                    Ok(failure(0, unsafe { GetLastError() }))
                } else {
                    state.modes.remove(handle);
                    Ok(Reply::value(value as u32))
                }
            }
            _ => Err("Request is not an event/wait service".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn create(e: &mut Events, manual: bool, initial: bool) -> u32 {
        e.invoke(&Request::CreateEvent {
            manual_reset: manual,
            initial_state: initial,
            name: None,
        })
        .unwrap()
        .value
    }
    fn wait(e: &mut Events, handle: u32) -> u32 {
        e.invoke(&Request::WaitForSingle {
            handle,
            milliseconds: 0,
        })
        .unwrap()
        .value
    }
    #[test]
    fn event_reset_modes_and_multiple_waits_follow_windows() {
        let mut e = Events::default();
        let auto = create(&mut e, false, false);
        assert_eq!(wait(&mut e, auto), 258);
        assert_eq!(
            e.invoke(&Request::SetEvent { handle: auto }).unwrap().value,
            1
        );
        assert_eq!(wait(&mut e, auto), 0);
        assert_eq!(wait(&mut e, auto), 258);
        let manual = create(&mut e, true, true);
        assert_eq!(wait(&mut e, manual), 0);
        assert_eq!(wait(&mut e, manual), 0);
        let all = Request::WaitForMultiple {
            handles: vec![auto, manual],
            wait_all: true,
            milliseconds: 0,
        };
        assert_eq!(e.invoke(&all).unwrap().value, 258);
        e.invoke(&Request::SetEvent { handle: auto }).unwrap();
        assert_eq!(e.invoke(&all).unwrap().value, 0);
        assert_eq!(wait(&mut e, auto), 258);
        assert_eq!(
            e.invoke(&Request::WaitForMultiple {
                handles: vec![auto, manual],
                wait_all: false,
                milliseconds: 0
            })
            .unwrap()
            .value,
            1
        );
    }
    #[test]
    fn native_producer_can_signal_waiter_and_closed_handles_fail() {
        let mut e = Events::default();
        let token = create(&mut e, false, false);
        let pointer = e.inner.lock().unwrap().handles[&token];
        let worker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(10));
            assert_ne!(unsafe { SetEvent(pointer as _) }, 0);
        });
        assert_eq!(
            e.invoke(&Request::WaitForSingle {
                handle: token,
                milliseconds: 1000
            })
            .unwrap()
            .value,
            0
        );
        worker.join().unwrap();
        assert_eq!(
            e.invoke(&Request::CloseHandle { handle: token })
                .unwrap()
                .value,
            1
        );
        let reply = e
            .invoke(&Request::WaitForSingle {
                handle: token,
                milliseconds: 0,
            })
            .unwrap();
        assert_eq!(reply.value, u32::MAX);
        assert_eq!(reply.last_error, Some(6));
        assert_eq!(
            e.invoke(&Request::CloseHandle { handle: token })
                .unwrap()
                .last_error,
            Some(6)
        );
        assert_eq!(
            e.invoke(&Request::WaitForMultiple {
                handles: vec![],
                wait_all: false,
                milliseconds: 0
            })
            .unwrap()
            .last_error,
            Some(87)
        );
    }
    #[test]
    fn duplicate_wait_entries_match_direct_windows_results() {
        let mut events = Events::default();
        let token = create(&mut events, true, true);
        let pointer = events.inner.lock().unwrap().handles[&token];
        for wait_all in [false, true] {
            let native = [pointer as windows_sys::Win32::Foundation::HANDLE; 2];
            let expected =
                unsafe { WaitForMultipleObjects(2, native.as_ptr(), wait_all as i32, 0) };
            let error = unsafe { GetLastError() };
            let actual = events
                .invoke(&Request::WaitForMultiple {
                    handles: vec![token, token],
                    wait_all,
                    milliseconds: 0,
                })
                .unwrap();
            assert_eq!(actual.value, expected);
            if expected == u32::MAX {
                assert_eq!(actual.last_error, Some(error));
            }
        }
    }
}
