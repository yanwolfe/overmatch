#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""The video game's hosted tick price while scripted tanks drive through its constructions: the
workloads under `scripts/aws/drive/`, read from one server's `server_stats` lines. Game state only.

    scripts/aws/harness.py drive --archives BUILD_DIR --server-type c7a.large --client-type c7a.large \\
        --workload scripts/aws/drive/house-and-hall.json --out DIR   # the priced run, two machines
    scripts/aws/drive_price.py local scripts/aws/drive/house-and-hall.json --out DIR   # rehearsal
    scripts/aws/drive_price.py read scripts/aws/drive/house-and-hall.json SERVER_LOG   # a kept log
    scripts/aws/drive_price.py spread DIR/result.json DIR2/result.json ...   # one per trajectory
    scripts/aws/drive_price.py session-read HOSTED WORKLOAD --pairs after:before --heavy-awake COUNT

A WORKLOAD is one JSON object (`checked` owns the fields). `tanks` says in groups what they do: so
many into a construction of a `kind`, each its own, from a run-up and at an angle (words of
`scripts/perf/ground.py`), or so many on open ground. `drive` is what every tank does, in the words
of the server's script (`src/net/harness.rs`, `Drive`). The first `clients` tanks are scripted
clients', the rest the server's own bots, and its script drives them all. `fells` are the houses that
fall by themselves, `at_s` on the recorder's tick clock (src/net/loadtest.rs). Then its trajectories
(`nudges_m`) and the wall seconds observed.

A workload names no place and no map: it brings its houses, and `load` works out where they and the
tanks stand on the played map. The server and its clients run on a copy of the map with those houses
added. So a PRICE HOLDS FOR ITS MAP ALONE: each result carries that copy's name and digest, as the
server's log states it, and `spread` and `session-read` refuse to lay drives of different maps side by side.

One drive reads one trajectory of its workload (a server-driven script steps one world,
`harness::Script::server_drives`). `nudges_m` names the workload's trajectories, each an offset
`[x, z]`, m, of every spawn pose (`harness::Script::spawn_nudge`), far under what a player sees:
the first is `[0, 0]`, the world as worked out. `local`, `read` and
`harness.py drive` take `--trajectory K`; `harness.py session` drives every trajectory, each
named by `trajectories`; `spread` reads several drives' tank states side by side.

The loadtest recorder is the instrument:
from its admitted start, shared with the server script, it prints a row per fixed tick, and its `targets` are
the constructions the workload reads. Those that tanks break are named in one event far past the
observation (`NEVER_S`), so they are read and the recorder fells none of them.

`local` is a rehearsal on this machine: it proves a workload runs and records, and prices nothing.
The priced run is `harness.py drive`, whose server has the hosted allocation to itself.
`session-read` reads HOSTED/<session>/<workload>/<drive>/{results.json,ticks.json.gz}; each session
folder must contain one host pair's runs. It joins recorded rounds, refuses different worlds, and
reports uncertainty over host-session means. Over-budget splits describe each drive's own late
ticks; paired cohorts are all common ticks, loaded ticks, and ticks at or above `--heavy-awake`.

WHAT IS READ, all MEASURED by the server unless marked: the tick's wall time per row against its
own timestep (`dt_s`), the over-budget ticks and their longest unbroken run, each row's additive
stage times (`collapse.ram_parts`: every phase and leaf once), the send bracket per replicating
frame (outside the tick), loose pieces at each stats line, bytes queued per link per stats period,
and the process CPU per period. `GROUPS` sorts the stage names into the report's five rows; a stage
it does not name is listed under its own name, never dropped.

