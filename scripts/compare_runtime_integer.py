"""Check runtime integer effects against independent Unicorn x86 instructions.

Synthetic inputs only; undefined x86 flags are explicitly excluded from comparisons.
"""
import argparse
import json
from pathlib import Path
import random
import subprocess
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, x86_const as x86


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runner', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if project / 'out' not in output.parents or output.exists():
        parser.error('Use a new report directory under project/out')
    rng = random.Random(0xF30002)
    cases = []
    for width in (8, 16, 32):
        mask = (1 << width) - 1
        edges = (0, 1, mask, mask - 1, 1 << (width - 1), (1 << (width - 1)) - 1)
        for a in edges:
            for b in edges:
                for carry in (0, 1):
                    cases.append(dict(op='sbb', a=a, b=b, width=width, flags=0x202 | carry))
        for _ in range(256):
            cases.append(dict(op='sbb', a=rng.getrandbits(32), b=rng.getrandbits(32), width=width, flags=0x202 | rng.randrange(2)))
    for op in ('shl', 'shr'):
        for a in (0, 1, 0x80000000, 0xffffffff, 0x7fffffff, 0x12345678):
            for b in range(64):
                cases.append(dict(op=op, a=a, b=b, width=32, flags=0xAD7))
    for a in range(256):
        for b in (0, 1, 0x7f, 0x80, 0xff):
            cases.append(dict(op='imul8', a=0xA5A50000 | a, b=b, width=8, flags=0x202))
    cases += [dict(c,op='adc') for c in cases if c['op']=='sbb']
    cases += [dict(c,op='rcr') for c in cases if c['op']=='shr']
    cases += [dict(c,op='sar') for c in cases if c['op']=='shr']
    for _ in range(1000):
        a,b=rng.getrandbits(32),rng.getrandbits(32)
        for op in ('mul32','imul32'):
            cases.append(dict(op=op,a=a,b=b,width=32,flags=0xad7))
        divisor=max(b,1)
        cases.append(dict(op='div32',a=a,b=divisor,high=rng.randrange(divisor),width=32,flags=0xad7))
        # Signed division with a sign-extended 32-bit dividend. Large signed
        # dividend and overflow behavior receive explicit runtime unit checks.
        signed_high=0xffffffff if a&0x80000000 else 0
        if not (a==0x80000000 and b==0xffffffff):
            cases.append(dict(op='idiv32',a=a,b=divisor,high=signed_high,width=32,flags=0xad7))
    run = subprocess.run([str(args.runner.resolve(strict=True))], input=json.dumps(cases), text=True, capture_output=True, timeout=60, check=True)
    observed = json.loads(run.stdout)
    if len(observed) != len(cases):
        raise ValueError('Result count mismatch')
    uc = Uc(UC_ARCH_X86, UC_MODE_32)
    uc.mem_map(0x1000, 0x1000)
    failures = []
    for index, (c, got) in enumerate(zip(cases, observed)):
        if c['op'] in ('sbb','adc'):
            code = ({8: b'\x18\xd8', 16: b'\x66\x19\xd8', 32: b'\x19\xd8'} if c['op']=='sbb' else {8:b'\x10\xd8',16:b'\x66\x11\xd8',32:b'\x11\xd8'})[c['width']]
            flag_mask = 0x8D5
            value_mask = (1 << c['width']) - 1
        elif c['op'] == 'imul8':
            code = b'\xf6\xeb'
            flag_mask = 0x801  # Other arithmetic flags are undefined by IMUL.
            value_mask = 0xffffffff
        elif c['op'] in ('mul32','imul32','div32','idiv32'):
            code={'mul32':b'\xf7\xe3','imul32':b'\x0f\xaf\xc3','div32':b'\xf7\xf3','idiv32':b'\xf7\xfb'}[c['op']]
            flag_mask=0x801 if c['op'] in ('mul32','imul32') else 0
            value_mask=0xffffffff
        else:
            code = {'shl':b'\xd3\xe0','shr':b'\xd3\xe8','rcr':b'\xd3\xd8','sar':b'\xd3\xf8'}[c['op']]
            n = c['b'] & 31
            flag_mask = 0x8D5 if n == 0 else 0x8C5 if n == 1 else 0xC5
            if c['op']=='rcr':flag_mask=0x8d5 if n==0 else 0x801 if n==1 else 1
            value_mask = 0xffffffff
        uc.mem_write(0x1000, code)
        uc.ctl_remove_cache(0x1000, 0x1010)
        for reg, value in ((x86.UC_X86_REG_EAX, c['a']), (x86.UC_X86_REG_EDX,c.get('high',0)), (x86.UC_X86_REG_EBX, c['b']), (x86.UC_X86_REG_ECX, c['b']), (x86.UC_X86_REG_EFLAGS, c['flags'])):
            uc.reg_write(reg, value)
        uc.emu_start(0x1000, 0x1000 + len(code), count=1)
        expected = dict(value=uc.reg_read(x86.UC_X86_REG_EAX) & value_mask, flags=uc.reg_read(x86.UC_X86_REG_EFLAGS) & flag_mask)
        actual = dict(value=got['value'] & value_mask, flags=got['flags'] & flag_mask)
        if c['op'] in ('mul32','div32','idiv32'):
            expected['high']=uc.reg_read(x86.UC_X86_REG_EDX);actual['high']=got['high']
        if expected != actual:
            failures.append(dict(index=index, case=c, expected=expected, observed=actual))
    output.mkdir()
    report = dict(total=len(cases), passed=len(cases)-len(failures), failures=failures,
                  scope='Synthetic SBB/ADC 8/16/32, IMUL8/32, MUL/DIV/IDIV32, RCR/SHL/SHR32; defined flags only; not whole CPU or game compatibility')
    (output/'results.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f"Integer differential: {report['passed']}/{report['total']}")
    if failures:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
