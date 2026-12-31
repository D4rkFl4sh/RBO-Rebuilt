"""Compare two native-errors.log files from the same replay, in gameplay order."""
import argparse
from itertools import zip_longest
from pathlib import Path


def samples(path):
    with path.open(encoding="utf-8-sig", errors="replace") as log:
        for line in log:
            if line.startswith("RBO_HYBRID_REPLAY "):
                yield dict(field.split("=", 1) for field in line.split()[1:])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("hybrid", type=Path)
    args = parser.parse_args()
    populated = 0
    for step, (a, b) in enumerate(zip_longest(samples(args.baseline), samples(args.hybrid)), 1):
        if not a or not b or a["errors"] != "0" or b["errors"] != "0":
            raise SystemExit(f"Incomplete trace at gameplay step {step}")
        if (a["active"], a["digest"]) != (b["active"], b["digest"]):
            raise SystemExit(f"First difference at gameplay step {step}: {a} vs {b}")
        populated += int(a["active"] != "0")
    if not populated:
        raise SystemExit("No populated enemy samples")
    print(f"Matched {step} samples, {populated} with active enemies")


if __name__ == "__main__":
    main()
