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
import harness  # noqa: E402

# Fixture data throughout: the timestep, the stage times and the counts are this file's own.
DT_S = 0.01


def server_script(poses: int) -> str:
    spawn = ", ".join(f"(at: ({k}, 0), rot: (0, 0, 0, 1))" for k in range(poses))
    return f"(server_drives: true, drive: Idle, spawn_poses: [{spawn}])"


WORKLOAD = {"what": "fixture", "clients": 2, "bots": 0, "server_script": server_script(2), "expect_falls": True,
            "observe_s": 10, "events": [{"at_s": 1.0e6, "instances": ["a", "b"]}]}
LEAVES = ("intake_us", "structure_us", "refit_us", "publish_us", "contacts_us", "bound_us", "release_us", "crumble_us")


def tick(number: int, solve_us: float, bound_us: float, tanks: int = 2) -> dict:
    """One recorder row: the step, the contact law, and 100 us in a phase no report row names."""
    leaves = dict.fromkeys(LEAVES, 0.0) | {"bound_us": bound_us}
    phases = {"physics_step_us": solve_us, "driving_us": 100.0, "publication_ecs_us": 0.0, "construction_ecs_us": 0.0}
    return {"tick": number, "tanks": tanks, "elapsed_s": number * DT_S, "dt_s": DT_S, "awake": number % 7,
            "tick_us": solve_us + bound_us + 100.0, "physics_us": solve_us, "sleep_us": 0.0, "collector_us": 0.0,
            "phases_us": phases, "phases_cpu_us": dict(phases), "stages_cpu_us": dict(leaves),
            "tick_cpu_us": sum(phases.values()) + sum(leaves.values()),
            "avian": {"constraints": 2, "pairs": 3, "points": 4, "touching_pairs": 2, "colors": 2, "narrow_phase_us": 0.0,
                      **dict.fromkeys(drive_price.SOLVER, 0.0)},
            "contacts": {"kinds": {"piece_standing": {"points": 1}}}, **leaves}


def log(ticks: list[dict], falls: tuple[int, int] = (3, 4), clients: int = 2, stamped: bool = False,
        per: int = round(1 / DT_S), period_s: float = 1.0, workload: dict = WORKLOAD) -> str:
    """The ticks as one `server_stats` line per `per` ticks lasting `period_s`, each with both
    targets and both links."""
    lines = []
    for second, start in enumerate(range(0, len(ticks), per), 1):
        row ={"period_s": period_s, "tick_hz": per, "overruns": 0, "cpu_pct": 50.0, "clients": clients,
               "debris": {"live": 5, "sleeping": 1, "frozen": 2},
               "send_clients": [{"link": f"l{k}", "bytes_per_s": 1000.0 * (k + 1)} for k in range(clients)],
               "loadtest": {"recipe": drive_price.recipe(workload), "elapsed_s": second * period_s,
                            "window_start_s": (second - 1) * period_s, "ticks": ticks[start:start + per],
                            "sends": [{"tick": start + 1, "us": 10.0}],
                            "targets": [{"id": name, "falls": fallen, "awake": 1, "sleeping": 0, "frozen": 0}
                                        for name, fallen in zip("ab", falls)],
                            "pieces": {"thresholds": None, "records": [], "episodes": [],
                                       "lifecycle_outside_tick_us": 0.0}}}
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

    def test_periods_that_close_a_frame_late_are_whole(self):
        """A stats period closes at the first frame past its length, so every period of a 32 Hz
        server can run 33 ticks: a 100 s drive then holds 96 whole periods, none missing. A bound
        of one period a second marks that drive invalid."""
        dt, per = 0.03125, 33  # Fixture: a 32 Hz tick; every period closes one frame late.
        ticks = [tick(n, 3000.0, 500.0) | {"elapsed_s": n * dt, "dt_s": dt} for n in range(1, 98 * per + 1)]
        result = drive_price.analyse(log(ticks, per=per, period_s=per * dt), WORKLOAD | {"observe_s": 100})
        self.assertEqual(len(result["series"]), 96)
        self.assertTrue(result["valid"], result["invalid"])

    def test_a_log_short_of_the_observation_is_incomplete_and_a_cut_record_is_refused(self):
        """A runner waits on `Incomplete` and stops on anything else: a line the journal cut is a
        broken instrument, never a shorter run."""
        with self.assertRaises(drive_price.Incomplete):
            drive_price.analyse(log(quiet(500)), WORKLOAD)
        cut = log(quiet()).replace('"targets"', '"targets', 1)
        with self.assertRaisesRegex(drive_price.Invalid, "not JSON"):
            drive_price.analyse(cut, WORKLOAD)

    def test_scripted_tanks_count_in_play_beside_the_clients(self):
        """A workload's scripted server tanks are tanks in play: the recorder waits for clients
        plus bots, so a run is valid when every tick holds them all, and invalid when only the
        clients' stand. The hosted capacity curve (`scripts/aws/drive/e4-*`) reads its tank count
        off this."""
        workload = WORKLOAD | {"bots": 3, "server_script": server_script(5)}
        ticks = [tick(n, 3000.0, 500.0, tanks=5) for n in range(1, 1001)]
        result = drive_price.analyse(log(ticks, workload=workload), workload)
        self.assertTrue(result["valid"], result["invalid"])
        self.assertEqual((result["tanks"], result["clients"], result["bots"]), (5, 2, 3))
        self.assertIn("3 scripted server tanks", drive_price.render(result))
        clients_only = drive_price.analyse(log(quiet(), workload=workload), workload)
        self.assertFalse(clients_only["valid"])
        self.assertIn("tanks in play", "; ".join(clients_only["invalid"]))

    def test_a_journal_gives_the_observation_on_the_machines_clock(self):
        """The machine's sampler is read over this span, so it starts a period before the first
        whole line and ends at the last."""
        result = drive_price.analyse(log(quiet(), stamped=True), WORKLOAD)
        self.assertEqual(result["span_kernel_s"], [100.0, 110.0])
        self.assertIsNone(drive_price.analyse(log(quiet()), WORKLOAD)["span_kernel_s"])


