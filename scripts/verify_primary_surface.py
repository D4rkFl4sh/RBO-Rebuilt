"""Compare source-AOT primary DDSURFACEDESC2 with SDK x86/x64 surface queries."""
import argparse,json,subprocess
from pathlib import Path
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('verification','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New output under project/out required')
    out.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin');refs=[]
    for bits,cc in [(32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')]:
        exe=out/f'surface-{bits}.exe';subprocess.run([str(tools/cc),str(project/'tests/fixtures/ddraw_surface_reference.c'),'-o',str(exe)],capture_output=True,check=True);refs.append(json.loads(subprocess.check_output([str(exe)],text=True,timeout=20)))
    v=json.loads(a.verification.read_text(encoding='utf-8-sig'));actual=bytes(v['primary_surface_descriptor'])
    x86=bytes.fromhex(refs[0]['surfaces'][1]['descriptor_hex']);raw=bytes.fromhex(refs[1]['surfaces'][1]['descriptor_hex'])
    if len(raw)!=136 or raw[40:48]!=bytes(8):raise ValueError('Unexpected native surface pointer/layout')
    x64=(124).to_bytes(4,'little')+raw[4:36]+bytes(4)+raw[48:132]
    matches=[actual==x86,actual==x64];passed=all(matches) and all(r['cooperation']==0 and all(s['created']==s['color_key']==s['queried']==s['clipper_created']==s['clipper_window']==s['clipper_attached']==0 for s in r['surfaces']) for r in refs)
    report=dict(passed=passed,full_descriptor_matches_x86=matches[0],full_descriptor_matches_x64=matches[1],creation_color_key_query_native_success=passed,scope='Native primary surface creation/color-key/124-byte descriptor on this host; no drawing, blit or presentation')
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n');print('Primary surface SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)
if __name__=='__main__':main()
