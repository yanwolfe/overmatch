#!/usr/bin/env python3
"""What the new map costs once its houses are as fine as planned: one hosted run, game state only.

    village.py all --lane-bin DIR --main-bin DIR --main-tree DIR --out DIR   # cut, run, read
    village.py cut --lane-bin DIR --out DIR                                  # the stand-ins alone
    village.py read --out DIR                                                # kept runs again
    village.py awake --lane-bin DIR --out DIR                                # what keeps rubble awake
    village.py relay LISTEN_PORT SERVER_PORT ROWS                            # the thin line, by itself

Three arms on one machine, in mirrored order, each round on its own trajectory (`NUDGES_M`):
  A  the old map with main's build
  B  the new map with the lane's build, its houses cut as today
  C  the new map with the lane's build, its houses cut to `counts.json`
B - A is the map AND what else differs between the two builds; C - B is the finer houses alone.

A MATCH. Ten tanks ram ten houses at a held 15 km/h (`rams.json`): five at once, the biggest building
among them, five about 8 s later; then they brake and the rubble settles. A second player then joins
over a line of `counts.json`'s speed (`relay`). The first tank is a player's, so its link is the one read
for the bytes a second while houses fall. A NEXT BATTLE run has one player, joining the untouched world
over the same line, and Battles of `NEXT_COMBAT_S`, so the server builds every construction again.

AWAKE. The matches of arm B alone, on the same three trajectories, with no second player, to `AWAKE_END_S`;
every gun sweeps, then stands still from `STILL_AIM_S`. A build with `probe.py --awake` writes what each
awake body did and what touched it into the server's log (`awake.rs`).

ANOTHER CUT needs no Rust: change `counts.json`, commit and push. `kinds` names each kind's spec to cut
from, its pieces and how many stand; `rammed` the kinds of the rammed buildings in `rams.json`'s order.
The masonry pitch is searched until the bake's piece count is right, timber at twice it, as shipped.
"""
from __future__ import annotations

import argparse
import collections
import heapq
import json
import math
import os
import re
import select
import shutil
import socket
import statistics
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "scripts/aws"), str(ROOT / "scripts/perf")]
from collapse import client_tank, ram_parts, read_tick_samples  # noqa: E402
from drive_price import grouped, mean_parts, stats_rows  # noqa: E402

COUNTS = json.loads((HERE / "counts.json").read_text())
RAMS = json.loads((HERE / "rams.json").read_text())
MAP = "hreblyn"
ARMS = {"A": "kalinovo", "B": MAP, "C": MAP}
ORDER = (("A", "B", "C"), ("C", "B", "A"), ("A", "B", "C"))
NUDGES_M = ((0, 0), (0.005, 0), (0, 0.005))

HOLD_M_S = 4.17
DRIVE_S = 19  # 58 m of run-up, a house and 10 m more, at the held speed
LEAD_S = 4  # the script's own, before any tank moves
STILL_S = 36  # rubble at rest from here, or as near as this run waits for
JOIN_S = 44  # the second player's process starts
END_S = 100
STILL_AIM_S = 74
AWAKE_END_S = 112
NEXT_COMBAT_S = 25
NEXT_END_S = 75
PORT, FAR_PORT = 5888, 5999
SERVER_CPUS, CLIENT_CPUS = "0,1", "2,3"
WITHIN = 0.03  # a cut is close enough to its count
UDP_IP_BYTES = 28


class Failed(Exception):
    pass


# ----------------------------------------------------------------------------------------- the cut


def bake(tool: Path, kind: str, base: str, masonry_m: float) -> tuple[int, int]:
    """Bake `kind` from `base`'s spec at a masonry pitch: its pieces and joints. `tool` bakes every spec
    of `tools/constructions/`, so that folder holds this one alone (`cut` puts the rest back)."""
    specs = ROOT / "tools/constructions"
    for old in specs.iterdir():
        old.unlink()
    text = (specs.with_name("constructions-kept") / f"{base}.house.ron").read_text()
    if text.count(f'id: "{base}"') != 1:
        raise Failed(f"{base}.house.ron does not name its id once")
    (specs / f"{kind}.house.ron").write_text(text.replace(f'id: "{base}"', f'id: "{kind}"'))
    env = dict(os.environ, VILLAGE_MASONRY_M=str(masonry_m), VILLAGE_TIMBER_M=str(2 * masonry_m))
    done = subprocess.run([str(tool)], env=env, capture_output=True, text=True)
    found = re.search(rf"^{kind}: \d+ elements, (\d+) chunks .*?, (\d+) joints", done.stdout, re.M)
    if done.returncode or not found:
        raise Failed((done.stderr or done.stdout).strip()[-400:])
    return int(found[1]), int(found[2])


def cut_kind(tool: Path, kind: str, base: str, pieces: int) -> dict:
    """The masonry pitch whose bake has `pieces` pieces, by halving; the files of the nearest are left
    in `assets/constructions/`. A pitch the bake refuses is stepped off by one part in sixty."""
    began, low, high = time.monotonic(), 0.1, 2.0
    tried: dict[float, tuple[int, int]] = {}
    refused = []
    for _ in range(12):
        pitch = math.sqrt(low * high)
        for _ in range(8):
            try:
                tried[pitch] = bake(tool, kind, base, pitch)
                break
            except Failed as error:
                refused.append(f"{pitch:.4f}: {error}")
                pitch *= 61 / 60
        else:
            raise Failed(f"{kind}: no bake near {pitch:.3f} m: {refused[-1]}")
        got = tried[pitch][0]
        if abs(got - pieces) <= WITHIN * pieces:
            break
        low, high = (pitch, high) if got > pieces else (low, pitch)
    best = min(tried, key=lambda pitch: abs(tried[pitch][0] - pieces))
    got, joints = bake(tool, kind, base, best)
    folder = ROOT / "assets/constructions" / kind
    dressing = folder / f"{kind}.dressing.ron"
    if not dressing.exists():
        shutil.copy(folder.parent / base / f"{base}.dressing.ron", dressing)
    return {"kind": kind, "from": base, "asked": pieces, "pieces": got, "joints": joints, "masonry_m": round(best, 4),
            "bytes": (folder / f"{kind}.construction.ron").stat().st_size, "bakes": len(tried), "refused": refused,
            "seconds": round(time.monotonic() - began, 1)}


