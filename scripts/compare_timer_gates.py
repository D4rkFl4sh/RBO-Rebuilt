"""Real timer AOT vs original x86 with injected clocks and independent x87 hardware.

Unicorn handles integer/control flow. Its floating instructions are replaced by
the standalone hardware reference, because its x87 precision/status differ.
"""
import argparse
from collections import deque
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import pefile
from capstone import Cs,CS_ARCH_X86,CS_MODE_32,x86_const as csx
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x86
from compare_initialization import REGS,INITIAL
from evaluate_real_function import SOURCE_HASH


def reference(raw,manifest,case,hardware):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    for base,size in ((0x70000000,0x10000),(0x72000000,0x1000),(0x20000000,0x10000)):uc.mem_map(base,size)
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    qpc=deque(case['qpc']);ms=deque(case['ms']);services=[];fpu={};numerator=None;defined=0xffffffff
    decoder=Cs(CS_ARCH_X86,CS_MODE_32);decoder.detail=True
    def read32(address):return struct.unpack('<I',uc.mem_read(address,4))[0]
    def signed(value):return struct.unpack('<i',struct.pack('<I',value))[0]
    def hook(machine,address,size,unused):
        nonlocal numerator,fpu,defined
        sp=uc.reg_read(x86.UC_X86_REG_ESP);arg=lambda n:read32(sp+4+n*4)
        if address in imports:
            name=imports[address]['name']
            if name=='QueryPerformanceFrequency':
                request={'PerformanceFrequency':dict(destination=arg(0))};value=int(case['frequency'] is not None);cleanup=4
                if value:uc.mem_write(arg(0),struct.pack('<q',case['frequency']))
            elif name=='QueryPerformanceCounter':
                request={'PerformanceCounter':dict(destination=arg(0))};value=1;cleanup=4;uc.mem_write(arg(0),struct.pack('<q',qpc.popleft()))
            elif name=='timeGetTime':request='TimeGetTime';value=ms.popleft()&0xffffffff;cleanup=0
            else:raise ValueError('Unexpected timer import '+str(name))
            services.append(dict(pc=address,request=request,result=value))
            uc.reg_write(x86.UC_X86_REG_EAX,value);uc.reg_write(x86.UC_X86_REG_ESP,sp+4+cleanup);uc.reg_write(x86.UC_X86_REG_EIP,read32(sp));return
        instruction=next(decoder.disasm(bytes(uc.mem_read(address,size)),address))
        for flag,bit in (('CF',1),('PF',4),('AF',16),('ZF',64),('SF',128),('OF',2048)):
            if instruction.eflags&getattr(csx,'X86_EFLAGS_UNDEFINED_'+flag):defined&=~bit
            elif instruction.eflags&sum(getattr(csx,'X86_EFLAGS_'+kind+'_'+flag) for kind in ('MODIFY','RESET','SET')):defined|=bit
        if address in (0x45f84c,0x45f8c8):
            numerator=signed(read32(sp+(0x20 if address==0x45f84c else 0x10)))
            uc.reg_write(x86.UC_X86_REG_EIP,address+size)
        elif address in (0x45f85d,0x45f8d2):
            denominator=signed(read32(sp+(0x28 if address==0x45f85d else 0x10)))
            run=subprocess.run([str(hardware)],input=f"{numerator} {denominator} {case['control']}\n",capture_output=True,text=True,check=True,timeout=10)
            fpu=json.loads(run.stdout);uc.reg_write(x86.UC_X86_REG_EIP,address+size)
        elif address in (0x45f861,0x45f8d6):
            destination=uc.reg_read(x86.UC_X86_REG_ESI)+0x28 if address==0x45f861 else uc.reg_read(x86.UC_X86_REG_EDI)+0xc
            uc.mem_write(destination,struct.pack('<I',fpu['value']));uc.reg_write(x86.UC_X86_REG_EIP,address+size)
    uc.hook_add(UC_HOOK_CODE,hook);states=[];masks=[]
    for index in range(case['queries']+1):
        uc.reg_write(x86.UC_X86_REG_ESP,INITIAL[4]);uc.mem_write(INITIAL[4],struct.pack('<4I',0xfffffffe,0x72000000,case['units'],case['rate']))
        uc.emu_start(0x45f720 if index==0 else 0x45f900,0xfffffffe,count=2000000)
        if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Timer reference did not return')
        states.append(dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),gate=list(uc.mem_read(0x72000000,56)),fpu_status=fpu['status'],fpu_control=case['control'],fpu_depth=0));masks.append(defined)
    if qpc or ms:raise ValueError('Unused reference clock samples')
    return dict(states=states,services=services),masks


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','hardware','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source hash')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'));cases=[]
    wrap=lambda n:((n+(1<<63))%(1<<64))-(1<<63)
    for pc in (0,2,3):
        for rc in range(4):
            for frequency,start in ((10000000,123456789),(1000,(1<<63)-15),(1<<40,0)):
                period=frequency//120
                qpc=[wrap(start+delta) for delta in (0,period-1,period,period,period+1,period*2,period*9)]
                cases.append(dict(units=1,rate=120,control=0x7f|(pc<<8)|(rc<<10),frequency=frequency,qpc=qpc,ms=[],queries=len(qpc)-1))
            ms=[0xfffffff0,0xfffffff7,0xfffffff8,0,1,0x20,0x7fffffff]
            cases.append(dict(units=1,rate=120,control=0x7f|(pc<<8)|(rc<<10),frequency=None,qpc=[],ms=ms,queries=len(ms)-1))
    # Masked invalid/divide-by-zero from integer rate/units rounding remains observable.
    cases.append(dict(units=2,rate=1,control=0x27f,frequency=None,qpc=[],ms=[0,1,2000],queries=2))
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,timeout=120,check=True);observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Result count mismatch')
    failures=[];undefined_flag_differences=[]
    for index,(case,actual) in enumerate(zip(cases,observed)):
        expected,masks=reference(raw,manifest,case,args.hardware.resolve())
        for step,(e,a,mask) in enumerate(zip(expected['states'],actual['states'],masks)):
            raw_difference=e['flags']^a['flags']
            if raw_difference&~mask:undefined_flag_differences.append(dict(case=index,step=step,expected=e['flags'],observed=a['flags'],defined_mask=mask))
            e['flags']&=mask;a['flags']&=mask
        if expected!=actual:failures.append(dict(index=index,case=case,expected=expected,observed=actual))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,undefined_flag_differences=undefined_flag_differences,original_unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH,scope='Real gate initialization/queries, QPC and millisecond fallback/wrap, injected clocks; Unicorn integer flow plus independent x87 hardware, not actual game tick frequency')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Timer gate differential: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
