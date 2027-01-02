#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""What each landing on main costs, and in which code: the measuring, the history and its page.

    scripts/perf/landings.py open                       # fetch the history and open its page
    scripts/perf/landings.py bases server               # what each scene is measured against: SHA=SCENE,SCENE
    scripts/perf/landings.py measure server HEAD BASE=SCENE,SCENE ... --out DIR
    scripts/perf/landings.py publish DIR/SCENE.json ... # into the history, and its page

`.github/workflows/perf.yml` runs the last three after a push to main. HEAD and BASE are directories named by their
commits, each with the commit's `tree` and its programs in `bins`; a change is measured before it lands in the same way.
Both run in turns on one machine, so the machine cancels out of their difference: hosted machines differ from run to run
by more than any landing does. Each runs its own tree's assets, on the workload of this tree.

SCENES (`SCENES`). Each has records of its own, and is measured against the landing it was last measured at. So
a landing it missed or failed at is held in its next difference, and a new one starts from the landing's parent. Where
only the head could run it, it starts anew there. The server has two CPUs of its own, the hosted allocation. Each round
drives another trajectory (`NUDGES`), since one trajectory's rubble says little of the next. The client draws hidden, at
the game's LOW preset, on the hosted Mac's shared graphics, whose speed drifts by half within minutes (MEASURED). So an
offline scene runs in both arms at once, one frozen while the other draws, `SLICE_S` each in turn. Every round starts
the programs again: two starts of one program differ by more than two stretches of one run (MEASURED).

NUMBERS, all MEASURED. Times of a tick or frame; CPU, of the whole process; the instructions it ran, where
the machine counts them; and counts of what there was to work on (`COUNTS`), the same on any machine. A
difference is the mean, over rounds, of the log ratio of two runs beside each other. A count's is plain, since it may be
zero, and between all runs of both landings, whichever records hold them (`counted`): a battle can go one way in every round
of a record and another way in the next (MEASURED: 142 and 371 contact points), so a landing's count, and its mark, may
change when the next one is measured against it. A standard error takes the spread between rounds from every record of the
number, since a few rounds alone state their own badly, wider while there are few records, or its own rounds' where that
is more. It is a change past `SURE` standard errors and `LEAST`.

CODE. The server's call chains are sampled in every round, and name the functions that the compiler put inside another
too: what it puts where changes with any edit. The client's are Bevy's spans, recorded in one run of their own, so
they have no standard error.

THE LINE chains those differences, so it moves by what landings changed and not by the machine. Where they
are noisy the chain would wander, so each run's own level holds it too, as loosely as machines differ
(`MACHINES`): the line is the least squares of both. A count is drawn as counted.

THE HISTORY is the branch `perf-history`, one commit that each run rewrites: `records/` is kept for ever,
`flames/` for the last `FLAMES` landings, and `index.html` is the page.
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import json
import math
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
import traceback
import webbrowser
from contextlib import contextmanager
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import collapse  # noqa: E402
import ground  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
BRANCH, BOT = "perf-history", "github-actions[bot]"
# Resolution: rounds of every scene, the arms' order turned round each time.
ROUNDS = 3
SURE, LEAST = 3.0, 0.01
FLAMES = 30
# How far two hosted machines of a kind stand apart, in logs (MEASURED: one client scene drew at 41 and at 69 ms a frame).
MACHINES = 0.3
# Resolution: samples a second on each CPU, no multiple of the 32 Hz tick.
SAMPLE_HZ = 499
# Resolution: a flame graph's smallest part, as a share of its scene's whole.
LEAST_PART = 0.002

# Resolution: m; every spawn's offset in each round, far under what a player sees.
NUDGES = [[0, 0], [0.001, 0], [0, 0.001]]


class Scene(NamedTuple):
    """`workload` is a file of `scripts/aws/drive/`, and `drive` replaces its tanks' drive; without one, `TANKS` of the
    server's own bots fight, or the client is offline under `levers` and the capture plan `plan`. Its numbers
    are read from `start` to `end`, s from where the recorder starts."""
    what: str
    workload: str | None = None
    start: int = 0
    end: int = 60
    drive: str | None = None
    levers: dict[str, str] = {}
    plan: str | None = None


class Arm(NamedTuple):
    """One side of a difference: a commit, its tree and its programs."""
    sha: str
    tree: Path
    bins: Path


TANKS = 30
# The street's length from behind a tank at its end: the plan takes no frame, since its second never comes.
DOWN_THE_STREET = '(frames: (out: "frame.png", at: [1000000.0], camera: Follow(offset: (-0.7, 3.0, -12.0))))\n'

# A scene that older programs cannot run any more takes a new name.
SCENES = {"server": {
    "battle": Scene(f"Battle, {TANKS} tanks", start=5),
    "house": Scene("House and hall driven through", "house-and-hall"),
    "moving": Scene("30 tanks driving", "e4-shuttle-30", start=5),
    "rest": Scene("30 tanks at rest", "e4-shuttle-30", start=15, drive="Park(throttle_s: 2.0, hold_m_s: Hold(4.17))"),
}, "client": {
    "street": Scene("Village street", levers={"OVERMATCH_START": "-511,-95,3"}, plan=DOWN_THE_STREET),
    "battle": Scene(f"Battle, {TANKS} tanks", levers={"OVERMATCH_BATTLE": "1"}),
    "house": Scene("House driven through", "house-and-hall"),
}}
COUNTS = {"Awake pieces", "Contact points", "Bytes/s per client", "Draws", "Shadow draws", "Triangles", "Shadow triangles"}
# Resolution: s that each arm of an offline client scene draws at a time, how many times a round, and the s left out
# after each thaw, while the machine brings the client's memory back (MEASURED: frames of up to 2.4 s).
SLICE_S, SLICES, THAW_S = 7.0, 5, 2.0
# Resolution: s a client draws before its numbers count, past its warm-up's last pipeline; and s of its spans.
SETTLE_S, SPANS_S = 8.0, 40.0
# Resolution: s that a run waits at most for the machine to fall quiet, past the 4 min that one took (MEASURED).
QUIET_S = 900.0


# ------------------------------------------------------------------------------------ one run