def buildings(level: dict) -> list[dict]:
    return [i for i in level["instances"] if i["prototype"] in ("house", "hall")]


def dealt(level: dict) -> dict[str, str]:
    """Which kind each building becomes: the rammed ones by `rammed`, the rest spread by their share."""
    kinds, rams = COUNTS["kinds"], [ram["target"] for ram in RAMS[MAP]]
    if len(COUNTS["rammed"]) != len(rams):
        raise Failed(f"counts.json: `rammed` names {len(COUNTS['rammed'])} kinds, the rams are {len(rams)}")
    out = dict(zip(rams, COUNTS["rammed"]))
    left = {kind: row["buildings"] - COUNTS["rammed"].count(kind) for kind, row in kinds.items()}
    base = {i["id"]: {"house": "house_1", "hall": "hall_1"}[i["prototype"]] for i in buildings(level)}
    for name, stands in sorted(base.items()):
        if name not in out:
            fits = [kind for kind in kinds if kinds[kind]["from"] == stands and left[kind] > 0]
            if not fits:
                raise Failed(f"counts.json: no kind cut from {stands} is left for {name}")
            out[name] = max(fits, key=lambda kind: left[kind] / kinds[kind]["buildings"])
            left[out[name]] -= 1
    wrong = [name for name, kind in out.items() if kinds[kind]["from"] != base[name]]
    if wrong or any(left.values()):
        raise Failed(f"counts.json: cut from another building than stands there: {wrong}; unplaced or overdrawn: "
                     f"{ {kind: n for kind, n in left.items() if n} } of {len(base)} buildings")
    return out


def root_c(kinds: dict[str, str]) -> Path:
    """An asset root that is the checkout's but for the new map's buildings."""
    top = ROOT / "tmp/village-root-c"
    shutil.rmtree(top, ignore_errors=True)
    assets, shipped = top / "assets", ROOT / "assets"
    (assets / "maps" / MAP).mkdir(parents=True)
    for source, into, skip in ((shipped, assets, {"maps"}), (shipped / "maps" / MAP, assets / "maps" / MAP,
                                                             {"level.json", "prototypes.ron"})):
        for entry in source.iterdir():
            if entry.name not in skip:
                (into / entry.name).symlink_to(entry)
    level = json.loads((shipped / "maps" / MAP / "level.json").read_text())
    for instance in buildings(level):
        instance["prototype"] = kinds[instance["id"]]
    (assets / "maps" / MAP / "level.json").write_text(json.dumps(level))
    kept = [line for line in (shipped / "maps" / MAP / "prototypes.ron").read_text().splitlines()
            if not re.match(r'\s*"(house|hall)":', line)]
    opens = kept.index("{") + 1
    kept[opens:opens] = [f'    "{kind}": Construction(asset: "{kind}"),' for kind in COUNTS["kinds"]]
    (assets / "maps" / MAP / "prototypes.ron").write_text("\n".join(kept) + "\n")
    return top


def refused_site(server: Path, root: Path, out: Path) -> str | None:
    """The kind that cannot stand where the map puts it, or none: the server starts."""
    log = out / "stands.log"
    with log.open("w") as sink:
        child = subprocess.Popen(["taskset", "-c", SERVER_CPUS, str(server)], env=peer_env(root, {
            "OVERMATCH_SERVER_BIND": "127.0.0.1"}), stdout=sink, stderr=subprocess.STDOUT)
    try:
        wait_for(log, "listening", child, 120)
        return None
    except Failed as error:
        found = re.search(r"instance \S+ of (\S+) cannot stand on its ground", log.read_text(errors="replace"))
        if not found:
            raise Failed(f"the cut map does not load: {error}") from error
        return found[1]
    finally:
        child.kill()
        child.wait()


def cut(lane_bin: Path, out: Path) -> Path:
    level = json.loads((ROOT / "assets/maps" / MAP / "level.json").read_text())
    kinds = dealt(level)
    specs, kept = ROOT / "tools/constructions", ROOT / "tools/constructions-kept"
    if not kept.exists():
        shutil.copytree(specs, kept)
    tool, rows = lane_bin / "bake-constructions", {}
    try:
        for kind, row in COUNTS["kinds"].items():
            rows[kind] = cut_kind(tool, kind, row["from"], row["pieces"])
            print("cut", json.dumps(rows[kind]), flush=True)
        root = root_c(kinds)
        for _ in range(6):
            bad = refused_site(lane_bin / "overmatch-server", root, out)
            if bad is None:
                break
            row = COUNTS["kinds"][bad]
            print(f"cut: {bad} cannot stand somewhere on the map; cut again a little coarser", flush=True)
            rows[bad] = cut_kind(tool, bad, row["from"], round(rows[bad]["pieces"] * 0.96))
        else:
            raise Failed(f"{bad} still cannot stand on the map's ground")
    finally:
        shutil.rmtree(specs)
        shutil.copytree(kept, specs)
    (out / "cut.json").write_text(json.dumps({"kinds": rows, "dealt": kinds}, indent=1) + "\n")
    return root


