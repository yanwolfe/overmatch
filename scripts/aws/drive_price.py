#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""The video game's hosted tick price while scripted tanks drive through its constructions: the
workloads under `scripts/aws/drive/`, read from one server's `server_stats` lines. Game state only.

    scripts/aws/harness.py drive --tag TAG --server-type c7a.large --client-type c7a.large \\
        --workload scripts/aws/drive/house-and-hall.json          # the priced run, two machines
    scripts/aws/drive_price.py local scripts/aws/drive/house-and-hall.json --out DIR   # rehearsal
    scripts/aws/drive_price.py read scripts/aws/drive/house-and-hall.json SERVER_LOG   # a kept log
    scripts/aws/drive_price.py pose scripts/perf/ram-house-face.json --speed-m-s 4.17 --runup-margin 4

A WORKLOAD is one JSON object (`load` owns the fields): how many scripted clients and bots, the
server's harness script (the tanks' spawn poses, one per lane), the one script every client plays,
the `OVERMATCH_LOADTEST` events, and the seconds observed. The loadtest recorder is the instrument:
from the tick every tank stands in combat it prints a row per fixed tick, and its `targets` are
the constructions the workload reads. A workload whose tanks do the breaking names its
constructions in one event far past the observation (`NEVER_S`, as `pile_park.py` does), so they
are read and nothing is felled by the recorder.

`pose` asks the server's own ram planner (`src/net/ram.rs`, `ram_plan`) where a hull stands to
meet a shipped pass at a held speed, and prints that pose for a workload's `server_script`.

`local` is a rehearsal on this machine: it proves a workload runs and records, and prices nothing.
The priced run is `harness.py drive`, whose server has the hosted allocation to itself.

WHAT IS READ, all MEASURED by the server unless marked: the tick's wall time per row against its
own timestep (`dt_s`), the over-budget ticks and their longest unbroken run, each row's additive
stage times (`collapse.ram_parts`: every phase and leaf once), the send bracket per replicating
frame (outside the tick), loose pieces at each stats line, bytes queued per link per stats period,
and the process CPU per period. `GROUPS` sorts the stage names into the report's five rows; a stage
it does not name is listed under its own name, never dropped.

VALID means the run measured the workload it names: every stats period of the observation shows
every client connected and sending, the tick rows are unbroken, and the named constructions lost
chunks when the workload drives through them and none when it does not. A slow server is a
result, not an invalid run.
"""

from __future__ import annotations

import argparse
import base64
import json
import math
import os
import re
import shlex
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
from collapse import percentile, ram_parts, read_tick_samples, tick_seconds  # noqa: E402

# An event time no observation reaches, s: the recorder reads its instances and fells none.
NEVER_S = 1.0e6
# The owner's mean-tick target as a share of the tick budget (the tick target the hosted server is
# held to: mean at or under about 60 % of budget).
MEAN_TARGET_SHARE = 0.6
# Resolution: wall seconds a local rehearsal allows from server start to the recorder's first row.
LOCAL_ADMISSION_S = 90
PORT = 5888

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
    try:
        workload = json.loads(path.read_text())
    except (OSError, ValueError) as error:
        raise Invalid(f"{path}: {error}") from error
    fields = {"what": str, "clients": int, "bots": int, "server_script": (str, type(None)), "client_script": str,
              "events": list, "expect_falls": bool, "observe_s": int}
    if not isinstance(workload, dict) or workload.keys() != fields.keys():
        raise Invalid(f"{path}: wants exactly the fields {sorted(fields)}")
    for name, kind in fields.items():
        if isinstance(workload[name], bool) != (kind is bool) or not isinstance(workload[name], kind):
            raise Invalid(f"{path}: `{name}` is not {kind}")
    if workload["clients"] < 1 or workload["bots"] < 0 or workload["observe_s"] < 10 or not workload["events"]:
        raise Invalid(f"{path}: wants a client, no negative bot count, 10 s or more observed and an event")
    if "{ticks}" not in workload["client_script"]:
        raise Invalid(f"{path}: `client_script` leaves its length to the runner as `ticks: {{ticks}}`")
    return workload


def tanks(workload: dict) -> int:
    return workload["clients"] + workload["bots"]


def recipe(workload: dict) -> dict:
    return {"tanks": tanks(workload), "events": workload["events"]}


def targets(workload: dict) -> list[str]:
    return [name for event in workload["events"] for name in event["instances"]]


def client_script(workload: dict, slack_s: float) -> str:
    """The client's script, long enough to outlast the observation by `slack_s`."""
    ticks = math.ceil((workload["observe_s"] + slack_s) / tick_seconds())
    return workload["client_script"].replace("{ticks}", str(ticks))


