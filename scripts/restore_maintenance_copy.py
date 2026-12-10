"""Restore one classified identical copy, without overwriting or hard-linking data."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def checked_path(root, relative):
    relative = Path(relative)
    if relative.is_absolute() or not relative.parts or ".." in relative.parts:
        raise ValueError("Expected a relative path without parent traversal")
    path = root / relative
    if not path.is_relative_to(root / "out") and not path.is_relative_to(root / "target"):
        raise ValueError("Only local output/cache copies may be restored")
    cursor = path
    while cursor != root:
        if cursor.is_symlink() or cursor.is_junction():
            raise ValueError("Linked paths require separate review")
        cursor = cursor.parent
        if not cursor.is_relative_to(root):
            raise ValueError("Path escaped project")
    return path


def restore_copy(root, entry):
    root = Path(root).resolve(strict=True)
    if entry.get("category") != "C":
        raise ValueError("Only recorded identical copies can be restored")
    destination = checked_path(root, entry["path"])
    canonical = checked_path(root, entry["canonical"])
    expected = entry["sha256"]
    if canonical.stat().st_size != entry["bytes"] or digest(canonical) != expected:
        raise ValueError("Canonical content differs from the retention record")
    if destination.exists():
        if destination.stat().st_size != entry["bytes"] or digest(destination) != expected:
            raise FileExistsError("Existing destination differs; nothing overwritten")
        return False
    if not destination.parent.is_dir():
        raise ValueError("Expected original parent directory to remain present")
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(dir=destination.parent, prefix=destination.name+".restore-", suffix=".tmp", delete=False) as output:
            temporary = Path(output.name)
            value = hashlib.sha256()
            with canonical.open("rb") as source:
                for block in iter(lambda: source.read(1024 * 1024), b""):
                    value.update(block)
                    output.write(block)
            output.flush()
            os.fsync(output.fileno())
        if value.hexdigest() != expected or temporary.stat().st_size != entry["bytes"]:
            raise ValueError("Canonical changed during restoration")
        if destination.exists():
            raise FileExistsError("Destination appeared during restoration")
        # Windows rename refuses to replace an existing destination. Each copy
        # owns fresh storage, including mutable ranking fixtures.
        if os.name != "nt":
            raise RuntimeError("This maintenance restore currently targets Windows")
        temporary.rename(destination)
        temporary = None
        return True
    finally:
        if temporary is not None:
            checked_path(root, temporary.relative_to(root)).unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plan", type=Path, required=True)
    parser.add_argument("--path", required=True, help="Exact project-relative path from the saved plan")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    plan_path = checked_path(root, args.plan.absolute().relative_to(root))
    if not plan_path.is_relative_to(root / "out" / "maintenance"):
        parser.error("Use a saved local maintenance plan")
    plan = json.loads(plan_path.read_text(encoding="utf-8-sig"))
    if Path(plan["root"]).resolve() != root:
        parser.error("Plan belongs to another checkout")
    selected = [row for row in plan["items"] if row["path"] == args.path.replace(chr(92), "/")]
    if len(selected) != 1:
        parser.error("Select exactly one path recorded in this plan")
    changed = restore_copy(root, selected[0])
    print("Restored independent copy" if changed else "Existing copy already matches")


if __name__ == "__main__":
    main()
