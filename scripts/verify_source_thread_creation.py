"""Verify source CreateThread tail ABI against isolated x86 plus native worker/UI.

Own class and window fixtures; does not validate DirectSound streaming constructor.
"""
import argparse
import hashlib
import json
import struct
import subprocess
from pathlib import Path
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x
from compare_initialization import INITIAL,REGS
from evaluate_real_function import SOURCE_HASH


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('source','build','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('Use a new output under project/out')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source copy')
    exe=(a.build/'target/debug/rbo-bounded-init.exe').resolve()
    native=json.loads(subprocess.check_output([str(exe),'--probe-source-audio-create'],text=True,timeout=15))
    if native['mode']!='source-create-thread-shared-window':raise ValueError('Unexpected diagnostic mode')
    pe=pefile.PE(data=raw);u=Uc(UC_ARCH_X86,UC_MODE_32);u.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:u.mem_write(0x400000+section.VirtualAddress,section.get_data())
    for address in [0x70000000,0x72000000,0x20000000]:u.mem_map(address,0x10000 if address==0x70000000 else 0x1000)
    initial=INITIAL.copy();initial[6]=0x72000000
    for name,value in zip(REGS,initial):u.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    u.reg_write(x.UC_X86_REG_EFLAGS,0x202)
    u.mem_write(0x47a104,struct.pack('<I',0x20000000))
    def hook(machine,pc,size,unused):
        if pc==0x20000000:u.emu_stop()
    u.hook_add(UC_HOOK_CODE,hook);u.emu_start(0x4182d6,0x418351,count=1000)
    if u.reg_read(x.UC_X86_REG_EIP)!=0x20000000:raise ValueError('Expected original CreateThread call')
    sp=u.reg_read(x.UC_X86_REG_ESP);args=list(struct.unpack('<6I',u.mem_read(sp+4,24)))
    expected=[0,0,0x417f20,0x72000000,0,0x72000214]
    if args!=expected:raise ValueError('Source thread ABI changed')
    u.mem_write(args[5],struct.pack('<I',native['native_thread_id']))
    return_pc=struct.unpack('<I',u.mem_read(sp,4))[0]
    u.reg_write(x.UC_X86_REG_EAX,native['handle']);u.reg_write(x.UC_X86_REG_ESP,sp+28)
    u.emu_start(return_pc,0x418351,count=1000)
    registers=[u.reg_read(getattr(x,'UC_X86_REG_'+n.upper())) for n in REGS]
    flags=u.reg_read(x.UC_X86_REG_EFLAGS)
    checks={
        'six_argument_source_ABI':args==expected,
        'caller_registers_match':native['creation_registers']==registers,
        'defined_flags_match':((native['creation_flags']^flags)&~0x10)==0, # TEST EAX,EAX4182EF: AF undefined.
        'stdcall_stack_balanced':native['stack_balanced'] and registers[4]==INITIAL[4],
        'source_handle_published':struct.unpack('<I',u.mem_read(0x72000210,4))[0]==native['handle'],
        'native_worker_terminated':native['exit_code']==1 and native['status']==2,
        'shared_window_callbacks_and_CPU':native['callbacks']==40 and native['resident_cpu_unchanged'],
        'source_call_count':native['source_create_calls']==1 and native['native_thread_id_nonzero'],
    }
    # Independent x86 post-Stop tail. Reconstruct only its pre-existing stack
    # frame; the real buffer Stop/notification is outside this diagnostic.
    initial_sp = registers[4]
    for name,value in zip(REGS,registers):u.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    u.reg_write(x.UC_X86_REG_EFLAGS,native['creation_flags'])
    u.mem_write(0x47a0fc,struct.pack('<I',0x20000010))
    u.mem_write(0x47a0f4,struct.pack('<I',0x20000020))
    u.mem_write(initial_sp-16,struct.pack('<4I',registers[7],registers[6],registers[1],0xfffffff0))
    u.reg_write(x.UC_X86_REG_ESP,initial_sp-16)
    calls=[]
    def closing_hook(machine,pc,size,unused):
        if pc in (0x20000010,0x20000020):machine.emu_stop()
    u.hook_add(UC_HOOK_CODE,closing_hook)
    pc=0x4184d2
    for _ in range(3):
        u.emu_start(pc,0xfffffff0,count=1000)
        pc=u.reg_read(x.UC_X86_REG_EIP)
        if pc==0xfffffff0:break
        if pc not in (0x20000010,0x20000020):raise ValueError('Unexpected close-tail PC')
        sp=u.reg_read(x.UC_X86_REG_ESP)
        handle=struct.unpack('<I',u.mem_read(sp+4,4))[0]
        if handle!=native['handle']:raise ValueError('Wrong source close handle')
        if pc==0x20000010:
            destination=struct.unpack('<I',u.mem_read(sp+8,4))[0]
            u.mem_write(destination,struct.pack('<I',native['exit_code']));cleanup=8
        else:cleanup=4
        calls.append(pc)
        pc=struct.unpack('<I',u.mem_read(sp,4))[0]
        u.reg_write(x.UC_X86_REG_EAX,1);u.reg_write(x.UC_X86_REG_ESP,sp+4+cleanup)
    close_regs=[u.reg_read(getattr(x,'UC_X86_REG_'+n.upper())) for n in REGS]
    close_flags=u.reg_read(x.UC_X86_REG_EFLAGS)
    checks.update({
        'source_close_tail_ABI':calls==[0x20000010,0x20000020] and native['source_exit_queries']==1 and native['source_close_calls']==1,
        'source_close_registers':native['close_registers']==close_regs,
        'source_close_flags':native['close_flags']==close_flags,
        'source_close_clears_handle':native['source_handle_cleared'] and struct.unpack('<I',u.mem_read(0x72000210,4))[0]==0,
    })
    out.mkdir();(out/'native.json').write_text(json.dumps(native,indent=2)+'\n',encoding='utf-8')
    report=dict(passed=all(checks.values()),checks=checks,reference_flags=flags,native_flags=native['creation_flags'],undefined_mask=0x10,last_flag_writer=0x4182ef,scope=__doc__)
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('Source thread creation/shared window:',report['passed'])
    if not report['passed']:raise SystemExit(1)


if __name__=='__main__':main()
