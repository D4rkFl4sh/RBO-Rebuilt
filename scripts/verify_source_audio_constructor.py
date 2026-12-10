"""Replay source418080 against observed AOT/native replies with own silent PCM.
Validates constructor ABI/instructions and initial fills, not OS independence,
ongoing worker streaming, PAC codecs or audible/game fidelity.
"""
import argparse,hashlib,json,struct,subprocess
from pathlib import Path
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x
from compare_initialization import INITIAL,REGS
from evaluate_real_function import SOURCE_HASH

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('source','build','output'):p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--audio-fault',choices=['buffer','notify','positions','thread'])
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source copy')
    r=subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve()),'--probe-source-audio-constructor']+(['--probe-source-audio-fault',a.audio_fault] if a.audio_fault else []),capture_output=True,text=True,timeout=20)
    out.mkdir();(out/'native.json').write_text(r.stdout,encoding='utf-8');(out/'stderr.txt').write_text(r.stderr,encoding='utf-8')
    if r.returncode:raise ValueError(r.stderr)
    native=json.loads(r.stdout);manifest=json.loads((a.build/'image/image-manifest.json').read_text(encoding='utf-8'))
    pe=pefile.PE(data=raw);u=Uc(UC_ARCH_X86,UC_MODE_32);u.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for s in pe.sections:u.mem_write(0x400000+s.VirtualAddress,s.get_data())
    for address,size in [(0x70000000,0x10000),(0x72000000,0x1000),(0x76000000,0x1000),
        (0x20000000,0x10000),(0x21000000,0xa000),(0x7b000000,0x200000),(0x7ffde000,0x1000)]:u.mem_map(address,size)
    w=lambda a,v:u.mem_write(a,struct.pack('<I',v))
    read=lambda a:struct.unpack('<I',u.mem_read(a,4))[0]
    for vtable,stub,count in [(0x76000400,0x21003000,12),(0x76000500,0x21004000,21),(0x76000a00,0x21009000,4)]:
        u.mem_write(vtable,b''.join(struct.pack('<I',stub+i*16) for i in range(count)))
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():
        if i['slot']:w(i['slot'],i['stub'])
    w(0xa80810,0x76000000);w(0x76000000,0x76000400)
    for address,value in [(0x720001f4,0x72000500),(0x72000504,0x72000600),(0x72000608,0xf1000001),
        (0x72000618,176400),(0x7200063c,176400)]:w(address,value)
    u.mem_write(0x72000628,bytes([1,0,2,0,0x44,0xac,0,0,0x10,0xb1,2,0,4,0,16,0,0,0]))
    for name,value in zip(REGS,INITIAL):u.reg_write(getattr(x,'UC_X86_REG_'+name.upper()),value)
    u.reg_write(x.UC_X86_REG_ECX,0x72000000);u.reg_write(x.UC_X86_REG_ESP,INITIAL[4]-4)
    w(INITIAL[4]-4,0xfffffff0);u.reg_write(x.UC_X86_REG_EFLAGS,0x202);u.reg_write(x.UC_X86_REG_FPCW,0x37f)
    def hook(machine,pc,size,unused):
        if pc in imports:machine.emu_stop()
    u.hook_add(UC_HOOK_CODE,hook);pc=0x418080;rows=[]
    contracts={
        'IDirectSound8::CreateSoundBuffer':('CreateSecondarySoundBuffer',4),
        'IDirectSoundBuffer::QueryInterface':('QuerySoundNotify',3),
        'CreateEventA':('CreateEvent',4),
        'IDirectSoundNotify::SetNotificationPositions':('SetSoundNotifications',3),
        'IDirectSoundBuffer::SetCurrentPosition':('SetSoundPosition',2),
        'IDirectSoundBuffer::Lock':('LockSoundBuffer',8),
        'IDirectSoundBuffer::Unlock':('UnlockSoundBuffer',5),
        'ReadFile':('ReadFile',5),
        'CreateThread':('CreateAotThread',6),
        'IDirectSoundBuffer::SetVolume':('SetSoundVolume',2),
        'IDirectSoundBuffer::Release':('SoundBufferRelease',1),
        'IDirectSoundNotify::Release':('SoundNotifyRelease',1),
        'CloseHandle':('CloseHandle',1),
    }
    for index,reply in enumerate(native['host_replies']):
        u.emu_start(pc,0xfffffff0,count=200000);pc=u.reg_read(x.UC_X86_REG_EIP)
        api=imports.get(pc,{}).get('name')
        if api not in contracts:raise ValueError(f'Unexpected constructor API {api} at {pc:x}')
        name,count=contracts[api];request=reply['request']
        if list(request)!=[name]:raise ValueError(f'API order mismatch {api}/{request.keys()}')
        d=request[name];sp=u.reg_read(x.UC_X86_REG_ESP);args=[read(sp+4+4*i) for i in range(count)]
        if 'object' in d and args[0]!=d['object']:raise ValueError('COM this mismatch')
        if name=='CreateSecondarySoundBuffer':
            desc=bytes(u.mem_read(args[1],36));words=struct.unpack('<9I',desc)
            if words[:4]!=(36,d.get('flags',0x101e8),d['pcm']['bytes'],0) or words[5:]!=(0,0,0,0) or args[2]!=d['destination'] or args[3]!=0:raise ValueError('Descriptor ABI mismatch')
            if list(u.mem_read(words[4],18))!=d['pcm']['format']:raise ValueError('PCM mismatch')
        elif name=='QuerySoundNotify':
            if bytes(u.mem_read(args[1],16))!=bytes.fromhex('830721b0cd89d011af0800a0c925cd16') or args[2]!=d['destination']:raise ValueError('Notify ABI mismatch')
        elif name=='CreateEvent':
            if args!=[0,0,0,0] or d!={'manual_reset':False,'initial_state':False,'name':None}:raise ValueError('Event ABI mismatch')
        elif name=='SetSoundNotifications':
            positions=[list(struct.unpack('<2I',u.mem_read(args[2]+8*i,8))) for i in range(args[1])]
            if positions!=d['positions'] or args[1]!=3:raise ValueError('Notification ABI mismatch')
        elif name=='SetSoundPosition':
            if args[1]!=d['offset']:raise ValueError('Position ABI mismatch')
        elif name=='LockSoundBuffer':
            if args[1:3]!=[d['offset'],d['bytes']] or args[3:7]!=d['outputs'] or args[7]!=d['flags']:raise ValueError('Lock ABI mismatch')
        elif name=='UnlockSoundBuffer':
            if args[1:]!=[d['first'],len(d['first_bytes']),d['second'],len(d['second_bytes'])]:raise ValueError('Unlock ABI mismatch')
            if list(u.mem_read(args[1],args[2]))!=d['first_bytes']:raise ValueError('Unlock first PCM bytes mismatch')
            if args[4] and list(u.mem_read(args[3],args[4]))!=d['second_bytes']:raise ValueError('Unlock second PCM bytes mismatch')
        elif name=='ReadFile':
            if args!=[d['handle'],d['destination'],d['count'],d['read_count'],0]:raise ValueError('ReadFile ABI mismatch')
        elif name=='CreateAotThread':
            if args!=[0,0,d['entry'],d['parameter'],0,d['id_address']]:raise ValueError('CreateThread ABI mismatch')
        elif name=='CloseHandle':
            if args!=[d['handle']]:raise ValueError('CloseHandle ABI mismatch')
        elif name=='SetSoundVolume':
            if args[1]!=(d['volume']&0xffffffff):raise ValueError('Volume ABI mismatch')
        for patch in reply['writes']:u.mem_write(patch['address'],bytes(patch['bytes']))
        if reply['last_error'] is not None:w(0x7ffde034,reply['last_error'])
        rows.append(dict(index=index,api=api,args=args))
        pc=read(sp);u.reg_write(x.UC_X86_REG_EAX,reply['value']);u.reg_write(x.UC_X86_REG_ESP,sp+4+count*4)
    u.emu_start(pc,0xfffffff0,count=10000)
    regs=[u.reg_read(getattr(x,'UC_X86_REG_'+n.upper())) for n in REGS];flags=u.reg_read(x.UC_X86_REG_EFLAGS)
    checks={
        'source_return':u.reg_read(x.UC_X86_REG_EIP)==0xfffffff0 and regs[0]==native['constructor_result']==(0 if a.audio_fault else 1),
        'all_registers':regs==native['constructor_registers'],
        'defined_flags':flags==native['constructor_flags'],
        'balanced_stack':regs[4]==INITIAL[4],
        'source_class_bytes':list(u.mem_read(0x72000000,0x230))==native['constructor_class'],
        'source_reader_bytes':list(u.mem_read(0x72000600,0x44))==native['constructor_reader'],
        'initial_fills_or_failure':(native['injected']==1 and native['fields_cleared'] and native['mapped_bytes_restored']) if a.audio_fault else (native['locks']==native['unlocks']==2 and native['file_position']==58800),
        'source_cleanup':(native['cleanup']==[0] and all(v==0 for v in native['release_results'])) if a.audio_fault else (native['final_status']==2 and native['cleanup']==[0,0,0] and native['closed_threads']==1),
        'resident_CPU_restored':native['cpu_restored'],
        'no_game_claim':native['game_started'] is False,
    }
    report=dict(passed=all(checks.values()),checks=checks,reference_registers=regs,reference_flags=flags,source_calls=rows,scope=__doc__,diagnostic_fault=a.audio_fault)
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('Source audio constructor:',report['passed'])
    if not report['passed']:raise SystemExit(1)
if __name__=='__main__':main()
