//! Isolated hardware arithmetic for compiled x87 operations.
//! No guest code is executable: these are fixed, compiled arithmetic operations.
//! The calling thread's complete x87 environment is saved and restored, without
//! touching SSE/MXCSR. Arithmetic accepts canonical IEEE values with masked
//! exceptions. FSIN/FCOS retain native range/exception behavior; FPTAN keeps
//! its reviewed finite domain until out-of-range stack behavior is implemented.
/// Run one uninterrupted compiled CPU slice with lazy x87 environment ownership.
/// The closure must finish before invoking game host services or callbacks. Every numeric
/// operation uses the explicit guest precision/rounding. Bounded kernels may
/// reuse an already-installed control word and virtual sticky precision. Nested scopes and unwinds
/// restore at the outer boundary; threads have independent storage.
pub fn compiled_slice<T>(run: impl FnOnce() -> T) -> T {
    #[cfg(target_arch = "x86_64")]
    let guard = batch::Guard::enter();
    // Windows SEH can reinstall the FP context captured at the panic while
    // unwinding across crate boundaries, overwriting a Drop-time restoration.
    // Catch inside ownership, restore after the unwind finishes, then resume
    // with the real caller environment already installed. CPU/memory errors
    // remain errors; a panic is never converted into a successful slice.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    #[cfg(target_arch = "x86_64")]
    {
        if result.is_err() {
            batch::invalidate();
        }
        drop(guard);
    }
    match result {
        Ok(value) => value,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}
#[cfg(target_arch = "x86_64")]
mod batch {
    use std::{cell::RefCell, marker::PhantomData, rc::Rc};
    #[repr(C, align(16))]
    struct Environment([u8; 128]);
    struct State {
        depth: u32,
        saved: bool,
        control: Option<u16>,
        environment: Environment,
    }
    thread_local! {static STATE:RefCell<State>=const{RefCell::new(State{depth:0,saved:false,control:None,environment:Environment([0;128])})};}
    // Never transferable to another OS thread: restoration belongs to this TLS.
    pub(super) struct Guard(PhantomData<Rc<()>>);
    impl Guard {
        pub(super) fn enter() -> Self {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                assert!(s.depth < 1024);
                s.depth += 1;
            });
            Self(PhantomData)
        }
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            STATE.with(|s|{
            let mut s=s.borrow_mut();s.depth-=1;
            if s.depth==0&&s.saved{
                // SAFETY: this thread owns the aligned environment saved by
                // prepare(), with no reference surviving outside this borrow.
                unsafe{core::arch::asm!("frstor [{environment}]",environment=in(reg)s.environment.0.as_ptr(),options(nostack,preserves_flags));}
                s.saved=false;s.control=None;
            }
        });
        }
    }
    pub(super) fn invalidate() {
        STATE.with(|s| s.borrow_mut().control = None);
    }
    // Every fixed helper has a balanced hardware stack. Cache only within this
    // thread's uninterrupted ownership; invalidate after a caught unwind.
    pub(super) fn prepare(control: u16) -> (bool, Option<u16>) {
        STATE.with(|s|{
        let mut s=s.borrow_mut();if s.depth==0{return(false,None);}
        if !s.saved{
            unsafe{core::arch::asm!("fnsave [{environment}]",environment=in(reg)s.environment.0.as_mut_ptr(),options(nostack,preserves_flags));}
            s.saved=true;s.control=Some(0x037f);
        }
        let previous=s.control;s.control=Some(control);(true,previous)
    })
    }
}

#[derive(Clone, Copy)]
pub enum Operation {
    Load32(u32),
    Multiply32(u32),
    Divide32(u32),
    ReverseDivide32(u32),
    Sin,
    Cos,
    Tan,
}

pub fn calculate(bits: u128, control: u16, operation: Operation) -> Result<(u128, u16), String> {
    if bits >> 80 != 0 || control & 0x3f != 0x3f || control & 0x300 == 0x100 {
        return Err(
            "Numeric x87 requires 80-bit input, masked exceptions and valid precision".into(),
        );
    }
    let arithmetic = matches!(
        operation,
        Operation::Load32(_)
            | Operation::Multiply32(_)
            | Operation::Divide32(_)
            | Operation::ReverseDivide32(_)
    );
    let magnitude = bits & ((1u128 << 79) - 1);
    let exponent = (magnitude >> 64) as u16;
    // Physics easing uses angles beyond the original graphics-table8-radian
    // test envelope. Canonical FSIN/FCOS operands use the native instruction,
    // including masked IEEE exceptions and C2/no-change for |x| >=2^63.
    // Keep encoding/control guards. FPTAN still needs its bounded push contract.
    if arithmetic || matches!(operation,Operation::Sin|Operation::Cos) {
        validate_encoding(bits)?;
    }
    if matches!(operation,Operation::Tan)
        && magnitude != 0
        && (exponent == 0
            || magnitude > ((16386u128) << 64 | 1u128 << 63)
            || bits & (1u128 << 63) == 0)
    {
        return Err("Numeric x87 operand outside bounded finite range".into());
    }
    // All IEEE m32 encodings are operands of the fixed hardware instruction.
    // Masked DE/IE/ZE and NaN payloads must propagate, not become runtime errors.
    #[cfg(target_arch = "x86_64")]
    {
        // Exact native zero-angle results. Rigid parts commonly rotate by zero;
        // avoid acquiring/resetting hardware solely to reproduce these bits.
        // Encoding/control guards above still run, and the next real operation
        // prepares its explicit control word even when this path acquired none.
        if magnitude==0&&matches!(operation,Operation::Sin|Operation::Cos){
            return Ok((if matches!(operation,Operation::Sin){bits}else{0x3fff8000000000000000},0x3800));
        }
        Ok(unsafe { hardware(bits, control, operation) })
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        Err("Numeric x87 hardware bridge requires x86-64".into())
    }
}

fn validate_encoding(bits: u128) -> Result<(), String> {
    let exponent = (bits >> 64) & 0x7fff;
    let integer = (bits >> 63) & 1;
    if bits >> 80 != 0 || (exponent == 0 && integer != 0) || (exponent != 0 && integer == 0) {
        return Err(format!("Noncanonical extended operand {bits:020x}"));
    }
    Ok(())
}

/// Fixed finite extended addition for camera and animation values. Guest bytes are data;
/// the only executed instructions are this compiled helper. Preserve host x87.
pub fn add80(left: u128, right: u128, control: u16) -> Result<(u128, u16), String> {
    binary80(left, right, control, Binary::Add)
}

#[derive(Clone, Copy)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Atan2,
}

/// One fixed compiled operation on canonical extended operands. Source
/// instruction bytes are never executed. The selected PC/RC apply exactly once.
pub fn binary80(
    left: u128,
    right: u128,
    control: u16,
    operation: Binary,
) -> Result<(u128, u16), String> {
    // Keep encoding and control guards, while letting masked IEEE exceptions
    // and special results propagate through subsequent register arithmetic.
    for bits in [left, right] {
        validate_encoding(bits)?;
    }
    if control & 0x3f != 0x3f || control & 0x300 == 0x100 {
        return Err("Addition requires masked valid control".into());
    }
    #[cfg(target_arch = "x86_64")]
    {
        #[repr(C, align(16))]
        struct Environment([u8; 128]);
        let mut saved = Environment([0; 128]);
        let a = left.to_le_bytes();
        let b = right.to_le_bytes();
        let mut output = [0u8; 16];
        let status: u16;
        let (batched, previous_control) = batch::prepare(control);
        // SAFETY: local buffers and fixed balanced arithmetic, no original code,
        // callbacks or early exit between saving and restoring the environment.
        macro_rules! execute { ($instruction:literal) => { unsafe {
            if batched && !matches!(operation,Binary::Atan2) {
                if previous_control.is_none(){core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}
                else{
                    core::arch::asm!("fnclex",options(nostack,preserves_flags));
                    if previous_control!=Some(control){core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}
                }
                core::arch::asm!("fld tbyte ptr [{left}]","fld tbyte ptr [{right}]",
                    $instruction,"fnstsw ax","fstp tbyte ptr [{output}]",
                    left=in(reg)a.as_ptr(),right=in(reg)b.as_ptr(),output=in(reg)output.as_mut_ptr(),
                    out("ax")status,options(nostack,preserves_flags));
            }else if batched {
                core::arch::asm!("fninit","fldcw [{control}]","fld tbyte ptr [{left}]","fld tbyte ptr [{right}]",
                    $instruction,"fnstsw ax","fstp tbyte ptr [{output}]",
                    control=in(reg)&control,left=in(reg)a.as_ptr(),right=in(reg)b.as_ptr(),output=in(reg)output.as_mut_ptr(),
                    out("ax")status,options(nostack,preserves_flags));
            }else{
                core::arch::asm!("fnsave [{saved}]","fldcw [{control}]","fld tbyte ptr [{left}]","fld tbyte ptr [{right}]",
                    $instruction,"fnstsw ax","fstp tbyte ptr [{output}]","frstor [{saved}]",
                    saved=in(reg)saved.0.as_mut_ptr(),control=in(reg)&control,left=in(reg)a.as_ptr(),right=in(reg)b.as_ptr(),output=in(reg)output.as_mut_ptr(),
                    out("ax")status,options(nostack,preserves_flags));
            }
        }}; }
        match operation {
            Binary::Add => execute!("faddp st(1), st(0)"),
            Binary::Subtract => execute!("fsubp st(1), st(0)"),
            Binary::Multiply => execute!("fmulp st(1), st(0)"),
            Binary::Divide => execute!("fdivp st(1), st(0)"),
            Binary::Atan2 => execute!("fpatan"),
        }
        // Basic arithmetic defines C1 and exception flags. C0/C2/C3 are
        // undefined and were zero after the isolated reset; preserve that
        // representation while returning the same one-result physical TOP7.
        let status = if batched && !matches!(operation, Binary::Atan2) {
            (status & 0x23f) | 0x3800
        } else {
            status
        };
        Ok((u128::from_le_bytes(output), status))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        Err("Camera arithmetic requires x86-64".into())
    }
}

