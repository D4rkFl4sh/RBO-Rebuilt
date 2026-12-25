"""Summarize bounded native measurements; no gameplay inference or log mutation."""
from __future__ import annotations
import argparse
import io
import json
import math
from collections import defaultdict
from pathlib import Path
from zipfile import ZipFile



def online_fields(tokens):
    """Parse scalar diagnostic fields without treating absent metrics as zero."""
    fields = {}
    for token in tokens:
        key, value = token.split("=", 1)
        if not value:
            raise ValueError("Empty online measurement")
        if key.endswith("_hash"):
            fields[key] = value
            continue
        if value in ("na", "None"):
            fields[key] = None
            continue
        if value in ("true", "false"):
            fields[key] = value == "true"
            continue
        try:
            fields[key] = int(value)
        except ValueError:
            try:
                number = float(value)
                if not math.isfinite(number):
                    raise ValueError("Invalid online measurement")
                fields[key] = number
            except ValueError:
                fields[key] = value
    return fields


def summarize_online(records):
    if not records:
        return None
    peers = defaultdict(list)
    for row in records.get("network", []):
        if isinstance(row.get("ping_ms"), (int, float)) and "peer_slot" in row:
            peers[row["peer_slot"]].append(row)
    peer_summary = []
    for slot, samples in sorted(peers.items()):
        ping = [row["ping_ms"] for row in samples]
        peer_summary.append(dict(
            peer_slot=slot, samples=len(ping), ping_min_ms=min(ping),
            ping_mean_ms=sum(ping)/len(ping), ping_max_ms=max(ping),
            rtt_jitter_last_ms=samples[-1].get("rtt_jitter_ms"),
            max_send_queue=max(row.get("send_queue", 0) for row in samples),
        ))
    pacing = records.get("pacing", [])
    return dict(
        started=records.get("started", [None])[-1],
        summary=records.get("summary", [None])[-1],
        last_pacing=pacing[-1] if pacing else None,
        pacing=pacing, rollback=records.get("rollback", []),
        presentation=records.get("presentation", []), clock=records.get("clock", []),
        network=records.get("network", []), peer_summary=peer_summary,
        batches=records.get("batch", []), network_events=records.get("network_event", []),
        checkpoint_agreement=records.get("checkpoint_agreement", []),
        checkpoint_components=records.get("checkpoint_component", []),
        checkpoint_regions=records.get("checkpoint_region", []),
        checkpoint_region_counts=records.get("checkpoint_regions", []),
        errors=records.get("error", []),
    )


