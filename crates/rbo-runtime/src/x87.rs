//! Group: bounded timer, matrix and UV x87 effects; checked logical guest stack.
//! Rational division rounds once at the selected 24/53/64-bit precision, with
//! extended exponent range. Never uses host f32/f64 arithmetic or double rounding.
//! This is not a full x87: unsupported operand histories/stack faults fail visibly.
use crate::Result;
use rustc_apfloat::{
    ieee::{Double, Single, X87DoubleExtended},
    Float, FloatConvert, Round, Status,
};
pub use rbo_numeric_x87::{Binary, MatrixPlan};

#[derive(Clone, Copy, Default)]
struct Impact {
    propagated: u64,
    rejoined: u64,
    divergent: u64,
    interrupted: u64,
    chain_f32_diff: u64,
    narrowed_diff: u64,
    stores: u64,
    store_diff: u64,
    comparisons: u64,
    condition_diff: u64,
    integers: u64,
    integer_diff: u64,
}

fn record_impact(update: impl FnOnce(&mut Impact)) {
    let mut impact = IMPACT.get();
    update(&mut impact);
    IMPACT.set(impact);
}

fn narrow(bits: u128, round: Round) -> u32 {
    let value: rustc_apfloat::StatusAnd<Single> =
        X87DoubleExtended::from_bits(bits).convert_r(round, &mut false);
    value.value.to_bits() as u32
}

thread_local! {
    static IMPACT: std::cell::Cell<Impact> = std::cell::Cell::new(Impact::default());
    static F64_COMPARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static F64_COUNTS: std::cell::Cell<(u64, u64, u64)> = const { std::cell::Cell::new((0, 0, 0)) };
}

pub fn compare_f64_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RBO_FPU_F64").as_deref()
        == Some(std::ffi::OsStr::new("1")))
}

pub(crate) fn compare_f64_active() -> bool {
    F64_COMPARE.get()
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Hybrid {
    #[default]
    Off,
    Fast,
    Verify,
}

#[derive(Default, Clone, Copy)]
struct Products {
    exact: u64,
    fallback: u64,
    mismatches: u64,
}

thread_local! {
    static HYBRID: std::cell::Cell<Hybrid> = const { std::cell::Cell::new(Hybrid::Off) };
    static PRODUCTS: std::cell::Cell<Products> = std::cell::Cell::new(Products::default());
}

fn hybrid_mode() -> Hybrid {
    static MODE: std::sync::OnceLock<Hybrid> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("RBO_FPU_HYBRID").as_deref() {
        Ok("1") => Hybrid::Fast,
        Ok("verify") => Hybrid::Verify,
        _ => Hybrid::Off,
    })
}

// Two normal single-precision significands need at most 48 bits. Their
// product is always normal in binary64. Neither rounding nor C1 is needed.
fn exact_product(a: u128, b: u128, control: u16) -> Option<u128> {
    fn operand(bits: u128) -> Option<f64> {
        let exponent = (bits >> 64) & 0x7fff;
        if bits >> 80 != 0 || !(16257..=16510).contains(&exponent)
            || bits & (1 << 63) == 0 || bits & ((1 << 40) - 1) != 0 {
            return None;
        }
        let fraction = ((bits as u64) << 1) >> 12;
        let sign = ((bits >> 79) as u64) << 63;
        Some(f64::from_bits(sign | (((exponent as u64) - 15360) << 52) | fraction))
    }
    if control != 0x037f { return None; }
    let product = (operand(a)? * operand(b)?).to_bits() as u128;
    let exponent = ((product >> 52) & 2047) + 15360;
    Some(((product >> 63) << 79) | (exponent << 64) | (1 << 63)
        | ((product & ((1 << 52) - 1)) << 11))
}

#[inline]
fn graphics_binary(a: u128, b: u128, control: u16, op: Binary) -> Result<(u128, u16)> {
    if matches!(op, Binary::Multiply) {
        let mode = HYBRID.get();
        if mode != Hybrid::Off {
            let mut counts = PRODUCTS.get();
            if let Some(product) = exact_product(a, b, control) {
                counts.exact += 1;
                if mode == Hybrid::Verify {
                    let reference = rbo_numeric_x87::binary80(a, b, control, op)?;
                    if reference.0 != product || reference.1 & 0x23f != 0 {
                        counts.mismatches += 1;
                    }
                    PRODUCTS.set(counts);
                    return Ok(reference);
                }
                PRODUCTS.set(counts);
                return Ok((product, 0));
            }
            counts.fallback += 1;
            PRODUCTS.set(counts);
        }
    }
    Ok(rbo_numeric_x87::binary80(a, b, control, op)?)
}

pub fn report_f64_totals() {
    let counts = PRODUCTS.get();
    if counts.exact + counts.fallback > 0 {
        rbo_diagnostics::line(format_args!(
            "RBO_HYBRID parent=00447720 verify={} exact={} fallback={} mismatches={}",
            hybrid_mode() == Hybrid::Verify, counts.exact, counts.fallback, counts.mismatches));
    }
    if !compare_f64_enabled() { return; }
    let (matched, different, skipped) = F64_COUNTS.get();
    let i = IMPACT.get();
    rbo_diagnostics::line(format_args!(
        "RBO_FPU_F64_CHAIN parent=00447720 propagated={} rejoined={} divergent={} interrupted={} f32_survive={}",
        i.propagated, i.rejoined, i.divergent, i.interrupted, i.chain_f32_diff));
    rbo_diagnostics::line(format_args!(
        "RBO_FPU_F64_IMPACT parent=00447720 f32_survive={} f32_absorbed={} direct_stores={} store_diff={} comparisons={} condition_diff={} integers={} integer_diff={}",
        i.narrowed_diff, different - i.narrowed_diff, i.stores, i.store_diff,
        i.comparisons, i.condition_diff, i.integers, i.integer_diff));
    rbo_diagnostics::line(format_args!(
        "RBO_FPU_F64_SUMMARY parent=00447720 matched={matched} different={different} skipped={skipped}"));
}

pub fn compare_f64_scope<T>(control: u16, run: impl FnOnce() -> T) -> T {
    if !compare_f64_enabled() {
        let mode = hybrid_mode();
        if mode == Hybrid::Off { return run(); }
        struct RestoreHybrid(Hybrid);
        impl Drop for RestoreHybrid {
            fn drop(&mut self) { HYBRID.set(self.0); }
        }
        let _restore = RestoreHybrid(HYBRID.replace(mode));
        return run();
    }
    thread_local! {
        static ENTRY_CONTROL: std::cell::Cell<Option<u16>> = const { std::cell::Cell::new(None) };
    }
    if ENTRY_CONTROL.replace(Some(control)) != Some(control) {
        rbo_diagnostics::line(format_args!("RBO_FPU_F64_ENTRY parent=00447720 cw={control:04x}"));
    }
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) { F64_COMPARE.set(self.0); }
    }
    let _restore = Restore(F64_COMPARE.replace(true));
    run()
}

// Carry the alternate result through register dependencies only. The actual
// guest always consumes the original extended operands, including after stores.
fn compare_binary(left: Slot, right: Slot, control: u16, op: Binary, expected: u128) -> f64 {
    if !F64_COMPARE.get() { return f64::NAN; }
    let chained = !left.shadow.is_nan() || !right.shadow.is_nan();
    let a = left.candidate().unwrap_or(left.bits);
    let b = right.candidate().unwrap_or(right.bits);
    let convert = |bits| {
        let rounded: rustc_apfloat::StatusAnd<Double> = X87DoubleExtended::from_bits(bits)
            .convert_r(Round::NearestTiesToEven, &mut false);
        (rounded.status == Status::OK)
            .then(|| f64::from_bits(rounded.value.to_bits() as u64))
            .filter(|v| v.is_finite())
    };
    let candidate = (|| {
        // Directed rounding and reserved precision use the existing x87 path.
        if control & 0x0c00 != 0 || control & 0x0300 == 0x0100 { return None; }
        let (a, b) = (convert(a)?, convert(b)?);
        let value = match op {
            Binary::Add => a + b,
            Binary::Subtract => a - b,
            Binary::Multiply => a * b,
            Binary::Divide => a / b,
            Binary::Atan2 => return None,
        };
        let value = if control & 0x0300 == 0 { (value as f32) as f64 } else { value };
        if !value.is_finite() { return None; }
        let extended: rustc_apfloat::StatusAnd<X87DoubleExtended> =
            Double::from_bits(value.to_bits() as u128).convert_r(Round::NearestTiesToEven, &mut false);
        Some((extended.value.to_bits(), value))
    })();
    if chained {
        record_impact(|i| {
            i.propagated += 1;
            match candidate {
                None => i.interrupted += 1,
                Some((bits, _)) if bits == expected => i.rejoined += 1,
                Some((bits, _)) => {
                    i.divergent += 1;
                    i.chain_f32_diff += u64::from(narrow(bits, Round::NearestTiesToEven)
                        != narrow(expected, Round::NearestTiesToEven));
                }
            }
        });
    }
    let (mut matched, mut different, mut skipped) = F64_COUNTS.get();
    match candidate {
        Some((bits, _)) if bits == expected => matched += 1,
        Some((bits, _)) => {
            different += 1;
            if narrow(bits, Round::NearestTiesToEven) != narrow(expected, Round::NearestTiesToEven) {
                record_impact(|i| i.narrowed_diff += 1);
            }
            if different <= 8 {
                rbo_diagnostics::line(format_args!(
                    "RBO_FPU_F64_DIFF parent=00447720 cw={control:04x} lhs={a:020x} rhs={b:020x} x87={expected:020x} candidate={bits:020x}"));
            }
        }
        None => skipped += 1,
    }
    F64_COUNTS.set((matched, different, skipped));
    let total = matched + different + skipped;
    if total == 1 || total % 4096 == 0 {
        rbo_diagnostics::line(format_args!(
            "RBO_FPU_F64 parent=00447720 cw={control:04x} matched={matched} different={different} skipped={skipped}"));
    }
    // Only a divergent result carries a candidate to its direct consumers.
    match candidate {
        Some((bits, value)) if bits != expected => value,
        _ => f64::NAN,
    }
}