/// Ordered sum of two to four products, rounding each product/add at PC and
/// the final store at RC. Kept narrow: finite normal inputs in [2^-30,2^17),
/// plus signed zeros. Every possible intermediate/store stays finite-normal or
/// zero: input significands have at most24bits, so cancellation cannot produce
/// a nonzero value below2^-106; magnitudes stay below2^36. Only precision can
/// be newly raised. No f64 intermediate,
/// FMA, reassociation, guest code, callback, or decoder is involved.
/// Ordered source perspective axis: ((coordinate-origin)/depth)*scale+origin.
/// Every operation uses native80-bit intermediates and the guest PC/RC; never
/// combines/reorders arithmetic or uses an f64 intermediate. Balanced native
/// stack; final virtual condition bits are handled by the runtime wrapper.
pub fn project_axis32(control:u16,depth:u128,origin:i32,coordinate:u32,scale:i32)->Option<(u32,u16)>{
    let exponent=(depth>>64)&0x7fff;let coordinate_exponent=(coordinate>>23)&255;
    if control&0x3f!=0x3f||control&0x300==0x100||!(1..0x7fff).contains(&exponent)||validate_encoding(depth).is_err()||coordinate_exponent==255||(coordinate_exponent==0&&coordinate&0x7fffffff!=0){return None;}
    #[cfg(target_arch="x86_64")]{
        #[repr(C,align(16))]struct Environment([u8;128]);let mut saved=Environment([0;128]);let z=depth.to_le_bytes();let mut result=0u32;let status:u16;
        let(batched,previous_control)=batch::prepare(control);
        if batched{unsafe{if previous_control.is_none(){core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}else{core::arch::asm!("fnclex",options(nostack,preserves_flags));if previous_control!=Some(control){core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}}}}
        macro_rules! execute{($prefix:literal,$suffix:literal)=>{unsafe{core::arch::asm!($prefix,
            "fld tbyte ptr [{depth}]","fild dword ptr [{origin}]","fld dword ptr [{coordinate}]",
            "fsub st(0),st(1)","fdiv st(0),st(2)","fimul dword ptr [{scale}]","fadd st(0),st(1)",
            "fstp dword ptr [{output}]","fstp st(0)","fstp st(0)","fnstsw ax",$suffix,
            saved=in(reg)saved.0.as_mut_ptr(),control=in(reg)&control,depth=in(reg)z.as_ptr(),origin=in(reg)&origin,coordinate=in(reg)&coordinate,scale=in(reg)&scale,output=in(reg)&mut result,out("ax")status,options(nostack,preserves_flags));}}}
        // SAFETY: fixed own arithmetic, validated encoding/control, live local
        // buffers; enclosing compiled slice or local save restores the host FPU.
        if batched{execute!("# {saved} {control}","");}else{execute!("fnsave [{saved}]\nfldcw [{control}]","frstor [{saved}]");}
        if status&0x1f!=0{return None;}
        Some((result,status&0x3f))
    }
    #[cfg(not(target_arch="x86_64"))]{None}
}

// Temporary native environment for vertex and matrix operations. Batched calls
// never touch it. Otherwise FNSAVE writes the x87 image before FRSTOR reads it.
// Only raw pointers reach assembly, never a Rust value or the unused tail.
#[cfg(target_arch = "x86_64")]
#[repr(C, align(16))]
struct X87Scratch(core::mem::MaybeUninit<[u8; 128]>);

/// Project both axes using the same depth, x87 environment and scale.
pub fn project_xy32(control: u16, depth: u128, origins: [i32; 2], coordinates: [u32; 2], scale: i32)
    -> Option<([u32; 2], u16)>
{
    project_pair(control, depth, origins, coordinates, scale, None)
}

/// 0040F825. Share x87 setup across the projection and translation.
/// The first two stores still round to binary32 before the second pair.
pub fn project_translated32(
    control: u16, depth: u128, origins: [i32; 2], coordinates: [u32; 2],
    scale: i32, translations: [u32; 2], divisor: u32,
) -> Option<([u32; 2], u16)> {
    if !(1..255).contains(&(divisor >> 23 & 255)) || translations.iter().any(|&v| {
        let e = (v >> 23) & 255;
        e == 255 || (e == 0 && v & 0x7fffffff != 0)
    }) { return None; }
    project_pair(control, depth, origins, coordinates, scale, Some((translations, divisor)))
}

#[inline(always)]
fn project_pair(
    control: u16, depth: u128, origins: [i32; 2], coordinates: [u32; 2],
    scale: i32, shift: Option<([u32; 2], u32)>,
) -> Option<([u32; 2], u16)> {
    let exponent = (depth >> 64) & 0x7fff;
    if control & 0x3f != 0x3f || control & 0x300 == 0x100
        || !(1..0x7fff).contains(&exponent) || validate_encoding(depth).is_err()
        || coordinates.into_iter().any(|v| {
            let e = (v >> 23) & 255;
            e == 255 || (e == 0 && v & 0x7fffffff != 0)
        })
    {
        return None;
    }

    #[cfg(target_arch = "x86_64")]
    {
        let mut saved = X87Scratch(core::mem::MaybeUninit::uninit());
        let depth = depth.to_le_bytes();
        let mut output = [0; 2];
        let status: u16;
        let (batched, previous_control) = batch::prepare(control);
        // SAFETY: the validated inputs and outputs are local. Every axis
        // leaves the original extended depth on the native stack, and the
        // final pop balances the load. No callbacks access this environment.
        unsafe {
            if batched {
                if previous_control.is_none() {
                    core::arch::asm!("fninit", options(nostack, preserves_flags));
                } else {
                    core::arch::asm!("fnclex", options(nostack, preserves_flags));
                }
                if previous_control != Some(control) {
                    core::arch::asm!("fldcw [{cw}]", cw = in(reg) &control, options(nostack, preserves_flags));
                }
            } else {
                core::arch::asm!("fnsave [{saved}]", "fldcw [{cw}]",
                    saved = in(reg) saved.0.as_mut_ptr(), cw = in(reg) &control,
                    options(nostack, preserves_flags));
            }
            core::arch::asm!(
                "fld tbyte ptr [{depth}]",
                "fild dword ptr [{origins}]",
                "fld dword ptr [{coordinates}]",
                "fsub st(0),st(1)", "fdiv st(0),st(2)", "fimul dword ptr [{scale}]", "fadd st(0),st(1)",
                "fstp dword ptr [{output}]", "fstp st(0)",
                "fild dword ptr [{origins}+4]",
                "fld dword ptr [{coordinates}+4]",
                "fsub st(0),st(1)", "fdiv st(0),st(2)", "fimul dword ptr [{scale}]", "fadd st(0),st(1)",
                "fstp dword ptr [{output}+4]", "fstp st(0)", "fstp st(0)",
                depth = in(reg) depth.as_ptr(), origins = in(reg) origins.as_ptr(),
                coordinates = in(reg) coordinates.as_ptr(), scale = in(reg) &scale,
                output = in(reg) output.as_mut_ptr(),
                options(nostack, preserves_flags));
            if let Some((translations, divisor)) = shift {
                // Both offsets use the original X origin. Read each rounded
                // coordinate before replacing it. DE/IE/OE/UE force fallback.
                core::arch::asm!(
                    "fild dword ptr [{origin}]",
                    "fld dword ptr [{t}]", "fsub st(0),st(1)",
                    "fdiv dword ptr [{d}]", "fimul dword ptr [{s}]", "fadd st(0),st(1)",
                    "fadd dword ptr [{xy}]", "fstp dword ptr [{xy}]",
                    "fld dword ptr [{t}+4]", "fsub st(0),st(1)",
                    "fdiv dword ptr [{d}]", "fimul dword ptr [{s}]", "fadd st(0),st(1)",
                    "fadd dword ptr [{xy}+4]", "fstp dword ptr [{xy}+4]", "fstp st(0)",
                    origin=in(reg) origins.as_ptr(), t=in(reg) translations.as_ptr(),
                    d=in(reg) &divisor, s=in(reg) &scale, xy=in(reg) output.as_mut_ptr(),
                    options(nostack, preserves_flags));
            }
            core::arch::asm!("fnstsw ax", out("ax") status, options(nostack, preserves_flags));
            if !batched {
                core::arch::asm!("frstor [{saved}]", saved = in(reg) saved.0.as_ptr(), options(nostack, preserves_flags));
            }
        }
        (status & 0x1f == 0).then_some((output, status & 0x3f))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (origins, scale);
        None
    }
}

pub fn sum_products32(control: u16, values: &[[u32; 2]]) -> Option<(u32, u16)> {
    sum_products32_sticky(control, false, values)
}
/// 0040F7B5. All three ordered products use a single environment.
/// FCOMP sees extended Z even though its binary32 copy has been stored.
pub fn vertex_rows32(
    control: u16, precision_sticky: bool, rows: &[[[u32; 2]; 3]; 3], translation: u32, threshold: u32,
) -> Option<([u32; 3], u16)> {
    let e = threshold >> 23 & 255;
    if control & 63 != 63 || control & 0x300 == 0x100 || e == 255
        || (e == 0 && threshold & 0x7fffffff != 0)
        || !bounded_product_operand(translation)
        || !rows.as_flattened().as_flattened().iter().fold(true, |ok, &v| ok & bounded_product_operand(v))
    { return None; }
    #[cfg(target_arch = "x86_64")]
    {
        let mut saved = X87Scratch(core::mem::MaybeUninit::uninit());
        let mut output = [0u32; 3];
        let status: u16;
        let (batched, previous) = batch::prepare(control);
        // SAFETY: fixed checked arrays, masked exceptions and balanced x87
        // stack. No callbacks or fallible work before the restoration.
        unsafe {
            if !batched {
                core::arch::asm!("fnsave [{p}]", p=in(reg) saved.0.as_mut_ptr(), options(nostack,preserves_flags));
            } else if previous.is_none() {
                core::arch::asm!("fninit", options(nostack,preserves_flags));
            } else if !precision_sticky {
                core::arch::asm!("fnclex", options(nostack,preserves_flags));
            }
            if !batched || previous != Some(control) {
                core::arch::asm!("fldcw [{cw}]", cw=in(reg) &control, options(nostack,preserves_flags));
            }
            core::arch::asm!(
                "fld dword ptr [{p}+0]", "fmul dword ptr [{p}+4]",
                "fld dword ptr [{p}+8]", "fmul dword ptr [{p}+12]", "faddp st(1),st(0)",
                "fld dword ptr [{p}+16]", "fmul dword ptr [{p}+20]", "faddp st(1),st(0)",
                "fstp dword ptr [{outp}+0]",
                "fld dword ptr [{p}+24]", "fmul dword ptr [{p}+28]",
                "fld dword ptr [{p}+32]", "fmul dword ptr [{p}+36]", "faddp st(1),st(0)",
                "fld dword ptr [{p}+40]", "fmul dword ptr [{p}+44]", "faddp st(1),st(0)",
                "fstp dword ptr [{outp}+4]",
                "fld dword ptr [{p}+48]", "fmul dword ptr [{p}+52]",
                "fld dword ptr [{p}+56]", "fmul dword ptr [{p}+60]", "faddp st(1),st(0)",
                "fld dword ptr [{p}+64]", "fmul dword ptr [{p}+68]", "faddp st(1),st(0)",
                "fadd dword ptr [{z}]", "fst dword ptr [{outp}+8]",
                "fcomp dword ptr [{limit}]", "fnstsw ax",
                p=in(reg) rows.as_ptr(), z=in(reg) &translation,
                outp=in(reg) output.as_mut_ptr(), limit=in(reg) &threshold,
                out("ax") status, options(nostack,preserves_flags));
            if !batched {
                core::arch::asm!("frstor [{p}]", p=in(reg) saved.0.as_ptr(), options(nostack,preserves_flags));
            }
        }
        // Bounded normal products and normal comparison operands can only
        // raise precision; other physical sticky bits belong to earlier kernels.
        Some((output, (status & 0x4520) | if precision_sticky { 0x20 } else { 0 }))
    }
    #[cfg(not(target_arch = "x86_64"))]
    { None }
}

