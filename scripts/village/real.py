#!/usr/bin/env python3
"""How large may a piece of a real house be, and what does a tank through one then cost? Throwaway, never
merged; the game's destruction model, game state only.

    real.py bake --tool FILE --kinds DIR                      # every arm's houses, on the hosted machine
    real.py run --bin DIR --kinds DIR --out DIR --minutes N   # the scenes there, and the report
    real.py read --out DIR                                    # the report again, from the kept runs
    real.py picture --bin DIR --kinds DIR --out DIR KIND VIEW # one start, one view
    real.py same --out DIR KIND                               # whether a kind's views show one breach

HOUSES. `town_house` and `two_high` (`*.house.ron` beside this file). ARMS differ in the cut alone. Every
arm has three CUTS, the same house under another name, so its joints fall elsewhere: a breach depends on
which joints lie on the tank's line. An arm's cut is a kind of its own, `town_house_16t_b`, and one server
plays them all. A cut the bake refuses gives way to the next letter, and the report says so; an arm with too
few cuts is run with those it has.

SCENES. `one`: a tank holds 20 km/h into the long wall of one house, through the larger room and out; the
ram recorder reads it for `AFTER_TOUCH_S` (`collapse.py`, `src/net/ram.rs`). `five`: five tanks into five
town houses at the same time, under the drive recorder (`drive_price.py`). Each cut is run twice, the arms
in mirrored order. Both houses have one footprint but for their depth, so every arm meets the same ground.

TWICE. Two runs of one cut whose ticks did the same work (`drive_price.world`) are read as one, the lower
time of each tick: what is left is the work and not the machine. Two that did not are read side by side.

STOP. When the first run of `five` at 0.8 m, all three cuts, keeps every tick under `GOOD_TICK_MS`, the
other arms are baked but not run.

BREACH. From the ram recorder's reading at the end: a piece is standing while every corner lies within
0.1 m of where it was built. `width_m` is the gap in the entry wall about the tank's line, 1 m above the
ground, the openings it runs into included; before the ram it is the window's 1.0 m. `torn_m` is the wall
gone in that gap.
"""
from __future__ import annotations

import argparse
import gzip
import json
import math
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "scripts/aws"), str(ROOT / "scripts/perf")]
import collapse  # noqa: E402
import drive_price  # noqa: E402
import ground  # noqa: E402

HOUSES = ("town_house", "two_high")
# Masonry's and timber's pitch, m.
ARMS = {"08": (0.8, 1.6), "12": (1.2, 1.6), "16": (1.6, 1.6), "16t": (1.6, 3.2)}
CUTS = 3
LETTERS = "abcdefgh"
HOLD_M_S = 5.56
# Resolution: the ram's line, m to the tank's right of the house's middle: the larger room's middle.
SIDE_M = 2.15
AFTER_TOUCH_S = 45
# Resolution: ground kept for the ram: its run-up, and past the house at the held speed.
collapse.RUN_UP_M, collapse.GOVERNED_M_S = 60, 5.7
ONE = {
    "heading_deg": 90, "side_m": SIDE_M, "approach_s": 45, "deadline_s": AFTER_TOUCH_S, "settle_s": 2,
    "contacts": {"20kmh": {"Held": {"speed_m_s": HOLD_M_S, "within_m_s": 0.5, "runup_margin": 1.5}}},
    "in_place_m": [0.1, {"Unit": "a piece within about a brick's width of where it was built still stands"}],
}
FIVE = {
    "what": "five tanks into five town houses at once, a held 20 km/h, braked after 20 s of driving",
    "clients": 1, "drive": f"Park(throttle_s: 20.0, hold_m_s: Hold({HOLD_M_S}))", "fells": [],
    "nudges_m": [[0, 0]], "observe_s": 58,
}
BUDGET_MS, GOOD_TICK_MS = 31.25, 18.75
SERVER_CPUS, CLIENT_CPUS = "0,1", "2,3"
# Resolution: a run is not begun with less than this left, s.
RUN_S = 110


class Failed(Exception):
    pass


# ---------------------------------------------------------------------------------- a baked house


def tuples(text: str) -> list[tuple[float, ...]]:
    return [tuple(map(float, point.split(","))) for point in re.findall(r"\(([^()]+)\)", text)]


def built(kinds: Path, kind: str) -> list[dict]:
    """A baked kind's pieces in the recorder's order: element, part, component, material, corners, kg."""
    text = (kinds / kind / f"{kind}.construction.ron").read_text()
    names = {field: re.findall(r'"(.*?)"', re.search(rf"\b{field}: \[(.*?)\n    \]", text, re.S)[1])
             for field in ("materials", "components")}
    elements = [(name, part, names["components"][int(component)]) for name, part, component in
                re.findall(r'\bElement\(name: "(.*?)", part: "(.*?)", component: (\d+),', text)]
    pieces = []
    for element, material, hull, kg in re.findall(
            r"\bChunk\(element: (\d+), material: (\d+), hull: \[(.*?)\], .*?mass_kg: ([-+.\deE]+)\)", text):
        name, part, component = elements[int(element)]
        pieces.append({"element": name, "part": part, "component": component, "material": names["materials"][int(material)],
                       "kg": float(kg), "corners": tuples(hull)})
    return pieces


