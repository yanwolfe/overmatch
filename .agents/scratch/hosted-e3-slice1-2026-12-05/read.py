"""read.py DRIVE_DIR...: one hosted drive per folder (`results.json`, `ticks.json.gz`, a harness
session's output), read for the tanks-in-rubble price. Game state only: ticks of the game server,
its loose building pieces and its tanks.

`hosted-e3-repaired-2026-12-05/read.py`, plus the belts' pass of track contact slice 1 (`belts`):
- `belt_read_us`, `belt_settle_us`, `belt_close_us` (`src/net/server_stats.rs`), additive leaves
  inside the physics step, debited from `phases_us.physics_step_us`, which is printed raw beside
  `phases_us.driving_us` (a build before slice 1 reports `belt_contacts_us` instead);
- the #425 instrument, present only on a build that carries it: `detail.belt_face_scan_us`, the
  wall time of `stop_contacts::by_owner` inside `belt_settle_us`, and `work.belt_face_scan_points`
  and `work.belt_face_points`, the solver points it scanned and those it found on a belt face.

Estimators are `capacity-rerun-2026-12-03/capread.py`'s (a late tick, CPUs busy, the world's lag,
the idle tick, p). Added here:
- a spike is a tick whose own wall time passes two budgets (the owner's "more than two ticks late");
- the rubble's cost by stage is each stage's mean over the ticks with an awake piece less its mean
  over the ticks with none (`drive_price.grouped` over `collapse.ram_parts`);
- the tank states are the harness's (`results.json` `tanks_driven`, `drive_price.shuttle_tanks`).
"""

from __future__ import annotations

import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "capacity-rerun-2026-12-03"))
import capread as c  # noqa: E402
from collapse import ram_parts  # noqa: E402
from drive_price import grouped  # noqa: E402

BIN_S = 60.0


def stages(rows: list[dict]) -> dict[str, float]:
    total: dict[str, float] = {}
    for r in rows:
        for name, us in grouped(ram_parts(r)).items():
            total[name] = total.get(name, 0.0) + us
    return {name: us / len(rows) / 1e3 for name, us in total.items()} if rows else {}


def belts(rows: list[dict], loaded: list[dict], quiet: list[dict]) -> None:
    # A build before slice 1 has one bracket, `belt_contacts_us`, outside the step.
    leaves = [name for name in ("belt_contacts_us", "belt_read_us", "belt_settle_us", "belt_close_us")
              if name in rows[0]]
    fields = {name: (lambda name: lambda r: r[name])(name) for name in leaves}
    fields["phases_us.driving_us"] = lambda r: r["phases_us"]["driving_us"]
    fields["phases_us.physics_step_us"] = lambda r: r["phases_us"]["physics_step_us"]
    scan = "belt_face_scan_us" in rows[0].get("detail", {})
    if scan:
        fields["detail.belt_face_scan_us"] = lambda r: r["detail"]["belt_face_scan_us"]
    print("belts, ms a tick: whole | ticks with awake pieces | ticks with none | over-budget ticks | p99 | max")
    late = [r for r in rows if c.is_late(r)]
    for name, get in fields.items():
        values = sorted(get(r) / 1e3 for r in rows)
        part = lambda rs: c.mean(rs, get) / 1e3 if rs else float("nan")  # noqa: E731
        print(f"  {name:28} {part(rows):6.3f} | {part(loaded):6.3f} | {part(quiet):6.3f} | {part(late):6.3f} | "
              f"{c.pct(values, 99):6.3f} | {values[-1]:6.3f}")
    if scan:
        work = lambda key: sum(r["work"][key] for r in rows)  # noqa: E731
        scanned, found = work("belt_face_scan_points"), work("belt_face_points")
        us = sum(r["detail"]["belt_face_scan_us"] for r in rows)
        settle = sum(r["belt_settle_us"] for r in rows)
        print(f"  face scan: {scanned / len(rows):.0f} points scanned a tick, {found / len(rows):.1f} on a belt "
              f"face ({100 * found / scanned if scanned else float('nan'):.2f} %); "
              f"{1e3 * us / scanned if scanned else float('nan'):.1f} ns a scanned point; "
              f"{100 * us / settle if settle else float('nan'):.0f} % of belt_settle_us; "
              f"{100 * us / sum(r['tick_us'] for r in rows):.2f} % of the tick")