/// Exact source reciprocal, retaining the guest precision and rounding for
/// both the division and the final binary32 store. Exceptional inputs use
/// the scalar path in the caller.
pub fn reciprocal_depth32(control: u16, depth: u32) -> Option<(u32, u16)> {
    if control & 0x3f != 0x3f || control & 0x300 == 0x100
        || !(97..=143).contains(&(depth >> 23 & 255)) { return None; }
    #[cfg(target_arch = "x86_64")]
    {
        #[repr(C, align(16))]
        struct Environment([u8; 128]);
        let mut saved = Environment([0; 128]);
        let mut output = 0u32;
        let status: u16;
        let (batched, previous) = batch::prepare(control);
        // SAFETY: masked finite operands, balanced x87 stack, local buffers.
        // The surrounding compiled slice or the local save restores the host.
        unsafe {
            if batched {
                if previous.is_none() {
                    core::arch::asm!("fninit", "fldcw [{control}]", control=in(reg)&control, options(nostack,preserves_flags));
                } else {
                    core::arch::asm!("fnclex", options(nostack,preserves_flags));
                    if previous != Some(control) {
                        core::arch::asm!("fldcw [{control}]", control=in(reg)&control, options(nostack,preserves_flags));
                    }
                }
                core::arch::asm!("fld1", "fdiv dword ptr [{depth}]", "fstp dword ptr [{output}]", "fnstsw ax",
                    depth=in(reg)&depth, output=in(reg)&mut output, out("ax")status, options(nostack,preserves_flags));
            } else {
                core::arch::asm!("fnsave [{save}]", "fldcw [{control}]", "fld1", "fdiv dword ptr [{depth}]",
                    "fstp dword ptr [{output}]", "fnstsw ax", "frstor [{save}]", save=in(reg)saved.0.as_mut_ptr(),
                    control=in(reg)&control, depth=in(reg)&depth, output=in(reg)&mut output, out("ax")status,
                    options(nostack,preserves_flags));
            }
        }
        Some((output, status & 0x23f))
    }
    #[cfg(not(target_arch = "x86_64"))]
    { None }
}

/// Source vertex depth: three ordered products, a direct translation FADD,
/// FST32 without popping, then compare the unrounded80-bit result and pop.
/// The stored32-bit value must never replace the extended comparison operand.
pub fn depth_store_compare32(control:u16,values:&[[u32;2];3],translation:u32,threshold:u32)->Option<(u32,u16)>{
    let bounded=|v:u32|v&0x7fffffff==0||(97..=143).contains(&(v>>23&255));
    let e=threshold>>23&255;
    if control&0x3f!=0x3f||control&0x300==0x100||!bounded(translation)||values.iter().flatten().any(|&v|!bounded(v))||e==255||(e==0&&threshold&0x7fffffff!=0){return None;}
    #[cfg(target_arch="x86_64")]{
        #[repr(C,align(16))]struct Environment([u8;128]);let mut saved=Environment([0;128]);let mut result=0u32;let status:u16;
        let(batched,previous_control)=batch::prepare(control);
        if batched{unsafe{if previous_control.is_none(){core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}else{core::arch::asm!("fnclex",options(nostack,preserves_flags));if previous_control!=Some(control){core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}}}}
        macro_rules! execute{($prefix:literal,$suffix:literal)=>{unsafe{core::arch::asm!($prefix,
            "fld dword ptr [{values}]","fmul dword ptr [{values}+4]",
            "fld dword ptr [{values}+8]","fmul dword ptr [{values}+12]","faddp st(1),st(0)",
            "fld dword ptr [{values}+16]","fmul dword ptr [{values}+20]","faddp st(1),st(0)",
            "fadd dword ptr [{translation}]","fst dword ptr [{output}]","fcomp dword ptr [{threshold}]","fnstsw ax",$suffix,
            saved=in(reg)saved.0.as_mut_ptr(),control=in(reg)&control,values=in(reg)values.as_ptr(),translation=in(reg)&translation,threshold=in(reg)&threshold,output=in(reg)&mut result,out("ax")status,options(nostack,preserves_flags));}}}
        // SAFETY: fixed own operations, checked finite domain, masked control,
        // live buffers and balanced stack. Host environment is restored locally
        // or by the enclosing uninterrupted compiled-slice guard.
        if batched{execute!("# {saved} {control}","");}else{execute!("fnsave [{saved}]\nfldcw [{control}]","frstor [{saved}]");}
        Some((result,status&0x453f))
    }
    #[cfg(not(target_arch="x86_64"))]{None}
}
/// Ordered source translation contribution to a projected coordinate:
/// ((translation-origin)/divisor)*scale+origin+coordinate. All operations
/// retain native80-bit intermediates and guestPC/RC, including the final FADD.
pub fn project_offset32(control:u16,origin:i32,translation:u32,divisor:u32,scale:i32,coordinate:u32)->Option<(u32,u16)>{
    let ([result], status) = project_offsets32(control, origin, [translation], divisor, scale, [coordinate])?;
    Some((result, status))
}

/// Ordered translation for one or two coordinates, sharing the original
/// origin and native x87 setup. Each axis still rounds independently.
pub fn project_offsets32<const N: usize>(
    control: u16,
    origin: i32,
    translations: [u32; N],
    divisor: u32,
    scale: i32,
    coordinates: [u32; N],
) -> Option<([u32; N], u16)> {
    let normal_or_zero = |value: u32| {
        let exponent = value >> 23 & 255;
        exponent != 255 && (exponent != 0 || value & 0x7fffffff == 0)
    };
    if !matches!(N, 1 | 2) || control & 0x3f != 0x3f || control & 0x300 == 0x100
        || !translations.into_iter().chain(coordinates).all(normal_or_zero)
        || !(1..255).contains(&(divisor >> 23 & 255))
    {
        return None;
    }

    #[cfg(target_arch = "x86_64")]
    {
        let mut saved = X87Scratch(core::mem::MaybeUninit::uninit());
        let mut output = [0; N];
        let status: u16;
        let (batched, previous_control) = batch::prepare(control);
        // SAFETY: inputs and outputs are local and all exceptions are masked.
        // The shared origin is popped after the last independent coordinate.
        unsafe {
            if batched {
                if previous_control.is_none() {
                    core::arch::asm!("fninit", options(nostack, preserves_flags));
                } else {
                    core::arch::asm!("fnclex", options(nostack, preserves_flags));
                }
                if previous_control != Some(control) {
                    core::arch::asm!("fldcw [{cw}]", cw = in(reg) &control, options(nostack, preserves_flags));
                }
            } else {
                core::arch::asm!("fnsave [{saved}]", "fldcw [{cw}]",
                    saved = in(reg) saved.0.as_mut_ptr(), cw = in(reg) &control,
                    options(nostack, preserves_flags));
            }
            core::arch::asm!("fild dword ptr [{origin}]", origin = in(reg) &origin,
                options(nostack, preserves_flags));
            for ((translation, coordinate), result) in
                translations.iter().zip(coordinates.iter()).zip(output.iter_mut())
            {
                core::arch::asm!(
                    "fld dword ptr [{translation}]", "fsub st(0),st(1)",
                    "fdiv dword ptr [{divisor}]", "fimul dword ptr [{scale}]",
                    "fadd st(0),st(1)", "fadd dword ptr [{coordinate}]",
                    "fstp dword ptr [{result}]",
                    translation = in(reg) translation, divisor = in(reg) &divisor,
                    scale = in(reg) &scale, coordinate = in(reg) coordinate, result = in(reg) result,
                    options(nostack, preserves_flags));
            }
            core::arch::asm!("fstp st(0)", "fnstsw ax", out("ax") status,
                options(nostack, preserves_flags));
            if !batched {
                core::arch::asm!("frstor [{saved}]", saved = in(reg) saved.0.as_ptr(), options(nostack, preserves_flags));
            }
        }
        (status & 0x1f == 0).then_some((output, status & 0x3f))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = (origin, scale);
        None
    }
}
/// Same bounded expression with the caller's already-sticky precision flag.
/// Return only defined C1/PE bits. Other physical conditions/exception flags
/// cannot be produced in this domain and never enter the virtual status word.
pub fn sum_products32_sticky(
    control: u16,
    precision_sticky: bool,
    values: &[[u32; 2]],
) -> Option<(u32, u16)> {
    if !(2..=4).contains(&values.len()) || control & 0x3f != 0x3f || control & 0x300 == 0x100 {
        return None;
    }
    for pair in values {
        for &v in pair {
            let magnitude = v & 0x7fffffff;
            let e = v >> 23 & 255;
            if magnitude != 0 && !(97..=143).contains(&e) {
                return None;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    {
        #[repr(C, align(16))]
        struct Environment([u8; 128]);
        let mut saved = Environment([0; 128]);
        let mut result = 0u32;
        let status: u16;
        let (batched, previous_control) = batch::prepare(control);
        if batched {
            // Only physical sticky PE is relevant to this bounded kernel. If
            // virtual PE is already set, OR-ing it again cannot change state.
            // FLD/FST define C1 and the stack is balanced; C0/C2/C3 are ignored.
            unsafe {
                if previous_control.is_none() {
                    core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));
                } else {
                    if !precision_sticky {
                        core::arch::asm!("fnclex", options(nostack, preserves_flags));
                    }
                    if previous_control != Some(control) {
                        core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));
                    }
                }
            }
        }
        macro_rules! execute{($tail:literal)=>{unsafe{
            if batched{
                core::arch::asm!("fld dword ptr [{values}]","fmul dword ptr [{values}+4]",
                    "fld dword ptr [{values}+8]","fmul dword ptr [{values}+12]","faddp st(1),st(0)",
                    $tail,"fstp dword ptr [{output}]","fnstsw ax",
                    values=in(reg)values.as_ptr(),output=in(reg)&mut result,out("ax")status,options(nostack,preserves_flags));
            }else{
                core::arch::asm!("fnsave [{saved}]","fldcw [{control}]",
                    "fld dword ptr [{values}]","fmul dword ptr [{values}+4]",
                    "fld dword ptr [{values}+8]","fmul dword ptr [{values}+12]","faddp st(1),st(0)",
                    $tail,"fstp dword ptr [{output}]","fnstsw ax","frstor [{saved}]",
                    saved=in(reg)saved.0.as_mut_ptr(),control=in(reg)&control,values=in(reg)values.as_ptr(),output=in(reg)&mut result,out("ax")status,options(nostack,preserves_flags));
            }
        }}}
        // SAFETY: checked pair count and finite inputs, live contiguous u32
        // arrays, masked exceptions and balanced native stack. Save/restore is
        // either local to this asm or owned by the surrounding compiled slice.
        match values.len(){
            2=>execute!(""),
            3=>execute!("fld dword ptr [{values}+16]\nfmul dword ptr [{values}+20]\nfaddp st(1),st(0)"),
            4=>execute!("fld dword ptr [{values}+16]\nfmul dword ptr [{values}+20]\nfaddp st(1),st(0)\nfld dword ptr [{values}+24]\nfmul dword ptr [{values}+28]\nfaddp st(1),st(0)"),
            _=>unreachable!(),
        }
        Some((
            result,
            (status & 0x220) | if precision_sticky { 0x20 } else { 0 },
        ))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        None
    }
}