#[derive(Clone, Copy, Default)]
struct Slot {
    // NaN marks an untracked result. The guest hash excludes diagnostics.
    shadow: f64,
    bits: u128,
    integer: Option<i32>,
}
impl Slot {
    fn exact(bits: u128) -> Self {
        Self { bits, integer: None, shadow: f64::NAN }
    }

    fn memory32(value: u32) -> Self {
        let double = Double::from_bits((f32::from_bits(value) as f64).to_bits() as u128);
        let wide: rustc_apfloat::StatusAnd<X87DoubleExtended> =
            double.convert_r(Round::NearestTiesToEven, &mut false);
        Self::exact(wide.value.to_bits())
    }

    fn candidate(&self) -> Option<u128> {
        if self.shadow.is_nan() || !compare_f64_active() { return None; }
        let extended: rustc_apfloat::StatusAnd<X87DoubleExtended> =
            Double::from_bits(self.shadow.to_bits() as u128)
                .convert_r(Round::NearestTiesToEven, &mut false);
        Some(extended.value.to_bits())
    }
}
/// Inline storage avoids an allocation on temporary operands and thread captures.
/// Slice access keeps the previous checked indexing/empty-stack behavior.
#[derive(Clone,Default)]
struct Stack { slots:[Slot;8], length:usize }
impl Stack {
    fn push(&mut self,value:Slot){assert!(self.length<8);self.slots[self.length]=value;self.length+=1;}
    fn pop(&mut self)->Option<Slot>{if self.length==0{None}else{self.length-=1;Some(self.slots[self.length])}}
}
impl std::ops::Deref for Stack {type Target=[Slot];fn deref(&self)->&[Slot]{&self.slots[..self.length]}}
impl std::ops::DerefMut for Stack {fn deref_mut(&mut self)->&mut[Slot]{&mut self.slots[..self.length]}}
#[derive(Clone)]
pub struct X87State {
    pub control: u16,
    pub status: u16,
    stack: Stack,
}
impl Default for X87State {
    fn default() -> Self {
        Self {
            control: 0x037f,
            status: 0,
            stack: Stack::default(),
        }
    }
}
impl X87State {
    pub(crate) fn update_snapshot_hash(&self, hash: &mut sha2::Sha256) {
        use sha2::Digest;
        hash.update(self.control.to_le_bytes());
        hash.update(self.status.to_le_bytes());
        hash.update((self.stack.len() as u64).to_le_bytes());
        for slot in self.stack.iter() {
            hash.update(slot.bits.to_le_bytes());
            hash.update([u8::from(slot.integer.is_some())]);
            hash.update(slot.integer.unwrap_or_default().to_le_bytes());
        }
    }
    /// Graphics-table finite FMUL/FSIN/FCOS/FPTAN; fixed arithmetic in isolated
    /// helper, never original instructions or an f64 intermediate. Unsupported
    /// control/operands fail before modifying the logical guest stack.
    pub fn graphics_operation(&mut self, operation: rbo_numeric_x87::Operation) -> Result<()> {
        self.wait()?;
        if matches!(operation, rbo_numeric_x87::Operation::Tan) && self.stack.len() == 8 {
            return Err("FPTAN needs an additional x87 stack slot".into());
        }
        let (bits, status) = rbo_numeric_x87::calculate(self.top_bits()?, self.control, operation)?;
        let conditions = if matches!(
            operation,
            rbo_numeric_x87::Operation::Multiply32(_)
                | rbo_numeric_x87::Operation::Divide32(_)
                | rbo_numeric_x87::Operation::ReverseDivide32(_)
        ) {
            0x200
        } else {
            0x600
        };
        self.status = (self.status & !conditions) | (status & conditions);
        self.exceptions(status & 0x3f)?;
        let shadow = if compare_f64_active() {
            use rbo_numeric_x87::Operation;
            let top = *self.stack.last().unwrap();
            match operation {
                Operation::Multiply32(v) => compare_binary(top, Slot::memory32(v), self.control, Binary::Multiply, bits),
                Operation::Divide32(v) => compare_binary(top, Slot::memory32(v), self.control, Binary::Divide, bits),
                Operation::ReverseDivide32(v) => compare_binary(Slot::memory32(v), top, self.control, Binary::Divide, bits),
                _ => {
                    if !top.shadow.is_nan() {
                        record_impact(|i| { i.propagated += 1; i.interrupted += 1; });
                    }
                    f64::NAN
                }
            }
        } else { f64::NAN };
        let slot = self.stack.last_mut().unwrap();
        slot.bits = bits;
        slot.shadow = shadow;
        slot.integer = None;
        if matches!(operation, rbo_numeric_x87::Operation::Tan) {
            // FPTAN pushes 1 without executing FILD: preserve the rounding C1
            // just reported by the transcendental operation.
            self.stack.push(Slot {
                shadow: f64::NAN,
                bits: 0x3fff8000000000000000,
                integer: Some(1),
            });
            self.set_top((self.status >> 11 & 7).wrapping_sub(1));
        }
        Ok(())
    }
    /// Exact widening without host float intermediates; special values use a
    /// fixed native FLD so denormal/invalid flags and NaN payloads are retained.
    #[inline]
    pub fn fld32(&mut self, value: u32) -> Result<()> {
        self.wait()?;
        let exponent = value >> 23 & 255;
        if exponent == 255 || (exponent == 0 && value & 0x7fffff != 0) {
            if self.stack.len()==8 {return Err("x87 stack overflow not implemented".into());}
            let (bits,status)=rbo_numeric_x87::calculate(0,self.control,rbo_numeric_x87::Operation::Load32(value))?;
            self.exceptions(status&0x3f)?;
            self.stack.push(Slot{bits,integer:None,shadow:f64::NAN});
            self.set_top((self.status>>11&7).wrapping_sub(1));self.status&=!0x200;
            return Ok(());
        }
        if self.stack.len() == 8 {
            return Err("x87 stack overflow not implemented".into());
        }
        // Widen normal/zero IEEE values exactly by rebiasing the exponent and
        // shifting the significand. No arithmetic or intermediate host float.
        let sign=u128::from(value>>31)<<79;
        let bits=if exponent==0{sign}else{sign|(u128::from(exponent+16256)<<64)|(u128::from((value&0x7fffff)|0x800000)<<40)};
        self.stack.push(Slot { bits, integer: None, shadow: f64::NAN });
        self.set_top((self.status >> 11 & 7).wrapping_sub(1));
        self.status &= !0x200;
        Ok(())
    }
    /// Fused generated expressions require an empty logical stack. The original
    /// per-instruction path handles every other history and exceptional input.
    pub(crate) fn try_sum_products32(&mut self,values:&[[u32;2]])->Option<u32>{
        if !self.is_empty()||self.wait().is_err(){return None;}
        let (value,status)=rbo_numeric_x87::sum_products32_sticky(self.control,self.status&0x20!=0,values)?;
        // The expression is balanced. TOP and C0/C2/C3 retain their incoming
        // virtual values; C1 comes from the last store, exceptions are sticky.
        self.status=(self.status&!0x200)|(status&0x200)|(status&0x3f);
        Some(value)
    }
    /// Balanced source matrix rows share one hardware setup. The same final
    /// store and sticky exceptions are observable as with individual rows.
    pub(crate) fn try_product_rows32<const N:usize,const T:usize>(&mut self,values:&[[[u32;2];T];N])->Option<[u32;N]>{
        if !self.is_empty()||self.wait().is_err(){return None;}
        let(output,status)=rbo_numeric_x87::product_rows32(self.control,self.status&0x20!=0,values)?;
        self.status=(self.status&!0x200)|(status&0x200)|(status&0x3f);Some(output)
    }
    #[inline(always)]
    pub(crate) fn try_matrix_product_rows32<const N: usize, const T: usize>(
        &mut self, input: &[u32; 32], plan: &impl MatrixPlan<N, T>,
    ) -> Option<[u32; N]> {
        if !self.is_empty() || self.control & 0x3f != 0x3f { return None; }
        let (output,status) = rbo_numeric_x87::matrix_product_rows32(
            self.control, self.status & 0x20 != 0, input, plan)?;
        self.status = (self.status & !0x200) | status;
        Some(output)
    }

    #[cfg(test)]
    pub(crate) fn try_depth_store_compare32(&mut self,values:&[[u32;2];3],translation:u32,threshold:u32)->Option<u32>{
        if !self.is_empty()||self.wait().is_err(){return None;}
        let(value,status)=rbo_numeric_x87::depth_store_compare32(self.control,values,translation,threshold)?;
        // Balanced virtual pushes/pops retain TOP. FCOMP defines C0/C2/C3,
        // clears C1, and compares the extended result before the final pop.
        self.status=(self.status&!0x4700)|(status&0x4500)|(status&0x3f);Some(value)
    }
    /// The vertex operations are balanced and only update x87 status.
    /// Roll status back if any operation needs the scalar fallback.
    pub(crate) fn try_vertex_transform32(
        &mut self,
        rows: &[[[u32; 2]; 3]; 3],
        translation: u32,
        threshold: u32,
    ) -> Option<[u32; 3]> {
        if !self.is_empty() || self.wait().is_err() { return None; }
        let (output, status) = rbo_numeric_x87::vertex_rows32(self.control, self.status & 0x20 != 0, rows, translation, threshold)?;
        self.status = (self.status & !0x4700) | status;
        Some(output)
    }
    pub(crate) fn try_project_axis32(&mut self,origin:i32,coordinate:u32,scale:i32)->Option<u32>{
        if self.len()!=1||self.wait().is_err(){return None;}
        let(value,status)=rbo_numeric_x87::project_axis32(self.control,self.top_bits().ok()?,origin,coordinate,scale)?;
        // Balanced two virtual pushes/pops retain depth and TOP. The last
        // FSTP ST(0) clears C1; other condition bits and exceptions are sticky.
        self.status=(self.status&!0x200)|(status&0x3f);Some(value)
    }