def census(kinds: Path, kind: str, joints: int) -> dict:
    out = {"kind": kind, "bonds": joints, "bytes": (kinds / kind / f"{kind}.construction.ron").stat().st_size}
    pieces = built(kinds, kind)
    for name, material in (("masonry", "Brick"), ("timber", "Wood")):
        mine = [piece for piece in pieces if piece["material"] == material]
        long = [max(math.dist(a, b) for a in piece["corners"] for b in piece["corners"]) for piece in mine]
        kg = [piece["kg"] for piece in mine]
        out[name] = {"pieces": len(mine), "kg": {"median": statistics.median(kg), "most": max(kg)},
                     "m": {"median": statistics.median(long), "most": max(long)}}
    if out["masonry"]["pieces"] + out["timber"]["pieces"] != len(pieces):
        raise Failed(f"{kind}: a piece is neither brick nor wood")
    return out


def bake(tool: Path, kinds: Path) -> None:
    """Every arm's cuts into `kinds`, and what each came to (`census.json`). The tool bakes every spec it
    finds in the checkout, so this empties that folder."""
    specs, made, refused = ROOT / "tools/constructions", [], []
    kinds.mkdir(parents=True, exist_ok=True)
    for house in HOUSES:
        text = (HERE / f"{house}.house.ron").read_text()
        for arm, (masonry_m, timber_m) in ARMS.items():
            kept = 0
            for letter in LETTERS:
                kind = f"{house}_{arm}_{letter}"
                for old in specs.iterdir():
                    old.unlink()
                (specs / f"{kind}.house.ron").write_text(text.replace(f'id: "{house}"', f'id: "{kind}"', 1))
                done = subprocess.run([str(tool)], capture_output=True, text=True, env=dict(
                    os.environ, VILLAGE_MASONRY_M=str(masonry_m), VILLAGE_TIMBER_M=str(timber_m)))
                found = re.search(rf"^{kind}: \d+ elements, (\d+) chunks .*?, (\d+) joints", done.stdout, re.M)
                if done.returncode or not found:
                    refused.append({"kind": kind, "why": (done.stderr or done.stdout).strip()[-600:]})
                    print(f"refused {kind}: {refused[-1]['why']}", flush=True)
                    continue
                folder = ROOT / "assets/constructions" / kind
                shutil.copy(ROOT / "assets/constructions/house_1/house_1.dressing.ron", folder / f"{kind}.dressing.ron")
                shutil.copytree(folder, kinds / kind, dirs_exist_ok=True)
                made.append(dict(census(kinds, kind, int(found[2])), house=house, arm=arm))
                if made[-1]["masonry"]["pieces"] + made[-1]["timber"]["pieces"] != int(found[1]):
                    raise Failed(f"{kind}: this reader and the bake count its pieces differently")
                print(f"baked {kind}: {found[1]} pieces, {made[-1]['bytes']} bytes", flush=True)
                kept += 1
                if kept == CUTS:
                    break
    (kinds / "census.json").write_text(json.dumps({"made": made, "refused": refused}, indent=1) + "\n")
    if not any((kind["house"], kind["arm"]) == ("town_house", "08") for kind in made):
        raise Failed(f"no town house at 0.8 m, which every other arm is read against: {refused}")


# ------------------------------------------------------------------------------------- the breach


def outline(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    """The convex outline of points in a plane, counter-clockwise."""
    points = sorted(set(points))

    def half(row):
        out = []
        for p in row:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]
    return half(points) + half(points[::-1])


def crossing(polygon: list[tuple[float, float]], axis: int, at: float) -> tuple[float, float] | None:
    """Where the line on which coordinate `axis` is `at` runs inside a convex polygon."""
    found = []
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        if (a[axis] <= at) != (b[axis] <= at):
            found.append(a[1 - axis] + (b[1 - axis] - a[1 - axis]) * (at - a[axis]) / (b[axis] - a[axis]))
    return (min(found), max(found)) if len(found) > 1 else None


def gap(spans: list[tuple[float, float]], at: float, low: float, high: float) -> tuple[float, float] | None:
    """The free stretch about `at` between `spans` inside `low..high`; none where a span covers it."""
    for a, b in spans:
        if a <= at <= b:
            return None
        if b < at:
            low = max(low, b)
        else:
            high = min(high, a)
    return low, high