def server_levers(workload: dict, script_path: str | None) -> dict[str, str]:
    """The server's levers for the workload, beside its bind address; `script_path` is where the
    runner put `server_script`."""
    levers = {"OVERMATCH_LOADTEST": json.dumps(recipe(workload), separators=(",", ":")),
              "OVERMATCH_BOT": str(workload["bots"]), "OVERMATCH_SERVER_STATS_S": "1"}
    if workload["server_script"] is not None:
        if script_path is None:
            raise Invalid("the workload has a server script and the runner gave it no path")
        levers["OVERMATCH_HARNESS"] = script_path
    return levers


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
    return {"n": len(ordered), "mean": sum(ordered) / len(ordered), "p50": percentile(ordered, 0.5),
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
    best = run = 0
    for flag in flags:
        run = run + 1 if flag else 0
        best = max(best, run)
    return best


def analyse(text: str, workload: dict) -> dict:
    """The workload's readings from its server's log. Raises `Invalid` where the log does not hold
    an unbroken observation; `valid` and `invalid` say whether the run measured its workload."""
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
    late = [tick for tick in ticks if tick["tick_us"] > budget_us]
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
    if not workload["bots"] and population != [tanks(workload)]:
        invalid.append(f"the tanks in play were {population}, not {tanks(workload)} throughout")
    if any(point["clients"] != workload["clients"] or len(point["links"]) != workload["clients"]
           for point in series):
        invalid.append("a stats period without every client connected and sending")
    if any(len(rates) != len(series) for rates in links.values()):
        invalid.append("a link absent from a stats period")
    if len(series) < observe_s - 2:
        invalid.append(f"{len(series)} whole stats periods in a {observe_s} s observation")
    falls = {name: series[-1]["targets"][name]["falls"] for name in targets(workload)} if series else {}
    if workload["expect_falls"] and not all(falls.values()):
        invalid.append(f"a named construction lost no chunk: {falls}")
    if not workload["expect_falls"] and any(falls.values()):
        invalid.append(f"a construction the workload leaves alone lost chunks: {falls}")
    active = {name: [p["at_s"] for p in series if p["targets"][name]["awake"]] for name in targets(workload)}

    return {
        "what": workload["what"], "valid": not invalid, "invalid": invalid,
        "tanks": tanks(workload), "tanks_in_play": [population[0], population[-1]],
        "clients": workload["clients"], "bots": workload["bots"], "span_kernel_s": span,
        "observe_s": observe_s, "ticks": len(ticks), "tick_hz": (len(ticks) - 1) / wall_s,
        "budget_us": budget_us, "mean_target_us": MEAN_TARGET_SHARE * budget_us,
        "tick_us": summary([tick["tick_us"] for tick in ticks]),
        "over_budget": {"ticks": len(late), "share_pct": 100 * len(late) / len(ticks),
                        "longest_run": longest_run([tick["tick_us"] > budget_us for tick in ticks])},
        "mean_parts_us": mean_parts(ticks),
        "over_budget_parts_us": mean_parts(late) if late else {},
        "over_budget_largest": largest_counts(late),
        "send_us": summary(sends) if sends else None,
        "cpu_pct": summary([point["cpu_pct"] for point in series]) if series else None,
        "loose": {"peak_awake": max(tick["awake"] for tick in ticks),
                  "peak": max((p["live"] + p["frozen"] for p in series), default=0),
                  "end": {key: series[-1][key] for key in ("live", "sleeping", "frozen")} if series else {}},
        "falls": falls,
        "awake_s": {name: [at[0], at[-1]] if at else None for name, at in active.items()},
        "link_bytes_per_s": {link: {"mean": sum(rates) / len(rates), "max": max(rates)}
                             for link, rates in links.items()},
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


def render(result: dict, cores: dict | None = None) -> str:
    """The run's readings as text. `cores` is the priced run's per-CPU busy share, from the
    machine's sampler; a rehearsal has none."""
    ms = lambda us: f"{us / 1e3:.2f}"  # noqa: E731
    tick, over, budget = result["tick_us"], result["over_budget"], result["budget_us"]
    lines = [
        f"workload: {result['what']}",
        f"{'VALID' if result['valid'] else 'INVALID: ' + '; '.join(result['invalid'])}; {result['clients']} clients + "
        f"{result['bots']} bots ({result['tanks_in_play'][0]} to {result['tanks_in_play'][1]} tanks in play); "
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
    lines.append("bytes queued per link, kB/s, MEASURED per stats period (mean, max): " +
                 ", ".join(f"{link} {rate['mean'] / 1e3:.1f}, {rate['max'] / 1e3:.1f}"
                           for link, rate in result["link_bytes_per_s"].items()))
    return "\n".join(lines)


# --------------------------------------------------------------------------------------- local


def local_env() -> dict[str, str]:
    """No inherited lever reaches a process; nothing takes the screen or makes a sound."""
    env = {k: v for k, v in os.environ.items() if not k.startswith(("OVERMATCH_", "SPIKE_"))}
    env.update(OVERMATCH_UNATTENDED="1", OVERMATCH_MUTE="1", NO_COLOR="1", BEVY_ASSET_ROOT=str(ROOT))
    return env


def port_free() -> None:
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
            sock.bind(("127.0.0.1", PORT))
    except OSError as error:
        raise Invalid(f"UDP {PORT} is taken on this machine: another local run holds it ({error})") from error


def cmd_pose(args) -> int:
    """The planner's pose for one pass at a held speed, as a `spawn_poses` entry."""
    ram = json.loads(args.ram.read_text())
    ram.pop("contacts")
    ram["contact"] = {"Held": {"speed_m_s": args.speed_m_s, "within_m_s": 0.5, "runup_margin": args.runup_margin}}
    port_free()
    env = dict(local_env(), OVERMATCH_SERVER_BIND="127.0.0.1", OVERMATCH_BOT="0", OVERMATCH_SERVER_STATS_S="1",
               OVERMATCH_RAM=json.dumps(ram, separators=(",", ":")))
    server = subprocess.Popen([str(args.bin / "overmatch-server")], cwd=ROOT, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, text=True)
    try:
        for line in server.stdout:
            if line.startswith("ram_plan "):
                plan = json.loads(line.removeprefix("ram_plan "))["plan"]
                (x, _, z), rot = plan["spawn"], plan["rotation"]
                print(f"(at: ({x:.3f}, {z:.3f}), rot: ({rot[0]:.6f}, {rot[1]:.6f}, {rot[2]:.6f}, {rot[3]:.6f}))"
                      f"  // {args.ram.stem}: run-up {plan['runup_m']:.1f} m, clear at {plan['clear_m']:.1f} m")
                return 0
        raise Invalid("the server ended without a ram_plan line")
    finally:
        server.kill()
        server.wait()


def cmd_local(args) -> int:
    workload = load(args.workload)
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    port_free()
    script = None
    if workload["server_script"] is not None:
        script = out / "server.harness.ron"
        script.write_text(workload["server_script"] + "\n")
    client_ron = out / "client.harness.ron"
    client_ron.write_text(client_script(workload, 2 * LOCAL_ADMISSION_S) + "\n")
    env = local_env()
    children, logs = [], []

    def spawn(binary: str, log_path: Path, extra: dict[str, str]):
        log = log_path.open("w")
        logs.append(log)
        children.append(subprocess.Popen([str(args.bin / binary)], cwd=ROOT, env=dict(env, **extra), stdout=log,
                                         stderr=subprocess.STDOUT))

    server_log = out / "server.log"
    try:
        spawn("overmatch-server", server_log,
              dict(server_levers(workload, script and str(script)), OVERMATCH_SERVER_BIND="127.0.0.1"))
        deadline = time.monotonic() + LOCAL_ADMISSION_S
        while "listening" not in server_log.read_text(errors="replace"):
            if children[0].poll() is not None or time.monotonic() > deadline:
                raise Invalid(f"the server did not listen; see {server_log}")
            time.sleep(0.2)
        for k in range(workload["clients"]):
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
    result = analyse(args.log.read_text(errors="replace"), load(args.workload))
    print(render(result))
    return 0 if result["valid"] else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    binary = dict(type=Path, default=ROOT / "target/debug", help="built binaries (default target/debug)")
    local = sub.add_parser("local", help="rehearse one workload on this machine")
    local.add_argument("workload", type=Path)
    local.add_argument("--out", type=Path, required=True)
    local.add_argument("--bin", **binary)
    read = sub.add_parser("read", help="read one workload's kept server log")
    read.add_argument("workload", type=Path)
    read.add_argument("log", type=Path)
    pose = sub.add_parser("pose", help="the ram planner's spawn pose for a pass at a held speed")
    pose.add_argument("ram", type=Path, help="a shipped pass, scripts/perf/ram-*.json")
    pose.add_argument("--speed-m-s", type=float, required=True)
    pose.add_argument("--runup-margin", type=float, required=True)
    pose.add_argument("--bin", **binary)
    args = parser.parse_args(argv)
    try:
        return {"local": cmd_local, "read": cmd_read, "pose": cmd_pose}[args.cmd](args)
    except Invalid as error:
        print(f"drive_price: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
