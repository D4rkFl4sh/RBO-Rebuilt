//! Emit the guest PC lookup for already generated native blocks.
use std::fmt::Write;

const MIN_INDEXED_BLOCKS: usize = 128;
const MAX_INDEX_SLOTS: u64 = 1024 * 1024;
const MAX_SLOTS_PER_BLOCK: u64 = 128;

fn index_bounds(routes: &[(u32, usize)]) -> Option<(u32, u64)> {
    if routes.len() < MIN_INDEXED_BLOCKS || routes.len() > u16::MAX as usize {
        return None;
    }
    let first = routes.iter().map(|&(pc, _)| pc).min()?;
    let last = routes.iter().map(|&(pc, _)| pc).max()?;
    let slots = u64::from(last) - u64::from(first) + 1;
    (slots <= MAX_INDEX_SLOTS && slots <= MAX_SLOTS_PER_BLOCK * routes.len() as u64)
        .then_some((first, slots))
}

pub(super) fn uses_local_flow(start: u32) -> bool {
    matches!(start,
        0x427020 | 0x43e730 | 0x43fd50 | 0x442230 | 0x43fb10 | 0x43f830
        | 0x446740 | 0x43af10 | 0x447720 | 0x426d90 | 0x428aa0 | 0x4470e0
        | 0x445e10 | 0x4460e0 | 0x446000 | 0x427b60 | 0x43be90 | 0x44ace0
        | 0x410890 | 0x40f7a0 | 0x427b00
        | 0x412c30 | 0x449080 | 0x426a20 | 0x40f6c0 | 0x4457a0 | 0x446c20
        | 0x401850 | 0x4448d0 | 0x436390 | 0x43b0a0 | 0x4109e0 | 0x4461d0
        | 0x42eff0 | 0x42f070 | 0x4103f0 | 0x443960 | 0x43be60 | 0x444530
        | 0x4483e0 | 0x445ed0 | 0x447fd0 | 0x447d10 | 0x448340 | 0x440920
        | 0x446350 | 0x4464d0 | 0x445b30 | 0x445f50 | 0x4462f0 | 0x446b20
        | 0x436010 | 0x428190 | 0x428210 | 0x428270 | 0x428350
        | 0x428480 | 0x428530 | 0x4285c0 | 0x428600
        | 0x4466a0 | 0x445d40 | 0x446fe0 | 0x440a90 | 0x445c20
        | 0x427d50 | 0x40fc00 | 0x411a58 | 0x426a50
        | 0x411490 | 0x448a90 | 0x4121f0 | 0x40fa00 | 0x411070 | 0x43ced0 | 0x427960
        | 0x436420 | 0x4362c0 | 0x40fad0 | 0x440550 | 0x464c70
        | 0x445a50 | 0x40d490 | 0x428680 | 0x428710 | 0x428780
        | 0x4287f0 | 0x428850 | 0x4288e0 | 0x428940 | 0x428960 | 0x4289e0 | 0x428a70)
}

fn direct_entry(pc: u32) -> bool {
    matches!(pc, 0x446740 | 0x445ed0 | 0x446000 | 0x4460e0 | 0x4483e0 | 0x4448d0)
}

// Resolve every static edge before emitting the structured routine. Partial
// module selections keep the resumable dispatcher.
fn draw_source(group: usize, routes: &[(u32, usize)], functions: &[super::Function]) -> Option<String> {
    let template = include_str!("draw_447720.rs");
    let mut code = template.replace("GROUP", &format!("group_{group}"));
    for token in template.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if let Some(hex) = token.strip_prefix("b_") {
            let pc = u32::from_str_radix(hex, 16).ok()?;
            if !routes.contains(&(pc, group)) { return None; }
        }
        if let Some(hex) = token.strip_prefix("child_") {
            let target = u32::from_str_radix(hex, 16).ok()?;
            let &(_, owner) = routes.iter().find(|&&(pc, _)| pc == target)?;
            let handler = if functions[owner].start == target && direct_entry(target) {
                format!("enter_{owner}")
            } else if uses_local_flow(functions[owner].start) {
                format!("local_{owner}")
            } else {
                format!("group_{owner}::b_{target:08x}")
            };
            code = code.replace(token, &handler);
        }
    }
    Some(code)
}

