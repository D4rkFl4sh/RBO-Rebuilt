"""Check bounded D3D7 capability projection against independent SDK D3D9 probe."""
import argparse,json,struct,subprocess
from pathlib import Path
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('verification','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New output under project/out required')
    out.mkdir();exe=out/'sdk-d3d9-x64.exe';compiler=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin\gcc.exe')
    subprocess.run([str(compiler),str(project/'tests/fixtures/d3d9_device_reference.c'),'-o',str(exe)],capture_output=True,check=True)
    reference=json.loads(subprocess.check_output([str(exe)],text=True,timeout=30))
    v=json.loads(a.verification.read_text(encoding='utf-8-sig'));records=v['graphics_device_callbacks']
    if len(records)!=1:raise ValueError('Expected exactly one verified HAL adapter')
    descriptor=bytes(records[0]['buffers'][2]['bytes']);expected=bytearray(236)
    for offset,value in [(0,reference['device_caps']&0x90000),(4,56),(60,56),(116,0x100),(124,1),(128,1),(132,reference['max_texture_width']),(136,reference['max_texture_height'])]:struct.pack_into('<I',expected,offset,value)
    expected[196:212]=bytes.fromhex('789e04f56148d211a40700a0c90629a8' if reference['device_caps']&0x10000 else 'e03de684aa46cf11816f0000c020156e')
    platform=v['graphics_platform'];passed=descriptor==expected and reference['created']==reference['clear']==reference['capabilities']==0 and platform['native_d3d_query_hresult']==0x80004002 and platform['d3d9_adapter_used']
    report=dict(passed=passed,projected_236_bytes_match_declared_selectors=descriptor==expected,native_d3d9_device_created=reference['created']==0,native_clear_succeeded=reference['clear']==0,unavailable_native_d3d7_hresult=platform['native_d3d_query_hresult'],scope='Conservative capability projection on this host, unadvertised fields zero; not D3D7/D3D9 equivalence or RBO drawing')
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n');print('D3D9 capability projection:',passed)
    if not passed:raise SystemExit(1)
if __name__=='__main__':main()
