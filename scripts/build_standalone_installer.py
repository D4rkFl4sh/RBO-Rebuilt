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
import os
import zipfile

from build_portable import portable_ui, is_english_patch_override, seed_gallery
from release_changelog import release_changelog


def standalone_game_files(files):
    return [
        entry for entry in files
        if entry["category"] == "game_data"
        and not entry["path"].casefold().startswith("gamedata/data/savedata/")
        and not is_english_patch_override(entry["path"].removeprefix("GameData/"))
    ]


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


class ComponentZip(zipfile.ZipFile):
    # Normalize timestamps so touching an input never forces a download.
    def write(self, filename, arcname):
        info = zipfile.ZipInfo(arcname)
        info.compress_type = zipfile.ZIP_DEFLATED
        info._compresslevel = 3
        with open(filename, "rb") as src, self.open(info, "w") as dst:
            shutil.copyfileobj(src, dst, 1024 * 1024)


def precompile_ui(script):
    """Compile the WinForms helpers once on the release machine."""
    start = script.index("Add-Type -ReferencedAssemblies ")
    first = script.index("@'\n", start) + 3
    end = script.index("\n'@", first)
    csc = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "Dashboard.cs"
        library = source.with_suffix(".dll")
        source.write_text(script[first:end], encoding="utf-8-sig")
        subprocess.run([str(csc), "/nologo", "/target:library", "/optimize+", "/noconfig",
                        "/r:System.dll", "/r:System.Windows.Forms.dll", "/r:System.Drawing.dll",
                        f"/out:{library}", str(source)], check=True)
        data = base64.b64encode(library.read_bytes()).decode("ascii")
    return script[:start] + f"[void][Reflection.Assembly]::Load([Convert]::FromBase64String('{data}'))" + script[end+3:]


def prepare_engine(root, rust, mingw):
    # Only the dependency graph of the generated program. Never read a game
    # binary or collect stale outputs by globbing a shared target directory.
    print("Preparing precompiled engine and generator", flush=True)
    work = root / "out/release-engine"
    work.mkdir(parents=True, exist_ok=True)
    manifest = work / "Cargo.toml"
    spec = ('[package]\nname="engine-probe"\nversion="0.0.0"\nedition="2021"\n'
            '[workspace]\n[lib]\npath="probe.rs"\n[dependencies]\n'
            'rbo-runtime={path="../../crates/rbo-runtime"}\n'
            'rbo-host-win32={path="../../crates/rbo-host-win32"}\nserde_json="=1.0.145"\n')
    for path, data in [(manifest, spec), (work / "probe.rs", "// dependency probe\n")]:
        if not path.exists() or path.read_text() != data:
            path.write_text(data, encoding="ascii")
    env = dict(os.environ, RUSTC=str(rust / "bin/rustc.exe"), CARGO_INCREMENTAL="0",
               CARGO_PROFILE_DEV_OPT_LEVEL="3", CARGO_PROFILE_DEV_DEBUG="0",
               CARGO_PROFILE_DEV_OVERFLOW_CHECKS="true", CARGO_PROFILE_DEV_DEBUG_ASSERTIONS="true",
               RUSTFLAGS="-C link-self-contained=yes",
               CARGO_HOME=str(root.parent / "tools/rbo-native/rust/cargo"))
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    env["PATH"] = os.pathsep.join([str(rust / "bin"), str(mingw / "bin"), env["PATH"]])
    target = work / "target"
    cargo = [str(rust / "bin/cargo.exe"), "build", "--offline", "--target-dir", str(target)]
    subprocess.run([*cargo, "--locked", "--release", "-p", "rbo-recomp"], env=env, cwd=root, check=True)
    shutil.copyfile(root / "Cargo.lock", work / "Cargo.lock")
    result = subprocess.run([*cargo, "--manifest-path", str(manifest), "--message-format=json-render-diagnostics"],
                            cwd=root, env=env, stdout=subprocess.PIPE, check=True)
    lines = result.stdout.splitlines()
    libs, direct = engine_artifacts(target, lines)
    libs.update(native_imports(lines))
    return target / "release/rbo-recomp.exe", libs, direct


