"""Generate the tester launcher for signed updates without assembling a Portable."""
import argparse
from pathlib import Path

from build_portable import portable_ui


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent.parent
    with args.destination.open("x", encoding="utf-8-sig") as output:
        output.write(portable_ui(root, include_tester_media=True))


if __name__ == "__main__":
    main()
