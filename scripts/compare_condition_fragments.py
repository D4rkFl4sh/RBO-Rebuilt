"""Compare seven real AOT SETcc byte fragments with isolated original x86.

Diagnostic fragments do not change production function boundaries or game flow.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,x86_const as x86
from compare_initialization import REGS,INITIAL
from evaluate_real_function import SOURCE_HASH


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source')
    pe=pefile.PE(data=raw);bits=[0,2,4,6,7,11]
    cases=[]
    for op in ('ge','ne','gedl','edl','lebl','lbl','gbl'):
        for mask in range(64):
            for df in (0,0x400):
                flags=0x202|df|sum(1<<bit for index,bit in enumerate(bits) if mask&(1<<index))
                for ecx in (0,0xff,0xffffffff,0xa5a51234):cases.append(dict(op=op,flags=flags,ecx=ecx))
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60)
    observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Observation count mismatch')
    failures=[]
    for index,(case,actual) in enumerate(zip(cases,observed)):
        entry={'ge':0x415ec6,'ne':0x438d0a,'gedl':0x416658,'edl':0x4277cf,'lebl':0x427a6a,'lbl':0x427aa4,'gbl':0x427ac1}[case['op']]
        code=pe.get_data(entry-0x400000,3);uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x1000,4096);uc.mem_write(0x1000,code)
        registers=list(INITIAL);registers[3 if case['op'].endswith('bl') else 2 if case['op'] in ('gedl','edl') else 1]=case['ecx']
        for name,value in zip(REGS,registers):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
        uc.reg_write(x86.UC_X86_REG_EFLAGS,case['flags']);uc.emu_start(0x1000,0x1003,count=1)
        expected=dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),stop_pc=entry+3)
        if actual!=expected:failures.append(dict(index=index,case=case,expected=expected,observed=actual))
    unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,original_executable_unchanged=unchanged,
                scope='SETGE CL/DL, SETNE CL, SETE DL and SETLE/SETL/SETG BL only, real source instruction bytes, all arithmetic flag combinations/DF and high-register preservation; not arbitrary SETcc or complete functions')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Condition fragments: {report['passed']}/{report['total']}")
    if failures or not unchanged:raise SystemExit(1)


if __name__=='__main__':main()
