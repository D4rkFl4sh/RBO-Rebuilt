"""Create a source-only kit for local recompilation. Does not build or publish."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, help="New .zip file")
    parser.add_argument("--version", required=True, help="Version of the supplied compiler source")
    args = parser.parse_args()
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", args.version):
        parser.error("Version must have three numeric components.")
    if args.destination.suffix.lower() != ".zip":
        parser.error("Destination must be a .zip file.")
    root = Path(__file__).resolve().parents[1]
    # Explorer-started Builder jobs do not inherit the developer shell's PATH.
    bundled = root.parent / "tools/mingit/cmd/git.exe"
    git = str(bundled) if bundled.is_file() else shutil.which("git")
    if not git:
        parser.error(f"Cannot list compiler sources. Restore {bundled} or add Git to PATH.")
    inputs = subprocess.check_output(
        [git, "ls-files", "--cached", "--others", "--exclude-standard", "-z", "--", "crates", ".cargo/config.toml", "Cargo.toml",
         "Cargo.lock", "rust-toolchain.toml", "LICENSE", "THIRD_PARTY_NOTICES.md"],
        cwd=root,
    ).decode("utf-8").split("\0")
    allowed = {".rs", ".txt", ".toml", ".wgsl", ".hlsl", ".md"}
    paths = []
    for raw in filter(None, inputs):
        path = root / raw
        if raw.startswith("crates/") and path.suffix not in allowed:
            continue
        if path.is_symlink() or not path.is_file() or not path.resolve().is_relative_to(root):
            parser.error(f"Invalid compiler input: {raw}")
        paths.append((raw, path))
    if not any(raw == "crates/rbo-recomp/Cargo.toml" for raw, _ in paths):
        parser.error("The recompilation crate is missing.")
    with args.destination.open("xb") as output:
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("compiler-kit.json", json.dumps({
                "schema_version": 1, "product_version": args.version,
            }, indent=2) + "\n")
            for raw, path in paths:
                archive.write(path, raw)
    print(args.destination)


if __name__ == "__main__":
    main()