    #[inline]
    pub(crate) fn try_project_xy32<const POP_DEPTH: bool>(
        &mut self, origins: [i32; 2], coordinates: [u32; 2], scale: i32,
    ) -> Option<[u32; 2]> {
        let [depth] = &*self.stack else { return None };
        if self.status & 0x3f & !self.control != 0 { return None; }
        let (output, status) =
            rbo_numeric_x87::project_xy32(self.control, depth.bits, origins, coordinates, scale)?;
        self.status = (self.status & !0x200) | status;
        if POP_DEPTH {
            self.stack.pop();
            self.set_top((self.status >> 11 & 7) + 1);
        }
        Some(output)
    }

    /// 0040F825..0040F8A5. Keep both binary32 rounding boundaries.
    /// Neither numeric kernel writes virtual state if the other declines.
    #[inline]
    pub(crate) fn try_project_translated32(
        &mut self, origins: [i32; 2], coordinates: [u32; 2], scale: i32,
        translations: [u32; 2], divisor: u32,
    ) -> Option<[u32; 2]> {
        let [depth] = &*self.stack else { return None };
        if self.status & 0x3f & !self.control != 0 { return None; }
        let (output, status) = rbo_numeric_x87::project_translated32(
            self.control, depth.bits, origins, coordinates, scale, translations, divisor,
        )?;
        // FSTP ST(0) at 0040F864 pops depth and clears C1. The following
        // balanced offset operations preserve TOP and sticky exceptions.
        self.stack.pop();
        self.status = (self.status & !0x200) | status;
        self.set_top((self.status >> 11 & 7) + 1);
        Some(output)
    }

    #[inline]
    pub(crate) fn try_project_offsets32(
        &mut self, origin: i32, translations: [u32; 2], divisor: u32, scale: i32, coordinates: [u32; 2],
    ) -> Option<[u32; 2]> {
        if !self.is_empty() || self.wait().is_err() { return None; }
        let (results, status) =
            rbo_numeric_x87::project_offsets32(self.control, origin, translations, divisor, scale, coordinates)?;
        self.status = (self.status & !0x200) | status;
        Some(results)
    }

    pub(crate) fn try_project_offset32(&mut self,origin:i32,translation:u32,divisor:u32,scale:i32,coordinate:u32)->Option<u32>{
        if !self.is_empty()||self.wait().is_err(){return None;}
        let(value,status)=rbo_numeric_x87::project_offset32(self.control,origin,translation,divisor,scale,coordinate)?;
        // Two pushes/pops retain TOP; the final FSTP ST0 clears C1. Preserve
        // the other virtual conditions and already-sticky exception flags.
        self.status=(self.status&!0x200)|(status&0x3f);Some(value)
    }
    pub fn change_sign(&mut self) -> Result<()> {
        self.wait()?;
        let slot = self.stack.last_mut().ok_or("Empty x87 stack")?;
        slot.shadow = -slot.shadow;
        slot.bits ^= 1u128 << 79;
        slot.integer = None;
        self.status &= !0x200;
        Ok(())
    }
    /// Register arithmetic retains both extended operands until a single rounded
    /// operation. Pop variants write their destination before advancing TOP.
    pub fn binary_register(&mut self, destination: usize, source: usize,
        operation: rbo_numeric_x87::Binary, reverse: bool, pop: bool) -> Result<()> {
        self.wait()?;
        let len = self.stack.len();
        let dst = len.checked_sub(destination + 1).ok_or("Empty x87 destination register")?;
        let src = len.checked_sub(source + 1).ok_or("Empty x87 source register")?;
        let (mut a, mut b) = (self.stack[dst].bits, self.stack[src].bits);
        if reverse { std::mem::swap(&mut a, &mut b); }
        let (bits, status) = graphics_binary(a, b, self.control, operation)?;
        let (left, right) = if reverse { (src, dst) } else { (dst, src) };
        let shadow = compare_binary(self.stack[left], self.stack[right], self.control, operation, bits);
        self.status = (self.status & !0x200) | (status & 0x200);
        self.exceptions(status & 0x3f)?;
        self.stack[dst] = Slot { bits, integer: None, shadow };
        if pop { self.stack.pop(); self.set_top((self.status >> 11 & 7) + 1); }
        Ok(())
    }
    pub fn absolute(&mut self) -> Result<()> {
        self.wait()?;
        let slot = self.stack.last_mut().ok_or("Empty x87 stack")?;
        slot.shadow = slot.shadow.abs();
        slot.bits &= !(1u128 << 79); slot.integer = None;
        self.status &= !0x200;
        Ok(())
    }
    pub fn exchange_register(&mut self, index: usize) -> Result<()> {
        self.wait()?;
        let a = self.stack.len().checked_sub(1).ok_or("Empty x87 stack")?;
        let b = self.stack.len().checked_sub(index + 1).ok_or("Empty x87 register")?;
        self.stack.swap(a, b); self.status &= !0x200;
        Ok(())
    }
    pub fn store_register(&mut self, index: usize, pop: bool) -> Result<()> {
        self.wait()?;
        let dst = self.stack.len().checked_sub(index + 1).ok_or("Empty x87 register")?;
        self.stack[dst] = self.stack.last().ok_or("Empty x87 stack")?.clone();
        self.status &= !0x200;
        if pop { self.stack.pop(); self.set_top((self.status >> 11 & 7) + 1); }
        Ok(())
    }
    pub fn fld64(&mut self, value: u64) -> Result<()> {
        self.wait()?;
        let exponent = value >> 52 & 0x7ff;
        if exponent == 0x7ff || (exponent == 0 && value & 0xfffffffffffff != 0) {
            return Err("FLD f64 requires reviewed finite normal/zero".into());
        }
        if self.stack.len() == 8 { return Err("x87 stack overflow not implemented".into()); }
        let sign=u128::from(value>>63)<<79;
        let bits=if exponent==0{sign}else{sign|(u128::from(exponent+15360)<<64)|(u128::from((value&0xfffffffffffff)|(1u64<<52))<<11)};
        self.stack.push(Slot { bits, integer: None, shadow: f64::NAN });
        self.set_top((self.status >> 11 & 7).wrapping_sub(1)); self.status &= !0x200;
        Ok(())
    }
    /// Widen memory operands exactly without constructing a temporary8-slot
    /// FPU. FILD32 and finite-normal/zero FLD64 do not round at guest PC/RC.
    /// Preserve the previous invalid-f64 error before testing the target stack.
    pub fn integer_binary(&mut self, value: i32, operation: rbo_numeric_x87::Binary) -> Result<()> {
        let n=value.unsigned_abs();
        let bits=if n==0{0}else{let e=31-n.leading_zeros();((value<0)as u128)<<79|u128::from(16383+e)<<64|u128::from(n)<<(63-e)};
        self.binary_bits(bits, operation)
    }
    pub fn binary64(&mut self, value: u64, operation: rbo_numeric_x87::Binary) -> Result<()> {
        let exponent=value>>52&0x7ff;
        if exponent==0x7ff||(exponent==0&&value&0xfffffffffffff!=0){return Err("FLD f64 requires reviewed finite normal/zero".into());}
        let sign=u128::from(value>>63)<<79;
        let bits=if exponent==0{sign}else{sign|(u128::from(exponent+15360)<<64)|(u128::from((value&0xfffffffffffff)|(1u64<<52))<<11)};
        self.binary_bits(bits, operation)
    }
    pub fn atan_pop(&mut self) -> Result<()> {
        self.binary_register(1,0,Binary::Atan2,false,true)
    }
    /// FST(P) m64 uses RC, independently of register arithmetic precision.
    pub fn store64(&mut self, pop: bool) -> Result<u64> {
        self.wait()?;
        let bits = self.top_bits()?;
        let source = X87DoubleExtended::from_bits(bits);
        let converted: rustc_apfloat::StatusAnd<Double> = source.convert_r(self.round(), &mut false);
        let mut exceptions=0u16;
        if converted.status.contains(Status::INVALID_OP) {exceptions|=1;}
        if converted.status.contains(Status::OVERFLOW) {exceptions|=8;}
        if converted.status.contains(Status::UNDERFLOW) {exceptions|=16;}
        if converted.status.contains(Status::INEXACT) {exceptions|=32;}
        let magnitude=bits & ((1u128<<79)-1);
        if magnitude >= ((17407u128<<64)|(1u128<<63)) && magnitude>>64<0x7fff {exceptions|=8|32;}
        self.status &= !0x200;
        if converted.status.contains(Status::INEXACT) && !converted.value.is_nan() {
            let widened: rustc_apfloat::StatusAnd<X87DoubleExtended> =
                converted.value.convert_r(Round::NearestTiesToEven,&mut false);
            if widened.value.to_bits() & ((1u128<<79)-1)>magnitude {self.status|=0x200;}
        }
        self.exceptions(exceptions)?;
        if pop {self.stack.pop();self.set_top((self.status>>11&7)+1);}
        Ok(converted.value.to_bits() as u64)
    }
    fn binary_bits(&mut self, operand: u128, operation: rbo_numeric_x87::Binary) -> Result<()> {
        self.wait()?;
        let top = self.top_bits()?;
        let (bits, status) = graphics_binary(top, operand, self.control, operation)?;
        let shadow = compare_binary(*self.stack.last().unwrap(), Slot::exact(operand), self.control, operation, bits);
        self.status = (self.status & !0x200) | (status & 0x200); self.exceptions(status & 0x3f)?;
        *self.stack.last_mut().unwrap() = Slot { bits, integer: None, shadow }; Ok(())
    }
    pub fn add_and_pop(&mut self) -> Result<()> {
        self.wait()?;
        let len = self.stack.len();
        if len < 2 {
            return Err("FADDP requires two x87 values".into());
        }
        let (bits, status) = rbo_numeric_x87::add80(
            self.stack[len - 2].bits,
            self.stack[len - 1].bits,
            self.control,
        )?;
        self.status = (self.status & !0x200) | (status & 0x200);
        self.exceptions(status & 0x3f)?;
        let shadow = compare_binary(self.stack[len - 2], self.stack[len - 1], self.control, Binary::Add, bits);
        self.stack.pop();
        let slot = self.stack.last_mut().unwrap();
        slot.bits = bits;
        slot.shadow = shadow;
        slot.integer = None;
        self.set_top((self.status >> 11 & 7) + 1);
        Ok(())
    }
    pub fn add32(&mut self, value: u32) -> Result<()> {
        self.wait()?;
        let mut operand = Self::default();
        operand.control=self.control;
        operand.fld32(value)?;
        self.exceptions(operand.status&0x3f)?;
        let (bits, status) =
            rbo_numeric_x87::add80(self.top_bits()?, operand.top_bits()?, self.control)?;
        self.status = (self.status & !0x200) | (status & 0x200);
        self.exceptions(status & 0x3f)?;
        let shadow = compare_binary(*self.stack.last().unwrap(), *operand.stack.last().unwrap(), self.control, Binary::Add, bits);
        let slot = self.stack.last_mut().unwrap();
        slot.bits = bits;
        slot.shadow = shadow;
        slot.integer = None;
        Ok(())
    }
    /// The source FCOMP zero is exact for finite normal values and signed
    /// zero. Preserve the FNSTSW observation before the optional reciprocal.
    pub(crate) fn try_reciprocal_depth32(&self, depth: u32) -> Option<(u32, u16, u16)> {
        if !self.is_empty() || self.wait().is_err() { return None; }
        let zero = depth & 0x7fff_ffff == 0;
        let condition = if zero { 0x4000 } else if depth >> 31 != 0 { 0x100 } else { 0 };
        let compared = (self.status & !0x4700) | condition;
        if zero { return Some((0x3f800000, compared, compared)); }
        let (result, status) = rbo_numeric_x87::reciprocal_depth32(self.control, depth)?;
        Some((result, compared, (compared & !0x200) | status))
    }