def cpus() -> tuple[str, str]:
    """The server's two CPUs, the threads of one core where the machine shows them, and the others."""
    first = Path("/sys/devices/system/cpu/cpu0/topology/thread_siblings_list").read_text().strip()
    own = [int(n) for n in re.split(r"[,-]", first)]
    own = own if len(own) == 2 else [0, 1]
    return ",".join(map(str, own)), ",".join(str(n) for n in range(os.cpu_count()) if n not in own)


def wrapper(at: Path, script: str) -> Path:
    """A program that runs `script`, under the name a runner starts."""
    at.parent.mkdir(parents=True, exist_ok=True)
    at.write_text(f"#!/bin/sh\n{script}\n")
    at.chmod(0o755)
    return at


def quiet() -> None:
    """Waits until nothing else works here: after a build the hosted machine's own upkeep takes a whole CPU for minutes,
    and the rounds beside it read 40 % too high (MEASURED)."""
    def worked() -> float:
        """s of CPU, but for idling and waiting for the disk."""
        user, nice, system, _idle, _wait, *more = map(int, Path("/proc/stat").read_text().split("\n")[0].split()[1:9])
        return sum((user, nice, system, *more)) / os.sysconf("SC_CLK_TCK")

    until = time.monotonic() + QUIET_S
    while time.monotonic() < until:
        before = worked()
        time.sleep(5)
        if worked() - before < 0.5:
            return
    print("the machine never fell quiet", flush=True)