class SessionReading(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def keep(self, root, session, arm, round_number, name, delta=0.0, diverged=False, heavy_delta=0.0):
        folder = root / session / "fixture" / name
        folder.mkdir(parents=True)
        ticks = quiet(1001)
        for row in ticks:
            difference = delta + (heavy_delta if row["awake"] >= 5 else 0)
            row["tick_us"] += difference
            row["phases_us"]["driving_us"] += difference
        if diverged:
            ticks[0]["awake"] += 1
        result = drive_price.analyse(log(ticks), WORKLOAD)
        result.update(arm=arm, round=round_number)
        (folder / "results.json").write_text(json.dumps(result))
        with gzip.open(folder / "ticks.json.gz", "wt") as out:
            out.write(harness.tick_record(log(ticks)))

    def test_round_join_ignores_offset_names_and_interval_clusters_by_host_session(self):
        """A reused output folder offsets names; the price still joins round peers and gives
        each independent host pair one vote, even with unequal rounds per host."""
        root = self.root
        for session, deltas in (("one", [1.0, 3.0]), ("two", [4.0]), ("three", [6.0])):
            for n, delta in enumerate(deltas, 1):
                baseline = n * 100.0
                self.keep(root, session, "a", n, f"a-{n + 5}", baseline + delta)
                self.keep(root, session, "b", n, f"b-{n + 9}", baseline)
        result = drive_price.read_session(root, "fixture", [("a", "b")], 5)
        comparison = result["comparisons"][0]
        self.assertEqual(comparison["paired_rounds"], 4)
        interval = comparison["differences"]["all.tick"]
        self.assertEqual(interval["sessions"], 3)
        self.assertAlmostEqual(interval["mean"], 4.0)
        self.assertAlmostEqual(interval["high"] - 4, 4.303 * 2 / math.sqrt(3))
        self.assertEqual(result["common_ticks"], 1000)  # elapsed 10.01 is outside observe_s.
        self.assertAlmostEqual(result["drives"][0]["tick_hz"], 1 / DT_S)

    def test_an_invalid_round_cannot_shift_its_peers_within_one_session(self):
        """Round pairing matters even inside a host mean when one round is refused."""
        for n in range(1, 4):
            self.keep(self.root, "host", "a", n, f"a-{n}", n * 100 + 2)
            self.keep(self.root, "host", "b", n, f"b-{n}", n * 100)
        path = self.root / "host/fixture/a-2/results.json"
        result = json.loads(path.read_text())
        result.update(valid=False, invalid=["fixture admission refused"])
        path.write_text(json.dumps(result))
        comparison = drive_price.read_session(self.root, "fixture", [("a", "b")], 5)["comparisons"][0]
        self.assertEqual(comparison["paired_rounds"], 2)
        self.assertEqual(comparison["differences"]["all.tick"]["mean"], 2)

    def test_a_stray_world_is_marked_and_its_round_refused(self):
        """One late-joining drive cannot price a different world's work as an arm improvement."""
        root = self.root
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
        root = self.root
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
        # 1000 = 142 complete groups of seven + residues 1..6; residues 5 and 6 are heavy.
        self.assertEqual(result["sets"]["heavy"], 142 * 2 + 2)
        self.assertEqual(result["budget_us"], DT_S * 1e6)
        self.assertEqual(result["over_budget_parts_us"]["physics_step"], 12000)
        self.assertEqual(drive_price.analyse(log(ticks), WORKLOAD)["over_budget_parts_us"], result["over_budget_parts_us"])

    def test_unit_prices_divide_summed_cost_by_summed_world_counts(self):
        """Hosted per-unit comparisons need ratios of totals over every solver term. The rows'
        costs are not proportional to their counts, so a mean of per-row ratios misprices every
        unit, and three solver terms carry cost, so pricing one term misprices the solver."""
        rows = [tick(1, 30, 12), tick(2, 90, 48)]
        # Fixture: (awake, constraints, pairs, narrow us, three solver terms' us, standing points,
        # publication us, construction us) per row.
        counts = ((2, 3, 4, 10, (5, 18, 1), 5, 6, 8), (10, 7, 20, 15, (2, 30, 4), 3, 30, 2))
        solver = ("prepare_constraints_us", "solve_constraints_us", "store_impulses_us")
        for row, (awake, constraints, pairs, narrow, terms, standing, publication, construction) in zip(rows, counts):
            row["awake"] = awake
            row["avian"].update(constraints=constraints, pairs=pairs, narrow_phase_us=narrow, **dict(zip(solver, terms)))
            row["contacts"]["kinds"]["piece_standing"]["points"] = standing
            row["phases_us"].update(publication_ecs_us=publication, construction_ecs_us=construction)
        self.assertEqual(drive_price.unit_prices(rows), {
            "solver_us_per_constraint": 60 / 10,
            "narrow_us_per_pair": 25 / 24,
            "bound_us_per_standing_point": 60 / 8,
            "freeze_phases_us_per_awake": 46 / 12,
            "step_phase_us_per_awake": 120 / 12,
        })

    def test_heavy_only_difference_uses_the_world_cohort(self):
        """A timing change on residues 5/6 must price only those common heavy ticks."""
        self.keep(self.root, "host", "a", 1, "a", heavy_delta=70)
        self.keep(self.root, "host", "b", 1, "b")
        result = drive_price.read_session(self.root, "fixture", [("a", "b")], 5)
        changes = result["comparisons"][0]["differences"]
        self.assertEqual(changes["heavy.tick"]["mean"], 70)
        self.assertAlmostEqual(changes["all.tick"]["mean"], 70 * 286 / 1000)
        self.assertAlmostEqual(changes["loaded.tick"]["mean"], 70 * 286 / 858)

    def test_pairing_refuses_missing_keys_and_duplicate_recorded_identity(self):
        """Folder names cannot conceal an unmatched round or two readings of one identity."""
        self.keep(self.root, "host", "a", 1, "a")
        self.keep(self.root, "host", "b", 2, "b")
        with self.assertRaisesRegex(drive_price.Invalid, "same recorded session/round keys"):
            drive_price.read_session(self.root, "fixture", [("a", "b")], 5)
        self.keep(self.root, "host", "a", 1, "duplicate")
        with self.assertRaisesRegex(drive_price.Invalid, "duplicate session/arm/round"):
            drive_price.read_session(self.root, "fixture", [("a", "b")], 5)

    def test_malformed_results_name_the_drive_folder(self):
        self.keep(self.root, "host", "a", 1, "a")
        folder = self.root / "host/fixture/a"
        for contents in ("{", "[]", '{"arm": "a"}'):
            (folder / "results.json").write_text(contents)
            with self.assertRaises(drive_price.Invalid) as caught:
                drive_price.SessionDrive(folder)
            self.assertIn(str(folder), str(caught.exception))

    def test_load_refuses_missing_authority_or_wrong_pose_count(self):
        """Python admission requires authority playback and one spawn pose per client and per
        scripted bot, the same population the server's own startup check refuses otherwise
        (`ScriptedBotPoses::admit`, src/net/harness.rs). Each refused case breaks one rule."""
        path = self.root / "workload.json"
        with_bots = WORKLOAD | {"bots": 3, "server_script": server_script(5)}
        bare = dict(WORKLOAD)
        del bare["bots"]
        for workload in (WORKLOAD, with_bots, WORKLOAD | {"clients": 1}, WORKLOAD | {"server_script": None},
                         WORKLOAD | {"server_script": WORKLOAD["server_script"].replace("true", "false")},
                         WORKLOAD | {"bots": 1}, with_bots | {"bots": 2}, WORKLOAD | {"bots": -1, "server_script": server_script(1)},
                         WORKLOAD | {"bots": True, "server_script": server_script(3)}, bare):
            path.write_text(json.dumps(workload))
            if workload in (WORKLOAD, with_bots):
                self.assertEqual(drive_price.load(path), workload)
            else:
                with self.assertRaises(drive_price.Invalid, msg=json.dumps(workload)):
                    drive_price.load(path)

    def test_scripted_bots_reach_the_server_as_its_bot_lever_and_the_recorders_tanks(self):
        """The server spawns the workload's bots from `OVERMATCH_BOT` and its recorder admits
        `tanks`; both hold the bots, or the recorder waits for a tank that never stands."""
        workload = WORKLOAD | {"bots": 3, "server_script": server_script(5)}
        levers = drive_price.server_levers(workload, "fixture.ron")
        self.assertEqual(levers["OVERMATCH_BOT"], "3")
        self.assertEqual(json.loads(levers["OVERMATCH_LOADTEST"])["tanks"], 5)
        self.assertEqual(drive_price.server_levers(WORKLOAD, "fixture.ron")["OVERMATCH_BOT"], "0")


if __name__ == "__main__":
    unittest.main()
