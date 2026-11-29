#!/usr/bin/env python3
"""Offline tests of `drive_price.py`'s reading: a server log built here, no machine and no game."""

import json
import gzip
import math
import tempfile
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import drive_price  # noqa: E402

# Fixture data throughout: the timestep, the stage times and the counts are this file's own.
DT_S = 0.01
WORKLOAD = {"what": "fixture", "clients": 2, "bots": 0, "server_script": "(server_drives: true, drive: Idle, spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1)), (at: (1, 0), rot: (0, 0, 0, 1))])", "expect_falls": True, "observe_s": 10,
            "events": [{"at_s": 1.0e6, "instances": ["a", "b"]}]}
LEAVES = ("intake_us", "structure_us", "refit_us", "publish_us", "contacts_us", "bound_us", "release_us", "crumble_us")


def tick(number: int, solve_us: float, bound_us: float, tanks: int = 2) -> dict:
    """One recorder row: the step, the contact law, and 100 us in a phase no report row names."""
    leaves = dict.fromkeys(LEAVES, 0.0) | {"bound_us": bound_us}
    phases = {"physics_step_us": solve_us, "driving_us": 100.0, "publication_ecs_us": 0.0, "construction_ecs_us": 0.0}
    return {"tick": number, "tanks": tanks, "elapsed_s": number * DT_S, "dt_s": DT_S, "awake": number % 7,
            "tick_us": solve_us + bound_us + 100.0, "physics_us": solve_us, "sleep_us": 0.0, "collector_us": 0.0,
            "phases_us": phases, "phases_cpu_us": dict(phases), "stages_cpu_us": dict(leaves),
            "tick_cpu_us": sum(phases.values()) + sum(leaves.values()),
            "avian": {"constraints": 2, "pairs": 3, "points": 4, "touching_pairs": 2, "colors": [1, 1], "narrow_phase_us": 0.0,
                      **dict.fromkeys(drive_price.SOLVER, 0.0)},
            "contacts": {"kinds": {"piece_standing": {"points": 1}}}, **leaves}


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


class SessionReading(unittest.TestCase):
    def keep(self, root, session, arm, round_number, name, delta=0.0, diverged=False):
        folder = root / session / "fixture" / name
        folder.mkdir(parents=True)
        ticks = quiet(1001)
        for row in ticks:
            row["tick_us"] += delta
            row["phases_us"]["driving_us"] += delta
        if diverged:
            ticks[0]["awake"] += 1
        result = drive_price.analyse(log(ticks), WORKLOAD)
        result.update(arm=arm, round=round_number)
        (folder / "results.json").write_text(json.dumps(result))
        with gzip.open(folder / "ticks.json.gz", "wt") as out:
            json.dump([{"ticks": ticks}], out)

    def test_round_join_ignores_offset_names_and_interval_clusters_by_host_session(self):
        """A reused output folder offsets names; the price still joins round peers and gives
        each independent host pair one vote, even with unequal rounds per host."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for session, deltas in (("one", [1.0, 3.0]), ("two", [4.0]), ("three", [6.0])):
                for n, delta in enumerate(deltas, 1):
                    self.keep(root, session, "a", n, f"a-{n + 5}", delta)
                    self.keep(root, session, "b", n, f"b-{n + 9}")
            result = drive_price.read_session(root, "fixture", [("a", "b")], 5)
            comparison = result["comparisons"][0]
            self.assertEqual(comparison["paired_rounds"], 4)
            interval = comparison["differences"]["all.tick"]
            self.assertEqual(interval["sessions"], 3)
            self.assertAlmostEqual(interval["mean"], 4.0)
            self.assertAlmostEqual(interval["high"] - 4, 4.303 * 2 / math.sqrt(3))
            self.assertEqual(result["common_ticks"], 1000)  # elapsed 10.01 is outside observe_s.
            self.assertAlmostEqual(result["drives"][0]["tick_hz"], 1 / DT_S)

    def test_a_stray_world_is_marked_and_its_round_refused(self):
        """One late-joining drive cannot price a different world's work as an arm improvement."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for n in range(1, 4):
                self.keep(root, "host", "a", n, f"a-{n}", diverged=n == 3)
                self.keep(root, "host", "b", n, f"b-{n}")
            result = drive_price.read_session(root, "fixture", [("a", "b")], 5)
            self.assertEqual(len(result["refused"]), 1)
            self.assertEqual(result["refused"][0]["key"], ["host", "a", 3])
            self.assertEqual(result["comparisons"][0]["paired_rounds"], 2)
            self.assertEqual(result["comparisons"][0]["excluded"][0]["round"], 3)
            self.assertIsNone(result["comparisons"][0]["differences"]["all.tick"]["low"])

    def test_two_arms_in_different_worlds_cannot_form_a_pair(self):
        """An arm may repeat its own changed world; pair refusal also checks across arms."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.keep(root, "host", "a", 1, "a-8")
            self.keep(root, "host", "b", 1, "b-3", diverged=True)
            result = drive_price.read_session(root, "fixture", [("a", "b")], 5)
            self.assertEqual(result["comparisons"][0]["paired_rounds"], 0)
            self.assertEqual(len(result["comparisons"][0]["excluded"]), 1)

    def test_known_difference_interval(self):
        """Fixture differences have mean two and sample variance one; use t with two df."""
        interval = drive_price.difference_interval([1.0, 2.0, 3.0])
        self.assertEqual(interval["mean"], 2.0)
        self.assertAlmostEqual(interval["low"], 2 - 4.303 / math.sqrt(3))
        self.assertAlmostEqual(interval["high"], 2 + 4.303 / math.sqrt(3))

    def test_heavy_ticks_follow_awake_count_and_late_parts_keep_their_own_budget(self):
        """The heavy cohort cannot move when an arm's timing moves; budget derives from dt."""
        ticks = quiet()
        ticks[0] = tick(1, 12000, 500)
        result = drive_price.price_ticks(ticks, 5)
        faster = [tick(t["tick"], 100, 100) for t in ticks]
        self.assertEqual(result["sets"]["heavy"], drive_price.price_ticks(faster, 5)["sets"]["heavy"])
        self.assertEqual(result["budget_us"], DT_S * 1e6)
        self.assertEqual(result["over_budget_parts_us"]["physics_step"], 12000)
        self.assertEqual(drive_price.analyse(log(ticks), WORKLOAD)["over_budget_parts_us"], result["over_budget_parts_us"])

    def test_load_refuses_two_start_gates_that_disagree(self):
        """Python admission refuses a bot, missing authority script, or pose count mismatch."""
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "workload.json"
            for workload in (WORKLOAD, WORKLOAD | {"bots": 1}, WORKLOAD | {"clients": 1},
                             WORKLOAD | {"server_script": None}):
                path.write_text(json.dumps(workload))
                if workload == WORKLOAD:
                    self.assertEqual(drive_price.load(path), workload)
                else:
                    with self.assertRaises(drive_price.Invalid):
                        drive_price.load(path)


if __name__ == "__main__":
    unittest.main()
