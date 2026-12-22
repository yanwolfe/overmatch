"""Fixture-only contracts relied on by the bay pool and its next lane."""

import os
import errno
import io
from contextlib import redirect_stderr
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import cap_target
from cap_target import CacheLayoutError, OBJECT_AGE_S, SweepFailed, accounted_bytes, arm, main, prune, reap_objects, sweep


# A cargo that records its arguments, and the access time of the file $CARGO_STAT names inside the
# checkout it is given last when that is set, and fails with $CARGO_FAILS on stderr when that is
# set; a pgrep that exits $PGREP_EXIT (default 1, no compile), or ends by a signal when that is
# `signal`; a rustc that knows two target triples, and fails with $RUSTC_FAILS when that is set.
FAKE_CARGO = """#!/bin/sh
printf '%s\\n' "$*" >>"$CARGO_CALLS"
for checkout; do :; done
[ -z "$CARGO_STAT" ] || stat -f %a "$checkout/$CARGO_STAT" >>"$CARGO_CALLS.atimes"
[ -z "$CARGO_FAILS" ] || { echo "$CARGO_FAILS" >&2; exit 7; }
"""
FAKE_PGREP = """#!/bin/sh
[ "$PGREP_EXIT" = signal ] && kill -TERM $$
exit "${PGREP_EXIT:-1}"
"""
FAKE_RUSTC = """#!/bin/sh
[ -z "$RUSTC_FAILS" ] || { echo "$RUSTC_FAILS" >&2; exit 1; }
[ "$*" = "--print target-list" ] || exit 2
printf 'aarch64-apple-darwin\\nx86_64-unknown-linux-gnu\\n'
"""
MB = 10**6


