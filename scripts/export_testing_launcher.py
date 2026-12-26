"""Generate the tester launcher for signed updates without assembling a Portable."""
import argparse
from pathlib import Path

from build_portable import portable_ui


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--public-migration", action="store_true")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    ui = portable_ui(root, include_tester_media=not args.public_migration)
    if args.public_migration:
        # The private updater installs only rbo_launcher.ps1.
        downloader = (root / "scripts/public_update.ps1").read_text(encoding="utf-8-sig").rstrip()
        hook = "AddCommand((Join-Path $PSScriptRoot 'public_update.ps1'))"
        state = "$publicDownload=@{"
        if ui.count(hook) != 1 or ui.count(state) != 1:
            raise ValueError("The portable launcher download hook changed.")
        ui = ui.replace(hook, "AddScript($migrationDownloader)", 1)
        ui = ui.replace(state, "$migrationDownloader=@'\n" + downloader + "\n'@\n" + state, 1)
    with args.destination.open("x", encoding="utf-8-sig") as output:
        output.write(ui)


if __name__ == "__main__":
    main()
