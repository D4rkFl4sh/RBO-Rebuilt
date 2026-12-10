"""Check native windowed D3D9 device/target against independent x86/x64 SDK.

No game drawing/presentation asserted. The DirectDraw target identity is a
declared facade association; pixel transfer between APIs remains pending.
"""
import argparse
import json
import struct
import subprocess
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verification',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True)
    a=p.parse_args(); project=Path(__file__).resolve().parents[1]; out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():
        p.error('Use a new directory under project/out')
    out.mkdir();v=json.loads(a.verification.read_text(encoding='utf-8-sig'))
    devices=v['graphics_platform']['native_devices']
    if len(devices)!=1 or not devices[0][1]:
        raise ValueError('Expected exactly one real D3D9 facade device')
    identity,_,target,desc=devices[0]; actual=struct.pack('<8I',*desc)
    checks=[]
    for arch,cc in [('x86','i686-w64-mingw32-gcc.exe'),('x64','gcc.exe')]:
        exe=out/f'device-{arch}.exe'
        subprocess.run([str(Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')/cc),str(project/'tests/fixtures/d3d9_device_reference.c'),'-o',str(exe)],capture_output=True,check=True)
        r=json.loads(subprocess.check_output([str(exe)],text=True,timeout=30))
        (out/f'device-{arch}.json').write_text(json.dumps(r,indent=2)+'\n',encoding='utf-8')
        comparisons={
            'device_and_target_query_succeeded':r['created']==r['target_get']==r['target_described']==0,
            'full_32_byte_target_matches_SDK':actual==bytes.fromhex(r['target_descriptor_hex']),
            'source_accepted_device':v['direct3d_device']==dict(object=identity,hresult=0,result=1),
            'own_DirectDraw_target_associated':target==v['render_buffer']['object'],
            'windowed_X8R8G8B8_640x480':desc[0]==22 and desc[6:]==[640,480],
        }
        depths=v['graphics_platform'].get('native_depths')
        if depths is not None:
            comparisons['runtime_depth_is_attached_D16']=len(depths)==1 and depths[0][0]==identity and depths[0][1] is not None
            comparisons['full_32_byte_bound_depth_matches_SDK']=comparisons['runtime_depth_is_attached_D16'] and struct.pack('<8I',*depths[0][1])==bytes.fromhex(r['bound_depth_descriptor_hex'])
            comparisons['SDK_bound_depth_query_and_clear_succeeded']=r['bound_depth_get']==r['bound_depth_described']==r['clear']==0
        checks.append(dict(architecture=arch,passed=all(comparisons.values()),checks=comparisons))
    passed=all(c['passed'] for c in checks)
    (out/'results.json').write_text(json.dumps(dict(passed=passed,results=checks,scope=__doc__),indent=2)+'\n',encoding='utf-8')
    print('D3D9 device/target SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