def standing(root: Path, map_name: str) -> dict:
    """What the map stands up: constructions, pieces and joints, from the files the server reads."""
    level = json.loads((root / "assets/maps" / map_name / "level.json").read_text())
    library = (root / "assets/maps" / map_name / "prototypes.ron").read_text()
    asset = dict(re.findall(r'"([^"]+)":\s*Construction\(asset:\s*"([^"]+)"\)', library))
    placed = collections.Counter(asset[i["prototype"]] for i in level["instances"] if i["prototype"] in asset)
    size = {}
    for name in placed:
        text = (root / "assets/constructions" / name / f"{name}.construction.ron").read_text()
        size[name] = (len(re.findall(r"^\s*(?:Construction)?Chunk\(", text, re.M)),
                      len(re.findall(r"^\s*(?:Construction)?Joint\(", text, re.M)))
    houses = {name: n for name, n in placed.items() if name != "fir_1"}
    return {"sites": sum(placed.values()), "buildings": sum(houses.values()), "kinds": len(placed),
            "pieces": sum(n * size[name][0] for name, n in placed.items()),
            "building_pieces": sum(n * size[name][0] for name, n in houses.items()),
            "joints": sum(n * size[name][1] for name, n in placed.items()),
            "file_mb": sum((root / "assets/constructions" / name / f"{name}.construction.ron").stat().st_size
                           for name in placed) / 1e6}


# ---------------------------------------------------------------------------------------- the line


def relay(listen: int, server: int, rows: Path) -> None:
    """A thin line between one client and the server: each way `mbit_s` with a queue of `queue_ms`, past
    which a packet is dropped, then `one_way_ms`. A row every 0.1 s: wall time, bytes in, out and dropped
    toward the client, bytes out toward the server, the queue's wait. Bytes include the IP and UDP headers."""
    line = COUNTS["line"]
    rate, wait, delay = line["mbit_s"] * 1e6 / 8, line["queue_ms"] / 1e3, line["one_way_ms"] / 1e3
    near, far = (socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(2))
    for sock in (near, far):
        sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 23)
        sock.setblocking(False)
    near.bind(("127.0.0.1", listen))
    far.connect(("127.0.0.1", server))
    client, due, order = None, [], 0
    free = {far: 0.0, near: 0.0}
    seen = dict.fromkeys(("down_in", "down_out", "dropped", "up_out"), 0)
    after = time.time()
    with rows.open("w") as sink:
        while True:
            now = time.time()
            if now >= after:
                sink.write(json.dumps({"t": round(now, 3), **seen, "wait_ms": round(1e3 * max(0.0, free[far] - now), 1)}) + "\n")
                sink.flush()
                seen, after = dict.fromkeys(seen, 0), now + 0.1
            while due and due[0][0] <= now:
                _, _, source, data = heapq.heappop(due)
                try:
                    if source is far:
                        near.sendto(data, client)
                        seen["down_out"] += len(data) + UDP_IP_BYTES
                    else:
                        far.send(data)
                        seen["up_out"] += len(data) + UDP_IP_BYTES
                except OSError:
                    pass  # an ended peer
            ready, _, _ = select.select([near, far], [], [], max(0.0, min([after] + [d[0] for d in due[:1]]) - time.time()))
            for source in ready:
                while True:
                    try:
                        data, peer = source.recvfrom(65536)
                    except OSError:
                        break
                    now, size = time.time(), len(data) + UDP_IP_BYTES
                    if source is near:
                        client = peer
                    else:
                        seen["down_in"] += size
                    starts = max(now, free[source])
                    if starts - now > wait:
                        if source is far:
                            seen["dropped"] += size
                        continue
                    free[source], order = starts + size / rate, order + 1
                    heapq.heappush(due, (free[source] + delay, order, source, data))


# --------------------------------------------------------------------------------------- the runs


def peer_env(root: Path, levers: dict[str, str]) -> dict[str, str]:
    """No inherited lever, window or sound enters a run."""
    env = {k: v for k, v in os.environ.items() if not k.startswith(("OVERMATCH_", "SPIKE_", "VILLAGE_"))}
    return env | {"OVERMATCH_UNATTENDED": "1", "NO_COLOR": "1", "BEVY_ASSET_ROOT": str(root)} | levers


def alive(log: Path, child: subprocess.Popen) -> None:
    if child.poll() is not None:
        raise Failed(f"{log.name}: the process ended ({child.returncode}):\n"
                     + "\n".join(log.read_text(errors="replace").splitlines()[-12:])[-2500:])


def wait_for(log: Path, text: str, child: subprocess.Popen, within_s: float) -> float:
    began = time.monotonic()
    while text not in log.read_text(errors="replace"):
        alive(log, child)
        if time.monotonic() - began > within_s:
            raise Failed(f"{log.name}: no {text!r} in {within_s} s")
        time.sleep(0.05)
    return time.time()


def load_of(child: subprocess.Popen) -> dict[str, float]:
    """A process now: its memory, MB, the processor time it has used, s, and the wall clock."""
    proc = Path(f"/proc/{child.pid}")
    rss_kb = int(re.search(r"^VmRSS:\s+(\d+)", (proc / "status").read_text(), re.M)[1])
    ticks = (proc / "stat").read_text().rpartition(")")[2].split()[11:13]
    return {"rss_mb": rss_kb / 1024, "cpu_s": sum(map(int, ticks)) / os.sysconf("SC_CLK_TCK"), "at": time.time()}


