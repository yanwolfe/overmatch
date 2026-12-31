#!/usr/bin/env python3
"""The video game's destruction instrument (stdlib only).

Every run is on this machine, a server and its clients, and prices nothing: concurrent lanes and
this machine's cores make its timings a comparison at most. Prices are taken on the hosted
allocation by scripts/aws/harness.py's drives (scripts/aws/drive_price.py).

Real match: --schedule scripts/perf/match-collapse.json --tanks 30 --duration 60.

Each run brings its own houses (scripts/perf/ground.py). counts.json and result.json carry the name and
digest of the copy of the map they stand on.

Schedule times are seconds on the recorder's tick clock (src/net/loadtest.rs) from the server's
admission of the requested tank count into combat; one event breaks its houses together. Targets must remain
untouched until their event. The game's normal construction laws receive work derived
from each support's volume pool, including buried supports, then launch and replicate
the unsupported matter. This instruments collapse, rather than projectile effectiveness.

Every report row is a complete server stats period, with its own nearest-rank percentiles;
the first period straddling admission is omitted. Other tick work includes game systems
and engine scheduling outside PhysicsSchedule. Send bytes are attempted encrypted payload
bytes before transport; raw rows also retain send time, RSS and quota throttling.
A scheduled run saves every tick's stages, work counts and contact census, and each piece's rest
record (piece_census).
Ram: --ram scripts/perf/ram.json [--contact NAME] (every pass and contact, scripts/perf/proving.py).
No inherited OVERMATCH_ variable reaches any process of a run.
"""

import argparse
import collections
import contextlib
import errno
import json
import math
import os
from pathlib import Path

import sys
import re
import signal
import socket
import subprocess
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from trace_timing import tick_seconds
# Last, so none of its modules hides another's.
sys.path.append(str(Path(__file__).resolve().parents[1] / "prop"))
import ron

import ground
from online_cost import ANSI

ROOT = Path(__file__).resolve().parents[2]
# The binaries this script builds and runs unless --bin names others.
BIN = ROOT / "target/debug"
# A local server's address: the game's fixed port (src/net/client.rs, SERVER_PORT).
ENDPOINT = ("127.0.0.1", 5888)
# The same, as a client is told it (`OVERMATCH_SERVER`).
ADDRESS = "%s:%d" % ENDPOINT
# Resolution: the level ground a ram keeps before the construction, m, from the hull's nearest point as the
# server's `plan.runup_m`, and past it, as the speed, m/s, the observation (`deadline_s`) is driven at. The
# server plans both from the tank it admits, and a plan over either is refused (`ram_summary`); raise it then.
KEPT_BEFORE_M = 230
KEPT_PAST_M_S = 15
# DERIVED from the governed contact of the Tiger I of 1942, with its runup_margin of 2: the most that rolling
# and climb may take together of a tank's weight on a ram's ground. Where it climbed 4 to 7 m over 198 m of turf
# (0.063 to 0.078 in all) it reached 91 % of its governed speed; at 0.059 it reaches the 95 % the contact wants.
KEPT_RESISTANCE = 0.055
# Resolution: admit client capacity only with 90% frame-budget compliance and wall-slot coverage.
CLIENT_CAPACITY_SHARE = 0.9
# Resolution: one-second telemetry bins locate burst spikes without per-tick log traffic.
STATS_PERIOD_S = 1
# Resolution: bound the log reader's lag without busy-waiting beside the server.
POLL_S = 0.1
# The server's capture plan: one sky, so that two runs compare.
ONE_SKY = ROOT / "scripts/perf/one-sky.ron"


def port_free():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        try:
            sock.bind(ENDPOINT)
        except OSError as error:
            if error.errno != errno.EADDRINUSE:
                raise
            return False
    return True


def require_free_port():
    """Refuse a busy port before a child can fail, without contacting another server."""
    if not port_free():
        raise RuntimeError(f"UDP {ENDPOINT[1]} is taken by another local run")


@contextlib.contextmanager
def local_run(binaries, env, out):
    """One local run's processes, its files in `out`: `spawn(binary, log, extra)`, which starts one of
    `binaries` on `env` and `extra`, its output in the file `log`, and the list of what it started. However the
    run ends, what still runs is killed, the last started first, so none keeps the port from the next run."""
    children, logs = [], []

    def spawn(binary, path, extra, cwd=ROOT):
        logs.append(path.open("w"))
        children.append(subprocess.Popen([str(binaries / binary)], cwd=cwd, env=dict(env, **extra), stdout=logs[-1],
                                         stderr=subprocess.STDOUT))

    require_free_port()
    try:
        yield spawn, children
    except BaseException:
        print(f"RUN INVALID; logs: {out}", file=sys.stderr)
        raise
    finally:
        for child in reversed(children):
            if child.poll() is None:
                child.kill()
            child.wait()
        for log in logs:
            log.close()


def local_env(assets):
    """A local run's environment, on the asset root `assets`: no inherited measurement lever, window or
    sound enters it."""
    env = {k: v for k, v in os.environ.items() if not k.startswith(("OVERMATCH_", "SPIKE_"))}
    return dict(env, OVERMATCH_UNATTENDED="1", NO_COLOR="1", BEVY_ASSET_ROOT=str(assets))


def stated(path):
    """What a JSON file states; a slip in it names the file."""
    try:
        return json.loads(path.read_text())
    except ValueError as error:
        raise ValueError(f"{path}: {error}") from error


def recipe_for(path, tanks, stage):
    """The recorder's recipe for a schedule file, its houses brought onto `stage`."""
    value = stated(path)
    if not isinstance(value, dict) or set(value) != {"events"} or not isinstance(value["events"], list) or not value["events"]:
        raise ValueError(f"{path}: expected {{events: [{{at_s, kind, count}}, ...]}}")
    try:
        return dict(tanks=tanks, events=stage.fells(value["events"]))
    except ValueError as error:
        raise ValueError(f"{path}: {error}") from error


def match_rows(text, recipe):
    rows = []
    for number, line in enumerate(text.splitlines(), 1):
        line = ANSI.sub("", line)
        if "server_stats " not in line:
            continue
        try:
            row = json.loads(line.split("server_stats ", 1)[1])
            load = row["loadtest"]
            for key in ("sequence", "send_bytes", "awake_bodies", "construction_pieces", "constructions", "events_fired"):
                if type(load[key]) is not int or load[key] < 0:
                    raise ValueError(f"invalid loadtest.{key}")
            for key in ("tanks", "parted_tanks", "clients", "ticks"):
                if type(row[key]) is not int or row[key] < 0:
                    raise ValueError(f"invalid {key}")
            for key in ("period_s", "budget_us"):
                if not isinstance(row[key], (int, float)) or not math.isfinite(row[key]) or row[key] <= 0:
                    raise ValueError(f"missing positive {key}")
            if not isinstance(row["tick_hz"], (int, float)) or not math.isfinite(row["tick_hz"]) or row["tick_hz"] < 0:
                raise ValueError("missing nonnegative tick_hz")
            if load["elapsed_s"] is not None and (not isinstance(load["elapsed_s"], (int, float)) or not math.isfinite(load["elapsed_s"]) or load["elapsed_s"] < 0):
                raise ValueError("invalid loadtest.elapsed_s")
            if load["elapsed_s"] is not None and (not isinstance(load["window_start_s"], (int, float)) or not math.isfinite(load["window_start_s"]) or load["window_start_s"] >= load["elapsed_s"]):
                raise ValueError("invalid loadtest.window_start_s")
            if load["recipe"] != recipe:
                raise RuntimeError("server recipe differs from requested schedule/tanks")
            if load["sequence"] != len(rows) + 1:
                raise RuntimeError("missing, duplicated or reordered server stats window")
            rows.append(row)
        except (ValueError, KeyError, TypeError) as error:
            raise RuntimeError(f"server log line {number}: malformed/incompatible stats: {error}") from error
    return rows