/// Group: ordered matrix rows. Share environment/control setup across a whole
/// checked matrix, keeping every source multiply/add/store in its original
/// order and precision. C1 comes from the final store; precision is sticky
/// across rows. No SIMD, reassociation, FMA or reduced-precision intermediate.
pub fn product_rows32<const ROWS:usize,const TERMS:usize>(
    control:u16,precision_sticky:bool,values:&[[[u32;2];TERMS];ROWS],
)->Option<([u32;ROWS],u16)>{
    if !(1..=16).contains(&ROWS)||!(2..=4).contains(&TERMS)||control&0x3f!=0x3f||control&0x300==0x100{return None;}
    if !values.iter().flatten().flatten().copied().all(bounded_product_operand) {
        return None;
    }
    bounded_product_rows32(control, precision_sticky, values)
}

#[inline]
fn bounded_product_operand(value: u32) -> bool {
    let magnitude = value & 0x7fff_ffff;
    (magnitude == 0) | (magnitude.wrapping_sub(97 << 23) < (47 << 23))
}

/// The generator supplies immutable, reviewed operand indices. Runtime plans
/// (including stress tests and older generated callers) retain the gather path.
pub trait MatrixPlan<const N: usize, const T: usize> {
    const FIXED: Option<[[[u8; 2]; T]; N]>;
    fn indices(&self) -> &[[[u8; 2]; T]; N];
}
impl<const N: usize, const T: usize> MatrixPlan<N, T> for [[[u8; 2]; T]; N] {
    const FIXED: Option<Self> = None;
    fn indices(&self) -> &Self { self }
}

// Each displacement is relative to a local 32-word array, never guest memory.
// Unused rows/terms must also be valid constants during monomorphization.
#[cfg(target_arch = "x86_64")]
const fn offset<const N: usize, const T: usize, P: MatrixPlan<N, T>>(
    row: usize, term: usize, side: usize,
) -> usize {
    match P::FIXED {
        Some(plan) if row < N && term < T => (plan[row][term][side] as usize & 31) * 4,
        _ => 0,
    }
}

const fn valid_fixed<const N: usize, const T: usize, P: MatrixPlan<N, T>>() -> bool {
    let Some(plan) = P::FIXED else { return false; };
    let mut i = 0;
    while i < N {
        let mut j = 0;
        while j < T {
            if plan[i][j][0] >= 32 || plan[i][j][1] >= 32 { return false; }
            j += 1;
        }
        i += 1;
    }
    true
}

// Only specialize plans whose three rightmost entries really use the
// affine column, regardless of the source ordering of the four terms.
const fn affine_column<const N: usize, const T: usize, P: MatrixPlan<N, T>>() -> bool {
    if N != 16 || T != 4 { return false; }
    let Some(plan) = P::FIXED else { return false; };
    let mut r = 0;
    while r < 3 {
        let mut seen = 0u8;
        let mut term = 0;
        while term < 4 {
            let [a, b] = plan[r * 4 + 3][term];
            let (l, h) = if a < b { (a,b) } else { (b,a) };
            if l > 15 || l % 4 != 3 || h as usize != 16 + r * 4 + (l as usize / 4) {
                return false;
            }
            seen |= 1 << (l / 4);
            term += 1;
        }
        if seen != 15 { return false; }
        r += 1;
    }
    true
}

// Check that each row of B multiplies the corresponding columns of A.
// An unchanged basis vector in B then selects one complete row of A.
const fn row_product<const N: usize, const T: usize, P: MatrixPlan<N,T>>() -> bool {
    let Some(plan) = P::FIXED else { return false; };
    if !(T == 3 || T == 4) || N != T*T { return false; }
    let mut r = 0;
    while r < N {
        let mut seen = 0;
        let mut t = 0;
        while t < T {
            let [a,b] = plan[r][t];
            let (x,y) = if a < b { (a as usize,b as usize) } else { (b as usize,a as usize) };
            if x/4 >= T || x%4 != r%T || y != 16 + r/T*4 + x/4 { return false; }
            seen |= 1 << (x/4);
            t += 1;
        }
        if seen != (1 << T)-1 { return false; }
        r += 1;
    }
    true
}

// For B*A with B translation zero and B[15]=1 the translation is A's.
// Verify the operand ordering independently of the affine-column test.
const fn direct_translation<const N: usize, const T: usize, P: MatrixPlan<N,T>>() -> bool {
    let Some(plan) = P::FIXED else { return false; };
    if N != 16 || T != 4 { return false; }
    let mut col = 0;
    while col < 3 {
        let mut seen = 0;
        let mut t = 0;
        while t < 4 {
            let [a,b] = plan[12 + col][t];
            let (x,y) = if a < b { (a,b) } else { (b,a) };
            if !(y >= 28 && y <= 31) || x as usize != 4 * (y as usize - 28) + col { return false; }
            seen |= 1 << (y - 28);
            t += 1;
        }
        if seen != 15 { return false; }
        col += 1;
    }
    true
}

// When an exact positive-zero identity is one operand, every result has
// exactly one surviving term. Validate the source plan at compile time.
const fn identity_mapping<const N: usize, const T: usize, P: MatrixPlan<N, T>>(
    identity_right: bool,
) -> Option<[u8; N]> {
    let Some(plan) = P::FIXED else { return None; };
    let mut mapping = [0; N];
    let mut row = 0;
    while row < N {
        let mut hits = 0;
        let mut term = 0;
        while term < T {
            let pair = plan[row][term];
            if (pair[0] < 16) == (pair[1] < 16) { return None; }
            let (left, right) = if pair[0] < 16 { (pair[0], pair[1]) } else { (pair[1], pair[0]) };
            let (identity, other) = if identity_right { (right - 16, left) } else { (left, right) };
            if identity >= 16 || other >= 32 { return None; }
            if identity % 5 == 0 && identity / 5 < T as u8 {
                mapping[row] = other;
                hits += 1;
            }
            term += 1;
        }
        if hits != 1 { return None; }
        row += 1;
    }
    Some(mapping)
}

#[inline(always)]
fn identity_product<const N: usize, const T: usize, P: MatrixPlan<N, T>>(
    control: u16, precision_sticky: bool, input: &[u32; 32],
) -> Option<([u32; N], u16)> {
    if control & 0xc00 == 0x400 { return None; }
    const ONE: u32 = 0x3f800000;
    let mut identity = [0; 16];
    for i in 0..T { identity[i * 5] = ONE; }
    let mapping = if input[0] == ONE && input[..16] == identity {
        const { identity_mapping::<N, T, P>(false) }?
    } else if input[16] == ONE && input[16..] == identity {
        const { identity_mapping::<N, T, P>(true) }?
    } else { return None; };
    let result = mapping.map(|i| input[usize::from(i)]);
    // Reject negative zero: the surrounding zero terms can change its sign.
    if result.contains(&0x80000000) { return None; }
    Some((result, if precision_sticky { 0x20 } else { 0 }))
}

/// Use fixed byte offsets when the checked AOT order is known at compile time.
#[inline(always)]
pub fn matrix_product_rows32<const ROWS: usize, const TERMS: usize, P: MatrixPlan<ROWS, TERMS>>(
    control: u16,
    precision_sticky: bool,
    input: &[u32; 32],
    plan: &P,
) -> Option<([u32; ROWS], u16)> {
    if !(1..=16).contains(&ROWS) || !(2..=4).contains(&TERMS)
        || control & 0x3f != 0x3f || control & 0x300 == 0x100
        // Fixed-size reduction permits vectorized integer checks without
        // changing any x87 operations or the handling of signed zero.
        || !input.iter().fold(true, |valid, &v| valid & bounded_product_operand(v))
    {
        return None;
    }
    if let Some(fixed) = P::FIXED {
        if matches!((ROWS, TERMS), (9, 3) | (16, 4)) && fixed == *plan.indices() {
            if !const { valid_fixed::<ROWS, TERMS, P>() } { return None; }
            if let Some(result) = identity_product::<ROWS, TERMS, P>(control, precision_sticky, input) {
                return Some(result);
            }
            return run_products::<ROWS, TERMS, P>(control, precision_sticky, Operands::Direct(input));
        }
    }
    let plan = plan.indices();
    let mut rows = [[[0; 2]; TERMS]; ROWS];
    let mut index_bits = 0u8;
    for (row, expression) in rows.iter_mut().zip(plan) {
        for (out, &[left, right]) in row.iter_mut().zip(expression) {
            // Gather only within the local array. Reject any out-of-range
            // index before entering the numeric kernel or changing status.
            index_bits |= left | right;
            *out = [input[(left & 31) as usize], input[(right & 31) as usize]];
        }
    }
    if index_bits >= 32 { return None; }
    bounded_product_rows32(control, precision_sticky, &rows)
}

