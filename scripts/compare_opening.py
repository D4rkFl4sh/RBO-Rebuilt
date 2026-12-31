"""Read-only comparison of matched Vulkan S1A1 opening runs."""
import argparse
import math
from pathlib import Path
from statistics import median
from zipfile import ZipFile


def measure(lines):
    rows = {}
    costs = {}
    size = None
    for line in lines:
        if not line.startswith(("RBO_RENDER memory ", "RBO_ENTITY_FUNCTION ", "RBO_MAIN gameplay_area ",
                                "RBO_PRESENT gameplay_area ", "RBO_METRIC gameplay_area ")):
            continue
        kind = line.split()[0]
        data = dict(t.split("=", 1) for t in line.split() if "=" in t)
        if kind == "RBO_RENDER":
            size = data.get("render", size)
            continue
        if (data.get("stage"), data.get("area"), data.get("reason")) != ("1", "1", "opening_10s"):
            continue
        # Later 10-second windows also use opening_10s, including combat.
        if kind == "RBO_ENTITY_FUNCTION":
            if int(data["samples"]) >= 30:
                costs[data["target"]] = int(data["ns_per_dispatch"])
            continue
        if kind in rows:
            break
        rows[kind] = data
        if len(rows) == 3:
            break
    if not size or len(rows) != 3:
        raise ValueError("Missing opening diagnostics")
    main, present, metric = (rows[k] for k in ("RBO_MAIN", "RBO_PRESENT", "RBO_METRIC"))
    if len({r["frames"] for r in rows.values()} | {main["vulkan_frames"]}) != 1:
        raise ValueError("Inconsistent window or non-Vulkan run")
    values = tuple(map(float, (metric["mean_fps"], metric["low_1pct_avg_fps"],
                               present["non_replay_fps"], present["non_replay_low_1pct"],
                               metric["mean_aps"])))
    if not all(math.isfinite(v) and v > 0 for v in values) or abs(values[-1] - 120) > 0.5:
        raise ValueError("Invalid sample or APS outside measurement tolerance")
    return size, values, costs


def after_entry(lines):
    """Recompute the lowest ceil(1%) of interval rates after the first second."""
    metric = next((l for l in lines if l.startswith("RBO_METRIC gameplay_area stage=1 area=1 ")
                   and "reason=opening_10s" in l), None)
    if not metric:
        return None
    fields = dict(t.split("=", 1) for t in metric.split() if "=" in t)
    expected = int(fields["frames"])
    total = seen = 0
    tail = []
    for line in lines:
        if not line.startswith("RBO_FRAME stage=1 area=1 "):
            continue
        info = dict(t.split("=", 1) for t in line.split() if "=" in t)
        elapsed = int(info["interval_ns"])
        if total >= 1_000_000_000 and elapsed > 0:
            tail.append(1e9 / elapsed)
        total += elapsed
        seen += 1
        if seen == expected:
            break
    if not tail or seen != expected or abs(total / 1e6 - float(fields["measured_ms"])) > .01:
        return None
    n = math.ceil(len(tail) / 100)
    return sum(sorted(tail)[:n]) / n


def history(archive, size, trial):
    """Separate historical maxima. No synthetic composite run or rollback."""
    rows = []
    for name in archive.namelist():
        if not (name.split("/")[-2:-1] and name.split("/")[-2].startswith("menu-v0.2.987-")
                and name.endswith("/native-errors.log")):
            continue
        try:
            resolution, values, _ = measure(archive.read(name).decode(errors="replace").splitlines())
        except (ValueError, KeyError):
            continue
        if resolution == size:
            rows.append((name.split("/")[-2][-8:], values))
    print(f"Historial 0.2.987: {len(rows)} aperturas válidas Vulkan {size}")
    for key in ("0813ca37", "76161bde", "9c3012ee"):
        reference = next((row for ident, row in rows if ident == key), None)
        if reference:
            print(key, " | ".join(f"{label} {a:.3f} ({(b/a-1)*100:+.2f}%)"
                for label, a, b in zip(("FPS","1%","sin rep.","1% sin rep.","APS"),reference,trial)))
    for j, name in enumerate(("FPS","1%","sin rep.","1% sin rep.")):
        if rows:
            print(f"{name}: {sum(v[j] <= trial[j] for _,v in rows)}/{len(rows)} sesiones a ese valor o inferior")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, default=Path("out/manual-tests/logs.zip"))
    parser.add_argument("--base", nargs="+", default=["9c3012ee"])
    parser.add_argument("--trial", nargs="+", required=True)
    args = parser.parse_args()
    samples = {}
    tails = []
    with ZipFile(args.archive) as archive:
        for key in args.base + args.trial:
            matches = [n for n in archive.namelist() if key in n and n.endswith("/native-errors.log")]
            if len(matches) != 1 or matches[0] in samples:
                parser.error(f"Use a unique session identifier once per run: {key}")
            name = matches[0]
            lines = archive.read(name).decode(errors="replace").splitlines()
            samples[name] = measure(lines)
            tails.append(after_entry(lines))
    sizes = {size for size, _, _ in samples.values()}
    if len(sizes) != 1:
        parser.error("Resolution mismatch")
    values = [v for _, v, _ in samples.values()]
    n = len(args.base)
    base, trial = [tuple(map(median, zip(*group))) for group in (values[:n], values[n:])]
    for label, a, b in zip(("FPS", "1%", "FPS sin rep.", "1% sin rep.", "APS"), base, trial):
        print(f"{label:14} {a:8.3f} -> {b:8.3f}  {(b/a-1)*100:+6.2f}%")
    with ZipFile(args.archive) as archive:
        history(archive, next(iter(sizes)), trial)
    if all(x is not None for x in tails):
        print(f"1% sin primer segundo: {median(tails[:n]):.3f} -> {median(tails[n:]):.3f}")
    costs = [c for _, _, c in samples.values()]
    for target in sorted(set.intersection(*(set(c) for c in costs))):
        a, b = (median(c[target] for c in group) for group in (costs[:n], costs[n:]))
        if a:
            flag = "  Revisar" if b > a * 1.10 else ""
            print(f"{target} {a:g} -> {b:g} ns/dispatch {(b/a-1)*100:+.2f}%{flag}")
    if min(n, len(args.trial)) < 3:
        print("Provisional. Repetir al menos tres veces por variante.")


if __name__ == "__main__":
    main()
