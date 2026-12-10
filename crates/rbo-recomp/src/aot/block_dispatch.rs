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

/// Routes have unique PCs, checked by the caller while generating block bodies.
pub(super) fn emit(source: &mut String, routes: &[(u32, usize)]) {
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
            writeln!(source, "group_{group}::b_{pc:08x},").unwrap();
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
            writeln!(source, "{pc} => group_{group}::b_{pc:08x}(m),").unwrap();
        }
        source.push_str("_ => untranslated_target(m),\n}\n}\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