def breach(kinds: Path, kind: str, structure: dict, panel: dict) -> dict:
    """The house at the run's end, and the entry wall's hole. `u` runs along the wall to the tank's
    right, `y` up from the ground, m."""
    pieces, moved = built(kinds, kind), set(structure["displaced"])
    if moved and max(moved) >= len(pieces):
        raise Failed(f"{kind}: the recorder names piece {max(moved)} of {len(pieces)}")
    for n, piece in enumerate(pieces):
        piece["standing"] = n not in moved
    wall = [(piece, outline([(-z, y) for _, y, z in piece["corners"]])) for piece in pieces if piece["component"] == panel["name"]]
    corners = [corner for _, polygon in wall for corner in polygon]
    ends, top = (min(u for u, _ in corners), max(u for u, _ in corners)), max(y for _, y in corners)
    standing = [polygon for piece, polygon in wall if piece["standing"]]

    def width(y: float) -> tuple[float, float] | None:
        return gap([span for polygon in standing if (span := crossing(polygon, 1, y))], SIDE_M, *ends)

    heights = [round(0.05 + 0.1 * n, 2) for n in range(int((top - 0.05) / 0.1) + 1)]
    gaps = [(y, width(y)) for y in heights]
    at_hull = width(1.0)
    torn = [span for piece, polygon in wall if not piece["standing"] and (span := crossing(polygon, 1, 1.0))]
    torn_m = sum(b - a for a, b in torn if at_hull and at_hull[0] - 1e-6 <= a and b <= at_hull[1] + 1e-6)
    above = gap([span for polygon in standing if (span := crossing(polygon, 0, SIDE_M))], 1.0, 0.0, top)
    gone = {name: sum(not piece["standing"] for piece in pieces if piece["material"] == material)
            for name, material in (("masonry", "Brick"), ("timber", "Wood"))}
    return {
        "kind": kind, "frame": "the house's own, m: y up from the ground, the ridge along z; the tank drives along -x",
        "entry_wall": {
            "component": panel["name"], "axes": "u = -z, to the tank's right; y up", "line_u": SIDE_M, "ends_u": ends, "top_y": top,
            "width_m": at_hull[1] - at_hull[0] if at_hull else 0.0, "torn_m": torn_m,
            "widest_m": max((g[1] - g[0] for _, g in gaps if g), default=0.0),
            "height_m": above[1] if above else 0.0, "to_the_eaves": bool(above) and above[1] >= top - 1e-6,
            "gone_m2": structure["opening_m2"], "gone_pieces": sum(not piece["standing"] for piece, _ in wall), "of_pieces": len(wall),
            "gap_at": [[y, *map(lambda v: round(v, 3), g)] if g else [y, None, None] for y, g in gaps],
            "standing": [[[round(u, 3), round(y, 3)] for u, y in polygon] for polygon in standing],
            "gone": [[[round(u, 3), round(y, 3)] for u, y in polygon] for piece, polygon in wall if not piece["standing"]],
        },
        "gone": gone, "in_place_share": structure["in_place_share"], "largest_loose": structure["largest_piece"],
        "pieces": pieces,
    }


# --------------------------------------------------------------------------------------- one run


def pinned(binaries: Path, out: Path) -> Path:
    """`binaries` behind two starters that hold the server and the client to their own cores."""
    out.mkdir(parents=True, exist_ok=True)
    for name, cpus in (("overmatch-server", SERVER_CPUS), ("overmatch", CLIENT_CPUS)):
        starter = out / name
        starter.write_text(f'#!/bin/sh\nexec taskset -c {cpus} "{(binaries / name).resolve()}" "$@"\n')
        starter.chmod(0o755)
    return out


def ram(binaries: Path, land: ground.Map, kind: str, out: Path, clip=None) -> dict:
    """The scene `one` with `kind`, on `land`; `clip`, of the stage, writes the client's capture plan."""
    stage = ground.Stage(land)
    recipe = collapse.ram_recipes(dict(ONE, kind=kind), stage, "20kmh")["20kmh"]
    assets = ground.staged(land, stage.files(), out / "game")
    args = argparse.Namespace(bin=binaries, startup_grace=90, server_env=[], clip=clip(stage) if clip else None)
    unfair = None
    try:
        collapse.run_ram(args, out, recipe, assets)
    except RuntimeError as error:
        # The result is written before the runner judges whether the client kept up.
        if not (out / "result.json").is_file():
            raise Failed(str(error)) from error
        unfair = str(error)
    return dict(json.loads((out / "result.json").read_text()), unfair=unfair)


def rows_after(rows: list[dict], recorder: str, touch: int, dt: float) -> tuple[list[dict], dict]:
    """The stats lines from the first touch on, a line a second, and the last line before it."""
    after, before = [], None
    for row in rows:
        if not row.get(recorder) or not row[recorder]["ticks"]:
            continue
        last, debris = row[recorder]["ticks"][-1]["tick"], row["debris"]
        line = {"s": (last - touch) * dt, "bytes_per_s": sum(link["bytes_per_s"] for link in row["send_clients"]),
                "rss_mb": row["rss_mb"], "loose": debris["live"] + debris["frozen"], "fallen": row["construction"]["departed_chunks"],
                "cracked": row["construction"]["cracked_joints"]}
        if last < touch:
            before = line
        else:
            after.append(line)
    if before is None or not after:
        raise Failed("no stats line on each side of the first touch")
    return after, before


def kept(ticks: list[dict], touch: int, after: list[dict], before: dict) -> dict:
    """What the report needs of a run's ticks from the first touch on."""
    ticks = [tick for tick in ticks if tick["tick"] >= touch]
    falls = [line["s"] for old, line in zip([before] + after, after) if line["fallen"] > old["fallen"]]
    dear = sorted(range(len(ticks)), key=lambda n: -ticks[n]["tick_us"])[:40]
    return {"dt_s": ticks[0]["dt_s"], "last_fall_s": falls[-1] if falls else None, "before": before, "lines": after,
            "tick_ms": [round(tick["tick_us"] / 1e3, 4) for tick in ticks], "work": [list(drive_price.world(tick)) for tick in ticks],
            "parts_ms": {str(n): {name: round(us / 1e3, 3) for name, us in drive_price.grouped(collapse.ram_parts(ticks[n])).items()}
                         for n in dear}}


