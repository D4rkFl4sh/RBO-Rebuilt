"""Preserve committed opaque character saves between isolated manual sessions."""
import argparse
import hashlib
import json
import os
import re
import stat
import uuid
from pathlib import Path

NAME = re.compile(r"chr_data(?:0[1-9]|[1-9][0-9])\.sav", re.I)
MAX_SAVE_BYTES = 1024*1024
DELETED = re.compile(r"\.chr-deleted(0[1-9]|[1-9][0-9])\.flag")
RECOVERY = re.compile(r"online-recovery-\d{2}-[0-9a-f]{64}\.sav", re.I)

def deletion_markers(folder):
    markers={}
    for path in folder.iterdir():
        match=DELETED.fullmatch(path.name)
        if match:
            regular(path)
            if path.read_bytes()!=b'1':raise ValueError('Invalid character deletion marker')
            markers['chr_data'+match[1]+'.sav']=path
    return markers

def regular(path):
    info=path.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_nlink!=1 or getattr(info,'st_file_attributes',0)&0x400:
        raise ValueError('Character save must be an independent regular file')
    limit=2*1024*1024 if path.suffix.lower() in {'.rep','.sim'} else MAX_SAVE_BYTES
    # 004339D0 writes the top replay with a .sav extension, unlike numbered slots.
    if re.fullmatch(r'TARankingTop(?:-[0-9a-f]{64})?\.sav', path.name, re.I):
        limit=1_300_388
    if not 0<info.st_size<=limit:
        raise ValueError('Character save size outside bounded contract')
    return info

def directory(path):
    path=Path(path).absolute()
    if path.resolve()!=path or getattr(path.stat(),'st_file_attributes',0)&0x400:
        raise ValueError('Linked character directory')
    return path

def digest(data):return hashlib.sha256(data).hexdigest()

def write_new_or_replace(path,data):
    if path.exists():regular(path)
    temporary=path.with_name('.character-'+uuid.uuid4().hex+'.tmp')
    try:
        with temporary.open('xb')as output:
            output.write(data);output.flush();os.fsync(output.fileno())
        os.replace(temporary,path)
    finally:
        if temporary.exists():temporary.unlink()

def preserve(profile,name,data):
    versions=profile/'versions';versions.mkdir(exist_ok=True);directory(versions)
    backup=versions/(Path(name).stem+'-'+digest(data)+Path(name).suffix)
    if backup.exists():
        regular(backup)
        if backup.read_bytes()!=data:raise ValueError('Version hash mismatch')
    else:write_new_or_replace(backup,data)

def seed_secondary(profile, primary):
    profile=directory(profile);primary=directory(primary)
    marker=profile/".initialized"
    if marker.exists():return
    for source in primary.iterdir():
        if not (NAME.fullmatch(source.name) or DELETED.fullmatch(source.name)):continue
        regular(source);target=profile/source.name.lower()
        if not target.exists():write_new_or_replace(target,source.read_bytes())
    write_new_or_replace(marker,b"1")


def prepare(config,profile,history,pattern=NAME,*,copy_pool=None,secondary_slot=None):
    config=directory(config);profile=directory(profile);history=directory(history)
    imported=[]
    # Bootstrap only missing slots from the latest completed on-disk commit.
    # Prior sessions and every different historical save remain untouched.
    candidates={}
    deleted=deletion_markers(profile)if pattern is NAME else {}
    for run in history.iterdir():
        if not run.is_dir() or run.is_symlink() or run.name==config.parent.name:continue
        marker=run/'secondary-session.flag'
        if secondary_slot is None:
            if marker.is_file():continue
        elif not marker.is_file() or marker.read_text(encoding='utf-8-sig').strip()!=str(secondary_slot):continue
        folder=run/'configuration'
        if not folder.is_dir():continue
        directory(folder)
        for save in folder.iterdir():
            if not pattern.fullmatch(save.name):continue
            try:info=regular(save)
            except ValueError:continue
            key=save.name.lower()
            if key in deleted:continue
            if key not in candidates or info.st_mtime_ns>candidates[key][0]:candidates[key]=(info.st_mtime_ns,save)
    for name,(_,source)in candidates.items():
        target=profile/name
        if not target.exists() or source.stat().st_mtime_ns>regular(target).st_mtime_ns:
            if target.exists():preserve(profile,name,target.read_bytes())
            data=source.read_bytes();preserve(profile,name,data);write_new_or_replace(target,data)
            imported.append(dict(slot=name,source=str(source),sha256=digest(data)))
    copied=[]
    pending={}
    for source in profile.iterdir():
        if not pattern.fullmatch(source.name):continue
        if source.name.lower()in deleted:continue
        regular(source);data=source.read_bytes();target=config/source.name.lower()
        if target in pending or target.exists():raise ValueError('Fresh session already contains a character save')
        if copy_pool is None:
            write_new_or_replace(target,data)
        else:
            pending[target]=copy_pool.submit(write_new_or_replace,target,data)
        copied.append(dict(slot=target.name,sha256=digest(data)))
    for task in pending.values():
        task.result()
    for marker in deleted.values():write_new_or_replace(config/marker.name,b'1')
    return dict(imported=imported,copied=copied)

def commit(config,profile,pattern=NAME):
    config=directory(config);profile=directory(profile);saved=[]
    deleted=[]
    if pattern is NAME:
        for name,marker in deletion_markers(config).items():
            if (config/name).exists():continue # Slot was recreated, or deletion failed.
            target=profile/name
            if target.exists():regular(target);preserve(profile,name,target.read_bytes())
            write_new_or_replace(profile/marker.name,b'1')
            if target.exists():target.unlink()
            deleted.append(name)
    for source in config.iterdir():
        if not pattern.fullmatch(source.name):continue
        regular(source);data=source.read_bytes();target=profile/source.name.lower()
        if target.exists():regular(target);preserve(profile,target.name,target.read_bytes())
        preserve(profile,target.name,data);write_new_or_replace(target,data)
        if pattern is NAME:
            marker=profile/('.chr-deleted'+target.name[8:10]+'.flag')
            if marker.exists():regular(marker);marker.unlink()
        saved.append(dict(slot=target.name,sha256=digest(data)))
    recovered=[]
    if pattern is NAME:
        for source in config.iterdir():
            if not RECOVERY.fullmatch(source.name):continue
            regular(source);data=source.read_bytes()
            target=profile/source.name.lower()
            if target.exists() and target.read_bytes()!=data:
                # Distinct encodings of the same record receive an independent backup.
                preserve(profile,target.name,data)
            elif not target.exists():write_new_or_replace(target,data)
            recovered.append(target.name)
    result=dict(saved=saved,deleted=deleted)
    if pattern is NAME:result["recovered"]=recovered
    return result

def main(pattern=NAME,description=__doc__):
    parser=argparse.ArgumentParser(description=description);parser.add_argument('mode',choices=['prepare','commit']);parser.add_argument('--config',type=Path,required=True);parser.add_argument('--profile',type=Path,required=True);parser.add_argument('--history',type=Path);parser.add_argument('--report',type=Path,required=True);args=parser.parse_args()
    # CLI mutations are restricted to this project's owned out tree.
    root=Path(__file__).resolve().parents[1]/'out'
    for path in [args.config,args.profile,args.report.parent]+([args.history]if args.history else[]):
        if not path.resolve().is_relative_to(root.resolve()):raise ValueError('Character storage must remain inside project out')
    result=prepare(args.config,args.profile,args.history,pattern)if args.mode=='prepare'else commit(args.config,args.profile,pattern)
    args.report.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
if __name__=='__main__':main()