class Session:
    """One server and its clients, each on its own cores, every log and time kept under `out`."""

    def __init__(self, arm: str, binaries: Path, root: Path, out: Path):
        self.binaries, self.root, self.out = binaries, root, out
        self.facts: dict = {"arm": arm, "spawned": {}, "load": {}}
        self.children: dict[str, subprocess.Popen] = {}
        out.mkdir(parents=True)

    def __enter__(self):
        return self

    def start(self, name: str, cpus: str, command: list[str], env: dict[str, str]) -> None:
        with (self.out / f"{name}.log").open("w") as sink:
            self.facts["spawned"][name] = time.time()
            # A child takes its cores before it reads how many it has.
            self.children[name] = subprocess.Popen(["taskset", "-c", cpus, *command], env=env, stdout=sink,
                                                   stderr=subprocess.STDOUT)

    def server(self, levers: dict[str, str]) -> Path:
        self.start("server", SERVER_CPUS, [str(self.binaries / "overmatch-server")], peer_env(self.root, {
            "OVERMATCH_SERVER_BIND": "127.0.0.1", "OVERMATCH_SERVER_STATS_S": "1", **levers}))
        log = self.out / "server.log"
        wait_for(log, "listening", self.children["server"], 120)
        return log

    def client(self, name: str, k: int, port: int, levers: dict[str, str]) -> None:
        script = self.out / f"{name}.harness.ron"
        script.write_text(f'(tank: "{client_tank(k)}", duration_s: 600, drive: Idle)\n')
        self.start(name, CLIENT_CPUS, [str(self.binaries / "overmatch")], peer_env(self.root, {
            "OVERMATCH_WINDOW": "headless", "OVERMATCH_SERVER": f"127.0.0.1:{port}", "OVERMATCH_HARNESS": str(script),
            "OVERMATCH_CONFIG_DIR": str(self.out / f"{name}-config"),
            "SPIKE_FRAME_COST": str(self.out / f"{name}-frames.jsonl"), **levers}))

    def line(self) -> None:
        self.start("line", CLIENT_CPUS, [sys.executable, str(Path(__file__).resolve()), "relay", str(FAR_PORT), str(PORT),
                                         str(self.out / "line.jsonl")], dict(os.environ))

    def until(self, at: float) -> None:
        while time.time() < at:
            for name, child in self.children.items():
                alive(self.out / f"{name}.log", child)
            time.sleep(0.2)

    def remember(self, when: str) -> None:
        for name, child in self.children.items():
            if name != "line":
                self.facts["load"].setdefault(name, {})[when] = load_of(child)

    def __exit__(self, *_):
        for child in reversed(self.children.values()):
            child.kill()
            child.wait()
        (self.out / "facts.json").write_text(json.dumps(self.facts, indent=1) + "\n")


def harness(arm: str, nudge: tuple[float, float]) -> str:
    poses = []
    for ram in RAMS[ARMS[arm]]:
        half = math.radians(ram["turn_deg"]) / 2
        (x, z), (s, c) = ram["at"], (math.sin(half), math.cos(half))
        poses.append(f"(at: ({x:.3f}, {z:.3f}), rot: (0.000000, {s:.6f}, 0.000000, {c:.6f}))")
    moved = f", spawn_nudge_m: ({nudge[0]}, {nudge[1]})" if any(nudge) else ""
    return (f"(server_drives: true, drive: Park(throttle_s: {DRIVE_S}, hold_m_s: Hold({HOLD_M_S})), "
            f"aim: Sweep(radius_m: 800, rate_rad_s: 1.28), spawn_poses: [{', '.join(poses)}]{moved})")


def match(arm: str, binaries: Path, root: Path, nudge: tuple[float, float], out: Path) -> None:
    rams = RAMS[ARMS[arm]]
    with Session(arm, binaries, root, out) as run:
        script = out / "server.harness.ron"
        script.write_text(harness(arm, nudge) + "\n")
        recipe = {"tanks": len(rams), "events": [{"at_s": 1000000.0, "instances": [ram["target"] for ram in rams]}]}
        log = run.server({"OVERMATCH_LOADTEST": json.dumps(recipe, separators=(",", ":")),
                          "OVERMATCH_BOT": str(len(rams) - 1), "OVERMATCH_HARNESS": str(script)})
        run.client("player", 0, PORT, {})
        began = wait_for(log, "loadtest {", run.children["server"], 120)
        run.facts["began"] = began
        for when, at in (("began", 0.5), ("moved", LEAD_S), ("still", STILL_S), ("broken", JOIN_S)):
            run.until(began + at)
            run.remember(when)
        run.line()
        time.sleep(0.5)
        run.client("joiner", 1, FAR_PORT, {})
        run.until(began + END_S - 20)
        run.remember("joined")
        run.until(began + END_S)
        run.remember("end")


def awake(binaries: Path, nudge: tuple[float, float], out: Path) -> None:
    rams = RAMS[MAP]
    with Session("B", binaries, ROOT, out) as run:
        script = out / "server.harness.ron"
        script.write_text(harness("B", nudge) + "\n")
        recipe = {"tanks": len(rams), "events": [{"at_s": 1000000.0, "instances": [ram["target"] for ram in rams]}]}
        log = run.server({"OVERMATCH_LOADTEST": json.dumps(recipe, separators=(",", ":")),
                          "OVERMATCH_BOT": str(len(rams) - 1), "OVERMATCH_HARNESS": str(script),
                          "VILLAGE_STILL_AIM_S": str(STILL_AIM_S)})
        run.client("player", 0, PORT, {})
        run.until(wait_for(log, "loadtest {", run.children["server"], 120) + AWAKE_END_S)


def run_awake(args: argparse.Namespace) -> int:
    failed = 0
    for k, nudge in enumerate(NUDGES_M):
        folder = args.out / f"awake-{k}"
        print(f"{datetime.now():%H:%M:%S} {folder.name}", flush=True)
        try:
            awake(args.lane_bin, nudge, folder)
            seen = [row for row in village((folder / "server.log").read_text(errors="replace")) if row["part"] == "awake"]
            last = max((row["s"] for row in seen), default=None)
            print(f"  read to {last} s, bodies awake then: {sum(row['s'] == last for row in seen)}", flush=True)
        except (Failed, OSError) as error:
            failed = 1
            print(f"FAILED {folder.name}: {error}", flush=True)
    return failed


def next_battle(arm: str, binaries: Path, root: Path, out: Path) -> None:
    short = {"VILLAGE_COMBAT_S": str(NEXT_COMBAT_S)}
    with Session(arm, binaries, root, out) as run:
        run.server(short)
        run.line()
        time.sleep(0.5)
        run.remember("standing")
        run.client("joiner", 0, FAR_PORT, short)
        wait_for(out / "joiner.log", "client: connected", run.children["joiner"], 120)
        run.until(time.time() + NEXT_END_S)
        run.remember("end")


