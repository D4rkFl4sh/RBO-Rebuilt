"""Read-only, bounded static call/branch map. Does not execute the source program."""
import argparse
from collections import deque
import hashlib
import json
import struct
from pathlib import Path

import capstone
from capstone.x86 import X86_OP_IMM, X86_OP_MEM
import pefile

from evaluate_real_function import SOURCE_HASH


# These names describe observations, not recovered original symbols.
KNOWN = {
    0x471502: ('startup_crt', 'pe_entry_crt_candidate', 'SEH prologue and CRT initialization calls'),
    0x46DBD0: ('application_startup', 'application_entry_candidate', 'Called by PE entry after GetModuleHandleA and startup parameters'),
    0x45FF80: ('state_updates', 'bounded_state_update', '361-input isolated differential experiment; gameplay role unknown'),
    0x439B60: ('game_initialization', 'initialization_and_main_loop_candidate', 'CoInitialize, initialization calls, message-pump loop and cleanup observed'),
    0x46DD70: ('window_messages', 'window_procedure_candidate', 'Stored in WNDCLASS callback field before RegisterClassA'),
    0x46DAC0: ('window_messages', 'pump_messages_with_focus_handling', 'PeekMessageA/TranslateMessage/DispatchMessageA and focus/Sleep branches'),
    0x46C730: ('window_messages', 'pump_pending_messages', 'PeekMessageA/TranslateMessage/DispatchMessageA observed'),
    0x46DB90: ('callback_registry', 'store_indexed_pointer', 'Bounds-checks index < 2000 then writes pointer table; table purpose provisional'),
    0x46DD60: ('callback_registry', 'store_application_callback_candidate', 'Stores argument at 0x026AB018; caller supplies code pointer 0x00438D70'),
    0x438D70: ('callback_registry', 'application_callback_candidate', 'Code pointer passed to 0x0046DD60; invocation semantics pending'),
    0x439220: ('state_dispatch', 'initialize_current_state', 'State 8 boot, 9 movie, 2 title; selected by reviewed 12-entry table'),
    0x439410: ('state_dispatch', 'release_current_state', 'Cleanup dispatch by current state'),
    0x4394E0: ('state_dispatch', 'update_draw_current_state', 'Update/draw gates and state transitions; reviewed nested switches'),
    0x402490: ('boot_sequence', 'load_boot_images', 'Loads two caution images, boot logo and conditional rare image'),
    0x4025F0: ('boot_sequence', 'update_boot_sequence', 'Uses bounded_state_update 0x45FF80; boot substate dispatch'),
    0x438560: ('movie', 'initialize_opening_movie', 'Optional opening.mpg path, playback helpers, 640x480 rectangle observed'),
    0x46B900: ('title', 'load_title_state', 'Loads Title.Img via 0x46B330; allocation failure returns zero'),
    0x46C200: ('title', 'update_title_input', 'Title input state dispatch; return codes consumed by application state machine'),
    0x46C330: ('title', 'draw_title_state', 'Called from state 2 draw gate after title initialization'),
    0x4245F0: ('legacy_notice', 'run_notice_dialog', 'DialogBoxParamA resource 109, callback 0x4243E0; return mapped to success/failure'),
    0x4243E0: ('legacy_notice', 'notice_dialog_callback', 'WM_INITDIALOG reads notice; command/timer paths and EndDialog observed'),
    0x424310: ('legacy_notice', 'load_notice_text', 'Loads DATA/_notice.txt and sends text to control 1002'),
    0x423AA0: ('files_configuration', 'open_loose_then_packed', 'Loose file first; then registered PAC slots from highest to lowest'),
    0x423FD0: ('graphics', 'read_image_resource', 'Resource reader and format checks; called by image loader'),
}