def complete_windows(rows, recipe, duration, clients):
    """Keep whole server periods after admission; never estimate global percentiles from p95s."""
    active = [r for r in rows if r["loadtest"]["elapsed_s"] is not None]
    windows = []
    for row in active:
        load = row["loadtest"]
        elapsed = load["elapsed_s"]
        # The first stats period can straddle admission. It is retained in rows.json, but is not
        # a full workload window. Subsequent periods are contiguous and end at server timestamps.
        if load["window_start_s"] < 0:
            continue
        if row["tanks"] != recipe["tanks"] or row["clients"] != clients or not load["combat"]:
            raise RuntimeError("window lost its requested tank population, real link or combat")
        for key in ("period_s", "ticks", "budget_us", "cpu_pct", "tick_hz"):
            if not isinstance(row[key], (int, float)) or not math.isfinite(row[key]) or row[key] < 0:
                raise RuntimeError(f"window missing finite {key}")
        if row["ticks"] == 0 or row["period_s"] == 0:
            raise RuntimeError("window has no completed ticks or wall time")
        for key in ("tick_us", "physics_us", "send_us"):
            if row[key] is None or any(not isinstance(row[key][q], (int, float)) or not math.isfinite(row[key][q]) or row[key][q] < 0 for q in ("p50", "p95", "p99", "total")):
                raise RuntimeError(f"window missing {key} timing samples")
        if row["physics_us"]["total"] > row["tick_us"]["total"]:
            raise RuntimeError("physics total exceeds the containing fixed ticks")
        if windows:
            # Resolution: one microsecond allows f64 subtraction noise in monotonic clock edges.
            if abs(load["window_start_s"] - windows[-1]["loadtest"]["elapsed_s"]) > 1e-6:
                raise RuntimeError("incomplete/noncontiguous server windows")
        windows.append(row)
        if elapsed >= duration:
            break
    if not windows or windows[-1]["loadtest"]["elapsed_s"] < duration:
        return None
    last = windows[-1]["loadtest"]
    if last["events_fired"] != len(recipe["events"]):
        raise RuntimeError("schedule incomplete: not all events fired")
    expected = {i for e in recipe["events"] for i in e["instances"]}
    targets = {t["id"]: t for t in last["targets"]}
    if set(targets) != expected or any(t["falls"] == 0 for t in targets.values()):
        raise RuntimeError("schedule incomplete: each named construction must have a derived departure")
    return windows


def core_balance(row):
    """DERIVED two-state estimate: wall * clamp(2 - cpu/wall, 0, 1).

    This is actual one-thread wall only with exactly one/two active threads throughout.
    Process background CPU, waiting and wider pools violate that premise. Phase rankings apply
    the model to period totals; the tick estimate sums the server's per-tick estimates.
    """
    if "tick_cpu_us" not in row:
        # Historical traces predate the process phase clock; absence is not idle CPU.
        return ["unavailable"] * 5
    count = row["ticks"]
    if not count:
        return ["no ticks"] * 5
    wall = row["tick_us"]["total"]
    cpu = row["tick_cpu_us"]["total"]
    quota = row["quota_used_pct"]
    quota_text = f"{quota['Ok']:.1f}%" if "Ok" in quota else "n/a:" + quota["Err"]["absence"]
    estimates = {}
    for walls, cpus in [(row["phases_us"], row["phases_cpu_us"]),
                        ({name: row[name] for name in row["stages_cpu_us"]}, row["stages_cpu_us"])]:
        if walls.keys() != cpus.keys():
            raise ValueError("CPU/wall phase keys differ")
        for name, summary in walls.items():
            estimates[name] = min(summary["total"], max(0, 2 * summary["total"] - cpus[name]["total"]))
    top = sorted(estimates, key=estimates.get, reverse=True)[:3]
    return [f"{cpu / wall:.2f}" if wall else "no wall", quota_text,
            str(row["nr_throttled"]) if row["nr_throttled"] is not None else "n/a",
            f"{row['one_thread_estimate_us']['total'] / count / 1000:.3f}",
            ", ".join(f"{name.removesuffix('_us')} {estimates[name] / count / 1000:.3f}" for name in top)]


def report_core_balance(rows):
    print("DERIVED busy threads = tick process CPU / tick wall. One-thread estimates use a one/two-thread model; they are not measured single-thread time. Phase estimates use period totals and include exclusive leaves. Quota uses all process CPU, including outside ticks. Throttled periods are cgroup-wide.")
    print("| end s | tick mean ms | busy threads | quota used | throttled periods | one-thread estimate ms/tick | top 3 phase estimates ms/tick |")
    print("|---:|---:|---:|---:|---:|---:|---|")
    elapsed = 0
    for row in rows:
        elapsed += row.get("period_s", 0)
        end = row["loadtest"]["elapsed_s"] if "loadtest" in row else row.get("wall_s", elapsed)
        mean = row["tick_us"]["total"] / row["ticks"] / 1000 if row["ticks"] and row["tick_us"] is not None else None
        print("| " + " | ".join([display(end), display(mean, 3), *core_balance(row)]) + " |")