# ------------------------------------------------------------------------------------- the reading


STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+\w+ \S+: (.*)$")
SERVER_STEPS = {"build and first read of the map": "server: build:", "tank kinds": "tank kinds read and checked",
                "land and second read": "terrain: height grid", "constructions placed": "scatter:",
                "listening": "server: starting, listening"}
CLIENT_STEPS = {"build and first read of the map": "client: build:", "tank kinds": "tank kinds read and checked",
                "land and second read": "terrain: height grid", "constructions placed": "scatter:",
                "ready to connect": "client: ready", "connected": "client: connected", "own tank": "client: own tank"}


def stamped(text: str) -> list[tuple[float, str]]:
    return [(datetime.fromisoformat(m[1].replace("Z", "+00:00")).timestamp(), m[2])
            for m in map(STAMP.match, text.splitlines()) if m]


def steps(text: str, wanted: dict[str, str], since: float) -> dict[str, float]:
    rows = stamped(text)
    out = {}
    for name, start in wanted.items():
        at = next((at for at, line in rows if start in line), None)
        if at is not None:
            out[name] = at - since
    return out


def village(text: str) -> list[dict]:
    return [json.loads(line[len("village "):]) for line in text.splitlines() if line.startswith("village {")]


def tick_window(ticks: list[dict], low: float, high: float) -> dict | None:
    chosen = [t for t in ticks if low <= t["elapsed_s"] < high]
    if not chosen:
        return None
    us = sorted(t["tick_us"] for t in chosen)
    worst = max(chosen, key=lambda t: t["tick_us"])
    parts = sorted(grouped(ram_parts(worst)).items(), key=lambda part: -part[1])[:5]
    mean = sorted(grouped(mean_parts(chosen)).items(), key=lambda part: -part[1])[:5]
    return {"ticks": len(us), "mean_ms": statistics.fmean(us) / 1e3, "p95_ms": us[math.ceil(0.95 * len(us)) - 1] / 1e3,
            "max_ms": us[-1] / 1e3, "over_budget": sum(t["tick_us"] > t["dt_s"] * 1e6 for t in chosen),
            "worst_at_s": worst["elapsed_s"], "worst_parts_ms": {k: v / 1e3 for k, v in parts},
            "mean_parts_ms": {k: v / 1e3 for k, v in mean}}


def frames(path: Path) -> list[tuple[float, float]]:
    if not path.exists():
        return []
    rows = []
    for line in path.read_text().splitlines():
        try:
            row = json.loads(line)
        except ValueError:
            continue  # the last line of a killed client
        if "frame_ms" in row:
            rows.append((row["t"], row["frame_ms"]))
    return rows


def joined(folder: Path, facts: dict) -> dict:
    """The joining client over the thin line: its load, the line's burst, what it then held."""
    text = (folder / "joiner.log").read_text(errors="replace")
    since = facts["spawned"]["joiner"]
    out: dict = {"load_s": steps(text, CLIENT_STEPS, since),
                 "parts": [row for row in village(text) if row["part"] != "world_again"]}
    if "connected" not in out["load_s"]:
        return out | {"failed": "never connected: " + " | ".join(text.splitlines()[-3:])[-600:]}
    asked, linked = (since + out["load_s"][k] for k in ("ready to connect", "connected"))
    rows = [json.loads(line) for line in (folder / "line.jsonl").read_text().splitlines()[:-1]]
    rows = [row for row in rows if row["t"] > asked]
    steady = statistics.median([row["down_out"] for row in rows if linked + 12 < row["t"]] or [0])
    # The burst: from the request until the line first carries no more than twice its steady load (and 20 kB/s) for 1 s.
    end = next((k for k in range(len(rows)) if rows[k]["t"] > linked
                and all(row["down_out"] <= 2 * steady + 2000 for row in rows[k:k + 10])), len(rows) - 1)
    burst = rows[:end + 1]
    held = [(at, *map(int, re.findall(r"\d+", line))) for at, line in stamped(text) if line.startswith("village holds")]
    first = [row for row in held if row[0] < linked + 12]
    out |= {"burst_kb": sum(row["down_out"] for row in burst) / 1e3, "burst_s": burst[-1]["t"] - asked,
            "sent_kb": sum(row["down_in"] for row in burst) / 1e3, "dropped_kb": sum(row["dropped"] for row in burst) / 1e3,
            "steady_kb_s": 10 * steady / 1e3, "longest_wait_ms": max(row["wait_ms"] for row in burst),
            "holds": list(first[-1][1:]) if first else [0, 0], "holds_after_s": first[-1][0] - linked if first else 0.0}
    # Frames count from the app's own start; the log's first stamp stands for it.
    rows = frames(folder / "joiner-frames.client.jsonl")
    start = stamped(text)[0][0]
    after = [ms for t, ms in rows if linked < t + start < linked + 12]
    late = [ms for t, ms in rows if t + start > linked + 12]
    if after and late:
        out |= {"worst_frame_ms": max(after), "frame_ms": statistics.fmean(late)}
    return out


