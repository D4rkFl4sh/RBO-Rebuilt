"""Compare the full pointer-free DDDEVICEIDENTIFIER2 with native SDK x86/x64."""
import argparse,json,os,shutil,subprocess
from pathlib import Path
from seed_storage import prune_identical_ranking_copies

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('build','data-root','ranking-seed','output'):p.add_argument('--'+n,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];out=a.output.resolve()
    if project/'out' not in out.parents or out.exists():p.error('New report under project/out required')
    out.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')
    env=os.environ.copy();env['PATH']=str(tools)+os.pathsep+env.get('PATH','')
    def run(c):return subprocess.run(list(map(str,c)),env=env,capture_output=True,text=True,check=True,timeout=60)
    refs=[]
    for compiler,bits in [('i686-w64-mingw32-gcc.exe',32),('gcc.exe',64)]:
        target=out/f'identifier-{bits}.exe'
        run([tools/compiler,project/'tests/fixtures/ddraw_identifier_reference.c','-lole32','-o',target])
        refs.append(json.loads(run([target]).stdout))
    config=out/'configuration';config.mkdir();shutil.copyfile(a.ranking_seed,config/'TARanking.sav')
    native=json.loads(run([a.build.resolve()/'target/debug/rbo-bounded-init.exe','--backend','native','--data-root',a.data_root.resolve(),'--config-root',config]).stdout)
    reply=next(r for r in native['host_replies'] if isinstance(r['request'],dict) and 'DirectDrawGetDeviceIdentifier' in r['request'])
    actual=bytes(reply['writes'][0]['bytes'])
    x86=bytes.fromhex(refs[0]['descriptor_hex']);x64=bytes.fromhex(refs[1]['descriptor_hex'])
    full_native_match=actual==x64
    # Windows exposes architecture-specific driver module names/paths in its
    # first 512-byte string. Preserve the real x64 API result; never forge x86
    # driver strings. Compare every other byte independently against x86 too.
    cross_arch_remaining=actual[512:]==x86[512:]
    passed=full_native_match and cross_arch_remaining and all(r['size']==1072 and r['queried']==reply['value']==0 for r in refs)
    report=dict(passed=passed,reference_layouts=[dict(pointer_bytes=r['pointer_bytes'],size=r['size']) for r in refs],native_query_result=reply['value'],full_1072_bytes_match_native_x64=full_native_match,x86_all_bytes_outside_driver_string_match=cross_arch_remaining,x86_driver_string_matches=actual[:512]==x86[:512],x86_differing_offsets=[i for i,(x,y) in enumerate(zip(actual,x86)) if x!=y],scope='Read-only adapter identity query on this host; native architecture-specific driver text retained, no surfaces or display changes')
    (out/'results.json').write_text(json.dumps(report,indent=2)+'\n')
    print('Graphics identifier native x86/x64:',passed)
    if not passed:raise SystemExit(1)
    prune_identical_ranking_copies(a.ranking_seed,[config/"TARanking.sav"],out)
if __name__=='__main__':main()
