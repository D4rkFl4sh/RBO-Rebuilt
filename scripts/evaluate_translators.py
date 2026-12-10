"""Compare pinned external translators on original synthetic x86 fixtures only.

Run with tools/rbo-native/python/Scripts/python.exe. No game installation argument
is accepted. Generated sources and executables stay in a new local output folder.
"""
from pathlib import Path
import argparse
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
import time

BASE = 0x400000
ENTRY = BASE + 0x1000
HELPER = BASE + 0x1F00
DATA = 0x100000
OUTPUT = 0x101000
STACK = 0x120000
RETURN = 0xFFFFFFFE
REGISTERS = ["eax", "ebx", "ecx", "edx", "esi", "edi", "esp", "ebp"]
FLAGS = 0x8D5  # CF/PF/AF/ZF/SF/OF; every case here ends with defined bits.


def fixtures():
    return [
        ("constant", bytes.fromhex("b8 2a000000 c3"), []),
        ("wrap32", bytes.fromhex("b8 ffffffff 05 01000000 c3"), []),
        ("carry_adc", bytes.fromhex("b8 ffffffff 05 01000000 15 00000000 c3"), []),
        ("signed_branch", bytes.fromhex("b8 00000080 83f801 7d06 b8 01000000 c3 b8 02000000 c3"), []),
        ("stack_and_memory", bytes.fromhex("8b442404 03442408 8907 c20800"), [12, 30]),
        ("loop", bytes.fromhex("31c0 b905000000 01c8 49 75fb c3"), []),
        ("direct_call", b"\xe8" + struct.pack("<i", HELPER - (ENTRY + 6 * 0x100 + 5)) + bytes.fromhex("83c002 c3"), []),
        ("indirect_call", b"\xb8" + struct.pack("<I", HELPER) + bytes.fromhex("ffd0 83c002 c3"), []),
        ("byte_width", bytes.fromhex("b8 ff563412 0401 0fb6d0 c3"), []),
        ("rotate_memory", bytes.fromhex("b8 44332211 c1c008 8907 c3"), []),
    ]


def initial():
    return dict(eax=0x12345678, ebx=0, ecx=0, edx=0, esi=0, edi=OUTPUT, esp=STACK, ebp=0)


