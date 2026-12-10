"""Original 0x416190 callback versus AOT with explicit synthetic COM replies.
No physical controller emulation or product fallback: this is an isolated test.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import struct
import subprocess
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x
from capstone import Cs,CS_ARCH_X86,CS_MODE_32
from evaluate_real_function import SOURCE_HASH
from compare_initialization import REGS,INITIAL

BASE=0x72000000
STOP=0xfffffffe


def reference(pe,case,observed):
    uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x400000,0x22b0000);uc.mem_write(0x400000,pe.get_memory_mapped_image())
    uc.mem_map(0x70000000,0x10000);uc.mem_map(BASE,0x1000);uc.mem_map(0x76000000,0x1000);uc.mem_map(0x21000000,0x3000)
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x.UC_X86_REG_EFLAGS,0x202)
    def write32(address,value):uc.mem_write(address,struct.pack('<I',value))
    def read32(address):return struct.unpack('<I',uc.mem_read(address,4))[0]
    write32(BASE,580);uc.mem_write(BASE+4,b'1'*16);write32(BASE+0x300,0x76000000)
    for index,value in enumerate([BASE+0x300,BASE+0x380,BASE+0x400,case['selector'],case['index']]):write32(BASE+0x340+index*4,value)
    uc.mem_write(BASE+0x400,b'\xa5'*16)
    write32(0x76000000,0x76000200);write32(0x76000004,0x76000300)
    for index in range(11):write32(0x76000200+index*4,0x21001000+index*16)
    for index in range(32):write32(0x76000300+index*4,0x21002000+index*16)
    for index,value in enumerate([STOP,BASE,BASE+0x340,0x71000000,1]):write32(INITIAL[4]+index*4,value)
    if case.get("axis"):
        write32(BASE,316);write32(BASE+24,case["object_id"]);write32(BASE+0x340+0x18,0x76000004)
    replies=iter(observed['services']);services=[];undefined=0;decoder=Cs(CS_ARCH_X86,CS_MODE_32)
    def hook(machine,address,size,unused):
        nonlocal undefined
        if 0x21000000<=address<0x21003000:uc.emu_stop();return
        mnemonic=next(decoder.disasm(bytes(uc.mem_read(address,size)),address)).mnemonic
        if mnemonic in ('xor','or','and','test'):undefined=0x10
        elif mnemonic in ('cmp','sub','add','inc','dec','sbb','adc','neg'):undefined=0
    uc.hook_add(UC_HOOK_CODE,hook);uc.reg_write(x.UC_X86_REG_EIP,0x416800 if case.get("axis") else 0x416190)
    for _ in range(16):
        uc.emu_start(uc.reg_read(x.UC_X86_REG_EIP),STOP,count=10000);pc=uc.reg_read(x.UC_X86_REG_EIP)
        if pc==STOP:break
        sp=uc.reg_read(x.UC_X86_REG_ESP);arg=lambda n:read32(sp+4+n*4)
        if pc==0x21001030:
            request={'DirectInputCreateDevice8':dict(object=arg(0),guid=list(uc.mem_read(arg(1),16)),destination=arg(2))};value=case['create_result'];cleanup=16
            write32(arg(2),0 if value&0x80000000 else 0x76000004)
        elif pc==0x21002050:
            request={'GetInputJoystickId':dict(object=arg(0),destination=arg(2),initial=list(uc.mem_read(arg(2),20)))};value=case['property_result'];cleanup=12
            if not value&0x80000000:write32(arg(2)+16,case['property_value'])
        elif pc==0x21002060:
            fields=struct.unpack('<4I2i',uc.mem_read(arg(2),24))
            if arg(1)!=4 or fields[:2]!=(24,16) or fields[3]!=2:raise ValueError('Unexpected axis property')
            request={'SetInputAxisRange':dict(object=arg(0),object_id=fields[2],minimum=fields[4],maximum=fields[5])};value=case['property_result'];cleanup=12
        elif pc==0x21002020:request={'DirectInputDeviceRelease':dict(object=arg(0))};value=0;cleanup=4
        else:raise ValueError(f'Unexpected callback API {pc:08x}')
        service=dict(pc=pc,request=request,result=value)
        if service!=next(replies):raise ValueError('Callback service contract differs')
        services.append(service);uc.reg_write(x.UC_X86_REG_EAX,value);uc.reg_write(x.UC_X86_REG_EIP,read32(sp));uc.reg_write(x.UC_X86_REG_ESP,sp+4+cleanup)
    else:raise ValueError('Callback budget exceeded')
    regs=[uc.reg_read(getattr(x,'UC_X86_REG_'+name.upper())) for name in REGS]
    return dict(registers=regs,flags=uc.reg_read(x.UC_X86_REG_EFLAGS),fixture=list(uc.mem_read(BASE,0x420)),stack=list(uc.mem_read(regs[4]-128,160)),undefined_mask=undefined,services=services)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1]
    if project/'out' not in a.output.resolve().parents or a.output.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source')
    pe=pefile.PE(data=raw)
    cases=[dict(selector=s,index=i,create_result=c,property_result=r,property_value=v) for s,i,c,r,v in itertools.product([0xffffffff,0x100,0x101,0x102,0,1,255],[0,1,2],[0,0x80070005],[0,1,0x80004001],[0,1,255])]
    cases.extend(dict(axis=True,object_id=o,selector=0,index=0,create_result=0,property_result=r,property_value=0) for o,r in itertools.product([0,3,0x10003,0x20003,0xffffffff],[0,1,0x80004001,0x80070057]))
    observed=json.loads(subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60).stdout)
    failures=[];raw_flags=[]
    if len(observed)!=len(cases):raise ValueError('Case count differs')
    for index,(case,got) in enumerate(zip(cases,observed)):
        expected=reference(pe,case,got)
        actual=dict(registers=got['report']['registers'],flags=got['report']['flags'],fixture=got['fixture'],stack=got['stack'],services=got['services'])
        differences={k:dict(expected=v,observed=actual[k]) for k,v in expected.items() if k not in ('undefined_mask','flags') and v!=actual[k]}
        if (expected['flags']^actual['flags'])&~expected['undefined_mask']:differences['flags']=dict(expected=expected['flags'],observed=actual['flags'])
        if expected['flags']!=actual['flags']:raw_flags.append(dict(index=index,expected=expected['flags'],observed=actual['flags'],undefined_mask=expected['undefined_mask']))
        if differences:failures.append(dict(index=index,case=case,differences=differences))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,raw_flag_differences=raw_flags,original_unchanged=hashlib.sha256(a.source.read_bytes()).hexdigest()==SOURCE_HASH,
                scope='Isolated source enumeration callback with synthetic COM replies; CPU/data/stack/branches, not physical device compatibility. AF undefined only after tracked logical flag writer.')
    a.output.mkdir();(a.output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"Input callback: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
