"""Native x86/x64 DirectInput factory/ABI oracle vs translated interface stage.

Optional keyboard setup/state steps; exact observed native results, no gameplay claim.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('build','data-root','output'):parser.add_argument('--'+name,type=Path,required=True)
    parser.add_argument('--tools',type=Path,default=Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin'))
    parser.add_argument('--keyboard',action='store_true')
    parser.add_argument('--format',action='store_true')
    parser.add_argument('--cooperation',action='store_true')
    parser.add_argument('--buffer',action='store_true')
    parser.add_argument('--acquire',action='store_true')
    parser.add_argument('--state',action='store_true')
    parser.add_argument('--mouse',action='store_true')
    args=parser.parse_args();args.state=args.state or args.mouse;args.acquire=args.acquire or args.state;args.buffer=args.buffer or args.acquire;args.cooperation=args.cooperation or args.buffer;args.format=args.format or args.cooperation;args.keyboard=args.keyboard or args.format;project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    output.mkdir();env=os.environ.copy();env['PATH']=str(args.tools.resolve())+os.pathsep+env.get('PATH','')
    def run(command):return subprocess.run(list(map(str,command)),cwd=output,env=env,capture_output=True,text=True,check=True,timeout=60)
    refs={};versions={}
    for bits,compiler in ((32,'i686-w64-mingw32-gcc.exe'),(64,'gcc.exe')):
        tool=args.tools.resolve()/compiler;exe=output/f'input-reference-{bits}.exe'
        run([tool,project/'tests/fixtures/dinput_interface_reference.c','-lole32','-ldinput8','-ldxguid','-o',exe]);refs[str(bits)]=json.loads(run([exe]+(['--mouse'] if args.mouse else ['--state'] if args.state else ['--acquire'] if args.acquire else ['--buffer'] if args.buffer else ['--cooperation'] if args.cooperation else ['--format'] if args.format else ['--keyboard'] if args.keyboard else [])).stdout)
        versions[compiler]=run([tool,'--version']).stdout.splitlines()[0]
    native=json.loads(run([(args.build/'target/debug/rbo-bounded-init.exe').resolve(),'--backend','native','--data-root',args.data_root.resolve()]).stdout)
    calls=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'DirectInputCreate8' in r['request']]
    expected32=dict(pointer_bytes=4,data_format_size=24,object_format_size=16,format_objects_offset=20,object_offset_field=4,device_instance_size=580,device_data_size=20,release_slot=2,create_device_slot=3)
    expected64=dict(pointer_bytes=8,data_format_size=32,object_format_size=24,format_objects_offset=24,object_offset_field=8,device_instance_size=580,device_data_size=24,release_slot=2,create_device_slot=3)
    layout_ok=all(refs[str(bits)][key]==value for bits,expected in ((32,expected32),(64,expected64)) for key,value in expected.items())
    created=len(calls)==1 and calls[0]['value']==refs['32']['created']==refs['64']['created']==0
    manager=native['input_manager'];typed=len(manager)==2 and manager[0]>=0x76000000 and manager[0]<0x76000100 and manager[1]==0x10004
    cleanup=native.get('input_cleanup_counts')==(([refs['32']['device_released_count']] if args.keyboard else [])+([refs['32']['mouse_released_count']] if args.mouse else [])+[refs['32']['released_count']])==(([refs['64']['device_released_count']] if args.keyboard else [])+([refs['64']['mouse_released_count']] if args.mouse else [])+[refs['64']['released_count']])
    device_calls=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'DirectInputCreateDevice8' in r['request']]
    device_ok=not args.keyboard or (len(device_calls)==(2 if args.mouse else 1) and device_calls[0]['value']==refs['32']['device_created']==refs['64']['device_created']==0)
    formats=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'SetInputDataFormat' in r['request']]
    format_ok=not args.format or (len(formats)==(2 if args.mouse else 1) and formats[0]['value']==refs['32']['format_result']==refs['64']['format_result']==0 and
        {k:v for k,v in formats[0]['request']['SetInputDataFormat'].items() if k!='object'}==refs['32']['format']==refs['64']['format'])
    cooperative=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'SetInputCooperativeLevel' in r['request']]
    cooperation_ok=not args.cooperation or (len(cooperative)==1 and cooperative[0]['value']==refs['32']['cooperation_result']==refs['64']['cooperation_result']==0 and
        cooperative[0]['request']['SetInputCooperativeLevel']['flags']==refs['32']['cooperation_flags']==refs['64']['cooperation_flags']==6 and
        cooperative[0]['request']['SetInputCooperativeLevel']['window']==0x10004)
    buffers=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'SetInputBufferSize' in r['request']]
    buffer_ok=not args.buffer or (len(buffers)==1 and buffers[0]['value']==refs['32']['buffer_result']==refs['64']['buffer_result']==0 and
        buffers[0]['request']['SetInputBufferSize']['count']==refs['32']['buffer_count']==refs['64']['buffer_count']==100 and
        refs['32']['read_buffer_result']==refs['64']['read_buffer_result']==0 and refs['32']['property_bytes']==refs['64']['property_bytes']==20)
    acquired=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'AcquireInputDevice' in r['request']]
    acquire_ok=True
    if args.acquire:
        same_result=len(acquired)>0 and acquired[0]['value']==refs['32']['acquire_result']==refs['64']['acquire_result']
        success=refs['32']['acquire_result']==0 and refs['32']['foreground'] and refs['64']['foreground']
        denied=refs['32']['acquire_result']==0x80070005 and not refs['32']['foreground'] and not refs['64']['foreground']
        acquire_ok=same_result and (success or denied) and refs['32']['unacquire_result']==refs['64']['unacquire_result']
    state_ok=True
    if args.state:
        polls=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'PollInputDevice' in r['request']]
        states=[r for r in native['host_replies'] if isinstance(r['request'],dict) and 'GetInputDeviceState' in r['request']]
        state_ok=len(polls)==1 and polls[0]['value']==refs['32']['poll_result']==refs['64']['poll_result']
        if refs['32']['poll_result']&0x80000000:
            # Source exits through reacquisition on failed Poll; GetDeviceState is
            # independently observed by C but not reached by translated code here.
            state_ok=state_ok and not states and len(acquired)==2 and acquired[1]['value']==refs['32']['reacquire_result']==refs['64']['reacquire_result']
        else:
            state_ok=state_ok and len(states)==1 and states[0]['value']==refs['32']['state_result']==refs['64']['state_result'] and states[0]['writes'][0]['bytes']==refs['32']['state']==refs['64']['state']
            if refs['32']['state_result']&0x80000000:
                state_ok=state_ok and len(acquired)==2 and acquired[1]['value']==refs['32']['reacquire_result']==refs['64']['reacquire_result']
    mouse_ok=True
    if args.mouse:
        mouse_ok=(len(device_calls)==2 and len(formats)==2 and device_calls[1]['value']==refs['32']['mouse_created']==refs['64']['mouse_created']==0 and
                  formats[1]['value']==refs['32']['mouse_format_result']==refs['64']['mouse_format_result']==0 and
                  {k:v for k,v in formats[1]['request']['SetInputDataFormat'].items() if k!='object'}==refs['32']['mouse_format']==refs['64']['mouse_format'] and
                  formats[0]['request']['SetInputDataFormat']['object']!=formats[1]['request']['SetInputDataFormat']['object'])
    passed=layout_ok and created and typed and cleanup and device_ok and format_ok and cooperation_ok and buffer_ok and acquire_ok and state_ok and mouse_ok
    report=dict(passed=passed,layout_ok=layout_ok,created_result_matches=created,typed_manager_fields=typed,cleanup_reference_count_matches=cleanup,
                mouse_matches=mouse_ok,get_state_reached=bool(args.state and states),state_matches=state_ok,acquire_matches=acquire_ok,buffer_matches=buffer_ok,cooperation_matches=cooperation_ok,format_matches_sdk_and_result=format_ok,references=refs,manager=manager,cleanup=native.get('input_cleanup_counts'),tools=versions,
                scope='Native DirectInput8A factory and optional system keyboard creation; HRESULT/reference cleanup/header ABI only, optional source keyboard data format compared with SDK; foreground/nonexclusive cooperation only; bounded acquisition optional; optional first state request compared as observed (including failure); no physical/controller gameplay compatibility')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print('Input interface/native factory and cleanup:',passed)
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
