"""Assemble the local Windows installer without compiling or embedding game data."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import os
import zipfile

from build_portable import portable_ui, is_english_patch_override, seed_gallery


def release_changelog(markdown):
    """Keep explicitly versioned release sections starting at 2.9.0."""
    headings = list(re.finditer(r"(?m)^##[ \t]+([^\r\n]+)", markdown))
    entries = []
    for index, heading in enumerate(headings):
        version = re.match(r"^\[?v?(\d+\.\d+\.\d+)\]?(?=\s|$)", heading[1])
        if version and tuple(map(int, version[1].split("."))) >= (2, 9, 0):
            end = headings[index + 1].start() if index + 1 < len(headings) else len(markdown)
            entries.append(markdown[heading.start():end].strip())
    return "# Release changelog\n" + ("\n" + "\n\n".join(entries) + "\n" if entries else "")


def record(name, data, category):
    return dict(path=name, bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), category=category)


def add_tree(archive, root, prefix, include=lambda _: True):
    for path in sorted(root.rglob("*")):
        if path.is_file():
            if path.is_symlink() or not path.resolve().is_relative_to(root):
                raise ValueError(f"Linked input: {path}")
            relative = path.relative_to(root)
            if include(relative):
                archive.write(path, prefix + "/" + relative.as_posix())


def vendor_matches_lock(vendor, lockfile):
    if not vendor.is_dir():
        return False
    with lockfile.open("rb") as lock:
        required = {(entry["name"], entry["version"])
                    for entry in tomllib.load(lock)["package"]
                    if entry.get("source", "").startswith("registry+")}
    available = set()
    for manifest in vendor.glob("*/Cargo.toml"):
        if not (manifest.parent / ".cargo-checksum.json").is_file():
            continue
        with manifest.open("rb") as source:
            package = tomllib.load(source)["package"]
        available.add((package["name"], package["version"]))
    return required <= available


def local_release(version, destination):
    root = Path(__file__).resolve().parents[1]
    tools = root.parent / "tools"
    rust = Path.home() / ".rustup/toolchains/1.100.0-x86_64-pc-windows-gnu"
    mingw = tools / "w64devkit/w64devkit"
    ffmpeg = tools / "ffmpeg/ffmpeg-master-latest-win64-gpl-shared"
    vendor = root / "out/installer-vendor"
    for path in (root / "Portable/portable-package.json", root / "RBO-Rebuilt.exe",
                 rust, mingw, ffmpeg):
        if not path.exists():
            raise FileNotFoundError(f"Missing local release input: {path}")
    with tempfile.TemporaryDirectory(prefix="release-kit-", dir=root / "out") as scratch:
        archive = Path(scratch) / "source.zip"
        kit = Path(scratch) / "source"
        print(f"Preparing current compiler sources for v{version}", flush=True)
        subprocess.run([sys.executable, "-B", str(root / "scripts/create_compiler_kit.py"),
                        str(archive), "--version", version], check=True, cwd=root)
        with zipfile.ZipFile(archive) as source:
            source.extractall(kit)
        if not vendor_matches_lock(vendor, root / "Cargo.lock"):
            # A newly adopted runtime dependency must also be available in
            # the offline user compiler bundle. Refresh only during the
            # developer's requested release packaging, in temporary storage.
            vendor = Path(scratch) / "vendor"
            rust_home = tools / "rbo-native/rust"
            environment = os.environ.copy()
            environment["CARGO_HOME"] = str(rust_home / "cargo")
            environment["RUSTUP_HOME"] = str(rust_home / "rustup")
            print("Preparing locked offline compiler dependencies", flush=True)
            subprocess.run(
                [str(rust_home / "cargo/bin/cargo.exe"), "+1.100.0", "vendor",
                 "--locked", str(vendor)], cwd=root, env=environment, check=True)
            if not vendor_matches_lock(vendor, root / "Cargo.lock"):
                raise ValueError("Offline dependency bundle is incomplete")
        print("Packaging the offline tools and user launcher", flush=True)
        subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()),
                        "--destination", destination, "--kit", kit, "--rust", rust,
                        "--mingw", mingw, "--ffmpeg", ffmpeg, "--vendor", vendor],
                       check=True, cwd=root)


def main():
    if "--local-version" in sys.argv:
        local = argparse.ArgumentParser(description=__doc__)
        local.add_argument("--local-version", required=True)
        local.add_argument("--destination", required=True, type=Path)
        args = local.parse_args()
        return local_release(args.local_version, args.destination)

    argparse_parser = argparse.ArgumentParser(description=__doc__)
    for name in ("destination", "kit", "rust", "mingw", "ffmpeg", "vendor"):
        argparse_parser.add_argument("--" + name, required=True, type=Path)
    a = argparse_parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    release_root = (root / "Release").resolve(strict=True)
    destination = a.destination.resolve()
    if destination.parent != release_root or destination.suffix.lower() != ".exe" or destination.exists():
        raise ValueError("Choose a new .exe directly inside the local Release directory.")
    kit, rust, mingw, ffmpeg, vendor = (getattr(a, n).resolve(strict=True)
                                        for n in ("kit", "rust", "mingw", "ffmpeg", "vendor"))
    for required in (kit / "compiler-kit.json", rust / "bin/rustc.exe", rust / "bin/cargo.exe",
                     rust / "lib/rustlib/x86_64-pc-windows-gnu/lib", mingw / "bin/gcc.exe",
                     mingw / "bin/dlltool.exe", mingw / "bin/as.exe",
                     rust / "lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained/x86_64-w64-mingw32-gcc.exe",
                     ffmpeg / "bin/ffmpeg.exe", vendor / "serde/.cargo-checksum.json"):
        if not required.exists():
            raise ValueError(f"Missing prerequisite: {required}")
    v = json.loads((kit / "compiler-kit.json").read_text(encoding="utf-8-sig"))["product_version"]

    # Reuse checksums for the supported original. No game file is read into the archive.
    portable = root / "Portable"
    previous = json.loads((portable / "portable-package.json").read_text(encoding="utf-8-sig"))
    files = [entry for entry in previous["files"] if entry["category"] == "game_data"
             and not is_english_patch_override(entry["path"].removeprefix("GameData/"))]
    manifest = dict(schema_version=1, product_version=v, launcher_version=previous["launcher_version"],
                    graphics_api_version=2, source_sha256=previous["source_sha256"],
                    source_data_policy="base_stage_scripts_and_stage_select_packed",
                    runtime_sha256=None, recompile_only=True, opening_from_original=True,
                    diagnostics_privacy="game_only",
                    initial_user_files=[], files=files)
    content = {
        "RBO-Rebuilt.exe": ((root / "RBO-Rebuilt.exe").read_bytes(), "launcher"),
        "scripts/rbo_launcher.ps1": (portable_ui(root, include_tester_media=False).encode("utf-8-sig"), "launcher_script"),
        "Runtime/portable-runtime.json": (
            json.dumps({"schema_version": 1, "source_sha256": manifest["source_sha256"]}).encode(),
            "runtime_metadata"),
        "Runtime/Defaults/SystemConfig.cnf": (
            struct.pack("<19I", 2, 0, 1, 0, 0, 16, 16, 16, 16, 16, 16, 2, 2, 1, 0, 60, 0, 0, 0),
            "default_configuration"),
        "Runtime/Defaults/TARanking.sav": (b"", "default_configuration"),
    }
    for script in ("tester_dialog.ps1", "tester_update.ps1", "github_testing.ps1",
                   "recompile_dialog.ps1", "portable_recompile.ps1", "session_process.ps1"):
        content["scripts/" + script] = ((root / "scripts" / script).read_bytes(), "launcher_script")
    content["scripts/run_current_test.ps1"] = (
        (root / "scripts/portable_runner.ps1").read_text(encoding="utf-8-sig").encode("utf-8-sig"),
        "launcher_script")
    changelog = (root / "docs/development/CHANGELOG.md").read_text(encoding="utf-8-sig")
    content["CHANGELOG.md"] = (release_changelog(changelog).encode("utf-8"), "notices")
    def add_artwork(source, relative):
        content["Artwork/" + Path(relative).name] = (source.read_bytes(), "launcher_artwork")

    seed_gallery(root, add_artwork)
    for name in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
        content[name] = ((root / name).read_bytes(), "notices")
    for name, (data, category) in content.items():
        files.append(record(name, data, category))

    bootstrap = (root / "scripts/installer_bootstrap.ps1").read_text(encoding="utf-8-sig")
    payload = base64.b64encode(bootstrap.encode("utf-16le")).decode("ascii")
    stub = r"""
