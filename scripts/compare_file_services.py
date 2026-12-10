"""Own read-only service sequence vs actual Win32 calls on synthetic local data."""
import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import subprocess


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--runner',type=Path,required=True);parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();project=Path(__file__).resolve().parents[1];output=args.output.resolve()
    if project/'out' not in output.parents or output.exists():parser.error('New output under project/out required')
    output.mkdir();root=output/'fixture';root.mkdir();path=root/'sample.bin';path.write_bytes(bytes([0,1,255,128,65,42,99]));before=hashlib.sha256(path.read_bytes()).hexdigest()
    kernel=c.WinDLL('kernel32',use_last_error=True)
    kernel.CreateFileA.argtypes=[c.c_char_p,w.DWORD,w.DWORD,c.c_void_p,w.DWORD,w.DWORD,w.HANDLE];kernel.CreateFileA.restype=w.HANDLE
    kernel.ReadFile.argtypes=[w.HANDLE,c.c_void_p,w.DWORD,c.POINTER(w.DWORD),c.c_void_p];kernel.ReadFile.restype=w.BOOL
    kernel.GetFileSize.argtypes=[w.HANDLE,c.POINTER(w.DWORD)];kernel.GetFileSize.restype=w.DWORD
    kernel.SetFilePointer.argtypes=[w.HANDLE,w.LONG,c.POINTER(w.LONG),w.DWORD];kernel.SetFilePointer.restype=w.DWORD
    kernel.CloseHandle.argtypes=[w.HANDLE];kernel.CloseHandle.restype=w.BOOL
    invalid=c.c_void_p(-1).value;rows=[]
    def row(op,value,ok,aux=0,data=None):return dict(op=op,value=value,error=0 if ok else c.get_last_error(),aux=aux,data=[] if data is None else list(data))
    def open_file(relative,share):
        c.set_last_error(0);return kernel.CreateFileA(str(root/relative).encode('mbcs'),0x80000000,share,None,3,128,None)
    handle=open_file('sample.bin',1)
    if handle in (None,invalid):raise OSError(c.get_last_error(),'Native fixture open failed')
    try:
        rows.append(row('open',1,True))
        other=open_file('sample.bin',0);ok=other not in (None,invalid);rows.append(row('sharing_conflict',int(ok),ok))
        if ok:kernel.CloseHandle(other)
        high=w.DWORD(999);c.set_last_error(0);value=kernel.GetFileSize(handle,c.byref(high));rows.append(row('size',value,value!=0xffffffff,high.value))
        def read(op,h,count):
            buffer=(c.c_ubyte*8)(*([0xa5]*8));got=w.DWORD(999);c.set_last_error(0)
            value=kernel.ReadFile(h,buffer,count,c.byref(got),None);rows.append(row(op,int(bool(value)),bool(value),got.value,buffer))
        def seek(op,distance,method):
            c.set_last_error(0);value=kernel.SetFilePointer(handle,distance,None,method);rows.append(row(op,value,value!=0xffffffff))
        read('read3',handle,3);seek('position',0,1);seek('end_minus2',-2,2);read('partial',handle,8);read('eof',handle,8)
        seek('negative_begin',-1,0);seek('begin',0,0);seek('invalid_method',0,99)
        c.set_last_error(0);value=kernel.GetFileSize(invalid,None);rows.append(row('invalid_size',value,value!=0xffffffff))
        read('invalid_read',invalid,8)
    finally:
        c.set_last_error(0);value=kernel.CloseHandle(handle);rows.append(row('close',int(bool(value)),bool(value)))
    c.set_last_error(0);value=kernel.CloseHandle(handle);rows.append(row('double_close',int(bool(value)),bool(value)))
    for op,relative in [('missing_file','missing.bin'),('missing_directory','missing/child.bin'),('directory','.')]:
        value=open_file(relative,1);ok=value not in (None,invalid);rows.append(row(op,int(ok),ok))
        if ok:kernel.CloseHandle(value)
    observed=json.loads(subprocess.run([str(args.runner.resolve()),str(root)],capture_output=True,text=True,check=True,timeout=30).stdout)
    if len(rows)!=len(observed):raise ValueError('Observation count mismatch')
    cases=[dict(op=a['op'],passed=a==b,expected=a,observed=b) for a,b in zip(rows,observed)]
    unchanged=hashlib.sha256(path.read_bytes()).hexdigest()==before and {p.name for p in root.iterdir()}=={'sample.bin'}
    report=dict(total=len(cases),passed=sum(item['passed'] for item in cases),cases=cases,fixture_unchanged=unchanged,
                scope='Read-only small ASCII file subset: sharing/errors, size/cursor, reads/EOF, seek, close; own fixture, no writes/overlapped/general path encoding')
    (output/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(f"Native file services: {report['passed']}/{report['total']}")
    if report['passed']!=report['total'] or not unchanged:raise SystemExit(1)


if __name__=='__main__':main()
