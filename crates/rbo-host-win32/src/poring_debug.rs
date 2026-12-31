//! Offline diagnostics. Only the outer native message pump can request a spawn.
//! No resource edits, object copies or direct writes into the actor pool.
use super::*;
use rbo_runtime::Memory;
use std::time::Instant;

#[cfg(test)]
const SLOTS: u32 = 0xab1ad0;
const BANKS: u32 = 0xab1920; // 00421E40 scans 40 entries
const LOAD: u32 = 0x43d6c0;
const SPAWN: u32 = 0x421f80;
const POISON_SPORE: &[u8] = br".\Data\Chara\enemy\poison spore\poison spore";
thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static REFILL: Cell<Option<((u32, u32), u64)>> = const { Cell::new(None) };
}

// F10 can also produce SC_KEYMENU on key release in the native popup loop.
pub(super) fn key_menu(msg: u32, key: WPARAM, data: LPARAM) -> bool {
    msg == WM_SYSCOMMAND && key & !15 == SC_KEYMENU as usize && data == 0
}

#[cfg(test)]
#[test]
fn bare_key_menu_is_consumed_without_debug_access() {
    assert!(key_menu(WM_SYSCOMMAND, SC_KEYMENU as usize, 0));
    assert!(!key_menu(WM_SYSCOMMAND, SC_KEYMENU as usize, 32));
    assert!(!key_menu(WM_SYSCOMMAND, SC_CLOSE as usize, 0));
}

pub(super) fn menu_notification(msg: u32) -> bool {
    matches!(
        msg,
        WM_ENTERMENULOOP
            | WM_EXITMENULOOP
            | WM_INITMENU
            | WM_INITMENUPOPUP
            | WM_UNINITMENUPOPUP
            | WM_MENUSELECT
            | WM_MENUCHAR
            | WM_MENURBUTTONUP
            | WM_MENUDRAG
            | WM_DRAWITEM
            | WM_MEASUREITEM
            | WM_DELETEITEM
            | WM_COMPAREITEM
            | WM_MENUGETOBJECT
            | WM_NEXTMENU
            | WM_ENTERIDLE
            | WM_CANCELMODE
            | WM_CAPTURECHANGED
            | WM_SETCURSOR
    ) && OPEN.with(Cell::get)
}

pub(super) fn shortcut(s: &Session, msg: &MSG) -> bool {
    if msg.wParam != 0x79
        || !matches!(
            msg.message,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
        )
        || msg.lParam & (1 << 29) != 0
        || !s.focused.get()
    {
        return false;
    }
    let o = s.objects.borrow();
    o.windows.first().copied() == Some(msg.hwnd) && o.metrics.profiling_gameplay() && {
        let machine = s.machine.borrow();
        machine.enemy_slot_count == Machine::DEBUG_ENEMY_SLOTS
            && crate::gameplay_metrics::location(&machine.memory).is_some()
    }
}

fn free_slots(m: &Memory, base: u32, count: u32) -> impl Iterator<Item = u32> + '_ {
    (0..count).filter(move |&i| m.read32(base + 4 * i).ok() == Some(0))
}

fn available_slots(s: &Session) -> usize {
    let m = s.machine.borrow();
    let slots = free_slots(&m.memory, m.enemy_slots_base, m.enemy_slot_count).count();
    let objects = free_list_len(&m.memory, 0xd86a84, 4, slots, |_| true);
    let base = m.auxiliary_pool_base();
    let end = m.auxiliary_pool_end();
    let mut capacity = free_list_len(&m.memory, Machine::AUX_LIST_HEAD, 0, objects, |node| {
        (base..end).contains(&node) && (node - base) % Machine::AUX_NODE_BYTES == 0
    });
    for (head, _) in Machine::SPAWN_POOLS {
        capacity = free_list_len(&m.memory, head, 0, capacity, |_| true);
    }
    capacity
}

