"""Compare recorded native matrices/viewport with independent SDK x86/x64 APIs."""
import argparse
import json
import subprocess
from pathlib import Path


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verification',type=Path,required=True);p.add_argument('--output',type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('Use a new directory under project/out')
    out.mkdir();v=json.loads(a.verification.read_text(encoding='utf-8-sig'));commands=[];expected=[]
    for call in v['services']:
        for name,r in call['request'].items() if isinstance(call['request'],dict) else []:
            if name=='Direct3DSetTransform':
                commands.append('T '+' '.join(map(str,[r['state'],*r['matrix']])));expected.append((call['result'],r['matrix']))
            elif name=='Direct3DSetViewport':
                commands.append('V '+' '.join(map(str,r['viewport'])));expected.append((call['result'],r['viewport']))
            elif name=='Direct3DDisableStencil':
                commands.append('R 0');expected.append((call['result'],[0]))
            elif name=='Direct3DClearTexture':
                commands.append('N 0');expected.append((call['result'],[0]))
            elif name=='Direct3DRenderState':
                commands.append(f"B {r['state']} {r['value']}");expected.append((call['result'],[5,6] if (r['state'],r['value'])==(19,12) else [r['value']]))
            elif name=='Direct3DTextureState':
                if r['stage']!=0:raise ValueError('Only stage0 verified')
                commands.append(f"S {r['state']} {r['value']}");expected.append((call['result'],[r['value']]* (2 if r['state']==12 else 1)))
    if len(expected)<4:raise ValueError('Expected at least initial transforms/viewport')
    results=[]
    for arch,cc in [('x86','i686-w64-mingw32-gcc.exe'),('x64','gcc.exe')]:
        exe=out/f'state-{arch}.exe'
        subprocess.run([str(Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')/cc),str(project/'tests/fixtures/d3d9_state_reference.c'),'-o',str(exe)],capture_output=True,check=True)
        raw=subprocess.run([str(exe)],input='\n'.join(commands)+'\n',text=True,capture_output=True,check=True,timeout=30)
        values=json.loads(raw.stdout);passed=len(values)==len(expected) and all(r['set']==r['get']==e[0]==0 and r['values']==e[1] for r,e in zip(values,expected))
        results.append(dict(architecture=arch,passed=passed,calls=values))
    passed=all(r['passed'] for r in results)
    (out/'results.json').write_text(json.dumps(dict(passed=passed,results=results,scope='WORLD1->WORLD256, VIEW/PROJECTION and viewport byte-preserving setters/readback; no transformed pixels tested'),indent=2)+'\n',encoding='utf-8')
    print('Matrices/viewport SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
