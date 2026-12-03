"""Fixture-only contracts relied on by the bay pool and its next lane."""

import os
import errno
import io
from contextlib import redirect_stderr
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import cap_target
from cap_target import CacheLayoutError, OBJECT_AGE_S, SweepFailed, accounted_bytes, main, prune, reap_objects, sweep


class PruneTests(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.target = Path(self.scratch.name) / "target"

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

        kept = prune(self.target, 10**9)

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
        prune(self.target, 10**9)
        self.assertTrue(all(path.is_dir() for path in sessions))
        self.assertEqual(dependency.read_text(), "warm")

    def test_budget_evicts_oldest_variant_even_in_a_different_profile(self):
        old, _ = self.session(crate="edit/incremental/game-abc", stamp="z")
        recent, lock = self.session(crate="debug/incremental/game-def", stamp="10")
        # Derive the cap from a fixture that the current accounting says fits.
        budget = accounted_bytes(recent.parent)
        kept = prune(self.target, budget)
        self.assertFalse(old.parent.exists())
        self.assertTrue(recent.exists())
        self.assertTrue(lock.exists())
        self.assertEqual(kept.variants, 1)
        self.assertLessEqual(kept.charged_bytes, budget)

    def test_oversized_single_variant_is_evicted_without_removing_target(self):
        path, _ = self.session()
        kept = prune(self.target, 1)
        self.assertEqual(kept.variants, 0)
        self.assertEqual(kept.charged_bytes, 0)
        self.assertFalse(path.parent.exists())
        self.assertTrue(self.target.is_dir())

    def test_unpublished_only_variant_and_empty_old_cache_are_discarded(self):
        path, _ = self.session(suffix="working")
        empty = self.target / "edit/incremental/other-def"
        empty.mkdir(parents=True)
        prune(self.target, 10**9)
        self.assertFalse(path.parent.exists())
        self.assertFalse(empty.exists())

    def test_symlink_or_unknown_layout_refuses_before_any_eviction(self):
        old, _ = self.session(stamp="z")
        self.session(stamp="10")
        foreign = Path(self.scratch.name) / "foreign"
        foreign.mkdir()
        marker = foreign / "keep"
        marker.write_text("outside target")
        suspect = self.target / "edit/incremental"
        suspect.parent.mkdir()
        suspect.symlink_to(foreign, target_is_directory=True)
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1)
        self.assertTrue(old.is_dir())
        self.assertEqual(marker.read_text(), "outside target")
        suspect.unlink()
        unexpected = old.parent / "unexpected"
        unexpected.touch()
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1)
        self.assertTrue(old.is_dir())

    def test_symlinks_in_retained_or_discarded_sessions_are_refused(self):
        path, _ = self.session(suffix="working")
        (path / "link").symlink_to(Path(self.scratch.name) / "absent")
        with self.assertRaises(CacheLayoutError):
            prune(self.target, 1)
        self.assertTrue(path.is_dir())

    def test_missing_target_is_a_legitimate_cold_bay(self):
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            self.assertEqual(main([str(self.target.parent)]), 0)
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
                        self.assertEqual(main([str(self.target.parent)]), 1)
                    self.assertIn(str(path), stderr.getvalue())
                    self.assertIn("Permission denied", stderr.getvalue())
                    self.assertNotIn("variants", stderr.getvalue())
                    self.assertTrue(old.is_dir())

    def test_operator_typo_refuses_without_deleting_a_session(self):
        path, _ = self.session()
        for setting in ("", "0", "-1", "1.5", "twelve"):
            with self.subTest(setting=setting):
                result = subprocess.run(
                    [sys.executable, str(Path(__file__).with_name("cap_target.py")), str(self.target.parent)],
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
        # tracks, and never an object a compile in flight may still be writing.
        with tempfile.TemporaryDirectory() as scratch:
            target = Path(scratch) / "target"
            now = 10**9

            def made(relative, age_s):
                path = target / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
                os.utime(path, (now - age_s, now - age_s))
                return path

            leftovers = [made("edit/deps/game-1.a.rcgu.o", OBJECT_AGE_S + 1),
                         made("aarch64-apple-darwin/profiling/deps/game-2.b.rcgu.o", OBJECT_AGE_S + 1)]
            kept = [made("release/deps/game-3.c.rcgu.o", OBJECT_AGE_S - 1),
                    made("edit/deps/libdep-4.rlib", OBJECT_AGE_S + 1)]
            self.assertEqual(reap_objects(target, now), len(leftovers))
            self.assertEqual([path.exists() for path in leftovers + kept], [False, False, True, True])


# A cargo that records its arguments, and fails with $CARGO_FAILS on stderr when that is set.
FAKE_CARGO = """#!/bin/sh
printf '%s\\n' "$*" >>"$CARGO_CALLS"
[ -z "$CARGO_FAILS" ] || { echo "$CARGO_FAILS" >&2; exit 7; }
"""
MB = 10**6


class SweepTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        self.checkout = root / "checkout"
        self.calls = root / "calls"
        fakes = root / "bin"
        fakes.mkdir()
        (fakes / "cargo").write_text(FAKE_CARGO)
        (fakes / "cargo").chmod(0o755)
        env = patch.dict(os.environ, {"PATH": f"{fakes}:{os.environ['PATH']}", "CARGO_CALLS": str(self.calls)})
        env.start()
        self.addCleanup(env.stop)

    def sized(self, relative, length):
        path = self.checkout / "target" / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        # Fixture: a sparse file; its length is what cargo-sweep counts, at no disk cost.
        with open(path, "wb") as file:
            file.truncate(length)

    def calls_made(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    def test_files_it_cannot_evict_never_cost_a_warm_dependency(self):
        # cargo-sweep counts every file but evicts only units, so a limit of the cap alone would
        # evict the next lane's dependencies to pay for a lane's folder or the incremental cache.
        evictable = {"debug/.fingerprint/dep-1/lib-dep": 1 * MB, "debug/deps/libdep-1.rlib": 9 * MB,
                     "debug/build/dep-1/output": 2 * MB}
        unevictable = {"lane-notes/run.log": 40 * MB, "debug/incremental/game-1/s-1-a-b/cache.bin": 30 * MB,
                       "debug/game": 5 * MB}
        for relative, length in (evictable | unevictable).items():
            self.sized(relative, length)
        self.assertEqual(sweep(self.checkout, sum(evictable.values())), (12 * MB, 12 * MB))
        self.assertEqual(self.calls_made(), [], "artifacts within the cap must not start a sweep")
        sweep(self.checkout, 4 * MB)
        limit = (4 * MB + sum(unevictable.values())) // MB
        self.assertEqual(self.calls_made(), [f"sweep --maxsize {limit}MB {self.checkout}"])

    def test_a_failed_sweep_refuses_in_its_own_words(self):
        self.sized("debug/.fingerprint/dep-1/lib-dep", 2 * MB)
        with patch.dict(os.environ, {"CARGO_FAILS": "fixture: no such command: `sweep`"}):
            with self.assertRaisesRegex(SweepFailed, "no such command"):
                sweep(self.checkout, MB)


class MainTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.bay, self.main = Path(scratch.name) / "bay", Path(scratch.name) / "main"

    def leftover(self, checkout):
        path = checkout / "target/edit/deps/game-1.a.rcgu.o"
        path.parent.mkdir(parents=True)
        path.write_bytes(b"fixture")
        os.utime(path, (0, 0))
        return path

    def test_main_waits_out_a_compile_outside_the_queue_and_the_bay_does_not(self):
        # The main checkout also builds outside the queue, so its target/ is left while any rustc
        # runs; a bay builds only through the queue, whose lock release holds, so it is capped.
        bay, main_ = self.leftover(self.bay), self.leftover(self.main)
        stderr = io.StringIO()
        with patch.object(cap_target, "compiling", return_value=True), redirect_stderr(stderr):
            self.assertEqual(main([str(self.bay), "--main", str(self.main)]), 0)
        self.assertEqual((bay.exists(), main_.exists()), (False, True))
        self.assertIn(f"{self.main}: a compile outside the queue is running", stderr.getvalue())
        with patch.object(cap_target, "compiling", return_value=False), redirect_stderr(io.StringIO()):
            self.assertEqual(main([str(self.bay), "--main", str(self.main)]), 0)
        self.assertFalse(main_.exists())

    def test_main_never_holds_a_bay_and_a_failed_bay_stops_before_main(self):
        # Release frees the bay whatever main's target/ holds, and keeps a bay it could not cap.
        unknown = self.main / "target/edit/incremental"
        unknown.parent.mkdir(parents=True)
        unknown.symlink_to(self.bay, target_is_directory=True)
        stderr = io.StringIO()
        with patch.object(cap_target, "compiling", return_value=False), redirect_stderr(stderr):
            self.assertEqual(main([str(self.bay), "--main", str(self.main)]), 0)
        self.assertIn("not capped this time", stderr.getvalue())
        main_ = self.leftover(self.main / "other")
        (self.bay / "target").mkdir(parents=True)
        (self.bay / "target/edit").symlink_to(self.main, target_is_directory=True)
        with patch.object(cap_target, "compiling", return_value=False), redirect_stderr(io.StringIO()):
            self.assertEqual(main([str(self.bay), "--main", str(self.main / "other")]), 1)
        self.assertTrue(main_.exists())

    def test_the_probe_is_the_queues_own(self):
        # Release must call a compile outside the queue exactly what scripts/serial-cargo waits out.
        queue = (Path(__file__).resolve().parents[1] / "serial-cargo").read_text()
        self.assertIn(f"pgrep -f '{cap_target.RUSTC}'", queue)


if __name__ == "__main__":
    unittest.main()