def native_imports(lines):
    """Preserve the GNU import libraries Cargo normally supplies to rustc."""
    required, folders = set(), set()
    for line in lines:
        event = json.loads(line)
        if event["reason"] != "build-script-executed":
            continue
        for value in event["linked_libs"]:
            lib = value.split("=")[-1]
            if re.fullmatch(r"winapi_[\w.-]+", lib):
                required.add(f"lib{lib}.a")
        for value in event["linked_paths"]:
            folder = Path(value.removeprefix("native="))
            if folder.name == "lib" and folder.parent.name.startswith(
                    ("winapi-x86_64-pc-windows-gnu-", "windows_x86_64_gnu-")):
                folders.add(folder.resolve(strict=True))
    files = {}
    for folder in folders:
        for path in folder.glob("lib*.a"):
            if path.name not in required and not re.fullmatch(r"libwindows(?:\.\d+)+\.a", path.name):
                continue
            if path.is_symlink() or not path.is_file() or path.name in files:
                raise ValueError(f"Invalid or duplicate native import: {path}")
            files[path.name] = path
    if not required or required - files.keys() or not any(n.startswith("libwindows.") for n in files):
        raise ValueError(f"Incomplete Windows GNU imports: {sorted(required - files.keys())}, paths: {folders}")
    return files


def engine_artifacts(target, lines):
    profile = (target / "debug").resolve()
    required = {"rbo_runtime", "rbo_host_win32", "serde_json"}
    libs, direct = {}, {}
    for line in lines:
        msg = json.loads(line)
        if msg["reason"] != "compiler-artifact":
            continue
        name = msg["target"]["name"]
        if name == "engine_probe":
            continue
        for file in map(Path, msg["filenames"]):
            if file.suffix not in (".rlib", ".dll"):
                continue
            # Cargo can use deps/ or build/<crate>/<hash>/out/. Only use
            # hashed artifacts reported by this invocation, never scan the cache.
            file = file.resolve()
            if not file.is_relative_to(profile) or not re.fullmatch(
                    r".+-[0-9a-f]+\.(rlib|dll)", file.name):
                continue
            if not file.is_file():
                raise ValueError(f"Cargo reported a missing artifact: {file}")
            if file.name in libs and libs[file.name] != file:
                raise ValueError(f"Duplicate engine artifact: {file.name}")
            libs[file.name] = file
            for dep in required:
                if file.name.startswith(f"lib{dep}-") and file.suffix == ".rlib":
                    if dep in direct and direct[dep] != file.name:
                        raise ValueError(f"Ambiguous engine dependency: {dep}")
                    direct[dep] = file.name
    missing = required - direct.keys()
    if missing:
        raise ValueError(f"Missing native engine libraries in {profile}: {', '.join(sorted(missing))}")
    return libs, direct



def make_delta(asset, kind):
    """Copy identical compressed ZIP records, ship only changed bytes."""
    candidates = sorted(asset.parent.glob(f"RBO-Rebuilt-{kind}-*.zip"),
                        key=lambda p: p.stat().st_mtime_ns, reverse=True)
    base = next((p for p in candidates if p != asset and not p.is_symlink()), None)
    if not base or asset.stat().st_size < 1024 * 1024:
        return None
    with base.open("rb") as src:
        old = hashlib.file_digest(src, "sha256").hexdigest()
    if base.name != f"RBO-Rebuilt-{kind}-{old}.zip":
        return None
    def records(path):
        with zipfile.ZipFile(path) as archive:
            offsets = [entry.header_offset for entry in archive.infolist()] + [archive.start_dir, path.stat().st_size]
        with path.open("rb") as stream:
            for start, end in zip(offsets, offsets[1:]):
                data = stream.read(end-start)
                yield (hashlib.sha256(data).digest(), len(data)), start, data
    previous = {key: offset for key, offset, _ in records(base)}
    runs = []
    with tempfile.TemporaryDirectory(dir=asset.parent) as temp:
        patch = Path(temp) / "patch"
        with patch.open("wb") as dst:
            for key, _, data in records(asset):
                offset = previous.get(key, -1)
                if offset == -1:
                    dst.write(data)
                if runs and ((offset == -1 and runs[-1][0] == -1) or
                             (runs[-1][0] >= 0 and sum(runs[-1]) == offset)):
                    runs[-1][1] += len(data)
                else:
                    runs.append([offset, len(data)])
        size = patch.stat().st_size
        if not size or size >= asset.stat().st_size * 0.85 or len(runs) > 512:
            return None
        with patch.open("rb") as stream:
            sha = hashlib.file_digest(stream, "sha256").hexdigest()
        name = f"RBO-Rebuilt-{kind}-{sha}.delta"
        patch.replace(asset.with_name(name))
        return dict(name=name, size=size, sha256=sha, base=old, runs=runs)


