"""Bounded, local-only differential experiment; never launches the source EXE."""
import argparse
import hashlib
import importlib.util
import json
import random
import struct
from pathlib import Path

import pefile
import capstone
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, x86_const as x86
from evaluate_translators import REGISTERS, DATA, OUTPUT, STACK, RETURN, initial, run

SOURCE_HASH = '961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3'
ADDRESS = 0x45FF80
LENGTH = 0x55
MASK32 = 0xFFFFFFFF


def signed(value):
    return value if value < 0x80000000 else value - 0x100000000


def model(words):
    """Independent mathematical description of observed object updates."""
    out = list(words)
    if out[0] == 0:
        return 1, out
    if out[0] == 1:
        out[1] = (out[1] + out[4]) & MASK32
        if signed(out[1]) >= signed(out[3]):
            out[0], out[1] = 0, out[3]
    elif out[0] == 2:
        out[1] = (out[1] - out[5]) & MASK32
        if signed(out[1]) <= signed(out[2]):
            out[0], out[1] = 0, out[2]
    return 0, out


def cases():
    values = [0, 1, 15, 16, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF]
    result = [(state, value, 0, 100, step, step)
              for state in [0, 1, 2, 3, MASK32]
              for value in values for step in [0, 1, MASK32]]
    rng = random.Random(20261116)
    result += [tuple([rng.choice([0, 1, 2, 3, MASK32])] +
                     [rng.getrandbits(32) for _ in range(5)]) for _ in range(256)]
    return result


