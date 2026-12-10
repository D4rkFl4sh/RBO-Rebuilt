"""Real SystemData.sav reader AOT vs isolated x86 using synthetic local files.

Fixture payloads come from our own words. The original x86 transform builds the
reference encoding, so no recovered game function body is copied into this script.
File API replies are recorded/replayed; this is not independent OS parity.
"""
import argparse
import hashlib
import json
from pathlib import Path
import random
import struct
import subprocess
import pefile
from unicorn import Uc,UC_ARCH_X86,UC_MODE_32,UC_HOOK_CODE,x86_const as x86
from compare_initialization import REGS,INITIAL
from evaluate_real_function import SOURCE_HASH


def cpu(raw):
    pe=pefile.PE(data=raw);uc=Uc(UC_ARCH_X86,UC_MODE_32)
    uc.mem_map(0x400000,pe.OPTIONAL_HEADER.SizeOfImage)
    for section in pe.sections:uc.mem_write(0x400000+section.VirtualAddress,section.get_data())
    for base,size in ((0x70000000,0x10000),(0x72000000,0x1000),(0x20000000,0x10000),(0x7ffde000,0x1000)):uc.mem_map(base,size)
    for name,value in zip(REGS,INITIAL):uc.reg_write(getattr(x86,'UC_X86_REG_'+name.upper()),value)
    uc.reg_write(x86.UC_X86_REG_EFLAGS,0x202)
    uc.mem_write(INITIAL[4],struct.pack('<5I',0xfffffffe,1,0,0x71000000,1))
    return uc


def encoded_fixture(raw,words,seed):
    uc=cpu(raw);uc.mem_write(0x72000000,struct.pack('<I',seed));uc.mem_write(0xae2ed8,struct.pack('<12I',*words))
    uc.mem_write(INITIAL[4],struct.pack('<4I',0xfffffffe,0x72000000,0xae2ed8,48))
    uc.emu_start(0x460190,0xfffffffe,count=10000)
    if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Reference fixture transform did not return')
    encrypted=bytes(uc.mem_read(0xae2ed8,48))
    uc.reg_write(x86.UC_X86_REG_ESP,INITIAL[4]);uc.mem_write(INITIAL[4],struct.pack('<2I',0xfffffffe,0x72000000))
    uc.emu_start(0x45f5d0,0xfffffffe,count=1000)
    if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Reference fixture state function did not return')
    checksum=(sum(words)&0xffffffff)^uc.reg_read(x86.UC_X86_REG_EAX)
    return struct.pack('<I',0)+encrypted+struct.pack('<2I',seed,checksum)