# Manually reviewed switch bounds and byte-index tables for the identified base.
SWITCHES = {
    0x46DDF3: dict(table=0x46E13C, remap=0x46E154, count=28, slots=6, first_case=1),
    0x438D93: dict(table=0x438EF4, remap=0x438F0C, count=15, slots=6, first_case=2),
    0x46E027: dict(table=0x46E170, remap=0x46E184, count=50, slots=5, first_case=0x202),
    0x46E0CB: dict(table=0x46E1B8, remap=0x46E1CC, count=242, slots=5, first_case=0x311),
    0x439256: dict(table=0x4393DC, count=12, slots=12, first_case=0),
    0x43942D: dict(table=0x4394A4, count=12, slots=12, first_case=0),
    0x4394EE: dict(table=0x439A90, count=12, slots=12, first_case=0),
    0x439538: dict(table=0x439AC0, count=10, slots=10, first_case=0),
    0x4395FD: dict(table=0x439AE8, count=7, slots=7, first_case=0),
    0x401F3A: dict(table=0x402048, count=8, slots=8, first_case=-1),
    0x402170: dict(table=0x40225C, count=6, slots=6, first_case=7),
    0x4020B6: dict(table=0x402140, count=7, slots=7, first_case=0),
    0x46C214: dict(table=0x46C31C, count=5, slots=5, first_case=0),
    0x4397FC: dict(table=0x439B04, count=6, slots=6, first_case=0),
}


def switch_targets(pe, descriptor):
    """Read a reviewed bounded switch; reject malformed indices or non-code targets."""
    base = pe.OPTIONAL_HEADER.ImageBase
    indices = (pe.get_data(descriptor['remap']-base, descriptor['count'])
               if 'remap' in descriptor else bytes(range(descriptor['count'])))
    raw = pe.get_data(descriptor['table']-base, descriptor['slots']*4)
    if len(indices) != descriptor['count'] or len(raw) != descriptor['slots']*4:
        raise ValueError('Truncated switch table')
    targets = struct.unpack('<'+'I'*descriptor['slots'], raw)
    if any(index >= len(targets) for index in indices):
        raise ValueError('Switch index exceeds pointer table')
    if any(not executable(pe, targets[index]) for index in indices):
        raise ValueError('Switch target outside executable sections')
    return [{'case': descriptor['first_case']+i, 'target': hex(targets[index])}
            for i, index in enumerate(indices)]


def verify_switch_dispatch(pe, site, descriptor):
    """Cross-check table decoding against a byte load and indexed JMP in isolation."""
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, x86_const as x86
    entries = switch_targets(pe, descriptor)
    snippet = site-6 if 'remap' in descriptor else site
    page = min(snippet, *(int(entry['target'],16) for entry in entries)) & ~0xFFF
    for index, entry in enumerate(entries):
        machine = Uc(UC_ARCH_X86, UC_MODE_32)
        machine.mem_map(page, 0x2000)
        machine.mem_write(page, pe.get_data(page-pe.OPTIONAL_HEADER.ImageBase, 0x2000))
        machine.reg_write(x86.UC_X86_REG_EAX, index)
        machine.reg_write(x86.UC_X86_REG_ECX, 0)
        machine.reg_write(x86.UC_X86_REG_EDX, 0)
        target = int(entry['target'], 16)
        machine.emu_start(snippet, target, count=2 if 'remap' in descriptor else 1)
        if machine.reg_read(x86.UC_X86_REG_EIP) != target:
            raise ValueError('Switch dispatch disagrees with isolated x86 reference')
    return dict(site=hex(site), cases=len(entries), passed=len(entries),
                scope='normalized in-range index; table dispatch only; handler not executed')


def executable(pe, address):
    section = pe.get_section_by_rva(address - pe.OPTIONAL_HEADER.ImageBase)
    return bool(section and section.Characteristics & 0x20000000)


def import_map(pe):
    """Map IAT slots only; register calls and COM vtables remain unresolved."""
    result = {}
    for library in pe.DIRECTORY_ENTRY_IMPORT:
        dll = library.dll.decode('ascii', errors='replace')
        for item in library.imports:
            name = item.name.decode('ascii', errors='replace') if item.name else f'ordinal_{item.ordinal}'
            result[item.address] = dll + '!' + name
    return result


