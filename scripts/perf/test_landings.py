"""Tests for what landings cost (scripts/perf/landings.py).

The page's reader trusts three things: a line moves by what landings changed and never by the machine, a mark means
more than noise, and a call chain is charged to the system that asked for it.

    python3 -I -B -m unittest discover -s scripts/perf -p test_landings.py
"""

import collections
import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landings  # noqa: E402

TASK = "<async_task::raw::RawTask<F, T, S, M>>::run"


def system(name: str) -> str:
    """The scheduler's frame round a system, as c++filt writes it."""
    return f"<bevy_ecs::system::function_system::FunctionSystem<fn(overmatch::hud::Read<(u8, u8)>) -> u8, (), (), {name}> as bevy_ecs::system::system::System>::run_unsafe"


def record(head: str, base_ms: list, head_ms: list, number: str = "CPU", base: str = "", scene: str = "rest", plays: str = "") -> dict:
    """A record of landing `head`, against `base` or else the landing named before it."""
    rounds = lambda arm: [None if ms is None else {number: ms} for ms in arm]
    return dict(side="server", scene=scene, plays=plays, machine="", base=base or chr(ord(head) - 1), head=head, at=head, titles=[head],
                numbers=dict(base=rounds(base_ms), head=rounds(head_ms)))


def steps(*told: dict) -> list[dict]:
    [scene] = landings.history(list(told))["scenes"]
    [number] = scene["numbers"].values()
    return list(number.values())


class TheLine(unittest.TestCase):
    def test_a_landing_moves_the_line_by_its_own_ratio_whatever_the_machine(self):
        """A mutant that draws the time measured shows the second machine, twice as slow, as a landing's cost."""
        first, second = steps(record("b", [10, 10], [11, 11]), record("c", [22, 22], [22, 22]))
        self.assertAlmostEqual(second["level"], first["level"], places=4)
        self.assertTrue(first["changed"])
        self.assertFalse(second["changed"])

    def test_noise_does_not_wander_off_along_the_line(self):
        """Forty landings that change nothing, each read 10 % dearer, above it or under it, on machines alike: a mutant that only
        chains ends at 45 times the level."""
        told = steps(*(record(chr(200 + i), [10, 10, 10], [11, 14, 8.645]) for i in range(40)))
        self.assertFalse(any(step["changed"] for step in told))
        self.assertLess(abs(math.log(told[-1]["level"] / 10)), 0.5)

    def test_a_scene_that_starts_anew_is_not_tied_to_the_line_before(self):
        """A mutant that chains every step to the one before it gives both lines one level."""
        first, second = steps(record("b", [10, 10], [10, 10]), record("z", [30, 30], [30, 30], base="y"))
        self.assertAlmostEqual(first["level"], 10, places=4)
        self.assertAlmostEqual(second["level"], 30, places=4)

    def test_a_drift_both_arms_share_is_no_noise(self):
        """Runs beside each other share the machine's state: a mutant taking the spread within one arm misses the change."""
        [told] = steps(record("b", [10, 20, 40], [10.5, 21, 42]))
        self.assertAlmostEqual(told["apart"], math.log(1.05))
        self.assertTrue(told["changed"])

    def test_a_ratio_inside_the_spread_is_no_change(self):
        [told] = steps(record("b", [10, 10, 10], [9, 12, 10]))
        self.assertFalse(told["changed"])

    def test_a_spread_that_few_rounds_tell_is_taken_wider(self):
        """Three rounds may agree by luck: a mutant that takes their spread as known marks the history's first landing."""
        seen = record("b", [100, 100, 100], [104, 106, 108])
        alone, among = steps(seen)[0], steps(seen, *(record(chr(200 + i), [100] * 3, [98, 100, 102]) for i in range(20)))[0]
        self.assertFalse(alone["changed"])
        self.assertTrue(among["changed"])

    def test_rounds_that_disagree_more_than_the_others_did_are_less_sure(self):
        """A mutant that takes every record's spread alike marks one wild round of a battle as a landing's cost."""
        calm = [record(chr(200 + i), [100] * 3, [99, 100, 101]) for i in range(20)]
        self.assertFalse(steps(record("b", [100, 100, 100], [100, 100, 160]), *calm)[0]["changed"])

    def test_a_failed_run_leaves_the_other_rounds_beside_their_own(self):
        """A mutant that drops the None pairs the head's second round with the base's third."""
        [told] = steps(record("b", [10, 20, 40], [10, None, 40]))
        self.assertAlmostEqual(told["apart"], 0)

    def test_a_count_is_a_change_by_its_rounds_and_a_zero_is_one_of_them(self):
        """A mutant that marks any count from zero, or that leaves the rounds with a zero out, fails one of the two."""
        once, always = (steps(record("b", [0, 0, 0], head, "Awake pieces"))[0] for head in ([0, 0, 2], [30, 31, 29]))
        self.assertFalse(once["changed"])
        self.assertTrue(always["changed"])
        self.assertAlmostEqual(steps(record("b", [0, 5, 0], [3, 5, 4], "Awake pieces"))[0]["apart"], 7 / 3)

    def test_a_count_that_a_landing_reads_otherwise_the_next_time_is_less_sure(self):
        """A battle may go one way in all rounds of a run and another way in the next: a mutant that reads each record
        alone keeps the mark after the same landing was read at its base's count."""
        calm = [record(chr(200 + 2 * i), [100] * 3, [99, 100, 101], "Awake pieces") for i in range(4)]
        told = record("b", [100] * 3, [300] * 3, "Awake pieces")
        self.assertTrue(steps(told, *calm)[0]["changed"])
        self.assertFalse(steps(told, record("c", [100] * 3, [100] * 3, "Awake pieces"), *calm)[0]["changed"])

    def test_a_trajectory_driven_again_is_no_second_sample(self):
        """It comes out nearly the same again, while a battle goes its own way each time: a mutant that takes every run
        for a sample is as sure of a drive as of a battle read as often."""
        again = lambda scene: [record("b", [70, 80, 90], [170, 180, 190], "Awake pieces", scene=scene),
                               record("c", [171, 181, 191], [170, 180, 190], "Awake pieces", scene=scene)]
        self.assertGreater(steps(*again("rest"))[0]["error"], 1.2 * steps(*again("battle"))[0]["error"])

    def test_an_edited_scene_tells_nothing_of_the_one_before(self):
        """Both arms play the newer landing's scene: a mutant that pools a landing's counts over an edit halves its change."""
        told = record("b", [100] * 3, [300] * 3, "Awake pieces", plays="before")
        after = record("c", [100] * 3, [100] * 3, "Awake pieces", plays="after")
        self.assertEqual([step["apart"] for step in steps(told, after)], [200, 0])


