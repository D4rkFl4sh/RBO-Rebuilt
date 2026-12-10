"""Original audio worker terminal event path vs native AOT thread (no playback)."""
import argparse,json,subprocess,hashlib,struct
from pathlib import Path
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE
from unicorn import x86_const as x
from evaluate_real_function import SOURCE_HASH

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1]
    if project/'out' not in a.output.resolve().parents or a.output.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source')
    native=json.loads(subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve())],capture_output=True,text=True,check=True,timeout=10).stdout)
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32);uc.mem_map(0x400000,0x22b0000);uc.mem_write(0x400000,pe.get_memory_mapped_image());uc.mem_map(0x60000000,0x10000);uc.mem_map(0x72000000,0x1000);uc.mem_map(0x20000000,0x1000)
    w=lambda a,v:uc.mem_write(a,struct.pack('<I',v));r=lambda a:struct.unpack('<I',uc.mem_read(a,4))[0]
    imports={}
    for d in pe.DIRECTORY_ENTRY_IMPORT:
        for s in d.imports:
            if s.name and s.name.decode() in ['WaitForMultipleObjects','ExitThread']:
                stub=0x20000000+len(imports)*16;imports[stub]=s.name.decode();w(s.address,stub)
    w(0x72000220,0x72000400);w(0x72000224,3)
    for i in range(3):w(0x72000400+i*4,0x18000000+i)
    w(0x6000f000,0xffffffe0);w(0x6000f004,0x72000000);uc.reg_write(x.UC_X86_REG_ESP,0x6000f000);uc.reg_write(x.UC_X86_REG_EIP,0x417f20);uc.reg_write(x.UC_X86_REG_EFLAGS,514)
    def hook(machine,pc,size,unused):
        if pc in imports:uc.emu_stop()
    uc.hook_add(UC_HOOK_CODE,hook);calls=[];exit_code=None
    for _ in range(4):
        uc.emu_start(uc.reg_read(x.UC_X86_REG_EIP),0xffffffe0,count=1000);pc=uc.reg_read(x.UC_X86_REG_EIP);sp=uc.reg_read(x.UC_X86_REG_ESP);arg=lambda i:r(sp+4+4*i)
        if imports[pc]=='ExitThread':exit_code=arg(0);calls.append(dict(api='ExitThread',code=exit_code));break
        if (arg(0),arg(2),arg(3))!=(3,0,0xffffffff):raise ValueError('Unexpected native wait contract')
        handles=[r(arg(1)+4*i) for i in range(3)]
        if handles!=[0x18000000+i for i in range(3)]:raise ValueError('Unexpected handle identities')
        calls.append(dict(api='WaitForMultipleObjects',result=2));uc.reg_write(x.UC_X86_REG_EAX,2);uc.reg_write(x.UC_X86_REG_EIP,r(sp));uc.reg_write(x.UC_X86_REG_ESP,sp+20)
    status=r(0x720001f0);passed=native['exit_code']==exit_code==1 and native['status']==status==2 and native['wait_result']==0 and native['native_thread_id_nonzero']
    report=dict(passed=passed,original_exit=exit_code,original_status=status,native=native,reference_calls=calls,scope='Source worker terminal event only; native CreateThread/shared events/ExitThread result, no DirectSound streaming branches or playback')
    a.output.mkdir();(a.output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('Audio worker terminal path:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