class Fakes(unittest.TestCase):
    """A scratch folder, resolved as cap_target resolves its arguments, with the fake cargo, pgrep and
    rustc first on PATH."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.calls = self.root / "calls"
        fakes = self.root / "bin"
        fakes.mkdir()
        for name, text in (("cargo", FAKE_CARGO), ("pgrep", FAKE_PGREP), ("rustc", FAKE_RUSTC)):
            (fakes / name).write_text(text)
            (fakes / name).chmod(0o755)
        env = patch.dict(os.environ, {"PATH": f"{fakes}:{os.environ['PATH']}", "CARGO_CALLS": str(self.calls)})
        env.start()
        self.addCleanup(env.stop)

    def calls_made(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []


class PruneTests(Fakes):
    def setUp(self):
        super().setUp()
        self.target = self.root / "target"
        self.main_checkout = self.root / "main"

    def session(self, crate="debug/incremental/game-abc", stamp="10", suffix="abc", locked=True):
        # Fixture names use rustc's base-36 timestamp and random/hash fields.
        path = self.target / crate / f"s-{stamp}-000001-{suffix}"
        path.mkdir(parents=True)
        (path / "query-cache.bin").write_bytes(b"fixture" * 1000)
        lock = path.parent / f"s-{stamp}-000001.lock"
        if locked:
            lock.touch()
        return path, lock

    def test_next_lane_keeps_newest_published_session_and_its_lock(self):
        old, old_lock = self.session(stamp="z")
        newest, lock = self.session(stamp="10")
        working, working_lock = self.session(stamp="11", suffix="working")
        orphan, _ = self.session(stamp="12", locked=False)
        stray_lock = newest.parent / "s-13-000001.lock"
        stray_lock.touch()
        # mtime does not decide rustc's source session; the encoded timestamp does.
        os.utime(old, (2000, 2000))
        os.utime(newest, (1000, 1000))

        kept = prune(self.target, 10**9, frozenset())

        self.assertEqual(kept.variants, 1)
        self.assertTrue(newest.is_dir())
        self.assertTrue(lock.is_file())
        for stale in (old, old_lock, working, working_lock, orphan, stray_lock):
            self.assertFalse(stale.exists(), stale)

    def test_distinct_cargo_units_survive_across_profiles_and_target_triples(self):
        sessions = [self.session(crate=crate)[0] for crate in (
            "debug/incremental/game-abc", "debug/incremental/game-def",
            "edit/incremental/game-abc", "aarch64-apple-darwin/edit/incremental/game-abc",
        )]
        dependency = self.target / "debug/deps/libdep.rlib"
        dependency.parent.mkdir()
        dependency.write_text("warm")
        prune(self.target, 10**9, frozenset())
        self.assertTrue(all(path.is_dir() for path in sessions))
        self.assertEqual(dependency.read_text(), "warm")

    def test_budget_evicts_oldest_variant_even_in_a_different_profile(self):
        old, _ = self.session(crate="edit/incremental/game-abc", stamp="z")
        recent, lock = self.session(crate="debug/incremental/game-def", stamp="10")
        # Derive the cap from a fixture that the current accounting says fits.
        budget = accounted_bytes(recent.parent)
        kept = prune(self.target, budget, frozenset())
        self.assertFalse(old.parent.exists())
        self.assertTrue(recent.exists())
        self.assertTrue(lock.exists())
        self.assertEqual(kept.variants, 1)
        self.assertLessEqual(kept.charged_bytes, budget)

    def test_a_bays_rarer_sessions_go_before_any_hot_one_however_recent(self):
        # The next lane's gates read the hot set first, so a bay's cap keeps its sessions over a
        # rarer profile's built later in the same window. Mutants: the order without the profile
        # class; a target triple's `debug/` taken for the host's.
        hot, _ = self.session(crate="edit/incremental/game-abc", stamp="z")
        rarer = [self.session(crate=crate, stamp="10")[0] for crate in (
            "perf/incremental/game-abc", "x86_64-unknown-linux-gnu/debug/incremental/game-abc")]
        kept = prune(self.target, accounted_bytes(hot.parent), cap_target.HOT_PROFILES)
        self.assertEqual((kept.variants, hot.exists()), (1, True))
        self.assertFalse(any(path.parent.exists() for path in rarer))

    def test_oversized_single_variant_is_evicted_without_removing_target(self):
        path, _ = self.session()
        kept = prune(self.target, 1, frozenset())
        self.assertEqual(kept.variants, 0)
        self.assertEqual(kept.charged_bytes, 0)
        self.assertFalse(path.parent.exists())
        self.assertTrue(self.target.is_dir())

    def test_unpublished_only_variant_and_empty_old_cache_are_discarded(self):
        path, _ = self.session(suffix="working")
        empty = self.target / "edit/incremental/other-def"
        empty.mkdir(parents=True)
        prune(self.target, 10**9, frozenset())
        self.assertFalse(path.parent.exists())
        self.assertFalse(empty.exists())

    def test_symlink_or_unknown_layout_refuses_before_any_eviction(self):
        old, _ = self.session(stamp="z")
        self.session(stamp="10")
        foreign = self.root / "foreign"
        foreign.mkdir()
        marker = foreign / "keep"
        marker.write_text("outside target")
        suspect = self.target / "edit/incremental"
        suspect.parent.mkdir()
        suspect.symlink_to(foreign, target_is_directory=True)
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1, frozenset())
        self.assertTrue(old.is_dir())
        self.assertEqual(marker.read_text(), "outside target")
        suspect.unlink()
        unexpected = old.parent / "unexpected"
        unexpected.touch()
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1, frozenset())
        self.assertTrue(old.is_dir())

    def test_links_outside_an_incremental_cache_are_passed_over_not_refused(self):
        # A packed profile build leaves `target/<profile>/<bin>.dSYM -> deps/<bin>-<hash>.dSYM`
        # (MEASURED 2026-12-03); refusing it would keep every later release of that bay leased.
        old, _ = self.session(stamp="z")
        newest, _ = self.session(stamp="10")
        bundle = self.target / "debug/deps/game-1.dSYM"
        bundle.mkdir(parents=True)
        (self.target / "debug/game.dSYM").symlink_to("deps/game-1.dSYM", target_is_directory=True)
        foreign = self.root / "foreign"
        (foreign / "incremental/game-abc/s-0y-000001-abc").mkdir(parents=True)
        (self.target / "linked").symlink_to(foreign, target_is_directory=True)
        prune(self.target, 10**9, frozenset())
        self.assertEqual((old.exists(), newest.is_dir()), (False, True))
        self.assertTrue((self.target / "debug/game.dSYM").is_dir())
        self.assertTrue((foreign / "incremental/game-abc/s-0y-000001-abc").is_dir())

    def test_symlinks_in_retained_or_discarded_sessions_are_refused(self):
        path, _ = self.session(suffix="working")
        (path / "link").symlink_to(self.root / "absent")
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1, frozenset())
        self.assertTrue(path.is_dir())

    def test_missing_target_is_a_legitimate_cold_bay(self):
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            self.assertEqual(main([str(self.target.parent), "--main", str(self.main_checkout)]), 0)
        self.assertIn("no target/ yet", stderr.getvalue())
        self.assertFalse(self.target.exists())

    def test_discovery_errors_visibly_refuse_release_before_any_eviction(self):
        old, _ = self.session(stamp="z")
        self.session(stamp="10")
        triple = self.target / "aarch64-apple-darwin/edit"
        triple.mkdir(parents=True)
        # Inject OS failures even when the test runner can bypass permissions.
        # Release must see failure, not a successful empty-cache report.
        for operation, paths in (
            ("iterdir", (self.target, self.target / "debug", triple.parent)),
            ("lstat", (self.target, triple / "incremental")),
        ):
            original = getattr(Path, operation)
            for path in paths:
                with self.subTest(operation=operation, path=path):
                    def refuse(entry):
                        if entry == path:
                            raise PermissionError(errno.EACCES, "Permission denied", str(entry))
                        return original(entry)

                    stderr = io.StringIO()
                    with patch.object(Path, operation, refuse), redirect_stderr(stderr):
                        self.assertEqual(main([str(self.target.parent), "--main", str(self.main_checkout)]), 1)
                    self.assertIn(str(path), stderr.getvalue())
                    self.assertIn("Permission denied", stderr.getvalue())
                    self.assertNotIn("variants", stderr.getvalue())
                    self.assertTrue(old.is_dir())

    def test_operator_typo_refuses_without_deleting_a_session(self):
        path, _ = self.session()
        for setting in ("", "0", "-1", "1.5", "twelve"):
            with self.subTest(setting=setting):
                result = subprocess.run(
                    [sys.executable, str(Path(__file__).with_name("cap_target.py")), str(self.target.parent),
                     "--main", str(self.main_checkout)],
                    env={**os.environ, "OVERMATCH_BAY_INCREMENTAL_GIB": setting},
                    capture_output=True, text=True, check=False,
                )
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("OVERMATCH_BAY_INCREMENTAL_GIB", result.stderr)
                self.assertTrue(path.exists())

    def test_hardlinked_work_products_are_charged_once_per_tree(self):
        path, _ = self.session()
        before = accounted_bytes(path)
        info = path.stat()
        old_directory_charge = max(info.st_size, info.st_blocks * 512)
        product = path / "query-cache.bin"
        os.link(product, path / "another-name.bin")
        info = path.stat()
        directory_growth = max(info.st_size, info.st_blocks * 512) - old_directory_charge
        self.assertEqual(accounted_bytes(path), before + directory_growth)


class ObjectTests(unittest.TestCase):
    def test_only_compiler_objects_old_enough_to_be_out_of_any_build_go(self):
        # The next lane's units stay fresh: only rustc's leftovers go, never an artifact cargo
        # tracks, never an object a compile in flight may still be writing, and never one reached
        # through a link, which may be another checkout's.
        with tempfile.TemporaryDirectory() as scratch:
            target = Path(scratch) / "target"
            now = 10**9

            def made(relative, age_s):
                path = Path(scratch) / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
                os.utime(path, (now - age_s, now - age_s))
                return path

            leftovers = [made("target/edit/deps/game-1.a.rcgu.o", OBJECT_AGE_S + 1),
                         made("target/aarch64-apple-darwin/profiling/deps/game-2.b.rcgu.o", OBJECT_AGE_S + 1)]
            kept = [made("target/release/deps/game-3.c.rcgu.o", OBJECT_AGE_S - 1),
                    made("target/edit/deps/libdep-4.rlib", OBJECT_AGE_S + 1),
                    made("elsewhere/deps/game-5.d.rcgu.o", OBJECT_AGE_S + 1)]
            (target / "linked").mkdir()
            (target / "linked/deps").symlink_to(Path(scratch) / "elsewhere/deps", target_is_directory=True)
            self.assertEqual(reap_objects(target, now), len(leftovers))
            self.assertEqual([path.exists() for path in leftovers + kept], [False, False, True, True, True])


class ArmTests(unittest.TestCase):
    def test_every_fingerprint_file_is_armed_for_its_next_read_and_nothing_else_changes(self):
        # cargo-sweep evicts by fingerprint access time, which this volume moves on a read only
        # once it is before the modification time; cargo reads the modification time.
        with tempfile.TemporaryDirectory() as scratch:
            target = Path(scratch) / "target"
            fingerprints = [target / where / ".fingerprint/dep-1/lib-dep"
                            for where in ("debug", "aarch64-apple-darwin/release", "old-lane/release")]
            other = target / "debug/deps/libdep-1.rlib"
            for path in (*fingerprints, other):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture")
                os.utime(path, (2000, 1000))
            arm(target)
            self.assertEqual([(path.stat().st_atime, path.stat().st_mtime) for path in fingerprints],
                             [(999, 1000)] * len(fingerprints))
            self.assertEqual((other.stat().st_atime, other.stat().st_mtime), (2000, 1000))


class SweepTests(Fakes):
    def setUp(self):
        super().setUp()
        self.checkout = self.root / "checkout"

    def sized(self, relative, length):
        path = self.checkout / "target" / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        # Fixture: a sparse file; its length is what cargo-sweep counts, at no disk cost.
        with open(path, "wb") as file:
            file.truncate(length)

    def test_files_it_cannot_evict_never_cost_a_warm_dependency(self):
        # cargo-sweep counts every file but evicts only units, of every folder holding a
        # .fingerprint/, so a limit of the cap alone would evict the next lane's dependencies to pay
        # for a lane's notes or the incremental cache, and one that missed a nested profile would
        # keep that profile's units in the cap's place.
        evictable = {"debug/.fingerprint/dep-1/lib-dep": 1 * MB, "debug/deps/libdep-1.rlib": 9 * MB,
                     "debug/build/dep-1/output": 2 * MB,
                     "aarch64-apple-darwin/release/.fingerprint/dep-2/lib-dep": 1 * MB,
                     "old-lane/release/.fingerprint/dep-3/lib-dep": 1 * MB,
                     "old-lane/release/deps/libdep-3.rlib": 3 * MB}
        unevictable = {"lane-notes/run.log": 40 * MB, "debug/incremental/game-1/s-1-a-b/cache.bin": 30 * MB,
                       "debug/game": 5 * MB, "old-lane/notes.txt": 7 * MB}
        for relative, length in (evictable | unevictable).items():
            self.sized(relative, length)
        total = sum(evictable.values())
        self.assertEqual(sweep(self.checkout, total, frozenset()), (total, total))
        self.assertEqual(self.calls_made(), [], "artifacts within the cap must not start a sweep")
        sweep(self.checkout, 4 * MB, frozenset())
        limit = (4 * MB + sum(unevictable.values())) // MB
        self.assertEqual(self.calls_made(), [f"sweep --maxsize {limit}MB {self.checkout}"])

    def test_a_bays_rarer_units_reach_cargo_sweep_older_than_every_hot_unit(self):
        # cargo-sweep evicts first the unit whose newest fingerprint access is oldest, and starts
        # that search 100 years back. So it must see every rarer folder's unit older than every hot
        # one, the rarer in their own order and within those 100 years, or a rarer profile a lane
        # built last outlives the hot set. Mutants: no demotion; the hot folders demoted; a triple's
        # `debug/` kept as the host's; a demotion past 100 years.
        now = time.time()
        ages = {"debug/.fingerprint/dep-1/lib-dep": 300, "edit/.fingerprint/dep-2/lib-dep": 200,
                "perf/.fingerprint/dep-3/lib-dep": 30, "release/.fingerprint/dep-4/lib-dep": 20,
                "x86_64-unknown-linux-gnu/debug/.fingerprint/dep-5/lib-dep": 10}
        for relative, age in ages.items():
            self.sized(relative, MB)
            os.utime(self.checkout / "target" / relative, (now - age, now - age))
        seen = {}

        def sweep_reads(args, **_):
            seen.update({relative: (self.checkout / "target" / relative).stat().st_atime for relative in ages})
            return subprocess.CompletedProcess(args, 0, "", "")

        with patch("cap_target.subprocess.run", side_effect=sweep_reads):
            sweep(self.checkout, MB, cap_target.HOT_PROFILES)
        hot, rarer = [seen[r] for r in list(ages)[:2]], [seen[r] for r in list(ages)[2:]]
        self.assertLess(max(rarer), min(hot))
        self.assertEqual(rarer, sorted(rarer))
        self.assertLess(now - min(rarer), 100 * 365.25 * 86400)

    def test_a_failed_sweep_refuses_in_its_own_words_and_names_the_install(self):
        self.sized("debug/.fingerprint/dep-1/lib-dep", 2 * MB)
        with patch.dict(os.environ, {"CARGO_FAILS": "error: no such command: `sweep`"}):
            with self.assertRaisesRegex(SweepFailed, "no such command.*install it: cargo install cargo-sweep"):
                sweep(self.checkout, MB, frozenset())


class GateTests(Fakes):
    """`--foreign`, which lib.sh's bay_gate runs before serial-cargo starts cargo in a bay and before
    release frees one, and which release --force and a warm clone run with `--delete`."""

    def setUp(self):
        super().setUp()
        self.checkout = self.root / "checkout"
        self.target = self.checkout / "target"
        self.target.mkdir(parents=True)
        (self.checkout / "Cargo.toml").write_text(
            '[package]\nname = "fixture"\n\n[profile.dev]\nopt-level = 1\n\n[profile.dev.package."*"]\n'
            'opt-level = 3\n\n[profile.edit]\ninherits = "dev"\n\n[profile.perf]\ninherits = "release"\n')

    def made(self, *relatives):
        for relative in relatives:
            path = self.target / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            if relative.endswith("/"):
                path.mkdir(exist_ok=True)
            else:
                path.write_text("fixture")

    def gate(self, *extra):
        stdout, stderr = io.StringIO(), io.StringIO()
        with patch("sys.stdout", stdout), redirect_stderr(stderr):
            status = main(["--foreign", str(self.checkout), *extra])
        return status, stdout.getvalue().splitlines(), stderr.getvalue()

    def test_cargos_own_entries_pass_and_every_other_entry_is_named(self):
        # Invariant: the gate never refuses what cargo 1.98 writes at target/'s top level, or every
        # build in a bay would stop; everything else is named, or a lane's files would reach the cap.
        # Mutants: a name dropped from CARGO_TOP; dev's folder taken as `dev`; a declared profile
        # unread; any folder holding a profile, or a link named like one, passed as cargo's.
        self.made(*cap_target.CARGO_TOP, "debug/deps/", "release/deps/", "edit/.fingerprint/",
                  "x86_64-unknown-linux-gnu/release/")
        self.made("capture/sky/p1.png", "track-scorecard.json", "release-blow/.fingerprint/",
                  "old-lane/.rustc_info.json", "old-lane/release/deps/", "profiling/", "aarch64-apple-darwin",
                  "dev/")
        (self.target / "perf").symlink_to("edit", target_is_directory=True)
        self.assertEqual(self.gate(), (0, ["aarch64-apple-darwin", "capture/", "dev/", "old-lane/", "perf",
                                           "profiling/", "release-blow/", "track-scorecard.json"], ""))

    def test_delete_takes_only_what_is_not_cargos_and_never_goes_through_a_link(self):
        # Invariant: release --force and a warm clone delete exactly what the gate names, and a link
        # as a link: what it points at may be another checkout's. Mutants: a cargo entry deleted;
        # rmtree through a link; a deletion left unnamed.
        outside = self.root / "outside"
        outside.mkdir()
        (outside / "keep").write_text("another checkout's")
        self.made("debug/deps/libdep.rlib", "capture/frame.png", "notes.txt")
        (self.target / "linked").symlink_to(outside, target_is_directory=True)
        status, printed, said = self.gate("--delete")
        self.assertEqual((status, printed), (0, []))
        self.assertEqual(sorted(entry.name for entry in self.target.iterdir()), ["debug"])
        self.assertEqual((outside / "keep").read_text(), "another checkout's")
        for name in ("capture/", "linked", "notes.txt"):
            self.assertIn(f"{self.target}/{name}, which is not cargo's", said)

    def test_what_it_cannot_tell_refuses_naming_the_cause(self):
        # Invariant: a gate that cannot read the profiles or the triples fails, so its callers refuse;
        # it never passes a target/ it did not judge. Mutant: an unreadable manifest or a failed
        # rustc standing in for "nothing foreign".
        self.made("capture/frame.png")
        with patch.dict(os.environ, {"RUSTC_FAILS": "error: toolchain not installed"}):
            status, printed, said = self.gate()
        self.assertEqual((status, printed), (1, []))
        self.assertIn("toolchain not installed", said)
        (self.checkout / "Cargo.toml").write_text("[profile.edit\n")
        status, printed, said = self.gate()
        self.assertEqual((status, printed), (1, []))
        self.assertIn("checkout/target:", said)
        self.assertTrue((self.target / "capture/frame.png").exists())


class MainTests(Fakes):
    def setUp(self):
        super().setUp()
        self.bay, self.main = self.root / "bay", self.root / "main"

    def leftover(self, checkout):
        path = checkout / "target/edit/deps/game-1.a.rcgu.o"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"fixture")
        os.utime(path, (0, 0))
        return path

    def capped(self, *argv):
        return main(list(argv) or [str(self.bay), "--main", str(self.main)])

    def test_main_is_capped_only_when_pgrep_says_no_compile_runs_and_the_bay_always(self):
        # The main checkout also builds outside the queue, so its target/ is left while a rustc
        # runs or while pgrep cannot say; a bay builds only through the queue, whose lock release
        # holds, so it is capped.
        for pgrep, said in (("0", "a compile outside the queue is running"), ("2", "pgrep exited 2"),
                            ("signal", "pgrep ended by signal 15")):
            with self.subTest(pgrep=pgrep), patch.dict(os.environ, {"PGREP_EXIT": pgrep}):
                bay, main_ = self.leftover(self.bay), self.leftover(self.main)
                stderr = io.StringIO()
                with redirect_stderr(stderr):
                    self.assertEqual(self.capped(), 0)
                self.assertEqual((bay.exists(), main_.exists()), (False, True))
                self.assertIn(f"{self.main}: {said}", stderr.getvalue())
        with redirect_stderr(io.StringIO()):
            self.assertEqual(self.capped(), 0)
        self.assertFalse(main_.exists())

    def test_main_never_holds_a_bay_and_a_failed_bay_stops_before_main(self):
        # Release frees the bay whatever main's target/ holds, and keeps a bay it could not cap.
        unknown = self.main / "target/edit/incremental"
        unknown.parent.mkdir(parents=True)
        unknown.symlink_to(self.root, target_is_directory=True)
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            self.assertEqual(self.capped(), 0)
        self.assertIn("not capped this time", stderr.getvalue())
        unknown.unlink()
        main_ = self.leftover(self.main)
        (self.bay / "target/edit").mkdir(parents=True)
        (self.bay / "target/edit/incremental").symlink_to(self.root, target_is_directory=True)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(self.capped(), 1)
        self.assertTrue(main_.exists())

    def test_over_the_cap_both_are_swept_by_absolute_path_and_only_the_bays_failure_fails(self):
        # The cap is patched to 1 GB so sparse fixtures exceed it at no disk cost. Relative
        # arguments are resolved first: cargo-sweep runs inside the checkout, where a relative path
        # would name another folder.
        for checkout in (self.bay, self.main):
            fingerprint = checkout / "target/debug/.fingerprint/dep-1/lib-dep"
            fingerprint.parent.mkdir(parents=True)
            with open(fingerprint, "wb") as file:
                file.truncate(2 * 10**9)
            os.utime(fingerprint, (2000, 1000))  # read after its last write, as a build leaves it
        here = os.getcwd()
        os.chdir(self.root)
        self.addCleanup(os.chdir, here)
        relative = ["bay", "--main", "main"]
        limit = 1 * 10**9 // MB
        with patch.object(cap_target, "DEPENDENCY_CAP_GB", 1):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(self.capped(*relative), 0)
            self.assertEqual(self.calls_made(), [f"sweep --maxsize {limit}MB {self.bay}",
                                                 f"sweep --maxsize {limit}MB {self.main}"])
            for checkout in (self.bay, self.main):
                armed = (checkout / "target/debug/.fingerprint/dep-1/lib-dep").stat()
                self.assertLess(armed.st_atime, armed.st_mtime, "each cap ends armed for the next")
            with patch.dict(os.environ, {"CARGO_FAILS": "error: no such command: `sweep`"}):
                with redirect_stderr(io.StringIO()):
                    self.assertEqual(self.capped(*relative), 1, "a bay it could not cap stays leased")
                self.assertEqual(len(self.calls_made()), 3, "main is not touched after the bay fails")
                (self.bay / "target/debug/.fingerprint/dep-1/lib-dep").unlink()
                stderr = io.StringIO()
                with redirect_stderr(stderr):
                    self.assertEqual(self.capped(*relative), 0, "main's failure never holds the bay")
                self.assertIn("install it: cargo install cargo-sweep; its target/ is not capped", stderr.getvalue())

    def test_only_a_bay_evicts_its_rarer_profiles_first(self):
        # The main checkout keeps the plain order: what its builds read last is what it needs.
        # Mutant: main capped with HOT_PROFILES, which demotes its release/ units.
        fingerprint = "target/release/.fingerprint/dep-1/lib-dep"
        read = int(time.time()) - 100
        for checkout in (self.bay, self.main):
            path = checkout / fingerprint
            path.parent.mkdir(parents=True)
            with open(path, "wb") as file:
                file.truncate(2 * 10**9)
            os.utime(path, (read, read - 100))
        with patch.object(cap_target, "DEPENDENCY_CAP_GB", 1), patch.dict(os.environ, {"CARGO_STAT": fingerprint}):
            with redirect_stderr(io.StringIO()):
                self.assertEqual(self.capped(), 0)
        seen = Path(f"{self.calls}.atimes").read_text().split()
        self.assertEqual(seen, [str(read - cap_target.DEMOTE_S), str(read)])

    def test_the_probe_is_the_queues_own(self):
        # Release must call a compile outside the queue exactly what scripts/serial-cargo waits out.
        queue = (Path(__file__).resolve().parents[1] / "serial-cargo").read_text()
        self.assertIn(f"pgrep -f '{cap_target.RUSTC}'", queue)


if __name__ == "__main__":
    unittest.main()
