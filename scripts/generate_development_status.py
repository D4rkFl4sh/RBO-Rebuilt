"""Generate the README Status section, report and twenty SVGs from reviewed evidence."""
import argparse
from decimal import Decimal, ROUND_HALF_UP
from fractions import Fraction
from html import escape
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "docs/development/PROJECT_PROGRESS.json"
MEDIA = ROOT / "docs/media/progress"
README = ROOT / "README.md"
STATUS = ROOT / "docs/development/STATUS.md"


def percentage(value):
    precise = Decimal(value.numerator) / Decimal(value.denominator)
    return f"{precise.quantize(Decimal('0.1'), rounding=ROUND_HALF_UP):.1f}%"


def calculate(data):
    checkpoints = data["checkpoints"]
    categories = data["categories"]
    scores = data["state_scores"]
    by_id = {item["id"]: item for item in checkpoints}
    if len(checkpoints) != 14 or set(by_id) != {f"C{i:02}" for i in range(1, 15)}:
        raise ValueError("Expected fourteen unique checkpoints")
    if len(categories) != 5 or len({item["id"] for item in categories}) != 5:
        raise ValueError("Expected five unique categories")
    if any(type(v) is not int or not 0 <= v <= 100 for v in scores.values()):
        raise ValueError("Invalid state score")

    def check_weights(items):
        if any(type(item["weight"]) is not int or item["weight"] <= 0 for item in items):
            raise ValueError("Weights must be positive integers")
        if sum(item["weight"] for item in items) != 100:
            raise ValueError("Weights must total 100")

    check_weights(checkpoints)
    check_weights(categories)
    if sorted(key for item in categories for key in item["checkpoints"]) != sorted(by_id):
        raise ValueError("Every checkpoint must belong to one category")
    results = {}
    for item in checkpoints:
        check_weights(item["subgoals"])
        results[item["id"]] = Fraction(sum(g["weight"] * scores[g["state"]]
                                            for g in item["subgoals"]), 100)
    for item in categories:
        if sum(by_id[key]["weight"] for key in item["checkpoints"]) != item["weight"]:
            raise ValueError(f"Category share mismatch for {item['id']}")
        results[item["id"]] = sum(by_id[key]["weight"] * results[key]
                                   for key in item["checkpoints"]) / item["weight"]
    results["overall"] = sum(item["weight"] * results[item["id"]]
                             for item in checkpoints) / 100
    return results


def svg(label, percent, width=240):
    title = escape(f"{label} · {percentage(percent)}")
    fill = f"{float(width * percent / 100):.4f}"
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="26" viewBox="0 0 {width} 26" role="img" aria-labelledby="title">
  <title id="title">{title}</title>
  <defs><clipPath id="track"><rect width="{width}" height="26" rx="5"/></clipPath></defs>
  <g clip-path="url(#track)">
    <rect width="{width}" height="26" fill="#4b5563"/>
    <rect width="{fill}" height="26" fill="#238636"/>
  </g>
  <text x="{width / 2:g}" y="18" text-anchor="middle" font-family="Verdana, sans-serif" font-size="13" font-weight="bold" fill="#fff">{percentage(percent)}</text>
