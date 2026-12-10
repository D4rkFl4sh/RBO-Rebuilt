"""Compare bounded timer FPU effects with actual host x87, not Unicorn status."""
import argparse
import json
from pathlib import Path
import random
import subprocess


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runner',type=Path,required=True);parser.add_argument('--gcc',type=Path,required=True);parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    output.mkdir()
    subprocess.run([str(args.gcc),'-std=c11','-O2',str(project/'tests/fixtures/timer_fpu_reference.c'),'-o',str(output/'reference.exe')],check=True,timeout=60)
    rng=random.Random(0x87F3001);cases=[]
    numerators=[0,1,-1,1000,-1000,120,60,2**24-1,2**24+1,2**24+3,2**30-1,2**31-1,-2**31]
    divisors=[0,1,-1,3,-3,60,120,1000,2**24+1,2**31-1,-2**31]
    for pc in (0,2,3):
        for rc in range(4):
            control=0x7f|(pc<<8)|(rc<<10)
            cases.extend([a,b,control] for a in numerators for b in divisors)
            cases.extend([rng.randint(-2**31,2**31-1),rng.randint(-2**31,2**31-1),control] for _ in range(400))
    software=subprocess.run([str(args.runner.resolve(strict=True))],input=json.dumps(cases),text=True,capture_output=True,check=True,timeout=60)
    hardware=subprocess.run([str(output/'reference.exe')],input=''.join(f'{a} {b} {cw}\n' for a,b,cw in cases),text=True,capture_output=True,check=True,timeout=60)
    actual=json.loads(software.stdout);expected=[json.loads(line) for line in hardware.stdout.splitlines()]
    if len(actual)!=len(cases) or len(expected)!=len(cases):raise ValueError('Observation count mismatch')
    failures=[dict(index=i,case=c,expected=e,observed=a) for i,(c,e,a) in enumerate(zip(cases,expected,actual)) if e!=a]
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,scope='One FILD i32/FIDIV i32/FSTP f32 sequence, masked exceptions, PC24/53/64 and RC4; full intermediate80 and status/TOP/C1 compared; not full x87 or game timing')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Timer FPU hardware differential: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