def walk_function(pe, start, imports, decoder, limit=2500, switches=None):
    """Follow reachable local branches; collect calls without executing either side."""
    blocks, visited, instructions = deque([start]), set(), {}
    calls, unresolved, references, stops, resolved_switches = [], [], [], [], []
    while blocks and len(visited) < limit:
        pc = blocks.popleft()
        while pc not in visited and len(visited) < limit:
            if not executable(pe, pc):
                stops.append({'address': hex(pc), 'reason': 'outside_executable_section'})
                break
            raw = pe.get_data(pc - pe.OPTIONAL_HEADER.ImageBase, 15)
            instruction = next(decoder.disasm(raw, pc, count=1), None)
            if instruction is None:
                stops.append({'address': hex(pc), 'reason': 'decode_failure'})
                break
            visited.add(pc)
            instructions[pc] = instruction
            operands = instruction.operands
            # Immediate executable addresses are candidates, never automatically callbacks.
            for operand in operands:
                if operand.type == X86_OP_IMM and executable(pe, operand.imm):
                    if instruction.mnemonic not in ('call', 'jmp') and not instruction.group(capstone.CS_GRP_JUMP):
                        references.append({'site': hex(pc), 'candidate': hex(operand.imm), 'kind': 'code_pointer_candidate'})
            is_call = instruction.group(capstone.CS_GRP_CALL)
            is_jump = instruction.group(capstone.CS_GRP_JUMP)
            if is_call or is_jump:
                operand = operands[0] if operands else None
                direct = operand is not None and operand.type == X86_OP_IMM
                slot = None
                if operand is not None and operand.type == X86_OP_MEM and not operand.mem.base and not operand.mem.index:
                    slot = operand.mem.disp & 0xFFFFFFFF
                if slot in imports:
                    calls.append({'site': hex(pc), 'kind': 'import_tail' if is_jump else 'import', 'target': imports[slot], 'iat': hex(slot)})
                    if is_jump:
                        break
                elif direct:
                    target = operand.imm & 0xFFFFFFFF
                    if is_call:
                        calls.append({'site': hex(pc), 'kind': 'direct', 'target': hex(target)})
                    else:
                        blocks.append(target)
                else:
                    if is_jump and switches and pc in switches:
                        descriptor = switches[pc]
                        # Require the reviewed indexed JMP operand, not just an address match.
                        if operand.type != X86_OP_MEM or operand.mem.disp != descriptor['table'] or operand.mem.scale != 4:
                            raise ValueError('Reviewed switch instruction no longer matches')
                        entries = switch_targets(pe, descriptor)
                        resolved_switches.append(dict(site=hex(pc), **descriptor, entries=entries,
                                                      evidence='manual bounds/remap review; exact base hash'))
                        blocks.extend(int(entry['target'], 16) for entry in entries)
                        break
                    unresolved.append({'site': hex(pc), 'kind': 'indirect_jump' if is_jump else 'indirect_call', 'operand': instruction.op_str})
                    if is_jump:
                        break
                if is_jump and instruction.mnemonic == 'jmp':
                    break
            if instruction.group(capstone.CS_GRP_RET) or instruction.mnemonic in ('int3', 'ud2', 'hlt'):
                break
            pc += instruction.size
    return dict(address=hex(start), instruction_count=len(visited),
                calls=calls, unresolved=unresolved, code_pointer_candidates=references,
                resolved_switches=resolved_switches,
                truncated=bool(blocks) or len(visited) >= limit, stops=stops), instructions