    pub fn divide32(&mut self, value: u32) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::Divide32(value))
    }
    pub fn reverse_divide32(&mut self, value: u32) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::ReverseDivide32(value))
    }
    /// Finite memory minus ST0. Sign change is exact; round once in ADD.
    /// Stage in a clone so an unsupported operand leaves state unchanged.
    pub fn reverse_subtract32(&mut self, value: u32) -> Result<()> {
        let mut candidate = self.clone();
        candidate.change_sign()?;
        candidate.add32(value)?;
        *self = candidate;
        Ok(())
    }
    #[inline]
    pub fn compare32_pop(&mut self, value: u32) -> Result<()> {
        self.compare32(value, 1)
    }
    pub fn compare32(&mut self, value: u32, pops: usize) -> Result<()> {
        self.wait()?;
        let exponent = (value >> 23) & 255;
        if (1..=254).contains(&exponent) || value & 0x7fff_ffff == 0 {
            let sign = u128::from(value >> 31) << 79;
            let bits = if exponent == 0 { sign } else {
                sign | (u128::from(exponent + 16256) << 64)
                    | (u128::from((value & 0x7f_ffff) | 0x80_0000) << 40)
            };
            return self.compare_bits(bits,pops,None);
        }
        let mut operand = Self::default();
        operand.control=self.control;
        operand.fld32(value)?;
        self.exceptions(operand.status&0x3f)?;
        self.compare_bits(operand.top_bits()?, pops, None)
    }
    pub fn compare_register(&mut self, index: usize, pops: usize) -> Result<()> {
        self.wait()?;
        let source = self.stack.len().checked_sub(index + 1).ok_or("Empty x87 compare register")?;
        self.compare_bits(self.stack[source].bits, pops, self.stack[source].candidate())
    }
    // Canonical finite x87 magnitudes sort lexicographically. Preserve all
    // 64 significand bits, the equality of signed zeros and unordered handling.
    #[inline]
    fn ordered80(a:u128,b:u128) -> Option<std::cmp::Ordering> {
        const SIGN:u128 = 1 << 79;
        let normal = |bits:u128| bits >> 80 == 0 && (bits & (SIGN-1) == 0 ||
            ((1..0x7fff).contains(&((bits >> 64) & 0x7fff)) && bits & (1 << 63) != 0));
        if normal(a) && normal(b) {
            let key = |bits:u128| if bits & SIGN == 0 { SIGN + bits } else { SIGN - (bits & (SIGN-1)) };
            Some(key(a).cmp(&key(b)))
        } else {
            X87DoubleExtended::from_bits(a).partial_cmp(&X87DoubleExtended::from_bits(b))
        }
    }
    fn compare_bits(&mut self, operand: u128, pops: usize, rhs: Option<u128>) -> Result<()> {
        if pops > self.stack.len() { return Err("Empty x87 compare pop".into()); }
        let lhs = self.top_bits()?;
        let left = self.stack.last().unwrap().candidate();
        if left.is_some() || rhs.is_some() {
            let changed = Self::ordered80(left.unwrap_or(lhs), rhs.unwrap_or(operand))
                != Self::ordered80(lhs, operand);
            record_impact(|i| {
                i.comparisons += 1;
                i.condition_diff += u64::from(changed);
            });
        }
        let condition = match Self::ordered80(lhs,operand) {
            Some(std::cmp::Ordering::Less) => 0x100,
            Some(std::cmp::Ordering::Equal) => 0x4000,
            Some(std::cmp::Ordering::Greater) => 0,
            None => {
                if self.control&1==0 {return Err("Unmasked unordered x87 compare not implemented".into());}
                self.exceptions(1)?;0x4500
            },
        };
        self.status = (self.status & !0x4700) | condition;
        for _ in 0..pops { self.stack.pop(); self.set_top((self.status >> 11 & 7) + 1); }
        Ok(())
    }
    pub fn duplicate_register(&mut self, index: usize) -> Result<()> {
        self.wait()?;
        if self.stack.len() == 8 {
            return Err("x87 stack overflow not implemented".into());
        }
        let offset = self
            .stack
            .len()
            .checked_sub(index + 1)
            .ok_or("Empty x87 source register")?;
        self.stack.push(self.stack[offset].clone());
        self.set_top((self.status >> 11 & 7).wrapping_sub(1));
        self.status &= !0x200;
        Ok(())
    }
    pub fn multiply32(&mut self, value: u32) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::Multiply32(value))
    }
    pub fn sin(&mut self) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::Sin)
    }
    pub fn cos(&mut self) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::Cos)
    }
    pub fn tan(&mut self) -> Result<()> {
        self.graphics_operation(rbo_numeric_x87::Operation::Tan)
    }
    pub fn duplicate_top(&mut self) -> Result<()> {
        self.wait()?;
        let slot = self.stack.last().ok_or("Empty x87 stack")?.clone();
        if self.stack.len() == 8 {
            return Err("x87 stack overflow not implemented".into());
        }
        self.stack.push(slot);
        self.set_top((self.status >> 11 & 7).wrapping_sub(1));
        self.status &= !0x200;
        Ok(())
    }
    pub fn discard_top(&mut self) -> Result<()> {
        self.wait()?;
        self.stack.pop().ok_or("Empty x87 stack")?;
        self.set_top((self.status >> 11 & 7) + 1);
        self.status &= !0x200;
        Ok(())
    }
    pub fn len(&self) -> usize {
        self.stack.len()
    }
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
    pub fn top_bits(&self) -> Result<u128> {
        self.stack
            .last()
            .map(|s| s.bits)
            .ok_or_else(|| "Empty x87 stack".into())
    }
    fn round(&self) -> Round {
        match self.control >> 10 & 3 {
            0 => Round::NearestTiesToEven,
            1 => Round::TowardNegative,
            2 => Round::TowardPositive,
            _ => Round::TowardZero,
        }
    }
    #[inline]
    pub fn wait(&self) -> Result<()> {
        if self.status & 0x3f & !self.control != 0 {
            Err("Pending unmasked x87 exception".into())
        } else {
            Ok(())
        }
    }
    fn exceptions(&mut self, bits: u16) -> Result<()> {
        self.status |= bits;
        if bits & !self.control & 0x3f != 0 {
            self.status |= 0x8080;
            return Err("Unmasked x87 exception; timer cut stops".into());
        }
        Ok(())
    }
    fn set_top(&mut self, top: u16) {
        self.status = (self.status & !0x3800) | ((top & 7) << 11);
    }
    /// Exact signed integer load. PC does not round FILD.
    #[inline]
    pub fn fild32(&mut self, value: i32) -> Result<()> {
        self.fild64(i64::from(value))
    }
    /// All signed 64-bit integers fit the explicit 64-bit x87 significand.
    /// Preserve the i32-only rational-history contract for later FIDIV32.
    #[inline]
    pub fn fild64(&mut self, value: i64) -> Result<()> {
        self.wait()?;
        if self.stack.len() == 8 {
            return Err("x87 stack overflow not implemented".into());
        }
        let n = value.unsigned_abs();
        let bits = if n == 0 {
            0
        } else {
            // Normalize in one native word; the full x87 significand fits u64.
            let shift = n.leading_zeros();
            ((value < 0) as u128) << 79 | u128::from(16383 + 63 - shift) << 64 | u128::from(n << shift)
        };
        self.stack.push(Slot {
            shadow: f64::NAN,
            bits,
            integer: i32::try_from(value).ok(),
        });
        let top = self.status >> 11 & 7;
        self.set_top(top.wrapping_sub(1));
        self.status &= !0x200;
        Ok(())
    }
    /// Retain the verified rational path for an exact i32 load. After prior
    /// arithmetic, divide the extended value by an exactly widened i32 once.
    pub fn fidiv32(&mut self, denominator: i32) -> Result<()> {
        self.wait()?;
        let Some(numerator) = self.stack.last().ok_or("Empty x87 stack")?.integer else {
            return self.integer_binary(denominator,Binary::Divide);
        };
        let precision = match self.control >> 8 & 3 {
            0 => 24,
            2 => 53,
            3 => 64,
            _ => return Err("Reserved x87 precision control".into()),
        };
        self.status &= !0x200;
        let negative = (numerator < 0) ^ (denominator < 0);
        let sign = (negative as u128) << 79;
        let (bits, exception) = if denominator == 0 {
            if numerator == 0 {
                (0xffffc000000000000000u128, 1)
            } else {
                (sign | 0x7fff8000000000000000u128, 4)
            }
        } else if numerator == 0 {
            (sign, 0)
        } else {
            let n = u128::from(numerator.unsigned_abs());
            let d = u128::from(denominator.unsigned_abs());
            let mut exponent = (127 - n.leading_zeros()) as i32 - (127 - d.leading_zeros()) as i32;
            if (exponent >= 0 && n < (d << exponent)) || (exponent < 0 && (n << (-exponent)) < d) {
                exponent -= 1;
            }
            let shift = precision - 1 - exponent;
            let (scaled, divisor) = if shift >= 0 {
                (n << shift, d)
            } else {
                (n, d << (-shift))
            };
            let mut significand = scaled / divisor;
            let remainder = scaled % divisor;
            let increment = match self.control >> 10 & 3 {
                0 => remainder * 2 > divisor || (remainder * 2 == divisor && significand & 1 != 0),
                1 => negative && remainder != 0,
                2 => !negative && remainder != 0,
                _ => false,
            };
            if increment {
                significand += 1;
                self.status |= 0x200;
            }
            if significand == 1u128 << precision {
                significand >>= 1;
                exponent += 1;
            }
            (
                sign | ((exponent + 16383) as u128) << 64 | (significand << (64 - precision)),
                if remainder != 0 { 32 } else { 0 },
            )
        };
        self.exceptions(exception)?;
        let shadow = if compare_f64_active() {
            let divisor = Double::from_bits((denominator as f64).to_bits() as u128);
            let wide: rustc_apfloat::StatusAnd<X87DoubleExtended> =
                divisor.convert_r(Round::NearestTiesToEven, &mut false);
            compare_binary(*self.stack.last().unwrap(), Slot::exact(wide.value.to_bits()),
                self.control, Binary::Divide, bits)
        } else { f64::NAN };
        let slot = self.stack.last_mut().unwrap();
        slot.bits = bits;
        slot.shadow = shadow;
        slot.integer = None;
        Ok(())
    }
    /// Store rounding is independent of PC; RC controls reduction to binary32.
    #[inline]
    pub fn fstp32(&mut self) -> Result<u32> {
        self.store32(true)
    }
    /// CRT 0047010C forces round-toward-zero. For normal magnitudes below
    /// 2^63, discarded significand bits determine precision exactly. No host
    /// float conversion, stack clone or control-word change is necessary.
    #[inline(always)]
    pub(crate) fn try_truncate_pop(&mut self) -> Option<u64> {
        let index = self.stack.length.checked_sub(1)?;
        if self.stack.slots.get(index)?.candidate().is_some() {
            return self.truncate_pop_general();
        }
        let bits = self.stack.slots.get(index)?.bits;
        let exponent = ((bits >> 64) & 0x7fff) as i32;
        let significand = bits as u64;
        if self.status & !self.control & 0x3f != 0 { return None; }
        let (value, inexact) = if exponent == 0 && significand == 0 {
            (0, false)
        } else if exponent > 0 && exponent < 16383 + 63 && significand >> 63 == 1 {
            if exponent < 16383 {
                (0, true)
            } else {
                let shift = 16383 + 63 - exponent;
                let magnitude = significand >> shift;
                let value = if bits >> 79 != 0 { magnitude.wrapping_neg() } else { magnitude };
                (value, significand.trailing_zeros() < shift as u32)
            }
        } else {
            return self.truncate_pop_general();
        };
        if inexact && self.control & 0x20 == 0 { return None; }
        self.status = (self.status & !0x200) | if inexact { 0x20 } else { 0 };
        self.stack.length = index;
        self.set_top((self.status >> 11 & 7) + 1);
        Some(value)
    }

    #[cold]
    #[inline(never)]
    fn truncate_pop_general(&mut self) -> Option<u64> {
        // Preserve the original conversion for special encodings and limits.
        let (control, status) = (self.control, self.status);
        self.control |= 0x0c00;
        let result = self.fistp64().ok();
        self.control = control;
        if result.is_none() { self.status = status; }
        result
    }

    /// Rounded signed 64-bit store. Masked invalid returns x87 integer indefinite.
    pub fn fistp64(&mut self) -> Result<u64> {
        self.wait()?;
        let bits = self.top_bits()?;
        let result = X87DoubleExtended::from_bits(bits).to_i128_r(64, self.round(), &mut false);
        let invalid = result.status.contains(Status::INVALID_OP);
        let inexact = result.status.contains(Status::INEXACT);
        self.status &= !0x200;
        if inexact && !invalid {
            let n = result.value.unsigned_abs();
            let rounded_magnitude = if n == 0 {
                0
            } else {
                let e = 127 - n.leading_zeros();
                (u128::from(16383 + e) << 64) | (n << (63 - e))
            };
            if rounded_magnitude > bits & ((1u128 << 79) - 1) {
                self.status |= 0x200;
            }
        }
        self.exceptions(if invalid {
            1
        } else if inexact {
            32
        } else {
            0
        })?;
        if let Some(bits) = self.stack.last().unwrap().candidate() {
            let alt = X87DoubleExtended::from_bits(bits).to_i128_r(64, self.round(), &mut false);
            let alt_invalid = alt.status.contains(Status::INVALID_OP);
            let changed = invalid != alt_invalid || (!invalid && alt.value != result.value);
            record_impact(|i| {
                i.integers += 1;
                i.integer_diff += u64::from(changed);
            });
        }
        self.stack.pop();
        self.set_top((self.status >> 11 & 7) + 1);
        Ok(if invalid {
            1u64 << 63
        } else {
            result.value as u64
        })
    }
    #[inline]
    pub(crate) fn traced_store32(&mut self, pop: bool, pc: u32, destination: u32) -> Result<u32> {
        let alt = self.stack.last().and_then(Slot::candidate).map(|bits| narrow(bits, self.round()));
        let actual = self.store32(pop)?;
        if let Some(candidate) = alt.filter(|&bits| bits != actual) {
            rbo_diagnostics::line(format_args!(
                "RBO_FPU_STORE_DIFF parent=00447720 pc={pc:08x} destination={destination:08x} x87={actual:08x} candidate={candidate:08x}"));
        }
        Ok(actual)
    }
    pub fn fst32(&mut self) -> Result<u32> {
        self.store32(false)
    }
    #[inline]
    fn store32(&mut self, pop: bool) -> Result<u32> {
        let candidate = self.stack.last().and_then(Slot::candidate);
        let value = self.store32_native(pop)?;
        if let Some(bits) = candidate {
            let changed = narrow(bits, self.round()) != value;
            record_impact(|i| {
                i.stores += 1;
                i.store_diff += u64::from(changed);
            });
        }
        Ok(value)
    }

    #[inline]
    fn store32_native(&mut self, pop: bool) -> Result<u32> {
        self.wait()?;
        let bits=self.top_bits()?;
        // Both signed zeros narrow exactly, including under directed rounding.
        if bits == 0 || bits == (1u128 << 79) {
            self.status &= !0x200;
            if pop { self.stack.pop(); self.set_top((self.status >> 11 & 7) + 1); }
            return Ok((bits >> 48) as u32);
        }
        let exponent=((bits>>64)&0x7fff)as u32;
        let significand=bits as u64;
        // Common finite range: integer rounding of the low40 significand bits.
        // Underflow, overflow, NaNs, infinities and noncanonical inputs retain
        // the established general path below, including its exception behavior.
        if bits>>80==0 && (16257..=16510).contains(&exponent) && significand>>63==1 {
            let mut e=exponent-16256;let mut high=(significand>>40)as u32;
            let remainder=significand&((1u64<<40)-1);let negative=bits>>79!=0;
            // Exact normal narrowing has no rounding/exception work for any RC.
            if remainder == 0 {
                self.status &= !0x200;
                if pop { self.stack.pop(); self.set_top((self.status >> 11 & 7) + 1); }
                return Ok(((negative as u32)<<31)|(e<<23)|(high&0x7fffff));
            }
            let increment=match self.control>>10&3 {
                0=>remainder>(1u64<<39)||(remainder==(1u64<<39)&&high&1!=0),
                1=>negative&&remainder!=0,2=>!negative&&remainder!=0,_=>false,
            };
            if increment{high+=1;if high==1<<24{high>>=1;e+=1;}}
            if e<255 {
                self.status&=!0x200;if increment{self.status|=0x200;}
                self.exceptions(if remainder!=0{32}else{0})?;
                if pop{self.stack.pop();self.set_top((self.status>>11&7)+1);}
                return Ok(((negative as u32)<<31)|(e<<23)|(high&0x7fffff));
            }
        }
        self.store32_general(pop)
    }
    #[cold]
    fn store32_general(&mut self, pop: bool) -> Result<u32> {
        self.wait()?;
        let bits = self.top_bits()?;
        let converted: rustc_apfloat::StatusAnd<Single> =
            X87DoubleExtended::from_bits(bits).convert_r(self.round(), &mut false);
        let mut exceptions = 0;
        for (flag, bit) in [
            (Status::INVALID_OP, 1),
            (Status::OVERFLOW, 8),
            (Status::UNDERFLOW, 16),
            (Status::INEXACT, 32),
        ] {
            if converted.status.contains(flag) {
                exceptions |= bit;
            }
        }
        // rustc_apfloat can return only INEXACT when directed narrowing of a
        // finite value >=2^128 saturates to f32::MAX. x87 also raises overflow.
        // Confirmed by own i686/x64 UV arithmetic fixtures under every PC/RC.
        let magnitude = bits & ((1u128 << 79) - 1);
        if magnitude >= ((16511u128 << 64) | (1u128 << 63)) && magnitude >> 64 < 0x7fff {
            exceptions |= 8 | 32;
        }
        self.status &= !0x200;
        if converted.status.contains(Status::INEXACT) && !converted.value.is_nan() {
            let widened: rustc_apfloat::StatusAnd<X87DoubleExtended> = converted
                .value
                .convert_r(Round::NearestTiesToEven, &mut false);
            let magnitude_mask = (1u128 << 79) - 1;
            if widened.value.to_bits() & magnitude_mask > bits & magnitude_mask {
                self.status |= 0x200;
            }
        }
        self.exceptions(exceptions)?;
        if pop {
            self.stack.pop();
            let top = self.status >> 11 & 7;
            self.set_top(top + 1);
        }
        Ok(converted.value.to_bits() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_exact_products_against_extended_precision() {
        let values = [0x00800000u32, 0x3f800001, 0xbf7fffff, 0x7f7fffff, 0x80800000];
        for a in values {
            for b in values {
                let left = Slot::memory32(a).bits;
                let right = Slot::memory32(b).bits;
                let expected = rbo_numeric_x87::binary80(left, right, 0x037f, Binary::Multiply).unwrap();
                assert_eq!(exact_product(left, right, 0x037f), Some(expected.0));
                assert_eq!(expected.1 & 0x23f, 0);
                assert_eq!(exact_product(left | 1, right, 0x037f), None);
                assert_eq!(exact_product(left, right, 0x007f), None);
            }
        }
    }

    #[test]
    fn cancellation_exposes_a_difference_hidden_by_single_precision() {
        std::thread::spawn(|| {
            F64_COMPARE.set(true);
            let mut f = X87State::default();
            let delta = 2.0_f64.powi(-54);
            f.fld64(1.0_f64.to_bits()).unwrap();
            f.binary64(delta.to_bits(), Binary::Add).unwrap();
            assert_eq!(f.fst32().unwrap(), 1.0_f32.to_bits());
            assert_eq!(IMPACT.get().store_diff, 0);
            f.binary64(1.0_f64.to_bits(), Binary::Subtract).unwrap();
            assert_eq!(f.fstp32().unwrap(), (delta as f32).to_bits());
            let impact = IMPACT.get();
            assert_eq!(impact.propagated, 1);
            assert_eq!(impact.chain_f32_diff, 1);
            assert_eq!(impact.store_diff, 1);
        }).join().unwrap();
    }

    #[test]
    fn zero_stores_match_general_conversion() {
        for sign in [0, 0x80000000u32] {
            for rounding in 0..4 {
                for pop in [false, true] {
                    let mut fast = X87State::default();
                    fast.control |= rounding << 10;
                    fast.fld32(sign).unwrap();
                    fast.status |= 0x220;
                    let mut reference = fast.clone();
                    assert_eq!(fast.store32(pop), reference.store32_general(pop));
                    assert_eq!((fast.status, fast.len()), (reference.status, reference.len()));
                }
            }
        }
    }

    #[test]
    fn exact_order_matches_extended_comparison() {
        let mut values = vec![0u128, 1 << 79, 1, (0x7fff_u128<<64)|(1<<63)];
        for e in [1u128, 16257, 16383, 16510, 32766] {
            for sign in [0, 1u128<<79] {
                for mantissa in [1u128<<63,(1u128<<63)+1,u64::MAX as u128] {
                    values.push(sign|(e<<64)|mantissa);
                }
            }
        }
        for &a in &values { for &b in &values {
            assert_eq!(X87State::ordered80(a,b),X87DoubleExtended::from_bits(a).partial_cmp(&X87DoubleExtended::from_bits(b)));
        }}
    }
    #[test]
    fn register_arithmetic_exchange_compare_and_pop_preserve_stack_layout() {
        let mut f=X87State::default();
        f.fld32(3f32.to_bits()).unwrap(); f.fld32(2f32.to_bits()).unwrap();
        f.binary_register(1,0,Binary::Subtract,false,true).unwrap();
        assert_eq!(f.fst32().unwrap(),1f32.to_bits()); assert_eq!(f.len(),1);
        f.fld32(4f32.to_bits()).unwrap(); f.exchange_register(1).unwrap();
        f.binary_register(0,1,Binary::Divide,true,false).unwrap();
        assert_eq!(f.fst32().unwrap(),4f32.to_bits()); assert_eq!(f.len(),2);
        f.compare_register(1,2).unwrap(); assert_eq!(f.status&0x4700,0x4000);
        assert_eq!(f.status&0x3800,0); assert!(f.is_empty());
        f.fld64((-1.5f64).to_bits()).unwrap(); f.absolute().unwrap();
        f.integer_binary(2,Binary::Multiply).unwrap();
        assert_eq!(f.fst32().unwrap(),3f32.to_bits());
        f.binary64(2f64.to_bits(),Binary::Multiply).unwrap();
        assert_eq!(f.fst32().unwrap(),6f32.to_bits());
        f.fld32(8f32.to_bits()).unwrap(); f.store_register(1,true).unwrap();
        assert_eq!(f.fstp32().unwrap(),8f32.to_bits()); assert!(f.is_empty());
    }
    #[test]
    fn invalid_register_operands_do_not_change_stack_or_status() {
        let mut f=X87State::default();f.fild32(7).unwrap();
        let before=f.top_bits().unwrap();let status=f.status;
        assert!(f.binary_register(0,1,Binary::Add,false,false).is_err());
        assert!(f.exchange_register(2).is_err());assert!(f.store_register(2,true).is_err());
        assert!(f.compare_register(0,2).is_err());assert!(f.fld64(f64::NAN.to_bits()).is_err());
        assert_eq!(f.top_bits().unwrap(),before);assert_eq!(f.len(),1);assert_eq!(f.status,status);
    }
    #[test]
    fn atan_quadrants_and_double_store_rounding_do_not_use_single_precision() {
        let mut f=X87State::default();f.fld32(1f32.to_bits()).unwrap();f.fld32(0).unwrap();
        f.atan_pop().unwrap();assert_eq!(f.len(),1);
        assert_eq!(f.store64(true).unwrap(),std::f64::consts::FRAC_PI_2.to_bits());
        assert_eq!(f.status&0x3800,0);
        for (rounding,expected,c1) in [(0,0x4340000000000000,0),(0x800,0x4340000000000001,0x200)] {
            let mut f=X87State::default();f.control=0x037f|rounding;
            f.fild64((1i64<<53)+1).unwrap();
            assert_eq!(f.store64(false).unwrap(),expected);assert_eq!(f.status&0x220,0x20|c1);
            assert_eq!(f.len(),1);f.store64(true).unwrap();assert!(f.is_empty());
        }
        let mut f=X87State::default();f.control&=!0x20;f.fild64((1i64<<53)+1).unwrap();
        let original=f.top_bits().unwrap();assert!(f.store64(true).is_err());
        assert_eq!(f.top_bits().unwrap(),original);assert_eq!(f.len(),1);assert_eq!(f.status&0x80a0,0x80a0);
    }
    #[test]
    fn uv_memory_add_nonpop_store_register_copy_compare_and_division() {
        let mut f = X87State::default();
        f.fld32(0.25f32.to_bits()).unwrap();
        f.add32(0.5f32.to_bits()).unwrap();
        assert_eq!(f.fst32().unwrap(), 0.75f32.to_bits());
        assert_eq!(f.len(), 1);
        f.fld32(1f32.to_bits()).unwrap();
        f.duplicate_register(1).unwrap();
        assert_eq!(f.fstp32().unwrap(), 0.75f32.to_bits());
        f.divide32(2f32.to_bits()).unwrap();
        assert_eq!(f.fstp32().unwrap(), 0.5f32.to_bits());
        f.compare32_pop(0.75f32.to_bits()).unwrap();
        assert_eq!(f.status & 0x4700, 0x4000);
        assert!(f.is_empty());
        assert!(f.duplicate_register(1).is_err());
        f.fld32(0f32.to_bits()).unwrap();
        f.compare32_pop((-0f32).to_bits()).unwrap();
        assert_eq!(f.status & 0x4700, 0x4000);
    }
    #[test]
    fn camera_load_sign_add_and_empty_stack_are_checked() {
        let mut f = X87State::default();
        f.fld32(1f32.to_bits()).unwrap();
        f.fld32(0.5f32.to_bits()).unwrap();
        f.change_sign().unwrap();
        f.add_and_pop().unwrap();
        assert_eq!(f.fstp32().unwrap(), 0.5f32.to_bits());
        assert!(f.is_empty());
        f.fld32((-0.0f32).to_bits()).unwrap();
        f.change_sign().unwrap();
        assert_eq!(f.fstp32().unwrap(), 0);
        assert!(f.add_and_pop().is_err());
        f.fld32(f32::NAN.to_bits()).unwrap();
        assert_eq!(f.fstp32().unwrap()&0x7fc00000,0x7fc00000);
        f.fld32(1).unwrap();assert_eq!(f.fstp32().unwrap(),1);assert_ne!(f.status&2,0);
    }
    #[test]
    fn exceptional_multiply_propagates_through_add_store_and_unordered_compare() {
        let mut f=X87State::default();f.fld32(2f32.to_bits()).unwrap();f.fld32(1f32.to_bits()).unwrap();
        f.multiply32(1).unwrap();f.add_and_pop().unwrap();assert_eq!(f.fstp32().unwrap(),2f32.to_bits());
        assert_ne!(f.status&2,0);
        f.fld32(0).unwrap();f.multiply32(0x7f800000).unwrap();
        f.fld32(1f32.to_bits()).unwrap();f.add_and_pop().unwrap();
        assert_eq!(f.fst32().unwrap(),0xffc00000);assert_ne!(f.status&1,0);
        f.compare32_pop(0).unwrap();assert_eq!(f.status&0x4501,0x4501);assert!(f.is_empty());
    }
    #[test]
    fn history_stack_and_unmasked_errors_are_visible() {
        let mut f = X87State::default();
        assert!(f.fstp32().is_err());
        f.fild32(1).unwrap();
        f.fidiv32(3).unwrap();
        assert_eq!(f.fst32().unwrap(), 0x3eaaaaab);
        f.fidiv32(3).unwrap();
        assert_eq!(f.fstp32().unwrap(), 0x3de38e39);
        assert!(f.is_empty());
        assert_eq!(f.status & 0x3800, 0);
        let mut f = X87State::default();
        f.control &= !4;
        f.fild32(1).unwrap();
        assert!(f.fidiv32(0).is_err());
        assert_eq!(f.top_bits().unwrap(), 0x3fff8000000000000000);
        assert_eq!(f.status & 0x8084, 0x8084);
        let mut f = X87State::default();
        for _ in 0..8 {
            f.fild32(0).unwrap();
        }
        assert!(f.fild32(1).is_err());
    }
    #[test]
    fn integer_division_accepts_fractional_history_and_preserves_operand_order_and_top() {
        for cw in [0x007f,0x027f,0x037f] {
            let mut f=X87State::default();f.control=cw;
            f.fld32(0.5f32.to_bits()).unwrap();f.multiply32(3f32.to_bits()).unwrap();
            let top=f.status&0x3800;f.fidiv32(2).unwrap();
            assert_eq!(f.fst32().unwrap(),0.75f32.to_bits());assert_eq!(f.status&0x3800,top);assert_eq!(f.len(),1);
            f.fidiv32(-3).unwrap();assert_eq!(f.fstp32().unwrap(),(-0.25f32).to_bits());
            f.fld32((-0f32).to_bits()).unwrap();f.fidiv32(-2).unwrap();assert_eq!(f.fstp32().unwrap(),0);
            f.fld32(1.5f32.to_bits()).unwrap();f.fidiv32(0).unwrap();
            assert_eq!(f.fstp32().unwrap(),f32::INFINITY.to_bits());assert_ne!(f.status&4,0);
        }
        let mut f=X87State::default();f.fld32(1.5f32.to_bits()).unwrap();f.control&=!4;
        let before=(f.top_bits().unwrap(),f.status,f.len());assert!(f.fidiv32(2).is_err());
        assert_eq!((f.top_bits().unwrap(),f.status,f.len()),before);
    }
}

#[cfg(test)]mod inline_stack_tests{
    use super::*;
    #[test]fn inline_stack_matches_vec_and_clones_independently(){
        let mut stack=Stack::default();let mut model=Vec::new();let mut seed=0x12345678u32;
        for _ in 0..20000{
            seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if seed&1==0&&model.len()<8{let v=Slot{bits:seed as u128,integer:Some(seed as i32),shadow:f64::NAN};stack.push(v);model.push(v);}
            else{assert_eq!(stack.pop().map(|v|(v.bits,v.integer)),model.pop().map(|v|(v.bits,v.integer)));}
            if model.len()>1{let last=model.len()-1;stack.swap(0,last);model.swap(0,last);}
            assert_eq!(stack.len(),model.len());
            for(a,b)in stack.iter().zip(&model){assert_eq!((a.bits,a.integer),(b.bits,b.integer));}
            let mut copy=stack.clone();copy.pop();assert_eq!(stack.len(),model.len());
        }
        let mut f=X87State::default();for n in 0..8{f.fild32(n).unwrap();}
        let mut copy=f.clone();assert!(copy.fild32(8).is_err());
        for n in (0..8).rev(){assert_eq!(copy.fistp64().unwrap(),n);}
        assert_eq!(f.len(),8);assert!(copy.fistp64().is_err());
    }
}

