"""Synthetic root/local optional command files in real composed AOT startup.

Reference executes original instructions in isolation with recorded native replies.
Independent assertions cover file-selection precedence and music suppression only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from compare_window_initialization import reference, SOURCE_HASH


def snapshot(root):
    return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob('*') if p.is_file()}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output directory under project/out required')
    raw=args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:parser.error('Unknown source')
    build=json.loads((args.build/'build-manifest.json').read_text(encoding='utf-8-sig'))
    if build['stop_before'] not in (0x439c36,0x439c4a):parser.error('Requires cut after both local command attempts')
    manifest=json.loads((args.build/'image/image-manifest.json').read_text(encoding='utf-8'))
    cases=[('missing',{},0),('marker_root',{'NoBgmPlay.txt':b''},1),
           ('marker_local',{'_LocalConfig/NoBgmPlay.txt':b'own marker'},1),
           ('empty_root',{'_FCommand.Txt':b''},0),
           ('empty_local',{'_LocalConfig/_FCommand.Txt':b''},0),
           ('root_prevents_local',{'_FCommand.Txt':b'','_LocalConfig/NoBgmPlay.txt':b''},0),
           ('root_prevents_invalid_local',{'_FCommand.Txt':b'','_LocalConfig/_FCommand.Txt':b'UnknownOwnCommand\r\n'},0),
           ('both_markers',{'NoBgmPlay.txt':b'root','_LocalConfig/NoBgmPlay.txt':b'local'},1),
           ('root_comment',{'_FCommand.Txt':b'// own comment\r\n'},0),
           ('unknown_token',{'_FCommand.Txt':b'UnknownOwnCommand\r\n'},0)]
    output.mkdir();results=[];executable=(args.build/'target/debug/rbo-bounded-init.exe').resolve()
    for index,(name,files,expected_music) in enumerate(cases):
        root=output/f'fixture-{index:02d}-{name}';(root/'Data/SaveData').mkdir(parents=True)
        for relative,data in files.items():
            path=root/relative;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data)
        before=snapshot(root)
        for dirty in (False,True):
            run=subprocess.run([str(executable),'--backend','native','--data-root',str(root)]+(['--dirty'] if dirty else []),capture_output=True,text=True,timeout=30,check=True)
            native=json.loads(run.stdout);expected=reference(raw,manifest,native,'',dirty,build['stop_before'])
            got={key:native['report'][key] if key in native['report'] else native[key] for key in expected}
            differences={key:dict(expected=value,observed=got[key]) for key,value in expected.items() if value!=got[key]}
            if native['music_suppression']!=expected_music:differences['independent_music_suppression']=dict(expected=expected_music,observed=native['music_suppression'])
            unchanged=before==snapshot(root)
            results.append(dict(name=name,dirty=dirty,passed=not differences and unchanged,fixture_unchanged=unchanged,differences=differences))
    unchanged=hashlib.sha256(args.source.read_bytes()).hexdigest()==SOURCE_HASH
    report=dict(total=len(results),passed=sum(c['passed'] for c in results),cases=results,original_executable_unchanged=unchanged,
                scope='Real optional file reader/stack probe/token scanning with recorded native API replies; asserts precedence/music flag; command language not fully translated')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"Local optional commands: {report['passed']}/{report['total']}")
    if report['passed']!=report['total'] or not unchanged:raise SystemExit(1)


if __name__=='__main__':main()