def report_match(rows):
    report_core_balance(rows)
    print("MEASURED instrument observations; each row is one complete server window. CPU is % of one core; shares use summed tick/physics wall time; send is queued encrypted payload bytes, excluding IP/UDP headers.")
    print("| end s | span s | tanks | parted | tick p50/p95/p99 ms | budget ms | CPU % | physics/other tick % | awake | pieces | send B | Hz |")
    print("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for row in rows:
        load = row["loadtest"]
        tick = row["tick_us"]
        share = 100 * row["physics_us"]["total"] / tick["total"]
        print(f"| {load['elapsed_s']:.2f} | {load['elapsed_s'] - load['window_start_s']:.2f} | {row['tanks']} | {row['parted_tanks']} | "
              + "/".join(f"{tick[q] / 1000:.3f}" for q in ("p50", "p95", "p99"))
              + f" | {row['budget_us'] / 1000:.3f} | {row['cpu_pct']:.1f} | {share:.1f}/{100-share:.1f} | {load['awake_bodies']} | {load['construction_pieces']} | {load['send_bytes']} | {row['tick_hz']:.1f} |")


def client_frames(log, path, duration):
    """Count update frames after release; the existing frame recorder also works without a window."""
    release = re.findall(r"harness: released .*frame_s=([0-9.]+)", log)
    if len(release) != 1 or log.count("client: connected (entity") != 1:
        raise RuntimeError(f"{path}: requires one connection and combat release")
    # Resolution: omit two boundary seconds for admission skew and the buffered recorder's tail.
    margin = min(2, duration / 4)
    start, end = float(release[0]) + margin, float(release[0]) + duration - margin
    step = None
    rows = []
    text = path.read_text()
    lines = text.splitlines()
    for number, line in enumerate(lines, 1):
        try:
            row = json.loads(line)
        except ValueError as error:
            # A running writer may leave its final JSONL row incomplete until the next poll.
            if number == len(lines) and not text.endswith("\n"):
                break
            raise RuntimeError(f"{path}:{number}: malformed frame row") from error
        if row.get("k") == "meta":
            interval = tick_seconds(row, f"{path}:{number}")
            if step is not None and interval != step:
                raise RuntimeError(f"{path}:{number}: timing metadata changed within the capture")
            step = interval
        if "frame_ms" in row and start <= row["t"] < end:
            if not math.isfinite(row["frame_ms"]) or row["frame_ms"] < 0:
                raise RuntimeError(f"{path}:{number}: invalid frame duration")
            rows.append(row)
    if step is None:
        raise RuntimeError(f"{path}: no timing meta row")
    if len(rows) < 2 or rows[0]["t"] > start + 1 or rows[-1]["t"] < end - 1:
        raise RuntimeError(f"{path}: incomplete client frame coverage")
    span = rows[-1]["t"] - rows[0]["t"]
    within = sum(r["frame_ms"] <= step * 1000 for r in rows)
    frames = len(rows) - 1
    covered = len({int((r["t"] - start) / step) for r in rows})
    # Resolution: a billionth of one tick removes f64 subtraction noise at an exact slot edge.
    expected = math.ceil((end - start) / step - 1e-9)
    return dict(frames=frames, span_s=span, frames_per_s=frames / span,
                within_tick=within, over_tick=len(rows)-within,
                covered_tick_slots=covered, expected_tick_slots=expected,
                keeping_up=covered >= expected * CLIENT_CAPACITY_SHARE and within >= len(rows) * CLIENT_CAPACITY_SHARE)


def capacity_frames(log, path, duration):
    try:
        return client_frames(log, path, duration)
    except (RuntimeError, OSError) as error:
        return dict(keeping_up=False, reason=str(error))


def refuse_frozen(windows):
    """Raises where a target counts frozen pieces: that server held rubble at rest as static bodies,
    apart from the sleeping, and a count here would leave them out."""
    if any("frozen" in target for row in windows for target in row["loadtest"]["targets"]):
        raise RuntimeError("the log counts frozen pieces, so its server predates #569: "
                           "read it with the scripts of a checkout from before, such as bca79defd")


def match_counts(windows):
    """Connection bytes and target-rest suffixes, without interpreting tick timings as a price."""
    refuse_frozen(windows)
    links = collections.defaultdict(lambda: dict(bytes=0, periods=0, seconds=0))
    rest = {}
    for row in windows:
        span = row["loadtest"]["elapsed_s"] - row["loadtest"]["window_start_s"]
        for client in row["send_clients"]:
            sample = links[client["link"]]
            sample["bytes"] += client["bytes"]
            sample["seconds"] += span
            sample["periods"] += 1
        for target in row["loadtest"]["targets"]:
            signature = (target["falls"], target["dust"], target["sleeping"])
            previous = rest.get(target["id"])
            quiet = target["falls"] > 0 and target["awake"] == 0 and target["sleeping"] > 0
            since = None
            if quiet:
                since = row["loadtest"]["elapsed_s"]
                if previous and previous["signature"] == signature and previous["since_s"] is not None:
                    since = previous["since_s"]
            rest[target["id"]] = dict(signature=signature, since_s=since, **target)
    for sample in links.values():
        sample["bytes_per_s"] = sample["bytes"] / sample["seconds"]
        sample["all_windows"] = sample["periods"] == len(windows)
    end = windows[-1]["loadtest"]["elapsed_s"]
    for target in rest.values():
        target["quiet_s"] = 0 if target["since_s"] is None else end - target["since_s"]
        del target["signature"]
    return dict(links=dict(links), targets=rest)


def ram_capacity_rows(rows):
    """Drop pre-capture periods and the first period that straddles ram admission."""
    admitted = False
    windows = []
    for row in rows:
        if admitted:
            windows.append(row)
        elif row["ram"]["ticks"]:
            admitted = True
    return windows


def capacity_verdict(rows, clients, links=None):
    """Fairness admits counts; only population capacity also requires the server's fixed rate."""
    # Match admission endpoints and the server period are exact, before display rounding.
    spans = [(r["loadtest"]["elapsed_s"] - r["loadtest"]["window_start_s"])
             if "loadtest" in r else r["period_s"] for r in rows]
    seconds = sum(spans)
    ticks = sum(r["ticks"] for r in rows)
    expected = sum(span * 1e6 / r["budget_us"] for span, r in zip(spans, rows))
    # Resolution: one boundary tick covers the discrete clock crossing the window endpoints.
    allowance = 1
    server_keeping_up = ticks >= expected - allowance
    keeping_up = sum(c["keeping_up"] for c in clients.values())
    links_complete = links is None or all(c["all_windows"] for c in links.values())
    valid = keeping_up == len(clients) and links_complete
    return dict(valid=valid, tick_hz=ticks / seconds, server_keeping_up=server_keeping_up,
                server_over_budget=not server_keeping_up, capacity_supported=valid and server_keeping_up,
                clients_keeping_up=keeping_up, clients=len(clients), links_complete=links_complete)


def require_valid_run(verdict, out):
    print(f"MEASURED server_over_budget={verdict['server_over_budget']}; "
          f"measured rate {verdict['tick_hz']:.3f} Hz; "
          f"capacity_supported={verdict['capacity_supported']}", flush=True)
    if not verdict["valid"]:
        message = (f"INVALID RUN: {verdict['clients_keeping_up']}/{verdict['clients']} clients keeping up, "
                   f"links_complete={verdict['links_complete']}; artifacts: {out}")
        print(message, flush=True)
        raise RuntimeError(message)


def log_reader(path):
    """The server's log when it has grown since the last read, else None."""
    seen = None

    def read():
        nonlocal seen
        stat = path.stat()
        version = stat.st_size, stat.st_mtime_ns
        if version == seen:
            return None
        seen = version
        return path.read_text()
    return read


def admit_server(read, children, deadline):
    """Wait for the server's startup line before admitting any clients."""
    while True:
        if any(child.poll() is not None for child in children) or time.monotonic() >= deadline:
            raise RuntimeError("no server startup line before the admission deadline")
        # The line names the machine's cores and quota (src/net/server_host.rs).
        host = next((line for line in (read() or "").splitlines() if "server: host available_parallelism=" in line), None)
        if host:
            print("UNPRICED LOCAL RUN: " + ANSI.sub("", host), flush=True)
            return
        time.sleep(min(POLL_S, max(0, deadline - time.monotonic())))


def run_match(args, out, recipe, assets):
    """A real match on this machine: the online runner's scripted GPU-less links and one server."""
    env = dict(local_env(assets), OVERMATCH_WINDOW="headless", OVERMATCH_LOADTEST=json.dumps(recipe, separators=(",", ":")))
    serverlog = out / "server.log"
    (out / "rows.json").unlink(missing_ok=True)
    client_count = args.clients or args.tanks
    # DERIVED: the script outlives both admission and observation at the server's tick rate.
    duration_s = args.duration + 2 * args.startup_grace + 60
    scripts = [out / f"client{i}.harness.ron" for i in range(client_count)]
    for i, script in enumerate(scripts):
        script.write_text(f'(tank: "{client_tank(i)}", duration_s: {duration_s}, drive: Arc, aim: Sweep(radius_m: 800, rate_rad_s: 1.28), fire_at_s: {duration_s})\n')
    read = log_reader(serverlog)
    start = time.monotonic()
    with local_run(args.bin, env, out) as (spawn, children):
        spawn("overmatch-server", serverlog, dict(OVERMATCH_SERVER_BIND=ENDPOINT[0], OVERMATCH_CAPTURE=str(ONE_SKY), OVERMATCH_SERVER_STATS_S=str(STATS_PERIOD_S), OVERMATCH_BOT=str(args.tanks-client_count)))
        admit_server(read, children, start + args.startup_grace)
        for i, script in enumerate(scripts):
            spawn("overmatch", out / f"client{i}.log", dict(OVERMATCH_SERVER=ADDRESS, OVERMATCH_HARNESS=str(script), SPIKE_FRAME_COST=str(out / f"client{i}-frames.jsonl")))
        deadline = start + 2 * args.startup_grace + args.duration
        while True:
            if any(c.poll() is not None for c in children):
                raise RuntimeError("server or load client exited before the window closed")
            if time.monotonic() >= deadline:
                raise RuntimeError("incomplete windows or admission: server did not finish the observation by the wall deadline")
            text = read()
            if text is not None:
                rows = match_rows(text, recipe)
                windows = complete_windows(rows, recipe, args.duration, client_count)
                if windows:
                    (out / "rows.json").write_text(json.dumps(rows, indent=2) + "\n")
                    counts = dict(map=ground.played().name, map_digest=ground.digest(text), **match_counts(windows))
                    trace = match_tick_summary(rows, recipe)
                    (out / "tick-attribution.json").write_text(json.dumps(trace, indent=2) + "\n")
                    counts["clients"] = {}
                    for i in range(client_count):
                        log = (out / f"client{i}.log").read_text()
                        counts["clients"][f"client{i}"] = capacity_frames(log, out / f"client{i}-frames.client.jsonl", args.duration)
                    counts["all_clients_keeping_up"] = all(c["keeping_up"] for c in counts["clients"].values())
                    counts["capacity"] = capacity_verdict(windows, counts["clients"], counts["links"])
                    (out / "counts.json").write_text(json.dumps(counts, indent=2) + "\n")
                    print("MEASURED client/house counts: " + json.dumps(counts), flush=True)
                    print(f"MEASURED match-tick-attribution: {len(trace['ticks'])} ticks; {out / 'tick-attribution.json'}")
                    report_match(windows)
                    last = windows[-1]["loadtest"]
                    require_valid_run(counts["capacity"], out)
                    print(f"COMPLETE: {args.tanks} tanks, {client_count} real links, {last['constructions']} constructions, {len(windows)} complete windows, {last['events_fired']} events; game construction outcomes {json.dumps(last['targets'])}; artifacts: {out}")
                    return
            time.sleep(min(POLL_S, max(0, deadline - time.monotonic())))


# Each contact kind's fields (src/net/ram.rs, Contact, which owns their domains).
CONTACTS = dict(Governed={"minimum_fraction", "runup_margin"}, Held={"speed_m_s", "within_m_s", "runup_margin"},
                Rest={"gap_m"})


# What every ram pass shares: its named contacts, each a way the hull meets the construction, its limits
# and the reading's scale.
EVERY_RAM = ROOT / "scripts/perf/every-ram.json"


def ram_pass(path):
    """A pass file, read: the kind of construction and the line that meets it (words of
    scripts/perf/ground.py), with what every pass shares, which none states again. The server
    derives speed and run-up from its admitted tank data and admits each contact's domains
    (src/net/ram.rs, Recipe)."""
    own, shared = stated(path), stated(EVERY_RAM)
    for file, words, keys in ((path, own, {"kind", "heading_deg", "side_m"}),
                              (EVERY_RAM, shared, {"contacts", "approach_s", "deadline_s", "settle_s", "in_place_m"})):
        if not isinstance(words, dict) or set(words) != keys:
            raise ValueError(f"{file}: expected the fields {sorted(keys)}")
    value = own | shared
    if not isinstance(value["kind"], str) or not value["kind"]:
        raise ValueError(f"{path}: expected a nonempty kind")
    limits = ("approach_s", "deadline_s", "settle_s")
    for file, keys in ((path, ("heading_deg", "side_m")), (EVERY_RAM, limits)):
        for key in keys:
            finite(value[key], f"{file}: {key}")
    if any(value[k] <= 0 for k in limits) or value["settle_s"] >= value["deadline_s"]:
        raise ValueError(f"{EVERY_RAM}: invalid ram timing domain")
    contacts = value["contacts"]
    if not isinstance(contacts, dict) or not contacts:
        raise ValueError(f"{EVERY_RAM}: contacts must name at least one contact")
    for name, contact in contacts.items():
        kind = next(iter(contact)) if isinstance(contact, dict) and len(contact) == 1 else None
        if not re.fullmatch(r"[a-z0-9-]+", name) or kind not in CONTACTS or not isinstance(contact[kind], dict) or set(contact[kind]) != CONTACTS[kind]:
            raise ValueError(f"{EVERY_RAM}: contacts.{name}: expected a lowercase name and one of " + ", ".join(f"{{{k}: {sorted(v)}}}" for k, v in CONTACTS.items()))
        for field, v in contact[kind].items():
            finite(v, f"{EVERY_RAM}: contacts.{name}.{kind}.{field}")
    return value


def ram_recipes(words, stage):
    """A pass's server recipes by contact name, in its order, all of one construction brought onto
    `stage`."""
    # The ground is asked for from the tank's middle.
    run_up_m = KEPT_BEFORE_M + ground.ENDS_M
    start, = stage.tanks_into(words["kind"], 1, run_up_m, words["heading_deg"], words["side_m"],
                              run_up_m + words["deadline_s"] * KEPT_PAST_M_S, resists=KEPT_RESISTANCE)
    route = dict(instance=start.target, heading_deg=start.heading_deg, lateral_m=words["side_m"],
                 **{key: words[key] for key in ("approach_s", "deadline_s", "settle_s", "in_place_m")})
    return {name: dict(route, contact=contact) for name, contact in words["contacts"].items()}


def lineup(mode):
    """The tanks that `mode`, a `battle.ron`'s text, fields: each with its years, in the file's order."""
    try:
        return [(row["tank"], row["years"]) for row in ron.parse(mode)["lineup"]]
    except (KeyError, TypeError) as error:
        raise ValueError("its lineup is not a list of tanks with their years") from error


def dealt_tank(mode, k):
    """The tank and year scripted client `k` (from 0) brings by the lineup in `mode`: dealt as
    `battle_mode::Lineup::deal` does, so a run of several clients fields every tank."""
    tanks = lineup(mode)
    tank, years = tanks[k % len(tanks)]
    return f"{tank}/{years[k // len(tanks) % len(years)]}"


def client_tank(k):
    """What scripted client `k` brings by this checkout's lineup. The server plans a ram for the
    lineup's first. The shell runners read it through --print-client-tanks."""
    return dealt_tank((ROOT / "assets/modes/battle.ron").read_text(), k)


# Inclusive or outside-tick measurements, not independent leaf stages.
RAM_NON_ADDITIVE = {"tick_us", "physics_us", "sleep_us", "collector_us", "phases_us", "phases_cpu_us", "stages_cpu_us", "tick_cpu_us"}
# Resolution: one nanosecond permits floating conversion/summation noise, not a missing stage.
RAM_ROUNDING_US = 0.001


def ram_parts(tick):
    """Add every reported phase and leaf once; physics/sleep detail is nested, send is outside."""
    parts = {name.removesuffix("_us"): us for name, us in tick["phases_us"].items()}
    for name, us in tick.items():
        if name.endswith("_us") and name not in RAM_NON_ADDITIVE:
            name = name.removesuffix("_us")
            if name in parts or name == "unattributed":
                raise ValueError(f"duplicate phase/leaf timing {name}")
            parts[name] = us
    parts["physics_step"] -= tick["sleep_us"]
    if parts["physics_step"] < -RAM_ROUNDING_US:
        raise ValueError("sleep exceeds its containing physics_step phase")
    parts["sleep"] = tick["sleep_us"]
    remainder = tick["tick_us"] - sum(parts.values())
    if not math.isfinite(remainder) or remainder < -RAM_ROUNDING_US:
        raise ValueError("stage measurements exceed their containing tick")
    # Only sub-nanosecond conversion noise may be clamped; genuine gaps remain visible.
    parts["unattributed"] = max(0.0, remainder)
    return parts


def finite(value, field):
    if not ground.number(value):
        raise ValueError(f"invalid {field}: expected a finite number")


def percentile(ordered, q):
    """The nearest-rank `q` percentile of an ascending, nonempty list, 0 < q <= 1."""
    return ordered[math.ceil(q*len(ordered)) - 1]


def read_tick_samples(batches, tanks, ticks=None, sends=None):
    ticks = [] if ticks is None else ticks
    sends = [] if sends is None else sends
    for batch in batches:
        for tick in batch["ticks"]:
            if tick["tick"] != len(ticks) + 1:
                raise RuntimeError("missing, duplicated or reordered instrument tick")
            # `tanks` None: a battle whose population a knockout may change (drive_price.py).
            if tanks is not None and tick["tanks"] != tanks:
                raise RuntimeError("tick population differs from requested tanks")
            required = {"tick_us", "physics_us", "sleep_us", "intake_us", "structure_us", "refit_us", "publish_us", "contacts_us", "bound_us", "release_us", "crumble_us", "collector_us", "dt_s", "phases_us", "phases_cpu_us", "stages_cpu_us", "tick_cpu_us"}
            if missing := required - tick.keys():
                raise ValueError(f"missing tick timing fields: {sorted(missing)}")
            for field in {name for name in tick if name.endswith("_us") and name not in {"phases_us", "phases_cpu_us", "stages_cpu_us"}} | {"dt_s"}:
                finite(tick[field], f"ticks.{field}")
                if tick[field] < 0:
                    raise ValueError(f"invalid {field}")
            if tick["dt_s"] <= 0 or tick["sleep_us"] + tick["contacts_us"] > tick["physics_us"]:
                raise ValueError("invalid timestep or nested sleep bracket")
            phases = tick["phases_us"]
            if not isinstance(phases, dict) or not phases or any(not name.endswith("_us") or name in RAM_NON_ADDITIVE | {"unattributed_us"} for name in phases):
                raise ValueError("invalid phases_us: expected named phase timings")
            for name, us in phases.items():
                finite(us, f"phases_us.{name}")
                if us < 0:
                    raise ValueError(f"invalid phases_us.{name}")
            leaf_keys = {name for name in tick if name.endswith("_us") and name not in RAM_NON_ADDITIVE}
            for field, keys in [("phases_cpu_us", phases.keys()), ("stages_cpu_us", leaf_keys)]:
                cpu = tick[field]
                if not isinstance(cpu, dict) or cpu.keys() != keys:
                    raise ValueError(f"{field} keys differ from wall timings")
                for name, us in cpu.items():
                    finite(us, f"{field}.{name}")
                    if us < 0:
                        raise ValueError(f"invalid {field}.{name}")
            cpu_total = sum(tick["phases_cpu_us"].values()) + sum(tick["stages_cpu_us"].values())
            if abs(cpu_total - tick["tick_cpu_us"]) > RAM_ROUNDING_US:
                raise ValueError("CPU shares do not sum to tick_cpu_us")
            parts = ram_parts(tick)
            if ticks and parts.keys() != ram_parts(ticks[0]).keys():
                raise ValueError("instrument timing fields changed during capture")
            ticks.append(tick)
        for send in batch["sends"]:
            if not isinstance(send["tick"], int) or send["tick"] <= 0 or send["tick"] > len(ticks) or sends and send["tick"] <= sends[-1]["tick"]:
                raise ValueError("invalid or reordered send tick")
            finite(send["us"], "sends.us")
            if send["us"] < 0:
                raise ValueError("invalid send duration")
            sends.append(send)
    return ticks, sends


def ram_rows(text, recipe):
    rows, ticks, sends = [], [], []
    last = None
    for number, line in enumerate(text.splitlines(), 1):
        if not line.startswith("server_stats "):
            continue
        try:
            row = json.loads(line.removeprefix("server_stats "))
            ram = row["ram"]
            if ram["recipe"] != recipe:
                raise RuntimeError("server ram recipe differs from requested recipe")
            ticks, sends = read_tick_samples([ram], 1, ticks, sends)
            if not isinstance(ram["pieces"]["records"], list):
                raise ValueError("invalid pieces.records")
            for tick in ticks[len(ticks) - len(ram["ticks"]):]:
                hull = tick["hull"]
                for field in ("forward_m_s", "along_m"):
                    finite(hull[field], f"hull.{field}")
                if tick["tick"] == 1:
                    if hull["forward_change_m_s"] is not None:
                        raise ValueError("invalid hull.forward_change_m_s: the first row has no previous row")
                else:
                    finite(hull["forward_change_m_s"], "hull.forward_change_m_s")
            plan, impact = ram["plan"], ram["impact"]
            if plan is not None:
                least, most = plan["admitted_m_s"]
                for field, value in (("runup_m", plan["runup_m"]), ("governed_m_s", plan["governed_m_s"]),
                                     ("admitted_m_s", least), ("admitted_m_s", least if most is None else most)):
                    finite(value, f"plan.{field}")
                    if value < 0:
                        raise ValueError(f"invalid plan.{field}: expected nonnegative distance or speed")
                # A position along the heading, of either sign.
                finite(plan["clear_m"], "plan.clear_m")
                for field, size in (("spawn", 3), ("rotation", 4)):
                    if not isinstance(plan[field], list) or len(plan[field]) != size:
                        raise ValueError(f"invalid plan.{field}: expected {size} coordinates")
                    for coordinate in plan[field]:
                        finite(coordinate, f"plan.{field}")
            elif ticks or impact is not None or ram["done"] is not None:
                raise ValueError("ram samples require an admitted plan")
            if impact is not None:
                if isinstance(impact["tick"], bool) or not isinstance(impact["tick"], int) or not 0 < impact["tick"] <= len(ticks):
                    raise ValueError("invalid impact.tick: expected a captured tick")
                if impact["speed_m_s"] is None:
                    raise RuntimeError("ram contact on the capture's first tick: no run-up speed was measured")
                for field in ("speed_m_s", "normal_speed_m_s"):
                    finite(impact[field], f"impact.{field}")
            rows.append(row)
            last = ram
        except (ValueError, KeyError, TypeError) as error:
            raise RuntimeError(f"server log line {number}: malformed ram stats: {error}") from error
    return rows, ticks, sends, last


def rest_summary(records, dt):
    """Every sleep cohort, including members that never bore ground load."""
    cohorts = collections.defaultdict(list)
    for record in records:
        if record["sleep"] is not None:
            cohorts[record["sleep"], record["island"]].append(record)
    rows = []
    for (sleep, island), members in sorted(cohorts.items()):
        impacts = [m["last_impact"] for m in members if m["last_impact"] is not None]
        last_impact = max(impacts) if impacts else None
        fast = [m["last_fast"] for m in members if m["last_fast"] is not None]
        last_fast = max(fast) if fast else None
        last_moved = max(m["last_moved"] for m in members)
        rows.append(dict(sleep=sleep, island=island, pieces=len(members),
                         never_ground_loaded=sum(m["first_loaded"] is None for m in members),
                         never_impacted=len(members) - len(impacts), last_impact=last_impact,
                         impact_to_sleep_s=None if last_impact is None else (sleep - last_impact) * dt,
                         last_moved=last_moved, still_s=(sleep - last_moved) * dt,
                         last_fast=last_fast,
                         below_sleep_speed_s=None if last_fast is None else (sleep - last_fast) * dt,
                         last_to_slow=sum(m["last_fast"] == last_fast for m in members) if fast else 0,
                         peak_linear_at_sleep=max(m["linear_at_sleep"] for m in members),
                         peak_angular_at_sleep=max(m["angular_at_sleep"] for m in members)))
    return rows


def piece_census(batches, dt):
    """Each piece's latest record; a stats line carries only the records changed since the last."""
    records, thresholds, episodes, lifecycle_us = {}, None, [], 0.0
    for batch in batches:
        pieces = batch["pieces"]
        thresholds = pieces["thresholds"] or thresholds
        episodes.extend(pieces["episodes"])
        lifecycle_us += pieces["lifecycle_outside_tick_us"]
        for record in pieces["records"]:
            records[record["piece"]] = record
    def with_still(record):
        return dict(record, still_s=None if record["sleep"] is None else
                    (record["sleep"] - record["last_moved"]) * dt)
    episodes = [with_still(record) for record in episodes]
    ordered = sorted((with_still(record) for record in records.values()), key=lambda r: (r["born"], r["piece"]))
    return dict(thresholds=thresholds, records=ordered, episodes=episodes, lifecycle_outside_tick_us=lifecycle_us, islands_at_sleep=rest_summary(episodes, dt))


# Match ticks add these to the shared ram schema; ram ticks carry none of them.
MATCH_TICK_KEYS = ("elapsed_s", "events_fired", "work")


def tick_attribution(tick):
    stages = ram_parts(tick)
    return dict(tick=tick["tick"], tick_us=tick["tick_us"], parts_us=stages,
                attributed_pct=100 * (1 - stages["unattributed"] / tick["tick_us"]),
                **{key: tick[key] for key in MATCH_TICK_KEYS if key in tick})


def match_tick_summary(rows, recipe):
    """Per-tick wave attribution; the ram and match share schema checks and additive accounting."""
    batches = [r["loadtest"] for r in rows]
    # A server built before the match tick trace omits both fields.
    if any("ticks" not in batch or "sends" not in batch or "pieces" not in batch for batch in batches):
        raise RuntimeError("match tick trace missing: rebuild the instrumented server")
    ticks, sends = read_tick_samples(batches, recipe["tanks"])
    if not ticks:
        raise RuntimeError("match tick trace empty: no tick ran after admission")
    if any(t["dt_s"] != ticks[0]["dt_s"] for t in ticks):
        raise RuntimeError("match fixed timestep changed during capture")
    return dict(ticks=ticks, sends=sends, piece_census=piece_census(batches, ticks[0]["dt_s"]),
                worst_tick_attribution=tick_attribution(max(ticks, key=lambda t: t["tick_us"])),
                over_budget_ticks=[tick_attribution(t) for t in ticks if t["tick_us"] > t["dt_s"]*1e6])


HULL_DEFINITIONS = dict(
    forward_change_m_s="a row's forward speed minus the previous row's, m/s; no m/s² reading",
    min_forward_m_s="the least forward speed from the contact tick on, m/s",
    largest_forward_change_m_s="the one-tick forward speed change of greatest size from the contact tick on, signed, m/s",
    crossing_s="from the contact tick to the first tick the hull's position along the recipe heading reaches plan.clear_m "
               "(the construction's far bound plus the tank's stance reach, so its rear has cleared); null when the capture ends first",
    stall_s="seconds from the contact tick on with forward speed <= 0",
    structure="the struck construction at the capture's end (src/net/ram/structure.rs): a chunk's displacement is the "
              "farthest any of its corners lies from where it was built; in place is a chunk a body still carries with "
              "its displacement within recipe.in_place_m; the share counts volume built above grade; displacement_m is "
              "the volume-weighted mean displacement over carried_m3, the volume built above grade that a body still "
              "carries, null when none is; the opening is the departed area of plan.panel's face, clipped at grade",
)


def ram_summary(text, recipe):
    rows, ticks, sends, last = ram_rows(text, recipe)
    if last is None:
        return None
    plan, impact = last["plan"], last["impact"]
    if plan and plan["runup_m"] > KEPT_BEFORE_M:
        raise RuntimeError(f"the server planned a run-up of {plan['runup_m']:.1f} m, and level ground is kept for "
                           f"{KEPT_BEFORE_M} m: lower the contact's runup_margin or raise KEPT_BEFORE_M")
    if plan and plan["governed_m_s"] > KEPT_PAST_M_S:
        raise RuntimeError(f"the tank's governed speed is {plan['governed_m_s']:.1f} m/s, and the ground past the "
                           f"construction is kept for {KEPT_PAST_M_S} m/s: raise KEPT_PAST_M_S")
    if impact:
        if plan is None:
            raise RuntimeError("impact without a plan")
        least, most = plan["admitted_m_s"]
        if not (least <= impact["speed_m_s"] and (most is None or impact["speed_m_s"] <= most)):
            raise RuntimeError(f"ram met its instance outside the contact's admitted speeds: impact={impact}, plan={plan}")
    if last["done"] is None:
        return None
    if last["done"] not in ("rest", "deadline"):
        raise RuntimeError(f"ram observation invalidated: {last['done']}")
    if not impact:
        raise RuntimeError("completed ram has no measured impact")
    structure = last["structure"]
    try:
        for field in ("above_grade_m3", "in_place_m3", "in_place_share", "carried_m3", "opening_m2"):
            finite(structure[field], f"structure.{field}")
        if structure["displacement_m"] is not None:
            finite(structure["displacement_m"], "structure.displacement_m")
    except (ValueError, KeyError, TypeError) as error:
        raise RuntimeError(f"completed ram has no structure reading: {error}") from error
    window = [t for t in ticks if t["tick"] >= impact["tick"]]
    if not window:
        raise RuntimeError("ram has no measured contact window")
    dt = window[0]["dt_s"]
    if any(t["dt_s"] != dt for t in ticks):
        raise RuntimeError("ram fixed timestep changed during capture")
    total = sum(t["tick_us"] for t in window)
    breakdowns = [ram_parts(t) for t in window]
    parts = {k: sum(p[k] for p in breakdowns) for k in breakdowns[0]}
    if total <= 0:
        raise RuntimeError("ram has no positive measured tick time")
    ordered = sorted(t["tick_us"] for t in window)
    send_us = sum(s["us"] for s in sends if window[0]["tick"] <= s["tick"] <= window[-1]["tick"])
    worst = max(window, key=lambda t: t["tick_us"])
    hulls = [t["hull"] for t in window]
    crossing = next((t["tick"] for t in window if t["hull"]["along_m"] >= plan["clear_m"]), None)
    return dict(recipe=recipe, plan=plan, impact=impact, end=last["done"],
                min_forward_m_s=min(h["forward_m_s"] for h in hulls),
                largest_forward_change_m_s=max((h["forward_change_m_s"] for h in hulls), key=abs),
                crossing_s=None if crossing is None else (crossing - impact["tick"])*dt,
                stall_s=sum(h["forward_m_s"] <= 0 for h in hulls)*dt,
                structure=structure, definitions=HULL_DEFINITIONS,
                first_tick=window[0]["tick"], last_tick=window[-1]["tick"], window_s=len(window)*dt,
                worst_tick=worst, p99_us=percentile(ordered, 0.99),
                worst_tick_attribution=tick_attribution(worst),
                worst_capture_tick_attribution=tick_attribution(max(ticks, key=lambda t: t["tick_us"])),
                # Include approach ticks too: the attribution gate applies to the whole capture.
                over_budget_ticks=[tick_attribution(t) for t in ticks if t["tick_us"] > dt*1e6],
                peak_awake=max(t["awake"] for t in window), final_awake=window[-1]["awake"],
                overruns=sum(t["tick_us"] > dt*1e6 for t in window),
                collector_mean_us=sum(t["collector_us"] for t in window)/len(window),
                collector_max_us=max(t["collector_us"] for t in window),
                tick_mean_us=total/len(window), stage_us=parts,
                share_pct={k: 100*v/total for k,v in parts.items()},
                send_us=send_us, send_pct_of_tick_time=100*send_us/total, ticks=ticks, rows=rows,
                piece_census=piece_census([r["ram"] for r in rows], dt))


def report_ram(result):
    report_core_balance(result["rows"])
    compact = {k: v for k, v in result.items() if k not in ("ticks", "rows", "piece_census", "definitions")}
    print("MEASURED ram (shared physics; send outside fixed ticks): " + json.dumps(compact), flush=True)


def run_ram(args, out, recipe, assets):
    """The same locked runner, with one real driving UDP client."""
    env = dict(local_env(assets), OVERMATCH_WINDOW="headless", OVERMATCH_RAM=json.dumps(recipe, separators=(",", ":")),
               OVERMATCH_BOT="0", OVERMATCH_SERVER_STATS_S=str(STATS_PERIOD_S))
    # DERIVED: the client outlives approach, observation and both admission watchdog spans.
    drive_window_s = recipe["approach_s"] + recipe["deadline_s"]
    wall_limit = 2*args.startup_grace + drive_window_s
    duration_s = wall_limit + 60
    # DERIVED: accepted contact is at most approach_s after capture starts, so observation
    # ends by approach_s + deadline_s, while that much throttle starts later, at driving.
    script = out / "ram.harness.ron"
    held = recipe["contact"].get("Held")
    hold = f"Hold({float(held['speed_m_s'])})" if held else "Full"
    script.write_text(f'(tank: "{client_tank(0)}", duration_s: {duration_s}, drive: Ram(throttle_s: {drive_window_s}, hold_m_s: {hold}))\n')
    serverlog = out / "server.log"
    read = log_reader(serverlog)
    start = time.monotonic()
    with local_run(args.bin, env, out) as (spawn, children):
        spawn("overmatch-server", serverlog, dict(OVERMATCH_SERVER_BIND=ENDPOINT[0], OVERMATCH_CAPTURE=str(ONE_SKY)))
        admit_server(read, children, start + args.startup_grace)
        client = dict(OVERMATCH_SERVER=ADDRESS, OVERMATCH_HARNESS=str(script), SPIKE_FRAME_COST=str(out / "client-frames.jsonl"))
        if args.clip:
            # A hidden window renders the plan's frames; its paths resolve in the run's folder,
            # and the owner's graphics settings stay out of the comparison.
            client.update(OVERMATCH_WINDOW="hidden", OVERMATCH_CAPTURE=str(args.clip.resolve()),
                          OVERMATCH_CONFIG_DIR=str(out / "config"))
        spawn("overmatch", out / "client.log", client, cwd=out if args.clip else ROOT)
        deadline = start + wall_limit
        frames_pending = False
        while True:
            if any(c.poll() is not None for c in children):
                raise RuntimeError("ram server or client exited before completion")
            if time.monotonic() >= deadline and frames_pending:
                raise RuntimeError("ram complete, but by the wall deadline its client never logged 'capture: N of N frames saved'")
            if time.monotonic() >= deadline:
                raise RuntimeError("ram incomplete by wall deadline (no contact, slow sim, or missing logs)")
            text = read()
            if text is not None:
                result = ram_summary(text, recipe)
                if result and args.clip and not re.search(r"capture: (\d+) of \1 frames saved", (out / "client.log").read_text()):
                    # The clip's frames may outlast the capture; the deadline bounds an approach
                    # that never opened them.
                    frames_pending, result = True, None
                if result:
                    log = (out / "client.log").read_text()
                    if log.count("client: connected (entity") != 1 or "harness: released" not in log:
                        raise RuntimeError("ram client needs one connection and synchronized combat release")
                    # The release precedes the first captured tick; omit the writer's buffered tail.
                    duration = sum(t["dt_s"] for t in result["ticks"])
                    result["client_frames"] = capacity_frames(log, out / "client-frames.client.jsonl", duration)
                    result.update(map=ground.played().name, map_digest=ground.digest(text))
                    result["capacity"] = capacity_verdict(ram_capacity_rows(result["rows"]), {"client": result["client_frames"]})
                    (out / "result.json").write_text(json.dumps(result, indent=2) + "\n")
                    report_ram(result)
                    require_valid_run(result["capacity"], out)
                    print(f"COMPLETE: ram artifacts: {out}", flush=True)
                    return
            time.sleep(min(POLL_S, max(0, deadline-time.monotonic())))


def positive(text):
    value = float(text)
    if not math.isfinite(value) or value <= 0:
        raise argparse.ArgumentTypeError("must be finite and positive")
    return value


def count(text):
    value = int(text)
    if not 0 < value <= 2**32 - 1:
        raise argparse.ArgumentTypeError("must be a positive u32")
    return value


def display(value, places=2):
    return "-" if value is None else f"{value:.{places}f}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--duration", type=positive, default=60, help="--schedule only: observation wall seconds after match admission (default 60)")
    parser.add_argument("--out", type=Path, help="artifact directory; default tmp/collapse-<timestamp>")
    what = parser.add_mutually_exclusive_group(required=True)
    what.add_argument("--ram", type=Path, help="ram pass JSON: one kind of construction and the line that meets it, at each of its named contacts")
    parser.add_argument("--contact", help="--ram only: run this one of the pass's contacts, into --out; without it every contact runs in turn, each into --out/NAME")
    what.add_argument("--schedule", type=Path, help="real-match mode: JSON {events: [{at_s, kind, count}]} for the game's construction workload")
    parser.add_argument("--tanks", type=count, help="total tanks, including bots and real links (owner workload: 30)")
    parser.add_argument("--clients", type=count, help="real window-less clients; remaining tanks are bots (default: all tanks)")
    parser.add_argument("--startup-grace", type=positive, default=90, help="admission and trailing-window watchdog seconds")
    parser.add_argument("--bin", type=Path, default=BIN, help="binary directory (default target/debug; other directories must already be built)")
    parser.add_argument("--clip", type=Path, help="--ram only: the driving client takes this capture plan's frames on a hidden window, its paths resolved in --out (scripts/debris-lab)")
    what.add_argument("--print-client-tanks", type=count, metavar="N", help="print the tanks a run's first N scripted clients bring, one a line in client order, then exit without a build or run")
    parser.add_argument("--holding-lock", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.print_client_tanks:
        for k in range(args.print_client_tanks):
            print(client_tank(k))
        return 0
    args.bin = args.bin.resolve()
    args.tanks = args.tanks if args.tanks is not None else (1 if args.ram else 30)
    if args.ram and args.tanks != 1:
        parser.error("--ram requires exactly one tank")
    if args.clients is not None and args.clients > args.tanks:
        parser.error("--clients cannot exceed --tanks")
    if args.clip and not (args.ram and args.contact):
        parser.error("--clip requires a --ram run of one --contact")
    if args.ram and args.clients is not None:
        parser.error("--ram is one client; incompatible with --clients")
    if args.contact and not args.ram:
        parser.error("--contact names one of a --ram pass's contacts")
    stage = ground.Stage(ground.played())
    rams = ram_recipes(ram_pass(args.ram), stage) if args.ram else None
    if args.contact:
        if args.contact not in rams:
            parser.error(f"{args.ram}: no contact named {args.contact}; the pass states {sorted(rams)}")
        rams = {args.contact: rams[args.contact]}
    recipe = recipe_for(args.schedule, args.tanks, stage) if args.schedule else None
    if recipe and args.duration <= recipe["events"][-1]["at_s"] + STATS_PERIOD_S:
        parser.error("--duration must leave a complete stats period after the last scheduled break")
    out = (args.out or ROOT / "tmp" / time.strftime("collapse-%Y%m%d-%H%M%S")).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if args.holding_lock:
        assets = ground.staged(stage.land, stage.files(), out / "game")
        if rams:
            # One run is one folder; a failed contact does not cost the pass its others.
            failed = []
            for name, one in rams.items():
                folder = out if len(rams) == 1 else out / name
                folder.mkdir(exist_ok=True)
                try:
                    run_ram(args, folder, one, assets)
                except RuntimeError as error:
                    if len(rams) == 1:
                        raise
                    print(f"collapse: contact {name}: {error}", file=sys.stderr)
                    failed.append(name)
            if failed:
                raise RuntimeError(f"contacts failed: {failed}; logs under {out}")
        else:
            run_match(args, out, recipe, assets)
        return 0
    env = os.environ.copy()
    env["OVERMATCH_CARGO_LOCK_WAIT_S"] = "10800"
    start = time.monotonic()
    build = [str(ROOT / "scripts/serial-cargo"), "build", "--locked", "--bin", "overmatch-server", "--bin", "overmatch",
             "--features", "dev_ui"]
    built = subprocess.run(build, cwd=ROOT, env=env) if args.bin == BIN else None
    elapsed = time.monotonic() - start
    print(f"Build/freshness wall time (including lock wait): {elapsed:.2f} s", file=sys.stderr)
    (out / "build-seconds.txt").write_text(f"{elapsed:.3f}\n")
    if built and built.returncode:
        return built.returncode
    command = ["/usr/bin/lockf", "-k", "-t", "10800", "/tmp/overmatch-cargo.lock", sys.executable,
               str(Path(__file__).resolve()), *sys.argv[1:], "--out", str(out), "--holding-lock"]
    child = subprocess.Popen(command, cwd=ROOT, start_new_session=True)
    try:
        return child.wait()
    finally:
        if child.poll() is None:
            os.killpg(child.pid, signal.SIGTERM)
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait()


if __name__ == "__main__":
    # The lock holder must survive long enough to reap its child on operator cancellation.
    def interrupted(signum, frame):
        raise KeyboardInterrupt(f"signal {signum}")
    signal.signal(signal.SIGTERM, interrupted)
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError, ValueError, KeyError, TypeError) as error:
        print(f"collapse: {error}", file=sys.stderr)
        sys.exit(1)
