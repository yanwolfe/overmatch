"""E3 ruler: replay three shuttle leg rules over a kept drive's tank rows and say where they part.
Game state only.

    leg_replay.py tmp/e3-t0 REACH

- `old`: the rule before the lost state: a return's nearest approach is its least distance, and a
  recession outside the reach changes nothing;
- `new`: the lost state's first form: any tick of forward travel sets the nearest approach where
  the hull stands;
- `refined`: forward travel moves the nearest approach out by that tick's growth of distance,
  never past the hull; the shipped form (`harness::Leg::Back`) also moves it in when forward
  travel brings the hull nearer.

The shuttle decides tick t on the authority pose before that tick's step, which is row t-1's place;
forward travel is read from the row's forward velocity (the rows carry no heading). It checks the
`new` rule's legs against the log's, which ran it, and prints the rows around where `old` and
`new` part. Its output over that drive, whose log is not kept, is `leg-replay.txt`."""
import math
import sys
from pathlib import Path

sys.path.insert(0, ".agents/scratch/e3-ruler-2026-12-04")
import readings  # noqa: E402

folder, reach = Path(sys.argv[1]), float(sys.argv[2])
ARRIVAL, OVERSHOOT = 1.0, 1.0
rows = readings.ticks(folder)
dt = rows[0]["dt_s"]
for k in range(len(rows[0]["tanks_at"])):
    series = [tick["tanks_at"][k] for tick in rows]
    first = next(i for i, row in enumerate(series) if any(row["drive"]))
    origin = series[first - 1]["at_m"]
    states = {"old": ["out", None], "new": ["out", None], "refined": ["out", None]}
    leg, mismatches, parted = 0.0, 0, None
    for i in range(first, len(series)):
        place = series[i - 1]["at_m"]
        away = math.dist(place, origin)
        forward = series[i - 1]["forward_m_s"] > 0
        for name, state in states.items():
            kind, nearest = state
            if kind == "out":
                if away >= reach:
                    state[:] = ["back", away]
            elif away <= ARRIVAL:
                state[:] = ["out", None]
            elif name == "new" and forward:
                state[1] = away
            elif name == "refined" and forward:
                state[1] = min(nearest + max(0.0, away - math.dist(series[i - 2]["at_m"], origin)), away)
            elif away > nearest + OVERSHOOT and (nearest < reach or name == "new"):
                state[:] = ["out" if nearest < reach else "lost", None]
            else:
                state[1] = min(nearest, away)
        throttle = series[i]["drive"][0]
        leg = math.copysign(1, throttle) if throttle else leg
        if {"out": 1.0, "back": -1.0}.get(states["new"][0]) != leg:
            mismatches += 1
        if k == 0 and rows[i]["tick"] in (6318, 6319, 6320):
            print("  ", rows[i]["tick"], {name: state[0] for name, state in states.items()})
        if states["old"][0] != states["refined"][0]:
            print(f"  refined parts from old at tick {rows[i]['tick']}")
        if states["old"][0] != states["new"][0]:
            parted = (rows[i]["tick"], round((i - first) * dt, 2), states["old"][0], states["new"][0], round(away, 3))
            break
    print(f"tank {k}: ticks where the replayed shipped rule's leg differs from the log's: {mismatches}; "
          f"the rules part at (tick, s after first command, old, new, m from origin): {parted}")
    if parted:
        at = next(i for i, tick in enumerate(rows) if tick["tick"] == parted[0])
        for i in range(at - 12, at + 4):
            row = series[i]
            print(f"  tick {rows[i]['tick']}: {math.dist(row['at_m'], origin):.3f} m, forward {row['forward_m_s']:.3f} m/s, "
                  f"drive {row['drive']}, still {row['still_ticks']}")
