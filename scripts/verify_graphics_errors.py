"""Compare the translated pure HRESULT resolver against isolated source x86.

All derived text bytes/results stay in an ignored local output directory.
This verifies formatting/CPU effects, not every caller's error cleanup.
"""
import argparse
import hashlib
import json
import random
import struct
import subprocess
from pathlib import Path
import capstone
import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, x86_const as x86
from compare_initialization import INITIAL, REGS
from evaluate_real_function import SOURCE_HASH


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('Use a new directory under project/out')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unidentified base executable')
    pe=pefile.PE(data=raw);image=pe.get_memory_mapped_image()
    decoder=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_32);decoder.detail=True
    values={0,0xffffffff,0x80004002,0x8876086a,0x8876086c}
    instructions={i.address:i for i in decoder.disasm(image[0x14b00:0x14e4e],0x414b00)}
    for instruction in instructions.values():
        if instruction.mnemonic=='cmp' and len(instruction.operands)==2 and instruction.operands[1].type==capstone.x86.X86_OP_IMM:
            v=instruction.operands[1].imm&0xffffffff;values.update(((v-1)&0xffffffff,v,(v+1)&0xffffffff))
    rng=random.Random(117);values.update(rng.getrandbits(32) for _ in range(128));values=sorted(values)
    out.mkdir();exe=a.build.resolve()/'target/debug/rbo-bounded-init.exe'
    got=json.loads(subprocess.check_output([str(exe),'--probe-graphics-errors'],input=json.dumps(values),text=True,timeout=60))
    if got['mode']!='isolated-graphics-errors' or got['source_sha256']!=SOURCE_HASH:raise ValueError('Unexpected probe mode/source')
    (out/'native.json').write_text(json.dumps(got,indent=2)+'\n',encoding='utf-8')
    u=Uc(UC_ARCH_X86,UC_MODE_32);u.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:u.mem_write(0x400000+section.VirtualAddress,section.get_data())
    u.mem_map(0x70000000,0x10000)
    flag_bits=[('CF',1),('PF',4),('AF',16),('ZF',64),('SF',128),('OF',2048)]
    tracker={'undefined':0,'writers':{}}
    def flag_writes(machine,address,size,unused):
        instruction=instructions.get(address)
        if instruction is None:raise ValueError('Reference left resolver instruction boundaries')
        effects=instruction.eflags
        for name,bit in flag_bits:
            undefined=getattr(capstone.x86,'X86_EFLAGS_UNDEFINED_'+name,0)
            defined=sum(getattr(capstone.x86,'X86_EFLAGS_'+kind+'_'+name,0) for kind in ('MODIFY','RESET','SET'))
            if effects&undefined:
                tracker['undefined']|=bit;tracker['writers'][name]=address
            elif effects&defined:
                tracker['undefined']&=~bit;tracker['writers'][name]=address
    u.hook_add(UC_HOOK_CODE,flag_writes)
    cases=[]
    if len(got['results'])!=len(values):raise ValueError('Native case count mismatch')
    for hresult,observed in zip(values,got['results']):
        for name,v in zip(REGS,INITIAL):u.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),v)
        u.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
        tracker.update(undefined=0,writers={})
        u.mem_write(INITIAL[4],struct.pack('<II',0xfffffff0,hresult));u.emu_start(0x414b00,0xfffffff0,count=1000)
        if u.reg_read(x86.UC_X86_REG_EIP)!=0xfffffff0:raise ValueError('Reference did not return')
        regs=[u.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS]
        pointer=regs[0];text=[]
        for i in range(4096):
            byte=u.mem_read(pointer+i,1)[0]
            if byte==0:break
            text.append(byte)
        else:raise ValueError('Unterminated source error string')
        flags=u.reg_read(x86.UC_X86_REG_EFLAGS)
        # Track flag writers along EACH executed path. Some paths end on XOR
        # EDX,EDX or TEST after a switch, not CMP. Never mask based on a mismatch.
        undefined=tracker['undefined']
        passed=observed['hresult']==hresult and observed['registers']==regs and observed['bytes']==text and ((observed['flags']^flags)&~undefined)==0
        cases.append(dict(hresult=hresult,passed=passed,reference_flags=flags,native_flags=observed['flags'],undefined_mask=undefined,flag_writers=tracker['writers']))
    report=dict(passed=all(c['passed'] for c in cases),total=len(cases),cases=cases,scope=__doc__)
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('HRESULT resolver:',sum(c['passed'] for c in cases),'/',len(cases))
    if not report['passed']:raise SystemExit(1)


if __name__=='__main__':main()
