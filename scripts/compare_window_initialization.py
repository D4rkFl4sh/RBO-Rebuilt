"""Replay native callback trees through isolated original x86 and compare AOT effects.

Windows return values and callback arguments come from the native run. This checks
translation/ABI/reentry against original instructions, not independent OS parity.
"""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import shutil
import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_READ, x86_const as x86
from compare_initialization import REGS, INITIAL
from evaluate_real_function import SOURCE_HASH
from seed_storage import prune_identical_ranking_copies


def trace_write_bytes(write):
    if write.get('encoding') is None:return bytes(write['bytes'])
    if write['encoding']!='rle32' or not 0<write['decoded_bytes']<=8*1024*1024:raise ValueError('Invalid bounded graphics trace encoding')
    data=bytearray()
    for count,value in write['runs']:
        if not isinstance(count,int) or count<=0 or not 0<=value<=0xffffffff or len(data)+count*4>write['decoded_bytes']:raise ValueError('Invalid graphics trace run')
        data.extend(struct.pack('<I',value)*count)
    if len(data)!=write['decoded_bytes'] or hashlib.sha256(data).hexdigest()!=write['sha256']:raise ValueError('Graphics trace bytes fail identity check')
    return bytes(data)

def reference(raw,manifest,native,command,dirty,stop,stop_on_released_read=False,compatibility_destroyed_context=False,skip_legacy_notice=False,graphics_reference=None):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    # Match the documented bounded Machine initial FPU state. Unicorn starts
    # with CW=0 rather than the masked reset state; do not inherit that default.
    uc.reg_write(x86.UC_X86_REG_FPCW,0x037f)
    uc.reg_write(x86.UC_X86_REG_FPTAG,0xffff)
    uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    for base,size in ((0x70000000,0x10000),(0x71000000,0x1000),(0x30000000,0x2000000),(0x20000000,0x10000),(0x7ffde000,0x1000),(0x21000000,0x9000),(0x76000000,0x1000),(0x72000000,0x1000)):uc.mem_map(base,size)
    uc.mem_write(0x76000900,b''.join(struct.pack('<I',0x21008000+slot*16) for slot in range(49)))
    uc.mem_write(0x76000800,b''.join(struct.pack('<I',0x21007000+slot*16) for slot in range(9)))
    uc.mem_write(0x76000700,b''.join(struct.pack('<I',0x21006000+slot*16) for slot in range(49)))
    uc.mem_write(0x76000600,b''.join(struct.pack('<I',0x21005000+slot*16) for slot in range(8)))
    uc.mem_write(0x76000100,b''.join(struct.pack('<I',0x21000000+slot*16) for slot in range(30)))
    uc.mem_write(0x76000500,b''.join(struct.pack('<I',0x21004000+slot*16) for slot in range(21)))
    uc.mem_write(0x76000400,b''.join(struct.pack('<I',0x21003000+slot*16) for slot in range(11)))
    uc.mem_write(0x76000200,b''.join(struct.pack('<I',0x21001000+slot*16) for slot in range(11)))
    uc.mem_write(0x76000300,b''.join(struct.pack('<I',0x21002000+slot*16) for slot in range(32)))
    # Real protected-mode FS descriptor, not an instruction patch/zero-page alias.
    base=0x7ffde000;limit=0xfff
    descriptor=(limit&0xffff)|((base&0xffffff)<<16)|(0xf3<<40)|(0x4<<52)|(((base>>24)&255)<<56)
    uc.mem_write(0x72000010,struct.pack('<Q',descriptor))
    flat=0xffff|(0x93<<40)|(0xf<<48)|(0xc<<52)
    uc.mem_write(0x72000008,struct.pack('<Q',flat))
    uc.reg_write(x86.UC_X86_REG_GDTR,(0,0x72000000,0x17,0))
    for segment in (x86.UC_X86_REG_DS,x86.UC_X86_REG_ES,x86.UC_X86_REG_SS):uc.reg_write(segment,8)
    uc.reg_write(x86.UC_X86_REG_FS,0x13)
    for offset,value in ((0,0xffffffff),(4,0x70010000),(8,0x70000000),(0x18,0x7ffde000)):
        uc.mem_write(0x7ffde000+offset,struct.pack('<I',value))
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():
        if i['slot']:uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    uc.mem_write(0x71000000,command.encode('ascii')+b'\0')
    uc.mem_write(INITIAL[4],struct.pack('<5I',0xfffffffe,1,0,0x71000000,1))
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    if dirty:
        uc.mem_write(0x26ab1d4,b'\xa5'*8000);uc.mem_write(0x26ab01c,b'\xa5'*4)
        if stop in (0x439b8e,0x439b93,0x439b9d,0x439bce,0x439bee,0x439bf8,0x439c18,0x439c36,0x439c4a,0x4389e7,0x436ecd,0x415f57,0x415f78,0x436ef7,0x436f06,0x436f13,0x436f1d,0x436f2f,0x436f5e,0x41611d,0x436fd3,0x439c52,0x438b24,0x439c5f,0x4388b5,0x417199,0x417190,0x41719e,0x4171c2,0x417165,0x45cbcf,0x4388c0,0x4388e4,0x43898c,0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):
            for address in (0xd7d0d8,0xd7d0fc,0xae36e0,0xae36d8):uc.mem_write(address,b'\xa5'*4)
        if stop in (0x439b93,0x439b9d,0x439bce,0x439bee,0x439bf8,0x439c18,0x439c36,0x439c4a,0x4389e7,0x436ecd,0x415f57,0x415f78,0x436ef7,0x436f06,0x436f13,0x436f1d,0x436f2f,0x436f5e,0x41611d,0x436fd3,0x439c52,0x438b24,0x439c5f,0x4388b5,0x417199,0x417190,0x41719e,0x4171c2,0x417165,0x45cbcf,0x4388c0,0x4388e4,0x43898c,0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):uc.mem_write(0xae2ed8,b'\xa5'*48)
        if stop in (0x439b9d,0x439bce,0x439bee,0x439bf8,0x439c18,0x439c36,0x439c4a,0x4389e7,0x436ecd,0x415f57,0x415f78,0x436ef7,0x436f06,0x436f13,0x436f1d,0x436f2f,0x436f5e,0x41611d,0x436fd3,0x439c52,0x438b24,0x439c5f,0x4388b5,0x417199,0x417190,0x41719e,0x4171c2,0x417165,0x45cbcf,0x4388c0,0x4388e4,0x43898c,0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):uc.mem_write(0x4940b0,b'\xa5'*72)
        if stop in (0x439bce,0x439bee,0x439bf8,0x439c18,0x439c36,0x439c4a,0x4389e7,0x436ecd,0x415f57,0x415f78,0x436ef7,0x436f06,0x436f13,0x436f1d,0x436f2f,0x436f5e,0x41611d,0x436fd3,0x439c52,0x438b24,0x439c5f,0x4388b5,0x417199,0x417190,0x41719e,0x4171c2,0x417165,0x45cbcf,0x4388c0,0x4388e4,0x43898c,0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):uc.mem_write(0xa334cc,b'\xa5'*8)
    if dirty and stop in (0x4388c0,0x4388e4,0x43898c,0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):
        for address in [0x2690920,0x2686ce0]:uc.mem_write(address,b'\xa5'*40000)
    if dirty and stop in (0x438993,0x424210,0x4249c6,0x4249dd,0x424c06,0x4252b4,0x4252ea,0x428aa0,0x428b61,0x428b21,0x4252f0,0x424cdf,0x4389cf,0x439c6c,0x439c79,0x439c97,0x430f24,0x439c9c,0x40dad5,0x412f57,0x413241,0x41327d,0x413282,0x41333d,0x40db06,0x40db24,0x40dba3,0x40dba8,0x41373d,0x41379d,0x40dbc6,0x40dbdd,0x40dc30,0x40dc84,0x40de10,0x40dcba,0x40dccb,0x40dd8f,0x40ddb8,0x40f427,0x40dde9,0x439d10,0x439d42,0x46afdd,0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b):
        uc.mem_write(0xac6d68,b'\xa5'*0x1adb0);uc.mem_write(0xab2248,b'\xa5'*4)
    heap=0x30000000;allocations=[];released=[];services=[];records=native['callback_trace']
    released_reads=[]
    compatibility_exits=[]
    ordered_calls=iter(sorted(native['host_replies'],key=lambda r:r['call_id'])) if native.get('host_replies') and 'call_id' in native['host_replies'][0] else None
    def reg(name):return uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper()))
    def setreg(name,value):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    def read32(address):return struct.unpack('<I',uc.mem_read(address,4))[0]
    def cstring(address):
        out=[]
        for offset in range(4096):
            byte=uc.mem_read(address+offset,1)[0]
            if byte==0:return out
            out.append(byte)
        raise ValueError('Unterminated string')
    def children(index,owner=None,call_id=None):
        depth=records[index]['depth'] if index is not None else -1
        start=index+1 if index is not None else 0
        for child in range(start,len(records)):
            if records[child]['depth']<=depth:break
            if records[child]['depth']==depth+1 and (owner is None or records[child].get('owner_service',owner)==owner) and (call_id is None or records[child]['owner_call']==call_id):yield child
    def callback(index):
        record=records[index];saved=[reg(name) for name in REGS];flags=reg('eflags');pc=reg('eip')
        sp=saved[4]-20;uc.mem_write(sp,struct.pack('<5I',0xfffffff0,*record['args']));setreg('esp',sp);setreg('eip',0x46dd70)
        execute(0xfffffff0,index)
        if reg('eax')!=record['value'] or reg('esp')!=saved[4]:raise ValueError('Callback return or stdcall stack differs')
        for name,value in zip(REGS,saved):setreg(name,value)
        setreg('eflags',flags);setreg('eip',pc)
    def input_callback(record):
        saved=[reg(name) for name in REGS];flags=reg('eflags');pc=reg('eip');address=record['args'][0]
        uc.mem_map(address,4096);uc.mem_write(address,bytes(record['instance']))
        sp=saved[4]-12;uc.mem_write(sp,struct.pack('<3I',0xfffffff0,*record['args']));setreg('esp',sp);setreg('eip',record['target'])
        execute(0xfffffff0)
        if reg('eax')!=record['value'] or reg('esp')!=saved[4]:raise ValueError('Input callback return/frame differs')
        uc.mem_unmap(address,4096)
        for name,value in zip(REGS,saved):setreg(name,value)
        setreg('eflags',flags);setreg('eip',pc)
    def graphics_device_callback(record):
        saved=[reg(name) for name in REGS];flags=reg('eflags');pc=reg('eip')
        for value in record['buffers']:
            uc.mem_map(value['address'],4096);uc.mem_write(value['address'],bytes(value['bytes']))
        sp=saved[4]-20;uc.mem_write(sp,struct.pack('<5I',0xfffffff0,*record['args']));setreg('esp',sp);setreg('eip',record['target'])
        execute(0xfffffff0)
        if reg('eax')!=record['value'] or reg('esp')!=saved[4]:raise ValueError('Direct3D callback return/frame differs')
        for value in record['buffers']:uc.mem_unmap(value['address'],4096)
        for name,value in zip(REGS,saved):setreg(name,value)
        setreg('eflags',flags);setreg('eip',pc)
    def finish(value,cleanup):
        sp=reg('esp');setreg('eax',value);setreg('eip',read32(sp));setreg('esp',sp+4+cleanup)
    def hook(machine,address,size,unused):
        if address==0x412f33 and native.get('camera_setup') is not None:
            # Unicorn omits precision exceptions in the trig loop. Restore its
            # independently measured status before later camera arithmetic,
            # never from the AOT output. Require all table bytes to agree first.
            if graphics_reference is None:raise ValueError('Camera prefix requires independent graphics numeric reference')
            fixture=subprocess.run([str(graphics_reference.resolve()),str(read32(0x47a2b8))],capture_output=True,check=True,timeout=10).stdout
            if len(fixture)!=12*4324:raise ValueError('Wrong graphics fixture length')
            values=fixture[8*4324:9*4324]
            tables=[bytearray(b''.join(values[i*12+j*4:i*12+j*4+4] for i in range(360))) for j in range(3)]
            tables[0][180*4:181*4]=bytes(4);tables[1][90*4:91*4]=bytes(4)
            if any(bytes(t)!=bytes(uc.mem_read(a,1440)) for t,a in zip(tables,[0xa3bcb0,0xa3cb60,0xa37a94])):raise ValueError('Independent trig tables differ before camera setup')
            cw,sw=struct.unpack('<HH',values[-4:])
            if uc.reg_read(x86.UC_X86_REG_FPCW)!=cw:raise ValueError('Unexpected graphics FPU control')
            uc.reg_write(x86.UC_X86_REG_FPSW,sw)
        if compatibility_destroyed_context and address==0x428d2c:
            index=read32(0xae1d40)
            if index>=50:raise ValueError('Invalid context index at approved adjustment')
            state=read32(0xac6d68+index*0x898)
            if state not in (0,1):raise ValueError('Invalid context state at approved adjustment')
            if state==0:
                uc.mem_write(reg('esi'),struct.pack('<I',1));compatibility_exits.append(index)
        if address in imports or address in (0x46fe13,0x46fde4,0x46fe25):uc.emu_stop()
    uc.hook_add(UC_HOOK_CODE,hook)
    if stop_on_released_read:
        def observe_read(machine,access,address,size,value,unused):
            for pointer,count in allocations:
                if pointer in released and address < pointer+max(count,1) and pointer < address+size:
                    released_reads.append(dict(pc=reg('eip'),address=address,size=size,
                                               allocation=pointer,allocation_size=count))
                    uc.emu_stop()
                    break
        uc.hook_add(UC_HOOK_MEM_READ,observe_read)
    texture_span=[0]
    def execute(stop,record_index=None):
        nonlocal heap
        for _ in range(10000):
            pc=reg('eip')
            if pc==stop:return
            if pc not in imports and pc not in (0x46fe13,0x46fde4,0x46fe25):
                uc.emu_start(pc,stop,count=128000000 if stop in (0x439df8,0x43971b) else 8000000 if stop in (0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b) else 2000000);pc=reg('eip')
                if released_reads:return
                if pc==stop:return
                if pc not in imports and pc not in (0x46fe13,0x46fde4,0x46fe25):raise ValueError('Reference failed to reach service/stop')
            arg=lambda n:read32(reg('esp')+4+n*4)
            if pc in (0x46fe13,0x46fe25):
                count=arg(0);value=heap;heap+=(max(count,1)+15)&~15;allocations.append([value,count]);finish(value,0);continue
            if pc==0x46fde4:
                pointer=arg(0)
                if pointer and (pointer in released or not any(p==pointer for p,_ in allocations)):raise ValueError('Invalid bounded release')
                if pointer:released.append(pointer)
                service=dict(pc=pc,request={'ReleaseAllocation':dict(pointer=pointer)},result=reg('eax'))
                if service!=native['services'][len(services)]:raise ValueError('Own release contract differs')
                services.append(service);finish(reg('eax'),0);continue
            name=imports[pc]['name']
            if name is None and imports[pc]['library'].upper()=='DSOUND.DLL' and imports[pc]['ordinal']==11:name='DirectSoundCreate8'
            if name=='GlobalAlloc':
                flags=arg(0);size=arg(1)
                if flags & ~0x40:raise ValueError('Unverified GlobalAlloc flags')
                value=heap;heap+=(max(size,1)+15)&~15;allocations.append([value,size])
                service=dict(pc=pc,request={'GlobalAlloc':dict(flags=flags,size=size)},result=value)
                if service!=native['services'][len(services)]:raise ValueError('Fixed guest allocation differs')
                services.append(service);finish(value,8);continue
            if name=='GlobalFree':
                pointer=arg(0)
                if pointer and (pointer in released or not any(p==pointer for p,_ in allocations)):raise ValueError('Invalid fixed guest free')
                if pointer:released.append(pointer)
                service=dict(pc=pc,request={'ReleaseAllocation':dict(pointer=pointer)},result=0)
                if service!=native['services'][len(services)]:raise ValueError('Fixed guest free differs')
                services.append(service);finish(0,4);continue
            if name=='SkipLegacyNotice':
                if not skip_legacy_notice:raise ValueError('Explicit approved notice omission required')
                request={'SkipLegacyNotice':dict(window=arg(0),module=arg(1))};cleanup=0
            elif name=='FormatTitleBackground':
                fmt=bytes(cstring(arg(1)))
                if fmt==b'.\\Data\\CG\\Title\\Title_Bg\\title_bg%03d.img':kind='FormatTitleBackground'
                elif fmt==b'.\\Data\\CG\\Title\\Boot\\caution%02d.Img':kind='FormatIntroCaution'
                else:raise ValueError('Unexpected title/intro format')
                request={kind:dict(destination=arg(0),index=arg(2))};cleanup=0
            elif name=='SetFilePointer':
                high=arg(2);low=arg(1)
                distance=(low if low<0x80000000 else low-0x100000000) if high==0 else ((read32(high) if read32(high)<0x80000000 else read32(high)-0x100000000)<<32)|low
                request={'SeekFile':dict(handle=arg(0),distance=distance,high=high,method=arg(3))};cleanup=16
            elif name=='CharUpperA':request={'UppercaseString':dict(address=arg(0),bytes=cstring(arg(0)))};cleanup=4
            elif name=='LoadIconA':request={'LoadIcon':dict(module=arg(0),id=arg(1))};cleanup=8
            elif name=='LoadCursorA':request={'LoadCursor':dict(module=arg(0),id=arg(1))};cleanup=8
            elif name=='GetStockObject':request={'GetStockObject':dict(index=arg(0))};cleanup=4
            elif name=='RegisterClassA':
                fields=struct.unpack('<10I',uc.mem_read(arg(0),40))
                if fields[8]!=0:raise ValueError('Reference menu outside profile')
                request={'RegisterClass':{'class':dict(zip(('style','procedure','class_extra','window_extra','module','icon','cursor','brush'),fields[:8]),name=cstring(fields[9]))}};cleanup=4
            elif name=='CreateWindowExA':
                a=[arg(i) for i in range(12)]
                signed=lambda value:struct.unpack('<i',struct.pack('<I',value))[0]
                window=dict(extended_style=a[0],class_=cstring(a[1]),title=cstring(a[2]),style=a[3],x=signed(a[4]),y=signed(a[5]),width=signed(a[6]),height=signed(a[7]),parent=a[8],menu=a[9],module=a[10],parameter=a[11]);window['class']=window.pop('class_')
                request={'CreateWindow':{'window':window}};cleanup=48
            elif name in ('ShowWindow','UpdateWindow','SetFocus'):
                request={name:dict(window=arg(0))};cleanup=4
                if name=='ShowWindow':request[name]['command']=signed(arg(1));cleanup=8
            elif name in ('ImmGetContext','ImmGetDefaultIMEWnd','DestroyWindow'):
                request={name:dict(window=arg(0))};cleanup=4
            elif name=='ImmSetOpenStatus':request={name:dict(context=arg(0),open=arg(1)!=0)};cleanup=8
            elif name in ('ImmAssociateContext','ImmReleaseContext'):request={name:dict(window=arg(0),context=arg(1))};cleanup=8
            elif name=='SendMessageA':
                if arg(1)!=0x80 or arg(2)>1:raise ValueError('Message outside icon contract')
                request={'SetWindowIcon':dict(window=arg(0),kind=arg(2),icon=arg(3))};cleanup=16
            elif name=='wsprintfA':
                fmt=bytes(cstring(arg(1)))
                if fmt==b'%s%s':request={'FormatTwoStrings':dict(destination=arg(0),first=cstring(arg(2)),second=cstring(arg(3)))}
                elif fmt==b'.\\Data\\Sound\\SE\\GameSystem\\%s.wav':request={'FormatSoundEffectPath':dict(destination=arg(0),stem=cstring(arg(2)))}
                else:raise ValueError('Unexpected format')
                cleanup=0
            elif name=='DirectSoundCreate8':
                if arg(0)!=0 or arg(2)!=0:raise ValueError('Unexpected DirectSound factory ABI')
                request={'DirectSoundCreate8':dict(destination=arg(1))};cleanup=12
            elif name=='IDirectSound8::CreateSoundBuffer':
                d=struct.unpack('<9I',uc.mem_read(arg(1),36))
                if arg(3)!=0 or d[0]!=36 or d[3]!=0 or d[5:]!=(0,0,0,0):raise ValueError('Unexpected sound descriptor')
                if d[1]==1 and d[2]==0 and d[4]==0:request={'CreatePrimarySoundBuffer':dict(object=arg(0),destination=arg(2))}
                elif d[1] in (0x101e8,0x180e0):
                    pcm=bytes(uc.mem_read(d[4],16))+b'\0\0'
                    if pcm[:2]!=b'\1\0':raise ValueError('Non PCM descriptor')
                    request={'CreateSecondarySoundBuffer':dict(object=arg(0),destination=arg(2),flags=d[1],pcm=dict(bytes=d[2],format=list(pcm)))}
                else:raise ValueError('Unexpected sound flags')
                cleanup=16
            elif name=='IDirectSoundBuffer::Lock':
                request={'LockSoundBuffer':dict(object=arg(0),offset=arg(1),bytes=arg(2),outputs=[arg(i) for i in range(3,7)],flags=arg(7))};cleanup=32
            elif name=='IDirectSoundBuffer::Unlock':
                request={'UnlockSoundBuffer':dict(object=arg(0),first=arg(1),second=arg(3),first_bytes=list(uc.mem_read(arg(1),arg(2))),second_bytes=list(uc.mem_read(arg(3),arg(4))) if arg(4) else [])};cleanup=20
            elif name=='IDirectSoundBuffer::Stop':request={'StopSoundBuffer':dict(object=arg(0))};cleanup=4
            elif name=='IDirectSoundBuffer::SetCurrentPosition':request={'SetSoundPosition':dict(object=arg(0),offset=arg(1))};cleanup=8
            elif name=='IDirectSoundBuffer::SetVolume':request={'SetSoundVolume':dict(object=arg(0),volume=signed(arg(1)))};cleanup=8
            elif name=='IDirectSoundBuffer::Play':
                if arg(1)!=0 or arg(2)!=0 or arg(3) not in (0,1):raise ValueError('Unexpected sound Play ABI')
                request={'PlaySoundBufferOnce' if arg(3)==0 else 'PlaySoundBuffer':dict(object=arg(0))};cleanup=16
            elif name=='IDirectSoundBuffer::Release':request={'SoundBufferRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectSound8::Release':request={'DirectSoundRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectSound8::SetCooperativeLevel':request={'SetSoundCooperativeLevel':dict(object=arg(0),window=arg(1),level=arg(2))};cleanup=12
            elif name=='DirectDrawCreateEx':
                if arg(0)!=0 or arg(3)!=0 or bytes(uc.mem_read(arg(2),16)).hex()!='c05ee6159c3bd211b92f00609797ea5b':raise ValueError('Unexpected DirectDraw creation contract')
                request={'DirectDrawCreate7':dict(destination=arg(1))};cleanup=16
            elif name in ('IDirect3DDevice7::BeginScene','IDirect3DDevice7::EndScene'):
                request={'Direct3DScene':dict(object=arg(0),begin=name.endswith('BeginScene'))};cleanup=4
            elif name=='IDirect3DDevice7::Clear':
                if arg(1)!=0 or arg(2)!=0 or arg(3) not in (1,3) or arg(5)!=0x3f800000 or arg(6)!=0:raise ValueError('Unreviewed source clear ABI')
                request={'Direct3DClear':dict(object=arg(0),flags=arg(3),color=arg(4))};cleanup=28
            elif name=='IDirect3DDevice7::DrawIndexedPrimitive':
                if (arg(1),arg(2),arg(4),arg(6),arg(7))!=(5,0x1c4,4,4,0) or bytes(uc.mem_read(arg(5),8))!=bytes([0,0,1,0,2,0,3,0]):raise ValueError('Unreviewed source indexed quad ABI')
                request={'Direct3DIndexedQuad':dict(object=arg(0),vertices=list(uc.mem_read(arg(3),128)))};cleanup=32
            elif name=='IDirect3DDevice7::SetRenderTarget':
                if arg(2)!=0:raise ValueError('Unknown source target flags')
                request={'Direct3DBindRenderTarget':dict(object=arg(0),surface=arg(1))};cleanup=12
            elif name=='IDirectDrawSurface7::Lock':
                if arg(1)!=0 or arg(3)!=0x4800 or arg(4)!=0 or read32(arg(2))!=124:raise ValueError('Unexpected full texture Lock ABI')
                request={'DrawSurfaceLock':dict(object=arg(0),destination=arg(2),flags=arg(3))};cleanup=20
            elif name=='IDirectDrawSurface7::Unlock':
                if arg(1)!=0 or not texture_span[0]:raise ValueError('Unexpected texture Unlock ABI/lifetime')
                request={'DrawSurfaceUnlock':dict(object=arg(0),sha256=hashlib.sha256(uc.mem_read(0x7c000000,texture_span[0])).hexdigest())};cleanup=8
            elif name=='IDirectDraw7::GetDisplayMode':
                request={'DirectDrawGetDisplayMode':dict(object=arg(0),destination=arg(1))};cleanup=8
            elif name=='IDirectDraw7::Release':request={'DirectDrawRelease':dict(object=arg(0))};cleanup=4
            elif name=='QueryPerformanceFrequency':request={'PerformanceFrequency':dict(destination=arg(0))};cleanup=4
            elif name=='QueryPerformanceCounter':request={'PerformanceCounter':dict(destination=arg(0))};cleanup=4
            elif name=='timeGetTime':request='TimeGetTime';cleanup=0
            elif name=='GetTickCount':request='TickCount';cleanup=0
            elif name=='GetModuleHandleA':
                if arg(0)!=0:raise ValueError('Only current module expected')
                request='GetCurrentModule';cleanup=4
            elif name=='DirectInput8Create':
                if arg(1)!=0x800 or arg(4)!=0 or bytes(uc.mem_read(arg(2),16)).hex()!='308079bf3a48a24daa995d64ed369700':raise ValueError('Unexpected DirectInput contract')
                request={'DirectInputCreate8':dict(module=arg(0),destination=arg(3))};cleanup=20
            elif name=='IDirectInput8A::GetDeviceStatus':request={'GetInputDeviceStatus':dict(object=arg(0),guid=list(uc.mem_read(arg(1),16)))};cleanup=8
            elif name=='IDirectInput8A::Release':request={'DirectInputRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectInput8A::EnumDevices':request={'EnumInputDevices':dict(object=arg(0),device_class=arg(1),callback=arg(2),context=arg(3),flags=arg(4))};cleanup=20
            elif name=='IDirectInputDevice8A::EnumObjects':
                if arg(3)!=3:raise ValueError('Only source axis enumeration expected')
                request={'EnumInputObjects':dict(object=arg(0),callback=arg(1),context=arg(2),flags=arg(3))};cleanup=16
            elif name=='IDirectInput8A::CreateDevice':
                if arg(3)!=0:raise ValueError('Unsupported aggregation')
                request={'DirectInputCreateDevice8':dict(object=arg(0),guid=list(uc.mem_read(arg(1),16)),destination=arg(2))};cleanup=16
            elif name=='IDirectInputDevice8A::Release':request={'DirectInputDeviceRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectInputDevice8A::Acquire':request={'AcquireInputDevice':dict(object=arg(0))};cleanup=4
            elif name=='IDirectInputDevice8A::Unacquire':request={'UnacquireInputDevice':dict(object=arg(0))};cleanup=4
            elif name=='IDirectInputDevice8A::Poll':request={'PollInputDevice':dict(object=arg(0))};cleanup=4
            elif name=='IDirectInputDevice8A::GetDeviceState':request={'GetInputDeviceState':dict(object=arg(0),destination=arg(2),initial=list(uc.mem_read(arg(2),arg(1))))};cleanup=12
            elif name=='IDirectInputDevice8A::SetProperty':
                if arg(1)==4:
                    size,header,object_id,how,minimum,maximum=struct.unpack('<4I2i',uc.mem_read(arg(2),24))
                    if (size,header,how)!=(24,16,2):raise ValueError('Unknown axis property layout')
                    request={'SetInputAxisRange':dict(object=arg(0),object_id=object_id,minimum=minimum,maximum=maximum)};cleanup=12
                elif arg(1)!=1 or bytes(uc.mem_read(arg(2),16))!=struct.pack('<4I',20,16,0,0):raise ValueError('Unknown input property')
                if arg(1)==1:request={'SetInputBufferSize':dict(object=arg(0),count=read32(arg(2)+16))};cleanup=12
            elif name=='IDirectInputDevice8A::SetCooperativeLevel':request={'SetInputCooperativeLevel':dict(object=arg(0),window=arg(1),flags=arg(2))};cleanup=12
            elif name=='IDirectInputDevice8A::SetDataFormat':
                size,object_size,flags,data_size,count,pointer=struct.unpack('<6I',uc.mem_read(arg(1),24))
                if size!=24 or object_size!=16 or count>1024:raise ValueError('Invalid input format layout')
                objects=[]
                for index in range(count):
                    guid,offset,kind,oflags=struct.unpack('<4I',uc.mem_read(pointer+16*index,16))
                    objects.append(dict(guid=list(uc.mem_read(guid,16)) if guid else None,offset=offset,kind=kind,flags=oflags))
                request={'SetInputDataFormat':dict(object=arg(0),flags=flags,data_size=data_size,objects=objects)};cleanup=8

            elif name in ('GetCursorPos','ScreenToClient','ClientToScreen'):
                destination=arg(0) if name=='GetCursorPos' else arg(1)
                point=list(struct.unpack('<2i',uc.mem_read(destination,8)))
                request={'GetCursorPosition':dict(destination=destination,point=point)} if name=='GetCursorPos' else {('ClientPointToScreen' if name=='ClientToScreen' else 'ScreenPointToClient'):dict(window=arg(0),destination=destination,point=point)}
                cleanup=4 if name=='GetCursorPos' else 8
            elif name=='ShowCursor':request={'ShowCursor':dict(show=arg(0)!=0)};cleanup=4
            elif name=='CoInitialize':
                if arg(0)!=0:raise ValueError('CoInitialize reserved pointer not NULL')
                request='CoInitialize';cleanup=4
            elif name=='CoUninitialize':request='CoUninitialize';cleanup=0
            elif name=='PostQuitMessage':request={'PostQuitMessage':dict(code=struct.unpack('<i',struct.pack('<I',arg(0)))[0])};cleanup=4
            elif name=='IDirectDraw7::GetDeviceIdentifier':request={'DirectDrawGetDeviceIdentifier':dict(object=arg(0),destination=arg(1),flags=arg(2))};cleanup=12
            elif name=='IDirectDraw7::EnumDisplayModes':
                if [arg(i) for i in (1,2,3)]!=[0,0,0] or arg(4)!=0x4151b0:raise ValueError('Unexpected display enumeration ABI')
                request={'DirectDrawEnumDisplayModes':dict(object=arg(0),callback=arg(4),context=arg(3))};cleanup=20
            elif name=='IDirectDraw7::SetCooperativeLevel':request={'DirectDrawSetCooperativeLevel':dict(object=arg(0),window=arg(1),flags=arg(2))};cleanup=12
            elif name=='SetRect':request={'SetRectangle':dict(destination=arg(0),coordinates=[arg(i) if arg(i)<0x80000000 else arg(i)-0x100000000 for i in range(1,5)])};cleanup=20
            elif name=='AdjustWindowRect':request={'AdjustRectangle':dict(destination=arg(0),coordinates=list(struct.unpack('<4i',uc.mem_read(arg(0),16))),style=arg(1),menu=bool(arg(2)))};cleanup=12
            elif name=='GetDesktopWindow':request='GetDesktopWindow';cleanup=0
            elif name=='GetWindowRect':request={'GetWindowRectangle':dict(window=arg(0),destination=arg(1))};cleanup=8
            elif name=='GetClientRect':request={'GetClientRectangle':dict(window=arg(0),destination=arg(1))};cleanup=8
            elif name=='SetWindowLongA':
                if arg(1)!=0xfffffff0:raise ValueError('Unknown window long index')
                request={'SetWindowStyle':dict(window=arg(0),style=arg(2))};cleanup=12
            elif name=='MoveWindow':request={'MoveOwnWindow':dict(window=arg(0),x=arg(1) if arg(1)<0x80000000 else arg(1)-0x100000000,y=arg(2) if arg(2)<0x80000000 else arg(2)-0x100000000,width=arg(3) if arg(3)<0x80000000 else arg(3)-0x100000000,height=arg(4) if arg(4)<0x80000000 else arg(4)-0x100000000,repaint=bool(arg(5)))};cleanup=24
            elif name=='SetWindowPos':
                if arg(1)!=0 or arg(4)!=0 or arg(5)!=0 or arg(6) not in (5,0x201):raise ValueError('Unverified startup positioning')
                request={'PositionOwnWindow':dict(window=arg(0),x=arg(2) if arg(2)<0x80000000 else arg(2)-0x100000000,y=arg(3) if arg(3)<0x80000000 else arg(3)-0x100000000,flags=arg(6))};cleanup=28
            elif name=='GetSystemMetrics':request={'GetScreenMetric':dict(index=arg(0))};cleanup=4
            elif name=='IDirectDraw7::QueryDirect3D7':
                if bytes(uc.mem_read(arg(1),16))!=bytes.fromhex('779e04f56148d211a40700a0c90629a8'):raise ValueError('Unexpected Direct3D IID')
                request={'QueryDirect3D7':dict(object=arg(0),destination=arg(2))};cleanup=12
            elif name=='IDirect3D7::Release':request={'Direct3DRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirect3D7::EnumZBufferFormats':request={'Direct3DEnumDepthFormats':dict(object=arg(0),guid=list(uc.mem_read(arg(1),16)),callback=arg(2),context=arg(3))};cleanup=16
            elif name=='IDirectDrawSurface7::AddAttachedSurface':request={'DrawSurfaceAttach':dict(object=arg(0),attachment=arg(1))};cleanup=8
            elif name=='IDirect3DDevice7::EnumTextureFormats':request={'Direct3DEnumTextureFormats':dict(object=arg(0),callback=arg(1),context=arg(2))};cleanup=12
            elif name=='IDirect3DDevice7::GetCaps':request={'Direct3DDeviceGetCaps':dict(object=arg(0),destination=arg(1))};cleanup=8
            elif name=='IDirect3DDevice7::SetTransform':request={'Direct3DSetTransform':dict(object=arg(0),state=arg(1),matrix=list(struct.unpack('<16I',uc.mem_read(arg(2),64))))};cleanup=12
            elif name=='IDirect3DDevice7::SetViewport':request={'Direct3DSetViewport':dict(object=arg(0),viewport=list(struct.unpack('<6I',uc.mem_read(arg(1),24))))};cleanup=8
            elif name=='IDirect3DDevice7::SetRenderState':
                request={'Direct3DDisableStencil':dict(object=arg(0))} if arg(1)==52 and arg(2)==0 else {'Direct3DRenderState':dict(object=arg(0),state=arg(1),value=arg(2))};cleanup=12
            elif name=='IDirect3DDevice7::SetTexture':
                if arg(1)!=0:raise ValueError('Unverified texture stage')
                request={'Direct3DClearTexture':dict(object=arg(0))} if arg(2)==0 else {'Direct3DBindTexture':dict(object=arg(0),texture=arg(2))};cleanup=12
            elif name=='IDirect3DDevice7::SetTextureStageState':request={'Direct3DTextureState':dict(object=arg(0),stage=arg(1),state=arg(2),value=arg(3))};cleanup=16
            elif name=='IDirect3D7::CreateDevice':request={'CreateDirect3DDevice':dict(object=arg(0),guid=list(uc.mem_read(arg(1),16)),surface=arg(2),destination=arg(3))};cleanup=16
            elif name=='IDirect3DDevice7::Release':request={'Direct3DDeviceRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirect3D7::EnumDevices':request={'Direct3DEnumDevices':dict(object=arg(0),callback=arg(1),context=arg(2))};cleanup=12
            elif name=='IDirectDraw7::CreateSurface':
                if arg(3)!=0:raise ValueError('Unexpected surface aggregation')
                request={'CreateDrawSurface':dict(object=arg(0),descriptor=list(uc.mem_read(arg(1),124)),destination=arg(2))};cleanup=16
            elif name=='IDirectDrawSurface7::GetSurfaceDesc':request={'DrawSurfaceGetDesc':dict(object=arg(0),destination=arg(1))};cleanup=8
            elif name=='IDirectDrawSurface7::Release':request={'DrawSurfaceRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectDrawSurface7::SetColorKey':request={'DrawSurfaceSetColorKey':dict(object=arg(0),flags=arg(1),key=[read32(arg(2)),read32(arg(2)+4)])};cleanup=12
            elif name=='IDirectDrawSurface7::Blt':
                if arg(1) and arg(2) and arg(3) and arg(4)==0 and arg(5)==0:
                    request={'DrawSurfacePresent':dict(object=arg(0),source=arg(2),destination_rect=list(struct.unpack('<4i',uc.mem_read(arg(1),16))),source_rect=list(struct.unpack('<4i',uc.mem_read(arg(3),16))))};cleanup=24
                else:
                    if [arg(1),arg(2),arg(3)]!=[0,0,0] or arg(4)!=0x400 or bytes(uc.mem_read(arg(5),100))!=(100).to_bytes(4,'little')+bytes(96):raise ValueError('Unverified black-fill arguments')
                    request={'DrawSurfaceClearBlack':dict(object=arg(0))};cleanup=24
            elif name=='IDirectDraw7::CreateClipper':request={'CreateDrawClipper':dict(object=arg(0),destination=arg(2))};cleanup=16
            elif name=='IDirectDrawClipper::Release':request={'DrawClipperRelease':dict(object=arg(0))};cleanup=4
            elif name=='IDirectDrawClipper::SetHWnd':request={'DrawClipperSetWindow':dict(object=arg(0),window=arg(2))};cleanup=12
            elif name=='IDirectDrawSurface7::SetClipper':request={'DrawSurfaceSetClipper':dict(object=arg(0),clipper=arg(1))};cleanup=8
            elif name=='GetActiveWindow':request='GetActiveWindow';cleanup=0
            elif name=='Sleep':request={'Sleep':dict(milliseconds=arg(0))};cleanup=4
            elif name=='WriteFile':
                if arg(4)!=0:raise ValueError('Overlapped configuration write unsupported')
                data=bytes(uc.mem_read(arg(1),arg(2)));payload=list(data) if len(data)<=4096 else dict(length=len(data),sha256=hashlib.sha256(data).hexdigest())
                request={'WriteFile':dict(handle=arg(0),bytes=payload,written=arg(3))};cleanup=20
            elif name=='CreateFileA':
                if arg(1)==0x40000000:
                    if (arg(2),arg(3),arg(4),arg(5),arg(6))!=(2,0,2,0x10000080,0):raise ValueError('Unexpected configuration write ABI')
                    request='OpenKeyConfigWrite';cleanup=28
                elif arg(1)==0xc0000000:
                    if (arg(2),arg(3),arg(5),arg(6))!=(0,0,0x10000080,0) or arg(4) not in (2,4) or bytes(cstring(arg(0))).lower()!=b'.\\data\\savedata\\taranking.sav':raise ValueError('Unexpected local ranking ABI')
                    request={'OpenLocalRanking':dict(truncate=arg(4)==2)};cleanup=28
                elif (arg(1),arg(2),arg(3),arg(4),arg(5),arg(6))!=(0x80000000,1,0,3,128,0):raise ValueError('Original open outside read-only cut')
                if arg(1)==0x80000000:request={'OpenRead':dict(path=bytes(cstring(arg(0))).decode('ascii'),share=arg(2),flags=arg(5))};cleanup=28
            elif name=='GetFileSize':request={'FileSize':dict(handle=arg(0),high=arg(1))};cleanup=8
            elif name=='ReadFile':
                if arg(4)!=0:raise ValueError('Unexpected overlapped file read')
                request={'ReadFile':dict(handle=arg(0),destination=arg(1),count=arg(2),read_count=arg(3))};cleanup=20
            elif name=='CloseHandle':request={'CloseHandle':dict(handle=arg(0))};cleanup=4
            elif name in ('GetLocalTime','GetSystemTime','GetTimeZoneInformation'):
                tag={'GetLocalTime':'LocalTime','GetSystemTime':'SystemTime','GetTimeZoneInformation':'TimeZoneInformation'}[name]
                request={tag:dict(destination=arg(0))};cleanup=4
            elif name=='EnvironmentLookup':request={'EnvironmentLookup':dict(key=bytes(cstring(arg(0))).decode('ascii'))};cleanup=0
            elif name=='WideCharToMultiByte':
                units=[]
                for offset in range(4096):
                    unit=struct.unpack('<H',uc.mem_read(arg(2)+offset*2,2))[0];units.append(unit)
                    if unit==0:break
                if arg(3)!=0xffffffff or arg(6)!=0:raise ValueError('Wide conversion outside cut')
                request={'WideCharToMultiByte':dict(codepage=arg(0),flags=arg(1),input=units,destination=arg(4),capacity=arg(5),used_default=arg(7))};cleanup=32
            elif name=='PeekMessageA':request={'PeekMessage':dict(destination=arg(0),window=arg(1),min=arg(2),max=arg(3),remove=arg(4))};cleanup=20
            elif name in ('TranslateMessage','DispatchMessageA'):
                fields=struct.unpack('<5I2i',uc.mem_read(arg(0),28))
                message=dict(zip(('window','message','wparam','lparam','time','x','y'),fields))
                request={name.removesuffix('A'):dict(address=arg(0),message=message)};cleanup=4
            elif name=='DefWindowProcA':
                if record_index is None:raise ValueError('Default procedure outside callback')
                request={'DefWindowProc':dict(zip(('window','message','wparam','lparam'),[arg(i) for i in range(4)]))};cleanup=16
            else:raise ValueError('Unexpected original service '+str(name))
            entry=next(ordered_calls) if ordered_calls is not None else None
            if entry is not None and entry['request']!=request:raise ValueError('Original service entry differs from recorded call identity')
            window_children=list(children(record_index if name=='DefWindowProcA' else None,None if name=='DefWindowProcA' else pc,entry['call_id'] if entry else None))
            input_children=[record for record in (native.get('input_callbacks',[])+native.get('graphics_callbacks',[])) if entry and record['owner_call']==entry['call_id']]
            device_children=[r for r in native.get('graphics_device_callbacks',[]) if entry and r['owner_call']==entry['call_id']]
            events=[(records[i]['sequence'],'window',i) for i in window_children]+[(r['sequence'],'input',r) for r in input_children]+[(r['sequence'],'device',r) for r in device_children]
            for _,kind,value in sorted(events,key=lambda e:e[0]):
                if kind=='window':callback(value)
                elif kind=='device':graphics_device_callback(value)
                else:input_callback(value)
            # Match next completed native service after any recursively completed calls.
            observed=native['services'][len(services)]
            if request!=observed['request'] or pc!=observed['pc']:raise ValueError(f'Original service differs at {pc:08x}: {name}, index={len(services)}, callback={record_index}, expected={request}, observed={observed}')
            value=observed['result']
            if 'host_replies' in native:
                reply=entry if entry is not None else native['host_replies'][len(services)]
                if reply['request']!=request or reply['value']!=value:raise ValueError('Native reply trace inconsistent')
                if name=='IDirectSoundBuffer::Lock':uc.mem_map(0x7b000000,0x200000)
                for write in reply['writes']:
                    payload=trace_write_bytes(write)
                    if name=='IDirectDrawSurface7::Lock' and write['address']==0x7c000000:
                        if texture_span[0] or not 0<len(payload)<=8*1024*1024:raise ValueError('Invalid texture shadow lifetime')
                        texture_span[0]=len(payload);uc.mem_map(0x7c000000,(texture_span[0]+4095)&~4095)
                    uc.mem_write(write['address'],payload)
                if name=='IDirectDrawSurface7::Unlock' and value<0x80000000:
                    uc.mem_unmap(0x7c000000,(texture_span[0]+4095)&~4095);texture_span[0]=0
                if name=='IDirectSoundBuffer::Unlock':uc.mem_unmap(0x7b000000,0x200000)
                if reply['last_error'] is not None:uc.mem_write(0x7ffde034,struct.pack('<I',reply['last_error']))
            if name=='DefWindowProcA' and value!=records[record_index]['default_value']:raise ValueError('Default result trace inconsistent')
            services.append(dict(pc=pc,request=request,result=value));finish(value,cleanup)
        raise ValueError('Reference service budget exceeded')
    setreg('eip',0x46dbd0);execute(stop)
    if native.get('graphics_platform',{}).get('manual_preview_ms') is not None:
        frames=native['graphics_platform']['source_present_count']
        if stop!=0x43971b or not 1<=frames<=181:raise ValueError('Unreviewed readable intro observation bound')
        # Reproduce the observed number of source draws using original MOV/RET
        # and main-loop instructions. No scene, alpha or timer value is patched.
        for _ in range(1,frames):
            execute(0x439720)
            execute(stop)
    pointer=read32(0x26ab01c);table=bytes(uc.mem_read(0x26ab1d4,8000))
    result=dict(registers=[reg(name) for name in REGS],flags=reg('eflags'),stop_pc=reg('eip'),allocations=allocations,table_sha256=hashlib.sha256(table).hexdigest(),table_nonzero_bytes=sum(b!=0 for b in table),command_pointer=pointer,command_bytes=cstring(pointer) if pointer else [],stack_window=list(uc.mem_read(INITIAL[4]-128,160)),services=services)
    if 'seed' in native:result.update(seed=read32(0x493070),clock_cache_sha256=hashlib.sha256(uc.mem_read(0x26ad190,0x280)).hexdigest(),timezone_sha256=hashlib.sha256(uc.mem_read(0x4939d8,0xb0)).hexdigest())
    if 'engine_parameters' in native:result['engine_parameters']=dict(transition_flag=read32(0xd7d0d8),initialization_flag=read32(0xd7d0fc),first_rate=read32(0xae36e0),second_rate=read32(0xae36d8))
    if 'system_data' in native:result['system_data']=dict(words=list(struct.unpack('<12I',uc.mem_read(0xae2ed8,48))),rng_word=read32(0x269ea7c))
    if 'allocation_contents' in native:result['allocation_contents']=[dict(address=pointer,size=size,sha256=hashlib.sha256(uc.mem_read(pointer,size)).hexdigest()) for pointer,size in allocations if pointer not in released]
    if 'system_messages' in native:result['system_messages']=dict(return_value=reg('eax'),module=read32(0xae2ed4),count=read32(0xaf0314),fields=list(uc.mem_read(0xaf030c,0x4c)),registry_sha256=hashlib.sha256(uc.mem_read(0xaf03c8,0x98)).hexdigest())
    if 'scene_tables' in native:result['scene_tables']=dict(return_value=reg('eax'),paths_sha256=hashlib.sha256(uc.mem_read(0xae37ec,0xcb20)).hexdigest(),script_arrays=[read32(0xae3658+i*4) for i in range(32)])
    if 'area_records' in native:result['area_records']=dict(return_value=reg('eax'),sha256=hashlib.sha256(uc.mem_read(0x483134,0xd98)).hexdigest())
    if native.get('sound_tables') is not None:result['sound_tables']=dict(hashes=[hashlib.sha256(uc.mem_read(a,40000)).hexdigest() for a in [0xaa7a2c,0xa9419c,0xa9dde8]],sound_object=read32(0xa80810),audio_slots=read32(0x26703ec),channel_pointer=read32(0x26667a8),timer_sha256=hashlib.sha256(uc.mem_read(0x2686ca8,60)).hexdigest())
    if native.get('audio_policy') is not None:result['audio_policy']=dict(hashes=[hashlib.sha256(uc.mem_read(a,40000)).hexdigest() for a in [0x2690920,0x2686ce0]],slots=[read32(0x267d050+i*4) for i in range(5)],state=[read32(a) for a in [0x269a564,0x269a560,0x269a580,0x269a584]])
    if native.get('resource_initialization') is not None:result['resource_initialization']=list(uc.mem_read(0xab2200,52))
    if native.get('audio_ranges') is not None:result['audio_ranges']=[read32(a) for a in [0x269a578,0x48e264,0x269a57c,0x48e268]]
    if native.get('registered_archives') is not None:result['registered_archives']=[dict(slot=slot,registry=list(uc.mem_read(read32(0xab2228)+slot*264,264)),descriptor=list(uc.mem_read(read32(0xab222c)+slot*36,36))) for slot in range(9)]
    if native.get('script_initialization') is not None:result['script_initialization']=dict(table_sha256=hashlib.sha256(uc.mem_read(0xac6d68,0x1adb0)).hexdigest(),callback_context=read32(0xab2248))
    if native.get('script_module_header') is not None:result['script_module_header']=read32(reg('esp')+0x28)
    if 'script_loader_frame' in native:result['script_loader_frame']=list(uc.mem_read(reg('esp'),0x140))
    if 'script_module_registry' in native:result['script_module_registry']=dict(sha256=hashlib.sha256(uc.mem_read(0xab2250,64*288)).hexdigest(),loaded=[dict(slot=slot,record=list(uc.mem_read(0xab2250+slot*288,288))) for slot in range(64) if read32(0xab2250+slot*288+0x104)!=0])
    if 'script_context_globals' in native:result['script_context_globals']=[read32(a) for a in [0xae1d40,0xae1d20,0xab6a58,0xab2244,0xab6b64,0xae1d1c,0xab6a50,0xae1d48]]
    if 'script_execution_state' in native:result['script_execution_state']=dict(slot=read32(0xae1d40),pc=read32(read32(0xab6b64)),value=read32(read32(0xab6a50)),stack_depth=read32(read32(0xab6a58)))
    if 'script_error_branch' in native:result['script_error_branch']=dict(module=reg('eax'),caller=read32(reg('esp')),return_value=read32(0xab6a64))
    if 'fob_context_terminations' in native:result['fob_context_terminations']=len(compatibility_exits)
    if 'script_return_value' in native:result['script_return_value']=read32(0xab6a64)
    if 'title_background_count' in native:result['title_background_count']=read32(0xc3f3c4)
    if 'legacy_notice_skips' in native:result['legacy_notice_skips']=sum(isinstance(s['request'],dict) and 'SkipLegacyNotice' in s['request'] for s in services)
    if 'ranking_initialization' in native:result['ranking_initialization']=dict(handle=read32(0xae3054),globals=[read32(a) for a in [0xc1c470,0xae3040,0xaf037c]],rng_words=[read32(0x269ea90+i*4) for i in range(12)],extra_sha256=hashlib.sha256(uc.mem_read(0xc3f3c8,0x13c680)).hexdigest())
    if 'graphics_trigonometry' in native:
        if graphics_reference is None:raise ValueError('Independent C x87 reference required for graphics FPU status; Unicorn drops precision exceptions')
        coefficient=read32(0x47a2b8)
        fixture=subprocess.run([str(graphics_reference.resolve()),str(coefficient)],capture_output=True,check=True,timeout=10).stdout
        if len(fixture)!=12*(360*12+4):raise ValueError('Wrong numeric reference fixture size')
        # PC64/RC nearest is case 8. Check its three complete tables against the
        # isolated source instructions too; use native status only because the
        # emulator omits precision exceptions (retained in diagnostics below).
        values=fixture[8*4324:9*4324];cw,sw=struct.unpack('<HH',values[-4:])
        tables=[hashlib.sha256(uc.mem_read(a,360*4)).hexdigest() for a in [0xa3bcb0,0xa3cb60,0xa37a94]]
        numeric_tables=[bytearray(b''.join(values[i*12+j*4:i*12+j*4+4] for i in range(360))) for j in range(3)]
        # Source 0x412F1E/0x412F28 explicitly zeros these cardinal entries
        # after the arithmetic loop; retain those writes as part of the table.
        numeric_tables[0][180*4:181*4]=bytes(4)
        numeric_tables[1][90*4:91*4]=bytes(4)
        independent=[hashlib.sha256(t).hexdigest() for t in numeric_tables]
        if independent!=tables:raise ValueError('Independent numeric tables disagree with source instruction execution')
        result['graphics_trigonometry']=dict(tables=tables,fpu_control=cw,fpu_status=uc.reg_read(x86.UC_X86_REG_FPSW) if stop in (0x46ab19,0x46b0ea,0x46b103,0x439d47,0x439d54,0x439d61,0x439d6e,0x439d7b,0x439d80,0x439d99,0x439dec,0x439df8,0x43971b) else sw,fpu_depth=0)
    if 'graphics_error_buffers' in native:result['graphics_error_buffers']=[hashlib.sha256(uc.mem_read(a,512)).hexdigest() for a in [0xa37088,0xa3334c]]
    if 'graphics_initialization_return' in native:result['graphics_initialization_return']=dict(result=reg('eax'),scratch_texture=read32(0xa38034+0x897*4),scratch_descriptor=list(uc.mem_read(0xa3d100+0x897*124,124)))
    if 'initial_render_states' in native:result['initial_render_states']=dict(result=reg('eax'),filter_flags=list(uc.mem_read(0x80cbb0,2)),size=[read32(a) for a in [0x809594,0x80958c,0x80a8f4,0x80a8f0]])
    if 'render_reset' in native:result['render_reset']=[read32(a) for a in [0x80c674,0x809e3c,0x80a30c,0x80a384,0x80a370,0x80cba4,0x48064c,0x480650,0x480654,0xa334d8,0x80c1fc,0x80c66c,0x80a314,0x80a38c]]
    if 'graphics_viewport' in native:result['graphics_viewport']=list(uc.mem_read(0x8095d8,24))
    if 'conversion_surface_probes' in native:result['conversion_surface_probes']=dict(normal=list(uc.mem_read(0xa33510,32)),alpha=list(uc.mem_read(0xa345b0,32)),slot2_surface=read32(0xa3803c),slot2_aux=read32(0xa34dec))
    if 'texture_formats' in native:result['texture_formats']=dict(count=read32(0x80a390),selected=read32(0x80a394),selectors=list(uc.mem_read(0x80a398,28)),table=list(uc.mem_read(0x80a3b4,1320)))
    if 'direct3d_device' in native:result['direct3d_device']=dict(object=read32(0xa334a8),hresult=read32(0xa3a7b0),result=reg('eax'))
    if 'depth_surface' in native:result['depth_surface']=dict(object=read32(0xa2d048),flags=read32(0xa334c8),hresult=read32(0xa37a90))
    if 'depth_formats' in native:result['depth_formats']=dict(count=read32(0x80c210),selected=read32(0x80c214),table=list(uc.mem_read(0x80c218,320)),filter=list(uc.mem_read(0x4805f8,16)))
    if 'primary_clipper' in native:result['primary_clipper']=dict(object=read32(0xa34584),result=reg('eax'))
    if 'render_buffer' in native:result['render_buffer']=dict(object=read32(0xa38038),descriptor=list(uc.mem_read(0xa3d17c,124)),result=reg('eax'))
    if 'primary_pixel_format' in native:result['primary_pixel_format']=dict(conversion_active=read32(0xa3a2c0),parameters=list(uc.mem_read(0xa3c328,32)))
    if 'primary_surface_descriptor' in native:result['primary_surface_descriptor']=list(uc.mem_read(0xa3d100,124))
    if 'primary_surface' in native:result['primary_surface']=dict(object=read32(0xa38034),result=reg('eax'),graphics_flags=[read32(a) for a in [0xa3a2b0,0xa3a2ac,0xa3a2a8]])
    if 'direct3d_selection' in native:result['direct3d_selection']=dict(index=read32(0x809684),hardware=read32(0xa3a2ac),result=reg('eax'))
    if 'direct3d_devices' in native:result['direct3d_devices']=dict(count=read32(0x809680),table_sha256=hashlib.sha256(uc.mem_read(0x809680,0x1e7*4)).hexdigest(),object=read32(0x80a320))
    if 'graphics_modes' in native:result['graphics_modes']=dict(count=read32(0xa3a2d4),storage=list(uc.mem_read(0xa3a2d8,360)))
    if 'graphics_identifier_sha256' in native:result['graphics_identifier_sha256']=hashlib.sha256(uc.mem_read(0xa3b878,1072)).hexdigest()
    if 'graphics_driver' in native:result['graphics_driver']=dict(object=read32(0xa37a88),frequency=list(uc.mem_read(0xa3bca8,8)),counter=list(uc.mem_read(0xa3c2b8,8)),globals=[read32(a) for a in [0xa3a2bc,0xa3a2a0,0xa3c2c0,0xa3a2c4]])
    if 'graphics_preparation' in native:result['graphics_preparation']=dict(capacity=read32(0xa3c274),globals=[read32(a) for a in [0xa334a8,0xa2d048,0x80a320,0x809e1c]],tables=[hashlib.sha256(uc.mem_read(a,0x898*4)).hexdigest() for a in [0xa34de4,0xa38034]])
    if 'random_state' in native:result['random_state']=[read32(0x269ea78+i*4) for i in range(7)]
    if native.get('control_configuration') is not None:result['control_configuration']=list(uc.mem_read(reg('esp')+0x84,324))
    if 'seh_head' in native:result['seh_head']=read32(0x7ffde000)
    if 'input_manager' in native:result['input_manager']=[] if read32(0xd7c008)==0 else [read32(read32(0xd7c008)),read32(read32(0xd7c008)+4)]
    if 'device_state' in native:result['device_state']=[read32(0xd7bff4+i*4) for i in range(11)]
    if 'device_array_pointers' in native:result['device_array_pointers']=[read32(a) for a in (0xd7c014,0xd7c018,0xd7bff4,0xd7bfc4,0xd7bfc8,0xd7bfc0,0xd7bff8)]
    if 'display_query' in native:result['display_query']=[read32(a) for a in (0xd7d0c0,0xd7d0d0,0xd7d0e4,0xa37a88,0xa37a90)]
    if 'music_suppression' in native:result['music_suppression']=read32(0x269a568)
    if 'primary_handler' in native:result['primary_handler']=read32(0x26ab018)
    if 'ime_object' in native:result['ime_object']=[read32(0xd7cc60),read32(0xd7cc5c),read32(0xd7d09c)]
    if 'applied_configuration' in native:result['applied_configuration']=[read32(0xa334cc),read32(0xa334d0)]
    if 'configuration_words' in native:result['configuration_words']=list(struct.unpack('<18I',uc.mem_read(0x4940b0,72)))
    if 'released_allocations' in native['report']:result['released_allocations']=sorted(released)
    if stop_on_released_read:result['released_reads']=released_reads
    if native.get('camera_setup') is not None:
        result['camera_setup']=dict(angle_rows=list(uc.mem_read(0xa332d8,96)),matrices=list(uc.mem_read(0x80c678,512)),
            fpu_control=uc.reg_read(x86.UC_X86_REG_FPCW),fpu_status=uc.reg_read(x86.UC_X86_REG_FPSW),
            fpu_depth=sum((uc.reg_read(x86.UC_X86_REG_FPTAG)>>(2*i)&3)!=3 for i in range(8)))
    if native.get('startup_image') is not None:
        sp=reg('esp')+(-32 if stop==0x46b07b else 12 if stop==0x46b034 else 0);kind=read32(sp+80);width=read32(sp+52);height=read32(sp+56);pointer=read32(sp+48)
        if kind not in (0,1,2):raise ValueError('Unreviewed image format')
        size=width*height*(4 if kind==2 else 2)
        if size>8*1024*1024:raise ValueError('Image snapshot exceeds bound')
        result['startup_image']=dict(result=reg('eax'),format=kind,width=width,height=height,pointer=pointer,bytes=size,sha256=hashlib.sha256(uc.mem_read(pointer,size)).hexdigest())
    if native.get('uv_probe_resources') is not None:result['uv_probe_resources']=dict(texture=read32(0x26aadd8),surface=read32(0x26aadf0))
    if native.get('uv_vertices') is not None:result['uv_vertices']=dict(frame_sha256=hashlib.sha256(uc.mem_read(reg('esp'),0x454)).hexdigest(),fpu_control=uc.reg_read(x86.UC_X86_REG_FPCW),fpu_status=uc.reg_read(x86.UC_X86_REG_FPSW),fpu_depth=sum((uc.reg_read(x86.UC_X86_REG_FPTAG)>>(2*i)&3)!=3 for i in range(8)))
    if native.get('uv_calibration') is not None:result['uv_calibration']=dict(result=reg('eax'),offsets=list(uc.mem_read(0x26aade0,16)),texture=read32(0x26aadd8),surface=read32(0x26aadf0))
    if native.get('uv_first_readback') is not None:result['uv_first_readback']=dict(classes=[read32(reg('esp')+0x34+i*4) for i in range(4)])
    if native.get('game_data_tables') is not None:result['game_data_tables']=dict(result=reg('eax'),global_window_sha256=hashlib.sha256(uc.mem_read(0x2650000,0x10000)).hexdigest(),uv_offsets=list(uc.mem_read(0x26aade0,16)))
    if native.get('font_resources') is not None:
        table=read32(0xd7bb64);fonts=[]
        for slot in range(5):
            pointer=read32(table+slot*8);size=next(n for p,n in allocations if p==pointer)
            fonts.append(dict(slot=slot,pointer=pointer,bytes=size,header_words=list(uc.mem_read(table+slot*8+4,4)),sha256=hashlib.sha256(uc.mem_read(pointer,size)).hexdigest()))
        result['font_resources']=dict(result=reg('eax'),table=table,fonts=fonts)
    if native.get('intro_scene') is not None:result['intro_scene']=dict(current_scene=read32(0xd7d0c8),next_scene=read32(0xd7d0cc),texture_slots=list(uc.mem_read(0x494040,0x74)))
    return result


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    parser.add_argument('--initialization-composition',action='store_true',help='Run own PCM worker alongside live prefix devices/window, then compare pre-composition prefix snapshot')
    parser.add_argument('--composition-audio-fault',choices=['buffer','notify','positions','thread'])
    parser.add_argument('--data-root',type=Path)
    parser.add_argument('--graphics-fault',choices=['primary-surface','render-buffer','depth-surface','device','transform','viewport'])
    parser.add_argument('--ranking-seed',type=Path,help='Copy an existing local ranking fixture into each fresh configuration root')
    parser.add_argument('--system-config-seed',type=Path,help='Explicit local SystemConfig.cnf fixture; does not alter source files or guest memory')
    parser.add_argument('--graphics-fpu-reference',type=Path,help='Independently compiled own graphics_fpu_reference.c, for x87 status omitted by Unicorn')
    parser.add_argument('--approved-skip-notice',action='store_true',help='Compare explicitly approved omission of original update dialog')
    parser.add_argument('--approved-fob-context-fix',action='store_true',help='Compare intentional lifetime adjustment, not literal original behavior')
    parser.add_argument('--readable-intro',action='store_true',help='Observe original source frames through opaque caution endpoint; no frozen viewer hold')
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report under project/out required')
    if args.composition_audio_fault:args.initialization_composition=True
    if args.initialization_composition and args.graphics_fault:parser.error('Use separate graphics and audio fault cases')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source hash')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'));cases=[]
    build=json.loads((args.build/'build-manifest.json').read_text(encoding='utf-8-sig'));stop=build['stop_before']
    if args.readable_intro and (build['profile']!='intro-frame' or args.initialization_composition):parser.error('Readable intro requires its own intro-frame run')
    has_adjustment=any(item.get('id')=='FOB_CONTEXT_DESTROYED' and item.get('site')==0x428d2c for item in build.get('compatibility_adjustments',[]))
    if has_adjustment!=args.approved_fob_context_fix:parser.error('Use --approved-fob-context-fix exactly when the build declares the approved FOB adjustment; this is not literal source equivalence')
    has_notice_skip=any(item.get('id')=='SKIP_LEGACY_UPDATE_NOTICE' for item in build.get('compatibility_adjustments',[]))
    if has_notice_skip!=args.approved_skip_notice:parser.error('Use --approved-skip-notice exactly when the build declares the approved update-dialog omission')
    data_args=['--data-root',str((args.data_root or args.source.parent).resolve())] if args.data_root or build['profile'] in ('engine-system','engine-config','visual-prefix','image-decode','texture-upload','uv-vertices','uv-draw','uv-readback','uv-calibration','game-tables','font-tables','audio-bootstrap','area-records','scene-tables','system-messages','pre-scene','intro-init','intro-frame') else []
    output.mkdir()
    for case_index,(command,dirty) in enumerate((('',False),('rbo --windowed',True),('A'*255,True))):
        config_args=[]
        if build['profile'] in ('engine-config','visual-prefix','image-decode','texture-upload','uv-vertices','uv-draw','uv-readback','uv-calibration','game-tables','font-tables','audio-bootstrap','area-records','scene-tables','system-messages','pre-scene','intro-init','intro-frame'):
            config=output/f'configuration-{case_index}';config.mkdir();config_args=['--config-root',str(config)]
            if args.ranking_seed:shutil.copyfile(args.ranking_seed,config/'TARanking.sav')
            if args.system_config_seed:shutil.copyfile(args.system_config_seed,config/'SystemConfig.cnf')
        run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve()),'--backend','native','--command',command]+data_args+config_args+(['--manual-preview-ms','0'] if args.readable_intro else [])+(['--probe-graphics-fault',args.graphics_fault] if args.graphics_fault else [])+(['--dirty'] if dirty else [])+(['--probe-initialization-composition'] if args.initialization_composition else [])+(['--probe-composition-audio-fault',args.composition_audio_fault] if args.composition_audio_fault else []),capture_output=True,text=True,timeout=30,check=True)
        native=json.loads(run.stdout)
        if stop in (0x46b034,0x46b07b,0x46ab19,0x46b0ea,0x46b103):
            reads=native['graphics_platform'].get('uploaded_readbacks',[])
            if not reads or not all(record[3] for record in reads):raise ValueError('Native texture readback did not match completed source upload')
        (output/f'native-{case_index}.json').write_text(json.dumps(native),encoding='utf-8')
        if args.graphics_fault:
            fault=native['graphics_platform']['probe_fault']
            if not fault or fault[0]!=args.graphics_fault or fault[1]<1:raise ValueError('Diagnostic fault was not injected')
        elif native['graphics_platform']['probe_fault'] is not None:raise ValueError('Unexpected fault injection')
        comparison_native=native
        composition_checks={}
        if args.initialization_composition:
            c=native.get('composition')
            if not c:raise ValueError('Missing same-session composition report')
            composition_checks={key:c[key] for key in ('same_session','prefix_cpu_restored','live_stack_preserved','root_preserved','graphics_preserved','worker_mappings_released')}
            composition_checks['child_interfaces_released']=all(v==0 for v in c['child_releases'])
            composition_checks['prefix_sound_cleanup']=all(v==0 for v in native['sound_cleanup_counts'])
            composition_checks['prefix_input_cleanup']=all(v==0 for v in native['input_cleanup_counts'])
            composition_checks['prefix_graphics_cleanup']=all(count==0 for _,count in native['graphics_platform']['cleanup_counts'])
            if args.composition_audio_fault:
                composition_checks['source_handled_audio_failure']=c['constructor_result']==0 and c['audio_fault']==args.composition_audio_fault and c['injected']==1
            else:
                composition_checks['source_constructor_and_EOF']=c['constructor_result']==1 and c['eof'] and c['locks']==c['unlocks'] and c['locks']>=7
                composition_checks['native_PCM_bytes']=c['initial_pcm_matches'] and c['final_pcm_zero']
                composition_checks['source_window_callback_concurrency']=c['source_window_callbacks']>0
            if not all(composition_checks.values()):raise ValueError(f'Composition failed: {composition_checks}')
            comparison_native=copy.deepcopy(native)
            # This is the recorded state AT the prefix cut, before the explicit
            # diagnostic subprogram; dead stack below live SP may be reused.
            # Afterward the probe separately verifies CPU and the live stack.
            comparison_native['services']=native['services'][:c['prefix_services']]
            comparison_native['host_replies']=native['host_replies'][:c['prefix_replies']]
            comparison_native['callback_trace']=native['callback_trace'][:c['prefix_callbacks']]
            comparison_native['stack_window']=c['prefix_stack_window']
        expected=reference(raw,manifest,comparison_native,command,dirty,stop,compatibility_destroyed_context=args.approved_fob_context_fix,skip_legacy_notice=args.approved_skip_notice,graphics_reference=args.graphics_fpu_reference)
        got={key:native['report'][key] for key in ('registers','flags','stop_pc','allocations')}
        if native.get('camera_setup') is not None:got['camera_setup']=native['camera_setup']
        if native.get('startup_image') is not None:got['startup_image']=native['startup_image']
        if native.get('uv_probe_resources') is not None:got['uv_probe_resources']=native['uv_probe_resources']
        if native.get('uv_vertices') is not None:got['uv_vertices']=native['uv_vertices']
        if native.get('uv_calibration') is not None:got['uv_calibration']=native['uv_calibration']
        if native.get('game_data_tables') is not None:got['game_data_tables']=native['game_data_tables']
        if native.get('font_resources') is not None:got['font_resources']=native['font_resources']
        if native.get('intro_scene') is not None:got['intro_scene']=native['intro_scene']
        if native.get('uv_first_readback') is not None:got['uv_first_readback']=native['uv_first_readback']
        if native.get('sound_tables') is not None:got['sound_tables']=native['sound_tables']
        if native.get('audio_policy') is not None:got['audio_policy']=native['audio_policy']
        if native.get('resource_initialization') is not None:got['resource_initialization']=native['resource_initialization']
        if native.get('audio_ranges') is not None:got['audio_ranges']=native['audio_ranges']
        if native.get('registered_archives') is not None:got['registered_archives']=native['registered_archives']
        if native.get('script_initialization') is not None:got['script_initialization']=native['script_initialization']
        if native.get('script_module_header') is not None:got['script_module_header']=native['script_module_header']
        if 'script_loader_frame' in native:got['script_loader_frame']=native['script_loader_frame']
        if 'script_module_registry' in native:got['script_module_registry']=native['script_module_registry']
        if 'script_context_globals' in native:got['script_context_globals']=native['script_context_globals']
        if 'script_execution_state' in native:got['script_execution_state']=native['script_execution_state']
        if 'script_error_branch' in native:got['script_error_branch']=native['script_error_branch']
        if 'fob_context_terminations' in native:got['fob_context_terminations']=native['fob_context_terminations']
        if 'script_return_value' in native:got['script_return_value']=native['script_return_value']
        if 'title_background_count' in native:got['title_background_count']=native['title_background_count']
        if 'legacy_notice_skips' in native:got['legacy_notice_skips']=native['legacy_notice_skips']
        if 'ranking_initialization' in native:got['ranking_initialization']=native['ranking_initialization']
        if 'graphics_trigonometry' in native:got['graphics_trigonometry']=native['graphics_trigonometry']
        if 'system_messages' in native:got['system_messages']=native['system_messages']
        if 'scene_tables' in native:got['scene_tables']=native['scene_tables']
        if 'area_records' in native:got['area_records']=native['area_records']
        if 'graphics_error_buffers' in native:got['graphics_error_buffers']=native['graphics_error_buffers']
        if 'graphics_initialization_return' in native:got['graphics_initialization_return']=native['graphics_initialization_return']
        if 'initial_render_states' in native:got['initial_render_states']=native['initial_render_states']
        if 'render_reset' in native:got['render_reset']=native['render_reset']
        if 'graphics_viewport' in native:got['graphics_viewport']=native['graphics_viewport']
        if 'conversion_surface_probes' in native:got['conversion_surface_probes']=native['conversion_surface_probes']
        if 'texture_formats' in native:got['texture_formats']=native['texture_formats']
        if 'direct3d_device' in native:got['direct3d_device']=native['direct3d_device']
        if 'depth_surface' in native:got['depth_surface']=native['depth_surface']
        if 'depth_formats' in native:got['depth_formats']=native['depth_formats']
        if 'primary_clipper' in native:got['primary_clipper']=native['primary_clipper']
        if 'render_buffer' in native:got['render_buffer']=native['render_buffer']
        if 'primary_pixel_format' in native:got['primary_pixel_format']=native['primary_pixel_format']
        if 'primary_surface_descriptor' in native:got['primary_surface_descriptor']=native['primary_surface_descriptor']
        if 'primary_surface' in native:got['primary_surface']=native['primary_surface']
        if 'direct3d_selection' in native:got['direct3d_selection']=native['direct3d_selection']
        if 'direct3d_devices' in native:got['direct3d_devices']=native['direct3d_devices']
        if 'graphics_modes' in native:got['graphics_modes']=native['graphics_modes']
        if 'graphics_identifier_sha256' in native:got['graphics_identifier_sha256']=native['graphics_identifier_sha256']
        if 'graphics_driver' in native:got['graphics_driver']=native['graphics_driver']
        if 'graphics_preparation' in native:got['graphics_preparation']=native['graphics_preparation']
        if 'random_state' in native:got['random_state']=native['random_state']
        got.update({key:comparison_native[key] for key in ('table_sha256','table_nonzero_bytes','command_pointer','command_bytes','stack_window','services')})
        if 'seed' in native:got.update({key:native[key] for key in ('seed','clock_cache_sha256','timezone_sha256')})
        if 'engine_parameters' in native:got['engine_parameters']=native['engine_parameters']
        if 'system_data' in native:got['system_data']=native['system_data']
        if 'allocation_contents' in native:got['allocation_contents']=native['allocation_contents']
        if 'seh_head' in native:got['seh_head']=native['seh_head']
        if 'input_manager' in native:got['input_manager']=native['input_manager']
        if 'device_state' in native:got['device_state']=native['device_state']
        if 'device_array_pointers' in native:got['device_array_pointers']=native['device_array_pointers']
        if 'display_query' in native:got['display_query']=native['display_query']
        if 'music_suppression' in native:got['music_suppression']=native['music_suppression']
        if 'primary_handler' in native:got['primary_handler']=native['primary_handler']
        if 'ime_object' in native:got['ime_object']=native['ime_object']
        if 'applied_configuration' in native:got['applied_configuration']=native['applied_configuration']
        if 'configuration_words' in native:got['configuration_words']=native['configuration_words']
        if 'released_allocations' in native['report']:got['released_allocations']=native['report']['released_allocations']
        # Last flag writer: XOR EAX,EAX at 0x416417/0x41658F, AND EAX,ECX 0x41644F, or XOR EAX,EAX 0x4164EE.
        # AF is architecturally undefined. Caller does not read it before SUB ESP
        # at 0x416500 defines it again (cooperation cut); the later buffer cut
        # reaches only ordinary condition flags before further arithmetic.
        # No LAHF/PUSHF/AF reader in the verified continuation. Preserve raw values;
        # never mask defined flags or generalize to other cut addresses.
        # At 0x430F24, last writer is AND EAX,ECX in 0x423720 (AF undefined).
        # Caller ADD ESP,8 defines AF before any reader; only this new cut masks AF.
        # At0x41373D last flag writer XOR EAX,EAX0x41370A leaves AF undefined.
        # No AF reader before SUB ESP,8 in the immediate color-key helper defines it.
        undefined_flags=0x10 if stop in (0x436ef7,0x436f06,0x436f13,0x436f1d,0x436f2f,0x436f5e,0x41611d,0x436fd3,0x439c52,0x438b24,0x439c5f,0x4388b5,0x417199,0x417190,0x41719e,0x4171c2,0x430f24,0x41373d,0x41379d,0x46b07b) else 0
        raw_flags=dict(expected=expected['flags'],observed=got['flags'],undefined_mask=undefined_flags)
        if native.get('control_configuration') is not None:got['control_configuration']=native['control_configuration']
        differences={key:dict(expected=value,observed=got[key]) for key,value in expected.items()
                     if (value!=got[key] if key!='flags' else ((value^got[key])&~undefined_flags)!=0)}
        cases.append(dict(observed_source_presents=native.get('graphics_platform',{}).get('source_present_count',0),composition_checks=composition_checks,raw_flags=raw_flags,command_length=len(command),dirty_table=dirty,passed=not differences,differences=differences,callbacks=len(native['callback_trace']),max_callback_depth=max(c['depth'] for c in native['callback_trace'])+1))
    report=dict(readable_intro=args.readable_intro,initialization_composition=args.initialization_composition,composition_audio_fault=args.composition_audio_fault,diagnostic_graphics_fault=args.graphics_fault,total=len(cases),passed=sum(c['passed'] for c in cases),cases=cases,original_unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH,intentional_fob_lifetime_adjustment=args.approved_fob_context_fix,intentional_notice_omission=args.approved_skip_notice,scope='Original x86 application prefix (explicit approved FOB guard if requested), replaying observed native callback tree/results; validates AOT effects/reentry, not independent OS behavior or game startup')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Window initialization differential: {report['passed']}/{report['total']}")
    if report['passed']!=report['total']:raise SystemExit(1)
    # Completed historical evidence remains in native-N.json/results.json.
    # Only fresh unchanged seed copies are removed, with a restoration journal.
    if args.ranking_seed:
        copies=[output/f'configuration-{i}'/'TARanking.sav' for i in range(len(cases))]
        existing=[p for p in copies if p.is_file()]
        if existing:prune_identical_ranking_copies(args.ranking_seed,existing,output)


if __name__=='__main__':main()