def read_match(folder: Path) -> dict:
    facts = json.loads((folder / "facts.json").read_text())
    text = (folder / "server.log").read_text(errors="replace")
    spawned = facts["spawned"]
    stats = [row for _, row in stats_rows(text) if "loadtest" in row]
    running = [row for row in stats if row["loadtest"]["elapsed_s"] is not None]
    ticks, sends = read_tick_samples([row["loadtest"] for row in running], None)
    dt = ticks[0]["dt_s"]
    joiner = joined(folder, facts)
    linked = spawned["joiner"] + joiner["load_s"]["connected"] - facts["began"] if "connected" in joiner["load_s"] else None
    series = [{"at_s": row["loadtest"]["elapsed_s"], "links": {link["link"]: link["bytes_per_s"] for link in row["send_clients"]},
               "live": row["debris"]["live"], "sleeping": row["debris"]["sleeping"], "frozen": row["debris"]["frozen"],
               "bodies": row["loadtest"]["awake_bodies"], "loose": row["loadtest"]["construction_pieces"],
               "entities": row["entities"], "rss_mb": row["rss_mb"], "cpu_pct": row["cpu_pct"],
               "tick_ms": row["tick_us"]["max"] / 1e3, "send_ms": row["send_us"]["max"] / 1e3 if row["send_us"] else None}
              for row in running]
    player = next(iter(series[0]["links"]), None)
    sent = lambda low, high: [p["links"][player] / 1e3 for p in series if low <= p["at_s"] < high and player in p["links"]]  # noqa: E731
    fall, still = sent(LEAD_S, STILL_S), sent(STILL_S, JOIN_S)
    broken = [p for p in series if p["at_s"] <= JOIN_S][-1]
    targets = {t["id"]: [t["falls"], t["chunks"]] for t in running[-1]["loadtest"]["targets"]}
    if joiner.get("burst_s") is not None:
        at = [send["us"] / 1e3 for send in sends if linked - 1 <= send["tick"] * dt <= linked + 5]
        joiner["server_send_max_ms"] = max(at, default=0.0)
    player_text = (folder / "player.log").read_text(errors="replace")
    return {
        "arm": facts["arm"], "server_load_s": steps(text, SERVER_STEPS, spawned["server"]),
        "server_parts": [row for row in village(text) if row["part"] != "world_again"],
        "client_load_s": steps(player_text, CLIENT_STEPS, spawned["player"]), "client_parts": village(player_text),
        "standing": {key: series[0][key] for key in ("entities", "rss_mb")},
        "tick": {"standing": tick_window(ticks, 0.5, LEAD_S), "falling": tick_window(ticks, LEAD_S, STILL_S),
                 "rubble at rest": tick_window(ticks, STILL_S, JOIN_S),
                 "the join": tick_window(ticks, linked - 1, linked + 5) if linked else None},
        "broken": {key: broken[key] for key in ("live", "sleeping", "frozen", "loose", "entities", "rss_mb")}
        | {"moving": broken["live"] - broken["sleeping"], "awake_peak": max(p["bodies"] for p in series),
           "joints": running[-1]["construction"]["separated_joints"],
           "departed": running[-1]["construction"]["departed_chunks"], "rammed": targets},
        "player_kb_s": {"falling mean": statistics.fmean(fall), "falling most": max(fall), "at rest": statistics.fmean(still),
                        "falling total kb": sum(fall)},
        "send_ms": max((p["send_ms"] or 0) for p in series if p["at_s"] < JOIN_S), "joiner": joiner,
        "load": facts["load"], "player_cores": shares(facts["load"]["player"]), "joiner_cores": shares(facts["load"].get("joiner", {})),
        "player_frames_ms": match_frames(folder, player_text, facts["began"]), "series": series,
    }


def shares(load: dict[str, dict]) -> dict[str, float]:
    """The cores a process kept busy between one remembered moment and the next, named by the later."""
    marks = list(load.items())
    return {name: (b["cpu_s"] - a["cpu_s"]) / (b["at"] - a["at"]) for (_, a), (name, b) in zip(marks, marks[1:])}


def match_frames(folder: Path, text: str, began: float) -> dict[str, float]:
    """The player's frames by the match's windows, each mean but the worst while houses fall."""
    start = stamped(text)[0][0]
    rows = [(start + t - began, ms) for t, ms in frames(folder / "player-frames.client.jsonl")]
    span = lambda low, high: [ms for at, ms in rows if low <= at < high] or [math.nan]  # noqa: E731
    return {"standing": statistics.fmean(span(0.5, LEAD_S)), "falling": statistics.fmean(span(LEAD_S, STILL_S)),
            "falling worst": max(span(LEAD_S, STILL_S)), "at rest": statistics.fmean(span(STILL_S, JOIN_S))}


def read_next(folder: Path) -> dict:
    facts = json.loads((folder / "facts.json").read_text())
    text = (folder / "server.log").read_text(errors="replace")
    again = [row for row in village(text) if row["part"] == "world_again"]
    sited = [row for row in village(text) if row["part"] == "place"][1:]
    # A next Battle's log line is written in the tick that builds its world, whose stats line is the next.
    ticks, dropped, begun, wait = [], [], set(), False
    for line in text.splitlines():
        number = re.search(r"server: Battle (\d+) ", line)
        if number and int(number[1]) > 1 and number[1] not in begun:
            begun.add(number[1])
            wait = True
        elif wait and "server_stats {" in line:
            row = json.loads(line[line.index("server_stats {") + 13:])
            ticks.append(row["tick_us"]["max"] / 1e3)
            dropped.append(row["wall"]["discarded_ms"])
            wait = False
    client = [row for row in village((folder / "joiner.log").read_text(errors="replace")) if row["part"] == "world_again"]
    return {"arm": facts["arm"], "server_ms": [row["ms"] for row in again], "cleared_ms": [row["cleared_ms"] for row in again],
            "place_ms": [row["ms"] for row in sited], "client_ms": [row["ms"] for row in client],
            "tick_max_ms": ticks, "discarded_ms": dropped, "joiner": joined(folder, facts), "load": facts["load"]}


def pick(row: object, path: str) -> float | None:
    for key in path.split("/"):
        if isinstance(row, list):
            row = row[int(key)] if len(row) > int(key) else None
        else:
            row = row.get(key) if isinstance(row, dict) else None
        if row is None:
            return None
    return float(row)


