"""Verify offscreen surface descriptor and native black-fill/readback contract."""
import argparse,json,subprocess
from pathlib import Path
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('verification','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New output under project/out required')
    out.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin');refs=[]
    for bits,cc in [(32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')]:
        exe=out/f'buffer-{bits}.exe';subprocess.run([str(tools/cc),str(project/'tests/fixtures/ddraw_offscreen_reference.c'),'-o',str(exe)],capture_output=True,check=True);refs.append(json.loads(subprocess.check_output([str(exe)],text=True,timeout=20)))
    v=json.loads(a.verification.read_text(encoding='utf-8-sig'));actual=bytes(v['render_buffer']['descriptor']);x86=bytes.fromhex(refs[0]['descriptor_hex']);raw=bytes.fromhex(refs[1]['descriptor_hex'])
    if len(raw)!=136 or raw[40:48]!=bytes(8):raise ValueError('Unexpected native surface descriptor/pointer')
    x64=(124).to_bytes(4,'little')+raw[4:36]+bytes(4)+raw[48:132]
    matches=[actual==x86,actual==x64]
    success=all(all(r[k]==0 for k in ['cooperation','created','color_key','queried','filled','locked','unlocked','nonblack_pixels']) and r['pixels_checked']==640*480 for r in refs)
    passed=all(matches) and success and v['render_buffer']['result']==1
    report=dict(passed=passed,full_descriptor_matches_x86=matches[0],full_descriptor_matches_x64=matches[1],sdk_pixels_checked_per_architecture=[r['pixels_checked'] for r in refs],sdk_all_rgb_pixels_black=success,scope='AOT offscreen preparation/descriptor and independent SDK fill/readback; not RBO drawing or presentation')
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n');print('Render buffer SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)
if __name__=='__main__':main()
