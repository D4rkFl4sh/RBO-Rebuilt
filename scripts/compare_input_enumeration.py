"""First attached-controller enumeration: SDK x86/x64 versus bounded AOT.

Stops at the first instance; no assertion of physical controller compatibility.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('build','data-root','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    output.mkdir();tools=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin')
    env=os.environ.copy();env['PATH']=str(tools)+os.pathsep+env['PATH']
    def run(command):return subprocess.run(list(map(str,command)),env=env,cwd=output,capture_output=True,text=True,check=True,timeout=60)
    refs={}
    for bits,compiler in ((32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')):
        exe=output/f'enum-reference-{bits}.exe'
        run([tools/compiler,project/'tests/fixtures/dinput_enum_reference.c','-o',exe]);refs[str(bits)]=json.loads(run([exe]).stdout)
    native=json.loads(run([(args.build/'target/debug/rbo-bounded-init.exe').resolve(),'--backend','native','--data-root',args.data_root.resolve()]).stdout)
    calls=[c for c in native['host_replies'] if isinstance(c['request'],dict) and 'EnumInputDevices' in c['request']]
    callbacks=native['input_callbacks']
    passed=len(calls)==1 and calls[0]['value']==refs['32']['result']==refs['64']['result']==0
    passed=passed and refs['32']['object_size']==refs['64']['object_size']==316 and refs['32']['object_type_offset']==refs['64']['object_type_offset']==24
    passed=passed and len(callbacks)==refs['32']['count']==refs['64']['count'] and refs['32']['instance_size']==refs['64']['instance_size']==580
    if callbacks:passed=passed and len(callbacks)==1 and callbacks[0]['instance']==refs['32']['instance']==refs['64']['instance'] and callbacks[0]['value']==0
    report=dict(passed=passed,references=refs,callbacks=callbacks,empty_enumeration_verified=not callbacks,
                scope='First attached-controller enumeration only; empty set does not verify original device callback or physical controller behavior')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Input enumeration SDK x86/x64:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