def drive(folder: Path) -> None:
    d = c.Drive(folder)
    rows, res = d.rows, d.result
    budget = d.dt * 1e3
    w = c.whole(rows)
    ticks = sorted(r["tick_us"] / 1e3 for r in rows)
    lag = d.lag_ms()
    idle = c.idle_us(rows)
    loaded = [r for r in rows if r["awake"] > 0]
    quiet = [r for r in rows if r["awake"] == 0]
    wall = rows[-1]["elapsed_s"] - rows[0]["elapsed_s"]
    sim = (rows[-1]["tick"] - rows[0]["tick"]) * d.dt
    share = lambda ms: f"{ms:.2f} ms ({100 * ms / budget:.0f} %)"  # noqa: E731
    print(f"== {d.name}, trajectory {res['trajectory']}: "
          f"{'VALID' if res['valid'] else 'INVALID: ' + '; '.join(res['invalid'])}; {w['ticks']} ticks; "
          f"commit {res['settings']['commit'][:10]}; {res['host']['cpus']} CPUs {res['host']['model']}")
    print(f"tick: mean {share(w['mean'])}, p50 {share(w['p50'])}, p95 {share(c.pct(ticks, 95))}, "
          f"p99 {share(w['p99'])}, max {share(w['max'])}")
    print(f"over budget {w['late']} ({w['late_pct']:.1f} %), longest run {w['longest']}; spikes over two budgets "
          f"{sum(t > 2 * budget for t in ticks)}; CPUs busy {w['busy']:.3f}")
    behind = [d.sim_s(r) for r, ms in zip(rows, lag) if ms > 2 * budget]
    print(f"lag: end {lag[-1]:.0f} ms ({lag[-1] / budget:.0f} ticks), worst {max(lag):.0f} ms; p50 / p95 / p99 "
          f"{c.pct(lag, 50) / budget:.1f} / {c.pct(lag, 95) / budget:.1f} / {c.pct(lag, 99) / budget:.1f} ticks; "
          f"over two ticks behind on {100 * len(behind) / len(rows):.1f} % of ticks, first at "
          f"{behind[0] if behind else float('nan'):.1f} simulated s; "
          f"{(len(rows) - 1) / wall:.2f} ticks a wall second, {sim:.1f} simulated s in {wall:.1f} wall s")
    gaps = [(b["elapsed_s"] - a["elapsed_s"]) * 1e3 for a, b in zip(rows, rows[1:])]
    print(f"lag gained {sum(max(0.0, b - a) for a, b in zip(lag, lag[1:])) / 1e3:.1f} s and caught up "
          f"{sum(max(0.0, a - b) for a, b in zip(lag, lag[1:])) / 1e3:.1f} s; tick-to-tick interval p50 / p99 / max "
          f"{c.pct(gaps, 50):.2f} / {c.pct(gaps, 99):.2f} / {max(gaps):.2f} ms")
    m = res["machine"]
    print(f"machine: busy {m['busy_pct']}, steal {m['steal_pct']:.2f} %; server unit {m['server_cpu_pct']:.0f} %, "
          f"journald {m['journald_cpu_pct']:.1f} %; client machine busy {m['client_machine_busy_pct']:.0f} %")
    tank = [r["contacts"]["islands"]["awake_pieces_with_tank"] for r in loaded]
    p = c.p_above_idle(rows, idle) if idle is not None else None
    print(f"awake: peak {max(r['awake'] for r in rows)}, end {rows[-1]['awake']}, mean {c.mean(rows, lambda r: r['awake']):.0f}, "
          f"mean while any {c.mean(loaded, lambda r: r['awake']):.0f} over {len(loaded)} ticks; in tank islands while any "
          f"{statistics.fmean(tank):.0f}, peak {max(tank)}")
    print(f"idle tick median {idle / 1e3 if idle is not None else float('nan'):.3f} ms over {len(quiet)} ticks; "
          f"p above idle {p if p else float('nan'):.1f} us a piece")
    avian = lambda key: c.mean(rows, lambda r: r["avian"][key]) / 1e3  # noqa: E731
    print(f"avian, ms a tick (timers nested in the contact solve): narrow phase {avian('narrow_phase_us'):.2f} over "
          f"{c.mean(rows, lambda r: r['avian']['pairs']):.0f} pairs; solver {c.mean(rows, c.solver_us) / 1e3:.2f} over "
          f"{c.mean(rows, lambda r: r['avian']['constraints']):.0f} constraints; collider tree update "
          f"{avian('collider_tree_update_us'):.2f}; swept CCD {avian('swept_ccd_us'):.2f}; integration "
          f"{avian('integrate_velocities_us') + avian('integrate_positions_us'):.2f}; broad phase "
          f"{avian('broad_phase_us'):.2f}")
    whole, wet, dry = stages(rows), stages(loaded), stages(quiet)
    late = stages([r for r in rows if c.is_late(r)])
    print("stage, ms a tick: whole | ticks with awake pieces | ticks with none | rubble's (with less without) | "
          "over-budget ticks")
    for name in sorted(whole, key=whole.get, reverse=True):
        print(f"  {name:22} {whole[name]:6.2f} | {wet.get(name, 0):6.2f} | "
              f"{dry.get(name, float('nan')):6.2f} | {wet.get(name, 0) - dry.get(name, 0):6.2f} | {late.get(name, 0):6.2f}")
    belts(rows, loaded, quiet)
    print(f"over-budget ticks each stage led: {res['over_budget_largest']}")
    print(f"falls {res['falls']}; loose at end {res['loose']['end']}; awake seconds {res['awake_s']}")
    tanks = res["tanks_driven"] or []
    lost = [t for t in tanks if t["away_at"]]
    for t in tanks if len(tanks) <= 4 else []:
        print(f"  pose {t['pose']}: held {t['held_pct']:.1f} %, working {t['working_pct']:.1f} %, away "
              f"{t['away_pct']:.1f} %, pace {t['pace']:.2f}, legs {t['legs']}, turn-backs {t['turn_backs']}, "
              f"driven {t['driven_m']:.0f} m, deepest {t['deepest_m']:.2f} m, lost {t['away_at']}")
    if len(tanks) > 4:
        for key in ("held_pct", "away_pct", "pace", "legs", "turn_backs", "deepest_m"):
            values = [t[key] for t in tanks]
            print(f"  {len(tanks)} tanks, {key}: {min(values):.2f} to {max(values):.2f}, mean {statistics.fmean(values):.2f}")
        print(f"  lost: {[(t['pose'], t['away_at']) for t in lost]}")
    lags = dict(zip((r["tick"] for r in rows), lag))
    print(f"{BIN_S:.0f} s bins: sim s | tick ms | late % | awake | in tank islands | CPUs busy | lag at end, ticks")
    bins: dict[int, list[dict]] = {}
    for r in rows:
        bins.setdefault(int((r["tick"] - 1) * d.dt // BIN_S), []).append(r)
    for b, rs in sorted(bins.items()):
        print(f"  {b * BIN_S:4.0f} | {c.mean(rs, lambda r: r['tick_us']) / 1e3:6.2f} | "
              f"{100 * sum(map(c.is_late, rs)) / len(rs):5.1f} | {c.mean(rs, lambda r: r['awake']):5.0f} | "
              f"{c.mean(rs, lambda r: r['contacts']['islands']['awake_pieces_with_tank']):5.0f} | {c.busy(rs):.2f} | "
              f"{lags[rs[-1]['tick']] / budget:.0f}")


def main() -> int:
    for folder in sys.argv[1:]:
        drive(Path(folder))
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
