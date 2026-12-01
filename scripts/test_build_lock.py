"""The build queue refuses malformed operator input, serializes its callers and holds cargo under
critical memory pressure."""

import contextlib
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest

SCRIPTS = Path(__file__).parent


def copy_build_lock(root):
    """The production build-lock, locking a file under `root` so a test never contends with live builds."""
    script = root / "build-lock"
    source = (SCRIPTS / "build-lock").read_text()
    assert "/tmp/overmatch-cargo.lock" in source, "build-lock's lock path moved; the copy would take the real lock"
    script.write_text(source.replace("/tmp/overmatch-cargo.lock", str(root / "build.lock")))
    script.chmod(0o755)
    return script


class BuildLockTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.script = copy_build_lock(self.root)
        self.env = os.environ.copy()
        self.env.pop("OVERMATCH_CARGO_LOCK_WAIT_S", None)
        self.marker = self.root / "ran"

    def invoke(self, setting):
        env = self.env if setting is None else {**self.env, "OVERMATCH_CARGO_LOCK_WAIT_S": setting}
        return subprocess.run(
            [str(self.script), "/usr/bin/touch", str(self.marker)],
            env=env, capture_output=True, text=True, timeout=5,
        )

    def test_unset_or_unsigned_integer_timeout_runs_the_command(self):
        for setting in (None, "0", "2"):
            with self.subTest(setting=setting):
                result = self.invoke(setting)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(self.marker.is_file())
                self.marker.unlink()

    def test_empty_or_malformed_timeout_names_the_setting_and_runs_nothing(self):
        for setting in ("", "typo", "-1", "1.5", " 2", "2\n"):
            with self.subTest(setting=setting):
                result = self.invoke(setting)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("OVERMATCH_CARGO_LOCK_WAIT_S", result.stderr)
                self.assertFalse(self.marker.exists())

    def start(self, *command):
        process = subprocess.Popen(
            [str(self.script), *command],
            env={**self.env, "OVERMATCH_CARGO_LOCK_WAIT_S": "30"},
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.addCleanup(process.communicate)
        self.addCleanup(process.kill)
        return process

    def test_a_caller_waits_for_the_holder_then_runs(self):
        holder = self.start(sys.executable, "-u", "-c", "print('held'); input()")
        self.assertEqual(holder.stdout.readline(), "held\n")
        queued = self.start("/usr/bin/touch", str(self.marker))
        with self.assertRaises(subprocess.TimeoutExpired):
            queued.communicate(timeout=0.2)
        self.assertFalse(self.marker.exists(), "a queued command cannot run under another holder")
        holder.communicate("\n", timeout=5)
        self.assertEqual(holder.returncode, 0)
        _, stderr = queued.communicate(timeout=5)
        self.assertEqual(queued.returncode, 0, stderr)
        self.assertTrue(self.marker.is_file())


class SerialCargoPressureTests(unittest.TestCase):
    """serial-cargo with stand-in `sysctl`, `cargo` and `pgrep` first on PATH and HOME in scratch: it
    reads no machine state, compiles nothing and writes only under scratch."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        copy_build_lock(self.root)
        source = (SCRIPTS / "serial-cargo").read_text()
        poll_s = int(re.search(r"^\s*poll_s=(\d+)$", source, re.MULTILINE).group(1))
        self.patience_s = 3 * poll_s  # two of the script's polls, with one to spare
        self.script = self.root / "serial-cargo"
        self.script.write_text(source)
        self.script.chmod(0o755)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.level = self.root / "level"
        self.reads = self.root / "reads"
        self.marker = self.root / "cargo-ran"
        self.log = self.root / ".cache/overmatch/cargo-queue.tsv"
        self.stand_in("cargo", f'touch "{self.marker}"')
        self.stand_in("pgrep", "exit 1")
        # Answers only the kernel's pressure query, so a read of any other key fails the build.
        self.stand_in("sysctl", f'[ "$*" = "-n kern.memorystatus_vm_pressure_level" ] || exit 2\n'
                                f'level=$(cat "{self.level}")\necho >>"{self.reads}"\necho "$level"')
        self.env = {**os.environ, "HOME": str(self.root), "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}"}
        self.env.pop("OVERMATCH_CARGO_LOCK_WAIT_S", None)
        self.repo = self.root / "repo"
        subprocess.run(["git", "init", "-q", str(self.repo)], env=self.env, check=True)

    def stand_in(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def set_level(self, level):
        """Replaces the level file whole, so a concurrent read never sees it half written."""
        staged = self.root / "level.staged"
        staged.write_text(f"{level}\n")
        os.replace(staged, self.level)

    def read_count(self):
        return len(self.reads.read_text().splitlines()) if self.reads.exists() else 0

    def start(self):
        build = subprocess.Popen(
            [str(self.script), "build"], cwd=self.repo, env=self.env,
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, start_new_session=True,
        )
        self.addCleanup(self.stop, build)
        return build

    def stop(self, build):
        """Kills the whole session: the lock holder is a child of lockf, which a plain kill leaves running.
        A group already gone is ESRCH, or EPERM on macOS while its exited leader is unreaped."""
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(build.pid, signal.SIGKILL)
        build.communicate()

    def logged_tail(self):
        """Worktree, cargo arguments and pressure level: the last three columns of the one logged run."""
        (line,) = self.log.read_text().splitlines()
        return line.split("\t")[4:]

    def test_critical_pressure_holds_cargo_until_the_level_falls(self):
        # Invariant: no compile starts while the kernel reports critical pressure; everything sharing
        # the 16 GB machine relies on the queue not adding a compile to it. The log keeps the level on
        # arrival, so the owner sees the hold.
        # Mutants killed: the critical wait removed (cargo starts after the first read); logging the
        # level at cargo's start (the hold leaves no record).
        self.set_level(4)
        build = self.start()
        deadline = time.monotonic() + self.patience_s
        while self.read_count() < 2:
            self.assertLess(time.monotonic(), deadline, "serial-cargo did not read the level again under critical")
            time.sleep(0.05)
        self.assertFalse(self.marker.exists(), "cargo started under critical memory pressure")
        self.set_level(2)
        _, stderr = build.communicate(timeout=self.patience_s)
        self.assertEqual(build.returncode, 0, stderr)
        self.assertTrue(self.marker.is_file(), "cargo did not start once the level left critical")
        self.assertEqual(len(stderr.splitlines()), 1, f"one line when the wait begins, none per poll: {stderr!r}")
        self.assertIn("critical", stderr)
        self.assertEqual(self.logged_tail(), ["repo", "build", "4"], "the log holds the level on arrival")

    def test_normal_or_warning_starts_cargo_after_one_read_and_logs_the_level(self):
        # Invariant: only critical waits, and the queue log's last column is the level on arrival; the
        # owner reads that column to decide whether warning should wait too.
        # Mutants killed: waiting on warning as well (the warning build never finishes); dropping the
        # column (the logged tail loses the level).
        for level in (1, 2):
            with self.subTest(level=level):
                for path in (self.marker, self.log, self.reads):
                    path.unlink(missing_ok=True)
                self.set_level(level)
                build = self.start()
                _, stderr = build.communicate(timeout=self.patience_s)
                self.assertEqual(build.returncode, 0, stderr)
                self.assertTrue(self.marker.is_file())
                self.assertEqual(self.read_count(), 1, "the level was polled, so the build waited")
                self.assertEqual(stderr, "")
                self.assertEqual(self.logged_tail(), ["repo", "build", str(level)])

    def test_an_unreadable_level_stops_before_cargo_naming_the_read(self):
        # Invariant: a build never starts on a level nobody read; the operator's message names the
        # command that failed, and the OS-error status 71 tells a caller it from a failed build.
        # Mutant killed: a default standing in for a failed or unknown read.
        for case, body in {"read fails": "exit 1", "unknown level": "echo 3"}.items():
            with self.subTest(case):
                self.stand_in("sysctl", body)
                build = self.start()
                _, stderr = build.communicate(timeout=self.patience_s)
                self.assertEqual(build.returncode, 71, stderr)
                self.assertIn("`sysctl -n kern.memorystatus_vm_pressure_level`", stderr)
                self.assertFalse(self.marker.exists())
                self.assertFalse(self.log.exists())


if __name__ == "__main__":
    unittest.main()
