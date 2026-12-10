"""Differential check of original base PAC reader vs Rust AOT, read-only source I/O."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess

import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x86
from evaluate_real_function import SOURCE_HASH
from compare_initialization import REGS,INITIAL


def reference(raw,manifest,root,path):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    base=pe.OPTIONAL_HEADER.ImageBase;uc.mem_map(base,pe.OPTIONAL_HEADER.SizeOfImage)
    uc.mem_write(base,raw[:pe.OPTIONAL_HEADER.SizeOfHeaders])
    for section in pe.sections:uc.mem_write(base+section.VirtualAddress,section.get_data())
    for start,size in [(0x70000000,0x10000),(0x71000000,0x1000),(0x72000000,0x1000),(0x30000000,0x800000),(0x20000000,0x10000)]:uc.mem_map(start,size)
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    uc.mem_write(0x71000000,path.encode('ascii')+b'\0')
    for reg,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+reg.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    uc.mem_write(0x7000F000,struct.pack('<3I',0xFFFFFFFE,0x71000000,0x72000000))
    files={};allocations=[];trace=[];heap=0x30000000
    def read32(a):return struct.unpack('<I',uc.mem_read(a,4))[0]
    def cstring(a):
        out=bytearray()
        for i in range(4096):
            b=uc.mem_read(a+i,1)[0]
            if b==0:return out.decode('ascii')
            out.append(b)
        raise ValueError('Unterminated reference filename')
    def finish(value,cleanup):
        sp=uc.reg_read(x86.UC_X86_REG_ESP);uc.reg_write(x86.UC_X86_REG_EAX,value&0xFFFFFFFF)
        uc.reg_write(x86.UC_X86_REG_ESP,sp+4+cleanup);uc.reg_write(x86.UC_X86_REG_EIP,read32(sp))
    def hook(machine,address,size,unused):
        nonlocal heap
        if address not in imports:return
        sp=uc.reg_read(x86.UC_X86_REG_ESP);arg=lambda i:read32(sp+4+i*4)
        name=imports[address]['name']
        if name=='CreateFileA':
            requested=cstring(arg(0))
            if (arg(1),arg(2),arg(3),arg(4),arg(5),arg(6))!=(0x80000000,1,0,3,128,0):raise ValueError('Unexpected file-open ABI')
            file_path=(root/Path(requested.replace('\\','/'))).resolve()
            if not file_path.is_relative_to(root):raise ValueError('Reference source traversal')
            request={'OpenRead':dict(path=requested,share=arg(2),flags=arg(5))}
            try:files[0xF1000001]=file_path.open('rb');value=0xF1000001
            except FileNotFoundError:value=0xFFFFFFFF
            cleanup=28
        elif name=='ReadFile':
            handle,destination,count,read_count,overlapped=[arg(i) for i in range(5)]
            if overlapped!=0 or count>0x800000:raise ValueError('Unproven reference read')
            b=files[handle].read(count)
            if b:uc.mem_write(destination,b)
            uc.mem_write(read_count,struct.pack('<I',len(b)))
            request={'ReadFile':dict(handle=handle,destination=destination,count=count,read_count=read_count)};value=1;cleanup=20
        elif name=='GlobalAlloc':
            flags,count=arg(0),arg(1)
            if flags!=0:raise ValueError('Unproven GlobalAlloc flags')
            value=heap;heap+=((max(count,1)+15)&~15)
            if heap>0x30800000:raise ValueError('Reference bounded heap exhausted')
            allocations.append([value,count]);request={'GlobalAlloc':dict(flags=flags,size=count)};cleanup=8
        elif name=='GetFileSize':
            handle=arg(0)
            if arg(1)!=0:raise ValueError('Unexpected high-size pointer')
            # Size queries must preserve the current file position (Win32 contract).
            value=os.fstat(files[handle].fileno()).st_size
            request={'FileSize':dict(handle=handle,high=0)};cleanup=8
        else:raise ValueError('Unimplemented reference service '+str(name))
        trace.append(dict(pc=address,request=request,result=value));finish(value,cleanup)
    uc.hook_add(UC_HOOK_CODE,hook)
    try:
        uc.emu_start(0x4229E0,0xFFFFFFFE,count=2000000)
        if uc.reg_read(x86.UC_X86_REG_EIP)!=0xFFFFFFFE:raise ValueError('Reference did not return')
        descriptor=list(struct.unpack('<9I',uc.mem_read(0x72000000,36)))
        directory=bytes(uc.mem_read(descriptor[6],descriptor[4]*68)) if descriptor[4] and descriptor[6] else b''
        return dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+reg.upper())) for reg in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),
                    stop_pc=0xFFFFFFFE,allocations=allocations,descriptor=descriptor,directory_sha256=hashlib.sha256(directory).hexdigest(),services=trace)
    finally:
        for file in files.values():file.close()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,required=True);parser.add_argument('--build',type=Path,required=True);parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1]
    source=args.source.resolve(strict=True);build=args.build.resolve(strict=True);output=args.output.resolve();root=source.parent
    if project/'out' not in output.parents or root in output.parents:parser.error('New output under project/out required')
    raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unexpected base hash')
    manifest=json.loads((build/'image/image-manifest.json').read_text(encoding='utf-8'))
    paths=['.\\Data\\'+p.name for p in sorted((root/'DATA').iterdir()) if p.suffix.lower()=='.pac']+['.\\Data\\__missing_probe__.pac']
    cases=[]
    for path in paths:
        expected=reference(raw,manifest,root,path)
        run=subprocess.run([str(build/'target/debug/rbo-bounded-init.exe'),'--backend','native','--data-root',str(root),'--command',path],capture_output=True,text=True,timeout=60)
        if run.returncode:raise ValueError(run.stderr)
        got=json.loads(run.stdout);observed={k:got['report'][k] for k in ['registers','flags','stop_pc','allocations']}
        observed.update({k:got[k] for k in ['descriptor','directory_sha256','services']})
        diff={k:dict(expected=v,observed=observed.get(k)) for k,v in expected.items() if observed.get(k)!=v}
        cases.append(dict(path=path,entries=got['descriptor'][4],passed=not diff,differences=diff,steps=got['report']['steps']))
        print(path,len(cases),'pass' if not diff else 'FAIL',flush=True)
    report=dict(source_sha256=SOURCE_HASH,scope='Real base PAC directory function and wrappers AOT, native read-only I/O; original x86 reference uses file/heap contracts',
        cases=cases,passed=sum(c['passed'] for c in cases),total=len(cases),original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH,
        limitations=['Reads directories only; no payload extraction/decoder','Successful bounded fixed GlobalAlloc only','Not expansion gameplay support','Not game startup'])
    output.mkdir(parents=True,exist_ok=False);(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"PAC differential: {report['passed']}/{report['total']}")
    if report['passed']!=report['total']:raise SystemExit(1)


if __name__=='__main__':main()
