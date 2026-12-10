"""Check declared RGB projection, actual native textures and source format records."""
import argparse
import json
import struct
import subprocess
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verification',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('Use a new directory under project/out')
    out.mkdir();v=json.loads(a.verification.read_text(encoding='utf-8-sig'))
    callbacks=[c for c in v['graphics_callbacks'] if c['target']==0x40efd0]
    actual=[bytes(c['instance']) for c in callbacks]
    table=bytes(v['texture_formats']['table']);results=[]
    for arch,cc in [('x86','i686-w64-mingw32-gcc.exe'),('x64','gcc.exe')]:
        exe=out/f'textures-{arch}.exe'
        subprocess.run([str(Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')/cc),str(project/'tests/fixtures/d3d9_texture_reference.c'),'-o',str(exe)],capture_output=True,check=True)
        r=json.loads(subprocess.check_output([str(exe)],text=True,timeout=30))
        (out/f'textures-{arch}.json').write_text(json.dumps(r,indent=2)+'\n',encoding='utf-8')
        supported=[f for f in r['formats'] if f['support']==0]
        expected=[bytes.fromhex(f['pixel_format_hex']) for f in supported]
        records=[]
        for pixel in expected:
            _,_,_,_,red,green,blue,alpha=struct.unpack('<8I',pixel)
            records.append(bytes([0,0,alpha.bit_count(),red.bit_count(),green.bit_count(),blue.bit_count(),0,0])+struct.pack('<I',alpha.bit_count())+pixel)
        checks={
            'all_advertised_formats_match_SDK_bytes':actual==expected and bool(expected),
            'supported_textures_really_allocate':all(f['allocated']==f['described']==0 and f['actual_format']==f['format'] and f['dimensions']==[256,256] for f in supported),
            'source_format_count':v['texture_formats']['count']==len(expected),
            'source_full_44_byte_records':table[:len(records)*44]==b''.join(records),
            'callbacks_continued':all(c['value']==1 for c in callbacks),
        }
        creations=v.get('graphics_platform',{}).get('native_textures',[])
        if creations:
            by_id={f['format']:f for f in supported}
            checks['runtime_native_texture_full_descriptors']=all(
                fmt in by_id and struct.pack('<8I',*desc)==bytes.fromhex(by_id[fmt]['native_description_hex'])
                for _,fmt,desc in creations)
            releases={s['request']['DrawSurfaceRelease']['object']:s['result'] for s in v['services'] if 'DrawSurfaceRelease' in s['request']}
            final=v.get('graphics_initialization_return',{}).get('scratch_texture')
            host_release=['texture9',0] in v.get('graphics_platform',{}).get('cleanup_counts',[])
            checks['runtime_textures_released_by_source_or_final_host_cleanup']=all(
                releases.get(identity)==0 or (identity==final and host_release) for identity,_,_ in creations)
        results.append(dict(architecture=arch,passed=all(checks.values()),checks=checks))
    passed=all(r['passed'] for r in results)
    (out/'results.json').write_text(json.dumps(dict(passed=passed,results=results,scope='RGB projection/source records/native managed texture descriptors; lock/upload/drawing remain pending'),indent=2)+'\n',encoding='utf-8')
    print('Texture formats SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
