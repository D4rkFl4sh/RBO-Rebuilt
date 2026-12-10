"""Compare authenticated Rust icon creation with Win32 LoadIconA resource-only DLL.

All extracted images, resource objects, DLLs, fingerprints and reports stay in out.
The original executable is read as data only, never loaded or run as a process.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import pefile
from evaluate_real_function import SOURCE_HASH


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    parser.add_argument('--tools',type=Path,default=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin'))
    args=parser.parse_args();project=Path(__file__).resolve().parents[1]
    output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output directory under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source identity')
    pe=pefile.PE(data=raw);resources={}
    for kind in pe.DIRECTORY_ENTRY_RESOURCE.entries:
        if kind.id not in (3,14):continue
        for item in kind.directory.entries:
            for language in item.directory.entries:
                data=language.data.struct
                resources[kind.id,item.id,language.id]=pe.get_data(data.OffsetToData,data.Size)
    group=resources[14,101,1041]
    if len(group)!=20 or group[:6]!=struct.pack('<3H',0,1,1):raise ValueError('Reference requires known single-image group')
    image_id=struct.unpack_from('<H',group,18)[0];image=resources[3,image_id,1041]
    if struct.unpack_from('<I',group,14)[0]!=len(image):raise ValueError('Invalid source icon size')
    output.mkdir()
    (output/'fixture.ico').write_bytes(group[:6]+group[6:18]+struct.pack('<I',22)+image)
    (output/'icon.rc').write_text('LANGUAGE 17, 1\n101 ICON "fixture.ico"\n',encoding='ascii')
    env=os.environ.copy();env['PATH']=str(args.tools.resolve())+os.pathsep+env.get('PATH','')
    def run(command):
        return subprocess.run(list(map(str,command)),cwd=output,env=env,capture_output=True,text=True,errors='replace',check=True,timeout=60)
    windres=args.tools.resolve()/'windres.exe';gcc=args.tools.resolve()/'gcc.exe'
    run([windres,'-i','icon.rc','-o','icon.o','-O','coff'])
    run([gcc,'-shared','-nostdlib','-Wl,--entry,0','icon.o','-o','icon-data.dll'])
    # Confirm the compiler did not alter the resource bitmap fed to LoadIconA.
    dll=pefile.PE(str(output/'icon-data.dll'));compiled=[]
    for kind in dll.DIRECTORY_ENTRY_RESOURCE.entries:
        if kind.id==3:
            for item in kind.directory.entries:
                for language in item.directory.entries:
                    data=language.data.struct;compiled.append(dll.get_data(data.OffsetToData,data.Size))
    if compiled!=[image]:raise ValueError('Resource compiler changed source image')
    run([gcc,project/'tests/fixtures/icon_load_reference.c','-o','icon-reference.exe','-luser32','-lgdi32'])
    native=run([output/'icon-reference.exe',output/'icon-data.dll','color.bgra','mask.bgra'])
    width,height=map(int,native.stdout.split())
    expected=dict(width=width,height=height,color_sha256=hashlib.sha256((output/'color.bgra').read_bytes()).hexdigest(),mask_sha256=hashlib.sha256((output/'mask.bgra').read_bytes()).hexdigest())
    rust=run([project/'target/debug/examples/source_icon_probe.exe',args.build.resolve()])
    observed=json.loads(rust.stdout)
    passed=all(observed.get(k)==v for k,v in expected.items()) and observed['cache_identity_preserved']
    unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH
    report=dict(passed=passed and unchanged,expected=expected,observed=observed,original_executable_unchanged=unchanged,
                resource_compiler_image_unchanged=True,
                tools={str(path):run([path,'--version']).stdout.splitlines()[0] for path in (gcc,windres)},
                scope='Identified single 32x32 icon: normalized color/mask pixels and cache identity vs LoadIconA on data-only derived DLL; not game presentation or general resources')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Source icon pixels/cache vs LoadIconA:',report['passed'])
    if not report['passed']:raise SystemExit(1)


if __name__=='__main__':main()