@contextmanager
def sampled(out: Path, on: str):
    """Samples every call chain on the CPUs `on`, and counts user instructions there by the second."""
    data, counts = out / "perf.data", out / "instructions.csv"
    tools = [subprocess.Popen(["sudo", "perf", *words], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for words in (
        ["record", "-q", "-a", "-C", on, "-F", str(SAMPLE_HZ), "-e", "cpu-clock", "--call-graph", "fp", "-o", str(data)],
        ["stat", "-a", "-C", on, "-e", "instructions:u", "-I", "1000", "-x", ",", "-o", str(counts)])]
    time.sleep(1)
    try:
        yield
    finally:
        subprocess.run(["sudo", "pkill", "-INT", "-x", "perf"], check=False)
        for tool in tools:
            tool.wait(timeout=60)
        subprocess.run(["sudo", "chmod", "a+r", str(data), str(counts)], check=False)


def server_log(out: Path) -> tuple[list[dict], list[dict]]:
    """The recorder's stats lines since combat opened, and its rows, one per tick."""
    text = (out / "server.log").read_text(errors="replace")
    lines = [json.loads(line.split("server_stats ", 1)[1]) for line in text.split("\n")[:-1] if "server_stats {" in line]
    lines = [line for line in lines if line.get("loadtest", {}).get("elapsed_s") is not None]
    return lines, [tick for line in lines for tick in line["loadtest"]["ticks"]]


def wait_for(children: list[subprocess.Popen], done, seconds: float) -> None:
    deadline = time.monotonic() + seconds
    while not done():
        if any(child.poll() is not None for child in children):
            raise RuntimeError("a program ended before its scene did")
        if time.monotonic() > deadline:
            raise RuntimeError(f"the scene was not over after {seconds} s")
        time.sleep(1)


def battle(scene: Scene, arm: Arm, held: Path, out: Path) -> None:
    """Tanks that fight: one scripted client and the server's own bots, recorded as the drives are."""
    (out / "client.ron").write_text(f'(tank: "tiger_1/1942", duration_s: {scene.end + 180}, drive: Idle)\n')
    # The recorder wants a fell of something that stands: one whose time never comes.
    level = arm.tree / "assets/maps" / ground.map_id((arm.tree / "src/map.rs").read_text()) / "level.json"
    never = dict(at_s=1e6, instances=[json.loads(level.read_text())["instances"][0]["id"]])
    with collapse.local_run(held, collapse.local_env(arm.tree), out) as (spawn, children):
        spawn("overmatch-server", out / "server.log", dict(
            OVERMATCH_SERVER_BIND=collapse.ENDPOINT[0], OVERMATCH_SERVER_STATS_S="1", OVERMATCH_BOT=str(TANKS - 1),
            OVERMATCH_LOADTEST=json.dumps(dict(tanks=TANKS, events=[never]))), arm.tree)
        wait_for(children, lambda: "listening" in (out / "server.log").read_text(errors="replace"), 90)
        spawn("overmatch", out / "client0.log", dict(
            OVERMATCH_WINDOW="headless", OVERMATCH_SERVER=collapse.ADDRESS, OVERMATCH_HARNESS=str(out / "client.ron")), arm.tree)
        wait_for(children, lambda: (lines := server_log(out)[0]) and lines[-1]["loadtest"]["elapsed_s"] >= scene.end, 180 + scene.end)


def drive(scene: Scene, turn: int, arm: Arm, held: Path, out: Path) -> list[str]:
    """The command that runs the scene's workload on the programs in `held`, on the turn's trajectory."""
    words = json.loads((ROOT / f"scripts/aws/drive/{scene.workload}.json").read_text()) | dict(nudges_m=NUDGES)
    words["drive"] = scene.drive or words["drive"]
    (out / "workload.json").write_text(json.dumps(words))
    return [sys.executable, str(arm.tree / "scripts/aws/drive_price.py"), "local", str(out / "workload.json"),
            "--bin", str(held), "--trajectory", str(turn % len(NUDGES)), "--out", str(out)]


def server_run(scene: Scene, turn: int, arm: Arm, out: Path) -> tuple[dict, list]:
    """One run of a server scene: its numbers, and CPU ms per tick by call chain."""
    own, others = cpus()
    held = out / "bin"
    for name, on in (("overmatch-server", own), ("overmatch", others)):
        wrapper(held / name, f'exec taskset -c {on} "{arm.bins / name}" "$@"')
    quiet()
    with sampled(out, own):
        if scene.workload:
            run = subprocess.run(drive(scene, turn, arm, held, out), cwd=arm.tree, capture_output=True, text=True)
            if run.returncode:
                raise RuntimeError((run.stdout + run.stderr).strip()[-600:])
        else:
            battle(scene, arm, held, out)
    start, end, span = scene.start, scene.end, scene.end - scene.start
    lines, ticks = server_log(out)
    ticks = [tick for tick in ticks if start <= tick["elapsed_s"] <= end]
    lines = [line for line in lines if start <= line["loadtest"]["window_start_s"] and line["loadtest"]["elapsed_s"] <= end]
    mean = lambda pick: statistics.fmean(map(pick, ticks))
    wall = sorted(tick["tick_us"] / 1e3 for tick in ticks)
    numbers = {"Median": wall[len(wall) // 2], "Slowest 1 %": wall[int(len(wall) * 0.99)], "Mean": statistics.fmean(wall),
               "Awake pieces": mean(lambda t: t["awake"]), "Contact points": mean(lambda t: t["avian"]["points"]),
               "Bytes/s per client": statistics.fmean(c["bytes_per_s"] for line in lines for c in line["send_clients"])}
    period = (ticks[-1]["elapsed_s"] - ticks[0]["elapsed_s"]) / (len(ticks) - 1)
    count = [float(row.split(",")[1]) for row in (out / "instructions.csv").read_text().splitlines()
             if "instructions" in row and row.split(",")[1].replace(".", "").isdigit()]
    if len(count) > span:
        numbers["Instructions, M"] = statistics.fmean(count[-span - 1:-1]) * period / 1e6
    stacks = by_system(server_chains(out / "perf.data", arm.bins / "overmatch-server", span))
    scale = 1e3 / SAMPLE_HZ / (span / period)
    numbers["CPU"] = sum(stacks.values()) * scale
    return numbers, [[chain, n * scale] for chain, n in stacks.items()]


def client_env(arm: Arm, out: Path, traced: bool) -> dict[str, str]:
    """A hidden client's levers: the LOW preset as the tree's own data has it, its frames' times, its draws,
    and Bevy's spans only in a traced run."""
    look = re.search(r"presets:\s*\(\s*\(\((.*?)\),\s*Taste", (arm.tree / "assets/ui/settings.ron").read_text(), re.S)[1]
    (out / "config").mkdir()
    (out / "config/video.ron").write_text(f"(version: 1, vsync_mode: Off, pen_cam_corner: Off, kill_cam: Off, {look})\n")
    return dict(OVERMATCH_WINDOW="offscreen", OVERMATCH_CONFIG_DIR=str(out / "config"),
                SPIKE_FRAME_COST=str(out / "frames.jsonl"), SPIKE_PHASE_COUNTS="1", TRACE_CHROME=str(out / "trace.json"),
                RUST_LOG="info,bevy_transform=warn" if traced else "warn,overmatch=info")


def frames(out: Path) -> list[dict]:
    """The client's frames so far: the recorder writes them out every second."""
    at = out / "frames.client.jsonl"
    lines = at.read_text().splitlines(keepends=True) if at.exists() else []
    return [json.loads(line) for line in lines if line.endswith("}\n") and '"frame_ms"' in line]


def cpu_s(pid: str) -> float:
    """The CPU a process has spent, s; 0 once it is gone."""
    told = subprocess.run(["ps", "-o", "time=", "-p", pid], capture_output=True, text=True).stdout.strip()
    return sum(float(part) * 60 ** i for i, part in enumerate(reversed(told.split(":")))) if told else 0.0


# A census's lines by what they count (`src/render_cost.rs`, `SPIKE_PHASE_COUNTS`).
DRAWN = {"Draws": r"^(?:opaque|alpha_mask) all_views indirect_draws=(\d+)", "Shadow draws": r"^shadow all_views indirect_draws=(\d+)",
         "Triangles": r"^camera .*triangles=(\d+)", "Shadow triangles": r"^shadow .*triangles=(\d+)"}


def drawn(log: str, since: str) -> dict[str, float]:
    """The mean census of what was drawn, of those logged after `since`."""
    censuses: list[list[str]] = []
    for line in log.splitlines():
        if "phase_census: " in line and line[:len(since)] >= since:
            line = line.split("phase_census: ")[1]
            if line.startswith("opaque all_views"):
                censuses.append([])
            if censuses:
                censuses[-1].append(line)
    if not censuses:
        raise RuntimeError("no census of what was drawn")
    # A tree from before a count was logged has none.
    return {name: statistics.fmean(sum(int(n) for n in found) for found in every) for name, pattern in DRAWN.items()
            if any(every := [[n for line in one for n in re.findall(pattern, line)] for one in censuses])}


def frame_numbers(rows: list[dict], cpu: float) -> dict[str, float]:
    ms = sorted(row["frame_ms"] for row in rows)
    return {"Median": ms[len(ms) // 2], "Slowest 1 %": ms[int(len(ms) * 0.99)], "Mean": statistics.fmean(ms),
            "CPU": 1e3 * cpu / len(ms)}


@contextmanager
def offline(scene: Scene, arms: dict[str, Arm], out: Path, traced: bool = False):
    """A client of each arm in its scene, settled and then frozen, its files in `out` under the arm's name."""
    with collapse.local_run(out, collapse.local_env(ROOT), out) as (spawn, children):
        for which, arm in arms.items():
            at = out / which
            held = wrapper(at / "client", f"exec '{arm.bins}/overmatch' --offline -NSAppSleepDisabled YES")
            levers = client_env(arm, at, traced) | scene.levers | dict(BEVY_ASSET_ROOT=str(arm.tree))
            if scene.plan:
                (at / "plan.ron").write_text(scene.plan)
                levers["OVERMATCH_CAPTURE"] = str(at / "plan.ron")
            spawn(held, at / "client0.log", levers, at)
            wait_for(children, lambda: "warm-up: " in (at / "client0.log").read_text(errors="replace"), 300)
            time.sleep(SETTLE_S)
            children[-1].send_signal(signal.SIGSTOP)
        yield children


def frozen_in_turns(scene: Scene, arms: dict[str, Arm], out: Path) -> dict[str, dict]:
    """Each arm's numbers, both drawing in turns (module doc, SCENES)."""
    spent: dict[str, list[float]] = {which: [] for which in arms}
    with offline(scene, arms, out) as children:
        since = time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime())
        # Two slices more than are read: the first brings back the memory that the other's loading pushed out (MEASURED:
        # it may not draw at all), and the last writes out the frames of the one before.
        for _ in range(SLICES + 2):
            for child, cpu in zip(children, spent.values()):
                child.send_signal(signal.SIGCONT)
                time.sleep(THAW_S)
                before = cpu_s(str(child.pid))
                time.sleep(SLICE_S - THAW_S)
                child.send_signal(signal.SIGSTOP)
                cpu.append(cpu_s(str(child.pid)) - before)
                if child.poll() is not None:
                    raise RuntimeError("the client ended before its scene did")
    told = {}
    for which, cpu in spent.items():
        # The frame that was frozen lasted as long as the other arm drew; each slice follows one. A frame's own
        # time of day was read before it froze, so the time since the thaw is the sum of the frames.
        slices, thawed = [], 0.0
        for row in frames(out / which):
            if row["frame_ms"] > 700 * SLICE_S:
                slices.append([])
                thawed = 0.0
                continue
            if slices and thawed >= 1e3 * THAW_S:
                slices[-1].append(row)
            thawed += row["frame_ms"]
        slices = slices[-SLICES - 1:-1]
        if len(slices) < SLICES or not all(slices):
            raise RuntimeError(f"slices of {[len(one) for one in slices]} frames, not {SLICES} of some")
        told[which] = frame_numbers([row for one in slices for row in one], sum(cpu[1:-1])) | drawn(
            (out / which / "client0.log").read_text(errors="replace"), since)
    return told


def online_client(scene: Scene, turn: int, arm: Arm, out: Path, traced: bool = False) -> dict:
    """The numbers of one run of a workload whose first client draws."""
    levers = "".join(f"export {name}='{value}'\n" for name, value in client_env(arm, out, traced).items())
    # Built for the spans, every program would write its own, gigabytes a run.
    quiet = "export RUST_LOG=warn,overmatch=info TRACE_CHROME=/dev/null\n"
    wrapper(out / "bin/overmatch-server", f"{quiet}exec '{arm.bins}/overmatch-server' \"$@\"")
    wrapper(out / "bin/overmatch", f"""case "$OVERMATCH_HARNESS" in *client0*)
{levers}echo $$ > '{out}/pid'
exec '{arm.bins}/overmatch' -NSAppSleepDisabled YES;; esac
{quiet}exec '{arm.bins}/overmatch' "$@\"""")
    run = subprocess.Popen(drive(scene, turn, arm, out / "bin", out), cwd=arm.tree, text=True,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    # The CPU spent by each count of frames, by the second.
    spent: list[tuple[int, float]] = []
    while run.poll() is None:
        if (out / "pid").exists() and (used := cpu_s((out / "pid").read_text().strip() or "0")):
            spent.append((len(frames(out)), used))
        time.sleep(1)
    log = (out / "client0.log").read_text(errors="replace") if (out / "client0.log").exists() else ""
    released = re.search(r"^(\S+)Z .*harness: released .*frame_s=([0-9.]+)", log, re.M)
    if run.returncode or not released:
        raise RuntimeError(run.stdout.read().strip()[-600:])
    rows = frames(out)
    first = next(i for i, row in enumerate(rows) if row["t"] >= float(released[2]) + scene.start)
    last = max(i for i, row in enumerate(rows) if row["t"] <= float(released[2]) + scene.end)
    within = [(n, used) for n, used in spent if first <= n <= last]
    cpu = (within[-1][1] - within[0][1]) / (within[-1][0] - within[0][0]) * (last - first)
    return frame_numbers(rows[first:last], cpu) | drawn(log, released[1])


def traced_client(scene: Scene, arm: Arm, out: Path) -> list:
    """Ms per frame by span chain, of one run that records them."""
    if scene.workload:
        online_client(scene, 0, arm, out, True)
        return span_stacks(out / "trace.json", SPANS_S)
    with offline(scene, {"traced": arm}, out, True) as [child]:
        child.send_signal(signal.SIGCONT)
        time.sleep(SPANS_S)
    return span_stacks(out / "traced/trace.json", SPANS_S)


# ------------------------------------------------------------------------------------ call chains


SAMPLE = re.compile(r"^(\d+)\s+(\d+\.\d+):\s*$")
CHAIN = re.compile(r"^\s+[0-9a-f]+ (.*) \((.*?)(?:\+0x([0-9a-f]+))?\)$")
# Where a system or a task starts: a thread that waits for its tasks runs other systems' tasks above its own
# frames, and those did not ask for that work.
SYSTEM = re.compile(r"\bbevy_ecs::system::(exclusive_)?function_system::")
TASK = re.compile(r"\b(async_task::raw|async_executor|bevy_ecs::schedule::executor)::")
# The machinery between our frames: its time goes to who called it.
MACHINERY = re.compile(
    r"<*(?:dyn )?(?:(?:core|std|alloc|bevy_(?:ecs|app|tasks|platform|utils)|async_\w+|futures_lite|"
    r"event_listener|concurrent_queue|parking|hashbrown|smallvec|arrayvec|indexmap|fixedbitset|glamx?|bytemuck|"
    r"thin_vec|slab|tracing(?:_core)?|compiler_builtins|std_detect|avian3d::utils|[iuf]\d+|[iu]size|bool|char|str)::|[&\[(*]|::|fn\()|[^:]*$")
WRITTEN_IN = re.compile(r"((?:\w+::)+\w+)::\{closure#\d+\}")
IDLE = "Scheduler and tasks"


def server_chains(data: Path, binary: Path, seconds: float) -> collections.Counter:
    """The server's samples by call chain, innermost first, over its last `seconds`: it is stopped as its scene ends."""
    script = subprocess.Popen(["sudo", "perf", "script", "-i", str(data), "--pid", str(server_pid(data)), "--no-inline",
                               "-F", "tid,time,ip,sym,dso,dsoff"],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
    samples, chain, at = [], [], None
    for line in script.stdout:
        if found := CHAIN.match(line):
            if found[2] == str(binary):
                # A caller's address is the one it goes on at, past its call.
                chain.append(int(found[3], 16) - bool(chain))
            else:
                chain.append("[kernel]" if found[2].startswith("[") else found[1])
        elif found := SAMPLE.match(line.strip()):
            at = float(found[2])
        elif not line.strip() and at is not None:
            samples.append((at, tuple(chain)))
            chain, at = [], None
    last = max(at for at, _ in samples)
    raw = collections.Counter(chain for at, chain in samples if at >= last - seconds)
    names = functions(binary, sorted({frame for chain in raw for frame in chain if isinstance(frame, int)}))
    told = collections.Counter()
    for chain, n in raw.items():
        told[tuple(name for frame in chain for name in names.get(frame, [frame]))] += n
    return told


def functions(binary: Path, offsets: list[int]) -> dict[int, list[str]]:
    """The functions at each offset into a program's file, innermost first, with those the compiler put inside another."""
    headers = subprocess.run(["readelf", "-lW", str(binary)], capture_output=True, text=True, check=True).stdout
    offset, address = re.search(r"LOAD\s+(0x\w+)\s+(0x\w+)\s.* R E ", headers).groups()
    shift = int(address, 16) - int(offset, 16)
    told = subprocess.run(["llvm-symbolizer", f"--obj={binary}", "--output-style=JSON"], check=True, capture_output=True,
                          input="\n".join(hex(at + shift) for at in offsets), text=True).stdout
    # The compiler's own mark on a name says nothing of its place.
    return {at: [re.sub(r" \(\.llvm\.\d+\)$", "", one["FunctionName"]) for one in json.loads(line)["Symbol"]]
            for at, line in zip(offsets, told.splitlines(), strict=True)}


def server_pid(data: Path) -> int:
    """The process on those CPUs that is the server: the one sampled most, by its name."""
    told = subprocess.run(["sudo", "perf", "script", "-i", str(data), "-F", "comm,pid"],
                          capture_output=True, text=True, errors="replace").stdout
    found = collections.Counter(re.findall(r"^\s*overmatch-serve\S*\s+(\d+)", told, re.M))
    return int(found.most_common(1)[0][0])


def by_system(chains: collections.Counter) -> collections.Counter:
    """Each chain, innermost first, as the system or the task it ran for and the calls inside that, outermost first. A
    task's outermost call is its closure, whose name is that of the system it is written in; while a query looks for what
    to hand that closure, only the query's type names it."""
    told = collections.Counter()
    for chain, n in chains.items():
        cut = next((i for i, frame in enumerate(chain) if SYSTEM.search(frame) or TASK.search(frame)), len(chain))
        calls = [name] if cut < len(chain) and SYSTEM.search(chain[cut]) and (name := runs(chain[cut])) else []
        for frame in reversed(chain[:cut]):
            if (name := short(frame)) and not MACHINERY.match(name) and name not in calls[-1:]:
                calls.append(name)
        if not calls:
            calls = [name for frame in reversed(chain[:cut]) for name in WRITTEN_IN.findall(frame) if not MACHINERY.match(name)][:1]
        told[*(calls or [IDLE]), *(["kernel"] if chain[:1] == ("[kernel]",) else [])] += n
    return told


def runs(frame: str) -> str:
    """The system that a frame of its scheduler names, its type's last argument: those before it are what the
    system reads. Nothing where the frame names none."""
    if not (found := re.search(r"FunctionSystem<", frame)):
        return ""
    depth, last = 1, found.end()
    for i in range(found.end(), len(frame)):
        c = frame[i]
        depth += (c in "<([") - (c in ">)]" and frame[i - 1] != "-")
        if depth == 0:
            name = short(frame[last:i].strip())
            return "" if MACHINERY.match(name) else name
        if depth == 1 and c == ",":
            last = i + 1
    return ""


def short(frame: str) -> str:
    """A function's name without its type arguments and closures: they name no other place in the code."""
    frame = re.sub(r"::\{[a-z_]+(:?#\d+)?\}", "", frame)
    # How a function is called through a reference to it.
    frame = re.sub(r"^<&(?:mut )?(.*) as core::ops::function::Fn(?:Mut|Once)?<.*>>::call\w*$", r"\1", frame)
    if frame.startswith("<"):
        depth = 0
        for i, c in enumerate(frame):
            depth += (c == "<") - (c == ">" and frame[i - 1] != "-")
            if depth == 0:
                break
        frame = frame[1:i].split(" as ")[0] + frame[i + 1:]
    kept, depth = [], 0
    for i, c in enumerate(frame):
        depth += c == "<"
        if depth == 0:
            kept.append(c)
        depth -= c == ">" and frame[i - 1] != "-"
    return re.sub(r"::(?=::|$)", "", "".join(kept))[:120]


def span_stacks(path: Path, seconds: float) -> list[list]:
    """A chrome trace's ms per frame by span chain, over its last `seconds`. A span's time is its own, without
    the spans inside it; a schedule's own time is its thread waiting."""
    told, drew = collections.Counter(), 0
    with path.open("rb") as lines:
        lines.seek(0, os.SEEK_END)
        lines.seek(max(0, lines.tell() - 4096))
        end = max(float(ts) for ts in re.findall(rb'"ts":\s*([0-9.]+)', lines.read()))
    start = end - seconds * 1e6
    open_ = collections.defaultdict(list)
    with path.open(encoding="utf-8", errors="replace") as lines:
        for line in lines:
            try:
                one = json.loads(line.rstrip().rstrip(","))
            except ValueError:
                continue  # The brackets round the records, and the last, torn as the client was stopped.
            if not isinstance(one, dict) or one.get("ph") not in ("B", "E"):
                continue
            stack, ts = open_[one["tid"]], float(one["ts"])
            if one["ph"] == "B":
                stack.append([span_name(one["name"]), ts, 0.0])
                continue
            if not stack:
                continue
            name, began, inside = stack.pop()
            if stack:
                stack[-1][2] += ts - began
            if began < start:
                continue
            drew += name == FRAME
            own = [span for span, *_ in stack] + [name]
            if not WAITS.match(name):
                system = max((i for i, span in enumerate(own) if "::" in span), default=0)
                calls = tuple(span for span in own[system:] if not WAITS.match(span))
                told[calls] += (ts - began - inside) / 1e3
    return [[chain, ms / max(1, drew)] for chain, ms in told.items()]


FRAME = "main app"
WAITS = re.compile(r"bevy_app$|schedule |multithreaded executor|main app|winit|update$|frame$")


def span_name(name: str) -> str:
    """A system's own name, or the span's: Bevy ends one that has no fields with a bare colon."""
    found = re.match(r'(system|system_commands|schedule): name="?([^"]*)"?', name)
    if not found:
        return name.removesuffix(": ")[:120]
    return {"system": found[2], "schedule": f"schedule {found[2]}", "system_commands": f"{found[2]} (commands)"}[found[1]]


# ------------------------------------------------------------------------------------ every scene


def measured(side: str, scene: Scene, arms: dict[str, Arm], out: Path) -> dict[str, dict]:
    """Each arm's numbers by round, None for a round that failed, so that those of each turn still stand beside each
    other; and its stacks by round."""
    told = {which: dict(numbers=[], stacks=[]) for which in arms}
    for turn in range(ROUNDS):
        order = list(arms.items())[::1 if turn % 2 == 0 else -1]
        offline_scene = side == "client" and not scene.workload
        for group in [dict(order)] if offline_scene else [dict([one]) for one in order]:
            got: dict[str, dict] = {}
            with trying(out / f"{turn}-{'-'.join(group)}") as at:
                if offline_scene:
                    got = frozen_in_turns(scene, group, at)
                for which, arm in group.items():
                    if side == "server":
                        got[which], stacks = server_run(scene, turn, arm, at)
                        told[which]["stacks"].append(stacks)
                    elif scene.workload:
                        got[which] = online_client(scene, turn, arm, at)
            for which in group:
                told[which]["numbers"].append(got.get(which))
                print(f"ROW {at} {which}", *(f"{k}={v:.5g}" for k, v in got.get(which, {}).items()), flush=True)
    for which, arm in arms.items() if side == "client" else ():
        with trying(out / f"traced-{which}") as at:
            told[which]["stacks"].append(traced_client(scene, arm, at))
    return told


@contextmanager
def trying(out: Path):
    """One run, its files in `out`. However it fails, the others go on."""
    out.mkdir(parents=True)
    try:
        yield out
    except Exception:
        traceback.print_exc()
    for big in ("perf.data", "game", "trace.json", "traced/trace.json"):
        subprocess.run([*(["sudo"] if sys.platform == "linux" else []), "rm", "-rf", str(out / big)], check=False)


def measure(args) -> None:
    arm = lambda at: Arm(Path(at).name, Path(at).resolve() / "tree", Path(at).resolve() / "bins")
    out = args.out.resolve()
    for base, names in (one.rsplit("=", 1) for one in args.base):
        for name in names.split(","):
            arms = dict(base=arm(base), head=arm(args.head))
            told = dict(side=args.side, scene=name, plays=plays(SCENES[args.side][name]), machine=machine(), base=arms["base"].sha, head=arms["head"].sha,
                        arms=measured(args.side, SCENES[args.side][name], arms, out / name))
            (out / f"{name}.json").write_text(json.dumps(told))


def plays(scene: Scene) -> str:
    """Tells what both arms of a record play from what an edited scene does."""
    workload = (ROOT / f"scripts/aws/drive/{scene.workload}.json").read_text() if scene.workload else ""
    return hashlib.sha256(repr((scene[1:], TANKS, NUDGES, workload)).encode()).hexdigest()[:9]


def machine() -> str:
    told = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"] if sys.platform == "darwin" else ["lscpu"],
                          capture_output=True, text=True).stdout.strip()
    return re.search(r"Model name:\s*(.*)", told)[1] if "Model name" in told else told


# ------------------------------------------------------------------------------------ the history


def git(*words: str, cwd: Path = ROOT, **more) -> str:
    return subprocess.run(["git", *words], cwd=cwd, capture_output=True, text=True, check=True, **more).stdout.strip()


def landed(sha: str) -> str:
    return time.strftime("%Y-%m-%dT%H:%MZ", time.gmtime(int(git("log", "-1", "--format=%ct", sha))))


def fetched(to: Path) -> str:
    """The history's files, in `to`, and the commit they came from: empty before the first."""
    tip = git("ls-remote", "origin", f"refs/heads/{BRANCH}").partition("\t")[0]
    if tip:
        git("fetch", "--quiet", "origin", f"refs/heads/{BRANCH}")
        files = subprocess.run(["git", "archive", tip], cwd=ROOT, capture_output=True, check=True).stdout
        subprocess.run(["tar", "-x", "-C", str(to)], input=files, check=True)
    return tip


def records(history: Path) -> list[dict]:
    """Every record, the oldest landing first: a record's name begins with its landing's time."""
    return [json.loads(path.read_text()) for path in sorted((history / "records").glob("*.json"))]


def last_measured(told: list[dict], side: str, head: str, at: str) -> dict[str, str]:
    """The landing that each scene of a side was last measured at, apart from `head`, which landed `at`: a run again of the
    newest landing measures it against what it was measured against."""
    before = [one for one in told if one["side"] == side and one["head"] != head[:9]]
    if any(one["at"] > at for one in before):
        raise SystemExit("a later landing is measured already, and its difference holds this one")
    return {one["scene"]: one["head"] for one in before}


def bases(args) -> None:
    with tempfile.TemporaryDirectory() as at:
        fetched(Path(at))
        last = last_measured(records(Path(at)), args.side, git("rev-parse", "HEAD"), landed("HEAD"))
    told = collections.defaultdict(list)
    for scene in SCENES[args.side]:
        told[git("rev-parse", last.get(scene, "HEAD^1"))].append(scene)
    for sha, scenes in told.items():
        print(f"{sha}={','.join(scenes)}")


def record(run: dict, history: Path) -> None:
    """The scene's record and its flame graph. One that the landing's own program never ran has none."""
    if not any(run["arms"]["head"]["numbers"]):
        return
    (history / "records").mkdir(exist_ok=True)
    (history / "flames").mkdir(exist_ok=True)
    side, scene, base, head = run["side"], run["scene"], run["base"], run["head"]
    at = landed(head)
    titles = git("log", "--first-parent", "--format=%s", f"{base}..{head}", "--", ".",
                 ":!.agents", ":!*.md", ":!upstream").splitlines()
    told = dict(side=side, scene=scene, plays=run["plays"], machine=run["machine"], base=base[:9], head=head[:9], at=at,
                titles=titles or [git("log", "-1", "--format=%s", head)],
                numbers={which: one["numbers"] for which, one in run["arms"].items()})
    (history / "records" / f"{at.replace(':', '')}-{head[:9]}-{side}-{scene}.json").write_text(json.dumps(told, indent=1) + "\n")
    if all(one["stacks"] for one in run["arms"].values()):
        text = json.dumps(flame(run["arms"]), separators=(",", ":"))
        (history / "flames" / f"{head[:9]}-{side}-{scene}.js").write_text(f"flame({text})\n")


def flame(arms: dict) -> dict:
    """Both arms' mean ms per tick or frame by call chain, as one tree: `[name, base, head, parts]`, with the
    names listed once; and each system's means and standard error, None where an arm has one round."""
    names: dict[str, int] = {}
    root = [0, 0.0, 0.0, {}]
    systems: dict[str, dict[str, list[float]]] = {}
    for side, (which, one) in enumerate(arms.items(), 1):
        for turn, stacks in enumerate(one["stacks"]):
            for chain, ms in stacks:
                own = systems.setdefault(chain[0], {which: [0.0] * len(each["stacks"]) for which, each in arms.items()})
                own[which][turn] += ms
                node = root
                node[side] += ms / len(one["stacks"])
                for frame in chain:
                    node = node[3].setdefault(frame, [names.setdefault(frame, len(names)), 0.0, 0.0, {}])
                    node[side] += ms / len(one["stacks"])
    least = LEAST_PART * max(root[1:3])

    def kept(node: list) -> list:
        parts = [part for part in node[3].values() if max(part[1:3]) >= least]
        return [node[0], round(node[1], 4), round(node[2], 4),
                [kept(part) for part in sorted(parts, key=lambda part: -max(part[1:3]))]]

    table = {name: [statistics.fmean(rounds) for rounds in own.values()] for name, own in systems.items()}
    table = {name: means for name, means in table.items() if max(means) >= least}
    errors = dict.fromkeys(table)
    if all(len(one["stacks"]) > 1 for one in arms.values()):
        # A few rounds alone state their spread badly, and a system's variance goes with its cost (MEASURED): none
        # counts for less than all of them have together.
        own = {name: statistics.fmean(map(statistics.variance, systems[name].values())) for name in table}
        shared = statistics.fmean(own[name] / statistics.fmean(means) for name, means in table.items())
        each = sum(1 / len(one["stacks"]) for one in arms.values())
        errors = {name: round(math.sqrt(each * max(own[name], shared * statistics.fmean(means))), 4) for name, means in table.items()}
    return dict(names=list(names), tree=kept(root), systems=sorted(
        ([name, *(round(ms, 4) for ms in means), errors[name]] for name, means in table.items()), key=lambda row: -row[2]))


# ------------------------------------------------------------------------------------ the page


def differences(one: dict, number: str) -> list[tuple[float, float, float]]:
    """A time's base, head and log ratio in each round that has it in both arms."""
    return [(before[number], after[number], math.log(after[number] / before[number]))
            for before, after in zip(one["numbers"]["base"], one["numbers"]["head"])
            if before and after and number in before and number in after]


def counted(told: list[dict]) -> dict[tuple, dict[str, list[list[float]]]]:
    """The counts of each landing in a scene, whichever records hold them: as the head of one, as the base of the next.
    Each is a list of samples, and a sample the counts of one trajectory in every run: a second run of it is no second
    sample. A scene without trajectories goes another way each time, so there each run is one. An edited scene
    (`plays`) is another."""
    runs = collections.defaultdict(lambda: collections.defaultdict(dict))
    for one in told:
        scene = SCENES[one["side"]][one["scene"]]
        for arm in ("base", "head"):
            held = runs[one["side"], one["scene"], one.get("plays"), one[arm]]
            for turn, numbers in enumerate(one["numbers"][arm]):
                for number in COUNTS.intersection(numbers or ()):
                    # Two of the first records may hold one run: its times tell it.
                    run = json.dumps(numbers)
                    held[number].setdefault(turn if scene.workload else run, {})[run, turn] = numbers[number]
    return {key: {number: [list(sample.values()) for sample in samples.values()] for number, samples in held.items()}
            for key, held in runs.items()}


def deviation(samples: list[list[float]]) -> float:
    """The standard deviation of samples, each of which may have been read more than once."""
    return math.sqrt(statistics.pvariance([x for sample in samples for x in sample]) * len(samples) / (len(samples) - 1))


def spreads(told: list[dict], counts: dict[tuple, dict]) -> dict[tuple, float]:
    """Each number's standard deviation, over all records: a time's between the rounds of a record, a count's between the
    samples of a landing. So wide that `SURE` of them is as sure as if it were known exactly (Student's t, by its
    expansion in the degrees of freedom)."""
    groups = [((one["side"], one["scene"], number), [[apart] for *_, apart in differences(one, number)])
              for one in told for number in numbers_of(one) if number not in COUNTS]
    groups += [((side, scene, number), samples)
               for (side, scene, *_), held in counts.items() for number, samples in held.items()]
    sums: dict[tuple, list[float]] = collections.defaultdict(lambda: [0.0, 0])
    for key, samples in groups:
        if len(samples) > 1:
            sums[key][0] += deviation(samples) ** 2 * (len(samples) - 1)
            sums[key][1] += len(samples) - 1
    wide = lambda f: 1 + (SURE**2 + 1) / (4 * f) + (5 * SURE**4 + 16 * SURE**2 + 3) / (96 * f**2)
    return {key: math.sqrt(square / freedom) * wide(freedom) for key, (square, freedom) in sums.items()}


def numbers_of(one: dict) -> list[str]:
    return list(dict.fromkeys(number for numbers in one["numbers"]["head"] for number in numbers or ()))


def step(one: dict, number: str, spread: float | None, counts: dict[tuple, dict]) -> dict | None:
    """One number from base to head: its means, its difference, that one's standard error, and whether it changed. None
    where no round has both, or no record has two rounds to tell its spread."""
    if spread is None:
        return None
    noise = lambda samples: max(spread, deviation(samples) if len(samples) > 1 else 0.0) / math.sqrt(len(samples))
    if number in COUNTS:
        arms = [counts[one["side"], one["scene"], one.get("plays"), one[arm]].get(number) for arm in ("base", "head")]
        if not all(arms):
            return None
        base, head = (statistics.fmean(map(statistics.fmean, samples)) for samples in arms)
        apart, error, least = head - base, math.hypot(*map(noise, arms)), LEAST * base
    else:
        if not (found := differences(one, number)):
            return None
        base, head, apart = map(statistics.fmean, zip(*found))
        error, least = noise([[apart] for *_, apart in found]), LEAST
    return {"from": one["base"], "to": one["head"], "base": base, "head": head, "apart": apart, "error": error,
            "changed": abs(apart) > max(SURE * error, least), "level": head}


def history(told: list[dict]) -> dict:
    """What the page draws: the landings in order, and for each scene and number a step per landing, with its
    `level` on the line."""
    told = [one for one in told if one["scene"] in SCENES[one["side"]]]  # Another's records stay, undrawn.
    spread = spreads(told, counts := counted(told))
    landings: dict[str, dict] = {}
    scenes = {(side, name): dict(side=side, name=name, what=scene.what, runs={}, numbers={})
              for side, every in SCENES.items() for name, scene in every.items()}
    for one in told:
        scene = scenes[one["side"], one["scene"]]
        landing = landings.setdefault(one["head"], dict(sha=one["head"], at=one["at"], titles=[]))
        # Each record's landings end at this one: the longest list holds the others.
        landing["titles"] = max(landing["titles"], one["titles"], key=len)
        scene["runs"][one["head"]] = dict(base=one["base"], machine=one["machine"])
        for number in numbers_of(one):
            if made := step(one, number, spread.get((one["side"], one["scene"], number)), counts):
                scene["numbers"].setdefault(number, {})[one["head"]] = made
    for scene in scenes.values():
        for number, steps in scene["numbers"].items():
            if number not in COUNTS:
                chain(list(steps.values()))
    return dict(landings=list(landings.values()), scenes=[scene for scene in scenes.values() if scene["runs"]],
                counts=sorted(COUNTS), sure=SURE,
                sees={" ".join(key): SURE * sd * math.sqrt((1 + (key[-1] in COUNTS)) / ROUNDS) for key, sd in spread.items()})


def chain(steps: list[dict]) -> None:
    """Gives each step its `level` (module doc, THE LINE)."""
    # The landings in order, each step between two neighbours. One that does not go on from the last starts anew.
    line, ends = [], []
    for step in steps:
        line += [step["to"]] if line and line[-1] == step["from"] else [step["from"], step["to"]]
        ends.append(len(line) - 1)
    # The normal equations of their logs, in their one band.
    own, beside, told = ([0.0] * len(line) for _ in range(3))
    for i, step in zip(ends, steps):
        sure, held = 1 / max(step["error"], 1e-4) ** 2, 1 / MACHINES ** 2
        middle = (math.log(step["base"]) + math.log(step["head"])) / 2
        own[i - 1] += sure + held / 4
        own[i] += sure + held / 4
        beside[i - 1] += held / 4 - sure
        told[i - 1] += held * middle / 2 - sure * step["apart"]
        told[i] += held * middle / 2 + sure * step["apart"]
    for i in range(1, len(line)):
        share = beside[i - 1] / own[i - 1]
        own[i] -= share * beside[i - 1]
        told[i] -= share * told[i - 1]
    for i in reversed(range(len(line))):
        told[i] = (told[i] - (beside[i] * told[i + 1] if i + 1 < len(line) else 0.0)) / own[i]
    for i, step in zip(ends, steps):
        step["level"] = math.exp(told[i])


def page(at: Path) -> None:
    told = records(at)
    kept = list(dict.fromkeys(one["head"] for one in told))[-FLAMES:]
    for path in (at / "flames").glob("*.js"):
        if path.name.partition("-")[0] not in kept:
            path.unlink()
    shutil.copy(ROOT / "scripts/perf/landings.html", at / "index.html")
    (at / "history.js").write_text(f"const HISTORY = {json.dumps(history(told), separators=(',', ':'))}\n")


def publish(args) -> None:
    """Writes the runs into the history, as its one commit."""
    with tempfile.TemporaryDirectory() as at:
        files = Path(at) / "files"
        files.mkdir()
        tip = fetched(files)
        for run in args.runs:
            record(json.loads(run.read_text()), files)
        page(files)
        env = dict(os.environ, GIT_INDEX_FILE=str(Path(at) / "index"), GIT_WORK_TREE=str(files),
                   GIT_DIR=git("rev-parse", "--absolute-git-dir"))
        for who in ("AUTHOR", "COMMITTER"):
            env |= {f"GIT_{who}_NAME": BOT, f"GIT_{who}_EMAIL": f"{BOT}@users.noreply.github.com"}
        git("add", "--all", "--force", ".", cwd=files, env=env)
        tree = git("write-tree", cwd=files, env=env)
        commit = git("commit-tree", tree, "-m", "What each landing on main costs", cwd=files, env=env)
        # Refused if another run wrote since: one commit holds the whole history.
        git("push", "--quiet", f"--force-with-lease=refs/heads/{BRANCH}:{tip}", "origin", f"{commit}:refs/heads/{BRANCH}")


def show(args) -> None:
    """Fetches the history into the checkout's `tmp/` and opens its page; an unattended run only names it."""
    at = ROOT / "tmp" / BRANCH
    shutil.rmtree(at, ignore_errors=True)
    at.mkdir(parents=True)
    if not fetched(at):
        raise SystemExit(f"origin has no branch {BRANCH}")
    print(at / "index.html")
    if os.environ.get("OVERMATCH_UNATTENDED") != "1":
        webbrowser.open((at / "index.html").as_uri())


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    commands = parser.add_subparsers(required=True)
    for run in (show, bases, measure, publish):
        one = commands.add_parser("open" if run is show else run.__name__)
        one.set_defaults(run=run)
        if run in (bases, measure):
            one.add_argument("side", choices=SCENES)
        if run is measure:
            one.add_argument("head", metavar="HEAD")
            one.add_argument("base", nargs="+", metavar="BASE=SCENE,SCENE")
            one.add_argument("--out", type=Path, required=True)
        if run is publish:
            one.add_argument("runs", type=Path, nargs="+", metavar="SCENE.json")
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
