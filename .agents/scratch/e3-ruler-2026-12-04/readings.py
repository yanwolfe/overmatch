"""E3 ruler: what the three local E3 drives' recorder rows say beyond `drive_price.py spread`.
Game state only (hull places and speeds, loose pieces awake); no tick time is read.

    readings.py tmp/e3-t0 tmp/e3-t1 tmp/e3-t2   # trajectories 0, 1, 2: server.log and result.json

Prints, MEASURED from the recorder's tick rows:
- each drive's tank states over the recorder ticks all three hold (a slower drive covers fewer);
- each drive's turn-backs, holds, longest stillness, yaw off the line and pace per whole minute
  per tank;
- where each nudged trajectory parts from trajectory 0: the first recorder tick a tank's place
  differs by more than twice the nudge, the first tick the awake loose-piece count differs, and the
  largest distance between one tank's places on one tick;
- each drive's simulated seconds (recorder ticks times their timestep) inside the observation;
- the still run (the row's `still_ticks`) that follows each change of throttle sign, against
  HOLD_S;
- each tank's advance on its outward and its return legs;
- the mean bytes of a tank row and of a stats line in the server's log.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
import drive_price  # noqa: E402

NUDGE_M = 0.001  # E3's nudges_m, m.


def ticks(folder: Path) -> list[dict]:
    rows = [row for _, row in drive_price.stats_rows((folder / "server.log").read_text(errors="replace"))
            if "loadtest" in row and row["loadtest"]["elapsed_s"] is not None]
    out = [tick for row in rows for tick in row["loadtest"]["ticks"]]
    assert all(t["tick"] == i + 1 for i, t in enumerate(out)), "tick rows are unbroken"
    observe = json.loads((folder / "result.json").read_text())["observe_s"]
    # Rows come in combatant order, which is connect order; put each tank in the order of its
    # spawn's x, so a tank is compared with itself across drives.
    order = sorted(range(len(out[0]["tanks_at"])), key=lambda k: out[0]["tanks_at"][k]["at_m"][0])
    return [t | {"tanks_at": [t["tanks_at"][k] for k in order]} for t in out if t["elapsed_s"] <= observe]


def places(tick: dict) -> list[tuple[float, float]]:
    return [(row["at_m"][0], row["at_m"][2]) for row in tick["tanks_at"]]


def parting(base: list[dict], other: list[dict]) -> dict:
    common = min(len(base), len(other))
    apart = [max(math.dist(a, b) for a, b in zip(places(base[i]), places(other[i]))) for i in range(common)]
    first_place = next((base[i]["tick"] for i in range(common) if apart[i] > 2 * NUDGE_M), None)
    first_awake = next((base[i]["tick"] for i in range(common) if base[i]["awake"] != other[i]["awake"]), None)
    return {"common_ticks": common, "first_place_tick": first_place, "first_awake_tick": first_awake,
            "largest_apart_m": max(apart), "apart_at_end_m": apart[common - 1]}


def reversal_stills(rows: list[dict]) -> list[float]:
    """Every tank's still runs (`still_ticks` above zero) that follow a change of throttle sign, s:
    the first still run at or after each change, sorted."""
    dt = rows[0]["dt_s"]
    out = []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        sign = 0.0
        for i, row in enumerate(series):
            if not row["drive"][0] or math.copysign(1, row["drive"][0]) == sign:
                continue
            changed, sign = sign != 0.0, math.copysign(1, row["drive"][0])
            start = next((j for j in range(i, len(series)) if series[j]["still_ticks"] > 0), None)
            if changed and start is not None:
                end = next((j for j in range(start, len(series)) if series[j]["still_ticks"] == 0), len(series))
                out.append(round((end - start) * dt, 3))
    return sorted(out)


def turn_backs(rows: list[dict]) -> list[list[dict]]:
    """Per tank (spawn x order), each turn back: when it began, s after the tank's first command;
    how far its heading stood off its line's (its heading on the tick before that command); how
    long it took, s; and how far the hull stood from its origin then, m."""
    dt = rows[0]["dt_s"]
    out = []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        line, origin = series[first - 1]["heading_deg"], series[first - 1]["at_m"]
        episodes, start = [], None
        for i in range(first, len(series)):
            steering = series[i]["drive"][1] != 0
            if steering and start is None:
                start = i
            if start is not None and (not steering or i == len(series) - 1):
                off = (series[start - 1]["heading_deg"] - line + 180) % 360 - 180
                place = series[start - 1]["at_m"]
                episodes.append({"at_s": round((start - first) * dt, 2), "off_line_deg": round(off, 1),
                                 "took_s": round((i - start) * dt, 2),
                                 "from_origin_m": round(math.dist((place[0], place[2]), (origin[0], origin[2])), 2)})
                start = None
        out.append(episodes)
    return out


def common_states(drives: list[list[dict]]) -> list[list[dict]]:
    """Each drive's tank states (`drive_price.shuttle_tanks`) over the recorder ticks every drive
    holds, so drives that kept different paces compare over one simulated span."""
    common = min(len(rows) for rows in drives)
    workload = drive_price.load(ROOT / "scripts/aws/drive/e3-junction-shuttle.json")
    keep = ("pose", "held_pct", "working_pct", "away_pct", "pace", "legs", "turn_backs", "driven_m", "deepest_m")
    return [[{key: round(tank[key], 2) for key in keep}
             for tank in drive_price.shuttle_tanks(rows[:common], drive_price.trajectory(workload, k))]
            for k, rows in enumerate(drives)]


def holds(rows: list[dict]) -> list[list[list[float]]]:
    """Per tank (spawn x order), each hold as `drive_price` reads one: [start, length], s, the
    start after the tank's first command."""
    dt = rows[0]["dt_s"]
    out = []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        still = [row["still_ticks"] > 0 for row in series[first:]]
        episodes, at = [], 0
        for flag, n in drive_price.runs(still):
            if flag and n * dt >= drive_price.HOLD_S:
                episodes.append([round(at * dt, 2), round(n * dt, 2)])
            at += n
        out.append(episodes)
    return out


