"""Generate bounded Rust AOT from the real helper and compare independent x86 state."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import struct

import capstone
from capstone.x86 import X86_OP_REG, X86_OP_IMM, X86_OP_MEM
import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, x86_const as x86
from evaluate_real_function import SOURCE_HASH
from evaluate_translators import run

ADDRESS=0x47010C
REGS=['eax','ecx','edx','ebx','esp','ebp','esi','edi']


def register(name):
    """Group: translation. Register aliases stay explicit; no ABI guesses."""
    aliases={'ax':('eax',0,16),'ah':('eax',8,8)}
    full,shift,width=aliases.get(name,(name,0,32))
    if full not in REGS:raise ValueError('Unsupported register '+name)
    return REGS.index(full),shift,width


def location(instruction, operand):
    if operand.type!=X86_OP_MEM or operand.mem.index or operand.mem.segment:
        raise ValueError('Unsupported guest addressing')
    base=instruction.reg_name(operand.mem.base)
    index,_,width=register(base)
    if width!=32:raise ValueError('Non-32-bit address')
    return f'c.regs[{index}].wrapping_add({operand.mem.disp&0xFFFFFFFF}u32)'


def read(instruction, operand):
    if operand.type==X86_OP_IMM:return f'{operand.imm&0xFFFFFFFF}u32'
    if operand.type==X86_OP_REG:
        index,shift,width=register(instruction.reg_name(operand.reg))
        if shift==0 and width==32:return f'c.regs[{index}]'
        return f'((c.regs[{index}] >> {shift}) & {(1<<width)-1}u32)'
    if operand.type==X86_OP_MEM and operand.size in (2,4):
        return f'(c.read{operand.size*8}({location(instruction,operand)})? as u32)'
    raise ValueError('Unsupported read operand')


def assign(instruction, operand, expression):
    if operand.type==X86_OP_REG:
        index,shift,width=register(instruction.reg_name(operand.reg))
        if shift==0 and width==32:return f'c.regs[{index}] = {expression};'
        mask=((1<<width)-1)<<shift
        return f'c.regs[{index}] = (c.regs[{index}] & {~mask&0xFFFFFFFF}u32) | ((({expression}) << {shift}) & {mask}u32);'
    if operand.type==X86_OP_MEM and operand.size==2:
        return f'c.write16({location(instruction,operand)}, ({expression}) as u16)?;'
    raise ValueError('Unsupported write operand')


def lift(code):
    """Translate accepted instructions ahead of time, rejecting every unknown opcode."""
    decoder=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_32);decoder.detail=True
    instructions=list(decoder.disasm(code,ADDRESS))
    if sum(i.size for i in instructions)!=len(code):raise ValueError('Partial decode')
    lines=['// Group: x87_conversion. Original name unknown; VA 0x0047010C.',
           '// Generated ahead of time; no instruction decoder runs in this EXE.',
           'use rbo_x87_experiment::{Context, Result};',
           'pub fn translated_helper(c: &mut Context) -> Result<()> {']
    for instruction in instructions:
        m=instruction.mnemonic;o=instruction.operands
        if m=='push':s=f'c.push32({read(instruction,o[0])})?;'
        elif m=='mov':s=assign(instruction,o[0],read(instruction,o[1]))
        elif m=='add':s=assign(instruction,o[0],f'c.add32({read(instruction,o[0])},{read(instruction,o[1])})')
        elif m=='or' and o[0].size==1:
            s=assign(instruction,o[0],f'c.or8({read(instruction,o[0])} as u8,{read(instruction,o[1])} as u8) as u32')
        elif m=='wait':s='c.x87.wait()?;'
        elif m=='fnstcw':s=f'c.write16({location(instruction,o[0])},c.x87.control)?;'
        elif m=='fldcw':s=f'c.x87.control=c.read16({location(instruction,o[0])})?;'
        elif m=='fistp' and o[0].size==8:s=f'let converted=c.x87.pop_i64()?; c.write64({location(instruction,o[0])},converted)?;'
        elif m=='leave':s='c.regs[4]=c.regs[5]; c.regs[5]=c.pop32()?;'
        elif m=='ret' and not o:s='c.eip=c.pop32()?; return Ok(());'
        else:raise ValueError(f'Unsupported instruction at {instruction.address:x}: {m}')
        lines.append(f'// Source VA {instruction.address:#010x}: {m}.')
        lines.append(s)
    lines.append('}')
    return '\n'.join(lines)+'\n'


def finite80(value):
    """Construct exact extended values from binary64 bit fields, without float arithmetic."""
    bits=int.from_bytes(struct.pack('<d',value),'little');sign=bits>>63
    exponent=(bits>>52)&0x7FF;fraction=bits&((1<<52)-1)
    if exponent==0:
        if not fraction:return sign<<79
        leading=fraction.bit_length()-1
        return (sign<<79)|((leading-1074+16383)<<64)|(fraction<<(63-leading))
    return (sign<<79)|((exponent-1023+16383)<<64)|(((1<<52)|fraction)<<11)


def inputs():
    values=[finite80(v) for v in [0.0,-0.0,1.5,-1.5,2147483648.0,-2147483649.0,2**40+0.5,-2**40-0.5]]
    values += [(0x4034<<64)|0x8000000000000400, (1<<79)|(0x4034<<64)|0x8000000000000400,
               (0x403E<<64)|(1<<63),(1<<79)|(0x403E<<64)|(1<<63),
               (0x403F<<64)|(1<<63),(0x7FFF<<64)|(1<<63),
               (0x7FFF<<64)|0xC000000000000000]
    controls=[p|r for p in [0x7F,0x27F,0x37F] for r in [0,0x400,0x800,0xC00]]
    rows=[dict(value80=f'{v:020x}',control=c) for v in values for c in controls]
    rng=random.Random(20261117)
    for _ in range(512):
        v=(rng.getrandbits(1)<<79)|((16383+rng.randrange(-70,65))<<64)|(1<<63)|rng.getrandbits(63)
        rows.append(dict(value80=f'{v:020x}',control=rng.choice(controls)))
    return rows


def reference(code, row):
    """Group: isolated original. No files, APIs or instructions outside the helper."""
    machine=Uc(UC_ARCH_X86,UC_MODE_32)
    machine.mem_map(0x470000,0x1000);machine.mem_write(ADDRESS,code)
    machine.mem_map(0x100000,0x40000)
    machine.mem_write(0x104000,int(row['value80'],16).to_bytes(10,'little'))
    machine.mem_write(0x100000,bytes.fromhex('db2d')+struct.pack('<I',0x104000))
    machine.reg_write(x86.UC_X86_REG_FPCW,row['control'])
    machine.emu_start(0x100000,0x100006,count=1)
    row['initial_status']=machine.reg_read(x86.UC_X86_REG_FPSW)&0x3F
    row['regs']=[0x87654321,0x10203040,0x11223344,0x55667788,0x120000,0x12345678,0xAABBCCDD,0xEEFF0011]
    for reg,value in zip(REGS,row['regs']):machine.reg_write(getattr(x86,'UC_X86_REG_'+reg.upper()),value)
    machine.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    machine.mem_write(0x120000,struct.pack('<I',0xFFFFFFFE))
    machine.emu_start(ADDRESS,0xFFFFFFFE,count=100)
    return dict(regs=[machine.reg_read(getattr(x86,'UC_X86_REG_'+reg.upper())) for reg in REGS],
                flags=machine.reg_read(x86.UC_X86_REG_EFLAGS)&0x8C5,
                eip=machine.reg_read(x86.UC_X86_REG_EIP),control=machine.reg_read(x86.UC_X86_REG_FPCW),
                status=machine.reg_read(x86.UC_X86_REG_FPSW)&0x3F,
                frame=list(machine.mem_read(0x11FFE0,0x30)))


def hardware_reference(rows, output, tools):
    """Group: second oracle. Author-written x87 probe, never game instructions."""
    c=['#include <stdint.h>','#include <stdio.h>',
       'int main(void){']
    for index,row in enumerate(rows):
        raw=int(row['value80'],16).to_bytes(10,'little')
        c += ['{unsigned char value[10]={'+','.join(str(b) for b in raw)+'};',
              f'uint16_t initial={row["control"]},temporary=initial|0xC00,sw=0,oldsw=0,restored=0;int64_t result=0;',
              '__asm__ volatile("fninit; fldcw %4; fldt %5; fnstsw %0; fldcw %6; fistpll %1; fnstsw %2; fldcw %4; fnstcw %3" : "=m"(oldsw),"=m"(result),"=m"(sw),"=m"(restored) : "m"(initial),"m"(value),"m"(temporary) : "st","memory");',
              f'printf("{index} %llu %u %u %u\\n",(unsigned long long)(uint64_t)result,sw&0x3F,oldsw&0x3F,restored);}}']
    c+=['return 0;}']
    source=output/'hardware-oracle.c';source.write_text('\n'.join(c),encoding='utf-8')
    exe=output/'hardware-oracle.exe';env=os.environ.copy()
    run([tools.parent/'w64devkit/w64devkit/bin/gcc.exe','-O1',source,'-o',exe],output/'hardware-build.log',env)
    stdout,_=run([exe],output/'hardware-run.log',env)
    results=[list(map(int,line.split())) for line in stdout.splitlines()]
    if len(results)!=len(rows):raise ValueError('Missing hardware results')
    return results


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,required=True);parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();source=args.source.resolve(strict=True);output=args.output.resolve()
    project=Path(__file__).resolve().parents[1];tools=Path(r'C:\Decompiler\Projects\tools\rbo-native')
    if project/'out' not in output.parents or source.parent in output.parents:parser.error('Use a new project/out destination')
    raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Wrong source hash')
    code=pefile.PE(data=raw).get_data(ADDRESS-0x400000,0x27)
    generated=lift(code);rows=inputs();expected=[reference(code,row) for row in rows]
    output.mkdir(parents=True,exist_ok=False);(output/'src/groups/x87_conversion').mkdir(parents=True)
    (output/'src/groups/x87_conversion/helper.rs').write_text(generated,encoding='utf-8')
    (output/'inputs.json').write_text(json.dumps(rows),encoding='utf-8')
    (output/'Cargo.toml').write_text('[package]\nname="rbo-rust-conversion-probe"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\nserde_json="=1.0.145"\nrbo-x87-experiment={path="'+(project/'crates/rbo-x87-experiment').as_posix()+'"}\n',encoding='utf-8')
    main_source='''use rbo_x87_experiment::Context;
#[path="groups/x87_conversion/helper.rs"] mod helper;
fn main() -> Result<(),Box<dyn std::error::Error>> {
let rows:serde_json::Value=serde_json::from_str(include_str!("../inputs.json"))?;
for row in rows.as_array().unwrap() {
 let v=u128::from_str_radix(row["value80"].as_str().unwrap(),16)?;
 let mut c=Context::new(row["control"].as_u64().unwrap() as u16,v)?;
 c.x87.status=row["initial_status"].as_u64().unwrap() as u16;
 for i in 0..8 { c.regs[i]=row["regs"][i].as_u64().unwrap() as u32; }
 c.write32(0x120000,0xFFFFFFFE)?;
 helper::translated_helper(&mut c)?;
 println!("{}",serde_json::json!({"regs":c.regs,"flags":c.flags&0x8C5,"eip":c.eip,"control":c.x87.control,"status":c.x87.status&0x3F,"frame":&c.memory[0x11FFE0..0x120010]}));
} Ok(()) }
'''
    (output/'src/main.rs').write_text(main_source,encoding='utf-8')
    env=os.environ.copy();env['CARGO_HOME']=str(tools/'rust/cargo');env['RUSTUP_HOME']=str(tools/'rust/rustup')
    run([tools/'rust/cargo/bin/rustfmt.exe','--edition','2021',output/'src/main.rs'],output/'format.log',env)
    stdout,_=run([tools/'rust/cargo/bin/cargo.exe','+1.100.0','run','--release','--manifest-path',output/'Cargo.toml'],output/'build-run.log',env)
    observed=[json.loads(line) for line in stdout.splitlines()]
    if len(observed)!=len(expected):raise ValueError('Missing probe results')
    hardware=hardware_reference(rows,output,tools)
    failures=[];unicorn_status_disagreements=[]
    for i,(want,got,native) in enumerate(zip(expected,observed,hardware)):
        diff={k:dict(expected=v,observed=got.get(k)) for k,v in want.items() if k!='status' and got.get(k)!=v}
        if native[0]!=i:raise ValueError('Hardware case order changed')
        if native[3]!=rows[i]['initial_status']:
            diff['hardware_initial_status']=dict(expected=native[3],observed=rows[i]['initial_status'])
        converted=got['regs'][0]|(got['regs'][2]<<32)
        for name,e,g in [('integer',native[1],converted),('status',native[2],got['status']),('control',native[4],got['control'])]:
            if e!=g:diff['hardware_'+name]=dict(expected=e,observed=g)
        if want['status']!=native[2]:
            unicorn_status_disagreements.append(dict(case=i,unicorn=want['status'],hardware=native[2]))
        if diff:failures.append(dict(case=i,input=rows[i],differences=diff))
    report=dict(source_sha256=SOURCE_HASH,function_sha256=hashlib.sha256(code).hexdigest(),generated_sha256=hashlib.sha256((output/'src/groups/x87_conversion/helper.rs').read_bytes()).hexdigest(),
                generator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                backend_sha256=hashlib.sha256((project/'crates/rbo-x87-experiment/src/lib.rs').read_bytes()).hexdigest(),
                generated_lock_sha256=hashlib.sha256((output/'Cargo.lock').read_bytes()).hexdigest(),
                address=hex(ADDRESS),cases=len(rows),passed=len(rows)-len(failures),failures=failures,
                generated_language='Rust AOT; checked experimental context and APFloat conversion',
                compared=['all 8 general registers','defined integer flags','return PC','control word','exception bits 0..5','48-byte stack window including guards'],
                reference_policy='Unicorn for original helper registers/stack/control; separately authored native x87 for integer and exception bits',
                unicorn_status_disagreements=unicorn_status_disagreements,
                limitations=['masked exceptions only','no full x87 stack/tag/FIP/FDP/C1 contract','only this instruction subset','no game startup'],
                original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH)
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Rust AOT helper: {report['passed']}/{report['cases']}; {len(failures)} mismatches")
    if failures or not report['original_unchanged']:raise SystemExit(1)


if __name__=='__main__':main()
