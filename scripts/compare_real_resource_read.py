"""Read-only source PAC resolution/payload comparison using complete real indices."""
import argparse,json,subprocess,hashlib
from pathlib import Path
from audit_resource_layers import pac_directory

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('build','data-root','output'):p.add_argument('--'+name,type=Path,required=True)
    a=p.parse_args();project=Path(__file__).resolve().parents[1];output=a.output.resolve()
    if project/'out' not in output.parents or output.exists():p.error('New output under project/out required')
    root=a.data_root.resolve();archives=[]
    for name in ['CG.PAC','ETC.PAC']:
        entries=pac_directory(root/'DATA'/name);archives.append(dict(path='DATA/'+name,flags=1,entries=entries))
    wanted=['Title.IMG','Boot_logo.IMG','Caution01.IMG','_NOTICE.TXT'];cases=[];expected=[]
    for query in wanted:
        selected=next(((archive,e) for archive in reversed(archives) for e in archive['entries'] if e['name'].upper()==query.upper()),None)
        if not selected:continue
        archive,entry=selected;loose=root/query
        if loose.is_file():data=loose.read_bytes()[:256];mode=0
        else:
            with (root/archive['path']).open('rb') as f:f.seek(entry['offset']);data=f.read(min(256,entry['size']))
            mode=1
        cases.append(dict(root=str(root),name=query,archives=archives,reads=[128,128]));expected.append((query,mode,data))
    if not cases:raise ValueError('No startup resources matched')
    observed=json.loads(subprocess.run([str((a.build/'target/debug/rbo-bounded-init.exe').resolve())],input=json.dumps(cases),capture_output=True,text=True,check=True,timeout=60).stdout)
    results=[]
    for item,(name,mode,data) in zip(observed,expected):
        got=b''.join(bytes(r['bytes'][:r['count']]) for r in item['reads'])
        results.append(dict(name=name,passed=got==data and item['resolve']['registers'][0]==mode,bytes=len(got),expected_sha256=hashlib.sha256(data).hexdigest(),observed_sha256=hashlib.sha256(got).hexdigest()))
    passed=all(r['passed'] for r in results)
    output.mkdir();(output/'results.json').write_text(json.dumps(dict(passed=passed,resources=results,scope='Complete CG/ETC source indices and first 256 bytes only; no image/text decoding or visual validation'),indent=2)+'\n',encoding='utf-8');print('Real source resource reads:',passed,len(results))
    if not passed:raise SystemExit(1)


if __name__=='__main__':main()
