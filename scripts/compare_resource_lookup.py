"""Compare AOT PAC name lookup with original x86 and native ANSI mapping."""
import argparse,json,hashlib,struct,subprocess,ctypes
from pathlib import Path
import pefile
from unicorn import *
from unicorn import x86_const as x
from compare_initialization import REGS,INITIAL
from evaluate_real_function import SOURCE_HASH
BASE=0x72000000
STOP=0xfffffffe

def reference(pe,case,imports):
    uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x400000,0x22b0000);uc.mem_write(0x400000,pe.get_memory_mapped_image());uc.mem_map(0x70000000,0x10000);uc.mem_map(BASE,0x10000);uc.mem_map(0x30000000,0x800000);uc.mem_map(0x20000000,0x10000)
    w=lambda a,v:uc.mem_write(a,struct.pack('<I',v))
    r=lambda a:struct.unpack('<I',uc.mem_read(a,4))[0]
    def string(a):
        b=bytearray()
        while True:
            c=uc.mem_read(a+len(b),1)[0]
            if not c:return bytes(b)
            b.append(c)
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x.UC_X86_REG_EFLAGS,514)
    for item in imports.values():w(item['slot'],item['stub'])
    uc.mem_write(BASE,case['name'].encode('ascii')+b'\0')
    for index,e in enumerate(case['entries']):
        at=BASE+0x1000+index*68;uc.mem_write(at,e['name'].encode('ascii')+b'\0');w(at+60,e['offset']);w(at+64,e['size'])
    w(0xab222c,BASE+0x100);w(BASE+0x110,len(case['entries']));w(BASE+0x118,BASE+0x1000)
    for i,v in enumerate([STOP,0,BASE,BASE+0x200,BASE+0x204,BASE+0x208]):w(INITIAL[4]+i*4,v)
    for offset in [0x200,0x204,0x208]:w(BASE+offset,0xa5a5a5a5)
    def hook(uc,pc,size,_):
        if pc in imports:uc.emu_stop()
    uc.hook_add(UC_HOOK_CODE,hook);uc.reg_write(x.UC_X86_REG_EIP,0x423990);heap=0x30000000;services=[]
    native=ctypes.WinDLL('user32',use_last_error=True);native.CharUpperA.argtypes=[ctypes.c_void_p];native.CharUpperA.restype=ctypes.c_void_p
    for _ in range(16):
        uc.emu_start(uc.reg_read(x.UC_X86_REG_EIP),STOP,count=100000);pc=uc.reg_read(x.UC_X86_REG_EIP)
        if pc==STOP:break
        arg=lambda i:r(uc.reg_read(x.UC_X86_REG_ESP)+4+i*4);name=imports[pc]['name']
        if name=='GlobalAlloc':
            flags,size=arg(0),arg(1);value=heap;heap+=(max(size,1)+15)&~15;request={'GlobalAlloc':dict(flags=flags,size=size)};cleanup=8
        elif name=='CharUpperA':
            address=arg(0);data=string(address);buffer=ctypes.create_string_buffer(data);native.CharUpperA(buffer);uc.mem_write(address,buffer.raw);value=address;request={'UppercaseString':dict(address=address,bytes=list(data))};cleanup=4
        elif name=='GlobalFree':value=0;request={'ReleaseAllocation':dict(pointer=arg(0))};cleanup=4
        else:raise ValueError('Unexpected resource API '+name)
        services.append(dict(pc=pc,request=request,result=value));sp=uc.reg_read(x.UC_X86_REG_ESP);uc.reg_write(x.UC_X86_REG_EAX,value);uc.reg_write(x.UC_X86_REG_EIP,r(sp));uc.reg_write(x.UC_X86_REG_ESP,sp+4+cleanup)
    else:raise ValueError('Service budget exceeded')
    regs=[uc.reg_read(getattr(x,'UC_X86_REG_'+name.upper())) for name in REGS]
    return dict(registers=regs,flags=uc.reg_read(x.UC_X86_REG_EFLAGS),fixture=list(uc.mem_read(BASE,0x220)),stack=list(uc.mem_read(regs[4]-128,160)),services=services)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1]
    if project/'out' not in a.output.resolve().parents or a.output.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source')
    pe=pefile.PE(data=raw);manifest=json.loads((a.build/'image/image-manifest.json').read_text());imports={i['stub']:i for i in manifest['imports']}
    entries=[dict(name='TITLE.IMG',offset=100,size=20),dict(name='OTHER.IMG',offset=200,size=30),dict(name='TITLE.IMG',offset=300,size=40)]
    cases=[dict(name=name,entries=items) for name in ['Title.IMG','title.img','TITLE.IMG','data\\Title.IMG','a\\b\\Title.IMG','data/Title.IMG','missing.img','OTHER.IMG',''] for items in [[],entries,list(reversed(entries))]]
    got=json.loads(subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True).stdout)
    failures=[]
    for index,(case,actual) in enumerate(zip(cases,got)):
        expected=reference(pe,case,imports);observed=dict(registers=actual['report']['registers'],flags=actual['report']['flags'],fixture=actual['fixture'],stack=actual['stack'],services=actual['services'])
        differences={k:dict(expected=v,observed=observed[k]) for k,v in expected.items() if v!=observed[k]}
        if differences:failures.append(dict(index=index,case=case,differences=differences))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,scope='Original PAC member lookup with own metadata; native ANSI uppercase; not payload reading or full resource resolution')
    a.output.mkdir();(a.output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"Resource lookup: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