#[cfg(test)]mod exact_conversion_tests{
    use super::*;
    #[test]fn integer_widening_matches_general_ieee_conversion(){
        let mut seed=0x4b7ca931u64;let mut checked32=0;let mut checked64=0;
        for _ in 0..100000{
            seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let bits=seed as u32;let exponent=bits>>23&255;
            if exponent!=255&&(exponent!=0||bits&0x7fffff==0){
                let expected:rustc_apfloat::StatusAnd<X87DoubleExtended>=Single::from_bits(bits as u128).convert_r(Round::NearestTiesToEven,&mut false);
                let mut f=X87State::default();f.fld32(bits).unwrap();assert_eq!(f.top_bits().unwrap(),expected.value.to_bits());checked32+=1;
            }
            let exponent=seed>>52&0x7ff;
            if exponent!=0x7ff&&(exponent!=0||seed&0xfffffffffffff==0){
                let expected:rustc_apfloat::StatusAnd<X87DoubleExtended>=Double::from_bits(seed as u128).convert_r(Round::NearestTiesToEven,&mut false);
                let mut f=X87State::default();f.fld64(seed).unwrap();assert_eq!(f.top_bits().unwrap(),expected.value.to_bits());checked64+=1;
            }
        }
        for bits in[0u32,0x80000000,0x00800000,0x7f7fffff]{let expected:rustc_apfloat::StatusAnd<X87DoubleExtended>=Single::from_bits(bits as u128).convert_r(Round::NearestTiesToEven,&mut false);let mut f=X87State::default();f.fld32(bits).unwrap();assert_eq!(f.top_bits().unwrap(),expected.value.to_bits());}
        for bits in[0u64,1u64<<63,0x0010000000000000,0x7fefffffffffffff]{let expected:rustc_apfloat::StatusAnd<X87DoubleExtended>=Double::from_bits(bits as u128).convert_r(Round::NearestTiesToEven,&mut false);let mut f=X87State::default();f.fld64(bits).unwrap();assert_eq!(f.top_bits().unwrap(),expected.value.to_bits());}
        assert!(checked32>99000&&checked64>99000);
    }
    #[test]fn finite_store_fast_path_matches_general_rounding_flags_and_fault_effects(){
        let mut seed=0xa9321ce7u64;let mut values=vec![0,1u128<<79,1,0x7fff8000000000000000,0x7fffc123450000000000,0x7fff8123456700000000];
        for e in[0u128,1,16256,16257,16258,16383,16509,16510,16511,32766]{for sign in[0,1u128<<79]{for sig in[1u64<<63,(1u64<<63)+(1u64<<39)-1,(1u64<<63)+(1u64<<39),(1u64<<63)+(3u64<<39),(1u64<<63)+(1u64<<40),u64::MAX]{values.push(sign|(e<<64)|sig as u128);}}}
        for _ in 0..5000{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);let exponent=16255+(seed%260);values.push(((seed as u128&1)<<79)|((exponent as u128)<<64)|(seed as u128)|(1u128<<63));}
        for pc in[0x007fu16,0x027f,0x037f]{for rc in[0u16,0x400,0x800,0xc00]{for masked in[false,true]{for pop in[false,true]{for &bits in &values{
            let mut f=X87State::default();f.control=(pc|rc)&if masked{u16::MAX}else{!0x20};f.status=0x3a00;f.stack.push(Slot{bits,integer:None,shadow:f64::NAN});let mut reference=f.clone();
            let a=f.store32(pop);let b=reference.store32_general(pop);assert_eq!(a,b,"bits{bits:020x} cw{:04x} pop{pop}",f.control);
            assert_eq!((f.status,f.control,f.len()),(reference.status,reference.control,reference.len()));
            assert_eq!(f.stack.iter().map(|v|(v.bits,v.integer)).collect::<Vec<_>>(),reference.stack.iter().map(|v|(v.bits,v.integer)).collect::<Vec<_>>());
        }}}}}
    }
}

