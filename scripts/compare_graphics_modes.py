"""Compare all native graphics enumeration payloads with SDK x86/x64 programs."""
import argparse,hashlib,json,os,shutil,struct,subprocess
from pathlib import Path
from seed_storage import prune_identical_ranking_copies

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('build','data-root','ranking-seed','output'):p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--system-config-seed',type=Path)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New report under project/out required')
    out.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')
    env=os.environ.copy();env['PATH']=str(tools)+os.pathsep+env.get('PATH','')
    def run(c):return subprocess.run(list(map(str,c)),env=env,capture_output=True,text=True,check=True,timeout=60)
    refs=[]
    for compiler,bits in [('i686-w64-mingw32-gcc.exe',32),('gcc.exe',64)]:
        target=out/f'modes-{bits}.exe';run([tools/compiler,project/'tests/fixtures/ddraw_modes_reference.c','-lole32','-o',target]);refs.append(json.loads(run([target]).stdout))
    config=out/'configuration';config.mkdir();shutil.copyfile(a.ranking_seed,config/'TARanking.sav')
    if a.system_config_seed:shutil.copyfile(a.system_config_seed,config/'SystemConfig.cnf')
    native=json.loads(run([a.build.resolve()/'target/debug/rbo-bounded-init.exe','--backend','native','--data-root',a.data_root.resolve(),'--config-root',config]).stdout)
    actual=[bytes(r['instance']) for r in native['graphics_callbacks']]
    (out/'payloads.json').write_text(json.dumps(dict(native=[r.hex() for r in actual],references=refs),indent=2)+'\n')
    expected32=[bytes.fromhex(r) for r in refs[0]['descriptors']]
    expected64=[]
    for hex_value in refs[1]['descriptors']:
        raw=bytes.fromhex(hex_value)
        if len(raw)!=136 or raw[40:48]!=bytes(8):raise ValueError('Unexpected SDK descriptor/pointer')
        expected64.append((124).to_bytes(4,'little')+raw[4:36]+bytes(4)+raw[48:132])
    matches=[actual==expected32,actual==expected64]
    # Windows' x86 compatibility layer can additionally offer emulated 8/16bpp
    # modes which the native x64 API does not offer. Keep all raw lists; compare
    # every byte/order of the shared bit-depth set without inventing extra modes.
    depths={struct.unpack_from('<I',r,84)[0] for r in actual}
    common_x86=[r for r in expected32 if struct.unpack_from('<I',r,84)[0] in depths]
    common_match=actual==common_x86
    passed=matches[1] and common_match and refs[1]['selected']==native['graphics_modes']['count'] and all(r['result']==0 for r in refs)
    report=dict(passed=passed,callbacks=len(actual),selected=native['graphics_modes']['count'],all_payloads_match_sdk_x86=matches[0],all_payloads_match_sdk_x64=matches[1],all_shared_bit_depth_payloads_match_x86=common_match,x86_extra_modes=len(expected32)-len(common_x86),x86_selected=refs[0]['selected'],descriptor_sha256=hashlib.sha256(b''.join(actual)).hexdigest(),scope='Native x64 list and shared-depth x86 descriptors; architecture-specific extra emulated 8/16bpp modes recorded, no rendering or display-mode change')
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n');print('Graphics modes native x86/x64:',passed,len(actual),'callbacks')
    if not passed:raise SystemExit(1)
    prune_identical_ranking_copies(a.ranking_seed,[config/"TARanking.sav"],out)
if __name__=='__main__':main()
