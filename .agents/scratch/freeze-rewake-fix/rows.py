#!/usr/bin/env python3
"""The freeze's per-tick rows of one order-test drive (game state only): reads a `drive_price.py
local` server log and prints, per recorder tick, the awake bodies and the freeze's and the thaw's
work counts, around the rows that matter, then where awake bodies last appear.

    python3 -I .agents/scratch/freeze-rewake-fix/rows.py SERVER_LOG [FIRST LAST]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts" / "aws"))
import drive_price  # noqa: E402

# `freeze_met` is read from the base run alone: the fix deletes the count.
COUNTS = ("froze_pieces", "thawed_pieces", "thaw_reach", "thaw_support", "thaw_load", "freeze_met")


def ticks(path):
    """Every recorder tick the log holds, read as `drive_price.analyse` reads them, unbroken."""
    running = [row["loadtest"] for _, row in drive_price.stats_rows(Path(path).read_text(errors="replace"))
               if "loadtest" in row and row["loadtest"]["elapsed_s"] is not None]
    return drive_price.read_tick_samples(running, None)[0]


def main():
    rows = ticks(sys.argv[1])
    first, last = (int(sys.argv[2]), int(sys.argv[3])) if len(sys.argv) > 3 else (3165, 3190)
    print("tick elapsed_s awake " + " ".join(COUNTS))
    for tick in rows[first - 1:last]:
        work = tick["work"]
        print(tick["tick"], f"{tick['elapsed_s']:.2f}", tick["awake"],
              " ".join(str(work.get(name, "-")) for name in COUNTS))
    awake = [t["tick"] for t in rows if t["awake"] > 0]
    print(f"rows {len(rows)}; last tick with an awake body: {awake[-1] if awake else None}")
    for name in COUNTS:
        hits = [(t["tick"], t["work"][name]) for t in rows if t["work"].get(name)]
        print(f"{name}: {sum(n for _, n in hits)} over {len(hits)} ticks; last at {hits[-1][0] if hits else None}")
    thawed = [(t["tick"], t["work"]["thawed_pieces"]) for t in rows if t["work"].get("thawed_pieces")]
    print("ticks with a thaw:", thawed[:40])


if __name__ == "__main__":
    main()