def one(binaries: Path, kinds: Path, kind: str, out: Path) -> dict:
    result = ram(binaries, ground.played(), kind, out)
    touch, dt, ticks = result["impact"]["tick"], result["ticks"][0]["dt_s"], result["ticks"]
    after, before = rows_after(result["rows"], "ram", touch, dt)
    record = kept(ticks, touch, after, before)
    seen = breach(kinds, kind, result["structure"], result["plan"]["panel"])
    (out / "breach.json").write_text(json.dumps(seen) + "\n")
    heading = math.radians(result["recipe"]["heading_deg"])
    right, spawn = (math.cos(heading), -math.sin(heading)), result["plan"]["spawn"]

    def aside(tick: dict) -> float:
        x, _, z = tick["hull"]["position_m"]
        return (x - spawn[0]) * right[0] + (z - spawn[2]) * right[1]

    out_at = None if result["crossing_s"] is None else touch + round(result["crossing_s"] / dt)
    record["tank"] = {
        "into_m_s": result["impact"]["speed_m_s"], "least_m_s": result["min_forward_m_s"], "inside_s": result["crossing_s"],
        "stopped_s": result["stall_s"], "out_m_s": out_at and ticks[out_at - 1]["hull"]["forward_m_s"],
        "aside_m": {"touch": aside(ticks[touch - 1]), "out": out_at and aside(ticks[out_at - 1])}}
    record.update(map_digest=result["map_digest"], unfair=result["unfair"], end=result["end"],
                  breach={key: value for key, value in seen["entry_wall"].items() if key not in ("standing", "gone", "gap_at")},
                  gone=seen["gone"], in_place_share=seen["in_place_share"])
    return record


def drive(binaries: Path, words: dict, out: Path) -> tuple[dict, list[dict], list[dict]]:
    """A workload through the drive runner: its reading, its ticks and its stats lines."""
    file = out / "workload.json"
    file.write_text(json.dumps(words) + "\n")
    drive_price.cmd_local(argparse.Namespace(workload=file, trajectory=0, out=out, bin=binaries))
    rows = [row for _, row in drive_price.stats_rows((out / "server.log").read_text(errors="replace"))]
    ticks, _ = collapse.read_tick_samples([row["loadtest"] for row in rows if "loadtest" in row], None)
    return json.loads((out / "result.json").read_text()), ticks, rows


def five(binaries: Path, kind: str, out: Path) -> dict:
    words = dict(FIVE, tanks=[{"kind": kind, "count": 5, "run_up_m": 46, "heading_deg": 90, "side_m": SIDE_M}])
    result, ticks, rows = drive(binaries, words, out)
    touched = [tank["touched_at"] for tank in result["arrivals"]]
    if None in touched:
        raise Failed("; ".join(result["invalid"]))
    dt = ticks[0]["dt_s"]
    after, before = rows_after(rows, "loadtest", min(touched), dt)
    return dict(kept(ticks, min(touched), after, before), map_digest=result["map_digest"], falls=result["falls"],
                unfair="; ".join(result["invalid"]) or None, touches_s=[(tick - min(touched)) * dt for tick in touched])


def packed(folder: Path) -> None:
    """A run's logs made small, its copy of the map and the runner's long result dropped."""
    shutil.rmtree(folder / "game", ignore_errors=True)
    for path in folder.iterdir():
        if path.suffix == ".log":
            with path.open("rb") as text, gzip.open(folder / f"{path.name}.gz", "wb", 6) as small:
                shutil.copyfileobj(text, small)
            path.unlink()
        elif path.suffix == ".jsonl" or path.name == "result.json":
            path.unlink()


# ------------------------------------------------------------------------------------- every run