class WhatIsMeasured(unittest.TestCase):
    def test_a_scene_that_failed_at_a_landing_is_measured_from_where_it_last_ran(self):
        """A mutant with one base for the side never shows what the landing it failed at cost."""
        told = [record("b", [1], [1]), record("b", [1], [1], scene="moving"), record("c", [1], [1])]
        self.assertEqual(landings.last_measured(told, "server", "d", "d"), dict(rest="c", moving="b"))

    def test_a_landing_is_never_measured_against_itself_or_a_later_one(self):
        told = [record("b", [1], [1]), record("c", [1], [1])]
        self.assertEqual(landings.last_measured(told, "server", "c", "c"), dict(rest="b"))
        with self.assertRaises(SystemExit):
            landings.last_measured(told, "server", "b", "b")

    def test_a_scene_no_longer_measured_leaves_the_page_and_stops_nothing(self):
        told = landings.history([record("b", [1, 1], [1, 1], scene="gone"), record("b", [1, 1], [1, 1])])
        self.assertEqual([scene["name"] for scene in told["scenes"]], ["rest"])


class CallChains(unittest.TestCase):
    def told(self, *chains) -> dict:
        return dict(landings.by_system(collections.Counter(map(tuple, chains))))

    def test_a_waiting_system_is_not_charged_for_the_task_its_thread_runs(self):
        """A mutant that reads a chain to its outermost system charges the track for the debris."""
        chain = ["overmatch::debris::push", TASK, "overmatch::track::solve::{closure#0}", system("overmatch::track::solve")]
        self.assertEqual(self.told(chain), {("overmatch::debris::push",): 1})

    def test_a_task_is_charged_to_the_system_it_is_written_in(self):
        """Whichever thread ran it: one that names a task by what it calls would show a change where threads only took turns."""
        solve = ["overmatch::track::solve::rows", "overmatch::track::solve::{closure#1}", "<bevy_ecs::query::QueryParIter<u8>>::for_each::<u8>"]
        self.assertEqual(self.told([*solve, TASK], [*solve, system("overmatch::track::solve")]),
                         {("overmatch::track::solve", "overmatch::track::solve::rows"): 2})

    def test_a_task_that_still_looks_for_its_entities_is_charged_to_the_closure_it_looks_for(self):
        """A tick at rest is full of such searches: a mutant that leaves them with the scheduler hides whose they are."""
        search = ["<u32>::wrapping_sub", "<bevy_ecs::query::filter::Changed<overmatch::hud::Read> as bevy_ecs::query::filter::QueryFilter>::filter_fetch",
                  "<bevy_ecs::query::QueryState<u8>>::par_fold::<(), <bevy_ecs::query::QueryParIter<u8>>::for_each<overmatch::track::wake::{closure#0}>::{closure#1}>"]
        self.assertEqual(self.told([*search, TASK]), {("overmatch::track::wake",): 1})

    def test_the_libraries_and_the_kernel_are_charged_to_their_caller(self):
        chain = ["[kernel]", "__memmove_avx", "<u32 as core::cmp::Ord>::min", "<alloc::vec::Vec<u8>>::push", "<[u8; 2]>::map::<u8>",
                 "<&mut [overmatch::net::Packet] as bevy_tasks::slice::ParallelSliceMut<u8>>::par_chunk_map_mut::<u8>", "overmatch::net::send::{closure#1}",
                 "<&mut overmatch::net::send as core::ops::function::FnMut<(u8,)>>::call_mut", system("overmatch::net::send")]
        self.assertEqual(self.told(chain), {("overmatch::net::send", "kernel"): 1})