def longest_still(rows: list[dict]) -> list[float]:
    """Per tank (spawn x order), its longest stillness over its drive, s."""
    dt, out = rows[0]["dt_s"], []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        out.append(round(drive_price.longest_run([row["still_ticks"] > 0 for row in series[first:]]) * dt, 3))
    return out


def yaw_off_line(rows: list[dict]) -> list[dict]:
    """Per tank (spawn x order), how far its flat heading stood off its line's over its drive,
    degrees: the median, the 95th percentile and the largest."""
    out = []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        line = series[first - 1]["heading_deg"]
        off = sorted(abs((row["heading_deg"] - line + 180) % 360 - 180) for row in series[first:])
        out.append({"median": round(off[len(off) // 2], 1), "p95": round(off[int(0.95 * len(off))], 1),
                    "max": round(off[-1], 1)})
    return out


def row_bytes(folder: Path) -> dict:
    """What the tank rows cost in the server's own log: the mean bytes of one tank row as the
    server wrote it (`tanks_at`'s text over its rows) and the mean bytes of a stats line."""
    text = (folder / "server.log").read_text(errors="replace")
    lines = [line for line in text.splitlines() if "server_stats " in line and '"tanks_at":' in line]
    spent = rows = 0
    for line in lines:
        at = 0
        while (at := line.find('"tanks_at":', at)) >= 0:
            start, depth = line.index("[", at), 0
            for end in range(start, len(line)):
                depth += {"[": 1, "]": -1}.get(line[end], 0)
                if depth == 0:
                    break
            spent += end + 1 - start
            rows += line[start:end + 1].count('"combatant":')
            at = end
    return {"tank_row_bytes": round(spent / rows), "stats_line_bytes": round(sum(map(len, lines)) / len(lines))}


def pace_by_minute(rows: list[dict], hold_m_s: float) -> list[list[float]]:
    """Per tank (spawn x order), over each whole minute of its drive from its first command: its
    pace (`drive_price.shuttle_tanks`), the metres it made along its leg, and the share of its
    ticks still (`still_ticks` above zero), %."""
    dt, out = rows[0]["dt_s"], []
    minute = round(60 / dt)
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        leg, made = 0.0, []
        for row in series[first:]:
            leg = math.copysign(1, row["drive"][0]) if row["drive"][0] else leg
            made.append(max(0.0, leg * row["forward_m_s"]) * dt)
        still = [row["still_ticks"] > 0 for row in series[first:]]
        out.append([[round(sum(made[i:i + minute]) / (hold_m_s * minute * dt), 2), round(sum(made[i:i + minute]), 1),
                     round(100 * sum(still[i:i + minute]) / minute)]
                    for i in range(0, len(made) - minute + 1, minute)])
    return out


def advance_by_leg(rows: list[dict]) -> list[dict]:
    """Per tank (spawn x order), on its outward and its return legs: the share of its drive's ticks,
    %, and its advance along the leg (pace's numerator per tick), m/s, mean and 90th percentile."""
    out = []
    for k in range(len(rows[0]["tanks_at"])):
        series = [tick["tanks_at"][k] for tick in rows]
        first = next(i for i, row in enumerate(series) if any(row["drive"]))
        leg, by = 0.0, {"out": [], "back": []}
        for row in series[first:]:
            leg = math.copysign(1, row["drive"][0]) if row["drive"][0] else leg
            by["out" if leg > 0 else "back"].append(max(0.0, leg * row["forward_m_s"]))
        out.append({name: {"ticks_pct": round(100 * len(v) / (len(series) - first)), "mean_m_s": round(sum(v) / len(v), 2),
                           "p90_m_s": round(sorted(v)[int(0.9 * len(v))], 2)} for name, v in by.items()})
    return out


def main() -> None:
    folders = [Path(arg) for arg in sys.argv[1:]]
    drives = [ticks(folder) for folder in folders]
    common = min(len(rows) for rows in drives)
    print(f"over the {common} recorder ticks ({common * drives[0][0]['dt_s']:.1f} simulated s) every drive holds:")
    for folder, states in zip(folders, common_states(drives)):
        print(f"  {folder.name}: {json.dumps(states)}")
    for folder, rows in zip(folders, drives):
        stills = reversal_stills(rows)
        print(f"{folder.name}: {len(rows)} recorder ticks, {len(rows) * rows[0]['dt_s']:.1f} simulated s inside the "
              f"observation; the still run after each of {len(stills)} throttle sign changes, s: least "
              f"{stills[0]}, median {stills[len(stills) // 2]}, most {stills[-1]} (HOLD_S {drive_price.HOLD_S} s)")
        print(f"  turn-backs per tank (spawn x order): {json.dumps(turn_backs(rows))}")
        print(f"  holds per tank (spawn x order), [start, length] s: {json.dumps(holds(rows))}; longest "
              f"stillness per tank, s: {json.dumps(longest_still(rows))}")
        print(f"  yaw off the line per tank (spawn x order), degrees: {json.dumps(yaw_off_line(rows))}")
        hold = drive_price.load(ROOT / "scripts/aws/drive/e3-junction-shuttle.json")["hold_m_s"]
        print(f"  [pace, metres made, % still] per whole minute of drive per tank (spawn x order): "
              f"{json.dumps(pace_by_minute(rows, hold))}")
        print(f"  advance by leg per tank (spawn x order): {json.dumps(advance_by_leg(rows))}")
        print(f"  in the server's log: {json.dumps(row_bytes(folder))}")
    for folder, rows in zip(folders[1:], drives[1:]):
        print(f"{folder.name} against {folders[0].name}: {json.dumps(parting(drives[0], rows))}")


if __name__ == "__main__":
    main()
