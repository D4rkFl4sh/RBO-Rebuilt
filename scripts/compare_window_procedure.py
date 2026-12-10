"""Compare the real base WndProc AOT with isolated x86, using explicit API contracts."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_32
from capstone.x86_const import X86_EFLAGS_MODIFY_AF, X86_EFLAGS_RESET_AF, X86_EFLAGS_SET_AF, X86_EFLAGS_UNDEFINED_AF
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, x86_const as x86
from compare_initialization import REGS, INITIAL
from evaluate_real_function import SOURCE_HASH


def reference(raw, manifest, case):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    uc.mem_map(0x70000000,0x10000);uc.mem_map(0x20000000,0x10000)
    imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    uc.mem_write(0x26AB018,bytes(0x2118))
    for address,value in case['patches']:uc.mem_write(address,struct.pack('<I',value))
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    sp=INITIAL[4]-20;uc.reg_write(x86.UC_X86_REG_ESP,sp)
    uc.mem_write(sp,struct.pack('<5I',0xFFFFFFF0,*case['args']))
    services=[];af_defined=True
    decoder=Cs(CS_ARCH_X86,CS_MODE_32);decoder.detail=True
    def hook(machine,address,size,unused):
        nonlocal af_defined
        if address not in imports:
            instruction=next(decoder.disasm(bytes(uc.mem_read(address,size)),address))
            if instruction.eflags & X86_EFLAGS_UNDEFINED_AF:af_defined=False
            elif instruction.eflags & (X86_EFLAGS_MODIFY_AF|X86_EFLAGS_RESET_AF|X86_EFLAGS_SET_AF):af_defined=True
            return
        name=imports[address]['name'];esp=uc.reg_read(x86.UC_X86_REG_ESP)
        arg=lambda i:struct.unpack('<I',uc.mem_read(esp+4+i*4,4))[0]
        if name=='DefWindowProcA':
            request={'DefWindowProc':dict(zip(('window','message','wparam','lparam'),[arg(i) for i in range(4)]))};value=0x87654321;cleanup=16
        elif name=='ShowCursor':request={'ShowCursor':dict(show=arg(0)!=0)};value=1;cleanup=4
        elif name=='PostQuitMessage':request={'PostQuitMessage':dict(code=struct.unpack('<i',struct.pack('<I',arg(0)))[0])};value=0;cleanup=4
        else:raise ValueError('Unexpected reference service '+str(name))
        services.append(dict(pc=address,request=request,result=value))
        ret=struct.unpack('<I',uc.mem_read(esp,4))[0]
        uc.reg_write(x86.UC_X86_REG_EAX,value);uc.reg_write(x86.UC_X86_REG_ESP,esp+4+cleanup);uc.reg_write(x86.UC_X86_REG_EIP,ret)
    uc.hook_add(UC_HOOK_CODE,hook)
    uc.emu_start(0x46DD70,0xFFFFFFF0,count=10000)
    if uc.reg_read(x86.UC_X86_REG_EIP)!=0xFFFFFFF0:raise ValueError('Reference did not return')
    regs=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS]
    return dict(value=regs[0],registers=regs,flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),handler_state=[struct.unpack('<I',uc.mem_read(a,4))[0] for a in (0xd7d104,0xd7d108,0xd7d0fc,0xd7d100)],memory_sha256=hashlib.sha256(uc.mem_read(0x26AB018,0x2118)).hexdigest(),services=services),af_defined


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    parser.add_argument('--engine-handler',action='store_true')
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source hash')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'))
    # Exercise normalized jump tables and all low message values with empty slots.
    # Calls to unimplemented registered handlers are a separate fail-visible case.
    cases=[dict(args=[0x10004,msg,0x89abcdef,0xfedc1234],patches=[]) for msg in range(0x450)]
    cases += [dict(args=[0x10004,msg,w,l],patches=[[0x26ab1d0,0x10004]]) for msg in (0x200,0x201,0x202,0x204,0x205,0x311,0x312,0x8001,0xffffffff) for w,l in ((0,0),(0xffffffff,0xffffffff),(0x10004,0x80007fff))]
    if args.engine_handler:
        cases=[]
        for active in (0,1,0xffffffff):
            for config in (0,1,2):
                for msg,w in [(0x1c,0),(0x1c,1),(0x1c,2),(0x216,0),(0x100,0x41),(0x100,0x71),(0x8001,0),(0xffffffff,0)]:
                    cases.append(dict(args=[0x10004,msg,w,0xfedc1234],patches=[[0x26ab018,0x438d70],[0xd7d104,active],[0x4940b0,config],[0xd7d108,0xa5a5a5a5],[0xd7d0fc,0xa5a5a5a5],[0xd7d100,0xa5a5a5a5]]))
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,timeout=120,check=True)
    observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Observation count mismatch')
    failures=[];undefined_af_differences=[]
    for index,(case,actual) in enumerate(zip(cases,observed)):
        expected,af_defined=reference(raw,manifest,case)
        if not af_defined:
            if (expected['flags']^actual['flags'])&16:undefined_af_differences.append(dict(index=index,expected_flags=expected['flags'],observed_flags=actual['flags']))
            # XOR/TEST/AND leave AF undefined. This function never reads AF;
            # retain raw differences separately rather than forcing Unicorn's choice.
            expected['flags'] &= ~16;actual['flags'] &= ~16
        if actual!=expected:failures.append(dict(index=index,case=case,expected=expected,observed=actual))
    unknown=dict(args=[0x10004,0x8001,0,0],patches=[[0x26ab018,0xdead1234]])
    fail=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps([unknown]),capture_output=True,text=True,timeout=15)
    rejected=fail.returncode!=0 and 'Untranslated target dead1234' in fail.stderr
    partial_rejected=None
    if args.engine_handler:
        partial=dict(args=[0x10004,0x100,0x70,0],patches=[[0x26ab018,0x438d70]])
        failure=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps([partial]),capture_output=True,text=True,timeout=15)
        partial_rejected=failure.returncode!=0 and 'Untranslated target 00438d30' in failure.stderr
        if not partial_rejected:raise ValueError('Unimplemented F1 handler must fail visibly')
    report=dict(unimplemented_handler_path_rejected=partial_rejected,total=len(cases),passed=len(cases)-len(failures),failures=failures,undefined_af_differences=undefined_af_differences,unknown_handler_rejected=rejected,original_unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH,
                scope=('Real WndProc with selected paths of registered 0x438D70; other handler targets remain unsupported' if args.engine_handler else 'Real WndProc empty handler slots')+'; explicit API contracts, not native game initialization')
    output.mkdir();(output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Window procedure differential: {report['passed']}/{report['total']}; unknown handler rejected: {rejected}")
    if failures or not rejected:raise SystemExit(1)


if __name__=='__main__':main()
