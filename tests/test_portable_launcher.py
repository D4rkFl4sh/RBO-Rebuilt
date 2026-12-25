"""Exercise the actual packaging path with synthetic placeholders and no game."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import struct
import sys
import tempfile

repo = Path(__file__).resolve().parents[1]


def verify(export_characters):
    with tempfile.TemporaryDirectory(prefix="rbo packaging ") as tmp:
        root = Path(tmp)

        def put(name, content=b"fixture"):
            path = root / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(content if isinstance(content, bytes) else json.dumps(content).encode())
            return path

        put("Cargo.toml", (repo / "Cargo.toml").read_bytes())
        notes = b"## v1.2.4\n\n- Test release note.\n"
        put("docs/development/CHANGELOG.md", notes)
        sha = hashlib.sha256(b"fixture").hexdigest()
        for name in ("build_portable.py", "character_profile.py", "replay_profile.py",
                     "rbo_launcher.ps1", "portable_runner.ps1", "session_process.ps1", "default_player1_controls.json",
                     "tester_dialog.ps1", "tester_update.ps1", "github_testing.ps1",
                     "recompile_dialog.ps1", "portable_recompile.ps1"):
            put("scripts/" + name, (repo / "scripts" / name).read_bytes())
        for name in ("RBO-Native.exe", "game/rbo.exe", "game/DATA/Movie/opening.mpg",
                     "out/build/target/debug/rbo-bounded-init.exe", "out/build/image/example.bin",
                     "out/build/local-config/SystemConfig.cnf", "out/build/local-config/TARanking.sav",
                     "out/update-tools/release/rbo-update.exe"):
            put(name)
        put("out/build/build-manifest.json", dict(source_sha256=sha, portable_artifact_version=1, product_version="1.2.3",
            profile="title-frame", source_data_policy="base_stage_scripts_and_stage_select_packed",
            compilation_storage={"executable_sha256": sha}))
        put("out/launcher/current-build.json", {"build": "out/build"})
        put("out/launcher/characters/chr_data01.sav")
        put("out/launcher/settings.json", dict(resolution="640x480", enable_logs=False,
            controls={k: {"scan": 5} for k in "up down left right weak strong guard special".split()}))
        put("out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json",
            dict(source_sha256=sha, asset_sha256=sha, asset=str(put("fixture.avi")), asset_bytes=7))
        dest = root / "Portable"
        args = [sys.executable, "-B", str(root / "scripts/build_portable.py"), "--build",
                str(root / "out/build"), "--destination", str(dest), "--game-root", str(root / "game")]
        subprocess.run(args + ([] if export_characters else ["--skip-character-export"]), check=True)
        prefs_file = dest / "UserData/settings.json"
        prefs = json.loads(prefs_file.read_text())
        bindings = [prefs["controls"][name] for name in ("up","down","left","right","weak","strong","guard","special")]
        assert [v["key"] for v in bindings] == ["Up","Down","Left","Right","Z","X","C","V"]
        assert [v["scan"] for v in bindings] == [200,208,203,205,44,45,46,47]
        prefs["controls"]["weak"] = {"key":"A","scan":30}
        prefs["volume_percent"], prefs["sfx_volume"], prefs["music_volume"] = 75, 90, 55
        prefs["controls_p2"] = {"up": {"key": "W", "scan": 17}}
        prefs["controls_p3"] = {"weak": {"key": "J", "scan": 36}}
        prefs_file.write_text(json.dumps(prefs))
        customized = prefs_file.read_bytes()
        exported = dest / "UserData/Configuration/chr_data01.sav"
        assert exported.is_file() == export_characters
        manifest_path = dest / "portable-package.json"
        assert json.loads(manifest_path.read_text())["product_version"] == "1.2.3"
        put("Portable/UserData/Configuration/local.sav")
        cover_bytes = (struct.pack("<2sIHHI", b"BM", 58, 0, 0, 54)
                       + struct.pack("<IiiHHIIIIII", 40, 1, 1, 1, 24, 0, 4, 0, 0, 0, 0)
                       + b"\x00\x40\x80\x00")
        cover_file = put("Portable/UserData/launcher-cover.jpg", cover_bytes)
        put(".updates/testing/update-policy.json", {"endpoint": "https://testing.invalid"})
        put(".updates/testing/update-public.blob", b"ECS1 " + bytes(67))
        put(".updates/testing/never-copy.key")
        subprocess.run(args + ["--update", "--product-version", "1.2.4"], check=True)
        package = json.loads(manifest_path.read_text())
        assert prefs_file.read_bytes() == customized
        assert cover_file.read_bytes() == cover_bytes
        assert (dest / "CHANGELOG.md").read_bytes() == notes
        assert package["export_development_characters"] == export_characters
        assert exported.is_file() == export_characters
        assert package["product_version"] == "1.2.4"
        assert package["launcher_version"] != package["product_version"]
        invalid = subprocess.run(args + ["--update", "--product-version", "01.2.4"],
                                 capture_output=True, text=True)
        assert invalid.returncode and "Invalid product version" in invalid.stderr
        assert json.loads(manifest_path.read_text()) == package
        assert (dest / "UserData/Configuration/local.sav").read_bytes() == b"fixture"
        assert {p.name for p in (dest / "Updater").iterdir()} == {
            "update-public.blob", "update-policy.json", "rbo-update.exe"}
        assert not list(dest.rglob("*builder*"))
        launcher = dest / "scripts/rbo_launcher.ps1"
        ui = launcher.read_text(encoding="utf-8-sig")
        assert "tester_dialog.ps1" in ui and "project_version.ps1" not in ui
        assert "(Get-RboActiveCore $root $package).version" in ui
        for script, options in [(launcher, ["-ValidateOnly"]), (launcher, ["-ValidateLayout"]),
                                (dest / "Verify-Portable.ps1", ["-Full"]),
                                (dest / "scripts/run_current_test.ps1",
                                 ["-PrepareOnly", "-SettingsFile", str(dest / "UserData/settings.json")])]:
            subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                            str(script), *options], check=True, env={k:v for k,v in os.environ.items()
                                                                   if k.upper() != "PSMODULEPATH"})
        primary = dest / "UserData/Configuration"
        before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in primary.iterdir() if p.is_file()}
        secondary = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                                    str(dest / "scripts/run_current_test.ps1"), "-PrepareOnly", "-SecondarySession",
                                    "-SettingsFile", str(dest / "UserData/settings.json")],
                                   capture_output=True, text=True, check=True,
                                   env={k:v for k,v in os.environ.items() if k.upper() != "PSMODULEPATH"})
        isolated = Path(json.loads(secondary.stdout)["config_root"])
        assert isolated.is_relative_to(dest / "UserData/LocalTests") and isolated != primary
        assert (isolated / "local.sav").read_bytes() == b"fixture"
        # An additional instance is a persistent, independent local player.
        (isolated / "chr_data15.sav").write_bytes(b"player-two-confirmed-progress")
        reopened = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                                   str(dest / "scripts/run_current_test.ps1"), "-PrepareOnly", "-SecondarySession",
                                   "-SettingsFile", str(dest / "UserData/settings.json")],
                                  capture_output=True, text=True, check=True,
                                  env={k:v for k,v in os.environ.items() if k.upper() != "PSMODULEPATH"})
        assert Path(json.loads(reopened.stdout)["config_root"]) == isolated
        assert (isolated / "chr_data15.sav").read_bytes() == b"player-two-confirmed-progress"
        assert not (primary / "chr_data15.sav").exists()
        assert {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in primary.iterdir() if p.is_file()} == before
        kit = root / "compiler kit"
        put("compiler kit/compiler-kit.json", {"schema_version": 1, "product_version": "1.2.4"})
        put("compiler kit/Cargo.lock")
        put("compiler kit/crates/rbo-recomp/Cargo.toml")
        external = root / "external destination"
        external.mkdir()
        preflight = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                     str(dest / "scripts/portable_recompile.ps1"), "-PrepareOnly",
                     "-CompilerSource", str(kit), "-GameExecutable", str(root / "game/rbo.exe"),
                     "-JobDirectory", str(root), "-BuildParent"]
        windows_environment = {key: value for key, value in os.environ.items() if key.upper() != "PSMODULEPATH"}
        checked = subprocess.run(preflight + [str(external)], capture_output=True, text=True,
                                 env=windows_environment)
        assert checked.returncode == 0, checked.stderr
        plan = json.loads(checked.stdout)
        assert Path(plan["output"]).parent == external and not plan["compiled"]
        assert not list(external.iterdir())
        refused = subprocess.run(preflight + [str(root / "game")], capture_output=True, text=True,
                                 env=windows_environment)
        assert refused.returncode and "fuera del juego original" in refused.stderr
        assert not (dest / "Compiler").exists()
        movie = put("game/DATA/Movie/opening.mpg", b"local source movie")
        assetless = dict(package, opening_from_original=True)
        assetless["files"] = [entry for entry in package["files"]
                              if entry["path"].lower() != "gamedata/data/movie/opening.mpg"] + [{
            "path": "GameData/DATA/Movie/opening.mpg",
            "sha256": hashlib.sha256(movie.read_bytes()).hexdigest(),
        }]
        manifest_path.write_text(json.dumps(assetless))
        (dest / "Media/opening.avi").unlink()
        checked = subprocess.run(preflight + [str(external)], capture_output=True, text=True,
                                 env=windows_environment)
        assert checked.returncode == 0, checked.stderr
        assert not json.loads(checked.stdout)["compiled"]
        assert not list(external.iterdir())
        config = dest / "UserData/Configuration"
        for name, expected in {"audio-volume-percent.txt": "75", "audio-sfx-percent.txt": "90",
                               "audio-music-percent.txt": "55"}.items():
            assert (config / name).read_text() == expected
        saved_scans = struct.unpack("<82I", (dest / "UserData/Configuration/KeyConfig.cdt").read_bytes())
        assert saved_scans[19:28] == (200,208,203,205,30,45,46,47,16)
        assert saved_scans[28:37] == (1,0,0,0,0,0,0,0,0)
        assert saved_scans[46:55] == (17,0,0,0,0,0,0,0,0)
        assert saved_scans[55:64] == (0,0,0,0,1,0,0,0,0)
        assert saved_scans[73:82] == (0,0,0,0,36,0,0,0,0)


if __name__ == "__main__":
    verify(True)
    verify(False)
