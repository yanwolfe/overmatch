"""Fixture 1's tables (the game's track physics on loose building pieces, game state only).

Reads the park probe's stdout (`PARK-SETUP`, `PARK` and `PARK-RELEASE` lines) and prints, per
run, what each kill line reads. Usage: python3 park_table.py <probe output>

- Parked: the last 2 s of the 4 s after the crane lets go.
- KL1: per pinned piece-step, its fastest touching point's speed past its supports (fixed matter,
  or a body whose centre lies lower: the pin's own chain; the tank left out) against the push-out
  of its deepest sink (rate x sink); the worst excess is listed.
- KL2: verdict changes in the parked window, and parked steps a station bears on a free piece.
- KL3: the parked hull's mean height and pitch, with its jitter (sd, largest step).
- KL4: the fastest piece after first touch, beside the belts' fastest speed; the fastest before
  touch is listed apart (gravity alone moves a piece then).
- KL5: a kick is the change of the hull's vertical impulse from one step to the next (the second
  difference of its vertical momentum, gravity and a steady support cancelling), read at each step
  a verdict changes after the crane lets go, beside its largest value at any parked step.
"""

import json
import statistics
import sys

STATION_LAW_NS = 388.0  # DERIVED: 12.4 kN x 31.25 ms, the report's KL5.
OVERLAP_SPEED = 1.25  # DERIVED: the report's KL4 allowance past the belt's speed (m/s).
PARK_TICKS = 128  # The probe's PARK_TICKS: 4 s at 32 Hz.


def state(piece):
    if piece["pin"]:
        return "pinned"
    if piece["freed"]:
        return "freed"
    return "-"


def main(path):
    setups, runs, released = {}, {}, {}
    with open(path) as f:
        for line in f:
            if line.startswith("PARK-SETUP "):
                row = json.loads(line[len("PARK-SETUP "):])
                setups[row["case"]] = row
            elif line.startswith("PARK-RELEASE "):
                row = json.loads(line[len("PARK-RELEASE "):])
                released[row["case"]] = (row["t"], row["touch"])
            elif line.startswith("PARK "):
                row = json.loads(line[len("PARK "):])
                runs.setdefault(row["case"], []).append(row)
            elif line.startswith("PARK-FAILED"):
                print("FAILED:", line.strip())

    order = sorted(runs, key=lambda c: (c.rsplit(" ", 1)[0], c.rsplit(" ", 1)[1]))
    print("| run | touch, release (tick) | verdicts from touch, per piece (pinned/freed/neither"
          " steps) | changes from touch | changes parked | freed steps parked |")
    print("|---|---|---|---|---|---|")
    summary = {}
    for case in order:
        rows = sorted(runs[case], key=lambda r: r["t"])
        let_go, first = released[case]
        after = [r for r in rows if r["t"] >= first]
        parked = [r for r in rows if r["t"] > let_go + PARK_TICKS // 2]
        names = [p["n"] for p in rows[0]["pieces"]]
        counts, flips, flips_parked, freed_parked = [], [], 0, 0
        flip_ticks = set()
        for i, name in enumerate(names):
            seq = [state(r["pieces"][i]) for r in after]
            counts.append(f"{name} {seq.count('pinned')}/{seq.count('freed')}/{seq.count('-')}")
            changes = [after[k]["t"] for k in range(1, len(seq)) if seq[k] != seq[k - 1]]
            flips.append(f"{name} {len(changes)}")
            flip_ticks.update(changes)
            pseq = [state(r["pieces"][i]) for r in parked]
            flips_parked += sum(1 for k in range(1, len(pseq)) if pseq[k] != pseq[k - 1])
            freed_parked += pseq.count("freed")
        print(f"| {case} | {first}, {let_go} | {'; '.join(counts)} | {'; '.join(flips)} |"
              f" {flips_parked} | {freed_parked} |")
        summary[case] = (rows, first, let_go, parked, flip_ticks)

    print()
    print("| run | KL1: worst pinned speed past supports (m/s) | its allowance (m/s) |"
          " worst excess (m/s) | KL4: fastest piece from touch (m/s) | belt (m/s) |"
          " fastest before touch (m/s) |")
    print("|---|---|---|---|---|---|---|")
    for case in order:
        rows, first, let_go, parked, flip_ticks = summary[case]
        worst = (float("-inf"), 0.0, 0.0, 0)
        fastest, before, belt = 0.0, 0.0, 0.0
        for r in rows:
            belt = max(belt, r["belt"])
            for p in r["pieces"]:
                if r["t"] >= first:
                    fastest = max(fastest, p["v"])
                else:
                    before = max(before, p["v"])
                if p["pin"]:
                    allowance = p["rate"] * p["sink"]
                    excess = p["past"] - allowance
                    if excess > worst[0]:
                        worst = (excess, p["past"], allowance, r["t"])
        kl1 = ("never pinned | | " if worst[0] == float("-inf") else
               f"{worst[1]:.5f} (t{worst[3]}) | {worst[2]:.5f} | {worst[0]:+.5f}")
        print(f"| {case} | {kl1} | {fastest:.4f} | {belt:.4f} | {before:.4f} |")

    print()
    print("| run | parked height (mm over rest) | jitter (sd; largest step, mm) | parked pitch"
          " (deg) | sd (deg) | parked roll (deg) | KL5: kicks at changes after release (N s) |"
          " largest parked kick (N s) |")
    print("|---|---|---|---|---|---|---|---|")
    for case in order:
        rows, first, let_go, parked, flip_ticks = summary[case]
        ys = [r["y"] * 1000.0 for r in parked]
        pitches = [r["pitch"] * 57.29578 for r in parked]
        rolls = [r["roll"] * 57.29578 for r in parked]
        steps = [abs(ys[k] - ys[k - 1]) for k in range(1, len(ys))]
        by_t = {r["t"]: r for r in rows}

        def kick(t):
            if t - 2 not in by_t or t not in by_t:
                return None
            return abs(by_t[t]["py"] - 2.0 * by_t[t - 1]["py"] + by_t[t - 2]["py"])

        kicks = [kick(t) for t in sorted(flip_ticks) if t > let_go + 2]
        kicks = [k for k in kicks if k is not None]
        parked_kicks = [kick(r["t"]) for r in parked if kick(r["t"]) is not None]
        kl5 = ", ".join(f"{k:.0f}" for k in kicks) if kicks else "no change"
        print(f"| {case} | {statistics.mean(ys):.3f} | {statistics.pstdev(ys):.4f};"
              f" {max(steps):.4f} | {statistics.mean(pitches):.4f} |"
              f" {statistics.pstdev(pitches):.5f} | {statistics.mean(rolls):.4f} | {kl5} |"
              f" {max(parked_kicks):.1f} |")

    print()
    print("| run | piece (m) | mass (kg) | top (m) | droop travel (m) |")
    print("|---|---|---|---|---|")
    for case in order:
        s = setups[case]
        dims = " x ".join(f"{x:.3f}" for x in s["board"])
        print(f"| {case} | {dims} | {s['mass']:.2f} | {s['top']:.3f} | {s['droop']:.4f} |")
    print()
    print(f"KL5 line: {STATION_LAW_NS} N s; KL4 line: belt + {OVERLAP_SPEED} m/s.")


if __name__ == "__main__":
    main(sys.argv[1])
