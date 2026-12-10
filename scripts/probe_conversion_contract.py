"""Reference check and optional unchanged-candidate comparison of the x87 helper."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import importlib.util
import os
import subprocess

import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, x86_const as x86
from evaluate_real_function import SOURCE_HASH
from evaluate_translators import run


def translated_probe(code, inputs, expected, output):
    """Group: candidate evaluation. Generated body stays local and unchanged."""
    tools=Path(r'C:\Decompiler\Projects\tools\rbo-native');root=tools/'pcrecomp'
    commit=subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD'],text=True).strip()
    if commit!='837e037f4cde5f077e47033875df48d224185a01':
        raise ValueError('Unexpected candidate revision')
    spec=importlib.util.spec_from_file_location('conversion_lifter',root/'tools/lift/lift32_cpu.py')
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    generated=module.Lifter(None,0x500000).lift_function(code,0x47010C)
    folder=output/'groups/x87_conversion';folder.mkdir(parents=True)
    (folder/'helper.inc').write_text('/* x87 conversion helper at 0x0047010C. Candidate translation; known CW/rounding gaps. */\n'+generated,encoding='utf-8')
    c=['#include <windows.h>','#include <stdio.h>','#include "cpu.h"',
       '#include "groups/x87_conversion/helper.inc"',
       'int main(void){void*memory=VirtualAlloc((void*)0x100000,0x40000,MEM_RESERVE|MEM_COMMIT,PAGE_READWRITE);if(memory!=(void*)0x100000)return 2;']
    for index,(value,control) in enumerate(inputs):
        c+=['{CPU s={0};CPU*c=&s;memset(memory,0,0x40000);',
            'c->esp=0x120000;c->ebp=0x12345678;wr32(c->esp,0xFFFFFFFE);',
            f'fpush(c,{value.hex()});', 'L_0047010C(c);',
            f'printf("{index} %u %u %u %u %u %u %u\\n",c->eax,c->edx,c->esp,c->ebp,eflags_pack(c)&0x8C5u,rd16(0x11FFFA),rd16(0x11FFF8));}}']
    c+=['VirtualFree(memory,0,MEM_RELEASE);return 0;}']
    source=output/'candidate.c';source.write_text('\n'.join(c),encoding='utf-8')
    exe=output/'candidate.exe';env=os.environ.copy()
    run([tools.parent/'w64devkit/w64devkit/bin/gcc.exe','-O1',source,'-I',root/'runtime/recomp32_cpu','-lm','-o',exe],output/'candidate-build.log',env)
    stdout,_=run([exe],output/'candidate-run.log',env)
    observed=[list(map(int,line.split())) for line in stdout.splitlines()]
    if len(observed)!=len(expected):raise ValueError('Missing candidate results')
    names=['eax','edx','esp','ebp','defined_flags','saved_control','temporary_control']
    differences=[]
    for index,(got,want) in enumerate(zip(observed,expected)):
        if got[0]!=index:raise ValueError('Unexpected case order')
        diff={name:dict(expected=e,observed=g) for name,e,g in zip(names,want,got[1:]) if e!=g}
        if diff:differences.append(dict(case=index,value=inputs[index][0],control=inputs[index][1],differences=diff))
    return dict(commit=commit,cases=len(inputs),passed=len(inputs)-len(differences),failures=differences,
                limitation='Candidate has no caller CW state; comparison includes observable saved CW memory, not an invented CW implementation')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--pcrecomp',action='store_true',help='Also compile and compare pinned candidate, preserving mismatches')
    args=parser.parse_args();source=args.source.resolve(strict=True);output=args.output.resolve()
    project=Path(__file__).resolve().parents[1]
    if project/'out' not in output.parents or source.parent in output.parents:
        parser.error('New project/out destination outside source required')
    raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:
        parser.error('Unexpected base executable hash')
    pe=pefile.PE(data=raw);address=0x47010C
    code=pe.get_data(address-0x400000,0x27)
    failures=[];count=0;inputs=[];states=[]
    # Group: reference preparation. Only a finite double is loaded before the helper.
    for precision in [0x007F,0x027F,0x037F]:
        for rounding in [0,0x400,0x800,0xC00]:
            control=precision|rounding
            for value in [0.0,-0.0,1.5,-1.5,2147483648.0,-2147483649.0,2**40+0.5,-2**40-0.5]:
                machine=Uc(UC_ARCH_X86,UC_MODE_32)
                machine.mem_map(0x470000,0x1000);machine.mem_write(address,code)
                machine.mem_map(0x100000,0x40000)
                machine.mem_write(0x104000,struct.pack('<d',value))
                machine.mem_write(0x100000,bytes.fromhex('dd05')+struct.pack('<I',0x104000))
                machine.reg_write(x86.UC_X86_REG_FPCW,control)
                machine.emu_start(0x100000,0x100006,count=1)
                machine.reg_write(x86.UC_X86_REG_ESP,0x120000)
                machine.reg_write(x86.UC_X86_REG_EBP,0x12345678)
                machine.mem_write(0x120000,struct.pack('<I',0xFFFFFFFE))
                machine.emu_start(address,0xFFFFFFFE,count=100)
                result=(machine.reg_read(x86.UC_X86_REG_EDX)<<32)|machine.reg_read(x86.UC_X86_REG_EAX)
                expected=int(value)&((1<<64)-1)
                ok=(result==expected and machine.reg_read(x86.UC_X86_REG_EIP)==0xFFFFFFFE
                    and machine.reg_read(x86.UC_X86_REG_FPCW)==control
                    and machine.reg_read(x86.UC_X86_REG_ESP)==0x120004
                    and machine.reg_read(x86.UC_X86_REG_EBP)==0x12345678)
                count+=1
                inputs.append((value,control))
                states.append([machine.reg_read(x86.UC_X86_REG_EAX),machine.reg_read(x86.UC_X86_REG_EDX),
                    machine.reg_read(x86.UC_X86_REG_ESP),machine.reg_read(x86.UC_X86_REG_EBP),
                    machine.reg_read(x86.UC_X86_REG_EFLAGS)&0x8C5,
                    int.from_bytes(machine.mem_read(0x11FFFA,2),'little'),
                    int.from_bytes(machine.mem_read(0x11FFF8,2),'little')])
                if not ok:failures.append(dict(value=value,control=control,result=result,expected=expected))
    report=dict(source_sha256=SOURCE_HASH,address=hex(address),cases=count,passed=count-len(failures),
                failures=failures,reference_only=not args.pcrecomp,translated_helper_validated=False,
                scope='finite binary64 input, original helper truncates to int64; preserves caller CW/EBP/ESP',
                original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH)
    output.mkdir(parents=True,exist_ok=False)
    if args.pcrecomp:
        report['candidate']=translated_probe(code,inputs,states,output)
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(report,indent=2))
    if failures:raise SystemExit(1)


if __name__=='__main__':main()
