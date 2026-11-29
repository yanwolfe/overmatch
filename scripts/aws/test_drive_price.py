#!/usr/bin/env python3
"""Offline tests of `drive_price.py`'s reading: a server log built here, no machine and no game."""

import json
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import drive_price  # noqa: E402

# Fixture data throughout: the timestep, the stage times and the counts are this file's own.
DT_S = 0.01
WORKLOAD = {"what": "fixture", "clients": 2, "bots": 0, "server_script": None,
            "client_script": "(ticks: {ticks})", "expect_falls": True, "observe_s": 10,
            "events": [{"at_s": drive_price.NEVER_S, "instances": ["a", "b"]}]}
LEAVES = ("intake_us", "structure_us", "refit_us", "publish_us", "contacts_us", "bound_us", "release_us", "crumble_us")


def tick(number: int, solve_us: float, bound_us: float, tanks: int = 2) -> dict:
    """One recorder row: the step, the contact law, and 100 us in a phase no report row names."""
    leaves = dict.fromkeys(LEAVES, 0.0) | {"bound_us": bound_us}
    phases = {"physics_step_us": solve_us, "driving_us": 100.0}
    return {"tick": number, "tanks": tanks, "elapsed_s": number * DT_S, "dt_s": DT_S, "awake": number % 7,
            "tick_us": solve_us + bound_us + 100.0, "physics_us": solve_us, "sleep_us": 0.0, "collector_us": 0.0,
            "phases_us": phases, "phases_cpu_us": dict(phases), "stages_cpu_us": dict(leaves),
            "tick_cpu_us": sum(phases.values()) + sum(leaves.values()), **leaves}


def log(ticks: list[dict], falls: tuple[int, int] = (3, 4), clients: int = 2, stamped: bool = False) -> str:
    """The ticks as one `server_stats` line per second, each with both targets and both links."""
    lines, per = [], round(1 / DT_S)
    for second, start in enumerate(range(0, len(ticks), per), 1):
        row = {"period_s": 1.0, "tick_hz": per, "overruns": 0, "cpu_pct": 50.0, "clients": clients,
               "debris": {"live": 5, "sleeping": 1, "frozen": 2},
               "send_clients": [{"link": f"l{k}", "bytes_per_s": 1000.0 * (k + 1)} for k in range(clients)],
               "loadtest": {"recipe": drive_price.recipe(WORKLOAD), "elapsed_s": float(second),
                            "window_start_s": second - 1.0, "ticks": ticks[start:start + per],
                            "sends": [{"tick": start + 1, "us": 10.0}],
                            "targets": [{"id": name, "falls": fallen, "awake": 1, "sleeping": 0, "frozen": 0}
                                        for name, fallen in zip("ab", falls)]}}
        lines.append((f"[{100 + second:12.6f}] host server[1]: " if stamped else "") + "server_stats " + json.dumps(row))
    return "\n".join(lines) + "\n"


def quiet(count: int = 1000) -> list[dict]:
    return [tick(n, 3000.0, 500.0) for n in range(1, count + 1)]


class Reading(unittest.TestCase):
    def test_a_late_tick_is_one_over_its_own_timestep_and_a_run_is_unbroken(self):
        """The report's over-budget count and longest run decide whether the hosted allocation
        fits: both are judged against the row's own `dt_s`, and a run ends at the first tick
        inside the budget."""
        ticks = quiet()
        for n in (10, 11, 12, 20, 21):
            ticks[n - 1] = tick(n, 12000.0, 500.0)
        ticks[29] = tick(30, 1000.0, 9500.0)
        result = drive_price.analyse(log(ticks), WORKLOAD)
        self.assertEqual(result["budget_us"], DT_S * 1e6)
        self.assertEqual(result["over_budget"], {"ticks": 6, "share_pct": 0.6, "longest_run": 3})
        self.assertTrue(result["valid"], result["invalid"])
        # Each late tick is led by its largest report row: the step five times, the contact law once.
        self.assertEqual(result["over_budget_largest"], {"contact solve": 5, "work-budget seam": 1})

    def test_every_stage_reaches_the_report_once(self):
        """A stage the groups do not name keeps its own row, so the rows sum to the mean tick: a
        dropped stage would price the server under its measured tick."""
        result = drive_price.analyse(log(quiet()), WORKLOAD)
        rows = drive_price.grouped(result["mean_parts_us"])
        self.assertEqual(rows["contact solve"], 3000.0)
        self.assertEqual(rows["work-budget seam"], 500.0)
        self.assertEqual(rows["driving"], 100.0)
        self.assertAlmostEqual(sum(rows.values()), result["tick_us"]["mean"])
        self.assertIn("driving", drive_price.render(result))

    def test_a_run_that_did_not_measure_its_workload_is_invalid(self):
        """The baseline and the drive-through differ by what the named constructions lost, and
        every link must be there for every period; a slow server alone invalidates nothing."""
        cases = [(log(quiet(), falls=(3, 0)), WORKLOAD, "lost no chunk"),
                 (log(quiet()), WORKLOAD | {"expect_falls": False}, "leaves alone"),
                 (log(quiet(), clients=1), WORKLOAD, "every client"),
                 (log([tick(n, 3000.0, 500.0, tanks=1 + (n < 500)) for n in range(1, 1001)]), WORKLOAD, "tanks in play")]
        for text, workload, cause in cases:
            with self.subTest(cause=cause):
                result = drive_price.analyse(text, workload)
                self.assertFalse(result["valid"])
                self.assertIn(cause, "; ".join(result["invalid"]))
        slow = drive_price.analyse(log([tick(n, 30000.0, 500.0) for n in range(1, 1001)]), WORKLOAD)
        self.assertTrue(slow["valid"], slow["invalid"])
        self.assertEqual(slow["over_budget"]["longest_run"], 1000)

    def test_a_log_short_of_the_observation_is_incomplete_and_a_cut_record_is_refused(self):
        """A runner waits on `Incomplete` and stops on anything else: a line the journal cut is a
        broken instrument, never a shorter run."""
        with self.assertRaises(drive_price.Incomplete):
            drive_price.analyse(log(quiet(500)), WORKLOAD)
        cut = log(quiet()).replace('"targets"', '"targets', 1)
        with self.assertRaisesRegex(drive_price.Invalid, "not JSON"):
            drive_price.analyse(cut, WORKLOAD)

    def test_a_journal_gives_the_observation_on_the_machines_clock(self):
        """The machine's sampler is read over this span, so it starts a period before the first
        whole line and ends at the last."""
        result = drive_price.analyse(log(quiet(), stamped=True), WORKLOAD)
        self.assertEqual(result["span_kernel_s"], [100.0, 110.0])
        self.assertIsNone(drive_price.analyse(log(quiet()), WORKLOAD)["span_kernel_s"])


if __name__ == "__main__":
    unittest.main()
