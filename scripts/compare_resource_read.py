"""Source resource resolution/read against independent fixture payloads and precedence."""
import argparse,json,subprocess,hashlib
from pathlib import Path

def original_member_read(pe,data,name,position,count,flags,size):
    import struct
    from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE
    from unicorn import x86_const as x
    from compare_initialization import REGS,INITIAL
    uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x400000,0x22b0000);uc.mem_write(0x400000,pe.get_memory_mapped_image());uc.mem_map(0x70000000,0x10000);uc.mem_map(0x72000000,0x4000);uc.mem_map(0x20000000,0x10000)
    w=lambda a,v:uc.mem_write(a,struct.pack('<I',v));r=lambda a:struct.unpack('<I',uc.mem_read(a,4))[0]
    imports={}
    for descriptor in pe.DIRECTORY_ENTRY_IMPORT:
        for symbol in descriptor.imports:
            stub=0x20000000+len(imports)*16;imports[stub]=symbol.name.decode() if symbol.name else '';w(symbol.address,stub)
    for register,value in zip(REGS,INITIAL):uc.reg_write(getattr(x,'UC_X86_REG_'+register.upper()),value)
    uc.reg_write(x.UC_X86_REG_EFLAGS,514);w(0x7200000c,flags);w(0x72000018,0x72000100);uc.mem_write(0x72000100,name.encode()+b'\0');w(0x7200013c,13);w(0x72000140,size);uc.mem_write(0x72001000,bytes([0xa5])*4096)
    for i,value in enumerate([0xfffffffe,0x72000000,1,0,position,count,0x72001000]):w(INITIAL[4]+i*4,value)
    def hook(machine,pc,length,unused):
        if pc in imports:uc.emu_stop()
    uc.hook_add(UC_HOOK_CODE,hook);uc.reg_write(x.UC_X86_REG_EIP,0x422c00);cursor=0
    for _ in range(8):
        uc.emu_start(uc.reg_read(x.UC_X86_REG_EIP),0xfffffffe,count=100000);pc=uc.reg_read(x.UC_X86_REG_EIP)
        if pc==0xfffffffe:return bytes(uc.mem_read(0x72001000,4096)),uc.reg_read(x.UC_X86_REG_EAX)
        sp=uc.reg_read(x.UC_X86_REG_ESP);arg=lambda n:r(sp+4+n*4)
        if imports.get(pc)=='SetFilePointer':cursor=arg(1);value=cursor;cleanup=16
        elif imports.get(pc)=='ReadFile':
            chunk=data[cursor:cursor+arg(2)];uc.mem_write(arg(1),chunk);w(arg(3),len(chunk));cursor+=len(chunk);value=1;cleanup=20
        else:raise ValueError('Unexpected original reader API')
        uc.reg_write(x.UC_X86_REG_EAX,value);uc.reg_write(x.UC_X86_REG_EIP,r(sp));uc.reg_write(x.UC_X86_REG_ESP,sp+4+cleanup)
    raise ValueError('Original member reader budget')

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();import pefile;from evaluate_real_function import SOURCE_HASH
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source')
    pe=pefile.PE(data=raw);project=Path(__file__).resolve().parents[1];output=a.output.resolve()
    if project/'out' not in output.parents or output.exists():p.error('New output under project/out required')
    output.mkdir();cases=[];expected=[]
    def case(name,archives,files,reads,result,payload):
        root=output/f'fixture-{len(cases):03}';root.mkdir()
        for path,data in files.items():(root/path).write_bytes(data)
        cases.append(dict(root=str(root),name=name,archives=archives,reads=reads));expected.append((result,payload,reads))
    def archive(path,flags=1,offset=13,size=11):return dict(path=path,flags=flags,entries=[dict(name='TEST.BIN',offset=offset,size=size)])
    plain=b'abcdefghijk';padding=b'P'*13
    for flags in [0,1]:
        encoded=bytes(v^((b'TEST.BIN'[i%8]+i+3)&255) for i,v in enumerate(plain)) if flags==0 else plain
        for reads in [[11],[3,4,4,1],[0],[15]]:
            case('test.bin',[archive('one.pac',flags)],{'one.pac':padding+encoded},reads,1,plain)
    case('TEST.BIN',[archive('one.pac')],{'one.pac':padding+plain,'TEST.BIN':b'loose file'},[4,6],0,b'loose file')
    case('TEST.BIN',[archive('one.pac'),archive('two.pac')],{'one.pac':padding+plain,'two.pac':padding+b'REVERSEPACK'},[11],1,b'REVERSEPACK')
    case('TEST.BIN',[archive('one.pac'),archive('missing.pac')],{'one.pac':padding+plain},[],0xffffffff,None)
    case('not-there',[],{},[],0xffffffff,None)
    case('path\\test.bin',[archive('one.pac')],{'one.pac':padding+plain},[11],1,plain)
    run=subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60);observed=json.loads(run.stdout)
    failures=[]
    for i,(actual,(result,payload,reads)) in enumerate(zip(observed,expected)):
        problems=[]
        if actual['resolve']['registers'][0]!=result:problems.append('resolution result')
        position=0
        for item,count in zip(actual['reads'],reads):
            wanted=(len(payload)-position if count==0 and result==1 else count)
            start=position;data=payload[position:position+wanted];position+=len(data)
            expected_buffer=bytearray(data+bytes([0xa5])*(4096-len(data)))
            if cases[i]['archives'] and cases[i]['archives'][-1].get('flags',1)==0:
                # Preserve original partial-read quirk: decode targets absolute
                # member offsets from zero through position+read, including prefix/EOF.
                encoded=bytes(v^((b'TEST.BIN'[at%8]+at+3)&255) for at,v in enumerate(payload))
                expected_buffer=bytearray(encoded[start:position]+bytes([0xa5])*(4096-len(data)))
                for at in range(min(position,len(payload),0x2173)):
                    expected_buffer[at]^=(b'TEST.BIN'[at%8]+at+3)&255
            # Buffer is prefilled A5; no writes outside returned bytes are accepted.
            if cases[i]['archives'] and result==1:
                selected=cases[i]['archives'][-1];raw_file=(Path(cases[i]['root'])/selected['path']).read_bytes()
                x86_bytes,x86_count=original_member_read(pe,raw_file,'TEST.BIN',start,count,selected.get('flags',1),len(payload))
                if x86_bytes!=bytes(item['bytes']) or x86_count!=item['count']:problems.append('original x86 member reader')
            if bytes(item['bytes'])!=expected_buffer:problems.append('payload or bounds')
            if item['position']!=position or item['count']!=len(data):problems.append('source position/count')
        if len(actual['reads'])!=len(reads):problems.append('read count')
        if problems:failures.append(dict(index=i,problems=problems))
    report=dict(total=len(cases),passed=len(cases)-len(failures),failures=failures,scope='Own PAC/loose fixtures: source lookup, reverse precedence, failed reopen, XOR decode, partial reads/EOF and exact destination including original absolute-offset XOR quirk. Not asset decoding or game startup.')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"Source resource reads: {report['passed']}/{report['total']}")
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