MATCH_ROWS = [
    ("server start: to first map read, s", "server_load_s/build and first read of the map"),
    ("server start: to listening, s", "server_load_s/listening"),
    ("  reading and checking the kinds, first time, ms", "server_parts/0/ms"),
    ("  no two solids overlap, ms", "clearance"),
    ("  placing the constructions, ms", "place"),
    ("client start: to ready to connect, s", "client_load_s/ready to connect"),
    ("server memory, all standing, MB", "standing/rss_mb"),
    ("server memory, ten rammed, MB", "broken/rss_mb"),
    ("server entities, all standing", "standing/entities"),
    ("client memory, all standing, MB (no graphics)", "load/player/began/rss_mb"),
    ("client memory, ten rammed, MB (no graphics)", "load/player/broken/rss_mb"),
    ("tick, all standing, mean ms", "tick/standing/mean_ms"),
    ("tick, houses falling, mean ms", "tick/falling/mean_ms"),
    ("tick, houses falling, p95 ms", "tick/falling/p95_ms"),
    ("tick, houses falling, worst ms", "tick/falling/max_ms"),
    ("ticks over 31.25 ms while falling", "tick/falling/over_budget"),
    ("tick, rubble at rest, mean ms", "tick/rubble at rest/mean_ms"),
    ("pieces fallen", "broken/departed"),
    ("bonds broken", "broken/joints"),
    ("bodies awake, most", "broken/awake_peak"),
    ("loose groups at rest as the second player starts", "broken/frozen"),
    ("loose groups still moving then", "broken/moving"),
    ("one send, worst ms", "send_ms"),
    ("to a player while houses fall, kB/s mean", "player_kb_s/falling mean"),
    ("to a player while houses fall, kB/s most", "player_kb_s/falling most"),
    ("to a player with the rubble at rest, kB/s", "player_kb_s/at rest"),
    ("client frame without drawing, all standing, ms (2 at least)", "player_frames_ms/standing"),
    ("client frame without drawing, rubble at rest, ms", "player_frames_ms/at rest"),
    ("client frame without drawing, worst while falling, ms", "player_frames_ms/falling worst"),
    ("client, cores busy, all standing", "player_cores/moved"),
    ("client, cores busy, rubble at rest", "player_cores/broken"),
    ("JOIN after the rams: over the line, kB", "joiner/burst_kb"),
    ("JOIN: sent by the server, kB", "joiner/sent_kb"),
    ("JOIN: dropped by the full line, kB", "joiner/dropped_kb"),
    ("JOIN: until the line is quiet, s", "joiner/burst_s"),
    ("JOIN: until the broken world is whole, s after connecting", "joiner/holds_after_s"),
    ("JOIN: loose groups held", "joiner/holds/0"),
    ("JOIN: record entries held", "joiner/holds/1"),
    ("JOIN: the client's worst frame, ms", "joiner/worst_frame_ms"),
    ("JOIN: the client's frame after it, mean ms", "joiner/frame_ms"),
    ("JOIN: the server's worst tick, ms", "tick/the join/max_ms"),
    ("JOIN: the server's worst send, ms", "joiner/server_send_max_ms"),
]
NEXT_ROWS = [
    ("the whole new world, server, ms", "server_ms/0"), ("  clearing the old one, ms", "cleared_ms/0"),
    ("  placing the constructions, ms", "place_ms/0"), ("the tick that holds it, ms", "tick_max_ms/0"),
    ("time the server then dropped, ms", "discarded_ms/0"), ("the whole new world, client, ms", "client_ms/0"),
    ("server memory, all standing, MB", "load/server/standing/rss_mb"),
    ("server memory after two more Battles, MB", "load/server/end/rss_mb"),
    ("JOIN the untouched world: over the line, kB", "joiner/burst_kb"), ("JOIN: until the line is quiet, s", "joiner/burst_s"),
    ("JOIN: the client's worst frame, ms", "joiner/worst_frame_ms"),
]


def table(title: str, runs: list[dict], rows: list[tuple[str, str]]) -> list[str]:
    """Medians over an arm's runs, least and most in brackets, and the two differences of the medians."""
    lines = ["", f"## {title}", "", "| | A old map | B new map, today's cut | C new map, planned cut | B - A * | C - B |",
             "|---|---|---|---|---|---|"]
    form = lambda v: f"{v:,.0f}" if abs(v) >= 100 else f"{v:.1f}" if abs(v) >= 10 else f"{v:.2f}"  # noqa: E731
    for name, path in rows:
        cells, middle = [], {}
        for arm in ARMS:
            values = sorted(v for v in (part(run, path) for run in runs if run["arm"] == arm) if v is not None)
            if not values:
                cells.append("-")
                continue
            middle[arm] = statistics.median(values)
            cells.append(form(middle[arm]) + (f" ({form(values[0])} to {form(values[-1])})" if len(values) > 1 else ""))
        for low, high in (("A", "B"), ("B", "C")):
            cells.append(f"{middle[high] - middle[low]:+,.2f}" if {low, high} <= middle.keys() else "-")
        lines.append(f"| {name} | " + " | ".join(cells) + " |")
    return lines


def part(run: dict, path: str) -> float | None:
    if path in ("clearance", "place"):
        return next((row["ms"] for row in run["server_parts"] if row["part"] == path), None)
    return pick(run, path)


