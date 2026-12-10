"""Real device-state array initialization/reinitialization vs isolated x86.

Own success-only allocator and checked release contracts are shared boundaries;
this tests original caller instructions/data, not CRT allocator equivalence.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x86
from compare_initialization import REGS,INITIAL
from evaluate_real_function import SOURCE_HASH


def reference(raw,case):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    uc.mem_map(0x70000000,0x10000);uc.mem_map(0x30000000,0x800000)
    if case['dirty_heap']:uc.mem_write(0x30000000,b'\xa5'*0x20000)
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    uc.mem_write(INITIAL[4],struct.pack('<5I',0xfffffffe,1,0,0x71000000,1))
    heap=0x30000000;allocations=[];released=[];services=[];runs=[]
    reg=lambda name:uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper()))
    read32=lambda address:struct.unpack('<I',uc.mem_read(address,4))[0]
    def hook(machine,address,size,unused):
        nonlocal heap
        if address not in (0x46fe25,0x46fde4):return
        sp=reg('esp');pointer=read32(sp+4)
        if address==0x46fe25:
            if read32(sp+8)>1:raise ValueError('Unexpected allocation handler policy')
            value=heap;heap+=(max(pointer,1)+15)&~15;allocations.append([value,pointer]);uc.reg_write(x86.UC_X86_REG_EAX,value)
        else:
            if pointer and (pointer in released or not any(p==pointer for p,_ in allocations)):raise ValueError('Invalid reference release')
            if pointer:released.append(pointer)
            services.append(dict(pc=address,request={'ReleaseAllocation':dict(pointer=pointer)},result=reg('eax')))
        uc.reg_write(x86.UC_X86_REG_ESP,sp+4);uc.reg_write(x86.UC_X86_REG_EIP,read32(sp))
    uc.hook_add(UC_HOOK_CODE,hook)
    for count in case['counts']:
        uc.reg_write(x86.UC_X86_REG_ESP,INITIAL[4]);uc.mem_write(INITIAL[4],struct.pack('<2I',0xfffffffe,count))
        uc.emu_start(0x436a90,0xfffffffe,count=2000000)
        if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Reference did not return')
        runs.append(dict(count=count,registers=[reg(name) for name in REGS],flags=reg('eflags'),stop_pc=reg('eip'),allocations=list(allocations),released_allocations=sorted(released),
                         contents=[dict(address=p,size=n,sha256=hashlib.sha256(uc.mem_read(p,n)).hexdigest()) for p,n in allocations if p not in released],
                         state_sha256=hashlib.sha256(uc.mem_read(0xd7bfc0,0x5c)).hexdigest(),services=list(services),stack_sha256=hashlib.sha256(uc.mem_read(INITIAL[4]-128,144)).hexdigest()))
    return runs


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source')
    sequences=[[0],[1],[2],[3],[4],[8],[3,1],[1,3],[3,0,3],[3,3,3]]
    cases=[dict(counts=counts,dirty_heap=dirty) for counts in sequences for dirty in (False,True)]
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60)
    observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Observation count mismatch')
    results=[]
    for case,actual in zip(cases,observed):
        expected=reference(raw,case)
        if len(actual)!=len(expected):raise ValueError('Sequence length mismatch')
        for index,(want,got) in enumerate(zip(expected,actual)):
            flat={key:got['report'][key] if key in got['report'] else got[key] for key in want}
            differences={key:dict(expected=value,observed=flat[key]) for key,value in want.items() if flat[key]!=value}
            if got['report']['registers'][0]!=1:differences['expected_success']=got['report']['registers'][0]
            results.append(dict(counts=case['counts'],dirty_heap=case['dirty_heap'],run_index=index,passed=not differences,differences=differences))
    unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH
    report=dict(total=len(results),passed=sum(r['passed'] for r in results),cases=results,original_executable_unchanged=unchanged,
                scope='Original device-state caller/loops/wrappers and live allocation bytes vs x86 under own success/release boundary; no hardware input, CRT failure/reuse or non-NULL device destruction')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Device state sequences: {report['passed']}/{report['total']}")
    if report['passed']!=report['total'] or not unchanged:raise SystemExit(1)


if __name__=='__main__':main()
