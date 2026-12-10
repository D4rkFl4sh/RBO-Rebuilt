//! Bounded bridge proof: guest32 frames and opaque handles, no x86 interpreter.
#![forbid(unsafe_code)]
use rbo_x87_experiment::{Context, Result};
use std::collections::BTreeMap;

pub type GuestFunction = fn(&mut Context) -> Result<()>;
pub const CALLBACK_RETURN: u32 = 0xFFFFFFFD;

/// Group: handle marshalling. Native pointer width is retained behind guest tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    Module,
    Window,
}

pub struct Bridge {
    pub context: Context,
    functions: BTreeMap<u32, GuestFunction>,
    handles: BTreeMap<u32, (HandleKind, usize)>,
    next_handle: u32,
}

impl Bridge {
    pub fn new() -> Result<Self> {
        let mut context = Context::new(0x37f, 0)?;
        context.regs[4] = 0x120000;
        Ok(Self {
            context,
            functions: BTreeMap::new(),
            handles: BTreeMap::new(),
            next_handle: 1,
        })
    }
    pub fn register(&mut self, address: u32, function: GuestFunction) -> Result<()> {
        if self.functions.contains_key(&address) {
            return Err(format!("Duplicate translated address {address:08x}"));
        }
        self.functions.insert(address, function);
        Ok(())
    }
    pub fn handle(&mut self, kind: HandleKind, native: usize) -> Result<u32> {
        if native == 0 {
            return Err("Null native handle".into());
        }
        if let Some((&token, _)) = self
            .handles
            .iter()
            .find(|(_, value)| **value == (kind, native))
        {
            return Ok(token);
        }
        let token = self.next_handle;
        self.next_handle = self
            .next_handle
            .checked_add(1)
            .ok_or("Handle table exhausted")?;
        self.handles.insert(token, (kind, native));
        Ok(token)
    }
    pub fn resolve_handle(&self, token: u32, expected: HandleKind) -> Result<usize> {
        match self.handles.get(&token) {
            Some((kind, value)) if *kind == expected => Ok(*value),
            _ => Err(format!("Unknown or wrong-kind handle {token:08x}")),
        }
    }
    pub fn remove_handle(&mut self, token: u32) -> Result<()> {
        self.handles
            .remove(&token)
            .map(|_| ())
            .ok_or_else(|| format!("Unknown handle {token:08x}"))
    }

    /// Group: indirect dispatch. Run a registered compiled function with stdcall frame.
    /// The interrupted caller's registers/flags/PC are restored; guest memory effects remain.
    pub fn callback_stdcall(&mut self, address: u32, arguments: &[u32]) -> Result<u32> {
        let function = *self
            .functions
            .get(&address)
            .ok_or_else(|| format!("Untranslated callback {address:08x}"))?;
        let caller = self.context.regs;
        let flags = self.context.flags;
        let pc = self.context.eip;
        let result = (|| {
            for &argument in arguments.iter().rev() {
                self.context.push32(argument)?;
            }
            self.context.push32(CALLBACK_RETURN)?;
            function(&mut self.context)?;
            if self.context.regs[4] != caller[4] || self.context.eip != CALLBACK_RETURN {
                return Err("Callback return/stack cleanup mismatch".into());
            }
            if [3, 5, 6, 7]
                .iter()
                .any(|&r| self.context.regs[r] != caller[r])
            {
                return Err("Callback corrupted a nonvolatile register".into());
            }
            Ok(self.context.regs[0])
        })();
        self.context.regs = caller;
        self.context.flags = flags;
        self.context.eip = pc;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sum_callback(c: &mut Context) -> Result<()> {
        c.regs[0] = c
            .read32(c.regs[4] + 4)?
            .wrapping_add(c.read32(c.regs[4] + 8)?);
        c.write32(0x101000, c.regs[0])?;
        c.eip = c.pop32()?;
        c.regs[4] += 8;
        Ok(())
    }
    fn broken_callback(c: &mut Context) -> Result<()> {
        c.eip = c.pop32()?;
        Ok(())
    }
    #[test]
    fn callback_obeys_frame_preserves_caller_and_keeps_memory_effects() {
        let mut b = Bridge::new().unwrap();
        b.context.regs[0] = 123;
        b.context.eip = 0x401abc;
        let original = b.context.regs;
        b.register(0x401000, sum_callback).unwrap();
        assert_eq!(b.callback_stdcall(0x401000, &[u32::MAX, 2]).unwrap(), 1);
        assert_eq!(b.context.regs, original);
        assert_eq!(b.context.eip, 0x401abc);
        assert_eq!(b.context.read32(0x101000).unwrap(), 1);
    }
    #[test]
    fn unknown_and_malformed_targets_fail_without_silent_fallback() {
        let mut b = Bridge::new().unwrap();
        let original = b.context.regs;
        assert!(b
            .callback_stdcall(0xDEAD, &[])
            .unwrap_err()
            .contains("Untranslated"));
        b.register(1, broken_callback).unwrap();
        assert!(b.callback_stdcall(1, &[7]).is_err());
        assert_eq!(b.context.regs, original);
    }
    #[test]
    fn handle_width_kind_and_lifetime_are_explicit() {
        let mut b = Bridge::new().unwrap();
        let pointer = usize::MAX - 16;
        let token = b.handle(HandleKind::Module, pointer).unwrap();
        assert_eq!(
            b.resolve_handle(token, HandleKind::Module).unwrap(),
            pointer
        );
        assert!(b.resolve_handle(token, HandleKind::Window).is_err());
        b.remove_handle(token).unwrap();
        assert!(b.resolve_handle(token, HandleKind::Module).is_err());
    }
}