def classify(address, record):
    if address in KNOWN:
        group, name, comment = KNOWN[address]
        return dict(group=group, name=name, confidence='observed_structure', comment=comment)
    apis = ' '.join(c['target'].lower() for c in record['calls'] if c['kind'].startswith('import'))
    rules = [
        ('window_messages', ('createwindow', 'registerclass', 'dispatchmessage', 'peekmessage', 'getmessage')),
        ('graphics', ('directdraw', 'direct3d', 'bitblt', 'getdc')),
        ('audio', ('directsound', 'waveout', 'mci')),
        ('input', ('directinput', 'getkeystate', 'getasynckeystate', 'joyget')),
        ('files_configuration', ('createfile', 'readfile', 'fopen', 'getprivateprofile')),
        ('time_threads', ('timegettime', 'queryperformance', 'createthread', 'sleep')),
    ]
    groups = [group for group, terms in rules if any(term in apis for term in terms)]
    return dict(group=groups[0] if groups else 'unclassified', secondary_groups=groups[1:],
                name=f'function_{address:08x}', confidence='api_references_only' if groups else 'unknown',
                comment='Grouping reflects direct API references only; function purpose not established.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--depth', type=int, default=2)
    parser.add_argument('--max-functions', type=int, default=500)
    args = parser.parse_args()
    source, output = args.source.resolve(strict=True), args.output.resolve()
    project = Path(__file__).resolve().parents[1]
    if project/'out' not in output.parents or source.parent in output.parents:
        parser.error('Use a new directory under project/out, outside source installation')
    raw = source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_HASH:
        parser.error('Wrong base executable hash')
    pe = pefile.PE(data=raw)
    entry = pe.OPTIONAL_HEADER.ImageBase + pe.OPTIONAL_HEADER.AddressOfEntryPoint
    imports = import_map(pe)
    switch_checks = [verify_switch_dispatch(pe, site, descriptor) for site, descriptor in SWITCHES.items()]
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    decoder.detail = True
    seeds = [entry, 0x46DBD0, 0x439B60, 0x46DD70, 0x438D70,
             0x4243E0, 0x439220, 0x4394E0, 0x423AA0, 0x46B900]
    queue = deque((seed, 0) for seed in seeds)
    records, listings = {}, {}
    while queue and len(records) < args.max_functions:
        address, depth = queue.popleft()
        if address in records or not executable(pe, address):
            continue
        record, listing = walk_function(pe, address, imports, decoder, switches=SWITCHES)
        record.update(depth=depth, **classify(address, record))
        records[address] = record
        listings[address] = listing
        if depth < args.depth:
            queue.extend((int(call['target'], 16), depth+1) for call in record['calls'] if call['kind'] == 'direct')
    output.mkdir(parents=True, exist_ok=False)
    # Original disassembly stays local and ignored; public summary contains metadata only.
    for address, record in records.items():
        folder = output/'groups'/record['group']
        folder.mkdir(parents=True, exist_ok=True)
        header = f"; {record['name']} | {record['confidence']}\n; {record['comment']}\n"
        lines = [f'{pc:08x}  {ins.mnemonic:8} {ins.op_str}' for pc, ins in sorted(listings[address].items())]
        (folder/f'{address:08x}.asm.txt').write_text(header+'\n'.join(lines)+'\n', encoding='utf-8')
    report = dict(schema_version=1, source_sha256=SOURCE_HASH, entry=hex(entry),
                  traversal='bounded static reachability; no runtime order or authoritative function boundaries',
                  max_depth=args.depth, max_functions=args.max_functions,
                  seeds=[hex(a) for a in seeds],
                  switch_dispatch_checks=switch_checks,
                  function_count=len(records), function_budget_reached=bool(queue),
                  functions=list(records.values()), original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH,
                  limitations=['indirect calls/jumps unresolved', 'pointer candidates not confirmed callbacks',
                               'SEH handlers and constructor tables not traversed automatically',
                               'COM vtables and dynamically loaded imports not resolved',
                               'does not establish a complete path to title'])
    (output/'startup-map.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Mapped {len(records)} traversal roots; entry {entry:#x}; source unchanged: {report['original_unchanged']}")


if __name__ == '__main__':
    main()
