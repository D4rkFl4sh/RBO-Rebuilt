"""Read-only installation inventory. Records metadata and hashes, never asset bytes."""

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path


def inventory(root):
    root = root.resolve(strict=True)
    if not root.is_dir():
        raise ValueError("Installation must be a directory")
    files = []
    skipped = []
    for path in sorted(root.rglob("*")):
        if path.is_symlink() or path.is_junction():
            skipped.append(path.relative_to(root).as_posix())
            continue
        # Do not inventory through directory links, including links outside root.
        if any(p.is_symlink() or p.is_junction() for p in path.parents if p != root):
            continue
        if not path.is_file():
            continue
        before = path.stat()
        digest = hashlib.sha256()
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(chunk)
        after = path.stat()
        if (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns):
            raise RuntimeError(f"File changed during audit: {path.name}")
        files.append({"path": path.relative_to(root).as_posix(),
                      "size": before.st_size, "sha256": digest.hexdigest()})
    extensions = Counter(Path(f["path"]).suffix.lower() or "(none)" for f in files)
    return {"schema_version": 1, "method": "read-only SHA-256; no execution or extraction",
            "file_count": len(files), "total_bytes": sum(f["size"] for f in files),
            "extensions": dict(sorted(extensions.items())), "skipped_links": skipped,
            "files": files}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("installation", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    root = args.installation.resolve(strict=True)
    output = args.output.resolve()
    if output == root or root in output.parents:
        parser.error("Output must be outside the installation")
    report = inventory(root)
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("x", encoding="utf-8", newline="\n") as stream:
        json.dump(report, stream, ensure_ascii=True, indent=2)
        stream.write("\n")
    print(f"Audited {report['file_count']} files, {report['total_bytes']} bytes")


if __name__ == "__main__":
    main()
