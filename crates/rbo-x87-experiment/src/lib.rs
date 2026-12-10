//! Bounded software-x87 experiment. Not a complete x86 or game runtime.
#![forbid(unsafe_code)]
use rustc_apfloat::{ieee::X87DoubleExtended, Float, Round, Status};

pub type Result<T> = std::result::Result<T, String>;

/// Group: numeric values. Keep the original 80-bit representation, never f64 intermediates.
#[derive(Debug, Clone)]
pub struct X87 {
    pub control: u16,
    pub status: u16,
    pub values: Vec<u128>,
}

impl X87 {
    pub fn new(control: u16, value: u128) -> Result<Self> {
        if value >> 80 != 0 {
            return Err("Value exceeds x87 width".into());
        }
        Ok(Self {
            control,
            status: 0,
            values: vec![value],
        })
    }

    pub fn rounding(&self) -> Round {
        match (self.control >> 10) & 3 {
            0 => Round::NearestTiesToEven,
            1 => Round::TowardNegative,
            2 => Round::TowardPositive,
            _ => Round::TowardZero,
        }
    }

    pub fn wait(&self) -> Result<()> {
        if self.status & 0x3f & !self.control != 0 {
            return Err("Pending unmasked x87 exception; experimental runtime stops".into());
        }
        Ok(())
    }

    fn record(&mut self, status: Status) -> Result<()> {
        let mut bits = 0;
        for (flag, bit) in [
            (Status::INVALID_OP, 1),
            (Status::DIV_BY_ZERO, 4),
            (Status::OVERFLOW, 8),
            (Status::UNDERFLOW, 16),
            (Status::INEXACT, 32),
        ] {
            if status.contains(flag) {
                bits |= bit;
            }
        }
        self.status |= bits;
        self.wait()
    }

    /// Group: conversion. FISTP qword with masked invalid -> integer indefinite.
    /// Empty stack, unnormal encodings and unmasked exceptions fail visibly.
    pub fn pop_i64(&mut self) -> Result<u64> {
        self.wait()?;
        let bits = *self.values.last().ok_or("x87 empty stack")?;
        let exponent = (bits >> 64) & 0x7fff;
        let integer_bit = (bits >> 63) & 1;
        if exponent != 0 && integer_bit == 0 {
            return Err("Unsupported x87 unnormal encoding".into());
        }
        let value = X87DoubleExtended::from_bits(bits);
        let result = value.to_i128_r(64, self.rounding(), &mut false);
        self.record(result.status)?;
        self.values.pop();
        Ok(if result.status.contains(Status::INVALID_OP) {
            1u64 << 63
        } else {
            result.value as u64
        })
    }
}

/// Group: guest context for AOT helper probes. Checked, little-endian memory.
pub struct Context {
    pub regs: [u32; 8], // eax, ecx, edx, ebx, esp, ebp, esi, edi
    pub flags: u32,
    pub eip: u32,
    pub memory: Vec<u8>,
    pub x87: X87,
}

impl Context {
    pub fn new(control: u16, value: u128) -> Result<Self> {
        Ok(Self {
            regs: [0; 8],
            flags: 0x202,
            eip: 0,
            memory: vec![0; 0x140000],
            x87: X87::new(control, value)?,
        })
    }
    fn range(&self, address: u32, size: usize) -> Result<std::ops::Range<usize>> {
        let a = address as usize;
        let b = a.checked_add(size).ok_or("Address overflow")?;
        if b > self.memory.len() {
            return Err(format!("Guest memory outside arena: {address:08x}"));
        }
        Ok(a..b)
    }
    pub fn read16(&self, a: u32) -> Result<u16> {
        Ok(u16::from_le_bytes(
            self.memory[self.range(a, 2)?].try_into().unwrap(),
        ))
    }
    pub fn read32(&self, a: u32) -> Result<u32> {
        Ok(u32::from_le_bytes(
            self.memory[self.range(a, 4)?].try_into().unwrap(),
        ))
    }
    pub fn write16(&mut self, a: u32, v: u16) -> Result<()> {
        let r = self.range(a, 2)?;
        self.memory[r].copy_from_slice(&v.to_le_bytes());
        Ok(())
    }
    pub fn write32(&mut self, a: u32, v: u32) -> Result<()> {
        let r = self.range(a, 4)?;
        self.memory[r].copy_from_slice(&v.to_le_bytes());
        Ok(())
    }
    pub fn write64(&mut self, a: u32, v: u64) -> Result<()> {
        let r = self.range(a, 8)?;
        self.memory[r].copy_from_slice(&v.to_le_bytes());
        Ok(())
    }
    pub fn push32(&mut self, value: u32) -> Result<()> {
        self.regs[4] = self.regs[4].wrapping_sub(4);
        self.write32(self.regs[4], value)
    }
    pub fn pop32(&mut self) -> Result<u32> {
        let v = self.read32(self.regs[4])?;
        self.regs[4] = self.regs[4].wrapping_add(4);
        Ok(v)
    }
    pub fn add32(&mut self, a: u32, b: u32) -> u32 {
        let (r, carry) = a.overflowing_add(b);
        let overflow = ((!(a ^ b) & (a ^ r)) >> 31) & 1;
        let auxiliary = ((a ^ b ^ r) >> 4) & 1;
        self.flags = (self.flags & !0x8d5)
            | carry as u32
            | ((r as u8).count_ones() % 2 == 0) as u32 * 4
            | auxiliary * 16
            | (r == 0) as u32 * 64
            | ((r >> 31) & 1) * 128
            | overflow * 2048;
        r
    }
    pub fn or8(&mut self, a: u8, b: u8) -> u8 {
        let r = a | b;
        // AF is undefined for OR. Preserve it; compare only architecturally defined bits.
        self.flags = (self.flags & !0x8c5)
            | ((r.count_ones() % 2 == 0) as u32) * 4
            | ((r == 0) as u32) * 64
            | (((r >> 7) & 1) as u32) * 128;
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversion_obeys_all_rounding_modes_and_preserves_extended_integer() {
        let one_half = (0x3fffu128 << 64) | 0xc000000000000000;
        for (control, expected) in [(0x37f, 2), (0x77f, 1), (0xb7f, 2), (0xf7f, 1)] {
            assert_eq!(
                X87::new(control, one_half).unwrap().pop_i64().unwrap(),
                expected
            );
        }
        let exact = (0x4034u128 << 64) | 0x8000000000000400; // 2^53 + 1
        assert_eq!(
            X87::new(0xf7f, exact).unwrap().pop_i64().unwrap(),
            9007199254740993
        );
    }
    #[test]
    fn invalid_and_unmasked_exception_are_not_silently_saturated() {
        let inf = (0x7fffu128 << 64) | (1u128 << 63);
        let mut masked = X87::new(0x37f, inf).unwrap();
        assert_eq!(masked.pop_i64().unwrap(), 1u64 << 63);
        assert_eq!(masked.status & 1, 1);
        assert!(X87::new(0x37e, inf).unwrap().pop_i64().is_err());
    }
    #[test]
    fn memory_and_integer_flags_reject_or_preserve_observable_edges() {
        let mut c = Context::new(0x37f, 0).unwrap();
        assert_eq!(c.add32(u32::MAX, 1), 0);
        assert_eq!(c.flags & 0x8d5, 0x55);
        assert!(c.write64(0x13ffff, 1).is_err());
    }
}
