"""Apply/save own KeyConfig through original AOT functions, source remains intact."""
import argparse,json,struct,subprocess,hashlib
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
    for index,payload in enumerate([bytes(324),b''.join(struct.pack('<I',v) for player in range(3) for block in [0,1,2] for v in ([0]*9 if block!=1 else list(range(9))))]):
        root=output/f'source-{index}';(root/'Data/SaveData').mkdir(parents=True);config=output/f'local-{index}';config.mkdir();original=struct.pack('<I',0)+payload;source_file=root/'Data/SaveData/KeyConfig.cdt';source_file.write_bytes(original)
        run=subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve()),'--backend','native','--data-root',str(root),'--config-root',str(config),'--dirty'],capture_output=True,text=True,timeout=30)
        if run.returncode:raise ValueError(run.stderr)
        native=json.loads(run.stdout);expected=reference(raw,manifest,native,'',True,0x439c5f);got={**native,**native['report']};differences={k:dict(expected=v,observed=got[k]) for k,v in expected.items() if got[k]!=v}
        writes=[r['request']['WriteFile']['bytes'] for r in native['host_replies'] if isinstance(r['request'],dict) and 'WriteFile' in r['request']];actual=(config/'KeyConfig.cdt').read_bytes();matching=actual==bytes(sum(writes,[])) and len(actual)==328
        cases.append(dict(passed=not differences and matching and source_file.read_bytes()==original,differences=differences,local_file_matches_source_write_bytes=matching,source_intact=source_file.read_bytes()==original))
    report=dict(total=len(cases),passed=sum(c['passed'] for c in cases),cases=cases,scope='Own valid control fixtures, source application/writer and local redirection; no physical control validation or general Win32 writes')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"Binding application: {report['passed']}/{report['total']}")
    if report['passed']!=report['total']:raise SystemExit(1)


if __name__=='__main__':main()