def component(path, destination, kind):
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    name = f"RBO-Rebuilt-{kind}-{digest}.zip"
    asset = destination.with_name(name)
    size = path.stat().st_size
    if asset.exists():
        with asset.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"Damaged component: {asset}")
    else:
        path.rename(asset)
    print(f"Component {kind}: {size:,} bytes", flush=True)
    part = dict(name=name, size=size, sha256=digest)
    if kind in ("engine", "libraries", "rust", "media"):
        delta = make_delta(asset, kind)
        if delta:
            part["delta"] = delta
    return part



def local_release(version, destination):
    root = Path(__file__).resolve().parents[1]
    tools = root.parent / "tools"
    rust = Path.home() / ".rustup/toolchains/1.100.0-x86_64-pc-windows-gnu"
    mingw = tools / "w64devkit/w64devkit"
    ffmpeg = tools / "ffmpeg/ffmpeg-master-latest-win64-gpl-shared"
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
        print("Packaging the engine and user launcher", flush=True)
        subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()),
                        "--destination", destination, "--kit", kit, "--rust", rust,
                        "--mingw", mingw, "--ffmpeg", ffmpeg],
                       check=True, cwd=root)


def main():
    if "--local-version" in sys.argv:
        local = argparse.ArgumentParser(description=__doc__)
        local.add_argument("--local-version", required=True)
        local.add_argument("--destination", required=True, type=Path)
        args = local.parse_args()
        return local_release(args.local_version, args.destination)

    argparse_parser = argparse.ArgumentParser(description=__doc__)
    for name in ("destination", "kit", "rust", "mingw", "ffmpeg"):
        argparse_parser.add_argument("--" + name, required=True, type=Path)
    a = argparse_parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    release_root = (root / "Release").resolve(strict=True)
    destination = a.destination.resolve()
    if destination.parent != release_root or destination.suffix.lower() != ".exe" or destination.exists():
        raise ValueError("Choose a new .exe directly inside the local Release directory.")
    kit, rust, mingw, ffmpeg = (getattr(a, n).resolve(strict=True)
                                        for n in ("kit", "rust", "mingw", "ffmpeg"))
    for required in (kit / "compiler-kit.json", rust / "bin/rustc.exe", rust / "bin/cargo.exe",
                     rust / "lib/rustlib/x86_64-pc-windows-gnu/lib", mingw / "bin/gcc.exe",
                     mingw / "bin/dlltool.exe", mingw / "bin/as.exe",
                     rust / "lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained/x86_64-w64-mingw32-gcc.exe",
                     ffmpeg / "bin/ffmpeg.exe"):
        if not required.exists():
            raise ValueError(f"Missing prerequisite: {required}")
    v = json.loads((kit / "compiler-kit.json").read_text(encoding="utf-8-sig"))["product_version"]

    # Reuse checksums for the supported original. No game file is read into the archive.
    portable = root / "Portable"
    previous = json.loads((portable / "portable-package.json").read_text(encoding="utf-8-sig"))
    files = standalone_game_files(previous["files"])
    manifest = dict(schema_version=1, product_version=v, launcher_version=previous["launcher_version"],
                    graphics_api_version=3, source_sha256=previous["source_sha256"],
                    source_data_policy="base_stage_scripts_and_stage_select_packed",
                    runtime_sha256=None, recompile_only=True, opening_from_original=True,
                    diagnostics_privacy="game_only",
                    in_place_update=True,
                    initial_user_files=[], files=files)
    content = {
        "RBO-Rebuilt.exe": ((root / "RBO-Rebuilt.exe").read_bytes(), "launcher"),
        "scripts/rbo_launcher.ps1": (precompile_ui(portable_ui(root, include_tester_media=False)).encode("utf-8-sig"), "launcher_script"),
        "Runtime/portable-runtime.json": (
            json.dumps({"schema_version": 1, "source_sha256": manifest["source_sha256"]}).encode(),
            "runtime_metadata"),
        "Runtime/Defaults/SystemConfig.cnf": (
            struct.pack("<19I", 2, 0, 1, 0, 0, 16, 16, 16, 16, 16, 16, 2, 2, 1, 0, 60, 0, 0, 0),
            "default_configuration"),
        "Runtime/Defaults/TARanking.sav": (b"", "default_configuration"),
    }
    for script in ("tester_dialog.ps1", "tester_update.ps1", "github_testing.ps1",
                   "recompile_dialog.ps1", "portable_recompile.ps1", "build_cache.ps1", "session_process.ps1",
                   "public_update.ps1", "product_version_order.ps1"):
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
        generator, libs, direct = prepare_engine(root, rust, mingw)
        parts = []
        store = root / "out/release-components"
        store.mkdir(parents=True, exist_ok=True)
        internal = store / destination.name
        manifest["compiler_download"] = parts
        manifest["engine_externs"] = direct
        kit_path = temporary / "part.zip"
        with ComponentZip(kit_path, "w") as bundle:
            bundle.write(kit / "compiler-kit.json", "Compiler/compiler-kit.json")
            bundle.write(kit / "Cargo.lock", "Compiler/Cargo.lock")
            for crate in ("rbo-recomp", "rbo-runtime", "rbo-host-win32"):
                rel = f"crates/{crate}/Cargo.toml"
                bundle.write(kit / rel, "Compiler/" + rel)
        parts.append(component(kit_path, internal, "metadata"))
        with ComponentZip(kit_path, "w") as bundle:
            bundle.write(generator, "Compiler/generator.exe")
        parts.append(component(kit_path, internal, "generator"))
        for group in ("engine", "libraries"):
            with ComponentZip(kit_path, "w") as bundle:
                for name, path in sorted(libs.items()):
                    if name.startswith("librbo_") == (group == "engine"):
                        bundle.write(path, "Tools/Engine/" + name)
            parts.append(component(kit_path, internal, group))
        with ComponentZip(kit_path, "w") as bundle:
            add_tree(bundle, rust / "bin", "Tools/Rust/bin", lambda p: p.name == "rustc.exe" or p.suffix == ".dll")
            add_tree(bundle, rust / "lib", "Tools/Rust/lib", lambda p: p.suffix != ".pdb")
            for path in sorted(rust.glob("*")):
                if path.is_file() and path.name.startswith(("LICENSE", "COPYRIGHT")):
                    bundle.write(path, "Tools/Rust/" + path.name)
            for tool in ("dlltool.exe", "as.exe"):
                bundle.write(mingw / "bin" / tool, "Tools/Binutils/" + tool)
            for path in sorted(mingw.glob("COPYING*")):
                bundle.write(path, "Tools/Binutils/" + path.name)
        parts.append(component(kit_path, internal, "rust"))
        with ComponentZip(kit_path, "w") as bundle:
            for path in sorted((ffmpeg / "bin").iterdir()):
                if path.name == "ffmpeg.exe" or path.suffix.lower() == ".dll":
                    bundle.write(path, "Tools/" + path.name)
            bundle.write(ffmpeg / "LICENSE.txt", "Tools/FFmpeg-LICENSE.txt")
            names = bundle.namelist()
            if len(names) != len(set(names)) or any(n.startswith(("GameData/", "Media/", "Updater/"))
                                                    or n.endswith((".avi", ".mpg", ".sav")) and n != "Runtime/Defaults/TARanking.sav"
                                                    for n in names):
                raise ValueError("Unexpected asset or duplicate in installer payload.")
        parts.append(component(kit_path, internal, "media"))
        manifest["component_routes"] = 1
        manifest["component_channel"] = "kit-" + hashlib.sha256(b"routes1:" +
            json.dumps(parts, sort_keys=True).encode()).hexdigest()[:24]
        with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=3,
                             strict_timestamps=False) as bundle:
            for name, (data, _) in content.items():
                bundle.writestr(name, data)
            bundle.writestr("portable-package.json", json.dumps(manifest, indent=2))
        if stub_path.stat().st_size + zip_path.stat().st_size + 16 >= 100_000_000:
            raise ValueError("Launcher must be smaller than 100 MB (100,000,000 bytes).")
        staging = destination.with_suffix(".pending")
        with staging.open("xb") as output:
            for input_path in (stub_path, zip_path):
                with input_path.open("rb") as handle:
                    shutil.copyfileobj(handle, output, length=1024*1024)
            output.write(struct.pack("<Q8s", zip_path.stat().st_size, b"RBOSET01"))
        # Publish Dependencies reads out/release-components directly. Leave
        # the launcher's downloads untouched so a clean install tests GitHub.
        staging.rename(destination)
    print(destination)


if __name__ == "__main__":
    main()