#include <windows.h>
#include <wchar.h>
int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, LPWSTR args, int show) {
    (void)instance; (void)previous; (void)args; (void)show;
    static const wchar_t encoded[] = L"PAYLOAD";
    static wchar_t self[32768], command[32768], program[MAX_PATH * 2];
    wchar_t system[MAX_PATH];
    DWORD length = GetModuleFileNameW(NULL, self, 32768);
    if (!length || length >= 32768 || !SetEnvironmentVariableW(L"RBO_INSTALLER_FILE", self)) return 1;
    if (!GetSystemDirectoryW(system, MAX_PATH)) return 1;
    swprintf(program, MAX_PATH * 2, L"%ls\\WindowsPowerShell\\v1.0\\powershell.exe", system);
    if (swprintf(command, 32768, L"powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -EncodedCommand %ls", encoded) < 0) return 1;
    STARTUPINFOW startup = {0};
    PROCESS_INFORMATION child = {0};
    startup.cb = sizeof(startup);
    if (!CreateProcessW(program, command, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, system, &startup, &child)) {
        MessageBoxW(NULL, L"Could not open the installer.", L"RBO-Rebuilt", MB_ICONERROR);
        return 1;
    }
    CloseHandle(child.hThread);
    WaitForSingleObject(child.hProcess, INFINITE);
    DWORD code = 1;
    GetExitCodeProcess(child.hProcess, &code);
    CloseHandle(child.hProcess);
    return (int)code;
}
""".replace("PAYLOAD", payload)
    with tempfile.TemporaryDirectory(prefix="rbo-setup-", dir=root / "out") as temporary:
        temporary = Path(temporary)
        c_path, stub_path, zip_path = (temporary / name for name in ("stub.c", "stub.exe", "payload.zip"))
        c_path.write_text(stub, encoding="ascii")
        subprocess.run([str(mingw / "bin/gcc.exe"), str(c_path), "-O2", "-Wall", "-Wextra",
                        "-municode", "-mwindows", "-o", str(stub_path)], check=True)
        with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=3,
                             strict_timestamps=False) as bundle:
            for name, (data, _) in content.items():
                bundle.writestr(name, data)
            bundle.writestr("portable-package.json", json.dumps(manifest, indent=2))
            for name in ("compiler-kit.json", "Cargo.toml", "Cargo.lock"):
                bundle.write(kit / name, "Compiler/" + name)
            add_tree(bundle, kit / "crates", "Compiler/crates")
            add_tree(bundle, vendor, "Vendor")
            add_tree(bundle, rust / "bin", "Tools/Rust/bin", lambda p: p.suffix in {".exe", ".dll"}
                     and not p.name.startswith(("rustdoc", "rustfmt", "cargo-fmt")))
            add_tree(bundle, rust / "lib", "Tools/Rust/lib", lambda p: p.suffix != ".pdb")
            for path in rust.glob("*"):
                if path.is_file() and path.name.startswith(("LICENSE", "COPYRIGHT")):
                    bundle.write(path, "Tools/Rust/" + path.name)
            for tool in ("dlltool.exe", "as.exe"):
                bundle.write(mingw / "bin" / tool, "Tools/Binutils/" + tool)
            for path in mingw.glob("COPYING*"):
                bundle.write(path, "Tools/Binutils/" + path.name)
            for path in (ffmpeg / "bin").iterdir():
                if path.name == "ffmpeg.exe" or path.suffix.lower() == ".dll":
                    bundle.write(path, "Tools/" + path.name)
            bundle.write(ffmpeg / "LICENSE.txt", "Tools/FFmpeg-LICENSE.txt")
            names = bundle.namelist()
            if len(names) != len(set(names)) or any(n.startswith(("GameData/", "Media/", "Updater/"))
                                                    or n.endswith((".avi", ".mpg", ".sav")) and n != "Runtime/Defaults/TARanking.sav"
                                                    for n in names):
                raise ValueError("Unexpected asset or duplicate in installer payload.")
        staging = destination.with_suffix(".pending")
        with staging.open("xb") as output:
            for input_path in (stub_path, zip_path):
                with input_path.open("rb") as handle:
                    shutil.copyfileobj(handle, output, length=1024*1024)
            output.write(struct.pack("<Q8s", zip_path.stat().st_size, b"RBOSET01"))
        staging.rename(destination)
    print(destination)


if __name__ == "__main__":
    main()

