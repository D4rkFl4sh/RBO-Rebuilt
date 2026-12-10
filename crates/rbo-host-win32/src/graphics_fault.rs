//! Diagnostic-only failure injection for bounded initialization tests. Never
//! enabled by environment/configuration; callers must explicitly wrap a probe.
use rbo_runtime::{services::Reply, Request, Result};
use std::cell::RefCell;
pub(super) struct Fault {
    pub name: String,
    pub injected: u32,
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
pub fn with_graphics_fault<T>(name: &str, action: impl FnOnce() -> Result<T>) -> Result<T> {
    if !matches!(
        name,
        "primary-surface" | "render-buffer" | "depth-surface" | "device" | "transform" | "viewport"
    ) {
        return Err("Unknown diagnostic graphics fault".into());
    }
    PENDING.with(|p| -> Result<()> {
        if p.borrow().is_some() {
            return Err("Nested graphics fault probe".into());
        }
        *p.borrow_mut() = Some(Fault {
            name: name.into(),
            injected: 0,
        });
        Ok(())
    })?;
    let _reset = Reset;
    action()
}
pub(super) fn take() -> Option<Fault> {
    PENDING.with(|p| p.borrow_mut().take())
}
impl Fault {
    pub(super) fn reply(&mut self, request: &Request) -> Option<Reply> {
        let mut destination = None;
        let hit = match request {
            Request::CreateDrawSurface {
                descriptor,
                destination: out,
                ..
            } => {
                let caps = descriptor
                    .get(104..108)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .unwrap_or(0);
                destination = Some(*out);
                match self.name.as_str() {
                    "primary-surface" => caps & 0x200 != 0,
                    "render-buffer" => caps & 0x40 != 0,
                    "depth-surface" => caps & 0x20000 != 0,
                    _ => false,
                }
            }
            Request::CreateDirect3DDevice {
                destination: out, ..
            } => {
                destination = Some(*out);
                self.name == "device"
            }
            Request::Direct3DSetTransform { .. } => self.name == "transform",
            Request::Direct3DSetViewport { .. } => self.name == "viewport",
            _ => false,
        };
        if !hit {
            return None;
        }
        self.injected += 1;
        let hresult = if self.name.ends_with("surface") || self.name == "render-buffer" {
            0x8007000e
        } else {
            0x80004005
        };
        Some(if let Some(out) = destination {
            Reply::with_bytes(hresult, out, 0u32.to_le_bytes().to_vec())
        } else {
            Reply::value(hresult)
        })
    }
}
