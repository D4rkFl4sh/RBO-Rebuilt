"""Prepare verified lossless archives; deletion is handled by the guarded PS tool."""
from pathlib import Path
import argparse,datetime,hashlib,json,os,zipfile

def digest(path):
 h=hashlib.sha256()
 with path.open('rb')as f:
  for b in iter(lambda:f.read(4*1024*1024),b''):h.update(b)
 return h.hexdigest()
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def discover(root):
 stack=[root/'out'];builds=[]
 while stack:
  folder=stack.pop()
  with os.scandir(folder)as it:
   for x in it:
    if x.is_dir(follow_symlinks=False):
     if x.name in ['target','build-history']:continue
     if getattr(x.stat(follow_symlinks=False),'st_file_attributes',0)&1024:continue
     stack.append(Path(x.path))
    elif x.name=='build-manifest.json':
     if getattr(x.stat(follow_symlinks=False),'st_file_attributes',0)&1024:continue
     build=Path(x.path).parent;exe=build/'target/debug/rbo-bounded-init.exe'
     if exe.is_file():builds.append((exe.stat().st_mtime_ns,build))
 return [p for _,p in sorted(builds,key=lambda v:(v[0],str(v[1])),reverse=True)]
def prepare(root,keep=10):
 if keep!=10:raise ValueError('Policy requires ten retained builds')
 root=root.resolve();builds=discover(root)
 selected=root/read(root/'out/launcher/current-build.json')['build']
 retained=builds[:10]
 if selected not in retained:
  if selected not in builds:raise ValueError('Selected runtime missing')
  retained=retained[:9]+[selected]
 retired=[b for b in builds if b not in retained]
 if not retired:return None
 folder=root/'out/build-history'/datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%S%fZ');folder.mkdir(parents=True)
 items=[]
 for build in retired:
  for name in ['rbo-bounded-init.exe','rbo_bounded_init.pdb']:
   f=build/'target/debug'/name
   if not f.exists():continue
   for parent in [f,*f.parents]:
    if parent==root:break
    if getattr(parent.stat(follow_symlinks=False),'st_file_attributes',0)&1024:raise ValueError('Linked artifact')
   st=f.stat();items.append(dict(path=f.relative_to(root).as_posix(),bytes=st.st_size,sha256=digest(f),mtime_ns=st.st_mtime_ns,category='C',reason='Identical content retained in verified archive'))
 archive=folder/'artifacts.zip';seen={}
 with zipfile.ZipFile(archive,'x',zipfile.ZIP_DEFLATED,compresslevel=3,allowZip64=True,strict_timestamps=False)as z:
  for v in items:
   h=v['sha256']
   if h not in seen:z.write(root/v['path'],'objects/'+h);seen[h]=v
 with zipfile.ZipFile(archive)as z:
  for h,v in seen.items():
   hasher=hashlib.sha256();size=0
   with z.open('objects/'+h)as f:
    for b in iter(lambda:f.read(1024*1024),b''):hasher.update(b);size+=len(b)
   if hasher.hexdigest()!=h or size!=v['bytes']:raise ValueError('Archive verification failed')
 result=dict(root=str(root),keep=10,builds_before=len(builds),retained=[b.relative_to(root).as_posix()for b in retained],retired=[b.relative_to(root).as_posix()for b in retired],items=items,archive=str(archive.relative_to(root)),archive_sha256=digest(archive),archive_bytes=archive.stat().st_size,verified=True)
 plan=folder/'retention-plan.json';plan.write_text(json.dumps(result,indent=2)+'\n');return plan
def main():
 p=argparse.ArgumentParser();p.add_argument('--keep',type=int,default=10);a=p.parse_args()
 plan=prepare(Path(__file__).resolve().parents[1],a.keep)
 if plan:print(str(plan))
if __name__=='__main__':main()
