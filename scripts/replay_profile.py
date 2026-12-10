"""Committed paired replay slots, independent copies and hash-verified revisions."""
import argparse,json,re
from pathlib import Path
from character_profile import directory,regular,digest,preserve,write_new_or_replace
PATTERN=re.compile(r'replay([0-9]{2})\.(rep|sim)',re.I)
def index(profile):
 path=profile/'replay-index.json'
 if not path.exists():return {}
 regular(path);data=json.loads(path.read_text())
 if not isinstance(data,dict):raise ValueError('Invalid replay index')
 return data
def export_files(profile):
 profile=directory(profile);result=[]
 for slot,hashes in index(profile).items():
  if not re.fullmatch(r'[0-9]{2}',slot) or set(hashes)!={'rep','sim'}:raise ValueError('Invalid replay slot')
  for ext,h in hashes.items():
   if not re.fullmatch(r'[0-9a-f]{64}',h):raise ValueError('Invalid replay hash')
   p=profile/'versions'/('replay'+slot+'-'+h+'.'+ext);directory(p.parent);regular(p)
   if digest(p.read_bytes())!=h:raise ValueError('Replay revision changed')
   result.append(('replay'+slot+'.'+ext,p))
 return result
def pairs(folder):
 found={}
 for p in folder.iterdir():
  match=PATTERN.fullmatch(p.name)
  if match:
   try:regular(p)
   except ValueError:continue # Preserve incomplete/uncertain files in their session.
   found.setdefault(match[1],{})[match[2].lower()]=p
 return {k:v for k,v in found.items()if set(v)=={'rep','sim'}}
def commit(config,profile):
 config=directory(config);profile=directory(profile);data=index(profile);saved=[]
 for slot,files in pairs(config).items():
  hashes={}
  for ext,p in files.items():
   content=p.read_bytes();name='replay'+slot+'.'+ext;preserve(profile,name,content);hashes[ext]=digest(content)
  data[slot]=hashes;saved.append(dict(slot=slot,hashes=hashes))
 # The index is the only publication point; both immutable revisions exist first.
 write_new_or_replace(profile/'replay-index.json',(json.dumps(data,indent=2)+'\n').encode())
 return dict(saved=saved,incomplete_files=[p.name for p in config.iterdir()if PATTERN.fullmatch(p.name) and PATTERN.fullmatch(p.name)[1]not in pairs(config)])
def prepare(config,profile,history):
 config=directory(config);profile=directory(profile);history=directory(history);known=index(profile);latest={}
 for run in history.iterdir():
  if run.name==config.parent.name or run.is_symlink():continue
  folder=run/'configuration'
  if not folder.is_dir():continue
  directory(folder)
  for slot,files in pairs(folder).items():
   if slot in known:continue
   stamp=min(p.stat().st_mtime_ns for p in files.values())
   if slot not in latest or stamp>latest[slot][0]:latest[slot]=(stamp,files)
 for slot,(_,files)in latest.items():
  known[slot]={}
  for ext,p in files.items():
   content=p.read_bytes();preserve(profile,'replay'+slot+'.'+ext,content);known[slot][ext]=digest(content)
 if latest:write_new_or_replace(profile/'replay-index.json',(json.dumps(known,indent=2)+'\n').encode())
 copied=[]
 for name,p in export_files(profile):
  target=config/name
  if target.exists():raise ValueError('Fresh configuration already has replay data')
  content=p.read_bytes();write_new_or_replace(target,content);copied.append(dict(name=name,sha256=digest(content)))
 return dict(copied=copied,recovered_slots=list(latest))
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['prepare','commit']);p.add_argument('--config',type=Path,required=True);p.add_argument('--profile',type=Path,required=True);p.add_argument('--history',type=Path);p.add_argument('--report',type=Path,required=True);a=p.parse_args()
 root=Path(__file__).resolve().parents[1]/'out'
 for x in [a.config,a.profile,a.report.parent]+([a.history]if a.history else[]):
  if not x.resolve().is_relative_to(root.resolve()):raise ValueError('Replay profile must remain inside project out')
 result=prepare(a.config,a.profile,a.history)if a.mode=='prepare'else commit(a.config,a.profile)
 a.report.write_text(json.dumps(result,indent=2)+'\n')
if __name__=='__main__':main()
