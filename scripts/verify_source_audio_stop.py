"""Compare full source Stop418490 with isolated x86 and observed native API replies.
The native buffer contains own silent PCM, one STOP notification, source worker.
Not the source streaming constructor, refill, codec or game audio fidelity.
"""
import argparse,hashlib,json,struct,subprocess
from pathlib import Path
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x
from compare_initialization import REGS
from evaluate_real_function import SOURCE_HASH

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('source','build','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('Use a new output under out')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source copy')
    exe=(a.build/'target/debug/rbo-bounded-init.exe').resolve()
    r=subprocess.run([str(exe),'--probe-source-audio-stop'],capture_output=True,text=True,timeout=20)
    out.mkdir();(out/'native-stdout.json').write_text(r.stdout,encoding='utf-8');(out/'native-stderr.txt').write_text(r.stderr,encoding='utf-8')
    if r.returncode:raise ValueError(r.stderr)
    native=json.loads(r.stdout)
    if native['mode']!='source-audio-stop-lifecycle':raise ValueError('Wrong diagnostic mode')
    pe=pefile.PE(data=raw);u=Uc(UC_ARCH_X86,UC_MODE_32);u.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for s in pe.sections:u.mem_write(0x400000+s.VirtualAddress,s.get_data())
    for address,size in [(0x70000000,0x10000),(0x72000000,0x1000),(0x76000000,0x1000),(0x20000000,0x1000)]:u.mem_map(address,size)
    registers=native['creation_registers'];initial_sp=registers[4]
    for name,value in zip(REGS,registers):u.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    u.reg_write(x.UC_X86_REG_ECX,0x72000000);u.reg_write(x.UC_X86_REG_ESP,initial_sp-4)
    u.reg_write(x.UC_X86_REG_EFLAGS,native['creation_flags'])
    w=lambda address,value:u.mem_write(address,struct.pack('<I',value))
    w(initial_sp-4,0xfffffff0);w(0xa80810,0x76000000);w(0x720001fc,0x76000004)
    w(0x76000004,0x76000500);w(0x76000548,0x20000030);w(0x720001f0,1)
    w(0x72000210,native['handle']);w(0x47a0fc,0x20000010);w(0x47a0f4,0x20000020)
    def hook(machine,pc,size,unused):
        if 0x20000000<=pc<0x20000100:machine.emu_stop()
    u.hook_add(UC_HOOK_CODE,hook)
    queries=iter(native['source_exit_codes']);calls=[];pc=0x418490
    for _ in range(len(native['source_exit_codes'])+3):
        u.emu_start(pc,0xfffffff0,count=10000);pc=u.reg_read(x.UC_X86_REG_EIP)
        if pc==0xfffffff0:break
        sp=u.reg_read(x.UC_X86_REG_ESP);arg=struct.unpack('<I',u.mem_read(sp+4,4))[0]
        if pc==0x20000030:
            if arg!=0x76000004:raise ValueError('Stop this mismatch')
            value=0;cleanup=4
        elif pc==0x20000010:
            if arg!=native['handle']:raise ValueError('ExitCode handle mismatch')
            destination=struct.unpack('<I',u.mem_read(sp+8,4))[0]
            w(destination,next(queries));value=1;cleanup=8
        elif pc==0x20000020:
            if arg!=native['handle']:raise ValueError('Close handle mismatch')
            value=1;cleanup=4
        else:raise ValueError(f'Unexpected call {pc:x}')
        calls.append(pc);pc=struct.unpack('<I',u.mem_read(sp,4))[0]
        u.reg_write(x.UC_X86_REG_EAX,value);u.reg_write(x.UC_X86_REG_ESP,sp+4+cleanup)
    regs=[u.reg_read(getattr(x,'UC_X86_REG_'+n.upper())) for n in REGS]
    flags=u.reg_read(x.UC_X86_REG_EFLAGS)
    checks={
        'source_full_Stop_return':u.reg_read(x.UC_X86_REG_EIP)==0xfffffff0,
        'all_registers':regs==native['close_registers'],
        'defined_flags':flags==native['close_flags'],
        'balanced_stack':regs[4]==initial_sp,
        'native_source_Stop':native['source_stop_calls']==1 and calls[0]==0x20000030,
        'poll_then_Close':calls[1:-1]==[0x20000010]*native['source_exit_queries'] and calls[-1]==0x20000020,
        'observed_native_exit':native['source_exit_codes'][-1]==1 and all(v==259 for v in native['source_exit_codes'][:-1]),
        'source_handle_cleared':native['source_handle_cleared'] and struct.unpack('<I',u.mem_read(0x72000210,4))[0]==0,
        'source_worker_status':native['status']==2 and native['exit_code']==1,
        'resident_CPU_preserved':native['resident_cpu_unchanged'],
        'audio_all_released':native['sound_release_counts']==[0,0,0],
        'no_game_start_claim':native['game_started'] is False,
    }
    report=dict(passed=all(checks.values()),checks=checks,reference_registers=regs,reference_flags=flags,scope=__doc__)
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('Source full audio Stop:',report['passed'])
    if not report['passed']:raise SystemExit(1)
if __name__=='__main__':main()
