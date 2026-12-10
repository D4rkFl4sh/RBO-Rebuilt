"""Original calendar/seed x86 vs AOT, replaying explicit native/fixed API outputs.

The observed CRT getenv boundary is replaced only for absent TZ. No claim of
general environment parsing, all DST fallback paths or independent OS parity.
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


def reference(raw,manifest,case,observed):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    uc.mem_map(0x70000000,0x10000);uc.mem_map(0x20000000,0x10000);uc.mem_map(0x7ffde000,0x1000)
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():
        if i['slot']:uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202);uc.mem_write(INITIAL[4],struct.pack('<5I',0xfffffffe,1,0,0x71000000,1))
    replies=iter(observed['replies']);services=[]
    def read32(p):return struct.unpack('<I',uc.mem_read(p,4))[0]
    def string(p,width):
        out=[]
        for offset in range(4096):
            value=int.from_bytes(uc.mem_read(p+offset*width,width),'little');out.append(value)
            if value==0:return out
        raise ValueError('Unterminated reference string')
    def hook(machine,address,size,unused):
        if address not in imports:return
        name=imports[address]['name'];sp=uc.reg_read(x86.UC_X86_REG_ESP);arg=lambda i:read32(sp+4+i*4)
        if name in ('GetLocalTime','GetSystemTime','GetTimeZoneInformation'):
            tag={'GetLocalTime':'LocalTime','GetSystemTime':'SystemTime','GetTimeZoneInformation':'TimeZoneInformation'}[name]
            request={tag:dict(destination=arg(0))};cleanup=4
        elif name=='EnvironmentLookup':request={'EnvironmentLookup':dict(key=bytes(string(arg(0),1)[:-1]).decode('ascii'))};cleanup=0
        elif name=='WideCharToMultiByte':
            if arg(3)!=0xffffffff or arg(6)!=0:raise ValueError('Reference conversion outside cut')
            request={'WideCharToMultiByte':dict(codepage=arg(0),flags=arg(1),input=string(arg(2),2),destination=arg(4),capacity=arg(5),used_default=arg(7))};cleanup=32
        else:raise ValueError('Unexpected calendar API '+str(name))
        reply=next(replies)
        if request!=reply['request']:raise ValueError(f'Original request differs at {address:08x}')
        for write in reply['writes']:uc.mem_write(write['address'],bytes(write['bytes']))
        if reply['last_error'] is not None:uc.mem_write(0x7ffde034,struct.pack('<I',reply['last_error']))
        value=reply['value'];services.append(dict(pc=address,request=request,result=value))
        uc.reg_write(x86.UC_X86_REG_EAX,value);uc.reg_write(x86.UC_X86_REG_ESP,sp+4+cleanup);uc.reg_write(x86.UC_X86_REG_EIP,read32(sp))
    uc.hook_add(UC_HOOK_CODE,hook);states=[]
    for _ in range(case.get('repeats',1)):
        uc.reg_write(x86.UC_X86_REG_ESP,INITIAL[4]);uc.mem_write(INITIAL[4],struct.pack('<I',0xfffffffe))
        uc.emu_start(0x46dbb0,0xfffffffe,count=2000000)
        if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Original seed function did not return')
        states.append(dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),seed=read32(0x493070),clock_cache_sha256=hashlib.sha256(uc.mem_read(0x26ad190,0x280)).hexdigest(),timezone_sha256=hashlib.sha256(uc.mem_read(0x4939d8,0xb0)).hexdigest(),stack_sha256=hashlib.sha256(uc.mem_read(INITIAL[4]-1024,1044)).hexdigest()))
    if next(replies,None) is not None:raise ValueError('Unused calendar reply')
    return dict(states=states,services=services)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source hash')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'));cases=[]
    for year,month,day,hour,minute,second in ((1969,12,31,23,59,59),(1970,1,1,0,0,0),(1972,2,29,12,34,56),(2000,2,29,23,59,59),(2026,11,16,12,34,56),(2038,1,19,3,14,7),(2038,1,19,3,14,8),(2038,12,31,23,59,59),(2039,1,1,0,0,0)):
        for bias,dst in ((0,False),(240,True),(-345,False)):
            fields=[year,month,0,day,hour,minute,second,123]
            cases.append(dict(local=fields,utc=fields,bias=bias,standard_bias=0,daylight_bias=-60,standard_month=10 if dst else 0,daylight_month=3 if dst else 0,timezone_id=2 if dst else 1,repeats=2))
    cases.append(dict(native=True,repeats=3))
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60);observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Result count differs')
    failures=[];summaries=[]
    for index,(case,actual) in enumerate(zip(cases,observed)):
        expected=reference(raw,manifest,case,actual);got={key:actual[key] for key in ('states','services')}
        if expected!=got:failures.append(dict(index=index,case=case,expected=expected,observed=got))
        summaries.append(dict(index=index,year=case.get('local',[None])[0],native=case.get('native',False),seeds=[s['seed'] for s in actual['states']]))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,cases=summaries,original_unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH,scope='Calendar/seed original x86, absent-TZ CRT environment contract, fixed/native clock outputs replayed; retains 1970..2038 year gate and wrapped seconds; not all timezone/error/environment paths')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Calendar seed differential: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