fn free_list_len(
    memory: &Memory, head: u32, link_offset: u32, limit: usize,
    valid_node: impl Fn(u32) -> bool,
) -> usize {
    let mut node = memory.read32(head).unwrap_or(0);
    let mut visited = std::collections::HashSet::new();
    while visited.len() < limit && node != 0 {
        let Some(link) = node.checked_add(link_offset) else { return 0 };
        if !valid_node(node) || !visited.insert(node) {
            return 0;
        }
        let Ok(next) = memory.read32(link) else { return 0 };
        node = next;
    }
    visited.len()
}

// Resolve the exact filename from the live SystemDataTable (004310A0/00431100).
// Ordinary Spore and any other variant must not match.
fn character(m: &Memory) -> Option<u32> {
    (0u32..200).find(|&id| {
        m.read(0xae37ec + 260 * id, POISON_SPORE.len() + 1)
            .is_ok_and(|name| {
                name[POISON_SPORE.len()] == 0
                    && name[..POISON_SPORE.len()].eq_ignore_ascii_case(POISON_SPORE)
            })
    })
}

fn choose(hwnd: HWND, free: u32) -> u32 {
    // Native menu owns its message loop. Never keep a guest lock across it.
    unsafe {
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 0;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        let add = |flags, id, text: String| {
            let label: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            AppendMenuW(menu, flags, id, label.as_ptr()) != 0
        };
        let mut ok = add(
            MF_GRAYED,
            0,
            format!("Debug  |  Spawn Poison Spores  ({free} free)"),
        );
        if free > 0 {
            ok &= add(MF_STRING, 97, format!("Spawn maximum ({free})"));
        }
        for n in 1..=free {
            ok &= add(
                if n > 1 && n % 8 == 1 {
                    MF_MENUBARBREAK
                } else {
                    MF_STRING
                },
                n as usize,
                n.to_string(),
            );
        }
        let refill_label = if REFILL.with(Cell::get).is_some() {
            "Stop unlimited spawns"
        } else {
            "Unlimited (refill free slots)"
        };
        ok &= add(MF_STRING, 98, refill_label.into());
        ok &= add(MF_SEPARATOR, 0, String::new()) && add(MF_STRING, 99, "Cancel".into());
        let mut count = 0;
        if ok {
            OPEN.with(|v| v.set(true));
            let mut changes = 1;
            while ShowCursor(1) < 0 {
                changes += 1;
            }
            count = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_CENTERALIGN | TPM_VCENTERALIGN,
                (rect.left + rect.right) / 2,
                (rect.top + rect.bottom) / 2,
                0,
                hwnd,
                ptr::null(),
            ) as u32;
            for _ in 0..changes {
                ShowCursor(0);
            }
        }
        DestroyMenu(menu);
        OPEN.with(|v| v.set(false));
        if count == 97 {
            free
        } else if count <= free || count == 98 {
            count
        } else {
            0
        }
    }
}

// Like the window callback, except the caller removes the cdecl arguments.
// Restore registers, flags and x87 even when the nested driver fails.
fn call(s: &Session, target: u32, args: &[u32]) -> Result<u32> {
    let frame = s.machine.borrow_mut().begin_callback(target, args)?;
    let result = catch_unwind(AssertUnwindSafe(|| drive(s, CALLBACK_RETURN)))
        .unwrap_or_else(|_| Err("Poison Spore debug callback panic".into()));
    let mut m = s.machine.borrow_mut();
    if m.pc == CALLBACK_RETURN {
        m.regs[4] = m.regs[4].wrapping_add(4 * args.len() as u32);
    }
    let value = m.end_callback(frame, result.is_ok() && !s.manual_closed.get());
    result?;
    value
}