def reference(raw,manifest,case,observed):
    uc=cpu(raw);imports={i['stub']:i for i in manifest['imports']}
    for i in imports.values():
        if i['slot']:uc.mem_write(i['slot'],struct.pack('<I',i['stub']))
    if case['dirty']:uc.mem_write(0xae2ed8,b'\xa5'*48)
    replies=iter(observed['replies']);services=[]
    def read32(address):return struct.unpack('<I',uc.mem_read(address,4))[0]
    def string(address):
        data=bytearray()
        for offset in range(4096):
            byte=uc.mem_read(address+offset,1)[0]
            if byte==0:return data.decode('ascii')
            data.append(byte)
        raise ValueError('Unterminated reference path')
    def hook(machine,address,size,unused):
        if address not in imports:return
        name=imports[address]['name'];sp=uc.reg_read(x86.UC_X86_REG_ESP);arg=lambda i:read32(sp+4+i*4)
        if name=='CreateFileA':
            if (arg(1),arg(2),arg(3),arg(4),arg(5),arg(6))!=(0x80000000,1,0,3,128,0):raise ValueError('Unexpected original file-open ABI')
            request={'OpenRead':dict(path=string(arg(0)),share=arg(2),flags=arg(5))};cleanup=28
        elif name=='GetFileSize':request={'FileSize':dict(handle=arg(0),high=arg(1))};cleanup=8
        elif name=='ReadFile':
            if arg(4)!=0:raise ValueError('Unexpected overlapped read')
            request={'ReadFile':dict(handle=arg(0),destination=arg(1),count=arg(2),read_count=arg(3))};cleanup=20
        elif name=='CloseHandle':request={'CloseHandle':dict(handle=arg(0))};cleanup=4
        else:raise ValueError('Unexpected original service '+str(name))
        reply=next(replies)
        if request!=reply['request']:raise ValueError(f'Original request differs at {address:08x}')
        for write in reply['writes']:uc.mem_write(write['address'],bytes(write['bytes']))
        if reply['last_error'] is not None:uc.mem_write(0x7ffde034,struct.pack('<I',reply['last_error']))
        services.append(dict(pc=address,request=request,result=reply['value']))
        uc.reg_write(x86.UC_X86_REG_EAX,reply['value']);uc.reg_write(x86.UC_X86_REG_ESP,sp+4+cleanup);uc.reg_write(x86.UC_X86_REG_EIP,read32(sp))
    uc.hook_add(UC_HOOK_CODE,hook);uc.emu_start(0x4318b0,0xfffffffe,count=2000000)
    if uc.reg_read(x86.UC_X86_REG_EIP)!=0xfffffffe:raise ValueError('Original SystemData reader did not return')
    if next(replies,None) is not None:raise ValueError('Unused file reply')
    return dict(registers=[uc.reg_read(getattr(x86,'UC_X86_REG_'+name.upper())) for name in REGS],flags=uc.reg_read(x86.UC_X86_REG_EFLAGS),stop_pc=0xfffffffe,words=list(struct.unpack('<12I',uc.mem_read(0xae2ed8,48))),rng_word=read32(0x269ea7c),last_error=read32(0x7ffde034),stack_sha256=hashlib.sha256(uc.mem_read(INITIAL[4]-256,276)).hexdigest(),services=services)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    source=args.source.resolve(strict=True);raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source hash')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'));output.mkdir()
    rng=random.Random(0x4318b0);samples=[];defaults=[0,1,2]+[0]*9
    valid=encoded_fixture(raw,list(range(12)),0x12345678)
    for name,data in (('missing',None),('empty',b''),('short',valid[:-1]),('long',valid+b'\0'),('bad_header',b'\x01'+valid[1:]),('bad_checksum',valid[:-1]+bytes([valid[-1]^1])),('bad_payload',valid[:5]+bytes([valid[5]^1])+valid[6:])):
        samples.append((name,data,defaults,0))
    for index,seed in enumerate((0,1,0x12345678,0xffffffff)):
        words=[rng.getrandbits(32) for _ in range(12)]
        samples.append((f'valid_{index}',encoded_fixture(raw,words,seed),words,1))
    samples.append(('valid_zero',encoded_fixture(raw,[0]*12,0),[0]*12,1))
    cases=[];expectations=[];before={}
    for index,(name,data,words,returned) in enumerate(samples):
        root=output/f'fixture-{index:02d}-{name}';directory=root/'Data/SaveData';directory.mkdir(parents=True)
        if data is not None:
            path=directory/'SystemData.sav';path.write_bytes(data);before[str(path)]=hashlib.sha256(data).hexdigest()
        for dirty in (False,True):cases.append(dict(root=str(root),dirty=dirty));expectations.append((name,words,returned))
    run=subprocess.run([str((args.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=120);observed=json.loads(run.stdout)
    if len(observed)!=len(cases):raise ValueError('Observation count mismatch')
    summaries=[];failures=[]
    for index,(case,actual,(name,words,returned)) in enumerate(zip(cases,observed,expectations)):
        expected=reference(raw,manifest,case,actual);got={key:actual['report'][key] for key in ('registers','flags','stop_pc')}
        got.update({key:actual[key] for key in ('words','rng_word','last_error','stack_sha256','services')})
        passed=expected==got and actual['words']==words and actual['report']['registers'][0]==returned
        summaries.append(dict(name=name,dirty=case['dirty'],passed=passed,return_value=actual['report']['registers'][0]))
        if not passed:failures.append(dict(index=index,expected=expected,observed=got,expected_words=words,expected_return=returned))
    fixture_unchanged=all(hashlib.sha256(Path(path).read_bytes()).hexdigest()==digest for path,digest in before.items())
    no_new_files={str(p) for p in output.glob('fixture-*/**/*') if p.is_file()}==set(before)
    report=dict(total=len(cases),passed=sum(c['passed'] for c in summaries),cases=summaries,failures=failures,fixtures_unchanged=fixture_unchanged,no_new_fixture_files=no_new_files,original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH,scope='Real SystemData reader/defaults/transform AOT, synthetic words/encoded by original isolated x86; explicit native file replies replayed; not gameplay or save-game support')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"SystemData differential: {report['passed']}/{report['total']}; unchanged fixtures: {fixture_unchanged and no_new_files}")
    if failures or not fixture_unchanged or not no_new_files:raise SystemExit(1)


if __name__=='__main__':main()