#[inline]
fn bounded_product_rows32<const ROWS: usize, const TERMS: usize>(
    control: u16,
    precision_sticky: bool,
    values: &[[[u32; 2]; TERMS]; ROWS],
) -> Option<([u32; ROWS], u16)> {
    run_products::<ROWS, TERMS, [[[u8; 2]; TERMS]; ROWS]>(
        control, precision_sticky, Operands::Gathered(values),
    )
}

enum Operands<'a, const N: usize, const T: usize> {
    Gathered(&'a [[[u32; 2]; T]; N]),
    Direct(&'a [u32; 32]),
}

#[inline]
fn run_products<const ROWS: usize, const TERMS: usize, P: MatrixPlan<ROWS, TERMS>>(
    control: u16, precision_sticky: bool, operands: Operands<'_, ROWS, TERMS>,
) -> Option<([u32; ROWS], u16)> {
    #[cfg(target_arch="x86_64")]{
        // 004101D0. With these exact columns every product in rows 3,
        // 7 and 11 is zero and each sum contains at least one +0. Outside
        // round-down this always yields +0. Row 15 still produces C1.
        let skip_column = const { affine_column::<ROWS, TERMS, P>() }
            && control & 0xc00 != 0x400
            && matches!(&operands, Operands::Direct(v) if
                (v[3] | v[7] | v[11] | v[19] | v[23] | v[27]) == 0 && v[15] == 0x3f800000);
        let mut saved = X87Scratch(core::mem::MaybeUninit::uninit());let mut output=[0u32;ROWS];let status:u16;
        let(batched,previous_control)=batch::prepare(control);
        // SAFETY: fixed own arithmetic, live checked arrays, masked exceptions.
        // The native stack is balanced for every row. Between setup and restore
        // there are no callbacks, allocation, fallible operations or early exits.
        unsafe{
            if batched{
                if previous_control.is_none(){core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}
                else{
                    if !precision_sticky{core::arch::asm!("fnclex",options(nostack,preserves_flags));}
                    if previous_control!=Some(control){core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}
                }
            }else{core::arch::asm!("fnsave [{saved}]","fldcw [{control}]",saved=in(reg)saved.0.as_mut_ptr(),control=in(reg)&control,options(nostack,preserves_flags));}
        }
        match operands {
            Operands::Direct(input) => {
                // 004101D0, 00410590 and 00410430. Retain the exact FLD/FMUL
                // order, every intermediate FADDP and the final C1-producing store.
                macro_rules! direct {
                    ($r:literal, $tail:literal $(, $extra:ident = $side:literal)*) => {
                        // SAFETY: offset is in 0..=124 and the caller selects exactly
                        // nine or sixteen stores into output. The x87 stack balances.
                        unsafe { core::arch::asm!(
                            "fld dword ptr [{src}+{a}]", "fmul dword ptr [{src}+{b}]",
                            "fld dword ptr [{src}+{c}]", "fmul dword ptr [{src}+{d}]", "faddp st(1),st(0)",
                            "fld dword ptr [{src}+{e}]", "fmul dword ptr [{src}+{f}]", "faddp st(1),st(0)",
                            $tail, "fstp dword ptr [{dst}+{store_offset}]",
                            src = in(reg) input.as_ptr(), dst = in(reg) output.as_mut_ptr(),
                            store_offset = const $r * 4,
                            a = const offset::<ROWS, TERMS, P>($r, 0, 0),
                            b = const offset::<ROWS, TERMS, P>($r, 0, 1),
                            c = const offset::<ROWS, TERMS, P>($r, 1, 0),
                            d = const offset::<ROWS, TERMS, P>($r, 1, 1),
                            e = const offset::<ROWS, TERMS, P>($r, 2, 0),
                            f = const offset::<ROWS, TERMS, P>($r, 2, 1),
                            $($extra = const offset::<ROWS, TERMS, P>($r, 3, $side),)*
                            options(nostack, preserves_flags)
                        ); }
                    };
                }
                macro_rules! four {
                    ($r:literal) => {
                        direct!($r, "fld dword ptr [{src}+{g}]\nfmul dword ptr [{src}+{h}]\nfaddp st(1),st(0)", g = 0, h = 1)
                    };
                }
                // Axis rotations leave one basis row intact. All omitted
                // products are exact, and +0 survives except under round-down.
                // Always execute the final store to retain its x87 C1 flag.
                macro_rules! basis {
                    ($r:literal, $body:block) => {{
                        let at = 4*$r;
                        let mut unit = [0u32;4];
                        unit[$r] = 0x3f800000;
                        if const { row_product::<ROWS,TERMS,P>() } && control & 0xc00 != 0x400
                            && input[16+at..16+at+TERMS] == unit[..TERMS]
                            && !input[at..at+TERMS].contains(&0x80000000) {
                            output[$r*TERMS..($r+1)*TERMS].copy_from_slice(&input[at..at+TERMS]);
                        } else { $body }
                    }};
                }
                if ROWS == 9 && TERMS == 3 {
                    basis!(0, { direct!(0, ""); direct!(1, ""); direct!(2, ""); });
                    basis!(1, { direct!(3, ""); direct!(4, ""); direct!(5, ""); });
                    direct!(6, ""); direct!(7, ""); direct!(8, "");
                } else if ROWS == 16 && TERMS == 4 {
                    basis!(0, { four!(0); four!(1); four!(2); if !skip_column { four!(3); } });
                    basis!(1, { four!(4); four!(5); four!(6); if !skip_column { four!(7); } });
                    basis!(2, { four!(8); four!(9); four!(10); if !skip_column { four!(11); } });
                    // Exact products by zero and one. Preserve signed zero and
                    // round-down via the original path. Store 15 still sets C1.
                    if const { direct_translation::<ROWS, TERMS, P>() }
                        && skip_column && (input[28] | input[29] | input[30]) == 0
                        && input[31] == 0x3f800000
                        && !input[12..15].contains(&0x80000000) {
                        output[12..15].copy_from_slice(&input[12..15]);
                    } else {
                        four!(12); four!(13); four!(14);
                    }
                    four!(15);
                }
            }
            Operands::Gathered(values) => {
                for(pairs,result)in values.iter().zip(output.iter_mut()){
                    macro_rules! row{($tail:literal)=>{unsafe{core::arch::asm!(
                        "fld dword ptr [{values}]","fmul dword ptr [{values}+4]",
                        "fld dword ptr [{values}+8]","fmul dword ptr [{values}+12]","faddp st(1),st(0)",
                        $tail,"fstp dword ptr [{output}]",
                        values=in(reg)pairs.as_ptr(),output=in(reg)result,options(nostack,preserves_flags));}}}
                    match TERMS{
                        3=>row!("fld dword ptr [{values}+16]\nfmul dword ptr [{values}+20]\nfaddp st(1),st(0)"),
                        4=>row!("fld dword ptr [{values}+16]\nfmul dword ptr [{values}+20]\nfaddp st(1),st(0)\nfld dword ptr [{values}+24]\nfmul dword ptr [{values}+28]\nfaddp st(1),st(0)"),
                        _=>row!(""), // TERMS==2, checked before acquiring the environment.
                    }
                }
            }
        }
        unsafe{
            core::arch::asm!("fnstsw ax",out("ax")status,options(nostack,preserves_flags));
            if !batched{core::arch::asm!("frstor [{saved}]",saved=in(reg)saved.0.as_ptr(),options(nostack,preserves_flags));}
        }
        Some((output,(status&0x220)|if precision_sticky{0x20}else{0}))
    }
    #[cfg(not(target_arch="x86_64"))]{None}
}