fn ensure_loaded(s: &Session, id: u32) -> Result<bool> {
    let find = |m: &Memory, v| (0u32..40).find(|&i| m.read32(BANKS + 4 * i).ok() == Some(v));
    let loaded = find(&s.machine.borrow().memory, id);
    if loaded.is_none() {
        if find(&s.machine.borrow().memory, u32::MAX).is_none() {
            return Ok(false);
        }
        // Same synchronous resource request as 0042B59E.
        if call(s, LOAD, &[id, 0])? != 1 || s.manual_closed.get() {
            return Ok(false);
        }
    }
    let m = s.machine.borrow();
    Ok(find(&m.memory, id)
        .is_some_and(|slot| m.memory.read32(0x2433188 + (slot + 10) * 0x734c + 4).ok() == Some(id)))
}

fn spawn(s: &Session, count: u32) -> Result<u32> {
    let Some(id) = character(&s.machine.borrow().memory) else {
        rbo_diagnostics::line(format_args!("RBO_PORING unavailable=filename"));
        return Ok(0);
    };
    if !ensure_loaded(s, id)? {
        rbo_diagnostics::line(format_args!("RBO_PORING unavailable=resource_bank id={id}"));
        return Ok(0);
    }
    let [camera, left, right] = {
        let m = s.machine.borrow();
        [0x482c28, 0xaf0460, 0xaf0368].map(|p| m.memory.read32(p).unwrap_or(0) as i32)
    };
    let mut created = 0;
    for i in 0..count {
        if available_slots(s) == 0 {
            rbo_diagnostics::line(format_args!("RBO_PORING_STOP reason=capacity created={created}"));
            break;
        }
        let slot = {
            let m = s.machine.borrow();
            let next = free_slots(&m.memory, m.enemy_slots_base, m.enemy_slot_count).next();
            next
        };
        let Some(slot) = slot else { break };
        let offset = 80 + ((i % 5) * 28) as i32;
        let from_right = right > left && camera.saturating_add(offset) >= right;
        let mut x = if from_right {
            camera.saturating_sub(offset)
        } else {
            camera.saturating_add(offset)
        };
        if left < right {
            x = x.clamp(left, right);
        }
        let z = (i / 5) * 14;
        // Stage event 00422816: slot, resource, variant, two event fields,
        // XYZ, facing, allocator, flags, stage ownership.
        let obj = call(
            s,
            SPAWN,
            &[
                slot,
                id,
                0,
                0,
                0,
                x as u32,
                0,
                z,
                u32::from(!from_right),
                0,
                0,
                1,
            ],
        )?;
        if obj == 0 || s.manual_closed.get() || {
            let m = s.machine.borrow();
            m.memory.read32(m.enemy_slots_base + 4 * slot)?
        } != 1
        {
            break;
        }
        created += 1;
        rbo_diagnostics::line(format_args!(
            "RBO_PORING_SPAWN species=poison_spore slot={slot} object={obj:08x} created={created}"
        ));
    }
    Ok(created)
}

pub(super) fn open(s: &Session, hwnd: HWND) -> Result<()> {
    let Some((stage, area)) = crate::gameplay_metrics::location(&s.machine.borrow().memory) else {
        return Ok(());
    };
    let free = available_slots(s) as u32;
    s.host.borrow_mut().set_source_paused(true)?;
    s.objects
        .borrow_mut()
        .metrics
        .set_paused(true, Instant::now());
    let count = choose(hwnd, free);
    s.host.borrow_mut().set_source_paused(false)?;
    s.objects
        .borrow_mut()
        .metrics
        .set_paused(false, Instant::now());
    rbo_diagnostics::line(format_args!(
        "RBO_PORING_MENU stage={stage} area={area} selected={count} free={free}"
    ));
    if count == 0
        || s.manual_closed.get()
        || !s.focused.get()
        || s.failure.borrow().is_some()
        || !s.objects.borrow().metrics.profiling_gameplay()
        || crate::gameplay_metrics::location(&s.machine.borrow().memory) != Some((stage, area))
    {
        return Ok(());
    }
    rbo_diagnostics::line(format_args!(
        "RBO_PORING_BEGIN stage={stage} area={area} requested={count}"
    ));
    if count == 98 {
        REFILL.with(|refill| {
            if refill.get().is_some() {
                refill.set(None);
            } else {
                refill.set(Some(((stage, area), s.machine.borrow().logic_updates)));
            }
        });
        return Ok(());
    }
    let created = spawn(s, count)?;
    let remaining = available_slots(s);
    rbo_diagnostics::line(format_args!("RBO_PORING stage={stage} area={area} requested={count} created={created} free={remaining} updates={} species=poison_spore",s.machine.borrow().logic_updates));
    Ok(())
}

