"""capread.py: one hosted drive's kept rows (`results.json`, `ticks.json.gz`, the harness's session
output) read once, and the estimators every reader here shares. Game state only: ticks of the game
server, its loose building pieces and its tanks.

Estimators (the earlier re-run's, `capacity-rerun-2026-12-02.md` Method):
- a tick is late (over budget) when its wall time exceeds its own timestep;
- CPUs busy is the recorder's tick CPU over tick wall, sums over sums;
- the world's lag is each row's wall stamp since the first row less its simulated time since then;
- the idle tick is the median tick with no awake piece; p, a piece's price above it, is the sum of
  (tick - idle) over the sum of awake pieces, over the ticks with an awake piece;
- solver us a constraint is `drive_price.SOLVER`'s timers over the constraints built, sums over sums;
- a 10 s bin is slow when its CPUs busy is under 1.38 (the five-questions split); the first bin is
  left out of the slow/fast split, as there.
"""

from __future__ import annotations

import gzip
import json
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
from drive_price import SOLVER  # noqa: E402

BIN_S = 10.0
SLOW_BUSY = 1.38


class Drive:
    def __init__(self, folder: Path):
        self.folder = folder
        self.result = json.loads((folder / "results.json").read_text())
        with gzip.open(folder / "ticks.json.gz", "rt") as text:
            self.lines = json.load(text)
        observe = self.result["observe_s"]
        rows = sorted((row for line in self.lines for row in line["ticks"]), key=lambda r: r["tick"])
        # The observation, as `drive_price.analyse` cuts it: rows stamped within observe_s.
        self.rows = [r for r in rows if r["elapsed_s"] <= observe]
        self.dt = self.rows[0]["dt_s"]
        self.name = f"{folder.parent.name}/{folder.name}"

    def sim_s(self, row: dict) -> float:
        return row["tick"] * self.dt

    def window(self, lo_s: float, hi_s: float) -> list[dict]:
        """Rows whose simulated end lies in [lo_s, hi_s)."""
        return [r for r in self.rows if lo_s <= self.sim_s(r) < hi_s]

    def lag_ms(self) -> list[float]:
        first = self.rows[0]
        return [((r["elapsed_s"] - first["elapsed_s"]) - (r["tick"] - first["tick"]) * self.dt) * 1e3
                for r in self.rows]

    def targets(self) -> list[tuple[float, dict]]:
        """Per stats line: the simulated time of its last tick, and each named construction's counts."""
        out = []
        for line in self.lines:
            if line["ticks"]:
                out.append((line["ticks"][-1]["tick"] * self.dt, {t["id"]: t for t in line["targets"]}))
        return sorted(out, key=lambda x: x[0])


def is_late(r: dict) -> bool:
    return r["tick_us"] > r["dt_s"] * 1e6


def pct(values: list[float], q: float) -> float:
    s = sorted(values)
    k = min(len(s) - 1, max(0, round(q / 100 * (len(s) - 1))))
    return s[k]


def longest_run(flags) -> int:
    best = run = 0
    for f in flags:
        run = run + 1 if f else 0
        best = max(best, run)
    return best


def busy(rows: list[dict]) -> float:
    return sum(r["tick_cpu_us"] for r in rows) / sum(r["tick_us"] for r in rows)


def whole(rows: list[dict]) -> dict:
    ticks = [r["tick_us"] / 1e3 for r in rows]
    late = [is_late(r) for r in rows]
    return {"ticks": len(rows), "mean": statistics.fmean(ticks), "p50": pct(ticks, 50), "p99": pct(ticks, 99),
            "max": max(ticks), "late": sum(late), "late_pct": 100 * sum(late) / len(rows),
            "longest": longest_run(late), "busy": busy(rows)}


def idle_us(rows: list[dict]) -> float | None:
    quiet = [r["tick_us"] for r in rows if r["awake"] == 0]
    return statistics.median(quiet) if quiet else None


def p_above_idle(rows: list[dict], idle: float) -> float | None:
    loaded = [r for r in rows if r["awake"] > 0]
    awake = sum(r["awake"] for r in loaded)
    return sum(r["tick_us"] - idle for r in loaded) / awake if awake else None


def solver_us(r: dict) -> float:
    return sum(r["avian"][name] for name in SOLVER)


def solver_per_constraint(rows: list[dict]) -> float | None:
    c = sum(r["avian"]["constraints"] for r in rows)
    return sum(solver_us(r) for r in rows) / c if c else None


def narrow_per_pair(rows: list[dict]) -> float | None:
    p = sum(r["avian"]["pairs"] for r in rows)
    return sum(r["avian"]["narrow_phase_us"] for r in rows) / p if p else None


def mean(rows: list[dict], key) -> float:
    return statistics.fmean(key(r) for r in rows)


def bins(d: Drive) -> dict[int, list[dict]]:
    out: dict[int, list[dict]] = {}
    for r in d.rows:
        out.setdefault(int((r["tick"] - 1) * d.dt // BIN_S), []).append(r)
    return out
