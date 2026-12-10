"""Lossless local NTFS compression of explicitly inventoried output files.

This does not archive, remove, rename or link evidence. Existing consumers keep
their paths. Plans and flushed journals remain local under out/maintenance.
"""
import argparse
import ctypes
from ctypes import wintypes as w
import hashlib
import json
import os
from pathlib import Path


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def checked_path(root, relative):
    rel = Path(relative)
    if rel.is_absolute() or ".." in rel.parts or not rel.parts:
        raise ValueError("Expected project-relative output path")
    if rel.parts[0] not in ("out", "target"):
        raise ValueError("Only output/cache paths may be compressed")
    path = root / rel
    cursor = path
    while cursor != root:
        if cursor.is_symlink() or cursor.is_junction():
            raise ValueError("Linked paths require separate review")
        cursor = cursor.parent
    return path


class Ntfs:
    def __init__(self):
        if os.name != "nt":
            raise RuntimeError("This operation requires Windows NTFS")
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        self.kernel.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD,
                                           w.LPVOID, w.DWORD, w.DWORD, w.HANDLE]
        self.kernel.CreateFileW.restype = w.HANDLE
        self.kernel.CloseHandle.argtypes = [w.HANDLE]
        self.kernel.DeviceIoControl.argtypes = [w.HANDLE, w.DWORD, w.LPVOID,
                                               w.DWORD, w.LPVOID, w.DWORD,
                                               ctypes.POINTER(w.DWORD), w.LPVOID]
        self.kernel.DeviceIoControl.restype = w.BOOL
        self.kernel.GetCompressedFileSizeW.argtypes = [w.LPCWSTR, ctypes.POINTER(w.DWORD)]
        self.kernel.GetCompressedFileSizeW.restype = w.DWORD

    def disk_bytes(self, path):
        high = w.DWORD()
        ctypes.set_last_error(0)
        low = self.kernel.GetCompressedFileSizeW(str(path), ctypes.byref(high))
        error = ctypes.get_last_error()
        if low == 0xFFFFFFFF and error:
            raise ctypes.WinError(error)
        return high.value << 32 | low

    def compress(self, path):
        # FILE_FLAG_BACKUP_SEMANTICS also permits setting inheritance on a directory.
        handle = self.kernel.CreateFileW(str(path), 0xC0000000, 7, None, 3, 0x02000000, None)
        if handle == ctypes.c_void_p(-1).value:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            algorithm = w.USHORT(2)  # COMPRESSION_FORMAT_LZNT1; ordinary NTFS, no WOF.
            returned = w.DWORD()
            if not self.kernel.DeviceIoControl(handle, 0x9C040, ctypes.byref(algorithm),
                                               2, None, 0, ctypes.byref(returned), None):
                raise ctypes.WinError(ctypes.get_last_error())
        finally:
            self.kernel.CloseHandle(handle)


def apply_plan(root, plan_path):
    plan_path = plan_path.resolve(strict=True)
    if not plan_path.is_relative_to(root / "out" / "maintenance"):
        raise ValueError("Plan must be local maintenance evidence")
    plan = json.loads(plan_path.read_text(encoding="utf-8-sig"))
    if Path(plan["root"]).resolve() != root:
        raise ValueError("Wrong checkout")
    native = Ntfs()
    journal = plan_path.with_suffix(".compression.jsonl")
    with journal.open("x", encoding="utf-8", buffering=1) as output:
        for row in plan["items"]:
            if row["action"] != "ntfs_compress" or row["category"] not in ("A", "B", "C", "D", "E"):
                raise ValueError("Missing retention classification")
            path = checked_path(root, row["path"])
            before = path.stat()
            if not path.is_file() or before.st_size != row["bytes"]:
                raise ValueError("Expected unchanged regular file")
            aliases = row.get("existing_immutable_aliases", [])
            if before.st_nlink != 1:
                # Cargo already links some immutable artifacts. Do not create new
                # links, touch externally linked files or accept writable saves.
                if path.suffix.lower() not in (".pdb", ".exe", ".dll", ".rlib", ".rmeta"):
                    raise ValueError("Linked mutable/unknown evidence requires review")
                checked = [checked_path(root, alias) for alias in aliases]
                if (len(set(checked)) != before.st_nlink or path not in checked
                        or any(not path.samefile(alias) for alias in checked)):
                    raise ValueError("Every existing immutable alias must remain inside the project")
            if digest(path) != row["sha256"]:
                raise ValueError("Content changed after classification: " + row["path"])
            allocated_before = native.disk_bytes(path)
            native.compress(path)
            after = path.stat()
            if (digest(path) != row["sha256"] or after.st_size != before.st_size
                    or after.st_nlink != before.st_nlink):
                raise ValueError("Integrity check failed: " + row["path"])
            result = dict(row, disk_before=allocated_before,
                          disk_after=native.disk_bytes(path), hash_verified=True)
            output.write(json.dumps(result, separators=(",", ":")) + "\n")
        for relative in plan.get("inherit_directories", []):
            path = checked_path(root, relative)
            if not path.is_dir():
                raise ValueError("Missing inheritance directory")
            native.compress(path)
            output.write(json.dumps(dict(path=relative, action="inherit_compression")) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    args = parser.parse_args()
    apply_plan(Path(__file__).resolve().parents[1], args.plan)


if __name__ == "__main__":
    main()
