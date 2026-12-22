"""The build queue refuses malformed operator input and whole-program LTO, serializes its callers,
holds cargo under critical memory pressure and ends a build that outgrows its memory limit."""

import contextlib
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

SCRIPTS = Path(__file__).parent
MANIFEST = """
[profile.edit]
inherits = "dev"
[profile.release]
lto = "thin"
[profile.traced]
inherits = "release"
[profile.quick]
inherits = "release"
lto = false
"""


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


class SerialCargoFixture(unittest.TestCase):
    """serial-cargo and its guard, with stand-in `sysctl`, `cargo` and `pgrep` first on PATH and HOME in scratch: it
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
        shutil.copy(SCRIPTS / "build_guard.py", self.root)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.level = self.root / "level"
        self.reads = self.root / "reads"
        self.marker = self.root / "cargo-ran"
        self.log = self.root / ".cache/overmatch/cargo-queue.tsv"
        self.set_cargo(f'touch "{self.marker}"')
        self.stand_in("pgrep", "exit 1")
        self.set_sysctl(swap_mb=0)
        self.env = {**os.environ, "HOME": str(self.root), "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}"}
        for name in [n for n in self.env if n.startswith(("OVERMATCH_", "CARGO_PROFILE_"))]:
            del self.env[name]
        self.repo = self.root / "repo"
        subprocess.run(["git", "init", "-q", str(self.repo)], env=self.env, check=True)
        (self.repo / "Cargo.toml").write_text(MANIFEST)

    def stand_in(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def set_sysctl(self, swap_mb):
        """Answers only the kernel's pressure and swap queries, so a read of any other key fails the build."""
        self.stand_in("sysctl", f'''[ "$*" = "-n vm.swapusage" ] && {{ echo "total = 9.00M  used = {swap_mb}.00M  free = 1.00M"; exit; }}
[ "$*" = "-n kern.memorystatus_vm_pressure_level" ] || exit 2
level=$(cat "{self.level}")
echo >>"{self.reads}"
echo "$level"''')

    def set_cargo(self, body):
        """A stand-in that names the fixture's manifest when asked for it, and otherwise runs `body`."""
        self.stand_in("cargo", f'[ "$1" = locate-project ] && {{ echo "{self.root}/repo/Cargo.toml"; exit; }}\n{body}')

    def set_level(self, level):
        """Replaces the level file whole, so a concurrent read never sees it half written."""
        staged = self.root / "level.staged"
        staged.write_text(f"{level}\n")
        os.replace(staged, self.level)

    def read_count(self):
        return len(self.reads.read_text().splitlines()) if self.reads.exists() else 0

    def start(self, *args, **env):
        build = subprocess.Popen(
            [str(self.script), *(args or ("build",))], cwd=self.repo, env={**self.env, **env},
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
        """Worktree, cargo arguments and pressure level of the one logged run."""
        (line,) = self.log.read_text().splitlines()
        return line.split("\t")[4:7]


class SerialCargoPressureTests(SerialCargoFixture):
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
        # Invariant: only critical waits, and the queue log's level column is the level on arrival; the
        # owner reads it to decide whether warning should wait too.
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


class SerialCargoMemoryTests(SerialCargoFixture):
    # Fixture numbers: each process of a fake build holds HELD_MB of incompressible memory.
    HELD_MB = 60

    def setUp(self):
        super().setUp()
        self.set_level(1)
        self.pids = self.root / "pids"

    def hold(self, *then):
        """A shell command: a process that holds memory, records its pid and runs `then` as its child."""
        body = (f"import os, subprocess, time; held = os.urandom({self.HELD_MB} * 10**6); "
                f"open({str(self.pids)!r}, 'a').write(f'{{os.getpid()}}\\n'); "
                f"[subprocess.Popen(['/bin/sh', '-c', c]) for c in {list(then)!r}]; time.sleep(60)")
        return f"{shlex.quote(sys.executable)} -c {shlex.quote(body)}"

    def recorded(self, count):
        deadline = time.monotonic() + 10
        while not self.pids.exists() or len(self.pids.read_text().split()) < count:
            self.assertLess(time.monotonic(), deadline, "the fake build did not start")
            time.sleep(0.05)
        return [int(pid) for pid in self.pids.read_text().split()]

    def assert_gone(self, pids):
        deadline = time.monotonic() + 5
        while alive := [pid for pid in pids if subprocess.run(["ps", "-p", str(pid)], capture_output=True).returncode == 0]:
            self.assertLess(time.monotonic(), deadline, f"left running: {alive}")
            time.sleep(0.05)

    def test_a_tree_over_the_limit_is_ended_whole_and_nothing_else_is(self):
        # Invariant: the build's processes together stay under the limit, or all of them go; everything
        # else on the machine relies on both halves. No one process here passes the limit, and the
        # bystander runs the same program.
        # Mutants killed: cargo's own size alone, or the largest process, compared; only cargo killed;
        # a kill by name; the watcher's status lost in the script.
        bystander = subprocess.Popen(["/bin/sh", "-c", f"exec {self.hold()}"])
        self.addCleanup(bystander.wait)
        self.addCleanup(bystander.kill)
        self.recorded(1)
        self.set_cargo(self.hold(self.hold(), self.hold()))
        build = self.start(OVERMATCH_BUILD_MEMORY_MB=str(int(2.5 * self.HELD_MB)))
        _, stderr = build.communicate(timeout=30)
        self.assertEqual(build.returncode, 69, stderr)
        self.assertIn("over the 0.15 GB limit", stderr)
        self.assert_gone([pid for pid in self.recorded(2) if pid != bystander.pid])
        self.assertIsNone(bystander.poll(), "a process outside the build was ended")

    def test_a_build_under_the_limit_keeps_its_status_and_output_and_logs_its_peak(self):
        # Invariant: the watch is invisible to a build that fits, and the log's peak is the tree's: the
        # operator sets the limit from it. Mutants killed: cargo's status or stdout swallowed; the
        # peak of one process logged.
        self.set_cargo(f"echo built; {self.hold(self.hold())} & sleep 3; kill $(cat {self.pids}); exit 101")
        out = self.root / "out"
        with out.open("w") as stdout:
            build = subprocess.run([str(self.script), "build"], cwd=self.repo, env=self.env, stdout=stdout,
                                   stderr=subprocess.PIPE, text=True, timeout=30)
        self.assertEqual((build.returncode, out.read_text()), (101, "built\n"), build.stderr)
        self.assertGreaterEqual(int(self.log.read_text().split("\t")[7]), 2 * self.HELD_MB)

    def test_swap_in_use_counts_toward_the_limit_and_an_unread_swap_starts_no_cargo(self):
        # Invariant: a build that fits alone is ended on a machine already deep in swap, the state that
        # forced the restart. Mutants killed: swap left out of the sum; a failed read taken as none.
        self.set_cargo(self.hold())
        self.set_sysctl(swap_mb=10 * self.HELD_MB)
        build = self.start(OVERMATCH_BUILD_MEMORY_MB=str(5 * self.HELD_MB))
        _, stderr = build.communicate(timeout=30)
        self.assertEqual(build.returncode, 69, stderr)
        self.assertIn("0.6 GB of swap in use", stderr)
        self.log.unlink()
        self.set_cargo(f'touch "{self.marker}"')
        self.stand_in("sysctl", '[ "$2" = vm.swapusage ] && exit 1; echo 1')
        build = self.start()
        _, stderr = build.communicate(timeout=10)
        self.assertEqual(build.returncode, 71, stderr)
        self.assertIn("vm.swapusage", stderr)
        self.assertFalse(self.marker.exists())

    def test_a_stopped_watcher_takes_its_build_with_it(self):
        # Invariant: no build runs on unwatched. Mutant killed: the watcher's signal handling removed.
        self.set_cargo(self.hold(self.hold()))
        self.start()
        pids = self.recorded(2)
        cargo = min(pids)
        watcher = subprocess.run(["ps", "-o", "ppid=", "-p", str(cargo)], capture_output=True, text=True).stdout
        shell = subprocess.run(["ps", "-o", "ppid=,command=", "-p", watcher.strip()], capture_output=True, text=True).stdout
        if "build_guard.py" not in shell:  # the fake cargo's own shell stands between them
            watcher = shell.split()[0]
        os.kill(int(watcher), signal.SIGTERM)
        self.assert_gone(pids)

    def test_cargo_gets_the_queue_s_job_count_unless_the_caller_sets_one(self):
        # Invariant: every queued build runs at the guard's job count, and a caller can still choose.
        # Mutants killed: the setting not passed on; the caller's overwritten.
        self.set_cargo(f'echo "$CARGO_BUILD_JOBS" >"{self.marker}"')
        default = re.search(r"^JOBS = (\d+)$", (SCRIPTS / "build_guard.py").read_text(), re.M)[1]
        self.env.pop("CARGO_BUILD_JOBS", None)
        for env, jobs in (({}, default), ({"CARGO_BUILD_JOBS": "7"}, "7")):
            with self.subTest(env=env):
                build = self.start(**env)
                _, stderr = build.communicate(timeout=10)
                self.assertEqual((build.returncode, self.marker.read_text().strip()), (0, jobs), stderr)

    def test_a_malformed_limit_names_the_setting_and_starts_no_cargo(self):
        for setting in ("", "0", "-1", "6 GB"):
            with self.subTest(setting=setting):
                build = self.start(OVERMATCH_BUILD_MEMORY_MB=setting)
                _, stderr = build.communicate(timeout=10)
                self.assertEqual(build.returncode, 64, stderr)
                self.assertIn("OVERMATCH_BUILD_MEMORY_MB", stderr)
                self.assertFalse(self.marker.exists())


class SerialCargoLtoTests(SerialCargoFixture):
    def test_packaging_builds_a_release_on_a_hosted_runner_only(self):
        # Invariant: the two packaging scripts, which build outside the queue, reach no release build on
        # this machine and the release workflow's still does. Mutants killed: either script's gate
        # removed; the gate applied on a runner.
        (self.repo / "scripts").mkdir()
        for name in ("package-macos.sh", "build-linux.sh", "build_guard.py", "default-api.sh"):
            shutil.copy(SCRIPTS / name, self.repo / "scripts")
        for tool in ("rustup", "security"):
            self.stand_in(tool, ":")
        # The stand-ins stop each script at its build step, after recording it.
        self.set_cargo(f'touch "{self.marker}"; exit 3')
        self.stand_in("docker", f'touch "{self.marker}"; exit 3')
        for script in (["package-macos.sh", "--build-only"], ["build-linux.sh"]):
            for hosted, status in (("", 78), ("true", 3)):
                with self.subTest(script=script, hosted=hosted):
                    self.marker.unlink(missing_ok=True)
                    run = subprocess.run([str(self.repo / "scripts" / script[0]), *script[1:]], cwd=self.repo,
                                         env={**self.env, "GITHUB_ACTIONS": hosted, "VERSION": "0.0.0"}, capture_output=True,
                                         text=True, timeout=10)
                    self.assertEqual(run.returncode, status, run.stderr)
                    self.assertEqual(self.marker.exists(), hosted == "true")

    def test_a_build_is_refused_by_the_lto_its_profile_resolves_to(self):
        # Invariant: whole-program LTO never links here, whatever the profile is called and however it
        # is named; every other build, and a check that links nothing, runs. Mutants killed: a list of
        # profile names; inheritance, the alias or the environment override unread; `lto = false`
        # taken as unset; arguments after `--` read as cargo's.
        (self.repo / ".cargo").mkdir()
        (self.repo / ".cargo/config.toml").write_text('[alias]\nshipped = "run --release"\n')
        self.set_level(1)
        off, thin = {"CARGO_PROFILE_RELEASE_LTO": "off"}, {"CARGO_PROFILE_QUICK_LTO": "thin"}
        cases = [(("build", "--release"), {}, 78), (("test", "-r"), {}, 78), (("bench",), {}, 78),
                 (("run", "--profile", "traced"), {}, 78), (("build", "--profile=traced"), {}, 78),
                 (("shipped",), {}, 78), (("build", "--profile", "quick"), thin, 78),
                 (("build",), {}, 0), (("test",), {}, 0), (("build", "--profile", "quick"), {}, 0),
                 (("check", "--release"), {}, 0), (("run", "--", "--release"), {}, 0),
                 (("build", "--profile", "traced"), off, 0)]
        for args, env, status in cases:
            with self.subTest(args=args, env=env):
                self.marker.unlink(missing_ok=True)
                build = self.start(*args, **env)
                _, stderr = build.communicate(timeout=10)
                self.assertEqual(build.returncode, status, stderr)
                self.assertEqual(self.marker.exists(), status == 0)
                self.assertEqual("release.yml" in stderr, status == 78)


if __name__ == "__main__":
    unittest.main()
