"""Original KeyConfig.cdt reader in the complete translated prefix: fixtures only."""
import argparse,json,subprocess,struct,hashlib
from pathlib import Path
from compare_window_initialization import reference
from evaluate_real_function import SOURCE_HASH

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('source','build','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];output=a.output.resolve()
    if project/'out' not in output.parents or output.exists():p.error('New output under project/out required')
    raw=a.source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:p.error('Unknown source')
    manifest=json.loads((a.build/'image/image-manifest.json').read_text());output.mkdir();cases=[]
    payload=bytes(i%256 for i in range(324));fixtures=[None,b'',b'\0'*3,struct.pack('<I',1)+payload,struct.pack('<I',0),struct.pack('<I',0)+payload[:323],struct.pack('<I',0)+payload,struct.pack('<I',0)+payload+b'extra']
    for index,data in enumerate(fixtures):
        root=output/f'case-{index:03}';(root/'Data/SaveData').mkdir(parents=True)
        path=root/'Data/SaveData/KeyConfig.cdt'
        if data is not None:path.write_bytes(data)
        native=json.loads(subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve()),'--backend','native','--data-root',str(root),'--dirty'],capture_output=True,text=True,check=True,timeout=30).stdout)
        expected=reference(raw,manifest,native,'',True,0x438b24)
        got={**native,**native['report']}
        differences={k:dict(expected=v,observed=got[k]) for k,v in expected.items() if got[k]!=v}
        intact=not path.exists() if data is None else path.read_bytes()==data
        cases.append(dict(index=index,passed=not differences and intact,differences=differences,fixture_intact=intact))
    report=dict(total=len(cases),passed=sum(c['passed'] for c in cases),cases=cases,scope='Source KeyConfig read/default/partial/trailing bytes at 0x438B24, no application/saving or control usability')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"KeyConfig reader: {report['passed']}/{report['total']}")
    if report['passed']!=report['total']:raise SystemExit(1)


if __name__=='__main__':main()