#[cfg(test)]
mod truncate_tests {
    use super::*;

    #[test]
    fn integer_truncation_matches_original() {
        for value in [i32::MIN,-123456,-1,0,1,123456,i32::MAX] {
            for control in [0x7f,0x27f,0x37f,0xc7f,0x35f] {
                let mut actual=X87State::default();actual.control=control;
                actual.fild32(value).unwrap();actual.status |= 0x220;
                let mut expected=actual.clone();expected.control |= 0xc00;
                assert_eq!(actual.try_truncate_pop(),expected.fistp64().ok());
                assert_eq!((actual.status,actual.len()),(expected.status,expected.len()));
            }
        }
    }

    #[test]
    #[ignore = "isolated CPU timing"]
    fn bench_truncation_paths() {
        use std::hint::black_box;
        // Previous normal finite path, including the prior stack access and pop.
        #[inline]
        fn previous(f: &mut X87State) -> Option<u64> {
            let bits=f.stack.last()?.bits;
            let exponent=((bits>>64)&0x7fff) as i32;
            let significand=bits as u64;
            if f.status & !f.control & 0x3f != 0 {return None;}
            let (value,inexact)=if exponent==0 && significand==0 {(0,false)}
            else if exponent>0 && exponent<16383+63 && significand>>63==1 {
                if exponent<16383 {(0,true)} else {
                    let shift=16383+63-exponent;let magnitude=significand>>shift;
                    (if bits>>79!=0 {magnitude.wrapping_neg()}else{magnitude},significand.trailing_zeros()<shift as u32)
                }
            }else{
                let (control,status)=(f.control,f.status);f.control|=0xc00;
                let result=f.fistp64().ok();f.control=control;
                if result.is_none(){f.status=status;}return result;
            };
            if inexact && f.control & 0x20==0{return None;}
            f.status=(f.status&!0x200)|if inexact{0x20}else{0};
            f.stack.pop();f.set_top((f.status>>11&7)+1);Some(value)
        }
        let slots:Vec<_>=(0..512).map(|i| {
            let mut f=X87State::default();f.fld32(((i as f32-256.0)*101.37).to_bits()).unwrap();f.stack.slots[0]
        }).collect();
        for fast in [false,true,true,false] {
            let mut f=X87State::default();let start=std::time::Instant::now();
            for _ in 0..2000 {for &slot in &slots {
                f.stack.slots[0]=black_box(slot);f.stack.length=1;f.status=0x3800;
                black_box(if fast{f.try_truncate_pop()}else{previous(&mut f)}.unwrap());
            }}
            eprintln!("truncation fast={fast} ns={:.2}",start.elapsed().as_nanos() as f64/1_024_000.0);
        }
    }

