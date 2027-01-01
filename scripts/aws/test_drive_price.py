#!/usr/bin/env python3
"""Offline tests of `drive_price.py`'s reading: a server log built here, no machine and no game."""

import argparse
import json
import gzip
import math
import re
import tempfile
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import drive_price  # noqa: E402
import harness  # noqa: E402
import test_ground  # noqa: E402

# Fixture data throughout: the timestep, the stage times and the counts are this file's own.
DT_S = 0.01


def pose_at(k: int) -> tuple[int, int]:
    """Spawn pose k's point `(x, z)`: x and z both differ between poses."""
    return k, -2 * k


# A hull's height over its spawn point, m: no coordinate of a tank row is zero.
HULL_Y_M = 1.2


def standing(bots: int) -> dict:
    """What `placed` gives for two clients' tanks and `bots` more: the first two are sent into `a` and `b`."""
    poses = [pose_at(k) for k in range(2 + bots)]
    return {"bots": bots, "spawn_at_m": poses, "into": ["a", "b"] + [None] * bots,
            "server_script": f"(server_drives: true, spawn_poses: [{', '.join(f'(at: {pose})' for pose in poses)}])"}


RUN = {"what": "fixture", "clients": 2, "nudges_m": [[0, 0]], "expect_falls": True, "observe_s": 10, "hold_m_s": None,
       "events": [{"at_s": 1.0e6, "instances": ["a", "b"]}], "map": "drawn", "map_files": {}, **standing(0)}
WORKLOAD = drive_price.trajectory(RUN, 0)
# A shuttle out of the same two poses, and the ticks before its first command.
SHUTTLE = drive_price.trajectory(RUN | {"hold_m_s": 4.0}, 0)
LEAD = 100
# A workload file's words, on the map `test_ground.land` draws.
WORDS = {"what": "fixture", "clients": 1, "tanks": [{"kind": "hut", "count": 2, "run_up_m": 14, "heading_deg": 90}, {"open": 1}],
         "drive": "Shuttle(reach_m: 20, hold_m_s: 4)", "fells": [{"at_s": 5, "kind": "hut", "count": 1}],
         "nudges_m": [[0, 0], [0.001, 0]], "observe_s": 10}
MAP_DIGEST = "0123456789abcdef"
LEAVES = ("intake_us", "structure_us", "refit_us", "publish_us", "contacts_us", "bound_us", "release_us", "crumble_us")


def tank(k: int, x: float, **changed) -> dict:
    """The row of the tank from spawn pose k, at `x` in its pose's z and at `HULL_Y_M`: still, asked
    nothing, and touching the construction it is sent into, if any."""
    return {"combatant": 100 - k, "at_m": [x, HULL_Y_M, pose_at(k)[1]], "forward_m_s": 0.0, "still_ticks": 1,
            "drive": [0.0, 0.0], "lost": False, "touches": ["ab"[k]] if k < 2 else [], **changed}


def tick(number: int, solve_us: float, bound_us: float, tanks: int = 2) -> dict:
    """One recorder row: the step, the contact law, 100 us in a phase no report row names, and its tanks at
    their spawn poses."""
    leaves = dict.fromkeys(LEAVES, 0.0) | {"bound_us": bound_us}
    phases = {"physics_step_us": solve_us, "driving_us": 100.0}
    return {"tick": number, "tanks": tanks, "elapsed_s": number * DT_S, "dt_s": DT_S, "awake": number % 7,
            "tick_us": solve_us + bound_us + 100.0, "physics_us": solve_us, "sleep_us": 0.0, "collector_us": 0.0,
            "phases_us": phases, "phases_cpu_us": dict(phases), "stages_cpu_us": dict(leaves),
            "tick_cpu_us": sum(phases.values()) + sum(leaves.values()),
            "avian": {"constraints": 2, "pairs": 3, "points": 4, "touching_pairs": 2, "colors": 2, "narrow_phase_us": 0.0,
                      **dict.fromkeys(drive_price.SOLVER, 0.0)},
            "contacts": {"kinds": {"piece_standing": {"points": 1}}},
            "tanks_at": [tank(k, pose_at(k)[0]) for k in range(tanks)], **leaves}


