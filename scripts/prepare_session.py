"""Prepare independent development session files once, under the launcher's lock."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys
import traceback

import character_profile
from gallery_profile import GALLERY
import prepare_manual_controls
import replay_profile


def prepare(run, profiles, history):
    config = run / "configuration"
    root = (Path(__file__).resolve().parents[1] / "out").resolve()
    jobs = (
        ("character", "characters", character_profile.prepare, ()),
        ("gallery", "gallery", character_profile.prepare, (GALLERY,)),
        ("replay", "replays", replay_profile.prepare, ()),
    )
    for path in (run, config, profiles, history, *(profiles / j[1] for j in jobs)):
        if not path.resolve().is_relative_to(root):
            raise ValueError("Session storage must remain inside project out")
    prepare_manual_controls.main([
        "--config-root", str(config), "--bindings", str(config / "launcher-settings.json")
    ])
    def restore_group(job):
        name, folder, restore, args = job
        profile = profiles / folder
        profile.mkdir(exist_ok=True)
        options = {"copy_pool": copies} if name == "gallery" else {}
        result = restore(config, profile, history, *args, **options)
        (run / f"{name}-import.json").write_text(
            json.dumps(result, indent=2) + "\n", encoding="utf-8"
        )

    # Profiles own disjoint paths. Gallery copies need a separate queue so
    # their parent job can wait without starving the executor.
    with ThreadPoolExecutor(max_workers=4) as copies, ThreadPoolExecutor(max_workers=3) as groups:
        list(groups.map(restore_group, jobs))


if __name__ == "__main__":
    session = Path(sys.argv[1]).resolve(strict=True)
    out = Path(__file__).resolve().parents[1] / "out"
    if session.parent != (out / "manual-tests").resolve() or not session.is_relative_to(out.resolve()):
        raise ValueError("Invalid session directory")
    try:
        prepare(session, out / "launcher", session.parent)
    except Exception:
        with (session / "prepare-error.log").open("x", encoding="utf-8") as error:
            traceback.print_exc(file=error)
        raise