ITS CONSTRUCTION, for a tank sent into one: the first tick on which its hull or belts touched it
standing (the tank row's `touches`). Nobody steers a scripted tank, so one may pass its construction by;
that is a miss, and says nothing about the construction.

AFTER THE LAST FALL: the mean tick from the first stats line after which no construction the workload
reads lost a chunk, with the pieces awake at its start and at its end. Those that came to rest in between
were still settling, so the mean is a price of rubble at rest only where the two counts are alike.

TANK STATES, for a Shuttle drive, from the recorder's tank rows (`tanks_at`), each tank named by
its spawn pose, over its drive from its first command: the share of its ticks *away*, *held* and
*working*. Away runs from the tick the shuttle lost the hull (the row's `lost`: it receded from
its return outside its reach, `harness::Leg::Lost`) to the drive's end, the shuttle holding it
there; the shuttle decides it, and the reader only reports it. Held is a stillness (the row's
`still_ticks`: no visible move at the hull's extent) of `HOLD_S` or more; a shuttle always asks
its hull to move. Working is neither, so a hull that moves
visibly but barely advances works: its *pace* carries that, with no threshold. Pace is the hull's
travel along its leg (forward on an outward leg, backward on a return), a tick's travel against
the leg counting none, over what the shuttle's `hold_m_s` covers in the drive's whole time from
the first command, turn-backs included; a hull spinning its belts in place reads 0. Pace compares
tanks and trajectories on one workload, not a hull against 1: a reverse gear may not reach the
held speed. A reach turn's overrun and a heap's push back advance nothing; a turn back is time a
heap took from the legs. Also its legs (runs of one throttle sign), turn-backs (runs of
steer, which a shuttle demands only to turn a hull back onto its line), path and deepest distance
from its origin. Only a shuttle asks its tanks to move throughout, so other drives get no states.

VALID means the run measured the workload it names: every tick holds the clients' and the scripted
tanks, every stats period of the observation shows every client connected and sending, the tick
rows are unbroken, every tank sent into a construction touched it, the named constructions lost
chunks when the workload breaks them and none when it does not, and no shuttle lost its tank, which
names the tank and the tick. A slow server is a result, not an invalid run.
"""

from __future__ import annotations

import argparse
import base64
import json
import math
import gzip
import itertools
import statistics
import re
import shlex
import subprocess
import sys
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
import ground  # noqa: E402
from collapse import ENDPOINT, client_tank, local_env, percentile, port_free, ram_parts, read_tick_samples  # noqa: E402

# The owner's mean-tick target as a share of the tick budget (the tick target the hosted server is
# held to: mean at or under about 60 % of budget).
MEAN_TARGET_SHARE = 0.6
# Resolution: wall seconds a local rehearsal allows from server start to the recorder's first row.
LOCAL_ADMISSION_S = 90
# Resolution: the server's stats period, s (`OVERMATCH_SERVER_STATS_S`): one line per period.
STATS_PERIOD_S = 1
PORT = ENDPOINT[1]
# Resolution: the shortest stillness, s, that reads as held (the K0 reader's hold), longer than a
# leg's reversal stands a hull still: the stillness a reversal asks for is the transmission's
# stop-to-reverse pause (`assets/driving/actuation.ron`, `reversal_hold_s`, 0.5 s), and no tank,
# at a reversal or anywhere else, stood still longer than 0.875 s over three local E3 drives
# (MEASURED, `.agents/scratch/e3-ruler-2026-12-04.md`).
HOLD_S = 3.0
NUMBER = r"([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)"
# The drives a workload may name, as the server's script writes them, and how far each takes a tank
# from where it stands, m, by its numbers and the seconds observed.
SHUTTLE = rf"Shuttle\(reach_m: {NUMBER}, hold_m_s: {NUMBER}\)"
DRIVES = {
    SHUTTLE: lambda observe_s, reach_m, hold_m_s: reach_m,
    rf"Park\(throttle_s: {NUMBER}, hold_m_s: Hold\({NUMBER}\)\)": lambda observe_s, throttle_s, hold_m_s: throttle_s * hold_m_s,
    rf"Ram\(hold_m_s: Hold\({NUMBER}\)\)": lambda observe_s, hold_m_s: observe_s * hold_m_s,
}
# Resolution: every turret sweeps as a player's scanning with the mouse does, so its bearing is worked.
AIM = "Sweep(radius_m: 800, rate_rad_s: 1.28)"
# Resolution: past any observation, on the recorder's clock.
NEVER_S = 1.0e6

# The report's rows, by the stage names `collapse.ram_parts` yields (src/net/server_stats.rs owns
# their meaning). Contact solve is avian's step with its contact readout and island sleep; the
# work-budget seam is the contact law that prices pressed cells and frees what gave
# (`construction::breakage::bounded`); breakage is intake, the owner laws, refit and the ledger
# diff; the landing law is the landing crumble.
GROUPS = {
    "contact solve": ("physics_step", "contacts", "sleep"),
    "work-budget seam": ("bound", "release"),
    "breakage": ("intake", "structure", "refit", "publish"),
    "debris landing law": ("crumble",),
}


class Invalid(Exception):
    """The workload file, the log or the run is not what the instrument reads; one cause."""


class Incomplete(Invalid):
    """The log does not yet hold the whole observation."""


def load(path: Path) -> dict:
    """The workload a file states, stood on the played map (`placed`)."""
    try:
        return placed(checked(json.loads(path.read_text()), path), ground.played())
    except (OSError, ValueError) as error:
        raise Invalid(f"{path}: {error}") from error


def checked(words: object, path: object) -> dict:
    """A workload file's words, refused naming `path` unless each reads."""
    fields = {"what": str, "clients": int, "tanks": list, "drive": str, "fells": list, "nudges_m": list, "observe_s": int}
    if not isinstance(words, dict) or words.keys() != fields.keys():
        raise Invalid(f"{path}: wants exactly the fields {sorted(fields)}")
    for name, kind in fields.items():
        if type(words[name]) is not kind:
            raise Invalid(f"{path}: `{name}` is not {kind}")
    for group in words["tanks"]:
        into = isinstance(group, dict) and group.keys() | {"side_m"} == {"kind", "count", "run_up_m", "heading_deg", "side_m"}
        if into:
            reads = (isinstance(group["kind"], str) and ground.whole(group["count"])
                     and all(ground.number(group.get(name, 0)) for name in ("run_up_m", "heading_deg", "side_m"))
                     and group["run_up_m"] > 0)
        else:
            reads = isinstance(group, dict) and group.keys() == {"open"} and ground.whole(group["open"])
        if not reads:
            raise Invalid(f"{path}: `tanks` wants groups {{kind, count, run_up_m, heading_deg}}, with a side_m or without, "
                          f"or {{open: count}}; got {json.dumps(group)}")
    if words["clients"] < 1 or words["observe_s"] < 10 or in_play(words) < words["clients"]:
        raise Invalid(f"{path}: wants a client, a tank for each, and 10 s or more observed")
    if not any(re.fullmatch(drive, words["drive"]) for drive in DRIVES):
        raise Invalid(f"{path}: `drive` wants a Shuttle(reach_m, hold_m_s), a Park(throttle_s, hold_m_s: Hold(_)) or a "
                      f"Ram(hold_m_s: Hold(_)), its numbers in that order; got {words['drive']}")
    nudges = words["nudges_m"]
    offset = lambda nudge: isinstance(nudge, list) and len(nudge) == 2 and all(map(ground.number, nudge))  # noqa: E731
    if (not nudges or not all(map(offset, nudges)) or nudges[0] != [0, 0]
            or len({tuple(nudge) for nudge in nudges}) != len(nudges)):
        raise Invalid(f"{path}: `nudges_m` wants distinct offsets [x, z], m, the first [0, 0]")
    return words


def in_play(words: dict) -> int:
    return sum(group.get("open") or group["count"] for group in words["tanks"])


def placed(words: dict, land: ground.Map) -> dict:
    """The words as a run on `land`: its `bots`, the server's script, the recorder's `events`, whether
    they or the tanks fell anything, each tank's point (`spawn_at_m`) and the house it is sent `into`, if
    any, a shuttle's held speed (none for another drive), and the map's files with the houses it brings."""
    stage, starts = ground.Stage(land), []
    drives_m, hold = next((far(words["observe_s"], *map(float, found.groups())), found[2] if drive is SHUTTLE else None)
                          for drive, far in DRIVES.items() if (found := re.fullmatch(drive, words["drive"])))
    for group in words["tanks"]:
        starts += (stage.tanks(group["open"], drives_m) if "open" in group else
                   stage.tanks_into(group["kind"], group["count"], group["run_up_m"], group["heading_deg"],
                                    group.get("side_m", 0.0), drives_m))
    events = stage.fells(words["fells"])
    met = [start.target for start in starts if start.target]
    if met or not events:
        events.append({"at_s": NEVER_S, "instances": met or [stage.bystander()]})
    poses = ", ".join(start.pose() for start in starts)
    return {**{name: words[name] for name in ("what", "clients", "nudges_m", "observe_s")},
            "bots": len(starts) - words["clients"], "events": events,
            "server_script": f"(server_drives: true, drive: {words['drive']}, aim: {AIM}, spawn_poses: [{poses}])",
            "expect_falls": bool(met) or any(event["at_s"] < words["observe_s"] for event in events),
            "spawn_at_m": [(start.x, start.z) for start in starts], "into": [start.target for start in starts],
            "hold_m_s": hold and float(hold),
            "map": land.name, "map_files": stage.files()}


def trajectory(workload: dict, k: int) -> dict:
    """The workload's trajectory `k`: its server script with every spawn nudged by `nudges_m[k]`,
    and `trajectory`. The server refuses a nudge a player could see."""
    if not 0 <= k < len(workload["nudges_m"]):
        raise Invalid(f"trajectory {k}: the workload has {len(workload['nudges_m'])}")
    script = workload["server_script"]
    if k:
        x, z = workload["nudges_m"][k]
        script = f"{script.rstrip().removesuffix(')')}, spawn_nudge_m: ({x}, {z}))"
    return workload | {"server_script": script, "trajectory": k}


def trajectories(name: str, workload: dict) -> list[tuple[str, dict]]:
    """Every trajectory of a workload named `name`, each with its name: trajectory 0 `name`, and
    K > 0 `<name>-t<K>`."""
    return [(f"{name}-t{k}" if k else name, trajectory(workload, k)) for k in range(len(workload["nudges_m"]))]


def tanks(workload: dict) -> int:
    """The tanks in play: every client's and every scripted bot's."""
    return workload["clients"] + workload["bots"]


def recipe(workload: dict) -> dict:
    return {"tanks": tanks(workload), "events": workload["events"]}


def targets(workload: dict) -> list[str]:
    return [name for event in workload["events"] for name in event["instances"]]


def client_scripts(workload: dict, slack_s: float) -> list[str]:
    """Each client's script, long enough to outlast the observation by `slack_s`."""
    duration_s = workload["observe_s"] + slack_s
    return [f'(tank: "{client_tank(k)}", duration_s: {duration_s}, drive: Idle)'
            for k in range(workload["clients"])]


def server_levers(workload: dict, script_path: str) -> dict[str, str]:
    """The server's levers for the workload, beside its bind address; `script_path` is where the
    runner put `server_script`."""
    return {"OVERMATCH_LOADTEST": json.dumps(recipe(workload), separators=(",", ":")),
            "OVERMATCH_BOT": str(workload["bots"]), "OVERMATCH_SERVER_STATS_S": str(STATS_PERIOD_S),
            "OVERMATCH_HARNESS": script_path}


def shell_assignments(levers: dict[str, str]) -> str:
    return "".join(f"{key}={shlex.quote(value)}\n" for key, value in levers.items())


def b64(text: str) -> str:
    return base64.b64encode(text.encode()).decode()


# ------------------------------------------------------------------------------------- reading


# A journal line's kernel-time stamp (`journalctl -o short-monotonic`); a plain log has none.
STAMP = re.compile(r"^\[\s*(\d+\.\d+)\]\s")


def stats_rows(text: str) -> list[tuple[float | None, dict]]:
    """Every `server_stats` object of a server log or journal, in order, with its line's stamp. A
    last line without its newline is still being written, and is left for the next read."""
    rows = []
    for number, line in enumerate(text.split("\n")[:-1], 1):
        at = line.find("server_stats {")
        if at < 0:
            continue
        stamp = STAMP.match(line)
        try:
            rows.append((float(stamp.group(1)) if stamp else None, json.loads(line[at + len("server_stats "):])))
        except ValueError as error:
            raise Invalid(f"line {number}: a server_stats record that is not JSON ({error}); "
                          "was the line cut by the journal's line limit?") from error
    return rows


def summary(values: list[float]) -> dict:
    ordered = sorted(values)
    return {"n": len(ordered), "mean": statistics.fmean(ordered), "p50": percentile(ordered, 0.5),
            "p95": percentile(ordered, 0.95), "p99": percentile(ordered, 0.99), "max": ordered[-1]}


def grouped(parts: dict[str, float]) -> dict[str, float]:
    """The stage times under the report's rows; a stage no group names keeps its own name."""
    named = {stage: group for group, stages in GROUPS.items() for stage in stages}
    out = {group: 0.0 for group in GROUPS}
    for stage, us in parts.items():
        key = named.get(stage, stage)
        out[key] = out.get(key, 0.0) + us
    return out


def mean_parts(ticks: list[dict]) -> dict[str, float]:
    total: dict[str, float] = {}
    for tick in ticks:
        for stage, us in ram_parts(tick).items():
            total[stage] = total.get(stage, 0.0) + us
    return {stage: us / len(ticks) for stage, us in total.items()}


def longest_run(flags: list[bool]) -> int:
    return max((n for late, n in runs(flags) if late), default=0)


def runs(values: list) -> list[tuple[object, int]]:
    """Each unbroken run of equal values, and its length."""
    return [(value, len(list(run))) for value, run in itertools.groupby(values)]


def tanks_by_pose(ticks: list[dict], workload: dict) -> list[list[tuple[int, dict]]]:
    """Each tank's rows with their ticks, in spawn-pose order: a tank is the pose's nearest which it
    first stood. Raises `Invalid` where the tick rows carry no tank rows, or not one tank a pose."""
    poses, series = workload["spawn_at_m"], {}
    for tick in ticks:
        if "tanks_at" not in tick or any(not {"lost", "touches"} <= row.keys() for row in tick["tanks_at"]):
            raise Invalid("the tick rows carry no tank rows with `lost` and `touches` (`tanks_at`): a build "
                          "from before them")
        for row in tick["tanks_at"]:
            series.setdefault(row["combatant"], []).append((tick["tick"], row))
    placed = [(min(range(len(poses)), key=lambda k: math.dist(poses[k], (rows[0][1]["at_m"][0], rows[0][1]["at_m"][2]))), rows)
              for rows in series.values()]
    if sorted(pose for pose, _ in placed) != list(range(len(poses))):
        raise Invalid(f"the tanks stood at spawn poses {sorted(pose for pose, _ in placed)}, not one at each")
    return [rows for _, rows in sorted(placed, key=lambda each: each[0])]


def arrivals(driven: list[list[tuple[int, dict]]], workload: dict) -> list[dict]:
    """For each tank sent into a construction, in spawn-pose order, the first tick on which it touched
    it; none if it never did (ITS CONSTRUCTION in the module doc)."""
    return [{"pose": pose, "into": into, "touched_at": next((tick for tick, row in rows if into in row["touches"]), None)}
            for pose, (into, rows) in enumerate(zip(workload["into"], driven)) if into]


def after_falls(ticks: list[dict], series: list[dict]) -> dict | None:
    """AFTER THE LAST FALL in the module doc; none where nothing fell, or something did to the end."""
    fallen = [sum(target["falls"] for target in point["targets"].values()) for point in series]
    if not fallen or not fallen[-1]:
        return None
    from_s = series[fallen.index(fallen[-1])]["at_s"]
    rest = [tick for tick in ticks if tick["elapsed_s"] > from_s]
    return {"from_s": from_s, "ticks": len(rest), "mean_us": statistics.fmean(tick["tick_us"] for tick in rest),
            "awake": [rest[0]["awake"], rest[-1]["awake"]]} if rest else None


def shuttle_tanks(driven: list[list[tuple[int, dict]]], dt: float, hold: float) -> list[dict]:
    """Each tank's states over its drive, in spawn-pose order (TANK STATES in the module doc), under a
    shuttle that holds `hold` m/s. Raises `Invalid` where a tank is never driven."""
    readings = []
    for pose, rows in enumerate(driven):
        first = next((i for i, (_, row) in enumerate(rows) if any(row["drive"])), None)
        if not first:
            raise Invalid(f"the tank from spawn pose {pose} was never driven, or driven on the recorder's first tick")
        # From where it stood when the drive first asked it to move.
        places = [row["at_m"] for _, row in rows[first - 1:]]
        span = [row for _, row in rows[first:]]
        left = next((j for j, row in enumerate(span) if row["lost"]), len(span))
        held = [flag and n * dt >= HOLD_S for flag, n in runs([row["still_ticks"] > 0 for row in span]) for _ in range(n)]
        states = ["away" if j >= left else "held" if h else "working" for j, h in enumerate(held)]
        # Each tick's leg, the sign of the last throttle set: a held speed's throttle falls to zero
        # at speed and a turn back's is zero, and neither ends the leg.
        legs = list(itertools.accumulate((row["drive"][0] for row in span),
                                         lambda leg, throttle: math.copysign(1, throttle) if throttle else leg,
                                         initial=0.0))[1:]
        readings.append({
            "pose": pose, "combatant": rows[0][1]["combatant"],
            **{f"{state}_pct": 100 * states.count(state) / len(states) for state in ("held", "working", "away")},
            "pace": sum(max(0.0, leg * row["forward_m_s"]) for leg, row in zip(legs, span)) / (hold * len(span)),
            "legs": len(runs([leg for leg in legs if leg])),
            "turn_backs": sum(1 for steering, _ in runs([row["drive"][1] != 0 for row in span]) if steering),
            "driven_m": sum(math.dist(a, b) for a, b in zip(places, places[1:])),
            "deepest_m": max(math.dist(place, places[0]) for place in places),
            "away_at": None if left == len(span) else {"tick": rows[first + left][0], "after_first_command_s": left * dt},
        })
    return readings


def analyse(text: str, workload: dict) -> dict:
    """The workload's readings from its server's log. Raises `Invalid` where the log does not read
    as a drive of the workload: no whole observation (`Incomplete`), another recipe, broken tick
    rows or none for the tanks, tanks not one at each spawn pose, or a shuttle's tank never driven.
    `valid` and `invalid` say whether the run measured its workload."""
    observe_s, wanted = workload["observe_s"], recipe(workload)
    stamped = [(stamp, row) for stamp, row in stats_rows(text) if "loadtest" in row]
    if not stamped:
        raise Incomplete("no server_stats line carries a loadtest: was OVERMATCH_LOADTEST set?")
    if any(row["loadtest"]["recipe"] != wanted for _, row in stamped):
        raise Invalid("the server ran another loadtest recipe than the workload's")
    stamped = [(stamp, row) for stamp, row in stamped if row["loadtest"]["elapsed_s"] is not None]
    running = [row for _, row in stamped]
    if not running or running[-1]["loadtest"]["elapsed_s"] < observe_s:
        raise Incomplete(f"the recorder reached {running[-1]['loadtest']['elapsed_s'] if running else 0:.1f} s of "
                         f"the {observe_s} s observation")
    try:
        digest = ground.digest(text)
    except ValueError as error:
        raise Invalid(str(error)) from error
    try:
        all_ticks, all_sends = read_tick_samples([row["loadtest"] for row in running], None)
    except (RuntimeError, ValueError, KeyError) as error:
        raise Invalid(f"the tick rows are not an unbroken capture: {error}") from error
    ticks = [tick for tick in all_ticks if tick["elapsed_s"] <= observe_s]
    last = ticks[-1]["tick"]
    sends = [send["us"] for send in all_sends if send["tick"] <= last]
    # A stats line belongs to the observation when its whole period lies inside it.
    inside = [(stamp, row) for stamp, row in stamped
              if row["loadtest"]["window_start_s"] >= 0 and row["loadtest"]["elapsed_s"] <= observe_s]
    lines = [row for _, row in inside]
    # The observation on the machine's own clock, where the log is a journal: its sampler's span.
    span = None
    if inside and inside[0][0] is not None:
        span = [inside[0][0] - inside[0][1]["period_s"], inside[-1][0]]
    budget_us = ticks[0]["dt_s"] * 1e6
    late = [tick for tick in ticks if is_late(tick)]
    wall_s = ticks[-1]["elapsed_s"] - ticks[0]["elapsed_s"]

    series = []
    for row in lines:
        load = row["loadtest"]
        series.append({
            "at_s": load["elapsed_s"], "tick_hz": row["tick_hz"], "overruns": row["overruns"],
            "cpu_pct": row["cpu_pct"], "clients": row["clients"],
            "live": row["debris"]["live"], "sleeping": row["debris"]["sleeping"], "frozen": row["debris"]["frozen"],
            "targets": {t["id"]: {key: t[key] for key in ("falls", "awake", "sleeping", "frozen")}
                        for t in load["targets"]},
            "links": {link["link"]: link["bytes_per_s"] for link in row["send_clients"]},
        })
    links: dict[str, list[float]] = {}
    for point in series:
        for link, rate in point["links"].items():
            links.setdefault(link, []).append(rate)

    invalid = []
    population = sorted({tick["tanks"] for tick in ticks})
    if population != [tanks(workload)]:
        invalid.append(f"the tanks in play were {population}, not {tanks(workload)} throughout")
    if any(point["clients"] != workload["clients"] or len(point["links"]) != workload["clients"]
           for point in series):
        invalid.append("a stats period without every client connected and sending")
    if any(len(rates) != len(series) for rates in links.values()):
        invalid.append("a link absent from a stats period")
    # A period closes at the first frame at or after its length (`server_stats::Period`), so it
    # overruns by at most the gap of the frame that closes it, and distinct periods close on
    # distinct frames: n periods overrun by at most the n longest tick-to-tick gaps together. The
    # observation's first whole period can open up to one period after the observation does.
    gaps = sorted([ticks[0]["dt_s"]] + [b["elapsed_s"] - a["elapsed_s"] for a, b in zip(ticks, ticks[1:])],
                  reverse=True)
    fit, spanned = 0, 0.0
    for gap in gaps:
        if spanned + STATS_PERIOD_S + gap > observe_s:
            break
        fit, spanned = fit + 1, spanned + STATS_PERIOD_S + gap
    least = fit - 1
    if len(series) < least:
        invalid.append(f"{len(series)} whole stats periods in a {observe_s} s observation, under {least}")
    driven = tanks_by_pose(ticks, workload)
    arrived = arrivals(driven, workload)
    missed = [tank for tank in arrived if tank["touched_at"] is None]
    for tank in missed:
        invalid.append(f"the tank from spawn pose {tank['pose']} never touched {tank['into']}")
    falls = {name: series[-1]["targets"][name]["falls"] for name in targets(workload)} if series else {}
    met = falls.keys() - {tank["into"] for tank in missed}
    if workload["expect_falls"] and not all(falls[name] for name in met):
        invalid.append(f"a named construction lost no chunk: {falls}")
    if not workload["expect_falls"] and any(falls.values()):
        invalid.append(f"a construction the workload leaves alone lost chunks: {falls}")
    active = {name: [p["at_s"] for p in series if p["targets"][name]["awake"]] for name in targets(workload)}
    states = None if workload["hold_m_s"] is None else shuttle_tanks(driven, ticks[0]["dt_s"], workload["hold_m_s"])
    for tank in states or []:
        if away := tank["away_at"]:
            invalid.append(f"the shuttle lost the tank from spawn pose {tank['pose']} at recorder tick {away['tick']}, "
                           f"{away['after_first_command_s']:.2f} s after its first command")

    return {
        "what": workload["what"], "trajectory": workload["trajectory"], "map": workload["map"], "map_digest": digest,
        "valid": not invalid, "invalid": invalid,
        "tanks": tanks(workload), "tanks_in_play": [population[0], population[-1]],
        "clients": workload["clients"], "bots": workload["bots"], "span_kernel_s": span,
        "observe_s": observe_s, "ticks": len(ticks), "tick_hz": (len(ticks) - 1) / wall_s,
        "budget_us": budget_us, "mean_target_us": MEAN_TARGET_SHARE * budget_us,
        "tick_us": summary([tick["tick_us"] for tick in ticks]),
        "over_budget": {"ticks": len(late), "share_pct": 100 * len(late) / len(ticks),
                        "longest_run": longest_run([is_late(tick) for tick in ticks])},
        "mean_parts_us": mean_parts(ticks),
        "over_budget_parts_us": mean_parts(late) if late else {},
        "over_budget_largest": largest_counts(late),
        "send_us": summary(sends) if sends else None,
        "cpu_pct": summary([point["cpu_pct"] for point in series]) if series else None,
        "loose": {"peak_awake": max(tick["awake"] for tick in ticks),
                  "peak": max((p["live"] + p["frozen"] for p in series), default=0),
                  "end": {key: series[-1][key] for key in ("live", "sleeping", "frozen")} if series else {}},
        "falls": falls,
        "arrivals": arrived,
        "after_falls": after_falls(ticks, series),
        "awake_s": {name: [at[0], at[-1]] if at else None for name, at in active.items()},
        "link_bytes_per_s": {link: {"mean": statistics.fmean(rates), "max": max(rates)}
                             for link, rates in links.items()},
        "tanks_driven": states,
        "series": series,
    }


def largest_counts(late: list[dict]) -> dict[str, int]:
    """Over the over-budget ticks, how many each report row was the largest share of."""
    counts: dict[str, int] = {}
    for tick in late:
        rows = grouped(ram_parts(tick))
        top = max(rows, key=rows.get)
        counts[top] = counts.get(top, 0) + 1
    return dict(sorted(counts.items(), key=lambda item: -item[1]))


# Each tank reading `shuttle_tanks` gives (TANK STATES in the module doc): its label and format.
TANK_COLUMNS = {"held_pct": ("held %", ".1f"), "working_pct": ("working %", ".1f"), "away_pct": ("away %", ".1f"),
                "pace": ("pace", ".2f"), "legs": ("legs", "d"), "turn_backs": ("turn-backs", "d"), "driven_m": ("driven m", ".0f"),
                "deepest_m": ("deepest m from origin", ".2f")}


def render(result: dict, cores: dict | None = None) -> str:
    """The run's readings as text. `cores` is the priced run's per-CPU busy share, from the
    machine's sampler; a rehearsal has none."""
    ms = lambda us: f"{us / 1e3:.2f}"  # noqa: E731
    tick, over, budget = result["tick_us"], result["over_budget"], result["budget_us"]
    lines = [
        f"workload: {result['what']}; trajectory {result['trajectory']}",
        f"map: {result['map']} with the workload's houses, digest {result['map_digest']}; the price holds for it alone",
        f"{'VALID' if result['valid'] else 'INVALID: ' + '; '.join(result['invalid'])}; {result['clients']} clients "
        f"and {result['bots']} scripted server tanks ({result['tanks_in_play'][0]} to {result['tanks_in_play'][1]} "
        "tanks in play); "
        f"{result['ticks']} ticks over {result['observe_s']} s at {result['tick_hz']:.2f} Hz",
        f"tick ms, MEASURED: mean {ms(tick['mean'])} (target {ms(result['mean_target_us'])}), p50 {ms(tick['p50'])}, "
        f"p95 {ms(tick['p95'])}, p99 {ms(tick['p99'])}, max {ms(tick['max'])}; budget {ms(budget)}",
        f"over budget, MEASURED: {over['ticks']} ticks ({over['share_pct']:.2f} %), longest unbroken run "
        f"{over['longest_run']} ticks",
    ]
    mean, late = grouped(result["mean_parts_us"]), grouped(result["over_budget_parts_us"])
    lines.append("stage, mean ms per tick (share of the mean tick) | over the over-budget ticks | "
                 "over-budget ticks it led:")
    for name in sorted(mean, key=mean.get, reverse=True):
        row = f"  {name:22} {ms(mean[name]):>7} ({100 * mean[name] / tick['mean']:5.1f} %)"
        if over["ticks"]:
            row += f" | {ms(late.get(name, 0.0)):>7} | {result['over_budget_largest'].get(name, 0)}"
        lines.append(row)
    if result["send_us"]:
        send = result["send_us"]
        lines.append(f"replication send, outside the tick, ms per replicating frame, MEASURED: mean {ms(send['mean'])}, "
                     f"p95 {ms(send['p95'])}, max {ms(send['max'])}")
    if result["cpu_pct"]:
        cpu = result["cpu_pct"]
        lines.append(f"server process CPU, % of one core per stats period, MEASURED: mean {cpu['mean']:.0f}, "
                     f"p95 {cpu['p95']:.0f}, max {cpu['max']:.0f}")
    if cores:
        lines.append("machine CPUs busy over the observation, %, MEASURED: " +
                     ", ".join(f"{name} {busy:.0f}" for name, busy in cores["busy_pct"].items()) +
                     f"; steal {cores['steal_pct']:.2f}")
    loose = result["loose"]
    lines.append(f"loose pieces, MEASURED: peak {loose['peak_awake']} awake in one tick; peak {loose['peak']} "
                 f"live and frozen at a stats line; at the end {json.dumps(loose['end'])} (live: the bodies the "
                 "solver holds, the sleeping among them; frozen: static until touched)")
    lines.append(f"chunks fallen per construction at the end: {json.dumps(result['falls'])}; seconds with awake "
                 f"pieces [first, last]: {json.dumps(result['awake_s'])}")
    for tank in result["arrivals"]:
        reached = "never touched it" if tank["touched_at"] is None else f"touched it at tick {tank['touched_at']}"
        lines.append(f"  spawn pose {tank['pose']} into {tank['into']}: {reached}")
    if rest := result["after_falls"]:
        lines.append(f"after the last fall, from {rest['from_s']:.0f} s, {rest['ticks']} ticks, MEASURED: mean {ms(rest['mean_us'])} ms; "
                     f"pieces awake {rest['awake'][0]} at its start, {rest['awake'][1]} at its end")
    lines.append("bytes queued per link, kB/s, MEASURED per stats period (mean, max): " +
                 ", ".join(f"{link} {rate['mean'] / 1e3:.1f}, {rate['max'] / 1e3:.1f}"
                           for link, rate in result["link_bytes_per_s"].items()))
    if result["tanks_driven"] is None:
        lines.append("tank states: none; only a shuttle asks its tanks to move throughout")
    else:
        lines.append("tank states over each tank's drive, MEASURED:")
        lines += [f"  spawn pose {tank['pose']}: " + ", ".join(
            f"{head} {format(tank[name], spec)}" for name, (head, spec) in TANK_COLUMNS.items())
            for tank in result["tanks_driven"]]
    return "\n".join(lines)


def spread(results: list[dict]) -> str:
    """Shuttle drives of one workload, one per trajectory, side by side: each tank's states per
    drive, then each tank's least and most across them."""
    if len({result["what"] for result in results}) != 1 or any(r["tanks_driven"] is None for r in results):
        raise Invalid("spread reads shuttle drives of one workload")
    if len({result["map_digest"] for result in results}) != 1:
        raise Invalid("these drives were taken on different maps")
    lines = ["| trajectory | spawn pose | " + " | ".join(head for head, _ in TANK_COLUMNS.values()) + " | run |",
             "|---|---|" + "---|" * len(TANK_COLUMNS) + "---|"]
    for result in results:
        run = "VALID" if result["valid"] else "INVALID: " + "; ".join(result["invalid"])
        lines += [f"| {result['trajectory']} | {tank['pose']} | "
                  + " | ".join(format(tank[name], spec) for name, (_, spec) in TANK_COLUMNS.items()) + f" | {run} |"
                  for tank in result["tanks_driven"]]
    lines += ["", "spread across the drives, least to most:"]
    for pose in sorted({tank["pose"] for result in results for tank in result["tanks_driven"]}):
        same = [tank for result in results for tank in result["tanks_driven"] if tank["pose"] == pose]
        lines.append(f"  spawn pose {pose}: " + ", ".join(
            f"{head} {format(min(t[name] for t in same), spec)} to {format(max(t[name] for t in same), spec)}"
            for name, (head, spec) in TANK_COLUMNS.items()))
    return "\n".join(lines)


# Session reading: the host pair is the independent unit, not each round on it.
T975 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
        11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093,
        20: 2.086, 21: 2.080, 22: 2.074, 23: 2.069, 24: 2.064, 25: 2.060,
        26: 2.056, 27: 2.052, 28: 2.048, 29: 2.045, 30: 2.042}
SOLVER = ("prepare_constraints_us", "warm_start_us", "solve_constraints_us", "relax_velocities_us",
          "apply_restitution_us", "store_impulses_us")

WORLD_FIELDS = ("awake", "constraints", "pairs", "points", "touching_pairs", "colors")


def world(tick):
    return tuple(tick[name] if name == "awake" else tick["avian"][name] for name in WORLD_FIELDS)


def is_late(tick):
    return tick["tick_us"] > tick["dt_s"] * 1e6


def brackets(tick):
    """Additive wall brackets from `collapse.ram_parts`, with nested Avian diagnostics.

    `tick`, `tick_cpu` and `avian.*` are totals or nested timers, never additive wall shares.
    """
    phases = {name.removesuffix("_us") for name in tick["phases_us"]}
    parts = {("phase." if name in phases else "stage.") + name: us for name, us in ram_parts(tick).items()}
    a = tick["avian"]
    for name, us in a.items():
        if name.endswith("_us"):
            parts["avian." + name.removesuffix("_us")] = us
    parts["avian.solver"] = sum(a[name] for name in SOLVER)
    parts["tick"] = tick["tick_us"]
    parts["tick_cpu"] = tick["tick_cpu_us"]
    return parts


def unit_prices(chosen: list[dict]) -> dict:
    """DERIVED cost per measured world quantity. A zero denominator has no unit price."""
    a = [t["avian"] for t in chosen]
    awake = sum(t["awake"] for t in chosen)
    constraints = sum(x["constraints"] for x in a)
    pairs = sum(x["pairs"] for x in a)
    standing = sum(t["contacts"]["kinds"]["piece_standing"]["points"] for t in chosen)
    return {
        "solver_us_per_constraint": sum(sum(x[name] for name in SOLVER) for x in a) / constraints if constraints else None,
        "narrow_us_per_pair": sum(x["narrow_phase_us"] for x in a) / pairs if pairs else None,
        "bound_us_per_standing_point": sum(t["bound_us"] for t in chosen) / standing if standing else None,
        "freeze_phases_us_per_awake": sum(t["phases_us"]["publication_ecs_us"] + t["phases_us"]["construction_ecs_us"]
                                         for t in chosen) / awake if awake else None,
        "step_phase_us_per_awake": sum(t["phases_us"]["physics_step_us"] for t in chosen) / awake if awake else None,
    }


def difference_interval(session_means: list[float]) -> dict:
    """Two-sided 95% Student t interval over independent host-session means.

    At or above 31 sessions, t(30) is a conservative bound, stated in the result.
    One session supplies no interval.
    """
    n = len(session_means)
    center = statistics.fmean(session_means)
    half = T975[min(n - 1, 30)] * statistics.stdev(session_means) / math.sqrt(n) if n > 1 else None
    return {"mean": center, "low": center - half if half is not None else None,
            "high": center + half if half is not None else None, "sessions": n,
            "unit": "host-session mean of paired round differences", "t_df": min(n - 1, 30) if n > 1 else None}


class SessionDrive:
    def __init__(self, folder: Path):
        self.folder = folder
        self.session = folder.parents[1].name
        try:
            self.read()
        except (OSError, ValueError, KeyError, TypeError, EOFError, zlib.error) as error:
            raise Invalid(f"{folder}: malformed session drive: {error}") from error

    def read(self):
        folder = self.folder
        self.result = json.loads((folder / "results.json").read_text())
        try:
            self.arm, self.round = self.result["arm"], self.result["round"]
        except KeyError as error:
            raise Invalid(f"{folder}: results.json needs recorded arm and round; names cannot establish pairing") from error
        if not isinstance(self.arm, str) or type(self.round) is not int or self.round < 1:
            raise Invalid(f"{folder}: arm must be a string and round a positive integer")
        fields = {"map_digest": str, "valid": bool, "invalid": list, "observe_s": (int, float), "tick_hz": (int, float)}
        if any(not isinstance(self.result[name], kind) for name, kind in fields.items()):
            raise Invalid(f"{folder}: results.json needs {', '.join(fields)} of their recorded types")
        with gzip.open(folder / "ticks.json.gz", "rt") as file:
            lines = json.load(file)
        self.ticks = [tick for line in lines for tick in line["ticks"]
                      if tick["elapsed_s"] <= self.result["observe_s"]]
        if not self.ticks or any(t["tick"] != i + 1 for i, t in enumerate(self.ticks)):
            raise Invalid(f"{folder}: tick rows must start at one and be unbroken")
        if len(self.ticks) < 2:
            raise Invalid(f"{folder}: two ticks are needed to measure tick_hz")
        self.key = (self.session, self.arm, self.round)


def price_ticks(ticks: list[dict], heavy_awake: int) -> dict:
    """Common-tick prices; heavy is world-defined, independent of any arm's timings."""
    late = [t for t in ticks if is_late(t)]
    sets = {"all": ticks, "loaded": [t for t in ticks if t["awake"] > 0],
            "heavy": [t for t in ticks if t["awake"] >= heavy_awake], "over_budget": late}
    out = {"ticks": len(ticks), "awake_mean": statistics.fmean(t["awake"] for t in ticks),
           "awake_peak": max(t["awake"] for t in ticks), "awake_end": ticks[-1]["awake"],
           "cpus": sum(t["tick_cpu_us"] for t in ticks) / sum(t["tick_us"] for t in ticks),
           "budget_us": ticks[0]["dt_s"] * 1e6,
           "tick_hz": (len(ticks) - 1) / (ticks[-1]["elapsed_s"] - ticks[0]["elapsed_s"]),
           "late_pct": 100 * len(late) / len(ticks), "sets": {k: len(v) for k, v in sets.items()},
           "over_budget_parts_us": mean_parts(late) if late else {}}
    for label, chosen in sets.items():
        if chosen:
            rows = [brackets(t) for t in chosen]
            out[label] = {name: statistics.fmean(row[name] for row in rows) for name in rows[0]}
            out[label + "_unit"] = unit_prices(chosen)
    if late:
        # The split read: counters explain late work; CPU brackets are nested diagnostics,
        # separate from the additive wall brackets above.
        out["over_budget_awake"] = statistics.fmean(t["awake"] for t in late)
        out["over_budget_world"] = {name: statistics.fmean(t["avian"][name] for t in late)
                                    for name, value in late[0]["avian"].items() if type(value) in (int, float) and not name.endswith("_us")}
        out["over_budget_cpu_us"] = {group: {name: statistics.fmean(t[field][name] for t in late) for name in late[0][field]}
                                      for group, field in (("phase", "phases_cpu_us"), ("stage", "stages_cpu_us"))}
        out["over_budget_collector_us"] = statistics.fmean(t["collector_us"] for t in late)
    return out


def read_session(hosted: Path, workload: str, pairs: list[tuple[str, str]], heavy_awake: int) -> dict:
    """Read kept drives, mark arm-world strays, then refuse different-world round joins."""
    runs = [SessionDrive(p.parent) for p in sorted(hosted.glob(f"*/{workload}/*/results.json"))]
    if not runs:
        raise Invalid(f"no session drives for {workload}")
    by_key = {}
    for run in runs:
        if run.key in by_key:
            raise Invalid(f"duplicate session/arm/round {run.key}; use a new session folder")
        by_key[run.key] = run
    for arm in {run.arm for run in runs}:
        if len({run.result["map_digest"] for run in runs if run.arm == arm}) != 1:
            raise Invalid(f"arm {arm}: its drives were taken on different maps")
    valid = [run for run in runs if run.result["valid"]]
    if not valid:
        raise Invalid("no valid drives to price")
    n = min(len(run.ticks) for run in valid)
    refused = {run.key: "; ".join(run.result["invalid"]) for run in runs if not run.result["valid"]}
    fingerprints = {r.key: tuple(world(t) for t in r.ticks[:n]) for r in runs}
    for arm in {r.arm for r in runs}:
        members = [r for r in runs if r.arm == arm and r.key not in refused]
        counts = {}
        for r in members:
            fp = fingerprints[r.key]
            counts[fp] = counts.get(fp, 0) + 1
        if not counts:
            continue
        modes = [fp for fp, count in counts.items() if count == max(counts.values())]
        for r in members:
            if len(modes) != 1 or fingerprints[r.key] != modes[0]:
                refused[r.key] = "WORLD DIFFERS from arm's common world (or common world is ambiguous); refused from pairing"
    table = {r.key: price_ticks(r.ticks[:n], heavy_awake) for r in runs}
    comparisons = []
    for x, y in pairs:
        left = {(r.session, r.round): r for r in runs if r.arm == x}
        right = {(r.session, r.round): r for r in runs if r.arm == y}
        if left.keys() != right.keys() or not left:
            raise Invalid(f"{x}:{y}: arms must have exactly the same recorded session/round keys")
        differences, excluded = {}, []
        for key, rx in left.items():
            ry = right[key]
            if rx.key in refused or ry.key in refused or fingerprints[rx.key] != fingerprints[ry.key]:
                excluded.append({"session": key[0], "round": key[1], "reason": "WORLD DIFFERS or invalid drive; refused"})
                continue
            a, b = table[rx.key], table[ry.key]
            metrics = {"late_pct": a["late_pct"] - b["late_pct"]}
            for label in ("all", "loaded", "heavy"):
                if label in a and label in b:
                    metrics.update({f"{label}.{name}": a[label][name] - b[label][name] for name in a[label]})
                    metrics.update({f"{label}_unit.{name}": value - b[label + "_unit"][name]
                                    for name, value in a[label + "_unit"].items()
                                    if value is not None and b[label + "_unit"][name] is not None})
            differences.setdefault(key[0], []).append(metrics)
        metrics = sorted(set.intersection(*(set(row) for rows in differences.values() for row in rows))) if differences else []
        comparisons.append({"pair": f"{x}:{y}", "excluded": excluded,
                            "paired_rounds": sum(map(len, differences.values())),
                            "differences": {
                                metric: difference_interval([statistics.fmean(row[metric] for row in rows) for rows in differences.values()])
                                for metric in metrics}})
    return {"workload": workload, "common_ticks": n, "heavy_awake_at_least": heavy_awake,
            "interval_basis": "95% Student t over host-session means; rounds on one host pair are not independent; df capped at 30 conservatively",
            "baseline": "baseline-subtracted unit prices omitted",
            "over_budget": "each drive's own late ticks: diagnostic split only, excluded from paired comparisons",
            "fingerprint": "per tick: " + ", ".join(WORLD_FIELDS),
            "refused": [{"key": list(k), "reason": v} for k, v in refused.items()],
            "drives": [{"key": list(k), "pairing_refused": k in refused,
                        "observation_tick_hz": by_key[k].result["tick_hz"], **v} for k, v in table.items()],
            "comparisons": comparisons}


def cmd_session_read(args) -> int:
    pairs = [tuple(pair.split(":")) for pair in args.pairs.split(",")]
    if any(len(pair) != 2 for pair in pairs) or args.heavy_awake < 1:
        raise Invalid("--pairs wants X:Y,... and --heavy-awake must be positive")
    result = read_session(args.hosted, args.workload, pairs, args.heavy_awake)
    text = json.dumps(result, indent=1)
    print(text)
    if args.json:
        args.json.write_text(text + "\n")
    return 1 if result["refused"] or any(c["excluded"] for c in result["comparisons"]) else 0


# --------------------------------------------------------------------------------------- local


def require_free_port():
    if not port_free():
        raise Invalid(f"UDP {PORT} is taken by another local run")


def cmd_local(args) -> int:
    workload = trajectory(load(args.workload), args.trajectory)
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    require_free_port()
    script = out / "server.harness.ron"
    script.write_text(workload["server_script"] + "\n")
    env = local_env(ground.staged(ground.played(), workload["map_files"], out / "game"))
    children, logs = [], []

    def spawn(binary: str, log_path: Path, extra: dict[str, str]):
        log = log_path.open("w")
        logs.append(log)
        children.append(subprocess.Popen([str(args.bin / binary)], cwd=ROOT, env=dict(env, **extra), stdout=log,
                                         stderr=subprocess.STDOUT))

    server_log = out / "server.log"
    try:
        spawn("overmatch-server", server_log,
              dict(server_levers(workload, str(script)), OVERMATCH_SERVER_BIND="127.0.0.1"))
        deadline = time.monotonic() + LOCAL_ADMISSION_S
        while "listening" not in server_log.read_text(errors="replace"):
            if children[0].poll() is not None or time.monotonic() > deadline:
                raise Invalid(f"the server did not listen; see {server_log}")
            time.sleep(0.2)
        for k, text in enumerate(client_scripts(workload, 2 * LOCAL_ADMISSION_S)):
            client_ron = out / f"client{k}.harness.ron"
            client_ron.write_text(text + "\n")
            spawn("overmatch", out / f"client{k}.log",
                  dict(OVERMATCH_WINDOW="headless", OVERMATCH_SERVER=f"127.0.0.1:{PORT}",
                       OVERMATCH_HARNESS=str(client_ron)))
        deadline = time.monotonic() + 2 * LOCAL_ADMISSION_S + workload["observe_s"]
        while True:
            if any(child.poll() is not None for child in children):
                raise Invalid(f"the server or a client ended before the observation did; logs under {out}")
            if time.monotonic() > deadline:
                raise Invalid(f"no complete observation by the wall deadline; logs under {out}")
            try:
                result = analyse(server_log.read_text(errors="replace"), workload)
                break
            except Incomplete:
                time.sleep(2)
    finally:
        for child in reversed(children):
            if child.poll() is None:
                child.kill()
            child.wait()
        for log in logs:
            log.close()
    (out / "result.json").write_text(json.dumps(result, indent=1) + "\n")
    print("REHEARSAL on this machine: it proves the workload runs and records; it prices nothing.")
    print(render(result))
    return 0 if result["valid"] else 1


def cmd_read(args) -> int:
    result = analyse(args.log.read_text(errors="replace"), trajectory(load(args.workload), args.trajectory))
    print(render(result))
    return 0 if result["valid"] else 1


def cmd_spread(args) -> int:
    keys = ("what", "trajectory", "map_digest", "valid", "invalid", "tanks_driven")
    results = []
    for path in args.results:
        try:
            result = json.loads(path.read_text())
            results.append({key: result[key] for key in keys})
            if not all(tank.keys() >= {"pose", *TANK_COLUMNS} for tank in result["tanks_driven"]):
                raise ValueError("a tank without its states")
        except (OSError, ValueError, TypeError, KeyError) as error:
            raise Invalid(f"{path}: not a drive result with tank states ({error!r})") from error
    print(spread(results))
    return 0 if all(result["valid"] for result in results) else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    binary = dict(type=Path, default=ROOT / "target/debug", help="built binaries (default target/debug)")
    trajectory_k = dict(type=int, default=0, help="which of the workload's `nudges_m` (default 0, unnudged)")
    local = sub.add_parser("local", help="rehearse one workload on this machine")
    local.add_argument("workload", type=Path)
    local.add_argument("--out", type=Path, required=True)
    local.add_argument("--bin", **binary)
    local.add_argument("--trajectory", **trajectory_k)
    read = sub.add_parser("read", help="read one workload's kept server log")
    read.add_argument("workload", type=Path)
    read.add_argument("log", type=Path)
    read.add_argument("--trajectory", **trajectory_k)
    spread_ = sub.add_parser("spread", help="shuttle drives' tank states side by side, one per trajectory")
    spread_.add_argument("results", type=Path, nargs="+", help="each drive's result.json or results.json")
    session = sub.add_parser("session-read", help="pair kept session drives by round, with intervals over host-session means")
    session.add_argument("hosted", type=Path)
    session.add_argument("workload")
    session.add_argument("--pairs", required=True, help="X:Y,... differences X minus Y")
    session.add_argument("--heavy-awake", type=int, required=True, help="minimum awake pieces defining heavy ticks")
    session.add_argument("--json", type=Path)
    args = parser.parse_args(argv)
    try:
        return {"local": cmd_local, "read": cmd_read, "spread": cmd_spread,
                "session-read": cmd_session_read}[args.cmd](args)
    except (Invalid, OSError, ValueError, KeyError) as error:
        print(f"drive_price: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