def log(ticks: list[dict], falls=lambda second: (3, 4), clients: int = 2, stamped: bool = False,
        per: int = round(1 / DT_S), period_s: float = 1.0, workload: dict = WORKLOAD, digest: str = MAP_DIGEST) -> str:
    """The server's build line, then the ticks as one `server_stats` line per `per` ticks lasting
    `period_s`, each with both targets, `falls` of their chunks fallen by that line, and both links."""
    lines = [f"server: build: OVERMATCH rev=fixture ver=0 wire={'f' * 16} map={digest} dirty=0"]
    for second, start in enumerate(range(0, len(ticks), per), 1):
        row = {"period_s": period_s, "tick_hz": per, "overruns": 0, "cpu_pct": 50.0, "clients": clients,
               "debris": {"live": 5, "sleeping": 3},
               "send_clients": [{"link": f"l{k}", "bytes_per_s": 1000.0 * (k + 1)} for k in range(clients)],
               "loadtest": {"recipe": drive_price.recipe(workload), "elapsed_s": second * period_s,
                            "window_start_s": (second - 1) * period_s, "ticks": ticks[start:start + per],
                            "sends": [{"tick": start + 1, "us": 10.0}],
                            "targets": [{"id": name, "falls": fallen, "awake": 1, "sleeping": 0}
                                        for name, fallen in zip("ab", falls(second))],
                            "pieces": {"thresholds": None, "records": [], "episodes": [],
                                       "lifecycle_outside_tick_us": 0.0}}}
        lines.append((f"[{100 + second:12.6f}] host server[1]: " if stamped else "") + "server_stats " + json.dumps(row))
    return "\n".join(lines) + "\n"


def quiet(count: int = 1000) -> list[dict]:
    return [tick(n, 3000.0, 500.0) for n in range(1, count + 1)]


def driven(rows, lost: dict[int, int] | None = None) -> list[dict]:
    """`quiet()` ticks with both tanks' rows: `rows(n)` gives each tank's (x, forward_m_s, moved,
    throttle, steer) on tick n, along the x axis through its pose's z, in spawn-pose order, at
    `HULL_Y_M`; `still_ticks` counts the
    ticks since it moved; the tank at spawn pose k is lost from tick `lost[k]`. Combatants run
    against pose order, as the server's bots do (they stand first, on the last poses), and rows
    come in combatant order, as the recorder writes them."""
    ticks, still, lost = quiet(), [0, 0], lost or {}
    for row in ticks:
        tanks = rows(row["tick"])
        still = [0 if moved else count + 1 for count, (_, _, moved, _, _) in zip(still, tanks)]
        row["tanks_at"] = [tank(k, x, forward_m_s=forward, still_ticks=count, drive=[throttle, steer],
                                lost=row["tick"] >= lost.get(k, math.inf))
                           for k, ((x, forward, _, throttle, steer), count) in enumerate(zip(tanks, still))][::-1]
    return ticks