def summarize(lines):
    windows = defaultdict(lambda: [0, 0.0])
    final_rates = {}
    loads = {}
    init_samples = []
    texture_samples = []
    slow_windows = {}
    incomplete = excluded = invalid = 0
    logic_intervals=0
    logic_seconds=0.0
    final_logic=None
    logic_windows=defaultdict(lambda:[0,0.0])
    logic_finals={}
    stutters={}
    final_stutters={}
    seen = 0
    area_windows = {}
    area_finals = {}
    low_fps, low_aps, area_lows = {}, {}, {}
    online = defaultdict(list)
    for line in lines:
        if line.startswith("RBO_ONLINE "):
            parts = line.split()
            if len(parts) < 2:
                invalid += 1
                continue
            _, kind, *tokens = parts
            if kind.startswith("error="):
                online["error"].append(line.strip().split("error=", 1)[1])
                continue
            if kind.startswith("ticks="):
                tokens.insert(0, kind)
                kind = "pacing"
            elif kind.startswith("network_event="):
                tokens.insert(0, kind)
                kind = "network_event"
            if kind in {"started", "pacing", "rollback", "presentation", "clock", "network", "batch", "network_event", "checkpoint_agreement", "checkpoint_component", "checkpoint_region", "checkpoint_regions", "summary"}:
                try:
                    online[kind].append(online_fields(tokens))
                except ValueError:
                    invalid += 1
            continue
        if not line.startswith("RBO_METRIC "):
            continue
        try:
            _, kind, *tokens = line.split()
            fields = dict(token.split("=", 1) for token in tokens)
            def number(key):
                value = float(fields[key])
                if not math.isfinite(value) or value < 0:
                    raise ValueError("Invalid measurement")
                return value
            def count(key):
                value = int(fields[key])
                if value < 1:
                    raise ValueError("Invalid count")
                return value
            if kind in {'gameplay_area','gameplay_area_summary'}:
                stage, area = int(fields['stage']), int(fields['area'])
                frames, updates, seconds = count('frames'), int(fields['updates']), number('measured_ms')/1000.0
                gap = number('max_present_gap_ms')
                if not (1 <= stage <= 9 and 1 <= area <= 64) or updates < 0 or seconds <= 0:
                    raise ValueError('Invalid gameplay area interval')
                key = (stage, area)
                if kind == 'gameplay_area_summary':
                    area_finals[key] = (frames, updates, seconds, gap)
                    area_lows[key] = {k:number(k) for k in ('low_1pct_avg_fps','low_1pct_avg_aps') if k in fields}
                else:
                    if fields.get('reason') == 'interval' and 'low_1pct_avg_aps' in fields:
                        low = number('low_1pct_avg_aps')
                        if key not in slow_windows or low < slow_windows[key]['low_1pct_avg_aps']:
                            slow_windows[key] = dict(stage=stage, area=area, measured_seconds=seconds,
                                average_fps=frames/seconds, average_aps=updates/seconds,
                                low_1pct_avg_aps=low, low_1pct_avg_fps=number('low_1pct_avg_fps'))
                    row = area_windows.setdefault(key, [0, 0, 0.0, 0.0])
                    row[0] += frames; row[1] += updates; row[2] += seconds; row[3] = max(row[3], gap)
            elif kind in {"fps", "fps_summary"}:
                scene = fields["scene"]
                intervals, elapsed = count("intervals"), number("measured_ms") / 1000.0
                if elapsed == 0:
                    raise ValueError("Zero elapsed time")
                if kind == "fps":
                    row = windows[scene]
                    row[0] += intervals
                    row[1] += elapsed
                else:
                    final_rates[scene] = (intervals, elapsed)
                    if "low_1pct_avg_fps" in fields: low_fps[scene]=number("low_1pct_avg_fps")
            elif kind in {"logic","logic_summary"}:
                updates=int(fields['updates']);seconds=number('measured_ms')/1000.0
                if updates<0 or seconds<=0:raise ValueError('Invalid logic interval')
                scene=fields.get('scene','gameplay_or_demonstration')
                if kind=='logic_summary':
                    logic_finals[scene]=(updates,seconds)
                    if 'low_1pct_avg_aps' in fields:low_aps[scene]=number('low_1pct_avg_aps')
                else:
                    logic_windows[scene][0]+=updates;logic_windows[scene][1]+=seconds
            elif kind in {'stutter','stutter_summary'}:
                scene=fields['scene'];threshold=number('threshold_ms')
                if threshold!=100:raise ValueError('Unknown stutter threshold')
                if kind=='stutter':
                    gap=number('gap_ms');row=stutters.setdefault(scene,dict(count=0,total_gap_ms=0.0,max_gap_ms=0.0))
                    if gap<threshold:raise ValueError('Gap below threshold')
                    row['count']+=1;row['total_gap_ms']+=gap;row['max_gap_ms']=max(row['max_gap_ms'],gap)
                else:final_stutters[scene]=dict(count=count('count'),total_gap_ms=number('total_gap_ms'),max_gap_ms=number('max_gap_ms'))
            elif kind == "texture_services":
                costs = {k: number(k) for k in ('create_ms', 'lock_ms', 'unlock_ms')}
                counts = {k: int(fields[k]) for k in ('creates', 'locks', 'unlocks')}
                if min(counts.values()) < 0:
                    raise ValueError('Invalid texture count')
                texture_samples.append(dict(scene=fields['scene'], phase=fields['phase'], **costs, **counts))
            elif kind == "init_breakdown":
                if fields['interrupted'] == 'false':
                    timing = {name: number(name) for name in (
                        'total_ms', 'file_services_ms', 'graphics_services_ms',
                        'audio_services_ms', 'other_services_ms', 'outside_services_ms')}
                    init_samples.append(dict(from_scene=fields['from'], to_scene=fields['to'], **timing))
            elif kind == "load":
                key = (fields["from"], fields["to"])
                total, init = number("elapsed_ms") / 1000.0, number("initialization_ms") / 1000.0
                row = loads.setdefault(key, dict(samples=0, total=0.0, init=0.0, minimum=total, maximum=total))
                row["samples"] += 1
                row["total"] += total
                row["init"] += init
                row["minimum"] = min(row["minimum"], total)
                row["maximum"] = max(row["maximum"], total)
            elif kind == "load_incomplete":
                incomplete += 1
            elif kind == "load_excluded":
                excluded += 1
            elif kind not in {"load_initialized", "load_summary"}:
                continue
            seen += 1
        except (ValueError, KeyError):
            # Truncated last records after a crash are not valid samples.
            invalid += 1
    rates = dict(windows)
    rates.update(final_rates)
    scenes = {scene: dict(average_fps=n / elapsed, presentation_intervals=n, measured_seconds=elapsed)
              for scene, (n, elapsed) in sorted(rates.items()) if scene != "all"}
    total = rates.get("all")
    if total is None and scenes:
        total = (sum(v["presentation_intervals"] for v in scenes.values()),
                 sum(v["measured_seconds"] for v in scenes.values()))
    overall = None if total is None else dict(average_fps=total[0] / total[1], presentation_intervals=total[0], measured_seconds=total[1])
    transitions = [dict(from_scene=key[0], to_scene=key[1], samples=row["samples"],
                        average_seconds=row["total"] / row["samples"],
                        average_initialization_seconds=row["init"] / row["samples"],
                        minimum_seconds=row["minimum"], maximum_seconds=row["maximum"])
                   for key, row in sorted(loads.items())]
    samples = sum(row["samples"] for row in loads.values())
    logic_rates=dict(logic_windows);logic_rates.update(logic_finals)
    logic_scenes={scene:dict(average_updates_per_second=n/seconds,updates=n,measured_seconds=seconds)for scene,(n,seconds)in sorted(logic_rates.items())if scene!='all' and seconds>0}
    logic=logic_rates.get('all')
    if logic is None and logic_scenes:logic=(sum(v['updates']for v in logic_scenes.values()),sum(v['measured_seconds']for v in logic_scenes.values()))
    stutters.update(final_stutters)
    areas = dict(area_windows); areas.update(area_finals)
    gameplay_areas = [dict(stage=s, area=a, frames=n, updates=u, measured_seconds=seconds,
                           average_fps=n/seconds, average_updates_per_second=u/seconds,
                           max_present_gap_ms=gap)
                      for (s,a),(n,u,seconds,gap) in sorted(areas.items())]
    for row in gameplay_areas:row.update(area_lows.get((row['stage'],row['area']),{}))
    for scene,row in scenes.items():
        if scene in low_fps:row['low_1pct_avg_fps']=low_fps[scene]
    for scene,row in logic_scenes.items():
        if scene in low_aps:row['low_1pct_avg_aps']=low_aps[scene]
    if overall is not None and 'all' in low_fps:overall['low_1pct_avg_fps']=low_fps['all']
    return dict(online=summarize_online(online),low_1pct_avg=dict(fps=low_fps,aps=low_aps),gameplay_by_stage_area=gameplay_areas,stutters_by_scene=stutters,logic_updates_by_scene=logic_scenes,logic_updates=None if logic is None else dict(average_updates_per_second=logic[0]/logic[1],updates=logic[0],measured_seconds=logic[1]),schema=1, measurements_available=bool(seen or online.get("pacing") or online.get("summary")), fps_overall=overall, fps_by_scene=scenes,
                loads=transitions, completed_loads=samples,
                initialization_samples=init_samples, texture_services=texture_samples,
                worst_full_windows_by_area=sorted(slow_windows.values(), key=lambda row: row['low_1pct_avg_aps']),
                average_load_seconds=None if not samples else sum(row["total"] for row in loads.values()) / samples,
                incomplete_loads=incomplete, excluded_loads=excluded, invalid_records=invalid,
                session_summary_present="all" in final_rates,
                definitions=dict(low_1pct_avg="Arithmetic mean of lowest ceil(1% * N) interval rates, FPS=1/dt, APS=updates/dt. Independent tails; zero-update intervals included. Fixed quarter-rate histogram; partial boundary bin uses actual bin mean. No averaging of window lows. Old logs lack these samples.",fps="Successful presentation intervals / measured real seconds; loads, movie and minimization excluded. Not simulation ticks or arithmetic mean of FPS samples.",
                                 load="Scene teardown (or initial initialization entry) to first successful presentation after initialization; excludes menu dwell and fade-out before teardown. Interrupted loads excluded from averages.",
                                 coverage="Completed loads logged immediately; FPS flushed every ten measured seconds, at scene/visibility changes and on ordinary exit. A hard process crash may lose the current partial FPS window.",
                                 scope="Averages separated by transition and scene; gameplay and demonstration share scene0. Ranking replays have a separate scene when supported by the runtime. Logic counts observed gated calls only. Worst windows exclude partial intervals and are not whole-area lows.",stutters="Gaps of at least100ms between successful presentations, logged immediately with scene/session time; excludes known loads,movie,minimized time. A gap is not proof that simulation stopped or proof of its cause. Older logs cannot reconstruct individual gaps."))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, help="native-errors.log or a session ZIP")
    parser.add_argument("--session", help="Session directory inside the ZIP (defaults to the latest appended session)")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.log.suffix.lower() == ".zip":
        with ZipFile(args.log) as archive:
            entries = [entry for entry in archive.infolist()
                       if not entry.is_dir() and entry.filename.rsplit("/", 1)[-1] == "native-errors.log"]
            if args.session:
                entries = [entry for entry in entries
                           if entry.filename == f"{args.session}/native-errors.log"]
            if not entries or (args.session and len(entries) != 1):
                parser.error("Could not identify a native-errors.log for the requested session.")
            with io.TextIOWrapper(archive.open(entries[-1]), encoding="utf-8-sig", errors="replace") as source:
                result = summarize(source)
    else:
        with args.log.open(encoding="utf-8-sig", errors="replace") as source:
            result = summarize(source)
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