def reference(code, words, coverage):
    machine = Uc(UC_ARCH_X86, UC_MODE_32)
    machine.mem_map(ADDRESS & ~0xFFF, 0x1000)
    machine.mem_write(ADDRESS, code)
    machine.mem_map(DATA, 0x40000)
    for reg, value in initial().items():
        machine.reg_write(getattr(x86, 'UC_X86_REG_' + reg.upper()), value)
    machine.reg_write(x86.UC_X86_REG_EFLAGS, 0x202)
    machine.mem_write(STACK, struct.pack('<II', RETURN, OUTPUT))
    machine.mem_write(OUTPUT, struct.pack('<6I', *words))
    before = bytes(machine.mem_read(DATA, 0x40000))
    def trace(uc, address, size, unused):
        if not ADDRESS <= address < ADDRESS + LENGTH:
            raise RuntimeError('Execution left the isolated function')
        coverage.add(address)
    machine.hook_add(UC_HOOK_CODE, trace)
    machine.emu_start(ADDRESS, RETURN, count=1000)
    if machine.reg_read(x86.UC_X86_REG_EIP) != RETURN:
        raise RuntimeError('Reference did not return')
    after = bytes(machine.mem_read(DATA, 0x40000))
    result = [machine.reg_read(getattr(x86, 'UC_X86_REG_' + r.upper())) for r in REGISTERS]
    # Nonzero modes end in XOR: AF is architecturally undefined there.
    mask = 0x8D5 if words[0] == 0 else 0x8C5
    result += [machine.reg_read(x86.UC_X86_REG_EFLAGS) & mask]
    obj = list(struct.unpack('<6I', machine.mem_read(OUTPUT, 24)))
    result += obj
    start = OUTPUT - DATA
    unexpected = sum(a != b for i, (a, b) in enumerate(zip(before, after))
                     if not start <= i < start + 24)
    result.append(unexpected)
    eax, expected = model(words)
    if result[0] != eax or obj != expected or unexpected:
        raise RuntimeError('Independent model disagrees with isolated original function')
    return result, mask


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    source = args.source.resolve(strict=True)
    if project / 'out' not in output.parents or source.parent == output or source.parent in output.parents:
        parser.error('Use a new output directory under project/out, outside the source installation')
    raw = source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_HASH:
        parser.error('Source does not match the identified base executable')
    pe = pefile.PE(data=raw)
    rva = ADDRESS - pe.OPTIONAL_HEADER.ImageBase
    section = pe.get_section_by_rva(rva)
    if not section or not section.Characteristics & 0x20000000:
        parser.error('Expected executable section missing')
    code = pe.get_data(rva, LENGTH)
    if len(code) != LENGTH:
        parser.error('Truncated function')
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    instructions = list(decoder.disasm(code, ADDRESS))
    boundaries = {i.address for i in instructions}
    if sum(i.size for i in instructions) != LENGTH:
        parser.error('Function does not decode completely')
    for instruction in instructions:
        if instruction.mnemonic.startswith('j'):
            if not instruction.op_str.startswith('0x') or int(instruction.op_str, 16) not in boundaries:
                parser.error('Branch leaves the bounded function')
        elif instruction.mnemonic in ('call', 'int', 'syscall', 'sysenter'):
            parser.error('External effect in isolated function')
    output.mkdir(parents=True, exist_ok=False)
    tools = Path(r'C:\Decompiler\Projects\tools\rbo-native')
    root = tools / 'pcrecomp'
    import subprocess
    commit = subprocess.check_output(['git', '-C', str(root), 'rev-parse', 'HEAD'], text=True).strip()
    if commit != '837e037f4cde5f077e47033875df48d224185a01':
        raise RuntimeError('Unexpected pcrecomp revision')
    spec = importlib.util.spec_from_file_location('pcrecomp_real_probe', root / 'tools/lift/lift32_cpu.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    generated = module.Lifter(None, 0x500000).lift_function(code, ADDRESS)
    # Keep the translated body intact; grouping and comments add no instructions.
    group = output / 'groups/state_updates'
    group.mkdir(parents=True)
    (group / 'bounded_state_update.inc').write_text(
        '/* Group: state_updates. Observed bounded update of six 32-bit words.\n'
        ' * Original symbol and gameplay role unknown. Source VA: 0x0045FF80.\n'
        ' * Argument: valid object pointer at guest [ESP+4]; caller cleans argument.\n'
        ' * Modes 1/2 update with wrapping arithmetic and signed endpoint checks.\n'
        ' * Mode 0 returns 1; other modes return 0. See differential report.\n'
        ' * Generated body is intentionally preserved for address traceability. */\n'
        + generated + '\n', encoding='utf-8')
    (output / 'function.bin').write_bytes(code)
    inputs = cases()
    coverage = set()
    expected = [reference(code, words, coverage) for words in inputs]
    c = ['#include <windows.h>', '#include <stdio.h>', '#include <stdlib.h>', '#include "cpu.h"',
         '/* Group: test support. Unknown translated destinations fail visibly. */',
         'static void dispatch(CPU*c,uint32_t t){abort();}',
         'static void dispatch_jmp(CPU*c,uint32_t t){abort();}',
         '#include "groups/state_updates/bounded_state_update.inc"',
         '/* Group: differential harness. Synthetic inputs, no game process. */',
         f'int main(void){{ unsigned char* memory=VirtualAlloc((void*){DATA},0x40000,MEM_RESERVE|MEM_COMMIT,PAGE_READWRITE); if(memory!=(void*){DATA})return 2; unsigned char before[0x40000];']
    for i, words in enumerate(inputs):
        c += ['{CPU state={0}; CPU*c=&state; memset(memory,0,0x40000);']
        c += [f'c->{reg}={value}u;' for reg, value in initial().items()]
        c += ['eflags_unpack(c,0x202);', f'wr32({STACK}u,{RETURN}u); wr32({STACK+4}u,{OUTPUT}u);']
        c += [f'wr32({OUTPUT+j*4}u,{value}u);' for j, value in enumerate(words)]
        c += ['memcpy(before,memory,0x40000);', f'L_{ADDRESS:08X}(c);',
              f'unsigned changed=0; for(unsigned j=0;j<0x40000;j++)if(!(j>={OUTPUT-DATA}&&j<{OUTPUT-DATA+24})&&before[j]!=memory[j])changed++;']
        values = [f'c->{reg}' for reg in REGISTERS] + [f'eflags_pack(c)&{expected[i][1]}u']
        values += [f'rd32({OUTPUT+j*4}u)' for j in range(6)] + ['changed']
        c += ['printf("' + str(i) + ' ' + ' '.join(['%u']*len(values)) + '\\n",' + ','.join(values) + '); }']
    c += ['VirtualFree(memory,0,MEM_RELEASE);return 0;}']
    c_path = output / 'generated.c'
    c_path.write_text('\n'.join(c), encoding='utf-8')
    import os
    env = os.environ.copy()
    exe = output / 'real-function.exe'
    run([tools.parent/'w64devkit/w64devkit/bin/gcc.exe', '-O1', c_path, '-I', root/'runtime/recomp32_cpu', '-lm', '-o', exe], output/'build.log', env)
    stdout, _ = run([exe], output/'run.log', env)
    observed = [list(map(int, line.split())) for line in stdout.splitlines() if line.strip()]
    if len(observed) != len(inputs):
        raise RuntimeError('Missing or extra case results')
    failures = [{'case': i, 'input': words, 'expected': expected[i][0], 'observed': observed[i]}
                for i, words in enumerate(inputs) if observed[i] != [i]+expected[i][0]]
    report = dict(schema_version=1, source_sha256=SOURCE_HASH, address=hex(ADDRESS), length=LENGTH,
                  function_sha256=hashlib.sha256(code).hexdigest(), translator='pcrecomp', commit=commit,
                  oracle='Unicorn 2.1.4 isolated function; independent state-update model',
                  cases=len(inputs), passed=len(inputs)-len(failures), failures=failures,
                  instruction_addresses=len(boundaries), covered_instruction_addresses=len(coverage),
                  compared='8 registers, defined arithmetic flags, 6 object words, all other bytes in 256 KiB data/stack arena',
                  original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH,
                  gameplay_supported=False)
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(report,indent=2))
    if failures or not report['original_unchanged']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