def run(binaries: Path, kinds: Path, out: Path, minutes: float) -> int:
    began, out = time.monotonic(), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    for made in json.loads((kinds / "census.json").read_text())["made"]:
        shutil.copytree(kinds / made["kind"], ROOT / "assets/constructions" / made["kind"], dirs_exist_ok=True)
    shutil.copy(kinds / "census.json", out)
    letters = {}
    for made in json.loads((kinds / "census.json").read_text())["made"]:
        letters.setdefault((made["house"], made["arm"]), []).append(made["kind"])
    held = pinned(binaries, out / "bin")
    notes, records = [], []
    tried: dict[tuple[str, str], list[bool]] = {}

    def go(scene: str, house: str, arm: str, cut: int, turn: int) -> dict | None:
        if cut >= len(letters.get((house, arm), [])):
            notes.append(f"{scene} {house} {arm}, cut {cut + 1}, turn {turn}: not run, the bake gave no such cut")
            return None
        kind = letters[house, arm][cut]
        name = f"{scene}-{kind}-{turn}"
        if time.monotonic() - began + RUN_S > 60 * minutes:
            notes.append(f"{name}: not run, the job's {minutes:.0f} minutes were up")
            return None
        before = tried.setdefault((scene, house), [])
        if len(before) >= 3 and not any(before):
            notes.append(f"{name}: not run, the first three of its scene all failed")
            return None
        folder = out / "runs" / name
        folder.mkdir(parents=True)
        print(f"== {(time.monotonic() - began) / 60:.1f} min: {name}", flush=True)
        record = None
        try:
            record = one(held, kinds, kind, folder) if scene == "one" else five(held, kind, folder)
            record.update(scene=scene, house=house, arm=arm, cut=cut, kind=kind, turn=turn)
            (folder / "run.json").write_text(json.dumps(record) + "\n")
            records.append(record)
        except (Failed, drive_price.Invalid, RuntimeError, OSError, ValueError, KeyError) as error:
            notes.append(f"{name}: FAILED: {type(error).__name__}: {error}")
            print(notes[-1], flush=True)
        before.append(record is not None and "turn" in record)
        packed(folder)
        (out / "notes.json").write_text(json.dumps(notes, indent=1) + "\n")
        return record

    try:
        folder = out / "runs/house-and-hall"
        folder.mkdir(parents=True)
        reading, ticks, _ = drive(held, json.loads((ROOT / "scripts/aws/drive/house-and-hall.json").read_text()), folder)
        (out / "house-and-hall.json").write_text(json.dumps({key: value for key, value in reading.items() if key != "series"}, indent=1) + "\n")
        packed(folder)
    except (drive_price.Invalid, RuntimeError, OSError, ValueError, KeyError) as error:
        notes.append(f"house-and-hall: FAILED: {type(error).__name__}: {error}")
        print(notes[-1], flush=True)

    first = [go("five", "town_house", "08", cut, 1) for cut in range(len(letters["town_house", "08"]))]
    if not any(first):
        report(out)
        raise Failed(f"none of the first three runs could be read: {notes}")
    arms = list(ARMS)
    if all(first) and max(max(record["tick_ms"]) for record in first) < GOOD_TICK_MS:
        notes.append(f"STOP: five town houses at 0.8 m kept every tick under {GOOD_TICK_MS} ms; no other arm was run")
        arms = arms[:1]
    mirrored = [(arm, turn) for turn, row in ((1, arms), (2, arms[::-1])) for arm in row]
    for scene, house in (("one", "town_house"), ("five", "town_house"), ("one", "two_high")):
        for cut in range(CUTS):
            for arm, turn in mirrored:
                if (scene, arm, turn) != ("five", "08", 1):
                    go(scene, house, arm, cut, turn)
    (out / "notes.json").write_text(json.dumps(notes, indent=1) + "\n")
    report(out)
    return 0 if records and not any("FAILED" in note for note in notes) else 1


# ------------------------------------------------------------------------------------ the report


def paired(records: list[dict]) -> tuple[list[dict], int, int]:
    """The runs, two of one cut that did the same work read as one; how many cuts so, of how many run twice."""
    cuts: dict[str, list[dict]] = {}
    for record in records:
        cuts.setdefault(record["kind"], []).append(record)
    out, same, twice = [], 0, 0
    for runs in cuts.values():
        if len(runs) < 2:
            out += runs
            continue
        twice += 1
        a, b = runs[:2]
        n = min(len(a["work"]), len(b["work"]))
        if a["work"][:n] != b["work"][:n]:
            out += runs
            continue
        same += 1
        lower = [0 if x <= y else 1 for x, y in zip(a["tick_ms"], b["tick_ms"])]
        parts = {str(k): runs[who]["parts_ms"][str(k)] for k, who in enumerate(lower) if str(k) in runs[who]["parts_ms"]}
        out.append(dict(a, tick_ms=[min(x, y) for x, y in zip(a["tick_ms"], b["tick_ms"])], work=a["work"][:n], parts_ms=parts))
    return out, same, twice


def reading(record: dict) -> dict:
    """A run's numbers, each MEASURED: ticks from the first touch to the second of the last fall."""
    dt, fall = record["dt_s"], record["last_fall_s"]
    end = len(record["tick_ms"]) if fall is None else min(len(record["tick_ms"]), round(fall / dt) + 1)
    ticks = sorted(record["tick_ms"][:end])
    worst = record["tick_ms"].index(ticks[-1])
    late = [ms - BUDGET_MS for ms in ticks if ms > BUDGET_MS]
    lines = [line for line in record["lines"] if fall is None or line["s"] <= fall]
    rest = None if fall is None else round((fall + 30) / dt)
    out = {
        "mean_ms": statistics.fmean(ticks), "p95_ms": collapse.percentile(ticks, 0.95), "worst_ms": ticks[-1],
        "late_ticks": len(late), "over_ms": sum(late), "over_s": len(late) * dt, "falling_s": fall,
        "worst_parts": record["parts_ms"].get(str(worst)), "worst_at_s": worst * dt,
        "fallen": record["lines"][-1]["fallen"] - record["before"]["fallen"], "loose": record["lines"][-1]["loose"],
        "awake_most": max(work[0] for work in record["work"]),
        "awake_30s_on": record["work"][rest][0] if rest is not None and rest < len(record["work"]) else None,
        "kB_s_mean": statistics.fmean(line["bytes_per_s"] for line in lines) / 1e3,
        "kB_s_most": max(line["bytes_per_s"] for line in lines) / 1e3,
        "rss_before_mb": record["before"]["rss_mb"], "rss_after_mb": record["lines"][-1]["rss_mb"],
        "broken_before_touch": record["before"]["fallen"] + record["before"]["cracked"],
    }
    if record["scene"] == "one":
        tank, hole = record["tank"], record["breach"]
        out |= {"width_m": hole["width_m"], "torn_m": hole["torn_m"], "widest_m": hole["widest_m"], "height_m": hole["height_m"], "gone_m2": hole["gone_m2"],
                "wall_pieces_gone": hole["gone_pieces"], "gone_masonry": record["gone"]["masonry"], "gone_timber": record["gone"]["timber"],
                "into_m_s": tank["into_m_s"], "least_m_s": tank["least_m_s"], "out_m_s": tank["out_m_s"], "inside_s": tank["inside_s"],
                "stopped_s": tank["stopped_s"], "aside_touch_m": tank["aside_m"]["touch"], "aside_out_m": tank["aside_m"]["out"]}
    else:
        out["touches_within_s"] = max(record["touches_s"])
    return out