def report(out: Path) -> str:
    matches, nexts, broken = [], [], []
    for folder in sorted(out.glob("match-*")) + sorted(out.glob("next-*")):
        try:
            (matches if folder.name.startswith("match") else nexts).append(
                (read_match if folder.name.startswith("match") else read_next)(folder))
        except Exception as error:  # noqa: BLE001 - one run that does not read hides none of the others
            broken.append(f"{folder.name}: {type(error).__name__}: {error}")
    facts = json.loads((out / "arms.json").read_text())
    lines = ["# The village, houses as fine as planned", "",
             "One hosted machine: the server on two of its four cores, the clients on the other two. Compare arms, never "
             "take a tick here for the hosted server's. Median of the runs (least to most).",
             "", f"\\* B - A is the map **and** the difference of the two builds: A is `{facts['A']['build']}`, B and C are "
             f"`{facts['B']['build']}`. C - B is one build, so the finer houses alone."]
    lines += [f"- **does not read:** {row}" for row in broken]
    lines += ["", "| | " + " | ".join(ARMS) + " |", "|---|---|---|---|"]
    for name, key in (("constructions", "sites"), ("buildings", "buildings"), ("pieces standing", "pieces"),
                      ("  in buildings", "building_pieces"), ("bonds", "joints"), ("kinds' files, MB", "file_mb")):
        lines.append(f"| {name} | " + " | ".join(f"{facts[arm]['standing'][key]:,.6g}" if arm in facts else "-" for arm in ARMS) + " |")
    if (out / "cut.json").exists():
        lines += ["", "| kind | cut from | asked | pieces | bonds | masonry pitch, m | file, MB |", "|---|---|---|---|---|---|---|"]
        lines += [f"| {r['kind']} | {r['from']} | {r['asked']} | {r['pieces']} | {r['joints']} | {r['masonry_m']} | {r['bytes'] / 1e6:.2f} |"
                  for r in json.loads((out / "cut.json").read_text())["kinds"].values()]
    lines += table("A match with ten houses rammed, then a second player", matches, MATCH_ROWS)
    lines += table("The next Battle, every construction sited again", nexts, NEXT_ROWS)
    lines += ["", "## Who shares its kind's rest state", "",
              "Per kind: sites sharing | solving their own | ms a sharing site | ms a solving site | within 1 mm of level | "
              "within 2 cm | farthest from level, m", ""]
    for arm in ARMS:
        run = next((run for run in matches if run["arm"] == arm), None)
        sites = next((row["sites"] for row in run["server_parts"] if row["part"] == "place"), {}) if run else {}
        for kind, row in sites.items():
            lines.append(f"- {arm} {kind}: {row[0]:.0f} | {row[1]:.0f} | {row[2] / max(row[0], 1):.2f} | "
                         f"{row[3] / max(row[1], 1):.2f} | {row[4]:.0f} | {row[5]:.0f} | {row[6]:.4f}")
    lines += ["", "## Each match", ""]
    for run in matches:
        fall = run["tick"]["falling"]
        worst = ", ".join(f"{k} {v:.1f}" for k, v in fall["worst_parts_ms"].items())
        rammed = ", ".join(f"{name} {falls}/{chunks}" for name, (falls, chunks) in run["broken"]["rammed"].items())
        lines.append(f"- **{run['arm']}** worst tick {fall['max_ms']:.1f} ms at {fall['worst_at_s']:.1f} s ({worst}); "
                     f"pieces fallen of the rammed: {rammed}"
                     + (f"; JOIN FAILED: {run['joiner']['failed']}" if "failed" in run["joiner"] else ""))
    (out / "report.json").write_text(json.dumps({"arms": facts, "matches": matches, "next": nexts, "unread": broken}, indent=1) + "\n")
    (out / "report.md").write_text("\n".join(lines) + "\n")
    return "\n".join(lines)


def run_all(args: argparse.Namespace) -> int:
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    roots, failed = {"A": args.main_tree.resolve(), "B": ROOT}, []
    try:
        roots["C"] = cut(args.lane_bin, out)
    except Failed as error:
        failed.append("the cut")
        print(f"FAILED the cut, so no arm C: {error}", flush=True)
    bins = {"A": args.main_bin.resolve(), "B": args.lane_bin.resolve(), "C": args.lane_bin.resolve()}
    commit = lambda tree: subprocess.check_output(["git", "-C", str(tree), "rev-parse", "--short", "HEAD"], text=True).strip()  # noqa: E731
    facts = {arm: {"build": commit(roots["A"] if arm == "A" else ROOT), "standing": standing(roots[arm], ARMS[arm])}
             for arm in roots}
    (out / "arms.json").write_text(json.dumps(facts, indent=1) + "\n")

    def one(name: str, play) -> None:
        print(f"{datetime.now():%H:%M:%S} {name}", flush=True)
        try:
            play(out / name)
        except (Failed, OSError) as error:
            failed.append(name)
            print(f"FAILED {name}: {error}", flush=True)

    for k, order in enumerate(ORDER):
        for arm in filter(roots.get, order):
            one(f"match-{k}-{arm}", lambda folder, arm=arm, k=k: match(arm, bins[arm], roots[arm], NUDGES_M[k], folder))
    for k, order in enumerate(ORDER[:2]):
        for arm in filter(roots.get, order):
            one(f"next-{k}-{arm}", lambda folder, arm=arm: next_battle(arm, bins[arm], roots[arm], folder))
    print(report(out))
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    everything = sub.add_parser("all")
    everything.add_argument("--main-bin", type=Path, required=True)
    everything.add_argument("--main-tree", type=Path, required=True)
    alone = sub.add_parser("cut")
    still = sub.add_parser("awake")
    for command in (everything, alone, still):
        command.add_argument("--lane-bin", type=Path, required=True)
    for command in (everything, alone, still, sub.add_parser("read")):
        command.add_argument("--out", type=Path, required=True)
    thin = sub.add_parser("relay")
    thin.add_argument("listen", type=int)
    thin.add_argument("server", type=int)
    thin.add_argument("rows", type=Path)
    args = parser.parse_args()
    if args.cmd == "relay":
        relay(args.listen, args.server, args.rows)
    elif args.cmd == "cut":
        args.out.mkdir(parents=True, exist_ok=True)
        print(cut(args.lane_bin.resolve(), args.out.resolve()))
    elif args.cmd == "read":
        print(report(args.out))
    elif args.cmd == "awake":
        args.out, args.lane_bin = args.out.resolve(), args.lane_bin.resolve()
        return run_awake(args)
    else:
        args.out, args.lane_bin = args.out.resolve(), args.lane_bin.resolve()
        return run_all(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
