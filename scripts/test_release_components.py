"""Offline data-only tests. No compiler, game, or publication."""
import io
import struct
import zipfile
import json
from publish_release import validate_installer
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import hashlib
import publish_release as publisher

from build_standalone_installer import component, ComponentZip, engine_artifacts, native_imports


class Parts(unittest.TestCase):
    def test_share_and_resume(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            channel = "kit-" + "c"*24
            prior = "kit-" + "a"*24
            assets, kit = [], []
            for data in (b"shared", b"resumed", b"new"):
                sha = hashlib.sha256(data).hexdigest()
                path = root / f"component-{sha}.zip"
                path.write_bytes(data)
                kit.append((path, len(data)))
                assets.append(dict(name=sha+".part", size=len(data), state="uploaded", digest="sha256:"+sha))
            old = dict(tag_name=prior, prerelease=True, draft=False, assets=assets[:1])
            draft = dict(tag_name=channel, prerelease=True, draft=True, assets=assets[1:2], id=34)
            def request(token, method, url, expected, **kwargs):
                if method == "GET":
                    return [draft, old]
                if method == "POST":
                    self.assertIn("/34/assets?", url)
                    self.assertEqual(b"".join(kwargs["asset"]), b"new")
                    return assets[2]
                self.assertEqual(method, "PATCH")
                self.assertIn(assets[0]["name"][:-5]+" "+prior, kwargs["payload"]["body"])
                return dict(prerelease=True, draft=False)
            with patch.object(publisher, "github_request", side_effect=request) as api:
                progress = publisher.UploadStatus(root)
                publisher.publish_components("fake", channel, kit, shared=True, status=progress)
                self.assertEqual(api.call_count, 3)
                self.assertEqual(progress.sent, 3)
                self.assertEqual(progress.total, 3)
                self.assertIn("99|", (root/"upload.log").read_text())

    def test_stop_between_chunks(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            path = root/"sample"
            path.write_bytes(bytes(300000))
            progress = publisher.UploadStatus(root)
            progress.total = path.stat().st_size
            blocks = progress.chunks(path)
            self.assertEqual(len(next(blocks)), 131072)
            (root/"stop.request").touch()
            with self.assertRaises(InterruptedError):
                next(blocks)
            self.assertTrue((root/"cancelled").exists())

    def test_native_imports(self):
        with tempfile.TemporaryDirectory() as temp:
            paths = [Path(temp) / crate / "lib" for crate in
                     ("winapi-x86_64-pc-windows-gnu-0.4.0", "windows_x86_64_gnu-0.52.6")]
            for path in paths:
                path.mkdir(parents=True)
            (paths[0] / "libwinapi_unused.a").touch()
            (paths[1] / "libwindows.0.52.0.a").touch()
            lines = [json.dumps(dict(reason="build-script-executed",
                                     linked_paths=["native=" + str(path) for path in paths],
                                     linked_libs=["dylib=winapi_dxgi"]))]
            with self.assertRaisesRegex(ValueError, "libwinapi_dxgi"):
                native_imports(lines)
            (paths[0] / "libwinapi_dxgi.a").touch()
            self.assertEqual(set(native_imports(lines)), {"libwindows.0.52.0.a", "libwinapi_dxgi.a"})

    def test_engine_artifact_layouts(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder)
            for layout in ("deps", "build/{}/abcdef/out"):
                lines = []
                for name in ("rbo_runtime", "rbo_host_win32", "serde_json", "rbo_numeric_x87"):
                    path = target / "debug" / layout.format(name) / f"lib{name}-abcdef.rlib"
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.touch()
                    lines.append(json.dumps(dict(reason="compiler-artifact", target=dict(name=name),
                                                 filenames=[str(path)])))
                libs, direct = engine_artifacts(target, lines)
                self.assertEqual(len(libs), 4)
                self.assertEqual(len(direct), 3)
                with self.assertRaisesRegex(ValueError, "rbo_runtime"):
                    engine_artifacts(target, lines[1:])

    def test_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            name = root / "RBO-Rebuilt-v1.2.3.exe"
            parts = []
            for kind in ("metadata", "generator", "engine", "libraries", "rust", "media"):
                data = root / "data"
                data.write_bytes(kind.encode())
                parts.append(component(data, name, kind))
            stream = io.BytesIO()
            with zipfile.ZipFile(stream, "w") as archive:
                archive.writestr("portable-package.json", json.dumps(dict(
                    product_version="1.2.3", recompile_only=True, compiler_download=parts)))
            payload = stream.getvalue()
            fixture = io.BytesIO(b"MZ" + payload + struct.pack("<Q8s", len(payload), b"RBOSET01"))
            self.assertEqual(len(validate_installer(name, fixture)[3]), 6)
            (root / parts[-1]["name"]).write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                validate_installer(name, fixture)

    def test_delta_and_stable_names(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "stable"
            source.write_bytes(os.urandom(1100000))
            def sample(value):
                other = root / "other"
                other.write_bytes(value)
                archive = root / "input.zip"
                with ComponentZip(archive, "w") as bundle:
                    bundle.write(other, "Tools/other")
                    bundle.write(source, "Tools/stable")
                return component(archive, root / "destination", "engine")
            base = sample(b"old")
            os.utime(source, (1500000000, 1500000000))
            self.assertEqual(base, sample(b"old"))
            new = sample(b"new record length")
            self.assertLess(new["delta"]["size"], 4096)
            (root / "metadata.json").write_text(json.dumps(new))
            script = r"""
$ErrorActionPreference="Stop"
$src=Get-Content -LiteralPath scripts/portable_recompile.ps1 -Raw
$code=$src.Substring($src.IndexOf("function Sha256"),$src.IndexOf("function Get-PlainFolder")-$src.IndexOf("function Sha256"))
. ([scriptblock]::Create($code))
Set-Location -LiteralPath $env:RBO_PART_TEST
$kit=Get-Content metadata.json -Raw | ConvertFrom-Json
$base=Join-Path $pwd ("RBO-Rebuilt-engine-"+$kit.delta.base+".zip")
$patch=Join-Path $pwd $kit.delta.name
Merge-RboDelta $base $patch (Join-Path $pwd "new") $kit
$kit.sha256="bad"
try{Merge-RboDelta $base $patch (Join-Path $pwd "bad") $kit;throw "Accepted invalid hash"}
catch{if($_.Exception.Message -ne "Invalid reconstructed compiler component."){throw}}
exit 0
"""
            subprocess.run(["powershell.exe", "-NoProfile", "-Command", script],
                           cwd=Path(__file__).resolve().parents[1],
                           env=dict({k:v for k,v in os.environ.items() if k.upper() != "PSMODULEPATH"}, RBO_PART_TEST=folder), check=True)
            self.assertEqual((root / "new").read_bytes(), (root / new["name"]).read_bytes())


if __name__ == "__main__":
    unittest.main()
