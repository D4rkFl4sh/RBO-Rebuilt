"""Compare the compiled bounded initialization with isolated original code.

Only data/metadata/results leave memory. APIs and successful operator-new are
explicit stubs; this is not Windows game execution or a claim of full CRT support.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x86
from evaluate_real_function import SOURCE_HASH

REGS=['eax','ecx','edx','ebx','esp','ebp','esi','edi']
INITIAL=[0x87654321,0x10203040,0x11223344,0x55667788,0x7000F000,0x12345678,0xAABBCCDD,0xEEFF0011]


def oracle(raw,manifest,command,dirty):
    """Group: source reference. Bounded x86 only; no real process/API/file access."""
    pe=pefile.PE(data=raw);machine=Uc(UC_ARCH_X86,UC_MODE_32)
    base=pe.OPTIONAL_HEADER.ImageBase;size=pe.OPTIONAL_HEADER.SizeOfImage
    machine.mem_map(base,size);machine.mem_write(base,raw[:pe.OPTIONAL_HEADER.SizeOfHeaders])
    for section in pe.sections:machine.mem_write(base+section.VirtualAddress,section.get_data())
    for start,length in [(0x70000000,0x10000),(0x71000000,0x1000),(0x30000000,0x800000),(0x7FFDE000,0x1000),(0x20000000,0x10000)]:machine.mem_map(start,length)
    imports={item['stub']:item for item in manifest['imports']}
    for item in imports.values():machine.mem_write(item['slot'],struct.pack('<I',item['stub']))
    machine.mem_write(0x71000000,command.encode('ascii')+b'\0')
    for reg,value in zip(REGS,INITIAL):machine.reg_write(getattr(x86,'UC_X86_REG_'+reg.upper()),value)
    machine.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    machine.mem_write(0x7000F000,struct.pack('<5I',0xFFFFFFFE,1,0,0x71000000,1))
    if dirty:
        machine.mem_write(0x26AB1D4,struct.pack('<2000I',*([0xA5A5A5A5]*2000)))
        machine.mem_write(0x26AB01C,struct.pack('<I',0xA5A5A5A5))
    allocations=[];services=[]
    def read32(a):return struct.unpack('<I',machine.mem_read(a,4))[0]
    def finish(value,cleanup):
        sp=machine.reg_read(x86.UC_X86_REG_ESP);ret=read32(sp)
        machine.reg_write(x86.UC_X86_REG_EAX,value);machine.reg_write(x86.UC_X86_REG_ESP,sp+4+cleanup);machine.reg_write(x86.UC_X86_REG_EIP,ret)
    def hook(uc,address,length,unused):
        if address==0x46FE13:
            sp=uc.reg_read(x86.UC_X86_REG_ESP);count=read32(sp+4)
            if allocations:raise ValueError('Unexpected second allocation')
            allocations.append([0x30000000,count]);finish(0x30000000,0)
        elif address in imports:
            item=imports[address];sp=uc.reg_read(x86.UC_X86_REG_ESP);name=item['name']
            if name=='LoadIconA':
                module,resource=read32(sp+4),read32(sp+8)
                if (module,resource)!=(1,0x7F00):raise ValueError('Unexpected icon arguments')
                request={'LoadIcon':dict(module=module,id=resource)};result=0;cleanup=8
            elif name=='LoadCursorA':
                module,resource=read32(sp+4),read32(sp+8)
                if (module,resource)!=(0,0x7F00):raise ValueError('Unexpected cursor arguments')
                request={'LoadCursor':dict(module=module,id=resource)};result=0x10002;cleanup=8
            elif name=='GetStockObject':
                index=read32(sp+4)
                if index!=4:raise ValueError('Unexpected stock-object argument')
                request={'GetStockObject':dict(index=index)};result=0x10003;cleanup=4
            else:raise ValueError('Unexpected reference import '+str(name))
            services.append(dict(pc=address,request=request,result=result));finish(result,cleanup)
        elif not 0x400000<=address<0x26B0000:raise ValueError(f'Unexpected execution outside image {address:x}')
    machine.hook_add(UC_HOOK_CODE,hook)
    machine.emu_start(0x46DBD0,0x46DC94,count=200000)
    if machine.reg_read(x86.UC_X86_REG_EIP)!=0x46DC94:raise ValueError('Reference did not reach boundary')
    pointer=read32(0x26AB01C);copied=[]
    if pointer:
        for i in range(4001):
            b=machine.mem_read(pointer+i,1)[0]
            if b==0:break
            copied.append(b)
        else:raise ValueError('Reference command is unterminated')
    table=bytes(machine.mem_read(0x26AB1D4,8000))
    return dict(registers=[machine.reg_read(getattr(x86,'UC_X86_REG_'+reg.upper())) for reg in REGS],
        flags=machine.reg_read(x86.UC_X86_REG_EFLAGS),stop_pc=0x46DC94,allocations=allocations,
        table_sha256=hashlib.sha256(table).hexdigest(),table_nonzero_bytes=sum(b!=0 for b in table),
        command_pointer=pointer,command_bytes=copied,stack_window=list(machine.mem_read(0x7000F000-128,160)),services=services)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,required=True);parser.add_argument('--build',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--backend',choices=['deterministic','native'],default='deterministic')
    args=parser.parse_args()
    project=Path(__file__).resolve().parents[1];source=args.source.resolve(strict=True);build=args.build.resolve(strict=True);output=args.output.resolve()
    if project/'out' not in output.parents or source.parent in output.parents:parser.error('New output under project/out required')
    if not (project/'out' in build.parents):parser.error('Use a local ignored build')
    raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unexpected source hash')
    manifest=json.loads((build/'image/image-manifest.json').read_text(encoding='utf-8'))
    exe=build/'target/debug/rbo-bounded-init.exe'
    cases=[]
    for command in ['', 'x', 'rbo --windowed', 'A'*255, 'B'*3999]:
        for dirty in [False,True]:
            expected=oracle(raw,manifest,command,dirty)
            result=subprocess.run([str(exe),'--command',command,'--backend',args.backend]+(['--dirty'] if dirty else []),capture_output=True,text=True,timeout=30)
            if result.returncode:raise ValueError(result.stderr)
            got=json.loads(result.stdout);report=got['report'];observed={k:report[k] for k in ['registers','flags','stop_pc','allocations']}
            observed.update({k:got[k] for k in ['table_sha256','table_nonzero_bytes','command_pointer','command_bytes','stack_window','services']})
            differences={k:dict(expected=v,observed=observed.get(k)) for k,v in expected.items() if observed.get(k)!=v}
            cases.append(dict(command_length=len(command),dirty_table=dirty,passed=not differences,differences=differences,steps=report['steps']))
    report=dict(source_sha256=SOURCE_HASH,backend=args.backend,scope='Application prefix; operator-new success stub. Reference uses declared Win32 contracts; native backend calls three actual Windows APIs. Not game startup',
                entry='0x46DBD0',stop_before='0x46DC94',cases=cases,passed=sum(c['passed'] for c in cases),total=len(cases),
                compared='8 registers, flags, allocation list, 2000-pointer table hash, command bytes/pointer, 160-byte stack window, import trace',
                original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH)
    output.mkdir(parents=True,exist_ok=False);(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Bounded initialization differential: {report['passed']}/{report['total']}")
    if report['passed']!=report['total'] or not report['original_unchanged']:raise SystemExit(1)


if __name__=='__main__':main()
