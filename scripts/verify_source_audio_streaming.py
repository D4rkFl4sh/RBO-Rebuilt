"""Replay actual source worker417F20/refill417C50 to EOF against isolated x86.
Uses observed Windows replies and own muted PCM pattern, not game audio/PAC
or independent hardware timing. Source constructor has a separate ABI oracle.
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
    a=p.parse_args();out=a.output.resolve();project=Path(__file__).resolve().parents[1]
    if project/'out' not in out.parents or out.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source copy')
    r=subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve()),'--probe-source-audio-streaming'],capture_output=True,text=True,timeout=15)
    out.mkdir();(out/'native.json').write_text(r.stdout,encoding='utf-8');(out/'stderr.txt').write_text(r.stderr,encoding='utf-8')
    if r.returncode:raise ValueError(r.stderr)
    d=json.loads(r.stdout);trace=d['worker_traces'][0];initial=trace['initial']
    manifest=json.loads((a.build/'image/image-manifest.json').read_text(encoding='utf-8'));pe=pefile.PE(data=raw)
    u=Uc(UC_ARCH_X86,UC_MODE_32);u.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:u.mem_write(0x400000+section.VirtualAddress,section.get_data())
    for address,size in [(0x60000000,0x10000),(0x68000000,0x1000),(0x72000000,0x1000),(0x76000000,0x1000),
        (0x20000000,0x10000),(0x21000000,0xa000),(0x7b000000,0x200000)]:u.mem_map(address,size)
    w=lambda address,value:u.mem_write(address,struct.pack('<I',value))
    read=lambda address:struct.unpack('<I',u.mem_read(address,4))[0]
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():
        if i['slot']:w(i['slot'],i['stub'])
    u.mem_write(0x72000000,bytes(d['constructor_class']));u.mem_write(0x72000600,bytes(d['constructor_reader']))
    w(0x72000504,0x72000600);w(0x720001f0,1) # Main source Play sets state1 before first half event.
    buffer=read(0x7200021c);w(buffer,0x76000500)
    u.mem_write(0x76000500,b''.join(struct.pack('<I',0x21004000+i*16) for i in range(21)))
    for name,value in zip(REGS,initial['registers']):u.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    w(initial['registers'][4],0xffffffe0);w(initial['registers'][4]+4,0x72000000)
    u.reg_write(x.UC_X86_REG_EFLAGS,initial['flags']);u.reg_write(x.UC_X86_REG_FPCW,initial['control'])
    def hook(machine,pc,size,unused):
        if pc in imports:machine.emu_stop()
    u.hook_add(UC_HOOK_CODE,hook);pc=initial['pc'];rows=[];exit_code=None
    contracts={
        'WaitForMultipleObjects':('WaitForMultiple',4),
        'IDirectSoundBuffer::Lock':('LockSoundBuffer',8),
        'IDirectSoundBuffer::Unlock':('UnlockSoundBuffer',5),
        'ReadFile':('ReadFile',5),
        'SetFilePointer':('SeekFile',4),
        'ExitThread':('ExitThread',1),
    }
    for index,reply in enumerate(trace['calls']):
        u.emu_start(pc,0xffffffe0,count=300000);pc=u.reg_read(x.UC_X86_REG_EIP);api=imports.get(pc,{}).get('name')
        if api not in contracts:raise ValueError(f'Unexpected worker API {api} {pc:x}')
        name,count=contracts[api];request=reply['request']
        if list(request)!=[name]:raise ValueError(f'Worker API order mismatch {api}/{request.keys()}')
        v=request[name];sp=u.reg_read(x.UC_X86_REG_ESP);args=[read(sp+4+4*i) for i in range(count)]
        if 'object' in v and args[0]!=v['object']:raise ValueError('Worker COM this mismatch')
        if name=='WaitForMultiple':
            handles=[read(args[1]+4*i) for i in range(args[0])]
            if handles!=v['handles'] or args[2:]!=[int(v['wait_all']),v['milliseconds']]:raise ValueError('Wait ABI mismatch')
        elif name=='LockSoundBuffer':
            if args[1:3]!=[v['offset'],v['bytes']] or args[3:7]!=v['outputs'] or args[7]!=v['flags']:raise ValueError('Lock ABI mismatch')
        elif name=='UnlockSoundBuffer':
            if args[1:]!=[v['first'],len(v['first_bytes']),v['second'],len(v['second_bytes'])]:raise ValueError('Unlock ABI mismatch')
            if list(u.mem_read(args[1],args[2]))!=v['first_bytes']:raise ValueError('Worker PCM first-span mismatch')
            if args[4] and list(u.mem_read(args[3],args[4]))!=v['second_bytes']:raise ValueError('Worker PCM second-span mismatch')
        elif name=='ReadFile':
            if args!=[v['handle'],v['destination'],v['count'],v['read_count'],0]:raise ValueError('Worker ReadFile ABI mismatch')
        elif name=='SeekFile':
            if args!=[v['handle'],v['distance']&0xffffffff,v['high'],v['method']]:raise ValueError('Worker seek ABI mismatch')
        elif name=='ExitThread':
            if args!=[v['code']]:raise ValueError('Worker exit ABI mismatch')
            exit_code=args[0];rows.append(dict(index=index,api=api,args=args));break
        for patch in reply['writes']:u.mem_write(patch['address'],bytes(patch['bytes']))
        if reply['last_error'] is not None:w(initial['fs']+0x34,reply['last_error'])
        rows.append(dict(index=index,api=api,args=args))
        pc=read(sp);u.reg_write(x.UC_X86_REG_EAX,reply['value']);u.reg_write(x.UC_X86_REG_ESP,sp+4+count*4)
    fields=[[address,read(address)] for address,value in d['worker_fields']]
    checks={
        'all_worker_calls_consumed':len(rows)==len(trace['calls']),
        'source_exit':exit_code==trace['exit_code']==1 and trace['error'] is None,
        'worker_memory_fields':fields==d['worker_fields'],
        'source_EOF':read(0x720001f4)==0 and read(0x720001f0)==2,
        'raw_thread_CW':initial['control']==0x27f,
        'actual_native_PCM_start':d['initial_pcm_matches'],
        'actual_native_PCM_EOF_zero':d['final_pcm_zero'],
        'Lock_Unlock_pairs':d['locks']==d['unlocks'] and d['locks']>=7,
        'native_cleanup':d['cleanup']==[0,0,0] and d['cpu_restored'],
        'no_game_claim':d['game_started'] is False,
    }
    report=dict(passed=all(checks.values()),checks=checks,reference_fields=fields,calls=rows,scope=__doc__)
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('Source continuous audio worker:',report['passed'])
    if not report['passed']:raise SystemExit(1)
if __name__=='__main__':main()