def said(values: list, places: int = 1) -> str:
    """The middle of the runs and their span; how many gave none, as a tank that never got clear."""
    known = [value for value in values if value is not None]
    if not known:
        return "none" if values else "not run"
    text = f"{statistics.median(known):,.{places}f}"
    if len({f"{value:.{places}f}" for value in known}) > 1:
        text += f" ({min(known):,.{places}f} to {max(known):,.{places}f})"
    return text + (f", {len(values) - len(known)} none" if len(known) < len(values) else "")


ROWS = {
    "tick, mean ms": ("mean_ms", 1), "tick, p95 ms": ("p95_ms", 1), "tick, worst ms": ("worst_ms", 1),
    "ticks over 31.25 ms": ("late_ticks", 0), "ms over the budget, summed": ("over_ms", 0), "seconds of late ticks": ("over_s", 2),
    "last fall, s after the first touch": ("falling_s", 0), "pieces fallen": ("fallen", 0), "loose groups at the end": ("loose", 0),
    "bodies awake, most": ("awake_most", 0), "bodies awake 30 s after the last fall": ("awake_30s_on", 0),
    "to a player while it falls, kB/s mean": ("kB_s_mean", 0), "to a player while it falls, kB/s most": ("kB_s_most", 0),
    "server memory before, MB": ("rss_before_mb", 0), "server memory after, MB": ("rss_after_mb", 0),
    "broken or cracked before any touch": ("broken_before_touch", 0),
}
ONE_ROWS = {
    "breach width 1 m up, m": ("width_m", 2), "of it wall gone, not openings, m": ("torn_m", 2),
    "breach width where widest, m": ("widest_m", 2), "breach height on the line, m": ("height_m", 2),
    "wall gone, m2": ("gone_m2", 1), "pieces of the wall gone": ("wall_pieces_gone", 0), "masonry pieces out of place": ("gone_masonry", 0),
    "timber pieces out of place": ("gone_timber", 0), "tank: into the wall, m/s": ("into_m_s", 2), "tank: slowest, m/s": ("least_m_s", 2),
    "tank: past the far wall, m/s": ("out_m_s", 2), "tank: s from touch until clear": ("inside_s", 1), "tank: s not moving forward": ("stopped_s", 1),
    "tank: m right of its line at the touch": ("aside_touch_m", 2), "tank: the same once clear": ("aside_out_m", 2),
}