</svg>
"""


def render(data, readme):
    results = calculate(data)
    categories = data["categories"]
    checkpoints = data["checkpoints"]
    artifacts = {MEDIA / "overall.svg": svg("Overall progress", results["overall"], 420)}

    def image(key):
        return f'<img src="docs/media/progress/{key}.svg" alt="{percentage(results[key])}">'

    section = [
        "## Status", "", f"**Overall progress · {percentage(results['overall'])}**", "",
        image("overall"), "", f"Last evaluated on {data['updated_on']}.", "",
        "| Area | Share | Progress |", "| --- | ---: | --- |",
    ]
    for item in categories:
        key = item["id"]
        artifacts[MEDIA / f"{key}.svg"] = svg(item["name"], results[key])
        section.append(f"| {item['name']} | {item['weight']}% | {image(key)} |")
    section.extend(["", "See [Development Status](docs/development/STATUS.md) for the criteria, evidence and scoring method.",
                    "", "<details>", "<summary>Detailed checkpoints</summary>", "",
                    "| Checkpoint | Share | Progress |", "| --- | ---: | --- |"])
    for item in checkpoints:
        key = item["id"]
        artifacts[MEDIA / f"{key}.svg"] = svg(item["name"], results[key])
        section.append(f"| {key} · {item['name']} | {item['weight']}% | {image(key)} |")
    section.extend(["", "</details>", "", ""])
    start = readme.index("## Status\n")
    end = readme.index("\n## ", start + len("## Status\n"))
    artifacts[README] = readme[:start] + "\n".join(section) + readme[end+1:]

    report = [
        "# Development Status", "", f"Evaluated on {data['updated_on']} for {data['scope']}.", "",
        f"**Overall progress is {percentage(results['overall'])}.**",
        "This measures weighted deliverables and their evidence. It does not estimate remaining time, code coverage or playability on every PC.",
        "", "## Scoring", "",
        "Each checkpoint totals 100% in internal weights. A subgoal earns its weight multiplied by its current state score.",
        "Checkpoint progress is that sum divided by 100. The overall score is the sum of global weight times checkpoint progress divided by 100.",
        "Category progress is the weighted sum of its checkpoints divided by the category share. The generator rounds only displayed values.", "",
        "| State | Score | Meaning |", "| --- | ---: | --- |",
    ]
    meanings = [
        "No implementation or accepted execution evidence.",
        "An implementation is incomplete or the workflow still has blocking gaps.",
        "The path exists and can be reviewed or checked in isolation.",
        "There is execution evidence, with acceptance gaps stated below.",
        "The stated subgoal has met its scoped acceptance criteria.",
    ]
    for (state, score), meaning in zip(data["state_scores"].items(), meanings, strict=True):
        report.append(f"| {state} | {score}% | {meaning} |")
    report.extend(["", "## Categories", "", "| Area | Share | Milestones | Progress |", "| --- | ---: | --- | ---: |"])
    for item in categories:
        report.append(f"| {item['name']} | {item['weight']}% | {', '.join(item['checkpoints'])} | {percentage(results[item['id']])} |")
    for item in checkpoints:
        key = item["id"]
        report.extend(["", f"## {key} — {item['name']}", "",
                       f"Global share {item['weight']}%. Current progress {percentage(results[key])}.", "",
                       "| Acceptance criterion | Internal weight | State | Evidence and remaining gaps |",
                       "| --- | ---: | --- | --- |"])
        for g in item["subgoals"]:
            report.append(f"| {g['acceptance']} | {g['weight']}% | {g['state']} | {g['evidence']} |")
    report.extend(["", "## Scope and evidence", "",
                   "- Local architecture and source policy are recorded in the [specification](../PROJECT_SPECIFICATION.md).",
                   "- Manual and automated findings are recorded in the [development changelog](CHANGELOG.md) and the [compatibility matrix](../compatibility/COMPATIBILITY_MATRIX.md). Raw tester logs remain private.",
                   "- Linux, ARM64, localization tools, cosmetic modding, online multiplayer, P2P, rollback netcode and online lobbies are outside this score.",
                   "- The 40% F0–F8 result is preserved in the [historical phases](PROJECT_PHASES.md). Its scope and scoring differ from the current model.",
                   "- [PROJECT_PROGRESS.json](PROJECT_PROGRESS.json) contains the assessment. Run `python scripts/generate_development_status.py --check` to confirm derived files match.", ""])
    artifacts[STATUS] = "\n".join(report)
    return artifacts


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = json.loads(DATA.read_text(encoding="utf-8"))
    artifacts = render(data, README.read_text(encoding="utf-8"))
    for path, content in artifacts.items():
        if args.check:
            if not path.is_file() or path.read_text(encoding="utf-8") != content:
                parser.error(f"Stale generated status file: {path.relative_to(ROOT)}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