    #[test]
    fn truncation_matches_original_fistp_and_rolls_back_unmasked_faults() {
        let mut seed = 91u64;
        for control in [0x037f, 0x047f, 0x0a7f, 0x0f7f, 0x035f, 0x037e] {
            for exponent in [0, 1, 16381, 16382, 16383, 16384, 16413, 16444, 16445, 16446, 16447, 32767] {
                for sign in [0u128, 1] {
                    for i in 0..128 {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                        let sig = match i {
                            0 => 0, 1 => 1 << 63, 2 => u64::MAX, _ => seed | (1 << 63),
                        };
                        let bits = sign << 79 | (exponent as u128) << 64 | sig as u128;
                        let mut actual = X87State::default();
                        actual.fild32(17).unwrap();
                        actual.stack.push(Slot { bits, integer: None, shadow: f64::NAN });
                        actual.control = control;
                        actual.status = 0x4700 | (i & 1) * 32;
                        let mut reference = actual.clone();
                        reference.control |= 0xc00;
                        let expected = reference.fistp64().ok();
                        let before = actual.clone();
                        assert_eq!(actual.try_truncate_pop(), expected, "{bits:x}");
                        let state = if expected.is_some() { reference } else { before };
                        assert_eq!(actual.control, control);
                        assert_eq!((actual.status, actual.len(), actual.top_bits().unwrap()),
                                   (state.status, state.len(), state.top_bits().unwrap()));
                    }
                }
            }
        }
    }
}