def report(out: Path) -> str:
    made = json.loads((out / "census.json").read_text())
    records = [json.loads(path.read_text()) for path in sorted(out.glob("runs/*/run.json"))]
    notes = json.loads((out / "notes.json").read_text()) if (out / "notes.json").exists() else []
    read: dict[tuple, list[dict]] = {}
    shares = []
    for scene, house in (("one", "town_house"), ("five", "town_house"), ("one", "two_high")):
        for arm in ARMS:
            runs, same, twice = paired([r for r in records if (r["scene"], r["house"], r["arm"]) == (scene, house, arm)])
            read[scene, house, arm] = [reading(run) for run in runs]
            shares.append(f"{scene} {house} {arm}: {same} of {twice}")
    label = {arm: f"{masonry} m" + (f", timber {timber} m" if timber != 1.6 else "") for arm, (masonry, timber) in ARMS.items()}

    def cost(key: tuple) -> str:
        runs = read[key]
        return " / ".join(said([run[name] for run in runs], places) for name, places in (("worst_ms", 1), ("over_ms", 0), ("over_s", 2))) if runs else "not run"

    def count(house: str, arm: str, name: str) -> str:
        return said([kind[name]["pieces"] for kind in made["made"] if (kind["house"], kind["arm"]) == (house, arm)], 0)

    lines = ["# A tank through a real house, by the size of its pieces", "",
             "Every number is MEASURED on one machine, the server on two of its cores: the middle of the runs, least to most in brackets. "
             "Cost: worst tick, ms / ms over the 31.25 ms budget, summed / seconds of late ticks, from the first touch to the last fall.", ""]
    for house in HOUSES:
        lines += [f"## {house}", "", "| masonry cut at | pieces: masonry | timber | one house | five at once | breach width, m |", "|---|---|---|---|---|---|"]
        for arm in ARMS:
            width = said([run["width_m"] for run in read["one", house, arm]], 2)
            lines.append(f"| {label[arm]} | {count(house, arm, 'masonry')} | {count(house, arm, 'timber')} | {cost(('one', house, arm))} | "
                         f"{cost(('five', house, arm)) if house == 'town_house' else 'not asked'} | {width} |")
        lines.append("")
    lines += ["## The houses as baked", "", "| kind | masonry: pieces | median kg | largest kg | median m | largest m | timber: pieces | median kg | largest kg | largest m | bonds | file, kB |",
              "|---|" + "---|" * 11]
    for kind in made["made"]:
        a, b = kind["masonry"], kind["timber"]
        lines.append(f"| {kind['kind']} | {a['pieces']} | {a['kg']['median']:.0f} | {a['kg']['most']:.0f} | {a['m']['median']:.2f} | {a['m']['most']:.2f} | "
                     f"{b['pieces']} | {b['kg']['median']:.0f} | {b['kg']['most']:.0f} | {b['m']['most']:.2f} | {kind['bonds']} | {kind['bytes'] / 1e3:.0f} |")
    lines += [""] + [f"- refused by the bake: {each['kind']}: {each['why']}" for each in made["refused"]]
    for scene, house in (("one", "town_house"), ("one", "two_high"), ("five", "town_house")):
        lines += ["", f"## Scene {scene}, {house}", "", "| | " + " | ".join(label.values()) + " |", "|---|" + "---|" * len(ARMS)]
        rows = ROWS | (ONE_ROWS if scene == "one" else {"all five touched within, s": ("touches_within_s", 2)})
        for text, (name, places) in rows.items():
            lines.append(f"| {text} | " + " | ".join(said([run[name] for run in read[scene, house, arm]], places) for arm in ARMS) + " |")
        for arm in ARMS:
            for run in sorted(read[scene, house, arm], key=lambda run: -run["worst_ms"])[:1]:
                parts = sorted((run["worst_parts"] or {}).items(), key=lambda part: -part[1])[:6]
                lines.append(f"- {label[arm]}: the worst tick, {run['worst_ms']:.1f} ms, {run['worst_at_s']:.1f} s after the first touch: "
                             + (", ".join(f"{name} {ms:.1f}" for name, ms in parts) or "its parts were not kept"))
    if (out / "house-and-hall.json").exists():
        tick = json.loads((out / "house-and-hall.json").read_text())["tick_us"]
        lines += ["", "## This machine against the hosted server", "", "house-and-hall here, one drive: tick mean "
                  f"{tick['mean'] / 1e3:.2f} ms, p95 {tick['p95'] / 1e3:.2f}, p99 {tick['p99'] / 1e3:.2f}, worst {tick['max'] / 1e3:.2f}. "
                  "Divide by the hosted drive's own; the ratio comes from one drive each."]
    lines += ["", "## Whether two runs of a cut did the same work", "", "Cuts whose two runs repeated, of those run twice (read as one, the lower time of each tick): "
              + "; ".join(shares) + "."]
    unfair = [f"{r['scene']}-{r['kind']}-{r['turn']}: {r['unfair']}" for r in records if r["unfair"]]
    lines += ["", "## Notes", ""] + [f"- {note}" for note in notes + unfair] + ([] if notes or unfair else ["- none"])
    text = "\n".join(lines) + "\n"
    (out / "report.md").write_text(text)
    print(text, flush=True)
    return text


# ------------------------------------------------------------------------------------ the pictures

# DERIVED: about half a hull less the eaves, 2.9 m at the held speed: the wall is touched this long before the
# tank's root reaches the house's bounds, by which a client times its first still (`frames.lead_s`). Each
# picture's `breach.json` says when its stills really fell.
TOUCH_EARLY_S = 0.5
BEFORE_S = -0.2
# Each view: m from where the tank's line meets the wall, degrees off the line, m above the ground, and its
# stills, s after the wall is touched. Taste: 35 degrees shows the hole's depth; at 60 m only 12 keep the
# eye on the ground the run keeps free.
VIEWS = {"near": (15, 35, 2.5, (BEFORE_S, 1, 3, 10)), "far": (60, 12, 4.0, (BEFORE_S, 1, 3, 10)), "front": (12, 0, 1.7, (BEFORE_S, 38))}


def plan(land: ground.Map, stage: ground.Stage, kinds: Path, kind: str, view: str, out: Path) -> tuple[Path, float]:
    """The view's capture plan, its poses worked out from where the stage stood the house; and where the
    tank's line enters the house's bounds, m along its heading from the map's origin."""
    (_, _, x, z, turn_deg), = stage.houses
    away_m, off_deg, up_m, stills = VIEWS[view]
    turn, off = math.radians(turn_deg), math.radians(off_deg)

    def world(along_x: float, along_z: float) -> tuple[float, float]:
        return (x + along_x * math.cos(turn) + along_z * math.sin(turn), z - along_x * math.sin(turn) + along_z * math.cos(turn))

    # The longer part of the wall is on the eye's side.
    face = max(corner[0] for piece in built(kinds, kind) if piece["component"] == "east" for corner in piece["corners"])
    at, eye = world(face, -SIDE_M), world(face + away_m * math.cos(off), -SIDE_M + away_m * math.sin(off))
    pose = [f"({px:.2f}, {land.height_m(px, pz) + up:.2f}, {pz:.2f})" for (px, pz), up in ((eye, up_m), (at, 1.6))]
    times = ", ".join(f"{still - BEFORE_S:.2f}" for still in stills)
    file = out / "plan.ron"
    file.write_text(f"""// {kind} from {away_m} m, {off_deg} degrees off the tank's line; written by `scripts/village/real.py`.
(
    frames: (
        out: "frames/still.png",
        at: [{times}],
        size: (1920, 1080),
        scale_factor: 1.0,
        ui: false,
        gizmos: false,
        camera: Pose(eye: {pose[0]}, look: {pose[1]}),
        lead_s: {TOUCH_EARLY_S - BEFORE_S:.2f},
    ),
)
""")
    heading = math.radians(turn_deg + ONE["heading_deg"])
    enters = world(ground.bounds(land.root, kind)[1][0], -SIDE_M)
    return file, -enters[0] * math.sin(heading) - enters[1] * math.cos(heading)