class Spans(unittest.TestCase):
    def test_a_spans_time_is_its_own_by_the_frame_and_waiting_is_nobodys(self):
        # Fixture: two frames of 10 ms; in each a system of 6 ms, 2 ms of them in a span of its own.
        rows = []
        for frame in (0, 10_000):
            for ph, name, at in (("B", "main app: ", 0), ("B", "schedule: name=Update", 0), ("B", 'system: name="overmatch::hud::draw"', 1000), ("B", "upload: ", 2000),
                                 ("E", "upload: ", 4000), ("E", 'system: name="overmatch::hud::draw"', 7000), ("E", "schedule: name=Update", 9000), ("E", "main app: ", 9999)):
                rows.append(json.dumps(dict(ph=ph, pid=1, tid=0, ts=frame + at, name=name)))
        with tempfile.TemporaryDirectory() as at:
            trace = Path(at) / "trace.json"
            trace.write_text("[\n" + ",\n".join(rows) + ",\n{\"ph\":")
            told = landings.span_stacks(trace, 0.02)
        self.assertEqual({chain: round(ms, 6) for chain, ms in told},
                         {("overmatch::hud::draw",): 4.0, ("overmatch::hud::draw", "upload"): 2.0})

    def test_code_measured_in_one_round_claims_no_standard_error(self):
        told = landings.flame({which: dict(stacks=[[[["fire"], 1.0]]]) for which in ("base", "head")})
        self.assertEqual(told["systems"], [["fire", 1.0, 1.0, None]])

    def test_a_system_whose_few_rounds_agree_by_chance_is_as_unsure_as_the_others(self):
        """A mutant that trusts three rounds alone marks a tenth of a percent."""
        rounds = lambda quiet: [[[["quiet"], quiet], [["loud"], loud]] for loud in (1.0, 2.0, 3.0)]
        told = landings.flame(dict(base=dict(stacks=rounds(1.0)), head=dict(stacks=rounds(1.001))))
        errors = {name: error for name, *_, error in told["systems"]}
        self.assertGreater(errors["quiet"], 0.1)


if __name__ == "__main__":
    unittest.main()