def make_pe(cases):
    """Original minimal PE32, with no imports/assets and synthetic code only."""
    image = bytearray(0x2200)
    image[:2] = b"MZ"
    struct.pack_into("<I", image, 0x3C, 0x80)
    image[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", image, 0x84, 0x14C, 1, 0, 0, 0, 224, 0x102)
    opt = 0x98
    struct.pack_into("<H", image, opt, 0x10B)
    for offset, value in [(4, 0x2000), (16, 0x1000), (20, 0x1000), (28, BASE),
                          (32, 0x1000), (36, 0x200), (56, 0x4000), (60, 0x200),
                          (72, 0x100000), (76, 0x1000), (80, 0x100000), (84, 0x1000), (92, 16)]:
        struct.pack_into("<I", image, opt + offset, value)
    struct.pack_into("<H", image, opt + 68, 3)
    section = opt + 224
    image[section:section + 5] = b".text"
    for offset, value in [(8, 0x2000), (12, 0x1000), (16, 0x2000), (20, 0x200), (36, 0x60000020)]:
        struct.pack_into("<I", image, section + offset, value)
    for i, (_, code, _) in enumerate(cases):
        start = 0x200 + i * 0x100
        image[start:start + len(code)] = code
    image[0x1100:0x1106] = bytes.fromhex("b828000000c3")
    return bytes(image)


def oracle(cases):
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_32
    from unicorn import x86_const as x86
    result = {}
    for i, (name, code, args) in enumerate(cases):
        machine = Uc(UC_ARCH_X86, UC_MODE_32)
        machine.mem_map(BASE, 0x4000)
        machine.mem_map(DATA, 0x40000)
        address = ENTRY + i * 0x100
        machine.mem_write(address, code)
        machine.mem_write(HELPER, bytes.fromhex("b828000000c3"))
        for reg, value in initial().items():
            machine.reg_write(getattr(x86, "UC_X86_REG_" + reg.upper()), value)
        machine.reg_write(x86.UC_X86_REG_EFLAGS, 0x202)
        machine.mem_write(STACK, struct.pack("<" + "I" * (1 + len(args)), RETURN, *args))
        machine.emu_start(address, RETURN, count=10000)
        if machine.reg_read(x86.UC_X86_REG_EIP) != RETURN:
            raise RuntimeError("Oracle did not reach synthetic return sentinel")
        state = {reg: machine.reg_read(getattr(x86, "UC_X86_REG_" + reg.upper())) for reg in REGISTERS}
        # ROL count > 1 leaves OF undefined. MOV/RET preserve initial arithmetic flags.
        mask = FLAGS & ~0x800 if name == "rotate_memory" else FLAGS
        state["flags"] = machine.reg_read(x86.UC_X86_REG_EFLAGS) & mask
        state["memory"] = struct.unpack("<I", machine.mem_read(OUTPUT, 4))[0]
        result[name] = {"state": state, "flag_mask": mask}
    return result


def run(command, log, env, cwd=None, timeout=240):
    started = time.monotonic()
    result = subprocess.run([str(x) for x in command], cwd=cwd, env=env,
                            capture_output=True, text=True, timeout=timeout)
    log.write_text(result.stdout + "\n" + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"Command failed ({result.returncode}); see {log}")
    return result.stdout, round(time.monotonic() - started, 3)


def rust_harness(cases, expected):
    lines = ["mod generated;", "use runtime::*;", "fn main() {"]
    for i, (name, _, args) in enumerate(cases):
        lines.append("{ let mut ctx = Context { cpu: CPU::default(), thread_handle: 0, thread_id: 0, memory: Memory::leak_new(0x500000), blocks: generated::EXEDATA.blocks, cache: Default::default(), recent: [Context::return_from_x86;4] };")
        lines.append("(generated::EXEDATA.init)(&mut ctx.cpu.regs, &mut ctx.memory, &mut Mappings::default());")
        for reg, value in initial().items():
            lines.append(f"ctx.cpu.regs.{reg} = {value}u32;")
        lines.append("ctx.cpu.flags = Flags::from_bits_retain(0x202);")
        for index, value in enumerate([RETURN] + args):
            lines.append(f"ctx.memory.write::<u32>({STACK + index * 4}, {value}u32);")
        lines.append(f"let mut next = ctx.indirect32({ENTRY + i * 0x100});")
        lines.append(f"let end_sp = {STACK + 4 + len(args) * 4}; let mut count=0; while ctx.cpu.regs.esp != end_sp {{ next = next.0(&mut ctx); count+=1; assert!(count<10000); }}")
        values = [f"ctx.cpu.regs.{reg}" for reg in REGISTERS]
        values += [f"ctx.cpu.flags.bits() & {expected[name]['flag_mask']}", f"ctx.memory.read::<u32>({OUTPUT})"]
        fmt = " ".join([name] + ["{}"] * len(values))
        lines.append('println!("' + fmt + '", ' + ",".join(values) + "); }")
    lines.append("}")
    return "\n".join(lines)


def evaluate_theseus(tools, output, pe, cases, expected, env):
    target = output / "theseus"
    target.mkdir()
    tc = tools / "theseus/target/debug/tc.exe"
    command = [tc, "--exe", pe, "--out", target]
    for i in range(len(cases)):
        command += ["--entry-point", f"{ENTRY + i * 0x100:x}"]
    command += ["--entry-point", f"{HELPER:x}"]
    _, translate_seconds = run(command, output / "theseus-translate.log", env)
    runtime = (tools / "theseus/runtime").as_posix()
    winapi = (tools / "theseus/win32/winapi").as_posix()
    (target / "Cargo.toml").write_text(f'[package]\nname="rbo-synthetic-theseus-evaluation"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[dependencies]\nruntime={{path="{runtime}"}}\nwinapi={{path="{winapi}"}}\n', encoding="utf-8")
    (target / "src/main.rs").write_text(rust_harness(cases, expected), encoding="utf-8")
    cargo = tools / "rust/cargo/bin/cargo.exe"
    stdout, build_seconds = run([cargo, "+1.100.0", "run", "--manifest-path", target / "Cargo.toml"], output / "theseus-build-run.log", env)
    return parse_results(stdout, cases, expected, translate_seconds, build_seconds)


def evaluate_pcrecomp(tools, output, cases, expected, env):
    root = tools / "pcrecomp"
    spec = importlib.util.spec_from_file_location("pcrecomp_lift32_cpu", root / "tools/lift/lift32_cpu.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    lifter = module.Lifter(None, 0x500000)
    definitions = [lifter.lift_function(code, ENTRY + i * 0x100) for i, (_, code, _) in enumerate(cases)]
    definitions += [lifter.lift_function(bytes.fromhex("b828000000c3"), HELPER)]
    code = ['#include <windows.h>', '#include <stdio.h>', '#include <stdlib.h>', '#include "cpu.h"',
            'static void dispatch(CPU *c, uint32_t target);', 'static void dispatch_jmp(CPU *c, uint32_t target);']
    code += definitions
    code.append('static void dispatch(CPU *c, uint32_t target) { switch(target) {')
    for address in [ENTRY + i * 0x100 for i in range(len(cases))] + [HELPER]:
        code.append(f'case 0x{address:08x}: L_{address:08X}(c); return;')
    code += ['default: fprintf(stderr,"untranslated target %x\\n",target); abort(); }}',
             'static void dispatch_jmp(CPU *c, uint32_t target) { dispatch(c,target); }',
             f'int main(void) {{ void *memory=VirtualAlloc((void*){DATA},0x40000,MEM_RESERVE|MEM_COMMIT,PAGE_READWRITE); if(memory!=(void*){DATA}) return 2;']
    for i, (name, _, args) in enumerate(cases):
        code.append('{ CPU state={0}; CPU *c=&state; memset(memory,0,0x40000);')
        for reg, value in initial().items():
            code.append(f'c->{reg} = {value}u;')
        code.append('eflags_unpack(c,0x202);')
        for index, value in enumerate([RETURN] + args):
            code.append(f'wr32({STACK + index*4}u,{value}u);')
        code.append(f'L_{ENTRY + i*0x100:08X}(c);')
        values = [f'c->{reg}' for reg in REGISTERS]
        values += [f'eflags_pack(c)&{expected[name]["flag_mask"]}u', f'rd32({OUTPUT}u)']
        fmt = name + ' ' + ' '.join(['%u'] * len(values)) + '\\n'
        code.append('printf("' + fmt + '",' + ','.join(values) + '); }')
    code.append('VirtualFree(memory,0,MEM_RELEASE); return 0; }')
    source = output / 'pcrecomp-generated.c'
    source.write_text('\n'.join(code), encoding='utf-8')
    gcc = tools.parent / 'w64devkit/w64devkit/bin/gcc.exe'
    executable = output / 'pcrecomp-generated.exe'
    _, seconds = run([gcc, '-O1', source, '-I', root / 'runtime/recomp32_cpu', '-lm', '-o', executable], output / 'pcrecomp-build.log', env)
    stdout, execute_seconds = run([executable], output / 'pcrecomp-run.log', env)
    return parse_results(stdout, cases, expected, None, seconds + execute_seconds)


def parse_results(stdout, cases, expected, translate_seconds, build_seconds):
    observed = {}
    for line in stdout.splitlines():
        fields = line.split()
        if fields and fields[0] in expected:
            observed[fields[0]] = dict(zip(REGISTERS + ['flags', 'memory'], map(int, fields[1:])))
    checks = []
    for name, _, _ in cases:
        got = observed.get(name)
        want = expected[name]['state']
        differences = {key: {'expected': value, 'observed': got.get(key) if got else None}
                       for key, value in want.items() if not got or got.get(key) != value}
        checks.append({'case': name, 'passed': not differences, 'differences': differences})
    return {'translation_seconds': translate_seconds, 'build_and_run_seconds': build_seconds,
            'cases': checks, 'passed': sum(c['passed'] for c in checks), 'total': len(checks)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tools-root', type=Path, default=Path(r'C:\Decompiler\Projects\tools\rbo-native'))
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    tools = args.tools_root.resolve(strict=True)
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if project / 'out' not in output.parents:
        parser.error('Evaluation output must be a new directory under this project/out')
    output.mkdir(parents=True, exist_ok=False)
    env = os.environ.copy()
    env['CARGO_HOME'] = str(tools / 'rust/cargo')
    env['RUSTUP_HOME'] = str(tools / 'rust/rustup')
    env['RUSTFLAGS'] = '-L native=' + str(tools / 'sdl3/SDL3-3.4.20/lib/x64')
    env['PATH'] = str(tools / 'rust/cargo/bin') + os.pathsep + str(tools / 'sdl3/SDL3-3.4.20/lib/x64') + os.pathsep + env['PATH']
    cases = fixtures()
    pe = output / 'synthetic.exe'
    pe.write_bytes(make_pe(cases))
    expected = oracle(cases)
    report = {'schema_version': 1, 'date': '2026-11-16', 'synthetic_only': True,
              'gameplay_supported': False, 'fixture_sha256': hashlib.sha256(pe.read_bytes()).hexdigest(),
              'oracle': {'engine': 'Unicorn 2.1.4 x86-32', 'cases': expected}, 'translators': {}}
    for name, function in [('theseus', evaluate_theseus), ('pcrecomp', evaluate_pcrecomp)]:
        try:
            result = function(tools, output, pe, cases, expected, env) if name == 'theseus' else function(tools, output, cases, expected, env)
            report['translators'][name] = result
            print(name, result['passed'], '/', result['total'], flush=True)
        except Exception as error:
            report['translators'][name] = {'error': str(error)}
            print(name, str(error), flush=True)
    (output / 'results.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print('Report:', output / 'results.json')


if __name__ == '__main__':
    main()