def with_kinds(kinds: Path, out: Path) -> ground.Map:
    """The played map with the baked kinds beside the game's own, everything linked."""
    root = out / "root"
    shutil.rmtree(root, ignore_errors=True)
    (root / "assets/constructions").mkdir(parents=True)
    for entry in (ROOT / "assets").iterdir():
        if entry.name != "constructions":
            (root / "assets" / entry.name).symlink_to(entry.resolve())
    for folder in (ROOT / "assets/constructions", kinds):
        for entry in folder.iterdir():
            link = root / "assets/constructions" / entry.name
            if entry.is_dir() and not link.is_symlink():
                link.symlink_to(entry.resolve())
    return ground.Map(root, ground.map_id((ROOT / "src/map.rs").read_text()))


def picture(binaries: Path, kinds: Path, out: Path, kind: str, view: str) -> int:
    out = (out / f"{kind}-{view}").resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    land = with_kinds(kinds, out)
    enters_m = []

    def clip(stage: ground.Stage) -> Path:
        file, enters = plan(land, stage, kinds, kind, view, out)
        enters_m.append(enters)
        return file

    result = ram(binaries, land, kind, out, clip)
    seen = breach(kinds, kind, result["structure"], result["plan"]["panel"])
    # What the root had left to the bounds at the touch, against what the plan took it to have.
    short_m = enters_m[0] - result["ticks"][result["impact"]["tick"] - 1]["hull"]["along_m"]
    late_s = short_m / result["impact"]["speed_m_s"] - TOUCH_EARLY_S
    seen["stills_s_after_touch"] = [round(still + late_s, 2) for still in VIEWS[view][3]]
    stills = sorted((out / "frames").glob("still*.png"))
    if len(stills) != len(VIEWS[view][3]):
        raise Failed(f"{len(stills)} of {len(VIEWS[view][3])} stills in {out / 'frames'}")
    for path, still in zip(stills, VIEWS[view][3]):
        path.rename(out / f"{kind}-{view}-{'before' if still < 0 else f'{still:02d}s'}.png")
    (out / "frames").rmdir()
    seen["displaced"], seen["map_digest"] = result["structure"]["displaced"], result["map_digest"]
    (out / "breach.json").write_text(json.dumps(seen) + "\n")
    shutil.rmtree(out / "game", ignore_errors=True)
    shutil.rmtree(out / "root", ignore_errors=True)
    for name in ("result.json", "client-frames.client.jsonl"):
        (out / name).unlink(missing_ok=True)
    print(f"taken: {kind} {view}, stills {seen['stills_s_after_touch']} s after the touch; breach {seen['entry_wall']['width_m']:.2f} m wide, "
          f"{seen['entry_wall']['torn_m']:.2f} m of it torn; {result['unfair'] or 'the client kept up'}; in {out}", flush=True)
    return 0


def same(out: Path, kind: str) -> int:
    """Refuses a kind's views when their breaches differ: they would show one house in two states."""
    found = {path.parent.name: json.loads(path.read_text()) for path in sorted(out.glob(f"{kind}-*/breach.json"))}
    states = {(tuple(each["displaced"]), each["map_digest"]) for each in found.values()}
    if len(found) < 2 or len(states) != 1:
        print(f"REFUSED: {kind}: {len(found)} views show {len(states)} different breaches: "
              + ", ".join(f"{name} {each['entry_wall']['width_m']:.2f} m" for name, each in found.items()), flush=True)
        return 1
    print(f"one breach in all {len(found)} views of {kind}", flush=True)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("do", choices=("bake", "run", "read", "picture", "same"))
    parser.add_argument("words", nargs="*")
    for name in ("--tool", "--bin", "--kinds", "--out"):
        parser.add_argument(name, type=lambda text: Path(text).resolve())
    parser.add_argument("--minutes", type=float, default=120)
    args = parser.parse_args()
    if args.do in ("bake", "run") and "GITHUB_ACTIONS" not in os.environ:
        raise Failed(f"{args.do} writes over the checkout's own constructions: it runs on the hosted machine alone")
    if args.do == "bake":
        bake(args.tool, args.kinds)
        return 0
    if args.do == "run":
        return run(args.bin, args.kinds, args.out, args.minutes)
    if args.do == "read":
        report(args.out)
        return 0
    if args.do == "picture":
        kind, view = args.words
        return picture(args.bin, args.kinds, args.out, kind, view)
    return same(args.out, *args.words)


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise KeyboardInterrupt(f"signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    try:
        sys.exit(main())
    except Failed as error:
        sys.exit(f"real.py: {error}")