#[cfg(test)]mod ordered_dot_tests{
    use super::*;
    #[test]fn fused_dot_matches_scalar_values_status_and_logical_stack(){
        let mut seed=0x4bc9a732u32;let mut cases=0;
        for n in 2..=4{for pc in[0x007fu16,0x027f,0x037f]{for rc in[0u16,0x400,0x800,0xc00]{for sample in 0..2000{
            let mut values=[[0u32;2];4];
            for pair in &mut values{for v in pair{seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);*v=(seed&0x807fffff)|((97+seed%47)<<23);}}
            if sample%7==0{values[0]=[0,0x80000000];}if sample%11==0{values[1]=[values[0][0]^0x80000000,values[0][1]];}
            if sample%13==0{for pair in &mut values{pair[1]=1f32.to_bits();}}
            // Near-cancellation at the lower accepted bound; PC53/64 retain a
            // residual2^-106, while PC24 follows its selected rounding mode.
            if sample%23==0{values=[[0,0];4];values[0]=[0x30800001,0x30800001];values[1]=[0xb0800002,0x30800000];}
            let mut reference=X87State::default();reference.control=pc|rc;reference.status=if sample%2==0{0x3a03}else{0x3a23};
            let mut fused=reference.clone();reference.fld32(values[0][0]).unwrap();reference.multiply32(values[0][1]).unwrap();
            for pair in &values[1..n]{reference.fld32(pair[0]).unwrap();reference.multiply32(pair[1]).unwrap();reference.binary_register(1,0,Binary::Add,false,true).unwrap();}
            let expected=reference.fstp32().unwrap();let actual=rbo_numeric_x87::compiled_slice(||fused.try_sum_products32(&values[..n]));assert_eq!(actual,Some(expected),"count{n} sample{sample} cw{:x}",pc|rc);
            assert_eq!((fused.control,fused.status,fused.len()),(reference.control,reference.status,reference.len()));cases+=1;
        }}}}assert_eq!(cases,72000);
    }
    #[test]fn ineligible_dot_inputs_and_histories_are_unchanged(){
        for word in[1u32,0x7f800000,0x7fc12345,0x7f812345,0x00800000,0x7f7fffff]{
            let mut f=X87State::default();f.status=0x3a03;assert!(f.try_sum_products32(&[[word,0x3f800000];2]).is_none());assert_eq!((f.status,f.len()),(0x3a03,0));
        }
        for control in[0x017fu16,0x037e,0x035f]{let mut f=X87State::default();f.control=control;assert!(f.try_sum_products32(&[[0x3f800000;2];2]).is_none());assert_eq!(f.status,0);}
        let mut f=X87State::default();f.fild32(3).unwrap();let before=(f.top_bits().unwrap(),f.status);assert!(f.try_sum_products32(&[[0x3f800000;2];2]).is_none());assert_eq!((f.top_bits().unwrap(),f.status),before);
    }
}

#[cfg(test)]mod perspective_axis_tests{
 use super::*;
 fn scalar(f:&mut X87State,origin:i32,x:u32,scale:i32)->u32{f.fild32(origin).unwrap();f.fld32(x).unwrap();f.binary_register(0,1,Binary::Subtract,false,false).unwrap();f.binary_register(0,2,Binary::Divide,false,false).unwrap();f.integer_binary(scale,Binary::Multiply).unwrap();f.binary_register(0,1,Binary::Add,false,false).unwrap();let result=f.fstp32().unwrap();f.store_register(0,true).unwrap();result}
 #[test]fn ordered_projection_matches_scalar80bit_for_all_precision_rounding_and_signs(){
  let mut cases=0;let mut hits=0;
  for pc in[0u16,0x200,0x300]{for rc in[0u16,0x400,0x800,0xc00]{for z in[0x3f000000u32,0x3f800000,0x40000000,0xc1200000,0x10000000,0x70000000]{for x in[0u32,0x80000000,0x3f800000,0xbf800000,0x43a01234,0xc39fdef0,0x00800000,0x7f000000]{for origin in[0i32,320,-240,i32::MIN,i32::MAX]{for scale in[0i32,1,-1,256,4096]{
   let mut old=X87State::default();old.control=0x7f|pc|rc;old.fld32(z).unwrap();old.status|=0x4501;let mut new=old.clone();let expected=scalar(&mut old,origin,x,scale);
   let result=rbo_numeric_x87::compiled_slice(||new.try_project_axis32(origin,x,scale));if let Some(actual)=result{hits+=1;assert_eq!(actual,expected,"pc{pc:x} rc{rc:x} z{z:x} x{x:x} o{origin} s{scale}");assert_eq!((new.control,new.status,new.len(),new.top_bits().unwrap()),(old.control,old.status,old.len(),old.top_bits().unwrap()));}cases+=1;
  }}}}}}assert_eq!(cases,14400);assert!(hits>10000);
 }
 #[test]fn unsupported_projection_leaves_virtual_fpu_unchanged(){
  for z in[0u32,0x7f800000,0x00000001]{let mut f=X87State::default();f.fld32(z).unwrap();let before=(f.status,f.control,f.len(),f.top_bits().unwrap());assert!(rbo_numeric_x87::compiled_slice(||f.try_project_axis32(320,0x3f800000,256)).is_none());assert_eq!((f.status,f.control,f.len(),f.top_bits().unwrap()),before);}
 }
}

#[cfg(test)]mod direct_operand_tests{
 use super::*;
 fn snapshot(f:&X87State)->(u16,u16,Vec<(u128,Option<i32>)>){(f.control,f.status,f.stack.iter().map(|s|(s.bits,s.integer)).collect())}
 #[test]fn direct_memory_operands_match_temporary_fpu_values_flags_faults_and_order(){
  for pc in [0x007f,0x027f,0x037f]{for rc in [0,0x400,0x800,0xc00]{for history in 0..4{
   let mut initial=X87State::default();initial.control=pc|rc;
   if history!=0{for v in [3,0,-7]{initial.fild32(v).unwrap();}}
   if history==2{initial.status|=0x4501;}
   if history==3{initial.status|=1;initial.control&=!1;}
   for op in [Binary::Add,Binary::Subtract,Binary::Multiply,Binary::Divide,Binary::Atan2]{
    for value in [i32::MIN,-65536,-1,0,1,255,65536,i32::MAX]{
     let(mut old,mut new)=(initial.clone(),initial.clone());let mut operand=X87State::default();operand.fild32(value).unwrap();
     let expected=old.binary_bits(operand.top_bits().unwrap(),op);let actual=new.integer_binary(value,op);
     assert_eq!(actual,expected);assert_eq!(snapshot(&new),snapshot(&old));
    }
    for value in [0u64,1u64<<63,1,0x0010000000000000,0x3ff0000000000001,0xbff0000000000001,0x7fefffffffffffff,0x7ff0000000000000,0x7ff8123456789000,0x7ff0123456789000]{
     let(mut old,mut new)=(initial.clone(),initial.clone());let mut operand=X87State::default();
     let expected=operand.fld64(value).and_then(|_|old.binary_bits(operand.top_bits().unwrap(),op));let actual=new.binary64(value,op);
     assert_eq!(actual,expected);assert_eq!(snapshot(&new),snapshot(&old));
    }
   }
  }}}
 }
}

#[cfg(test)]
mod reciprocal_depth_tests {
    use super::*;
    #[test]
    fn reciprocal_depth_matches_original_stack_and_status() {
        rbo_numeric_x87::compiled_slice(|| {
            for pc in [0, 0x200, 0x300] {
                for rc in [0, 0x400, 0x800, 0xc00] {
                    for status in [0, 0x20, 0x7800, 0x7a20] {
                        for depth in [0.0f32, -0.0, 1.0, -1.0, 3.0, -13.5, 0.003, 2048.25] {
                            let mut reference = X87State::default();
                            reference.control = 0x7f | pc | rc;
                            reference.status = status;
                            let optimized = reference.clone();
                            let bits = depth.to_bits();
                            reference.fld32(bits).unwrap();
                            reference.compare32_pop(0).unwrap();
                            let compared = reference.status;
                            let result = if compared & 0x4000 != 0 { 0x3f800000 } else {
                                reference.fld32(0x3f800000).unwrap();
                                reference.divide32(bits).unwrap();
                                reference.fstp32().unwrap()
                            };
                            assert_eq!(optimized.try_reciprocal_depth32(bits), Some((result, compared, reference.status)), "control={:04x} status={status:04x} depth={depth}", reference.control);
                            assert!(reference.is_empty());
                        }
                    }
                }
            }
            assert!(X87State::default().try_reciprocal_depth32(1).is_none());
        });
    }
}
