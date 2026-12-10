"""Compare the AOT display query's full guest descriptor with own native x86 C.

SDK/header programs compiled for both architectures validate offsets separately.
All programs query only; no display mode/cooperative level or surfaces are changed.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('build','data-root','output'):parser.add_argument('--'+name,type=Path,required=True)
    parser.add_argument('--tools',type=Path,default=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin'))
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New report directory under project/out required')
    output.mkdir();env=os.environ.copy();env['PATH']=str(args.tools.resolve())+os.pathsep+env.get('PATH','')
    def run(command):return subprocess.run(list(map(str,command)),cwd=output,env=env,capture_output=True,text=True,check=True,timeout=60)
    layouts={};modes={};versions={}
    for bits,compiler in ((32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')):
        compiler=args.tools.resolve()/compiler
        versions[str(compiler)]=run([compiler,'--version']).stdout.splitlines()[0]
        for probe in ('layout','mode'):
            target=output/f'{probe}{bits}.exe'
            run([compiler,project/f'tests/fixtures/ddraw_{probe}_reference.c','-lole32','-o',target])
            result=json.loads(run([target]).stdout)
            (layouts if probe=='layout' else modes)[bits]=result
    expected_layout={32:[4,124,36,72,104,120,12,2],64:[8,136,40,80,112,128,12,2]}
    keys=('pointer_bytes','descriptor_size','surface_offset','pixel_format_offset','caps_offset','texture_stage_offset','get_display_mode_slot','release_slot')
    layout_ok=all([layouts[bits][key] for key in keys]==values for bits,values in expected_layout.items())
    native=json.loads(run([(args.build/'target/debug/rbo-bounded-init.exe').resolve(),'--backend','native','--data-root',args.data_root.resolve()]).stdout)
    requests=native['host_replies']
    create=next(c for c in requests if 'DirectDrawCreate7' in c['request'])
    query=next(c for c in requests if 'DirectDrawGetDisplayMode' in c['request'])
    released=next(c for c in requests if 'DirectDrawRelease' in c['request'])
    if len(query['writes'])!=1:raise ValueError('Query reply must contain exactly one descriptor write')
    guest=bytes(query['writes'][0]['bytes']);c32=bytes.fromhex(modes[32]['descriptor_hex']);c64=bytes.fromhex(modes[64]['descriptor_hex'])
    # Actual native x86 buffer is the primary oracle, not a duplicated Rust mapping.
    descriptor_matches_x86=guest==c32
    native_layout_consistent=(c32[4:36]==c64[4:36] and c32[36:40]==b'\0'*4 and c64[40:48]==b'\0'*8 and c32[40:]==c64[48:132])
    # Caller pushes bits-pointer, height-pointer, width-pointer (right-to-left).
    expected_display=[modes[32]['bits'],modes[32]['height'],modes[32]['width'],0,0]
    counts_ok=(create['value']==modes[32]['created']==0 and query['value']==modes[32]['queried']==0 and released['value']==modes[32]['released_count'])
    passed=layout_ok and descriptor_matches_x86 and native_layout_consistent and native['display_query']==expected_display and counts_ok
    report=dict(passed=passed,layouts=layouts,descriptor_matches_native_x86=descriptor_matches_x86,native_x86_x64_fields_consistent=native_layout_consistent,
                guest_descriptor_hex=guest.hex(),reference_modes=modes,display=native['display_query'],reference_counts_match=counts_ok,tools=versions,
                scope='Current display query on this host, full x86 DDSURFACEDESC2 and COM reference result; no surfaces/render/audio or general COM/DirectDraw support')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Display query/full native x86 descriptor:',passed,'width/height/bits:',[native['display_query'][2],native['display_query'][1],native['display_query'][0]])
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
