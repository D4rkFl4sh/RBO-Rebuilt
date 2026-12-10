"""DirectSound native factory/results/reference cleanup, independent SDK x86/x64."""
import argparse,json,os,subprocess
from pathlib import Path

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('build','data-root','output'):p.add_argument('--'+name,type=Path,required=True)
    p.add_argument('--cooperation',action='store_true')
    p.add_argument('--primary',action='store_true')
    a=p.parse_args();project=Path(__file__).resolve().parents[1];output=a.output.resolve()
    if project/'out' not in output.parents or output.exists():p.error('New output under project/out required')
    output.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin');env=os.environ.copy();env['PATH']=str(tools)+os.pathsep+env['PATH']
    def run(args):return subprocess.run(list(map(str,args)),env=env,cwd=output,capture_output=True,text=True,check=True,timeout=30)
    refs={}
    for bits,compiler in [(32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')]:
        exe=output/f'dsound-{bits}.exe';run([tools/compiler,project/'tests/fixtures/dsound_factory_reference.c','-o',exe]);refs[str(bits)]=json.loads(run([exe]+(['--primary'] if a.primary else ['--cooperation'] if a.cooperation else [])).stdout)
    config=output/'configuration';config.mkdir()
    native=json.loads(run([(a.build/'target/debug/rbo-bounded-init.exe').resolve(),'--backend','native','--data-root',a.data_root.resolve(),'--config-root',config]).stdout)
    calls=[c for c in native['host_replies'] if isinstance(c['request'],dict) and 'DirectSoundCreate8' in c['request']]
    matched=len(calls)==1 and calls[0]['value']==refs['32']['created']==refs['64']['created']
    expected=[] if refs['32']['created']&0x80000000 else [refs['32']['released']]
    matched=matched and native['sound_cleanup_counts']==expected and refs['32']['released']==refs['64']['released']
    layout=refs['32']['descriptor_size']==36 and refs['64']['descriptor_size']==40 and refs['32']['guid_offset']==20 and refs['64']['guid_offset']==24 and refs['32']['format_offset']==refs['64']['format_offset']==16 and refs['32']['release_slot']==refs['64']['release_slot']==2 and refs['32']['cooperation_slot']==refs['64']['cooperation_slot']==6
    cooperation=True
    if a.cooperation or a.primary:
        calls=[c for c in native['host_replies'] if isinstance(c['request'],dict) and 'SetSoundCooperativeLevel' in c['request']]
        cooperation=len(calls)==1 and calls[0]['value']==refs['32']['cooperation']==refs['64']['cooperation']==0
    primary=True
    if a.primary:
        creates=[c for c in native['host_replies'] if isinstance(c['request'],dict) and 'CreatePrimarySoundBuffer' in c['request']]
        releases=[c for c in native['host_replies'] if isinstance(c['request'],dict) and 'SoundBufferRelease' in c['request']]
        primary=len(creates)==len(releases)==1 and creates[0]['value']==refs['32']['buffered']==refs['64']['buffered']==0 and releases[0]['value']==refs['32']['buffer_released']==refs['64']['buffer_released']==0
    passed=matched and layout and cooperation and primary
    (output/'results.json').write_text(json.dumps(dict(passed=passed,references=refs,cleanup=native['sound_cleanup_counts'],scope='Native DirectSound factory/cooperation and optional primary-buffer creation/release; no playback'),indent=2)+'\n',encoding='utf-8');print('DirectSound native factory:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
