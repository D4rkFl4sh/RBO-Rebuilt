//! Explicit, user-approved deviations from the source program. Not CPU emulation.
use crate::{Machine, Result};

/// Stop the FOB dispatch loop after its current context has been destroyed.
/// The source loop otherwise reads an already released module. Live contexts,
/// registers, flags, return values and allocator protections remain untouched.
#[inline(always)]
pub fn stop_destroyed_fob_context(machine: &mut Machine) -> Result<bool> {
    if machine.pc != 0x428d2c {
        return Err("FOB lifetime adjustment outside its approved boundary".into());
    }
    let index = machine.memory.read32(0xae1d40)?;
    if index >= 50 {
        return Err("FOB lifetime adjustment has an invalid context index".into());
    }
    match machine.memory.read32(0xac6d68 + index * 0x898)? {
        1 => Ok(false),
        0 => finish_destroyed_fob_context(machine),
        _ => Err("FOB lifetime adjustment has an invalid context state".into()),
    }
}

#[cold]
#[inline(never)]
fn finish_destroyed_fob_context(machine: &mut Machine) -> Result<bool> {
    let count = machine
        .fob_context_terminations
        .checked_add(1)
        .ok_or("FOB lifetime adjustment counter overflow")?;
    machine.memory.write32(machine.regs[6], 1)?;
    machine.fob_context_terminations = count;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Memory, Permission};
    fn fixture() -> Machine {
        let mut m = Machine::from_image(Memory::default(), vec![], b"", false).unwrap();
        m.memory
            .map(
                0xac6000,
                0x20000,
                Permission::ReadWrite,
                "own contexts",
                &[],
            )
            .unwrap();
        m.memory
            .map(
                0xab6000,
                0x1000,
                Permission::ReadWrite,
                "own return values",
                &[],
            )
            .unwrap();
        m.pc = 0x428d2c;
        m.regs[6] = m.regs[4] - 16;
        m
    }
    #[test]
    fn destroyed_context_stops_without_changing_cpu_or_return_value() {
        let mut m = fixture();
        m.memory.write32(0xab6a64, 2).unwrap();
        let regs = m.regs;
        let flags = m.flags;
        assert!(stop_destroyed_fob_context(&mut m).unwrap());
        assert_eq!(m.memory.read32(m.regs[6]).unwrap(), 1);
        assert_eq!(m.fob_context_terminations, 1);
        assert_eq!(m.regs, regs);
        assert_eq!(m.flags, flags);
        assert_eq!(m.memory.read32(0xab6a64).unwrap(), 2);
    }
    #[test]
    fn live_context_keeps_the_original_loop_and_output() {
        let mut m = fixture();
        m.memory.write32(0xac6d68, 1).unwrap();
        m.memory.write32(m.regs[6], 0x12345678).unwrap();
        assert!(!stop_destroyed_fob_context(&mut m).unwrap());
        assert_eq!(m.memory.read32(m.regs[6]).unwrap(), 0x12345678);
        assert_eq!(m.fob_context_terminations, 0);
    }
    #[test]
    fn invalid_context_or_output_fails_without_an_event() {
        let mut m = fixture();
        m.memory.write32(0xae1d40, 50).unwrap();
        assert!(stop_destroyed_fob_context(&mut m).is_err());
        m.memory.write32(0xae1d40, 0).unwrap();
        m.memory.write32(0xac6d68, 2).unwrap();
        assert!(stop_destroyed_fob_context(&mut m).is_err());
        m.memory.write32(0xac6d68, 0).unwrap();
        m.regs[6] = crate::machine::INPUT_BASE;
        assert!(stop_destroyed_fob_context(&mut m).is_err());
        assert_eq!(m.fob_context_terminations, 0);
    }
}