#[cfg(target_arch = "x86_64")]
unsafe fn hardware(bits: u128, control: u16, operation: Operation) -> (u128, u16) {
    // FNSAVE/FRSTOR uses 108 bytes in the current 32-bit operand-size format.
    // Extra padding and alignment avoid relying on a packed Rust struct layout.
    #[repr(C, align(16))]
    struct Environment([u8; 128]);
    let mut saved = Environment([0; 128]);
    let input = bits.to_le_bytes();
    let mut output = [0u8; 16];
    let status: u16;
    let (batched, previous_control) = batch::prepare(control);
    let arithmetic=matches!(operation,Operation::Load32(_)|Operation::Multiply32(_)|Operation::Divide32(_)|Operation::ReverseDivide32(_));
    macro_rules! execute { ($instruction:literal,$tail:literal,$value:expr) => {{
        let value:u32=$value;
        // SAFETY: fixed arithmetic instructions, valid live local buffers;
        // no calls, allocation or early exit between save and restore. All x87
        // exceptions masked, stack begins empty, no CPU/SSE register is hidden.
        unsafe { if batched && arithmetic {
            // Balanced helpers share a private empty physical stack inside one
            // compiled slice. Clear exceptions; reinstall CW only when changed.
            if previous_control.is_none(){core::arch::asm!("fninit","fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}
            else{core::arch::asm!("fnclex",options(nostack,preserves_flags));if previous_control!=Some(control){core::arch::asm!("fldcw [{control}]",control=in(reg)&control,options(nostack,preserves_flags));}}
            core::arch::asm!("fld tbyte ptr [{input}]",
                $instruction,"fnstsw ax",$tail,"fstp tbyte ptr [{output}]",
                input=in(reg)input.as_ptr(),output=in(reg)output.as_mut_ptr(),
                value=in(reg)&value,out("ax")status,options(nostack,preserves_flags));
        }else if batched {
            core::arch::asm!("fninit", "fldcw [{control}]", "fld tbyte ptr [{input}]",
                $instruction,"fnstsw ax",$tail,"fstp tbyte ptr [{output}]",
                control=in(reg)&control,input=in(reg)input.as_ptr(),output=in(reg)output.as_mut_ptr(),
                value=in(reg)&value,out("ax")status,options(nostack,preserves_flags));
        }else{
            core::arch::asm!(
                "fnsave [{saved}]", "fldcw [{control}]", "fld tbyte ptr [{input}]",
                $instruction, "fnstsw ax", $tail,
                "fstp tbyte ptr [{output}]", "frstor [{saved}]",
                saved=in(reg) saved.0.as_mut_ptr(),control=in(reg) &control,
                input=in(reg) input.as_ptr(),output=in(reg) output.as_mut_ptr(),
                value=in(reg) &value, out("ax") status,
                options(nostack,preserves_flags));
        }}
    }} }
    match operation {
        Operation::Load32(v) => execute!("fstp st(0)\nfld dword ptr [{value}]", "", v),
        Operation::Multiply32(v) => execute!("fmul dword ptr [{value}]", "", v),
        Operation::Divide32(v) => execute!("fdiv dword ptr [{value}]", "", v),
        Operation::ReverseDivide32(v) => execute!("fdivr dword ptr [{value}]", "", v),
        Operation::Sin => execute!("fsin", "/* {value} */", 0),
        Operation::Cos => execute!("fcos", "/* {value} */", 0),
        Operation::Tan => execute!("fptan", "fstp st(0) /* {value} */", 0),
    }
    // Basic operations define C1/exceptions, not C0/C2/C3. Match the isolated
    // representation (TOP7, undefined bits zero) as binary80 already does.
    let status=if batched&&arithmetic{(status&0x23f)|0x3800}else{status};
    (u128::from_le_bytes(output), status)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn direct_matrix_matches_gathered_bits_and_status() {
        macro_rules! compare {
            ($n:literal, $t:literal) => {{
                type Order = [[[u8; 2]; $t]; $n];
                const ORDER: Order = {
                    let mut order = [[[0; 2]; $t]; $n];
                    let mut row = 0;
                    while row < $n {
                        let mut term = 0;
                        while term < $t {
                            let i = (row * 7 + term * 11) as u8 & 31;
                            order[row][term] = [i, 31 - i];
                            term += 1;
                        }
                        row += 1;
                    }
                    order
                };
                struct Fixed;
                impl MatrixPlan<$n, $t> for Fixed {
                    const FIXED: Option<Order> = Some(ORDER);
                    fn indices(&self) -> &Order { &ORDER }
                }
                for pc in [0x007f, 0x027f, 0x037f] {
                    for rc in [0, 0x400, 0x800, 0xc00] {
                        for sticky in [false, true] {
                            for seed in 0..16u32 {
                                let input = std::array::from_fn(|i| {
                                    let bits = (i as u32 + seed * 32).wrapping_mul(0x9e3779b9);
                                    match bits & 15 {
                                        0 => 0,
                                        1 => 0x80000000,
                                        _ => (bits & 0x807fffff) | ((100 + (bits >> 16) % 40) << 23),
                                    }
                                });
                                let check = || {
                                    let expected = matrix_product_rows32(pc | rc, sticky, &input, &ORDER).unwrap();
                                    assert_eq!(matrix_product_rows32(pc | rc, sticky, &input, &Fixed), Some(expected));
                                };
                                check();
                                compiled_slice(check);
                            }
                        }
                    }
                }
            }};
        }
        compare!(9, 3);
        compare!(16, 4);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn identity_matrix_matches_ordered_products() {
        macro_rules! compare {
            ($n:literal,$t:literal) => {{
                type Order = [[[u8;2];$t];$n];
                const PLAN:Order = {
                    let mut p=[[[0;2];$t];$n];let mut i=0;
                    while i<$n {let mut j=0;while j<$t {
                        p[i][j]=[(i%$t+4*j) as u8,(16+i/$t*4+j) as u8];j+=1;
                    } i+=1;}p
                };
                struct Fixed;
                impl MatrixPlan<$n,$t> for Fixed {
                    const FIXED:Option<Order>=Some(PLAN);
                    fn indices(&self)->&Order{&PLAN}
                }
                for right in [false,true] {for pc in [0x7f,0x27f,0x37f] {for rc in [0,0x400,0x800,0xc00] {for sticky in [false,true] {
                    let control=pc|rc;
                    let mut input=[0u32;32];let identity=if right {16}else{0};let other=16-identity;
                    for i in 0..$t {input[identity+5*i]=0x3f800000;}
                    for i in 0..16 {input[other+i]=if i%5==0 {0}else{((i as f32-7.0)*0.25).to_bits()};}
                    let expected=matrix_product_rows32(control,sticky,&input,&PLAN).unwrap();
                    assert_eq!(matrix_product_rows32(control,sticky,&input,&Fixed),Some(expected));
                    if rc!=0x400 {assert_eq!(identity_product::<$n,$t,Fixed>(control,sticky,&input),Some(expected));}
                    assert!(row_product::<$n,$t,Fixed>());
                    for row in 0..$t-1 {
                        let mut partial = [(-0.375f32).to_bits();32];
                        partial[16+row*4..16+row*4+$t].fill(0);
                        partial[16+row*5] = 1f32.to_bits();
                        partial[row*4] = if right {0} else {0x80000000};
                        assert_eq!(matrix_product_rows32(control,sticky,&partial,&Fixed),
                            matrix_product_rows32(control,sticky,&partial,&PLAN));
                    }
                }}}}
            }};
        }
        compare!(9,3);compare!(16,4);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[ignore = "isolated CPU timing"]
    fn bench_identity_and_vertex() {
        use std::hint::black_box;
        type Order = [[[u8;2];4];16];
        const PLAN:Order = {
            let mut p=[[[0;2];4];16];let mut i=0;
            while i<16 {let mut j=0;while j<4 {
                p[i][j]=[(i%4+4*j) as u8,(16+i/4*4+j) as u8];j+=1;
            }i+=1;}p
        };
        struct Fixed;
        impl MatrixPlan<16,4> for Fixed {
            const FIXED:Option<Order>=Some(PLAN);
            fn indices(&self)->&Order{&PLAN}
        }
        let mut input=[0u32;32];
        for i in 0..4 {input[5*i]=0x3f800000;}
        for i in 16..32 {input[i]=((i as f32-20.0)*0.125).to_bits();}
        let rows=[[[0x3f812345,0x3f912345];3];3];
        for fast in [false,true,true,false] {
            let start=std::time::Instant::now();
            compiled_slice(|| for _ in 0..200_000 {
                let data=black_box(&input);
                let value=if fast {matrix_product_rows32(0x37f,true,data,&Fixed)} else if data.iter().fold(true,|valid,&v| valid & bounded_product_operand(v)) {
                    run_products::<16,4,Fixed>(0x37f,true,Operands::Direct(data))
                } else {None};
                black_box(value.unwrap());
            });
            eprintln!("identity fast={fast} ns={:.2}",start.elapsed().as_nanos() as f64/200_000.0);
            let start=std::time::Instant::now();
            compiled_slice(|| for _ in 0..200_000 {
                black_box(vertex_rows32(0x37f,fast,black_box(&rows),0x3f000000,0x3f800000).unwrap());
            });
            eprintln!("vertex sticky={fast} ns={:.2}",start.elapsed().as_nanos() as f64/200_000.0);
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn affine_column_matches_ordered_products_including_negative_zero() {
        type Order = [[[u8; 2]; 4]; 16];
        const PLAN: Order = {
            let mut p = [[[0;2];4];16];
            let mut i = 0;
            while i < 16 {
                let mut j = 0;
                while j < 4 {
                    p[i][j] = [(i%4+4*j) as u8,(16+i/4*4+j) as u8];
                    j += 1;
                }
                i += 1;
            }
            p
        };
        struct Fixed;
        impl MatrixPlan<16,4> for Fixed {
            const FIXED: Option<Order> = Some(PLAN);
            fn indices(&self) -> &Order { &PLAN }
        }
        assert!(affine_column::<16,4,Fixed>());
        assert!(direct_translation::<16,4,Fixed>());
        for rc in [0,0x400,0x800,0xc00] {
            for last in [0,0x80000000,0x3f800000] {
                let mut input = [(-1.25f32).to_bits();32];
                for i in [3,7,11,19,23,27] { input[i] = 0; }
                input[15] = 0x3f800000;
                input[28..31].fill(0);
                input[31] = 0x3f800000;
                input[12] = last;
                let reference = matrix_product_rows32(0x37f|rc,false,&input,&PLAN).unwrap();
                assert_eq!(matrix_product_rows32(0x37f|rc,false,&input,&Fixed),Some(reference));
                input[27] = last;
                let expected = matrix_product_rows32(0x37f|rc,false,&input,&PLAN).unwrap();
                assert_eq!(matrix_product_rows32(0x37f|rc,false,&input,&Fixed),Some(expected));
            }
        }
    }

    #[test]
    fn matrix_guards_match_scalar_bounds_and_reject_high_indices() {
        for sign in [0u32, 1 << 31] {
            for exponent in 0..=255u32 {
                for fraction in [0, 1, 0x7fffff] {
                    let bits = sign | (exponent << 23) | fraction;
                    let expected = bits & 0x7fffffff == 0 || (97..=143).contains(&exponent);
                    assert_eq!(bounded_product_operand(bits), expected);
                }
            }
        }
        for bad in 32..=255u8 {
            for pair in [[bad, 0], [31, bad]] {
                assert!(matrix_product_rows32(0x037f, false, &[0; 32],
                    &[[[0, 1], pair]]).is_none());
            }
        }
    }

    #[test]
    fn zero_angle_shortcut_matches_raw_hardware_and_keeps_signed_zero_and_control_guards(){
        #[cfg(target_arch="x86_64")]
        for pc in[0x007fu16,0x027f,0x037f]{for rc in[0,0x400,0x800,0xc00]{for bits in[0u128,1<<79]{for operation in[Operation::Sin,Operation::Cos]{
            let control=pc|rc;
            let expected=unsafe{hardware(bits,control,operation)};
            assert_eq!(calculate(bits,control,operation),Ok(expected));
            compiled_slice(||{
                assert!(calculate(0x3fff8000000000000001,control^0x400,Operation::Multiply32(0x3f19999a)).is_ok());
                assert_eq!(calculate(bits,control,operation),Ok(expected));
                assert_eq!(unsafe{hardware(bits,control,operation)},expected);
            });
        }}}}
        for control in[0x035f,0x017f]{assert!(calculate(0,control,Operation::Sin).is_err());}
        assert!(calculate(1u128<<80,0x037f,Operation::Cos).is_err());
    }
    #[test]
    fn ordered_matrix_rows_match_individual_kernels_for_all_precisions_rounding_and_sticky_flags(){
        fn check<const N:usize,const T:usize>(control:u16,sticky:bool,seed:&mut u32){
            let mut rows=[[[0u32;2];T];N];
            for (i,value) in rows.iter_mut().flatten().flatten().enumerate(){
                *seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *value=match i%17{0=>0,1=>0x80000000,2=>0x3f800000,3=>0xbf800000,_=>(*seed&0x807fffff)|((97+(*seed>>24)%47)<<23)};
            }
            let reference=||{
                let(mut output,mut flags)=([0u32;N],if sticky{0x20}else{0});
                for(i,row)in rows.iter().enumerate(){let(v,s)=sum_products32_sticky(control,flags&0x20!=0,row).unwrap();output[i]=v;flags=s;}
                (output,flags)
            };
            let expected=reference();assert_eq!(product_rows32(control,sticky,&rows),Some(expected));
            compiled_slice(||{
                assert_eq!(product_rows32(control,sticky,&rows),Some(reference()));
                // Switching control inside nested ownership must also restore
                // the host and retain the explicit guest rounding on resume.
                compiled_slice(||{assert!(product_rows32(control^0x400,!sticky,&rows).is_some());});
                assert_eq!(product_rows32(control,sticky,&rows),Some(reference()));
            });
        }
        let mut seed=0x8371a51;
        for pc in[0x007fu16,0x027f,0x037f]{for rc in[0,0x400,0x800,0xc00]{for sticky in[false,true]{for _ in 0..64{
            check::<1,2>(pc|rc,sticky,&mut seed);check::<9,3>(pc|rc,sticky,&mut seed);check::<16,4>(pc|rc,sticky,&mut seed);
        }}}}
        assert!(product_rows32(0x037f,false,&[[[0u32;2];1];9]).is_none());
        assert!(product_rows32(0x037f,false,&[[[0u32;2];3];0]).is_none());
        assert!(product_rows32(0x037f,false,&[[[0u32;2];3];17]).is_none());
        for control in[0x035f,0x017f]{assert!(product_rows32(control,false,&[[[0u32;2];3];9]).is_none());}
        for value in[1,0x7f800000,0xff800000,0x7fc12345,0x2f800000,0x48800000]{assert!(product_rows32(0x037f,false,&[[[value;2];3];9]).is_none());}
    }
    #[test]
    fn depth_comparison_retains_extended_value_after_rounded_store(){
        let values=[[0x3f800001,0x3f7ffffe],[0,1f32.to_bits()],[0,1f32.to_bits()]];
        for control in [0x007f,0x027f,0x037f]{
            let(value,status)=depth_store_compare32(control,&values,0,1f32.to_bits()).unwrap();
            assert_eq!(value,1f32.to_bits());assert_ne!(status&0x20,0);
            assert_eq!(status&0x4500,if control==0x007f{0x4000}else{0x100});
        }
        assert!(depth_store_compare32(0x037f,&values,0,1).is_none());
    }
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn caller_environment_and_live_stack_are_preserved() {
        #[repr(C, align(16))]
        struct Environment([u8; 128]);
        let mut original = Environment([0; 128]);
        let mut before = Environment([0; 128]);
        let mut after = Environment([0; 128]);
        let cw = 0x077fu16;
        // SAFETY: local environment buffers and a balanced, masked x87 fixture.
        unsafe {
            core::arch::asm!("fnsave [{original}]","fldcw [{cw}]","fldpi","fld1","fnsave [{before}]","frstor [{before}]",original=in(reg) original.0.as_mut_ptr(),before=in(reg) before.0.as_mut_ptr(),cw=in(reg)&cw,options(nostack,preserves_flags));
        }
        let result = calculate(0, 0x37f, Operation::Cos);
        let added = add80(0x3fff8000000000000000, 0xbffe8000000000000000, 0x027f);
        assert_eq!(project_offset32(0x027f,1,2f32.to_bits(),2f32.to_bits(),4,3f32.to_bits()).unwrap().0,6f32.to_bits());
        assert_eq!(depth_store_compare32(0x027f,&[[2f32.to_bits(),3f32.to_bits()],[4f32.to_bits(),5f32.to_bits()],[6f32.to_bits(),7f32.to_bits()]],8f32.to_bits(),76f32.to_bits()).unwrap().0,76f32.to_bits());
        assert!(calculate(0, 0x037f, Operation::Load32(1)).is_ok());
        assert!(calculate(0, 0x037f, Operation::Multiply32(0x7f800000)).is_ok());
        assert!(calculate(
            0x3fff8000000000000000,
            0x037f,
            Operation::Multiply32(0x7f812345)
        )
        .is_ok());
        for op in [
            Binary::Subtract,
            Binary::Multiply,
            Binary::Divide,
            Binary::Atan2,
        ] {
            assert!(binary80(0x4000c000000000000000, 0x40008000000000000000, 0x027f, op).is_ok());
        }
        unsafe {
            core::arch::asm!("fnsave [{after}]","frstor [{original}]",after=in(reg) after.0.as_mut_ptr(),original=in(reg) original.0.as_ptr(),options(nostack,preserves_flags));
        }
        assert!(result.is_ok());
        assert_eq!(added.unwrap().0, 0x3ffe8000000000000000);
        assert_eq!(&before.0[..108], &after.0[..108]);
    }
    #[test]
    fn exact_values_and_contract_rejections() {
        let one = 0x3fff8000000000000000;
        assert_eq!(
            calculate(one, 0x37f, Operation::Multiply32(2f32.to_bits()))
                .unwrap()
                .0,
            0x40008000000000000000
        );
        assert_eq!(calculate(0, 0x37f, Operation::Sin).unwrap().0, 0);
        assert_eq!(calculate(0, 0x37f, Operation::Cos).unwrap().0, one);
        assert_eq!(calculate(0, 0x37f, Operation::Tan).unwrap().0, 0);
        assert!(calculate(one, 0x37e, Operation::Sin).is_err());
        assert!(calculate(1u128 << 64, 0x37f, Operation::Sin).is_err());
        assert!(calculate(1u128 << 80, 0x37f, Operation::Sin).is_err());
        assert_eq!(
            calculate(one, 0x37f, Operation::Multiply32(0x7fc12345))
                .unwrap()
                .0,
            0x7fffc123450000000000
        );
    }
    #[test]
    fn extended_binary_operand_order_rounding_and_exception_status() {
        let one = 0x3fff8000000000000000u128;
        let two = 0x40008000000000000000u128;
        let three = 0x4000c000000000000000u128;
        for precision in [0x007f, 0x027f, 0x037f] {
            assert_eq!(
                binary80(three, two, precision, Binary::Subtract).unwrap().0,
                one
            );
            assert_eq!(
                binary80(three, two, precision, Binary::Divide).unwrap().0,
                one + (1u128 << 62)
            );
            assert_eq!(
                binary80(three, two, precision, Binary::Multiply).unwrap().0,
                0x4001c000000000000000
            );
            let small = if precision == 0x007f {
                25
            } else if precision == 0x027f {
                54
            } else {
                65
            };
            let operand = ((16383 - small) as u128) << 64 | 1u128 << 63;
            let rounded = binary80(one, operand, precision, Binary::Add).unwrap();
            assert_eq!(rounded.0, one);
            assert_ne!(rounded.1 & 0x20, 0);
            let up = binary80(one, operand, precision | 0x0800, Binary::Add).unwrap();
            let significand_step = if precision == 0x007f {
                40
            } else if precision == 0x027f {
                11
            } else {
                0
            };
            assert_eq!(up.0, one + (1u128 << significand_step));
            assert_ne!(up.1 & 0x220, 0);
        }
        let divided = binary80(one, 0, 0x037f, Binary::Divide).unwrap();
        assert_eq!(divided.0, 0x7fff8000000000000000);
        assert_ne!(divided.1 & 4, 0);
        assert!(binary80(one, two, 0x037b, Binary::Divide).is_err());
        assert!(binary80(1u128 << 64, two, 0x037f, Binary::Multiply).is_err());
    }
    #[test]
    fn masked_ieee_memory_operands_keep_payloads_denormals_and_exception_flags() {
        let one = 0x3fff8000000000000000;
        for pc in [0x007f, 0x027f, 0x037f] {
            for rc in [0, 0x400, 0x800, 0xc00] {
                let cw = pc | rc;
                let tiny = calculate(one, cw, Operation::Multiply32(1)).unwrap();
                assert_eq!(tiny.0, (16234u128 << 64) | (1u128 << 63));
                assert_ne!(tiny.1 & 2, 0);
                assert_eq!(binary80(tiny.0, 0, cw, Binary::Add).unwrap().0, tiny.0);
                let infinite = calculate(one, cw, Operation::Multiply32(0x7f800000)).unwrap();
                assert_eq!(infinite.0, 0x7fff8000000000000000);
                let invalid = calculate(0, cw, Operation::Multiply32(0x7f800000)).unwrap();
                assert_eq!(invalid.0, 0xffffc000000000000000);
                assert_ne!(invalid.1 & 1, 0);
                let snan = calculate(one, cw, Operation::Multiply32(0x7f812345)).unwrap();
                assert_eq!(snan.0, 0x7fffc123450000000000);
                assert_ne!(snan.1 & 1, 0);
                assert_eq!(calculate(0, cw, Operation::Load32(1)).unwrap().0, tiny.0);
            }
        }
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod batch_tests {
    use super::*;
    // Capture every defined byte of the x87 environment, live registers and
    // MXCSR before/after normal, nested, rejected and unwinding slice exits.
    fn host_fixture(run: impl FnOnce() + std::panic::UnwindSafe, panic_expected: bool) {
        #[repr(C, align(16))]
        struct Env([u8; 128]);
        let mut original = Env([0; 128]);
        let mut before = Env([0; 128]);
        let mut after = Env([0; 128]);
        let mut mx_before = 0u32;
        let mut mx_after = 0u32;
        let control = 0x077fu16;
        unsafe {
            core::arch::asm!("fnsave [{original}]","fldcw [{cw}]","fldpi","fld1","fnsave [{before}]","frstor [{before}]","stmxcsr [{mx}]",
            original=in(reg)original.0.as_mut_ptr(),before=in(reg)before.0.as_mut_ptr(),cw=in(reg)&control,mx=in(reg)&mut mx_before,options(nostack,preserves_flags));
        }
        let result = std::panic::catch_unwind(run);
        unsafe {
            core::arch::asm!("fnsave [{after}]","frstor [{original}]","stmxcsr [{mx}]",
            after=in(reg)after.0.as_mut_ptr(),original=in(reg)original.0.as_ptr(),mx=in(reg)&mut mx_after,options(nostack,preserves_flags));
        }
        assert_eq!(result.is_err(), panic_expected);
        assert_eq!(&before.0[..108], &after.0[..108]);
        assert_eq!(mx_before, mx_after);
    }
    fn cases() -> Vec<Result<(u128, u16), String>> {
        let mut out = Vec::new();
        let mut seed = 0x19734a61u32;
        let mut values = vec![
            0,
            1u128 << 79,
            1,
            (1u128 << 63) - 1,
            0x00018000000000000000,
            0x3fff8000000000000000,
            0xbfff8000000000000000,
            0x3ffeffffffffffffffff,
            0x7ffeffffffffffffffff,
            0x7fff8000000000000000,
            0xffff8000000000000000,
            0x7fffc123450000000000,
            0x7fff8123456700000000,
        ];
        for _ in 0..19 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let exponent = 1 + (seed % 32766);
            values.push(
                ((seed as u128 & 1) << 79)
                    | ((exponent as u128) << 64)
                    | (1u128 << 63)
                    | ((seed as u128) << 31),
            );
        }
        for pc in [0x007fu16, 0x027f, 0x037f] {
            for rc in [0u16, 0x400, 0x800, 0xc00] {
                let cw = pc | rc;
                for &a in &values {
                    for &b in &values {
                        for op in [
                            Binary::Add,
                            Binary::Subtract,
                            Binary::Multiply,
                            Binary::Divide,
                            Binary::Atan2,
                        ] {
                            out.push(binary80(a, b, cw, op));
                        }
                    }
                }
                for &a in &values {
                    for value in [
                        0u32, 0x80000000, 1, 0x007fffff, 0x00800000, 0x3f800000, 0xbf800000,
                        0x7f7fffff, 0x7f800000, 0x7fc12345, 0x7f812345,
                    ] {
                        for op in [
                            Operation::Load32(value),
                            Operation::Multiply32(value),
                            Operation::Divide32(value),
                            Operation::ReverseDivide32(value),
                        ] {
                            out.push(calculate(a, cw, op));
                        }
                    }
                }
                for bits in [
                    0,
                    1u128 << 79,
                    0x3fff8000000000000000,
                    0xbfff8000000000000000,
                    0x40008000000000000000,
                    0x4002a000000000000000, //10 radians, beyond former graphics bound.
                    1, //Canonical extended denormal.
                    0x403e8000000000000000, //C2/no-change; poison physical condition history.
                    0x7fff8000000000000000, //Masked invalid.
                    0x7fffc123450000000000,
                ] {
                    for op in [Operation::Sin, Operation::Cos, Operation::Tan] {
                        out.push(calculate(bits, cw, op));
                    }
                }
                out.push(binary80(1u128 << 64, 0, cw, Binary::Add));
                out.push(calculate(1u128 << 80, cw, Operation::Sin));
            }
        }
        out
    }
    #[test]
    fn scoped_operations_match_isolated_bits_and_complete_status() {
        let expected = cases();
        let actual = compiled_slice(cases);
        assert_eq!(expected.len(), 78720);
        assert_eq!(expected.len(),actual.len());
        for (index,(expected,actual)) in expected.iter().zip(&actual).enumerate(){
            assert_eq!(expected,actual,"numeric case{index}");
        }
    }
    #[test]
    fn scopes_preserve_host_environment_for_normal_nested_error_and_unwind_exits() {
        host_fixture(
            || {
                compiled_slice(|| {
                    assert!(calculate(0, 0x37f, Operation::Cos).is_ok());
                    compiled_slice(|| {
                        assert!(binary80(0, 0, 0x027f, Binary::Divide).is_ok());
                    });
                    assert!(calculate(0, 0x37f, Operation::Load32(1)).is_ok());
                })
            },
            false,
        );
        host_fixture(|| compiled_slice(|| {}), false);
        host_fixture(
            || {
                compiled_slice(|| {
                    assert!(calculate(1u128 << 80, 0x37f, Operation::Sin).is_err());
                })
            },
            false,
        );
        host_fixture(
            || {
                compiled_slice(|| {
                    assert!(calculate(0, 0x37f, Operation::Cos).is_ok());
                    assert!(binary80(1u128 << 64, 0, 0x37f, Binary::Add).is_err());
                })
            },
            false,
        );
        host_fixture(
            || {
                compiled_slice(|| {
                    assert!(calculate(0, 0x37f, Operation::Cos).is_ok());
                    panic!("intentional compiled slice unwind");
                })
            },
            true,
        );
    }
    #[test]
    fn scoped_kernel_control_cache_preserves_rounding_and_cleared_virtual_precision() {
        let pairs = [
            [0x3fa00001, 0x3f19999b],
            [0xbf800001, 0x3f199999],
            [0x30800001, 0x30800001],
        ];
        let expected: Vec<_> = [0x007fu16, 0x027f, 0x037f]
            .into_iter()
            .flat_map(|pc| {
                [0u16, 0x400, 0x800, 0xc00]
                    .into_iter()
                    .map(move |rc| (pc | rc, sum_products32(pc | rc, &pairs).unwrap()))
            })
            .collect();
        host_fixture(
            || {
                compiled_slice(|| {
                    for _ in 0..1000 {
                        for &(cw, (bits, status)) in &expected {
                            let clean = sum_products32_sticky(cw, false, &pairs).unwrap();
                            assert_eq!(clean, (bits, status));
                            let sticky = sum_products32_sticky(cw, true, &pairs).unwrap();
                            assert_eq!(sticky, (bits, status | 0x20));
                            // Physical invalid/denormal history must not enter a bounded
                            // kernel's virtual status, even with virtual PE already set.
                            calculate(0, cw, Operation::Multiply32(0x7f800000)).unwrap();
                            let exact =
                                sum_products32_sticky(cw, true, &[[0x3f800000; 2]; 2]).unwrap();
                            assert_eq!(exact, (0x40000000, 0x20));
                            let cleared =
                                sum_products32_sticky(cw, false, &[[0x3f800000; 2]; 2]).unwrap();
                            assert_eq!(cleared, (0x40000000, 0));
                        }
                    }
                })
            },
            false,
        );
    }
    #[test]
    fn nested_caught_unwind_invalidates_control_before_resuming_outer_kernel() {
        host_fixture(
            || {
                compiled_slice(|| {
                    let pairs = [[0x3fa00001, 0x3f19999b]; 3];
                    let expected = sum_products32(0x0b7f, &pairs).unwrap();
                    let result = std::panic::catch_unwind(|| {
                        compiled_slice(|| {
                            sum_products32(0x007f, &pairs).unwrap();
                            panic!("intentional nested kernel unwind");
                        })
                    });
                    assert!(result.is_err());
                    assert_eq!(sum_products32(0x0b7f, &pairs).unwrap(), expected);
                })
            },
            false,
        );
    }
    #[test]
    fn ordered_dot_kernels_preserve_host_environment_inside_and_outside_scope() {
        host_fixture(
            || {
                let pairs = [[0x3fa00000, 0x3f19999a]; 4];
                for n in 2..=4 {
                    assert!(sum_products32(0x027f, &pairs[..n]).is_some());
                    compiled_slice(|| {
                        assert!(sum_products32(0x037f, &pairs[..n]).is_some());
                    });
                }
                assert!(sum_products32(0x037f, &[[0x7f800000; 2]; 2]).is_none());
                let rows=[[[0x3f99999a,0x3f19999a];4];16];
                assert!(product_rows32(0x037f,false,&rows).is_some());
                compiled_slice(||assert!(product_rows32(0x027f,true,&rows).is_some()));
            },
            false,
        );
    }
    #[test]
    fn concurrent_scopes_keep_independent_thread_control_and_environment() {
        let mut threads = Vec::new();
        for cw in [0x007fu16, 0x067f, 0x0b7f, 0x0f7f] {
            threads.push(std::thread::spawn(move || {
                host_fixture(
                    || {
                        let expected = binary80(
                            0x3fff8000000000000000,
                            0x3ffeaaaaaaaaaaaaaaab,
                            cw,
                            Binary::Multiply,
                        );
                        compiled_slice(|| {
                            for _ in 0..10000 {
                                assert_eq!(
                                    binary80(
                                        0x3fff8000000000000000,
                                        0x3ffeaaaaaaaaaaaaaaab,
                                        cw,
                                        Binary::Multiply
                                    ),
                                    expected
                                );
                            }
                        });
                    },
                    false,
                );
            }));
        }
        for t in threads {
            t.join().unwrap();
        }
    }
}

#[cfg(all(test,target_arch="x86_64"))]
mod full_sine_domain_tests{
 use super::*;
 #[test]fn sine_and_cosine_accept_physics_angles_and_preserve_native_range_and_ieee_results(){
  for pc in [0x007f,0x027f,0x037f]{for rc in [0,0x400,0x800,0xc00]{let cw=pc|rc;
   for op in [Operation::Sin,Operation::Cos]{
    for bits in [0x4002a000000000000000u128,0xc002a000000000000000,0x400a8000000000000000,1,1|(1u128<<79)]{
     let result=calculate(bits,cw,op).unwrap();assert_eq!(result.1&0x400,0);
     assert_eq!(compiled_slice(||calculate(bits,cw,op)).unwrap(),result);
    }
    for bits in [0x403e8000000000000000u128,0xc03e8000000000000000,0x403f8000000000000000]{
     let(value,status)=calculate(bits,cw,op).unwrap();assert_eq!(value,bits);assert_ne!(status&0x400,0);
    }
    let(value,status)=calculate(0x7fff8000000000000000,cw,op).unwrap();assert_eq!((value>>64)&0x7fff,0x7fff);assert_ne!(value&((1u128<<63)-1),0);assert_ne!(status&1,0);
   }
  }}
  assert!(calculate(0x8000000000000000,0x37f,Operation::Sin).is_err());
  assert!(calculate(0,0x37e,Operation::Sin).is_err());
  assert!(calculate(0,0x17f,Operation::Sin).is_err());
  assert!(calculate(1u128<<80,0x37f,Operation::Sin).is_err());
  assert!(calculate(0x4002a000000000000000,0x37f,Operation::Tan).is_err());
 }
}