// Poll only after an outer message-pump service has completed.
pub(super) fn refill(s: &Session) -> Result<()> {
    let Some((location, next)) = REFILL.with(Cell::get) else {
        return Ok(());
    };
    if !s.objects.borrow().metrics.profiling_gameplay()
        || crate::gameplay_metrics::location(&s.machine.borrow().memory) != Some(location)
    {
        REFILL.with(|state| state.set(None));
        return Ok(());
    }
    let updates = s.machine.borrow().logic_updates;
    if updates < next {
        return Ok(());
    }
    REFILL.with(|state| state.set(Some((location, updates.saturating_add(120)))));
    let free = available_slots(s) as u32;
    // A full stage is temporary. Retry after the next 120 logic updates.
    if free > 0 {
        let created = spawn(s, free)?;
        let (stage, area) = location;
        rbo_diagnostics::line(format_args!("RBO_PORING stage={stage} area={area} requested={free} created={created} mode=refill updates={updates} species=poison_spore"));
        if created == 0 {
            REFILL.with(|state| state.set(None));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbo_runtime::Permission;
    #[test]
    fn only_exact_poison_spore_and_vacant_slots() {
        let mut m = Memory::default();
        m.map(SLOTS, 132, Permission::ReadWrite, "slot test", &[])
            .unwrap();
        m.write32(SLOTS, 1).unwrap();
        m.write32(SLOTS + 8, u32::MAX).unwrap();
        assert_eq!(free_slots(&m, SLOTS, 32).next(), Some(1));
        assert_eq!(free_slots(&m, SLOTS, 32).count(), 30);
        let expanded = 0x71100000;
        m.map(
            expanded,
            0x1000,
            Permission::ReadWrite,
            "expanded slots",
            &[],
        )
        .unwrap();
        for slot in 0..63 {
            m.write32(expanded + 4 * slot, 1).unwrap();
        }
        assert_eq!(free_slots(&m, expanded, 64).collect::<Vec<_>>(), [63]);
        m.map(0xae37ec, 520, Permission::ReadWrite, "resource test", &[])
            .unwrap();
        m.write(0xae37ec, br".\Data\Chara\enemy\spore\spore")
            .unwrap();
        assert_eq!(character(&m), None);
        m.write(0xae37ec + 260, &POISON_SPORE.to_ascii_uppercase())
            .unwrap();
        assert_eq!(character(&m), Some(1));
        m.write(0xae37ec + 260 + POISON_SPORE.len() as u32, b"2")
            .unwrap();
        assert_eq!(character(&m), None);
    }

    #[test]
    fn cdecl_restores_interrupted_cpu() {
        fn handler(m: &mut Machine) -> Result<Flow> {
            assert_eq!(m.pc, SPAWN);
            assert_eq!(m.memory.read32(m.regs[4] + 4)?, 12);
            assert_eq!(m.memory.read32(m.regs[4] + 48)?, 23);
            m.regs[0] = 123;
            m.flags = 0;
            Ok(Flow::Return(0))
        }
        let mut s = ddraw_session::tests::session();
        s.dispatch = handler;
        let before = {
            let m = s.machine.borrow();
            (m.pc, m.regs, m.flags)
        };
        assert_eq!(
            call(&s, SPAWN, &[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]).unwrap(),
            123
        );
        let m = s.machine.borrow();
        assert_eq!((m.pc, m.regs, m.flags), before);
    }
}