/// Routes have unique PCs, checked by the caller while generating block bodies.
pub(super) fn emit(source: &mut String, routes: &[(u32, usize)], functions: &[super::Function]) {
    // Keep decoded jumps inside the owning routine. The same generated
    // blocks still perform all ticks, memory checks and x87 operations.
    let mut local = vec![false; functions.len()];
    for (group, function) in functions.iter().enumerate() {
        if !uses_local_flow(function.start) {
            continue;
        }
        local[group] = true;
        let structured = function.start == 0x447720 && draw_source(group, routes, functions)
            .map(|code| source.push_str(&code)).is_some();
        writeln!(source, "fn local_{group}(m: &mut Machine) -> Result<Flow> {{").unwrap();
        if function.start == 0x447720 {
            writeln!(source, "rbo_runtime::x87::compare_f64_scope(m.fpu.control, || body_{group}(m))\n}}").unwrap();
            writeln!(source, "fn body_{group}(m: &mut Machine) -> Result<Flow> {{").unwrap();
        }
        if structured {
            source.push_str("if m.pc == 0x447720 {
    static DRAW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *DRAW.get_or_init(|| std::env::var(\"RBO_STRUCTURED_DRAW\").as_deref() == Ok(\"1\")) {
        return draw_447720(m);
    }
}\n");
        }
        // Direct hot calls already paid for entry in link_call. Share the
        // continuation with arbitrary resumes, without cloning the loop.
        let split = direct_entry(function.start) && routes.contains(&(function.start, group));
        if split {
            let start = function.start;
            writeln!(source, "if m.pc == {start} {{ return enter_{group}(m); }}
                resume_{group}(m, None)
            }}
            #[inline(always)]
            fn enter_{group}(m: &mut Machine) -> Result<Flow> {{
                let flow = group_{group}::b_{start:08x}(m)?;
                if matches!(&flow, Flow::Return(_)) {{ return Ok(flow); }}
                resume_{group}(m, Some(flow))
            }}
            fn resume_{group}(m: &mut Machine, mut entry: Option<Flow>) -> Result<Flow> {{").unwrap();
        }
        source.push_str("let mut pc = m.pc;\nlet mut first = true;\nloop {\nlet flow = ");
        if split { source.push_str("if let Some(flow) = entry.take() { flow } else {"); }
        // Frequent direct calls enter at the symbol, while suspended calls
        // can resume at any legal interior block. Charge the first block once.
        let fast_entry = !split && matches!(function.start, 0x447720 | 0x446740 | 0x4483e0
            | 0x401850 | 0x43af10 | 0x43b0a0 | 0x428aa0 | 0x427d50
            | 0x4448d0 | 0x440550 | 0x4461d0 | 0x442230 | 0x43fd50 | 0x43fb10
            | 0x40fad0 | 0x426d90 | 0x464c70 | 0x427b60)
            && routes.contains(&(function.start,group));
        if fast_entry {
            let start = function.start;
            writeln!(source,"if first && pc == {start} {{ group_{group}::b_{start:08x}(m)? }} else {{").unwrap();
        }
        source.push_str("match pc {\n");
        for &(pc, owner) in routes {
            if owner == group {
                writeln!(source, "{pc} => {{
                    if !first && !m.link_block(pc) {{ return Ok(Flow::Jump(pc)); }}
                    group_{group}::b_{pc:08x}(m)?
                }},").unwrap();
            }
        }
        source.push_str("_ => return Ok(Flow::Jump(pc)),\n}");
        if fast_entry || split { source.push('}'); }
        source.push_str(";\nfirst = false;\nmatch flow {\nFlow::Jump(next) => pc = next,\n");
        // Only follow an acyclic set of reviewed call edges. A nested service,
        // unknown target or exhausted slice returns to the normal driver.
        // Leave the guest return address on the stack for any partial exit.
        let callees: &[u32] = match function.start {
            // Leaf table accessors and the shared, non-recursive record scan.
            0x43e730 => &[0x4268b0, 0x4268c0],
            0x43fd50 => &[0x442230],
            0x43fb10 => &[0x43f830],
            0x411490 => &[0x410ff0],
            0x448a90 => &[0x4483e0],
            0x4121f0 => &[0x411070],
            0x40fa00 => &[0x40f960],
            0x411070 => &[0x410de0, 0x410ef0, 0x410f60],
            0x43ced0 => &[0x442230,0x448810],
            0x40fad0 => &[0x40f680, 0x40fa00],
            0x440550 => &[0x41d950, 0x440330, 0x4404c0, 0x4404f0, 0x442890, 0x444dd0, 0x44aba0],
            0x445a50 => &[0x47010c],
            0x40d490 => &[0x410bc0],
            0x43af10 =>
                &[0x4101b0, 0x4101d0, 0x410890, 0x40f680, 0x4109e0, 0x410ad0, 0x410b00],
            0x446740 => &[0x4101b0, 0x40f7a0, 0x40f6c0, 0x449080, 0x412c30,
                0x43b0a0, 0x40d490, 0x449010, 0x4466a0, 0x40d430],
            0x4470e0 => &[0x42f0e0, 0x42f0f0, 0x446c20, 0x4101b0, 0x412c30,
                0x43b0a0, 0x40d490, 0x4457a0, 0x40d430, 0x446fe0],
            0x4466a0 => &[0x410b40],
            0x445d40 | 0x445c20 => &[0x47010c],
            0x446fe0 => &[0x412c30, 0x446db0],
            0x436420 => &[0x415e20, 0x43caf0],
            0x4362c0 => &[0x415e20, 0x433b60, 0x437800],
            0x4109e0 => &[0x410430],
            0x42eff0 => &[0x40f680, 0x42f0e0, 0x42f0f0, 0x410ad0, 0x42f100],
            0x42f070 => &[0x40f680, 0x42f0e0, 0x42f0f0, 0x410ad0, 0x42f100],
            0x4103f0 => &[0x4101d0],
            0x445ed0 => &[0x445e10, 0x445d40, 0x445da0, 0x445b30],
            // Leave recursive scene traversal on the outer dispatcher.
            0x4483e0 => &[0x440920, 0x435df0, 0x447fd0, 0x442360, 0x40d5c0,
                0x446350, 0x447d10, 0x448340, 0x440dc0, 0x432500, 0x4464d0, 0x40d430, 0x40d310],
            0x43b0a0 => &[0x42eff0, 0x42f040, 0x40f6a0, 0x43af10, 0x4103f0],
            0x401850 => &[0x40d430, 0x40d490, 0x42f070, 0x42f0d0,
                0x40f6a0, 0x40f6c0, 0x43af10, 0x4103f0],
            0x4448d0 => &[0x443960, 0x444530, 0x43be90, 0x43be60],
            0x436010 => &[0x435e10, 0x435e20, 0x435e30, 0x435e40, 0x435e70, 0x435e90,
                0x435ea0, 0x435ec0, 0x435f60, 0x435f90, 0x435fc0, 0x4362c0, 0x436390, 0x436420],
            0x428190 => &[0x42a360],
            0x428270 => &[0x4253c0, 0x429100],
            0x4462f0 => &[0x47010c],
            0x446b20 => &[0x40d490],
            0x436390 => &[0x40d410, 0x4301d0, 0x4301f0, 0x432680, 0x434350, 0x436350, 0x436360, 0x436370, 0x436380],
            0x440920 => &[0x4408f0],
            0x448340 => &[0x432500, 0x432510],
            0x447d10 => &[0x40d430, 0x40d600, 0x4470e0, 0x447720],
            0x447fd0 => &[0x40f680, 0x40f6a0, 0x4101b0, 0x4103f0, 0x410890,
                0x4109e0, 0x42eff0, 0x42f040, 0x435df0, 0x440bb0, 0x447db0, 0x447e90],
            0x445e10 => &[0x47010c],
            0x446000 => &[0x47010c],
            0x447720 => &[0x40d430, 0x40d5c0, 0x440a90, 0x445a50, 0x445b30,
                0x445c20, 0x445ed0, 0x445f50, 0x4462f0, 0x446730, 0x446b20,
                0x446fe0, 0x4493a0, 0x47010c, 0x446740, 0x446000, 0x446c20, 0x4461d0, 0x4460e0],
            0x410890 => &[0x410590],
            0x428aa0 => &[0x427b60, 0x426a20, 0x415310, 0x415380, 0x415b20,
                0x428190, 0x428210, 0x428270, 0x4282d0, 0x428350, 0x4283a0,
                0x428420, 0x428480, 0x428510, 0x428530, 0x4285c0, 0x428600,
                0x428680, 0x428710, 0x428780, 0x4287f0, 0x428850,
                0x4288e0, 0x428940, 0x428960, 0x4289e0, 0x428a70],
            _ => &[],
        };
        for &target in callees {
            let Some(&(_, callee)) = routes.iter().find(|&&(pc,_)| pc == target) else { continue };
            let handler = if functions[callee].start == target && direct_entry(target) {
                format!("enter_{callee}")
            } else if uses_local_flow(functions[callee].start) {
                format!("local_{callee}")
            } else {
                format!("group_{callee}::b_{target:08x}")
            };
            let call = if function.start == 0x447720 {
                format!("m.profile_draw_child({target}, {handler})")
            } else {
                format!("{handler}(m)")
            };
            writeln!(source, "Flow::Call {{ target: {target}, return_to }} if m.link_call({target}, return_to)? => {{
                match {call}? {{
                    Flow::Return(cleanup) => {{
                        pc = m.pop32()?;
                        m.regs[4] = m.regs[4].wrapping_add(u32::from(cleanup));
                    }}
                    Flow::Jump(next) => pc = next,
                    partial => return Ok(partial),
                }}
            }},").unwrap();
        }
        source.push_str("other => return Ok(other),\n}\n}\n}\n");
    }
    let entry = |pc: u32, group: usize| {
        if local[group] { format!("local_{group}") }
        else { format!("group_{group}::b_{pc:08x}") }
    };
    source.push_str(
        "#[cold]\n\
         fn untranslated_target(m: &mut Machine) -> Result<Flow> {\n\
         Err(format!(\"Untranslated target {:08x}; no original-code fallback\", m.pc))\n\
         }\n",
    );
    if let Some((first, slots)) = index_bounds(routes) {
        // Zero is the untranslated ordinal. The remaining ordinals address the
        // exact same functions as the match arms, with no address rounding.
        writeln!(source, "const DISPATCH_BASE: u32 = {first};").unwrap();
        writeln!(source, "const DISPATCH_OFFSETS: [usize; {}] = [", routes.len()).unwrap();
        for &(pc, _) in routes {
            writeln!(source, "{},", pc - first).unwrap();
        }
        source.push_str("];\n");
        writeln!(
            source,
            "static DISPATCH_INDEX: [u16; {slots}] = {{\n\
             let mut slots = [0; {slots}];\n\
             let mut i = 0;\n\
             while i < DISPATCH_OFFSETS.len() {{\n\
             slots[DISPATCH_OFFSETS[i]] = (i + 1) as u16;\n\
             i += 1;\n\
             }}\n\
             slots\n\
             }};"
        )
        .unwrap();
        writeln!(
            source,
            "static DISPATCH_BLOCKS: [fn(&mut Machine) -> Result<Flow>; {}] = [\n\
             untranslated_target,",
            routes.len() + 1
        )
        .unwrap();
        for &(pc, group) in routes {
            writeln!(source, "{},", entry(pc,group)).unwrap();
        }
        source.push_str(
            "];\n\
             pub fn dispatch(m: &mut Machine) -> Result<Flow> {\n\
             let offset = m.pc.wrapping_sub(DISPATCH_BASE) as usize;\n\
             let ordinal = DISPATCH_INDEX.get(offset).copied().unwrap_or(0);\n\
             DISPATCH_BLOCKS[usize::from(ordinal)](m)\n\
             }\n",
        );
    } else {
        source.push_str("pub fn dispatch(m: &mut Machine) -> Result<Flow> {\nmatch m.pc {\n");
        for &(pc, group) in routes {
            writeln!(source, "{pc} => {}(m),", entry(pc,group)).unwrap();
        }
        source.push_str("_ => untranslated_target(m),\n}\n}\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_calls_use_exact_entries_and_keep_interior_resume() {
        let functions = [0x447720,0x446740,0x445ed0,0x446000,0x4460e0,0x4483e0,0x4448d0]
            .map(|start| super::super::Function { start, end:start+8, group:"test", name:"test" });
        let mut routes = Vec::new();
        for (group, f) in functions.iter().enumerate() {
            routes.extend([(f.start,group),(f.start+4,group)]);
        }
        let mut text = String::new();
        emit(&mut text, &routes, &functions);
        for group in 1..functions.len() {
            assert!(text.contains(&format!("fn enter_{group}(")));
            assert!(text.contains(&format!("resume_{group}(m, None)")));
            if group <= 4 {
                assert!(text.contains(&format!("m.profile_draw_child({}, enter_{group})",functions[group].start)));
            }
        }
        assert!(text.contains("!m.link_block(pc)"));
    }

    #[test]
    fn caps_dense_index_and_keeps_small_or_sparse_matches() {
        assert_eq!(index_bounds(&[]), None);
        assert_eq!(index_bounds(&[(10, 1)]), None);
        let mut routes: Vec<_> = (0..128).map(|i| (u32::MAX - 2 * i, 0)).collect();
        assert_eq!(index_bounds(&routes), Some((u32::MAX - 254, 255)));
        routes[6].0 = 0;
        assert_eq!(index_bounds(&routes), None);

        let largest: Vec<_> = (0..u16::MAX as u32).map(|pc| (pc * 2, 0)).collect();
        assert_eq!(index_bounds(&largest), Some((0, 131_069)));
        let mut too_many = largest;
        too_many.push((u32::MAX, 0));
        assert_eq!(index_bounds(&too_many), None);
    }
}
