"""Independent Unicorn x86 oracle for own STOSB/STOSD/REP effects."""
import argparse
import json
from pathlib import Path
import subprocess
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,x86_const as x86
from compare_initialization import REGS,INITIAL


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runner',type=Path,required=True);parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    cases=[]
    for width in (1,4):
        for prefix in (b'',b'\xf3',b'\xf2'):
            for count in (0,1,2,3,16,31,32):
                for flags in (0x202,0x202|0x8d5,0x602,0x602|0x8d5):
                    for value in (0,0xff,0x89abcdef):cases.append(dict(width=width,prefix=prefix.hex(),repeat=bool(prefix),count=count,flags=flags,value=value))
    run=subprocess.run([str(args.runner.resolve())],input=json.dumps(cases),capture_output=True,text=True,timeout=60,check=True)
    observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Observation count mismatch')
    failures=[]
    for index,(case,actual) in enumerate(zip(cases,observed)):
        uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x1000,4096);uc.mem_map(0x72000000,4096)
        uc.mem_write(0x72000000,b'\xa5'*256)
        registers=list(INITIAL);registers[0]=case['value'];registers[1]=case['count'];registers[7]=0x72000080
        for name,value in zip(REGS,registers):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
        uc.reg_write(x86.UC_X86_REG_EFLAGS,case['flags'])
        code=bytes.fromhex(case['prefix'])+bytes([0xaa if case['width']==1 else 0xab]);uc.mem_write(0x1000,code)
        uc.emu_start(0x1000,0x1000+len(code),count=1000)
        expected=dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),bytes=list(uc.mem_read(0x72000000,256)))
        if expected!=actual:failures.append(dict(index=index,case=case,expected=expected,observed=actual))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,scope='Synthetic STOS byte/dword with DF, zero/count repeats and both REP prefixes; defined registers/flags/memory')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"String effects: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
