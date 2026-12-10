//! Explicit diagnostic failure replies; never enabled by environment or game config.
use rbo_runtime::{services::Reply, Request, Result};
use std::cell::RefCell;
struct Fault {
    name: String,
    hits: u32,
}
thread_local! {static PENDING:RefCell<Option<Fault>>=const{RefCell::new(None)};}
struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        PENDING.with(|p| {
            p.borrow_mut().take();
        });
    }
}
pub(super) fn with_fault<T>(name: &str, action: impl FnOnce() -> Result<T>) -> Result<(T, u32)> {
    if !["buffer", "notify", "positions", "thread"].contains(&name) {
        return Err("Unknown diagnostic audio fault".into());
    }
    PENDING.with(|p| -> Result<()> {
        if p.borrow().is_some() {
            return Err("Nested audio fault probe".into());
        }
        *p.borrow_mut() = Some(Fault {
            name: name.into(),
            hits: 0,
        });
        Ok(())
    })?;
    let _reset = Reset;
    let result = action()?;
    let hits = PENDING.with(|p| p.borrow().as_ref().map_or(0, |f| f.hits));
    Ok((result, hits))
}
pub(super) fn reply(request: &Request) -> Option<Reply> {
    PENDING.with(|p| {
        let mut current = p.borrow_mut();
        let fault = current.as_mut()?;
        let (destination, value) = match (fault.name.as_str(), request) {
            ("buffer", Request::CreateSecondarySoundBuffer { destination, .. }) => {
                (Some(*destination), 0x8007000e)
            }
            ("notify", Request::QuerySoundNotify { destination, .. }) => {
                (Some(*destination), 0x80004002)
            }
            ("positions", Request::SetSoundNotifications { .. }) => (None, 0x80004005),
            ("thread", Request::CreateAotThread { .. }) => {
                fault.hits += 1;
                return Some(Reply::failure(0, 8));
            }
            _ => return None,
        };
        fault.hits += 1;
        Some(if let Some(out) = destination {
            Reply::with_bytes(value, out, 0u32.to_le_bytes().to_vec())
        } else {
            Reply::value(value)
        })
    })
}
