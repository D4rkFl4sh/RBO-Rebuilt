"""Verify the development AVI. Cache only on Windows with stable file identity."""
import hashlib
import json
import os
import sys
import tempfile
from pathlib import Path


def identity(stream):
    if os.name != "nt":
        return None
    import ctypes
    import msvcrt
    stat = os.fstat(stream.fileno())
    # FILE_BASIC_INFO includes the NT change time even if LastWriteTime was restored.
    info = (ctypes.c_longlong * 5)()
    handle = ctypes.c_void_p(msvcrt.get_osfhandle(stream.fileno()))
    if not ctypes.windll.kernel32.GetFileInformationByHandleEx(
            handle, 0, ctypes.byref(info), ctypes.sizeof(info)):
        return None
    if not stat.st_ino or not info[3]:
        return None
    return [stat.st_dev, stat.st_ino, stat.st_size, info[0], info[2], info[3]]


def verify(asset, expected, receipt):
    with asset.open("rb") as stream:
        key = identity(stream)
        record = dict(path=str(asset.resolve()), identity=key, sha256=expected)
        if key:
            try:
                if receipt.stat().st_size < 4096 and json.loads(receipt.read_bytes()) == record:
                    return "unchanged"
            except (OSError, ValueError):
                pass
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected:
            raise ValueError("Prepared opening SHA-256 mismatch")
        if not key or key != identity(stream):
            return "verified"
    try:
        with tempfile.NamedTemporaryFile(dir=receipt.parent, delete=False) as tmp:
            tmp.write(json.dumps(record).encode())
        try:
            os.replace(tmp.name, receipt)
        finally:
            Path(tmp.name).unlink(missing_ok=True)
    except OSError:
        pass  # Read-only cache. Next launch performs a full check.
    return "verified"


if __name__ == "__main__":
    print(verify(Path(sys.argv[1]), sys.argv[2].lower(), Path(sys.argv[3])))
