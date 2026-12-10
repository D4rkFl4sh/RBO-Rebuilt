"""Restore a retired binary/symbol from verified local history, without overwrites."""
from pathlib import Path
import argparse,hashlib,json,os,tempfile,zipfile
from prepare_build_retention import digest,read

def safe_path(root,relative):
 parts=Path(relative).parts
 if Path(relative).is_absolute()or'..'in parts or not parts or parts[0]!='out':
  raise ValueError('Restore must stay under project/out')
 path=root.joinpath(*parts)
 if not path.resolve().is_relative_to(root/'out'):raise ValueError('Linked destination outside output')
 for parent in [path,*path.parents]:
  if parent==root:break
  if parent.exists()and getattr(parent.stat(follow_symlinks=False),'st_file_attributes',0)&1024:raise ValueError('Linked destination')
 return path

def restore(root,plan_path,build,verify_only=False):
 root=root.resolve();plan_path=plan_path.resolve()
 if not plan_path.is_relative_to(root/'out/build-history'):raise ValueError('Plan outside build history')
 plan=read(plan_path)
 if Path(plan['root'])!=root or not plan['verified']:raise ValueError('Unverified plan')
 build=Path(build).as_posix();safe_path(root,build)
 if build not in plan['retired']:raise ValueError('Build absent from archive')
 archive=safe_path(root,plan['archive'])
 if digest(archive)!=plan['archive_sha256']:raise ValueError('Archive hash mismatch')
 items=[v for v in plan['items']if v['path'].startswith(build+'/')]
 if not items:raise ValueError('No archived artifacts')
 with zipfile.ZipFile(archive)as z:
  for item in items:
   dest=safe_path(root,item['path'])
   if dest.name not in ['rbo-bounded-init.exe','rbo_bounded_init.pdb']or dest.parent.parts[-2:]!=('target','debug'):raise ValueError('Unexpected artifact')
   h=hashlib.sha256();size=0
   with z.open('objects/'+item['sha256'])as source:
    for data in iter(lambda:source.read(1024*1024),b''):h.update(data);size+=len(data)
   if h.hexdigest()!=item['sha256']or size!=item['bytes']:raise ValueError('Object hash mismatch')
   if dest.exists():
    if digest(dest)!=item['sha256']:raise ValueError('Existing artifact differs; preserved')
    continue
   if verify_only:continue
   dest.parent.mkdir(parents=True,exist_ok=True)
   fd,name=tempfile.mkstemp(prefix='.restore-',dir=dest.parent);temporary=Path(name)
   try:
    with os.fdopen(fd,'wb')as out,z.open('objects/'+item['sha256'])as source:
     for data in iter(lambda:source.read(1024*1024),b''):out.write(data)
    if digest(temporary)!=item['sha256']:raise ValueError('Restored object mismatch')
    os.utime(temporary,ns=(item['mtime_ns'],item['mtime_ns']))
    # Windows rename fails if another process creates the destination meanwhile.
    temporary.rename(dest)
   finally:
    if temporary.exists():temporary.unlink()
 return len(items)

if __name__=='__main__':
 p=argparse.ArgumentParser();p.add_argument('--plan',required=True);p.add_argument('--build',required=True);p.add_argument('--verify-only',action='store_true');a=p.parse_args()
 print(restore(Path(__file__).resolve().parents[1],Path(a.plan),a.build,a.verify_only))
