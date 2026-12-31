// Native control flow for the verified 00447720 interval. The guest stack
// remains observable to child routines. Short instruction budgets resume
// through the original bounded kernel before any writes to that block.
fn draw_447720(m: &mut Machine) -> Result<Flow> {
    let mut pc = m.pc;
    macro_rules! at {
        ($ip:literal) => {{
                m.steps += 1;
                m.pc = $ip;
            }};
    }
    macro_rules! begin {
        ($at:literal, $count:literal, $fallback:ident) => {{
                if pc != $at || ($at != 0x447720 && !m.link_block(pc)) {
                    return Ok(Flow::Jump(pc));
                }
                if m.budget.saturating_sub(m.steps) < $count {
                    return GROUP::$fallback(m);
                }
            }};
    }
    macro_rules! invoke {
        ($target:literal, $ret:literal, $run:path) => {{
                if !m.link_call($target, $ret)? {
                    return Ok(Flow::Call { target: $target, return_to: $ret });
                }
                pc = match m.profile_draw_child($target, $run)? {
                    Flow::Return(cleanup) => {
                        let next = m.pop32()?;
                        m.regs[4] = m.regs[4].wrapping_add(u32::from(cleanup));
                        next
                    }
                    Flow::Jump(next) => next,
                    partial => return Ok(partial),
                };
            }};
    }

    begin!(0x447720, 14, b_00447720);
    if !m.try_graphics_entry::<0x447720>() {
        at!(0x447720); m.regs[4] = m.sub(m.regs[4], 0x308u32, 32);
        at!(0x447726); m.push32(m.regs[3])?;
        at!(0x447727); m.push32(m.regs[5])?;
        at!(0x447728); m.regs[5] = m.memory.read32(m.regs[4].wrapping_add(0x314u32))?;
        at!(0x44772f); m.push32(m.regs[6])?;
        at!(0x447730); m.regs[6] = m.memory.read32(m.regs[4].wrapping_add(0x31cu32))?;
        at!(0x447737); m.push32(m.regs[7])?;
    }
    if let Some(next) = m.try_draw_record() { pc = next; } else {
        at!(0x447738); m.regs[1] = m.memory.read32(m.regs[5].wrapping_add(0x7ecu32))?;
        at!(0x44773e); m.memory.write32(m.regs[4].wrapping_add(0x10u32), 0x0u32)?;
        at!(0x447746); m.regs[0] = m.memory.read16(m.regs[6].wrapping_add(0x30u32))? as u32 as i16 as i32 as u32;
        at!(0x44774a); m.regs[1] = m.add(m.regs[1], 0x44u32, 32);
        at!(0x44774d); m.regs[0] = m.memory.read32(m.regs[1].wrapping_add(m.regs[0].wrapping_mul(4)).wrapping_add(0x10u32))?;
        at!(0x447751); m.sub(m.regs[0], 0xffffffffu32, 32);
        at!(0x447754); pc = if m.flags & 64 == 0 { 0x447763 } else { 0x447756 };
    }
    if pc == 0x447756 {

        begin!(0x447756, 7, b_00447756);
        if m.try_graphics_return::<776, true, false>(0x447762) { return Ok(Flow::Return(0)); }
        at!(0x447756); m.regs[7] = m.pop32()?;
        at!(0x447757); m.regs[6] = m.pop32()?;
        at!(0x447758); m.regs[5] = m.pop32()?;
        at!(0x447759); m.regs[0] = m.logic(0, 32);
        at!(0x44775b); m.regs[3] = m.pop32()?;
        at!(0x44775c); m.regs[4] = m.add(m.regs[4], 0x308u32, 32);
        at!(0x447762); return Ok(Flow::Return(0));
    }

    begin!(0x447763, 26, b_00447763);
    if !m.try_record_fields() {
        at!(0x447763); m.regs[2] = m.regs[0].wrapping_add(m.regs[0].wrapping_mul(2));
        m.steps += 1; m.regs[2] = m.regs[2].wrapping_mul(8);
        at!(0x447769); m.regs[2] = m.sub(m.regs[2], m.regs[0], 32);
        at!(0x44776b); m.regs[0] = m.memory.read32(m.regs[1].wrapping_add(0xfb0u32))?;
        at!(0x447771); m.regs[1] = m.memory.read32(m.regs[6])?;
        at!(0x447773); m.memory.write32(m.regs[4].wrapping_add(0x20u32), 0x3f800000u32)?;
        at!(0x44777b); m.regs[7] = m.regs[0].wrapping_add(m.regs[2].wrapping_mul(4));
        at!(0x44777e); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x4u32))?;
        at!(0x447781); m.regs[0] = m.memory.read32(m.regs[6].wrapping_add(0xcu32))?;
        at!(0x447784); m.memory.write32(m.regs[4].wrapping_add(0x5cu32), m.regs[1])?;
        at!(0x447788); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x10u32))?;
        at!(0x44778b); m.memory.write32(m.regs[4].wrapping_add(0x60u32), m.regs[2])?;
    }
    if !m.try_record_call_frame() {
        at!(0x44778f); m.memory.write32(m.regs[4].wrapping_add(0x80u32), m.regs[0])?;
        at!(0x447796); m.regs[2] = m.regs[4].wrapping_add(0x20u32);
        at!(0x44779a); m.memory.write32(m.regs[4].wrapping_add(0x84u32), m.regs[1])?;
        at!(0x4477a1); m.regs[0] = m.regs[4].wrapping_add(0x18u32);
        at!(0x4477a5); m.push32(m.regs[2])?;
        at!(0x4477a6); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x60u32))?;
        at!(0x4477a9); m.regs[1] = m.regs[4].wrapping_add(0x58u32);
        if !m.try_push_args([m.regs[0], m.regs[1], m.regs[6], m.regs[2]], 0x4477b0) {
            at!(0x4477ad); m.push32(m.regs[0])?;
            at!(0x4477ae); m.push32(m.regs[1])?;
            at!(0x4477af); m.push32(m.regs[6])?;
            at!(0x4477b0); m.push32(m.regs[2])?;
        }
        at!(0x4477b1); m.memory.write32(m.regs[4].wrapping_add(0x5cu32), m.regs[7])?;
        at!(0x4477b5); m.memory.write32(m.regs[4].wrapping_add(0x2cu32), 0x3f800000u32)?;
    }
    at!(0x4477bd); invoke!(0x446c20, 0x4477c2, child_446c20);

    begin!(0x4477c2, 20, b_004477c2);
    at!(0x4477c2); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x4cu32))?;
    at!(0x4477c5); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0xd8u32))?;
    at!(0x4477cc); m.regs[0] = m.memory.read32(m.regs[6].wrapping_add(0x48u32))?;
    at!(0x4477cf); m.regs[3] = m.memory.read32(m.regs[4].wrapping_add(0xd4u32))?;
    at!(0x4477d6); m.regs[2] = m.add(m.regs[2], m.regs[1], 32);
    at!(0x4477d8); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x2cu32))?;
    at!(0x4477db); m.regs[3] = m.add(m.regs[3], m.regs[0], 32);
    at!(0x4477dd); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0xdcu32))?;
    at!(0x4477e4); m.memory.write32(m.regs[4].wrapping_add(0xd8u32), m.regs[2])?;
    at!(0x4477eb); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x50u32))?;
    at!(0x4477ee); m.regs[0] = m.add(m.regs[0], m.regs[2], 32);
    at!(0x4477f0); m.regs[2] = m.regs[4].wrapping_add(0xecu32);
    at!(0x4477f7); m.memory.write32(m.regs[4].wrapping_add(0xdcu32), m.regs[0])?;
    at!(0x4477fe); m.regs[0] = m.memory.read32(m.regs[6].wrapping_add(0x28u32))?;
    if !m.try_push_args([m.regs[2], m.regs[5]], 0x447802) {
        at!(0x447801); m.push32(m.regs[2])?;
        at!(0x447802); m.push32(m.regs[5])?;
    }
    at!(0x447803); m.memory.write32(m.regs[4].wrapping_add(0xdcu32), m.regs[3])?;
    at!(0x44780a); m.memory.write32(m.regs[4].wrapping_add(0xc0u32), m.regs[0])?;
    at!(0x447811); m.memory.write32(m.regs[4].wrapping_add(0xc4u32), m.regs[1])?;
    at!(0x447818); invoke!(0x445a50, 0x44781d, child_445a50);

    begin!(0x44781d, 5, b_0044781d);
    at!(0x44781d); m.regs[3] = m.regs[0];
    at!(0x44781f); m.regs[4] = m.add(m.regs[4], 0x1cu32, 32);
    at!(0x447822); m.logic(m.regs[3], 32);
    at!(0x447824); m.memory.write32(m.regs[4].wrapping_add(0x14u32), m.regs[3])?;
    at!(0x447828); pc = if m.flags & 64 == 0 { 0x447830 } else { 0x44782a };
    if pc == 0x44782a {

        begin!(0x44782a, 2, b_0044782a);
        at!(0x44782a); m.memory.write32(m.regs[4].wrapping_add(0x14u32), m.regs[7])?;
        at!(0x44782e); m.regs[3] = m.regs[7];
        pc = 0x447830;
    }

    begin!(0x447830, 7, b_00447830);
    at!(0x447830); m.regs[1] = m.memory.read16(m.regs[5].wrapping_add(0x2aeu32))? as u32 as i16 as i32 as u32;
    at!(0x447837); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0xe4u32))?;
    at!(0x44783e); m.regs[2] = m.memory.read16(m.regs[5].wrapping_add(0x2acu32))? as u32 as i16 as i32 as u32;
    if !m.try_push_args([m.regs[0], m.regs[1], m.regs[2]], 0x447847) {
        at!(0x447845); m.push32(m.regs[0])?;
        at!(0x447846); m.push32(m.regs[1])?;
        at!(0x447847); m.push32(m.regs[2])?;
    }
    at!(0x447848); invoke!(0x445b30, 0x44784d, child_445b30);

    begin!(0x44784d, 1, b_0044784d);
    at!(0x44784d); if m.try_truncate_call(0x447852) { pc = 0x447852; } else { invoke!(0x47010c, 0x447852, child_47010c); }

    begin!(0x447852, 11, b_00447852);
    at!(0x447852); m.memory.write32(m.regs[4].wrapping_add(0xc4u32), m.regs[0])?;
    at!(0x447859); m.regs[0] = m.regs[4].wrapping_add(0x58u32);
    at!(0x44785d); m.regs[1] = m.regs[4].wrapping_add(0x90u32);
    at!(0x447864); m.push32(m.regs[0])?;
    at!(0x447865); m.regs[2] = m.regs[4].wrapping_add(0x90u32);
    at!(0x44786c); m.push32(m.regs[1])?;
    at!(0x44786d); m.regs[0] = m.regs[4].wrapping_add(0xecu32);
    if !m.try_push_args([m.regs[2], m.regs[0], m.regs[5]], 0x447876) {
        at!(0x447874); m.push32(m.regs[2])?;
        at!(0x447875); m.push32(m.regs[0])?;
        at!(0x447876); m.push32(m.regs[5])?;
    }
    at!(0x447877); invoke!(0x445c20, 0x44787c, child_445c20);

    begin!(0x44787c, 7, b_0044787c);
    at!(0x44787c); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x24u32))?;
    at!(0x44787f); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x20u32))?;
    at!(0x447882); m.push32(m.regs[1])?;
    at!(0x447883); m.regs[0] = m.regs[4].wrapping_add(0x114u32);
    if !m.try_push_args([m.regs[2], m.regs[0]], 0x44788b) {
        at!(0x44788a); m.push32(m.regs[2])?;
        at!(0x44788b); m.push32(m.regs[0])?;
    }
    at!(0x44788c); invoke!(0x445f50, 0x447891, child_445f50);

    begin!(0x447891, 8, b_00447891);
    at!(0x447891); m.regs[1] = m.regs[4].wrapping_add(0x54u32);
    at!(0x447895); m.regs[2] = m.regs[4].wrapping_add(0x5cu32);
    at!(0x447899); m.push32(m.regs[1])?;
    at!(0x44789a); m.regs[0] = m.regs[4].wrapping_add(0x168u32);
    if !m.try_push_args([m.regs[2], m.regs[0], m.regs[7]], 0x4478a3) {
        at!(0x4478a1); m.push32(m.regs[2])?;
        at!(0x4478a2); m.push32(m.regs[0])?;
        at!(0x4478a3); m.push32(m.regs[7])?;
    }
    at!(0x4478a4); invoke!(0x4461d0, 0x4478a9, child_4461d0);

    begin!(0x4478a9, 4, b_004478a9);
    at!(0x4478a9); m.regs[7] = m.memory.read32(m.regs[4].wrapping_add(0x64u32))?;
    at!(0x4478ad); m.regs[4] = m.add(m.regs[4], 0x3cu32, 32);
    at!(0x4478b0); m.logic(m.regs[7], 32);
    at!(0x4478b2); pc = if m.flags & 64 != 0 { 0x447963 } else { 0x4478b8 };
    if pc == 0x4478b8 {

        begin!(0x4478b8, 2, b_004478b8);
        at!(0x4478b8); m.fpu.fild32(m.memory.read32(m.regs[7].wrapping_add(0x8u32))? as i32)?;
        at!(0x4478bb); if m.try_truncate_call(0x4478c0) { pc = 0x4478c0; } else { invoke!(0x47010c, 0x4478c0, child_47010c); }

        begin!(0x4478c0, 3, b_004478c0);
        at!(0x4478c0); m.fpu.fild32(m.memory.read32(m.regs[7].wrapping_add(0xcu32))? as i32)?;
        at!(0x4478c3); m.regs[3] = m.regs[0];
        at!(0x4478c5); if m.try_truncate_call(0x4478ca) { pc = 0x4478ca; } else { invoke!(0x47010c, 0x4478ca, child_47010c); }

        begin!(0x4478ca, 3, b_004478ca);
        at!(0x4478ca); m.fpu.fild32(m.memory.read32(m.regs[7])? as i32)?;
        at!(0x4478cc); m.memory.write32(m.regs[4].wrapping_add(0x44u32), m.regs[0])?;
        at!(0x4478d0); if m.try_truncate_call(0x4478d5) { pc = 0x4478d5; } else { invoke!(0x47010c, 0x4478d5, child_47010c); }

        begin!(0x4478d5, 3, b_004478d5);
        at!(0x4478d5); m.fpu.fild32(m.memory.read32(m.regs[7].wrapping_add(0x4u32))? as i32)?;
        at!(0x4478d8); m.memory.write32(m.regs[4].wrapping_add(0x2cu32), m.regs[0])?;
        at!(0x4478dc); if m.try_truncate_call(0x4478e1) { pc = 0x4478e1; } else { invoke!(0x47010c, 0x4478e1, child_47010c); }

        begin!(0x4478e1, 31, b_004478e1);
        at!(0x4478e1); m.regs[1] = m.regs[0];
        at!(0x4478e3); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0xa4u32))?;
        at!(0x4478ea); m.regs[2] = m.regs[4].wrapping_add(0x34u32);
        at!(0x4478ee); m.regs[7] = m.memory.read32(m.regs[4].wrapping_add(0x44u32))?;
        at!(0x4478f2); m.push32(m.regs[2])?;
        at!(0x4478f3); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x64u32))?;
        at!(0x4478f7); m.push32(m.regs[0])?;
        at!(0x4478f8); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x64u32))?;
        at!(0x4478fc); m.push32(m.regs[2])?;
        at!(0x4478fd); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x90u32))?;
        at!(0x447904); m.push32(m.regs[0])?;
        at!(0x447905); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x90u32))?;
        if !m.try_push_args([m.regs[2], m.regs[0]], 0x44790d) {
            at!(0x44790c); m.push32(m.regs[2])?;
            at!(0x44790d); m.push32(m.regs[0])?;
        }
        at!(0x44790e); m.regs[0] = m.regs[7];
        at!(0x447910); m.regs[2] = ((m.regs[0] as i32) >> 31) as u32;
        at!(0x447911); m.regs[0] = m.sub(m.regs[0], m.regs[2], 32);
        at!(0x447913); m.regs[0] = m.sar32(m.regs[0], 0x1u32);
        at!(0x447915); m.push32(m.regs[0])?;
        at!(0x447916); m.regs[0] = m.regs[3];
        at!(0x447918); m.regs[2] = ((m.regs[0] as i32) >> 31) as u32;
        at!(0x447919); m.regs[0] = m.sub(m.regs[0], m.regs[2], 32);
        at!(0x44791b); m.regs[0] = m.sar32(m.regs[0], 0x1u32);
        if !m.try_push_args([m.regs[0], m.regs[7], m.regs[3], 0x0u32, m.regs[1]], 0x447922) {
            at!(0x44791d); m.push32(m.regs[0])?;
            at!(0x44791e); m.push32(m.regs[7])?;
            at!(0x44791f); m.push32(m.regs[3])?;
            at!(0x447920); m.push32(0x0u32)?;
            at!(0x447922); m.push32(m.regs[1])?;
        }
        at!(0x447923); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x5cu32))?;
        at!(0x447927); m.push32(m.regs[1])?;
        at!(0x447928); invoke!(0x446730, 0x44792d, child_446730);

        begin!(0x44792d, 3, b_0044792d);
        at!(0x44792d); m.regs[4] = m.add(m.regs[4], 0x34u32, 32);
        at!(0x447930); m.logic((m.regs[0] & 255), 8);
        at!(0x447932); pc = if m.flags & 64 == 0 { 0x447941 } else { 0x447934 };
        if pc == 0x447934 {

            begin!(0x447934, 7, b_00447934);
            if m.try_graphics_return::<776, true, false>(0x447940) { return Ok(Flow::Return(0)); }
            at!(0x447934); m.regs[7] = m.pop32()?;
            at!(0x447935); m.regs[6] = m.pop32()?;
            at!(0x447936); m.regs[5] = m.pop32()?;
            at!(0x447937); m.regs[0] = m.logic(0, 32);
            at!(0x447939); m.regs[3] = m.pop32()?;
            at!(0x44793a); m.regs[4] = m.add(m.regs[4], 0x308u32, 32);
            at!(0x447940); return Ok(Flow::Return(0));
        }

        begin!(0x447941, 7, b_00447941);
        at!(0x447941); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x38u32))?;
        if !m.try_push_args([m.regs[2], 0x1e0u32, 0x280u32, 0x0u32, 0x0u32], 0x447951) {
            at!(0x447944); m.push32(m.regs[2])?;
            at!(0x447945); m.push32(0x1e0u32)?;
            at!(0x44794a); m.push32(0x280u32)?;
            at!(0x44794f); m.push32(0x0u32)?;
            at!(0x447951); m.push32(0x0u32)?;
        }
        at!(0x447953); invoke!(0x4493a0, 0x447958, child_4493a0);

        begin!(0x447958, 3, b_00447958);
        at!(0x447958); m.regs[7] = m.memory.read32(m.regs[4].wrapping_add(0x3cu32))?;
        at!(0x44795c); m.regs[3] = m.memory.read32(m.regs[4].wrapping_add(0x28u32))?;
        at!(0x447960); m.regs[4] = m.add(m.regs[4], 0x14u32, 32);
        pc = 0x447963;
    }

    begin!(0x447963, 7, b_00447963);
    at!(0x447963); m.regs[0] = m.logic(0, 32);
    at!(0x447965); m.regs[2] = m.logic(0, 32);
    at!(0x447967); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[6].wrapping_add(0x1cu32))? as u32) );
    at!(0x44796a); m.logic(m.regs[3], 32);
    at!(0x44796c); m.regs[2] = (m.regs[2] & !255) | ((m.memory.read8(m.regs[0].wrapping_add(0x48aefcu32))? as u32) );
    at!(0x447972); m.memory.write32(m.regs[4].wrapping_add(0x2cu32), m.regs[2])?;
    at!(0x447976); pc = if m.flags & 64 != 0 { 0x447c63 } else { 0x44797c };
    if pc == 0x44797c {

        begin!(0x44797c, 18, b_0044797c);
        at!(0x44797c); m.fpu.fild32(m.memory.read32(m.regs[6].wrapping_add(0x14u32))? as i32)?;
        at!(0x44797f); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x4cu32))?;
        at!(0x447983); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x38u32))?;
        at!(0x447986); m.memory.write32(m.regs[4].wrapping_add(0xb0u32), m.regs[0])?;
        at!(0x44798d); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x30u32))?;
        at!(0x447991); m.fmul32(m.regs[4].wrapping_add(0x18u32))?;
        at!(0x447995); m.memory.write32(m.regs[4].wrapping_add(0xacu32), m.regs[1])?;
        at!(0x44799c); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x50u32))?;
        at!(0x4479a0); m.logic(m.regs[0], 32);
        at!(0x4479a2); m.memory.write32(m.regs[4].wrapping_add(0xb4u32), m.regs[1])?;
        at!(0x4479a9); m.memory.write32(m.regs[4].wrapping_add(0xbcu32), 0x1u32)?;
        at!(0x4479b4); m.fstp32(m.regs[4].wrapping_add(0x18u32))?;
        at!(0x4479b8); m.fpu.fild32(m.memory.read32(m.regs[6].wrapping_add(0x18u32))? as i32)?;
        at!(0x4479bb); m.memory.write32(m.regs[4].wrapping_add(0xd4u32), 0x3f800000u32)?;
        at!(0x4479c6); m.memory.write32(m.regs[4].wrapping_add(0x14u32), 0x0u32)?;
        at!(0x4479ce); m.fmul32(m.regs[4].wrapping_add(0x20u32))?;
        at!(0x4479d2); m.fstp32(m.regs[4].wrapping_add(0x20u32))?;
        at!(0x4479d6); pc = if (m.regs[0] as i32) <= 0 { 0x447c1d } else { 0x4479dc };
        if pc == 0x4479dc {

            begin!(0x4479dc, 2, b_004479dc);
            at!(0x4479dc); m.regs[7] = m.regs[4].wrapping_add(0x138u32);
            at!(0x4479e3); pc = 0x4479e9;
            loop {
                if pc == 0x4479e5 {

                    begin!(0x4479e5, 1, b_004479e5);
                    at!(0x4479e5); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x2cu32))?;
                    pc = 0x4479e9;
                }

                begin!(0x4479e9, 12, b_004479e9);
                // Resolve the two candidate layer pointers.
                at!(0x4479e9); m.regs[1] = m.memory.read32(m.regs[7])?;
                // A layer record has 23 words. Only SUB and the final ADD
                // expose their flags to a potentially faulting memory access.
                let layer = m.regs[1];
                let words = m.sub(layer.wrapping_mul(24), layer, 32);
                m.regs[0] = words;
                m.steps += 3;
                at!(0x4479f3);
                let base = m.memory.read32(m.regs[4].wrapping_add(0x48))?;
                let offset = words.wrapping_mul(4);
                m.regs[1] = base.wrapping_add(offset);
                m.regs[0] = m.add(offset, m.regs[3], 32);
                m.steps += 3;
                at!(0x4479fe); m.memory.write32(m.regs[4].wrapping_add(0x24u32), m.regs[1])?;
                at!(0x447a02); m.memory.write32(m.regs[4].wrapping_add(0x1cu32), m.regs[0])?;
                at!(0x447a06); m.sub(m.memory.read32(m.regs[0].wrapping_add(0x34u32))?, 0x0u32, 32);
                at!(0x447a0a); pc = if m.flags & 64 == 0 { 0x447a10 } else { 0x447a0c };
                if pc == 0x447a0c {

                    begin!(0x447a0c, 1, b_00447a0c);
                    at!(0x447a0c); m.memory.write32(m.regs[4].wrapping_add(0x1cu32), m.regs[1])?;
                    pc = 0x447a10;
                }

                begin!(0x447a10, 4, b_00447a10);
                at!(0x447a10); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[6].wrapping_add(0x1cu32))? as u32) );
                at!(0x447a13); m.memory.write8(0x80cbb0u32, 0x2u32 as u8)?;
                at!(0x447a1a); m.sub((m.regs[0] & 255), 0x2u32, 8);
                at!(0x447a1c); pc = if m.flags & 64 != 0 { 0x447a24 } else { 0x447a1e };
                if pc == 0x447a1e {

                    begin!(0x447a1e, 1, b_00447a1e);
                    at!(0x447a1e); m.memory.write8(0x80cbb0u32, (m.regs[2] & 255) as u8)?;
                    pc = 0x447a24;
                }

                begin!(0x447a24, 12, b_00447a24);
                at!(0x447a24); m.regs[2] = (m.regs[2] & !255) | ((m.memory.read8(0x4940dcu32)? as u32) );
                at!(0x447a2a); m.regs[0] = m.regs[4].wrapping_add(0x8eu32);
                at!(0x447a31); m.memory.write8(0x80cbb1u32, (m.regs[2] & 255) as u8)?;
                at!(0x447a37); m.regs[2] = m.regs[4].wrapping_add(0x8cu32);
                if !m.try_push_args([m.regs[0], m.regs[2]], 0x447a3f) {
                    at!(0x447a3e); m.push32(m.regs[0])?;
                    at!(0x447a3f); m.push32(m.regs[2])?;
                }
                at!(0x447a40); m.regs[0] = m.regs[4].wrapping_add(0x92u32);
                at!(0x447a47); m.regs[2] = m.regs[4].wrapping_add(0x90u32);
                if !m.try_push_args([m.regs[0], m.regs[2], m.regs[1]], 0x447a50) {
                    at!(0x447a4e); m.push32(m.regs[0])?;
                    at!(0x447a4f); m.push32(m.regs[2])?;
                    at!(0x447a50); m.push32(m.regs[1])?;
                }
                at!(0x447a51); invoke!(0x440a90, 0x447a56, child_440a90);

                begin!(0x447a56, 13, b_00447a56);
                if !m.try_layer_args() {
                    at!(0x447a56); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x34u32))?;
                    at!(0x447a5a); m.regs[0] = m.regs[4].wrapping_add(0x120u32);
                    at!(0x447a61); m.regs[1] = m.regs[4].wrapping_add(0xecu32);
                    at!(0x447a68); m.push32(m.regs[0])?;
                    at!(0x447a69); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x30u32))?;
                    at!(0x447a6d); m.push32(m.regs[1])?;
                    at!(0x447a6e); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x38u32))?;
                    at!(0x447a72); m.push32(m.regs[2])?;
                    at!(0x447a73); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x44u32))?;
                    if !m.try_push_args([m.regs[0], m.regs[1], m.regs[2]], 0x447a79) {
                        at!(0x447a77); m.push32(m.regs[0])?;
                        at!(0x447a78); m.push32(m.regs[1])?;
                        at!(0x447a79); m.push32(m.regs[2])?;
                    }
                }
                at!(0x447a7a); invoke!(0x445ed0, 0x447a7f, child_445ed0);

                begin!(0x447a7f, 5, b_00447a7f);
                at!(0x447a7f); m.regs[0] = m.regs[4].wrapping_add(0x138u32);
                at!(0x447a86); m.regs[1] = m.regs[4].wrapping_add(0x80u32);
                if !m.try_push_args([m.regs[0], m.regs[1]], 0x447a8e) {
                    at!(0x447a8d); m.push32(m.regs[0])?;
                    at!(0x447a8e); m.push32(m.regs[1])?;
                }
                at!(0x447a8f); invoke!(0x4462f0, 0x447a94, child_4462f0);

                begin!(0x447a94, 13, b_00447a94);
                at!(0x447a94); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x140u32))?;
                at!(0x447a9b); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x144u32))?;
                at!(0x447aa2); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x58u32))?;
                at!(0x447aa6); m.memory.write32(m.regs[4].wrapping_add(0x100u32), m.regs[2])?;
                at!(0x447aad); m.memory.write32(m.regs[4].wrapping_add(0x104u32), m.regs[0])?;
                at!(0x447ab4); m.regs[0] = m.memory.read32(m.regs[5].wrapping_add(0x7ecu32))?;
                at!(0x447aba); m.regs[2] = m.memory.read32(m.regs[1].wrapping_add(0x28u32))?;
                at!(0x447abd); m.regs[4] = m.add(m.regs[4], 0x34u32, 32);
                at!(0x447ac0); m.regs[1] = m.memory.read32(m.regs[0].wrapping_add(m.regs[2].wrapping_mul(4)).wrapping_add(0xff8u32))?;
                at!(0x447ac7); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[6].wrapping_add(0x55u32))? as u32) );
                at!(0x447aca); m.logic((m.regs[0] & 255), 8);
                at!(0x447acc); m.memory.write32(m.regs[4].wrapping_add(0x58u32), m.regs[1])?;
                at!(0x447ad0); pc = if m.flags & 64 == 0 { 0x447b3a } else { 0x447ad2 };
                if pc == 0x447ad2 {

                    begin!(0x447ad2, 9, b_00447ad2);
                    let args = [0xd8, 0xf0, 0x1c, 0x24].map(|offset| m.regs[4].wrapping_add(offset));
                    if m.try_push_args(args, 0x447aeb) {
                        m.regs[..3].copy_from_slice(&[args[1], args[2], args[3]]);
                        m.steps += 4; // Four address calculations, no flag writes.
                    } else {
                        at!(0x447ad2); m.regs[2] = m.regs[4].wrapping_add(0xd8u32);
                        at!(0x447ad9); m.regs[0] = m.regs[4].wrapping_add(0xf0u32);
                        at!(0x447ae0); m.push32(m.regs[2])?;
                        at!(0x447ae1); m.regs[1] = m.regs[4].wrapping_add(0x20u32);
                        at!(0x447ae5); m.push32(m.regs[0])?;
                        at!(0x447ae6); m.regs[2] = m.regs[4].wrapping_add(0x2cu32);
                        if !m.try_push_args([m.regs[1], m.regs[2]], 0x447aeb) {
                            at!(0x447aea); m.push32(m.regs[1])?;
                            at!(0x447aeb); m.push32(m.regs[2])?;
                        }
                    }
                    at!(0x447aec); invoke!(0x446000, 0x447af1, child_446000);

                    begin!(0x447af1, 10, b_00447af1);
                    at!(0x447af1); m.memory.write32(m.regs[4].wrapping_add(0xacu32), m.regs[0])?;
                    let args = [0xe8, 0x100, 0x2c, 0x34].map(|offset| m.regs[4].wrapping_add(offset));
                    if m.try_push_args(args, 0x447b11) {
                        m.regs[..3].copy_from_slice(&[args[3], args[1], args[2]]);
                        m.steps += 4; // Four address calculations, no flag writes.
                    } else {
                        at!(0x447af8); m.regs[0] = m.regs[4].wrapping_add(0xe8u32);
                        at!(0x447aff); m.regs[1] = m.regs[4].wrapping_add(0x100u32);
                        at!(0x447b06); m.push32(m.regs[0])?;
                        at!(0x447b07); m.regs[2] = m.regs[4].wrapping_add(0x30u32);
                        at!(0x447b0b); m.push32(m.regs[1])?;
                        at!(0x447b0c); m.regs[0] = m.regs[4].wrapping_add(0x3cu32);
                        if !m.try_push_args([m.regs[2], m.regs[0]], 0x447b11) {
                            at!(0x447b10); m.push32(m.regs[2])?;
                            at!(0x447b11); m.push32(m.regs[0])?;
                        }
                    }
                    at!(0x447b12); invoke!(0x4460e0, 0x447b17, child_4460e0);

                    begin!(0x447b17, 4, b_00447b17);
                    at!(0x447b17); m.regs[1] = m.regs[4].wrapping_add(0x74u32);
                    at!(0x447b1b); m.memory.write32(m.regs[4].wrapping_add(0xc0u32), m.regs[0])?;
                    at!(0x447b22); m.push32(m.regs[1])?;
                    at!(0x447b23); invoke!(0x446740, 0x447b28, child_446740);

                    begin!(0x447b28, 5, b_00447b28);
                    at!(0x447b28); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x34u32))?;
                    at!(0x447b2c); m.regs[4] = m.add(m.regs[4], 0x24u32, 32);
                    at!(0x447b2f); m.regs[1] = m.logic(m.regs[1] | m.regs[0], 32);
                    at!(0x447b31); m.memory.write32(m.regs[4].wrapping_add(0x10u32), m.regs[1])?;
                    at!(0x447b35); pc = 0x447bf3;
                } else {

                    begin!(0x447b3a, 2, b_00447b3a);
                    at!(0x447b3a); m.logic(m.memory.read8(m.regs[5].wrapping_add(0x70u32))? as u32 & 0x1u32, 8);
                    at!(0x447b3e); pc = if m.flags & 64 == 0 { 0x447b70 } else { 0x447b40 };
                    if pc == 0x447b40 {

                        begin!(0x447b40, 7, b_00447b40);
                        at!(0x447b40); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x20u32))?;
                        at!(0x447b43); m.regs[0] = m.memory.read32(m.regs[6].wrapping_add(0x24u32))?;
                        at!(0x447b46); m.regs[1] = m.regs[4].wrapping_add(0x54u32);
                        at!(0x447b4a); m.memory.write32(m.regs[4].wrapping_add(0x9cu32), m.regs[2])?;
                        at!(0x447b51); m.push32(m.regs[1])?;
                        at!(0x447b52); m.memory.write32(m.regs[4].wrapping_add(0xa4u32), m.regs[0])?;
                        at!(0x447b59); invoke!(0x446740, 0x447b5e, child_446740);

                        begin!(0x447b5e, 5, b_00447b5e);
                        at!(0x447b5e); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x14u32))?;
                        at!(0x447b62); m.regs[4] = m.add(m.regs[4], 0x4u32, 32);
                        at!(0x447b65); m.regs[1] = m.logic(m.regs[1] | m.regs[0], 32);
                        at!(0x447b67); m.memory.write32(m.regs[4].wrapping_add(0x10u32), m.regs[1])?;
                        at!(0x447b6b); pc = 0x447bf3;
                    } else {

                        begin!(0x447b70, 9, b_00447b70);
                        let args = [0xd8, 0xf0, 0x1c, 0x24].map(|offset| m.regs[4].wrapping_add(offset));
                        if m.try_push_args(args, 0x447b89) {
                            m.regs[..3].copy_from_slice(&[args[1], args[2], args[3]]);
                            m.steps += 4; // Four address calculations, no flag writes.
                        } else {
                            at!(0x447b70); m.regs[2] = m.regs[4].wrapping_add(0xd8u32);
                            at!(0x447b77); m.regs[0] = m.regs[4].wrapping_add(0xf0u32);
                            at!(0x447b7e); m.push32(m.regs[2])?;
                            at!(0x447b7f); m.regs[1] = m.regs[4].wrapping_add(0x20u32);
                            at!(0x447b83); m.push32(m.regs[0])?;
                            at!(0x447b84); m.regs[2] = m.regs[4].wrapping_add(0x2cu32);
                            if !m.try_push_args([m.regs[1], m.regs[2]], 0x447b89) {
                                at!(0x447b88); m.push32(m.regs[1])?;
                                at!(0x447b89); m.push32(m.regs[2])?;
                            }
                        }
                        at!(0x447b8a); invoke!(0x446000, 0x447b8f, child_446000);

                        begin!(0x447b8f, 6, b_00447b8f);
                        at!(0x447b8f); m.memory.write32(m.regs[4].wrapping_add(0xacu32), m.regs[0])?;
                        at!(0x447b96); m.regs[0] = m.memory.read32(m.regs[6].wrapping_add(0x24u32))?;
                        at!(0x447b99); m.regs[1] = m.regs[4].wrapping_add(0x64u32);
                        at!(0x447b9d); m.memory.write32(m.regs[4].wrapping_add(0xb0u32), m.regs[0])?;
                        at!(0x447ba4); m.push32(m.regs[1])?;
                        at!(0x447ba5); invoke!(0x446740, 0x447baa, child_446740);

                        begin!(0x447baa, 7, b_00447baa);
                        at!(0x447baa); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x24u32))?;
                        at!(0x447bae); m.regs[4] = m.add(m.regs[4], 0x14u32, 32);
                        at!(0x447bb1); m.regs[1] = m.logic(m.regs[1] | m.regs[0], 32);
                        at!(0x447bb3); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[5].wrapping_add(0x70u32))? as u32) );
                        at!(0x447bb6); m.logic((m.regs[0] & 255) & 0x2u32, 8);
                        at!(0x447bb8); m.memory.write32(m.regs[4].wrapping_add(0x10u32), m.regs[1])?;
                        at!(0x447bbc); pc = if m.flags & 64 == 0 { 0x447bf3 } else { 0x447bbe };
                        if pc == 0x447bbe {

                            begin!(0x447bbe, 1, b_00447bbe);
                            at!(0x447bbe); invoke!(0x40d5c0, 0x447bc3, child_40d5c0);

                            begin!(0x447bc3, 9, b_00447bc3);
                            at!(0x447bc3); m.memory.write32(m.regs[0].wrapping_add(0xcu32), 0xffffffffu32)?;
                            at!(0x447bca); m.memory.write32(m.regs[0].wrapping_add(0x14u32), 0x0u32)?;
                            at!(0x447bd1); m.memory.write32(m.regs[0].wrapping_add(0x1cu32), 0x2u32)?;
                            at!(0x447bd8); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x9cu32))?;
                            at!(0x447bdf); m.regs[2] = m.shr(m.regs[2], 0x18u32)?;
                            if !m.try_push_args([m.regs[0], 0xc8u32], 0x447be3) {
                                at!(0x447be2); m.push32(m.regs[0])?;
                                at!(0x447be3); m.push32(0xc8u32)?;
                            }
                            at!(0x447be8); m.memory.write32(m.regs[0].wrapping_add(0x20u32), m.regs[2])?;
                            at!(0x447beb); invoke!(0x40d430, 0x447bf0, child_40d430);

                            begin!(0x447bf0, 1, b_00447bf0);
                            at!(0x447bf0); m.regs[4] = m.add(m.regs[4], 0x8u32, 32);
                            pc = 0x447bf3;
                        }
                    }
                }

                begin!(0x447bf3, 9, b_00447bf3);
                at!(0x447bf3); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x14u32))?;
                at!(0x447bf7); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x30u32))?;
                m.regs[0] = m.regs[0].wrapping_add(1);
                m.regs[7] = m.regs[7].wrapping_add(12);
                m.sub(m.regs[0], m.regs[1], 32);
                m.steps += 3;
                at!(0x447c01); m.memory.write8(0x80cbb0u32, 0x1u32 as u8)?;
                at!(0x447c08); m.memory.write8(0x80cbb1u32, 0x1u32 as u8)?;
                at!(0x447c0f); m.memory.write32(m.regs[4].wrapping_add(0x14u32), m.regs[0])?;
                at!(0x447c13); pc = if (m.regs[0] as i32) < (m.regs[1] as i32) { 0x4479e5 } else { 0x447c19 };
                if pc != 0x4479e5 { break; }
            }

            begin!(0x447c19, 1, b_00447c19);
            at!(0x447c19); m.regs[7] = m.memory.read32(m.regs[4].wrapping_add(0x28u32))?;
            pc = 0x447c1d;
        }

        begin!(0x447c1d, 3, b_00447c1d);
        at!(0x447c1d); m.regs[0] = m.memory.read32(m.regs[5].wrapping_add(0x924u32))?;
        at!(0x447c23); m.logic(m.regs[0], 32);
        at!(0x447c25); pc = if m.flags & 64 == 0 { 0x447c31 } else { 0x447c27 };
        if pc == 0x447c27 {

            begin!(0x447c27, 3, b_00447c27);
            at!(0x447c27); m.regs[0] = m.memory.read32(m.regs[5].wrapping_add(0x928u32))?;
            at!(0x447c2d); m.logic(m.regs[0], 32);
            at!(0x447c2f); pc = if m.flags & 64 != 0 { 0x447c63 } else { 0x447c31 };
        }
        if pc == 0x447c31 {

            begin!(0x447c31, 14, b_00447c31);
            at!(0x447c31); m.fpu.fld32(m.memory.read32(m.regs[4].wrapping_add(0x20u32))?)?;
            at!(0x447c35); m.fmul32(0x47a29cu32)?;
            at!(0x447c3b); m.push32(m.regs[1])?;
            at!(0x447c3c); m.regs[0] = m.regs[4].wrapping_add(0x58u32);
            at!(0x447c40); m.fstp32(m.regs[4])?;
            at!(0x447c43); m.fpu.fld32(m.memory.read32(m.regs[4].wrapping_add(0x1cu32))?)?;
            at!(0x447c47); m.fmul32(0x47a29cu32)?;
            at!(0x447c4d); m.push32(m.regs[1])?;
            at!(0x447c4e); m.regs[1] = m.memory.read32(m.regs[6].wrapping_add(0x38u32))?;
            at!(0x447c51); m.fstp32(m.regs[4])?;
            if !m.try_push_args([m.regs[0], m.regs[1], m.regs[5]], 0x447c56) {
                at!(0x447c54); m.push32(m.regs[0])?;
                at!(0x447c55); m.push32(m.regs[1])?;
                at!(0x447c56); m.push32(m.regs[5])?;
            }
            at!(0x447c57); invoke!(0x446fe0, 0x447c5c, child_446fe0);

            begin!(0x447c5c, 2, b_00447c5c);
            at!(0x447c5c); m.regs[7] = m.memory.read32(m.regs[4].wrapping_add(0x3cu32))?;
            at!(0x447c60); m.regs[4] = m.add(m.regs[4], 0x14u32, 32);
            pc = 0x447c63;
        }
    }

    begin!(0x447c63, 2, b_00447c63);
    at!(0x447c63); m.logic(m.regs[7], 32);
    at!(0x447c65); pc = if m.flags & 64 != 0 { 0x447ceb } else { 0x447c6b };
    if pc == 0x447c6b {

        begin!(0x447c6b, 3, b_00447c6b);
        at!(0x447c6b); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x20u32))? as u32) );
        at!(0x447c6e); m.logic((m.regs[0] & 255), 8);
        at!(0x447c70); pc = if m.flags & 65 != 0 { 0x447ccb } else { 0x447c72 };
        if pc == 0x447c72 {

            begin!(0x447c72, 36, b_00447c72);
            at!(0x447c72); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x38u32))?;
            at!(0x447c75); m.regs[1] = m.logic(0, 32);
            at!(0x447c77); m.regs[1] = (m.regs[1] & !65280) | ((m.memory.read8(m.regs[7].wrapping_add(0x24u32))? as u32) << 8);
            at!(0x447c7a); m.push32(m.regs[2])?;
            at!(0x447c7b); m.regs[1] = (m.regs[1] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x25u32))? as u32) );
            at!(0x447c7e); m.regs[2] = m.logic(0, 32);
            at!(0x447c80); m.regs[2] = (m.regs[2] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x26u32))? as u32) );
            at!(0x447c83); m.regs[1] = m.shl(m.regs[1], 0x8u32);
            at!(0x447c86); m.regs[1] = m.logic(m.regs[1] | m.regs[2], 32);
            at!(0x447c88); m.regs[2] = m.logic(0, 32);
            at!(0x447c8a); m.regs[2] = (m.regs[2] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x22u32))? as u32) );
            at!(0x447c8d); m.push32(m.regs[1])?;
            at!(0x447c8e); m.regs[1] = m.logic(0, 32);
            at!(0x447c90); m.regs[1] = (m.regs[1] & !65280) | (((m.regs[0] & 255)) << 8);
            at!(0x447c92); m.regs[0] = m.logic(0, 32);
            at!(0x447c94); m.regs[1] = (m.regs[1] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x21u32))? as u32) );
            at!(0x447c97); m.regs[0] = (m.regs[0] & !255) | ((m.memory.read8(m.regs[7].wrapping_add(0x23u32))? as u32) );
            at!(0x447c9a); m.regs[1] = m.shl(m.regs[1], 0x8u32);
            at!(0x447c9d); m.regs[1] = m.logic(m.regs[1] | m.regs[2], 32);
            at!(0x447c9f); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x44u32))?;
            at!(0x447ca3); m.regs[1] = m.shl(m.regs[1], 0x8u32);
            at!(0x447ca6); m.regs[1] = m.logic(m.regs[1] | m.regs[0], 32);
            at!(0x447ca8); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x40u32))?;
            at!(0x447cac); m.push32(m.regs[1])?;
            at!(0x447cad); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x4cu32))?;
            if !m.try_push_args([0x1u32, 0x1u32, 0x0u32, 0x0u32, m.regs[1]], 0x447cb9) {
                at!(0x447cb1); m.push32(0x1u32)?;
                at!(0x447cb3); m.push32(0x1u32)?;
                at!(0x447cb5); m.push32(0x0u32)?;
                at!(0x447cb7); m.push32(0x0u32)?;
                at!(0x447cb9); m.push32(m.regs[1])?;
            }
            at!(0x447cba); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x54u32))?;
            if !m.try_push_args([m.regs[2], m.regs[0], m.regs[1], 0x0u32], 0x447cc1) {
                at!(0x447cbe); m.push32(m.regs[2])?;
                at!(0x447cbf); m.push32(m.regs[0])?;
                at!(0x447cc0); m.push32(m.regs[1])?;
                at!(0x447cc1); m.push32(0x0u32)?;
            }
            at!(0x447cc3); invoke!(0x446b20, 0x447cc8, child_446b20);

            begin!(0x447cc8, 1, b_00447cc8);
            at!(0x447cc8); m.regs[4] = m.add(m.regs[4], 0x30u32, 32);
            pc = 0x447ccb;
        }

        begin!(0x447ccb, 11, b_00447ccb);
        at!(0x447ccb); m.regs[2] = m.memory.read32(m.regs[6].wrapping_add(0x38u32))?;
        at!(0x447cce); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x40u32))?;
        at!(0x447cd2); m.regs[1] = m.memory.read32(m.regs[4].wrapping_add(0x3cu32))?;
        at!(0x447cd6); m.push32(m.regs[2])?;
        at!(0x447cd7); m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(0x3cu32))?;
        at!(0x447cdb); m.push32(m.regs[0])?;
        at!(0x447cdc); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x3cu32))?;
        if !m.try_push_args([m.regs[1], m.regs[2], m.regs[0]], 0x447ce2) {
            at!(0x447ce0); m.push32(m.regs[1])?;
            at!(0x447ce1); m.push32(m.regs[2])?;
            at!(0x447ce2); m.push32(m.regs[0])?;
        }
        at!(0x447ce3); invoke!(0x4493a0, 0x447ce8, child_4493a0);

        begin!(0x447ce8, 1, b_00447ce8);
        at!(0x447ce8); m.regs[4] = m.add(m.regs[4], 0x14u32, 32);
        pc = 0x447ceb;
    }

    begin!(0x447ceb, 9, b_00447ceb);
    at!(0x447ceb); m.regs[0] = m.memory.read32(m.regs[4].wrapping_add(0x10u32))?;
    at!(0x447cef); m.regs[7] = m.pop32()?;
    at!(0x447cf0); m.regs[6] = m.pop32()?;
    at!(0x447cf1); m.regs[5] = m.pop32()?;
    at!(0x447cf2); m.memory.write8(0x80cbb0u32, 0x1u32 as u8)?;
    at!(0x447cf9); m.memory.write8(0x80cbb1u32, 0x1u32 as u8)?;
    at!(0x447d00); m.regs[3] = m.pop32()?;
    at!(0x447d01); m.regs[4] = m.add(m.regs[4], 0x308u32, 32);
    at!(0x447d07); return Ok(Flow::Return(0));
}
