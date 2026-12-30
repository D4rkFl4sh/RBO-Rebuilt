"""Prepare verified lossless archives; deletion is handled by the guarded PS tool."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import argparse,datetime,hashlib,json,os,zipfile

def digest(path):
 h=hashlib.sha256()
 with path.open('rb')as f:
  for b in iter(lambda:f.read(4*1024*1024),b''):h.update(b)
 return h.hexdigest()
def read(p):return json.loads(p.read_text(encoding='utf-8-sig'))
KEEP = 10

def regular(root, path):
    for item in (path, *path.parents):
        if item == root:
            return path.is_file()
        try:
            if item.is_symlink() or getattr(item.lstat(), 'st_file_attributes', 0) & 1024:
                return False
        except FileNotFoundError:
            return False
    return False

def build_record(root, build, verify=False):
    manifest = build / 'build-manifest.json'
    exe = build / 'target/debug/rbo-bounded-init.exe'
    if not all(regular(root, path) for path in (manifest, exe,
               build/'local-config/SystemConfig.cnf', build/'local-config/TARanking.sav')):
        return None
    data = read(manifest)
    expected = data.get('compilation_storage', {}).get('executable_sha256')
    if data.get('activation_ready') is False or data.get('profile') != 'title-frame' or not expected:
        return None
    if verify and digest(exe) != expected:
        return None
    return dict(build=build.relative_to(root).as_posix(), id=build.name,
                version=data.get('product_version', 'unknown'),
                created=data.get('build_identity', {}).get('created_utc') or
                    datetime.datetime.fromtimestamp(exe.stat().st_mtime, datetime.timezone.utc).isoformat(),
                original_sha256=data.get('source_sha256'), executable_sha256=expected,
                runtime_bytes=exe.stat().st_size, validation='artifact-manifest',
                source_policy=data.get('source_data_policy'))

def is_link(path):
 return path.is_symlink() or getattr(path.lstat(), 'st_file_attributes', 0) & 1024

def _candidates(root):
 if is_link(root/'out'):
  raise ValueError('Linked output root')
 stack=[root/'out'];builds=[]
 while stack:
  folder=stack.pop()
  # Generated trees contain thousands of files and never contain builds.
  snapshot = (folder/'build-manifest.json').is_file()
  with os.scandir(folder)as it:
   for x in it:
    if x.is_dir(follow_symlinks=False):
     if x.name in ['target','build-history'] or (snapshot and x.name in ('src','image')):continue
     if getattr(x.stat(follow_symlinks=False),'st_file_attributes',0)&1024:continue
     stack.append(Path(x.path))
    elif x.name=='build-manifest.json':
     if getattr(x.stat(follow_symlinks=False),'st_file_attributes',0)&1024:continue
     build=Path(x.path).parent;exe=build/'target/debug/rbo-bounded-init.exe'
     try:
      if regular(root,exe):builds.append((exe.stat().st_mtime_ns,build))
     except (OSError, ValueError, TypeError, AttributeError):
      continue
 return [p for _,p in sorted(builds,key=lambda v:(v[0],str(v[1])),reverse=True)]
def discover(root, verify=False):
 def valid(build):
  try:
   record=build_record(root,build)
  except (OSError, ValueError, TypeError, AttributeError):
   return False
  # A read failure during verification must abort rotation, never drop a
  # candidate silently. A mismatching digest remains ineligible for rollback.
  return bool(record) and (not verify or digest(build/'target/debug/rbo-bounded-init.exe') == record['executable_sha256'])
 candidates=_candidates(root)
 # Keep ordering deterministic and recheck the bytes even on rollback.
 with ThreadPoolExecutor(max_workers=4) as pool:
  return [p for p,ok in zip(candidates,pool.map(valid,candidates)) if ok]

def rotation(root, allow_recovery=False):
 root=root.resolve()
 selected=root/read(root/'out/launcher/current-build.json')['build']
 builds=discover(root,verify=True)
 selected_valid=selected in builds
 if not selected_valid and not allow_recovery:
  raise ValueError('Selected runtime missing or corrupt')
 if not selected_valid:
  return builds[:KEEP], []
 pinned=[selected]
 if not allow_recovery:
  # After a new build, retain the previous active selection even when it
  # was an older build that the maintainer had activated manually.
  try:
   previous=root/read(root/'out/launcher/previous-selection.json')['build']
   if previous in builds and previous != selected:
    pinned.append(previous)
  except (FileNotFoundError, KeyError, TypeError, ValueError):
   pass
 kept=pinned+[p for p in builds if p not in pinned][:KEEP-len(pinned)]
 return kept,[p for p in builds if p not in kept]

def prepare(root,keep=KEEP,deduplicate=False):
 if keep!=KEEP:raise ValueError('Policy requires ten retained builds')
 root=root.resolve()
 retained,retired=rotation(root)
 if not retired:return None
 history=root/'out/build-history'
 if (history.exists() or history.is_symlink()) and is_link(history):
  raise ValueError('Linked build history')
 folder=history/datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%S%fZ');folder.mkdir(parents=True)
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
 # Personal archives are verified then pruned in the same rotation.
 # Avoid compression only when there is room for a full temporary copy.
 import shutil
 temporary=all(b.name.startswith('personal-') for b in retired)
 # Only for ephemeral personal archives. Keep the normal ZIP contract for
 # manual archives, mixed rotations, symbols and non-identical binaries.
 references={}
 if temporary and deduplicate and all(Path(v['path']).name=='rbo-bounded-init.exe' for v in items):
  for build in retained:
   record=build_record(root,build)
   if record:
    references.setdefault(record['executable_sha256'],record['build'])
 if references and all(v['sha256'] in references for v in items):
  for v in items:
   v['retained_copy']=references[v['sha256']]
   v['reason']='Duplicate of retained executable'
  result=dict(root=str(root),keep=KEEP,retained=[b.relative_to(root).as_posix() for b in retained],
              retired=[b.relative_to(root).as_posix() for b in retired],items=items,
              archive=None,archive_bytes=0,verified=True,deduplicated=True)
  plan=folder/'duplicate-plan.json'
  plan.write_text(json.dumps(result,indent=2)+'\n')
  return plan
 store=temporary and shutil.disk_usage(folder).free > sum(i['bytes'] for i in items)+(1<<30)
 with zipfile.ZipFile(archive,'x',zipfile.ZIP_STORED if store else zipfile.ZIP_DEFLATED,
                      compresslevel=None if store else 3,allowZip64=True,strict_timestamps=False)as z:
  for v in items:
   h=v['sha256']
   if h not in seen:z.write(root/v['path'],'objects/'+h);seen[h]=v
 with zipfile.ZipFile(archive)as z:
  for h,v in seen.items():
   hasher=hashlib.sha256();size=0
   with z.open('objects/'+h)as f:
    for b in iter(lambda:f.read(1024*1024),b''):hasher.update(b);size+=len(b)
   if hasher.hexdigest()!=h or size!=v['bytes']:raise ValueError('Archive verification failed')
 result=dict(root=str(root),keep=KEEP,builds_before=len(retained)+len(retired),retained=[b.relative_to(root).as_posix()for b in retained],retired=[b.relative_to(root).as_posix()for b in retired],items=items,archive=str(archive.relative_to(root)),archive_sha256=digest(archive),archive_bytes=archive.stat().st_size,verified=True)
 plan=folder/'retention-plan.json';plan.write_text(json.dumps(result,indent=2)+'\n');return plan
def prune_personal_archives(root):
    """Retire old personal build binaries after ten active builds are verified."""
    root = root.resolve()
    kept, retired = rotation(root)
    if len(kept) != KEEP or retired:
        raise ValueError("Retire archives only after the active build rotation is complete")
    active = {build.relative_to(root).as_posix() for build in kept}
    history = root / "out/build-history"
    if not history.exists():
        return 0
    if is_link(history):
        raise ValueError("Linked build history")
    removed = 0
    for plan_path in sorted(history.glob("*/retention-plan.json")):
        if is_link(plan_path) or is_link(plan_path.parent):
            raise ValueError("Linked retention plan")
        plan = read(plan_path)
        names = plan.get("retired", [])
        if not names or not all(Path(name).name.startswith("personal-") for name in names):
            continue
        if not plan.get("verified") or Path(plan["root"]) != root:
            continue
        archive = root / plan["archive"]
        if not archive.is_file():
            continue
        if not regular(root, archive) or not archive.resolve().is_relative_to(history):
            raise ValueError("Unexpected retention archive")
        if archive.stat().st_size != plan["archive_bytes"] or digest(archive) != plan["archive_sha256"]:
            raise ValueError("Retired archive hash mismatch")
        for item in plan["items"]:
            build = item["path"].split("/target/")[0]
            if build not in names:
                raise ValueError("Unexpected retired artifact")
            if build in active and digest(root / item["path"]) != item["sha256"]:
                raise ValueError("Active artifact missing or changed")
        journal = plan_path.with_name("archive-retirement.json")
        journal.write_text(json.dumps({
            "archive": plan["archive"], "sha256": plan["archive_sha256"],
            "bytes": plan["archive_bytes"], "retired": names,
            "active_verified": sorted(active),
        }, indent=2) + "\n", encoding="utf-8")
        archive.unlink()
        removed += plan["archive_bytes"]
    return removed

def main():
 p=argparse.ArgumentParser()
 p.add_argument('--keep',type=int,default=KEEP)
 p.add_argument('--deduplicate',action='store_true')
 mode=p.add_mutually_exclusive_group()
 mode.add_argument('--dry-run',action='store_true')
 mode.add_argument('--list',action='store_true')
 mode.add_argument('--prune-retired-personal',action='store_true')
 a=p.parse_args()
 root=Path(__file__).resolve().parents[1]
 if a.prune_retired_personal:
  print(json.dumps(dict(retired_archive_bytes=prune_personal_archives(root))))
  return
 if a.dry_run or a.list:
  kept,retired=rotation(root,allow_recovery=a.list)
  if a.list:
   selected=read(root/'out/launcher/current-build.json')['build']
   print(json.dumps([dict(build_record(root,b),active=b.relative_to(root).as_posix()==selected) for b in kept]))
  else:
   print(json.dumps(dict(retained=[str(b.relative_to(root)) for b in kept],
                         archived_candidates=[build_record(root,b) for b in retired])))
  return
 plan=prepare(root,a.keep,a.deduplicate)
 if plan:print(str(plan))
if __name__=='__main__':
 try:main()
 except (OSError, ValueError, TypeError) as error:
  raise SystemExit(str(error)) from error