class Reading(unittest.TestCase):
    def test_a_log_that_counts_frozen_pieces_is_refused(self):
        """A kept log or an old arm of a session can come from a server that froze its rubble: read
        without those pieces, its arm would seem to hold less rubble than the one beside it."""
        text = log(quiet()).replace('"awake": 1, "sleeping": 0', '"awake": 1, "sleeping": 0, "frozen": 2')
        with self.assertRaisesRegex(drive_price.Invalid, "predates #569"):
            drive_price.analyse(text, WORKLOAD)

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
        cases = [(log(quiet(), falls=lambda second: (3, 0)), WORKLOAD, "lost no chunk"),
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
        clients' stand. The hosted price of the 30-tank match (`scripts/aws/drive/e4-shuttle-30.json`)
        reads its tank count off this."""
        workload = WORKLOAD | standing(3)
        ticks = [tick(n, 3000.0, 500.0, tanks=5) for n in range(1, 1001)]
        result = drive_price.analyse(log(ticks, workload=workload), workload)
        self.assertTrue(result["valid"], result["invalid"])
        self.assertEqual((result["tanks"], result["clients"], result["bots"]), (5, 2, 3))
        self.assertIn("3 scripted server tanks", drive_price.render(result))
        with self.assertRaisesRegex(drive_price.Invalid, "not one at each"):
            drive_price.analyse(log(quiet(), workload=workload), workload)

    def test_a_tank_that_passed_its_construction_by_is_named_and_a_touch_without_a_break_is_told_apart(self):
        """The driver lets go of its line at a construction. A tank that missed says nothing about the construction, so the report
        names the tank and never blames the construction; one that touched it and broke nothing is a
        result about the construction. Fixture: the first tank touches from tick 300 or never."""
        for touches_from, falls, invalid in ((300, 3, []), (math.inf, 0, ["the tank from spawn pose 0 never touched a"]),
                                             (300, 0, ["a named construction lost no chunk: {'a': 0, 'b': 4}"])):
            ticks = quiet()
            for row in ticks:
                if row["tick"] < touches_from:
                    row["tanks_at"][0]["touches"] = ["b"]  # Another's is not its own.
            result = drive_price.analyse(log(ticks, falls=lambda second: (falls, 4)), WORKLOAD)
            self.assertEqual(result["invalid"], invalid)
            self.assertEqual(result["arrivals"], [
                {"pose": 0, "into": "a", "touched_at": touches_from if touches_from < math.inf else None},
                {"pose": 1, "into": "b", "touched_at": 1}])
            self.assertIn("spawn pose 0 into a: " + ("touched it at tick 300" if touches_from == 300 else "never touched it"),
                          drive_price.render(result))

    def test_rubble_is_priced_from_the_last_fall_with_the_pieces_still_settling_in_sight(self):
        """A price of rubble at rest begins where nothing falls any more, wherever that is in the drive, and
        carries the pieces awake at both its ends, or a settling pile reads as one at rest. Fixture: chunks
        fall until the stats line at 4 s, the ticks after it cost a third, and pieces fall asleep."""
        ticks = [tick(n, 9000.0 if n <= 400 else 2900.0, 0.0) | {"awake": max(20, 100 - n // 10)} for n in range(1, 1001)]
        result = drive_price.analyse(log(ticks, falls=lambda second: (min(second, 4), 4)), WORKLOAD)
        self.assertEqual(result["after_falls"], {"from_s": 4.0, "ticks": 600, "mean_us": 3000.0, "awake": [60, 20]})
        self.assertIn("pieces awake 60 at its start, 20 at its end", drive_price.render(result))
        for falls in (lambda second: (second, 4), lambda second: (0, 0)):
            self.assertIsNone(drive_price.analyse(log(ticks, falls=falls), WORKLOAD)["after_falls"])

    def test_a_tank_its_shuttle_lost_invalidates_the_run_naming_it_and_the_tick(self):
        """The shuttle loses a hull that receded from its return outside its reach
        (`harness::Leg::Lost`), and holds it from then on: that tank no longer works the ground its
        drive names, so the run did not measure its workload (#408). The reader marks it INVALID
        from the row that says so, naming the tank by its spawn pose and the recorder tick, and
        counts it away from that tick to the drive's end; a run whose rows never say so is VALID.
        A reader ignoring the row reads the first run valid; one naming the combatant names
        another tank; one counting away from the first command reads too much away. Fixture: two
        tanks driven out alike, the first (combatant 2) lost on tick `gone` in the first run."""
        gone = LEAD + 400

        def out(n: int):
            return [(k + 0.04 * max(0, n - LEAD), 4.0 if n > LEAD else 0.0, n > LEAD, float(n > LEAD), 0.0)
                    for k in range(2)]

        span = len(quiet()) - LEAD
        result = drive_price.analyse(log(driven(out, lost={0: gone})), SHUTTLE)
        self.assertFalse(result["valid"])
        self.assertEqual(result["invalid"], [f"the shuttle lost the tank from spawn pose 0 at recorder tick {gone}, "
                                             f"{(gone - LEAD - 1) * DT_S:.2f} s after its first command"])
        self.assertEqual([tank["away_pct"] for tank in result["tanks_driven"]],
                         [100 * (len(quiet()) - gone + 1) / span, 0.0])
        kept = drive_price.analyse(log(driven(out)), SHUTTLE)
        self.assertTrue(kept["valid"], kept["invalid"])
        self.assertEqual([tank["away_pct"] for tank in kept["tanks_driven"]], [0.0, 0.0])

    def test_a_still_tank_is_held_from_hold_s_and_a_hull_moving_in_place_works(self):
        """A shuttle always asks its hull to move, so a hull still (no visible move, the row's
        `still_ticks`) for `HOLD_S` is held by what it stands in; a shorter stillness is a leg's
        turn, and a hull that moves visibly in place, as one turning back does, works, never held.
        Legs are runs of one throttle sign, a turn-back's zero throttle inside a leg splitting none;
        turn-backs are runs of full steer, and the less that keeps a hull on its line is none. `spread` gives each spawn pose's least and most across drives,
        never another pose's. Fixture stillnesses either side of `HOLD_S`; the second tank reverses
        while still, then is turned back 100 ticks inside its return leg."""
        hold = round(drive_price.HOLD_S / DT_S)
        stills = (hold + 10, hold + 110)
        short = LEAD + hold - 10  # The second tank's stillness ends.

        def rows(still: int):
            def at(n: int):
                out = 0.04 * max(0, n - LEAD - still) if n < 700 else 0.04 * (700 - LEAD - still) - 0.04 * (n - 700)
                moving = n > LEAD + still
                first = (out, (4.0 if n < 700 else -4.0) if moving else 0.0, moving,
                         0.0 if n <= LEAD else 1.0 if n < 700 else -1.0, 0.5 * (600 < n <= 620))
                turning = short < n <= short + 100
                throttle = 0.0 if n <= LEAD or turning else 1.0 if n <= LEAD + 50 else -1.0
                second = (1.0, 0.0, n > short, throttle, float(turning))
                return [first, second]
            return at

        results = [drive_price.analyse(log(driven(rows(still))), SHUTTLE) for still in stills]
        first, second = results[0]["tanks_driven"]
        span = len(quiet()) - LEAD
        held = [100 * still / span for still in stills]
        self.assertAlmostEqual(first["held_pct"], held[0])
        self.assertAlmostEqual(first["working_pct"], 100 - held[0])
        self.assertEqual((first["legs"], first["turn_backs"]), (2, 0))
        self.assertEqual((second["held_pct"], second["working_pct"]), (0.0, 100.0))
        self.assertEqual((second["legs"], second["turn_backs"]), (2, 1))
        self.assertIn(f"spawn pose 0: held % {held[0]:.1f} to {held[1]:.1f}", drive_price.spread(results))
        self.assertIn("spawn pose 1: held % 0.0 to 0.0", drive_price.spread(results))

    def test_pace_is_the_share_of_the_held_speed_a_hull_makes_good_along_its_leg(self):
        """Pace carries what held and working cannot, a hull that barely advances under demand: its
        travel along its leg over what the shuttle's held speed covers in the same time. A hull
        advancing at half the held speed reads 0.5; travel against its leg (a reach turn's
        overrun) adds nothing while its time still counts; and a hull moving visibly in place, as
        one spinning its belts on a heap does, works yet reads 0. Fixture: the first tank reverses
        at half `SHUTTLE`'s held speed, its throttle zero every other tick as a held speed's is at
        speed (no end of its leg), and is asked forward for its last `overrun` ticks while still
        reversing. Mutants reading a zero throttle as forward, or ending the leg at it, read the
        return leg short; signed or unsigned travel counts the overrun."""
        half = SHUTTLE["hold_m_s"] / 2

        def rows(overrun: int):
            def at(n: int):
                against = n > len(quiet()) - overrun
                throttle = 1.0 if against else -float(n > LEAD and n % 2 == 1)
                return [(0.0, -half if n > LEAD else 0.0, n > LEAD, throttle, 0.0),
                        (1.0, 0.0, n > LEAD, float(n > LEAD), 0.0)]
            return at

        span = len(quiet()) - LEAD
        for overrun in (0, 100):
            advancing, spinning = drive_price.analyse(log(driven(rows(overrun))), SHUTTLE)["tanks_driven"]
            self.assertAlmostEqual(advancing["pace"], 0.5 * (span - overrun) / span)
            self.assertEqual((spinning["pace"], spinning["working_pct"]), (0.0, 100.0))

    def test_a_shuttle_log_the_reader_cannot_place_is_refused_naming_the_cause(self):
        """Tank states need every tank's rows, each carrying `lost`, its first command after the
        recorder's first tick, and one tank at each spawn pose; a log short of any is no reading of
        its shuttle, refused naming which (`tanks_by_pose`, `shuttle_tanks`). The second tank of the last case stands
        nearer pose 0's point than pose 1's."""
        def standing(x: float, driven: bool):
            return lambda n: (x, 0.0, False, float(driven and n > LEAD), 0.0)

        unmarked = driven(lambda n: [standing(0.0, True)(n), standing(1.0, True)(n)])
        del unmarked[-1]["tanks_at"][0]["lost"]
        rowless = [{name: value for name, value in row.items() if name != "tanks_at"} for row in quiet()]
        for ticks, cause in ((rowless, "no tank rows"), (unmarked, "no tank rows with `lost`"),
                             (driven(lambda n: [standing(0.0, True)(n), standing(1.0, False)(n)]), "never driven"),
                             (driven(lambda n: [standing(0.0, True)(n), standing(-2.0, True)(n)]), "not one at each")):
            with self.assertRaisesRegex(drive_price.Invalid, cause):
                drive_price.analyse(log(ticks), SHUTTLE)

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
        # Fixture: (awake, constraints, pairs, narrow us, three solver terms' us, standing points)
        # per row.
        counts = ((2, 3, 4, 10, (5, 18, 1), 5), (10, 7, 20, 15, (2, 30, 4), 3))
        solver = ("prepare_constraints_us", "solve_constraints_us", "store_impulses_us")
        for row, (awake, constraints, pairs, narrow, terms, standing) in zip(rows, counts):
            row["awake"] = awake
            row["avian"].update(constraints=constraints, pairs=pairs, narrow_phase_us=narrow, **dict(zip(solver, terms)))
            row["contacts"]["kinds"]["piece_standing"]["points"] = standing
        self.assertEqual(drive_price.unit_prices(rows), {
            "solver_us_per_constraint": 60 / 10,
            "narrow_us_per_pair": 25 / 24,
            "bound_us_per_standing_point": 60 / 8,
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

    def test_drives_of_different_maps_are_never_laid_side_by_side(self):
        """A price holds for the map it was taken on, its brought houses in it: two trajectories, or an arm's
        rounds, from two maps are two worlds, whatever their files are called."""
        rows = lambda n: [(k, 0.0, n > LEAD, float(n > LEAD), 0.0) for k in range(2)]  # noqa: E731
        shuttles = [drive_price.analyse(log(driven(rows), digest=digest), SHUTTLE) for digest in (MAP_DIGEST, "f" * 16)]
        with self.assertRaisesRegex(drive_price.Invalid, "different maps"):
            drive_price.spread(shuttles)
        for n in (1, 2):
            self.keep(self.root, "host", "a", n, f"a-{n}")
        path = self.root / "host/fixture/a-2/results.json"
        path.write_text(json.dumps(json.loads(path.read_text()) | {"map_digest": "f" * 16}))
        with self.assertRaisesRegex(drive_price.Invalid, "arm a: .*different maps"):
            drive_price.read_session(self.root, "fixture", [("a", "a")], 5)

    def test_malformed_results_name_the_drive_folder(self):
        self.keep(self.root, "host", "a", 1, "a")
        folder = self.root / "host/fixture/a"
        for contents in ("{", "[]", '{"arm": "a"}'):
            (folder / "results.json").write_text(contents)
            with self.assertRaises(drive_price.Invalid) as caught:
                drive_price.SessionDrive(folder)
            self.assertIn(str(folder), str(caught.exception))

    def test_a_workload_file_is_refused_naming_what_it_lacks(self):
        """A file is read once, at its edge: every word a drive needs, of its kind, and no other, a drive the
        reader knows, whose numbers say how much ground it takes, and trajectories told apart, the first
        unnudged. Each refused case breaks one rule."""
        self.assertEqual(drive_price.checked(WORDS, "file"), WORDS)
        into, open_ = WORDS["tanks"]
        for change, cause in (({"clients": None}, "`clients`"), ({"clients": True}, "`clients`"), ({"clients": 0}, "a client"),
                              ({"clients": 4}, "a tank for each"), ({"observe_s": 9}, "10 s"), ({"pose": []}, "the fields"),
                              ({"tanks": [into | {"count": 0}]}, "`tanks`"), ({"tanks": [into | {"run_up_m": 0}]}, "`tanks`"),
                              ({"tanks": [into | {"heading_deg": "east"}]}, "`tanks`"), ({"tanks": [into | {"at": 1}]}, "`tanks`"),
                              ({"tanks": [open_ | {"kind": "hut"}]}, "`tanks`"), ({"tanks": [3]}, "`tanks`"),
                              ({"drive": "Idle"}, "`drive`"), ({"drive": "Shuttle(hold_m_s: 4, reach_m: 20)"}, "`drive`"),
                              ({"drive": "Shuttle(reach_m: -20, hold_m_s: 4)"}, "`drive`"),
                              ({"drive": "Ram(hold_m_s: Hold(0))"}, "`drive`"), ({"drive": "Ram(hold_m_s: Hold(1e999))"}, "`drive`"),
                              ({"nudges_m": []}, "`nudges_m`"), ({"nudges_m": [[0.001, 0]]}, "`nudges_m`"),
                              ({"nudges_m": [[0, 0], [0, 0]]}, "`nudges_m`"), ({"nudges_m": [[0, 0], [0.001]]}, "`nudges_m`"),
                              ({"nudges_m": [[0, 0], ["0", 0]]}, "`nudges_m`"), ({"nudges_m": [[0, 0], [math.nan, 0]]}, "`nudges_m`")):
            with self.assertRaisesRegex(drive_price.Invalid, f"^file: .*{re.escape(cause)}", msg=change):
                drive_price.checked(WORDS | change, "file")

    def test_a_workload_stands_on_the_map_with_the_houses_it_brings(self):
        """The server's script, the recorder's recipe and the map's files are worked out together: each tank
        named by its pose has the house it is sent into, the houses it breaks are read but never felled
        by the recorder, a scheduled one falls at its time, and every one of them is in the files. A
        drive that breaks nothing reads a construction of the map's own and expects it whole."""
        land = test_ground.land(self.root)
        run = drive_price.placed(drive_price.checked(WORDS, "file"), land)
        first, second = run["into"][:2]
        self.assertEqual(run["into"], [first, second, None])
        self.assertEqual((run["clients"], run["bots"], run["hold_m_s"], run["expect_falls"], run["map"]), (1, 2, 4.0, True, "drawn"))
        falling, broken = run["events"]
        self.assertEqual((falling["at_s"], len(falling["instances"])), (5, 1))
        self.assertEqual(broken, {"at_s": drive_price.NEVER_S, "instances": [first, second]})
        placed = {each["id"] for each in json.loads(run["map_files"]["level.json"])["instances"]}
        self.assertEqual(placed, {"hut_0", first, second, *falling["instances"]})
        self.assertEqual(run["server_script"].count("(at: ("), 3)
        for (x, z), pose in zip(run["spawn_at_m"], re.findall(r"at: \(([-\d.]+), ([-\d.]+)\)", run["server_script"])):
            self.assertEqual((x, z), tuple(map(float, pose)))
        alone = drive_price.placed(WORDS | {"tanks": [{"open": 3}], "fells": [], "drive": "Ram(hold_m_s: Hold(4))"}, land)
        self.assertEqual((alone["events"], alone["expect_falls"], alone["hold_m_s"]),
                         ([{"at_s": drive_price.NEVER_S, "instances": ["hut_0"]}], False, None))

    def test_a_collapse_too_late_to_be_read_is_refused(self):
        """What fell is read from whole stats periods. A collapse at the observation's end would leave a drive of
        open tanks VALID with nothing fallen, and cost any other two rented machines before it reads INVALID."""
        land = test_ground.land(self.root)
        late = lambda at_s: WORDS | {"tanks": [{"open": 1}], "fells": [{"at_s": at_s, "kind": "hut", "count": 1}]}  # noqa: E731
        last = WORDS["observe_s"] - drive_price.STATS_PERIOD_S
        self.assertTrue(drive_price.placed(late(last - 0.1), land)["expect_falls"])
        with self.assertRaisesRegex(ValueError, "`fells` .* `observe_s`"):
            drive_price.placed(late(last), land)

    def test_every_shipped_workload_finds_its_ground_on_the_played_map(self):
        """The hosted drives run these files on whatever map the game plays: one that no longer finds its
        ground there must be seen here, not on two rented machines."""
        files = sorted((HERE / "drive").glob("*.json"))
        self.assertTrue(files)
        for path in files:
            with self.subTest(path=path.name):
                self.assertEqual(drive_price.tanks(drive_price.load(path)), drive_price.in_play(json.loads(path.read_text())))

    def test_spread_refuses_a_file_that_is_not_a_drive_result_with_tank_states(self):
        """`spread` reads files a person names, so each is read once at that edge and refused
        naming it, never indexed unread."""
        path = self.root / "result.json"
        drive = {"what": "fixture", "trajectory": 0, "map_digest": MAP_DIGEST, "valid": True, "invalid": []}
        for contents in ("{", "[]", drive | {"tanks_driven": None}, drive | {"tanks_driven": [{"pose": 0}]}):
            path.write_text(contents if isinstance(contents, str) else json.dumps(contents))
            with self.assertRaises(drive_price.Invalid) as caught:
                drive_price.cmd_spread(argparse.Namespace(results=[path]))
            self.assertIn(f"{path}: not a drive result with tank states", str(caught.exception))

    def test_a_trajectory_nudges_every_spawn_and_the_first_is_the_unnudged_script(self):
        """`nudges_m` are the workload's trajectories, each a nudge of every spawn pose
        (`harness::Script::spawn_nudge`). Trajectory 0 drives the script as worked out; every other
        trajectory is named apart, so a session keeps each. Fixture offsets."""
        workload = RUN | {"nudges_m": [[0, 0], [0.001, 0], [0, -0.002]]}
        self.assertEqual(drive_price.trajectory(workload, 0)["server_script"], RUN["server_script"])
        self.assertEqual(drive_price.trajectory(workload, 2)["server_script"],
                         RUN["server_script"].removesuffix(")") + ", spawn_nudge_m: (0, -0.002))")
        self.assertEqual([(name, each["trajectory"]) for name, each in drive_price.trajectories("w", workload)],
                         [("w", 0), ("w-t1", 1), ("w-t2", 2)])
        with self.assertRaises(drive_price.Invalid):
            drive_price.trajectory(workload, 3)

    def test_scripted_bots_reach_the_server_as_its_bot_lever_and_the_recorders_tanks(self):
        """The server spawns the workload's bots from `OVERMATCH_BOT` and its recorder admits
        `tanks`; both hold the bots, or the recorder waits for a tank that never stands."""
        workload = WORKLOAD | standing(3)
        levers = drive_price.server_levers(workload, "fixture.ron")
        self.assertEqual(levers["OVERMATCH_BOT"], "3")
        self.assertEqual(json.loads(levers["OVERMATCH_LOADTEST"])["tanks"], 5)
        self.assertEqual(drive_price.server_levers(WORKLOAD, "fixture.ron")["OVERMATCH_BOT"], "0")


if __name__ == "__main__":
    unittest.main()
