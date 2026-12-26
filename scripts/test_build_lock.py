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
sys.path.insert(0, str(SCRIPTS))
import build_guard  # noqa: E402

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
# The production guard, its swap reading replaced by the fixture's file; one that holds no number fails.
GUARD = """#!{python}
import errno, sys
sys.path.insert(0, {scripts!r})
import build_guard

def swap_in_use():
    text = open({swap!r}).read()
    if not text.strip().isdigit():
        raise OSError(errno.EIO, "swap unread")
    return int(text) * 2**20

build_guard.swap_in_use = swap_in_use
sys.exit(build_guard.main())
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
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.level = self.root / "level"
        self.reads = self.root / "reads"
        self.marker = self.root / "cargo-ran"
        self.log = self.root / ".cache/overmatch/cargo-queue.tsv"
        self.set_cargo(f'touch "{self.marker}"')
        self.stand_in("pgrep", "exit 1")
        self.swap = self.root / "swap"
        self.set_swap(0)
        guard = self.root / "build_guard.py"
        guard.write_text(GUARD.format(python=sys.executable, scripts=str(SCRIPTS.resolve()), swap=str(self.swap)))
        guard.chmod(0o755)
        # Answers only the kernel's pressure query, so a read of any other key fails the build.
        self.stand_in("sysctl", f'''[ "$*" = "-n kern.memorystatus_vm_pressure_level" ] || exit 2
level=$(cat "{self.level}")
echo >>"{self.reads}"
echo "$level"''')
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

    def set_cargo(self, body):
        """A stand-in that names the manifest it is given, else the fixture's, when asked for it, and
        otherwise runs `body`."""
        self.stand_in("cargo", f'[ "$1" = locate-project ] && {{ echo "${{6:-{self.root}/repo/Cargo.toml}}"; exit; }}\n{body}')

    def replace(self, path, text):
        """Replaces a file whole, so a concurrent read never sees it half written."""
        staged = self.root / "staged"
        staged.write_text(f"{text}\n")
        os.replace(staged, path)

    def set_level(self, level):
        self.replace(self.level, level)

    def set_swap(self, mib):
        self.replace(self.swap, mib)

    def read_count(self):
        return len(self.reads.read_text().splitlines()) if self.reads.exists() else 0

    def start(self, *args, **env):
        build = subprocess.Popen(
            [str(self.script), *(args or ("build",))], cwd=self.repo, env={**self.env, **env},
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, start_new_session=True,
        )
        self.addCleanup(self.stop, build)
        return build

    def finish(self, *args, **env):
        """The status and stderr of one build run to its end."""
        build = self.start(*args, **env)
        _, stderr = build.communicate(timeout=30)
        return build.returncode, stderr

    def stop(self, build):
        """Kills the whole session: a plain kill of the top process leaves the guard and
        its build running, and with them the lock.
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
                build = self.start()  # not `finish`: a wait shows as this timeout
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
                status, stderr = self.finish()
                self.assertEqual(status, 71, stderr)
                self.assertIn("`sysctl -n kern.memorystatus_vm_pressure_level`", stderr)
                self.assertFalse(self.marker.exists())
                self.assertFalse(self.log.exists())


class SerialCargoStdoutTests(SerialCargoFixture):
    def test_a_worktree_s_first_build_prints_only_what_cargo_prints(self):
        # Invariant: the queue adds nothing to cargo's stdout, the warm-up of a new worktree included: the
        # asset door takes the canon file from it. Mutant killed: the warm-up's report left on stdout.
        tree = self.root / "tree"
        for command in (["add", "Cargo.toml"], ["commit", "-qm", "fixture"], ["worktree", "add", "-q", str(tree)]):
            subprocess.run(["git", "-c", "user.name=f", "-c", "user.email=f", *command], cwd=self.repo,
                           env=self.env, check=True)
        warm = self.root / "disk/warm-target.sh"
        warm.parent.mkdir()
        warm.write_text("#!/bin/sh\necho warmed\n")
        warm.chmod(0o755)
        self.set_level(1)
        self.set_cargo("echo built")
        build = subprocess.run([str(self.script), "build"], cwd=tree, env=self.env, capture_output=True,
                               text=True, timeout=30)
        self.assertEqual((build.returncode, build.stdout), (0, "built\n"), build.stderr)
        self.assertIn("warmed", build.stderr)


class SerialCargoHostedTests(SerialCargoFixture):
    def test_off_the_mac_cargo_starts_at_once_with_the_same_arguments(self):
        # Invariant: a script that compiles through the queue also runs on a hosted Linux runner, which
        # has no lockf and no memory pressure to read, and builds the same profile there. The asset
        # check relies on it. Mutants killed: the queue entered on Linux (the pressure is read); the
        # `test` profile chosen only on the Mac (the arguments differ); cargo's status lost.
        self.stand_in("uname", "echo Linux")
        self.set_cargo(f'echo "$@" >"{self.marker}"; exit 3')
        status, stderr = self.finish("test", "--lib")
        self.assertEqual((status, stderr), (3, ""))
        self.assertEqual(self.marker.read_text(), "test --profile edit --lib\n")
        self.assertEqual(self.read_count(), 0)
        self.assertFalse(self.log.exists(), "the queue logged a build it did not hold")


class SerialCargoMemoryTests(SerialCargoFixture):
    # Fixture numbers: each process of a fake build holds HELD_MB of incompressible memory.
    HELD_MB = 60

    def setUp(self):
        super().setUp()
        # Long enough for the guard to look at a steady build several times.
        self.steady_s = 4 * build_guard.POLL_S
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
        status, stderr = self.finish(OVERMATCH_BUILD_MEMORY_MB=str(int(2.5 * self.HELD_MB)))
        self.assertEqual(status, 69, stderr)
        self.assertIn("over the 0.15 GB limit", stderr)
        self.assert_gone([pid for pid in self.recorded(2) if pid != bystander.pid])
        self.assertIsNone(bystander.poll(), "a process outside the build was ended")

    def test_a_build_under_the_limit_keeps_its_status_and_output_and_logs_both_peaks(self):
        # Invariant: the watch is invisible to a build that fits, and the log holds the tree's peak and
        # then its peak with swap: the operator sets the limit from them. Mutants killed: cargo's status
        # or stdout swallowed; the peak of one process logged; either peak in the other's column.
        swap_mib = 1000
        self.set_swap(swap_mib)
        self.set_cargo(f"echo built; {self.hold(self.hold())} & "
                       f"until [ $(wc -l <{self.pids}) -eq 2 ]; do sleep 0.1; done 2>/dev/null; "
                       f"sleep {self.steady_s}; kill $(cat {self.pids}); exit 101")
        out = self.root / "out"
        with out.open("w") as stdout:
            build = subprocess.run([str(self.script), "build"], cwd=self.repo, env=self.env, stdout=stdout,
                                   stderr=subprocess.PIPE, text=True, timeout=30)
        self.assertEqual((build.returncode, out.read_text()), (101, "built\n"), build.stderr)
        tree, with_swap = map(int, self.log.read_text().split("\t")[7:])
        self.assertGreaterEqual(tree, 2 * self.HELD_MB)
        self.assertLess(tree, swap_mib)
        self.assertAlmostEqual(with_swap - tree, swap_mib * 2**20 / 10**6, delta=1)

    def test_clean_file_pages_do_not_count(self):
        # Invariant: only memory the machine cannot take back counts, so a build that maps large
        # libraries is not ended for them. Mutant killed: resident size summed.
        library = self.root / "library"
        library.write_bytes(bytes(10 * self.HELD_MB * 10**6))
        body = (f"import mmap, time; f = open({str(library)!r}, 'rb'); "
                "m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ); "
                f"sum(m[i] for i in range(0, len(m), 4096)); time.sleep({self.steady_s})")
        self.set_cargo(f"exec {shlex.quote(sys.executable)} -c {shlex.quote(body)}")
        status, stderr = self.finish(OVERMATCH_BUILD_MEMORY_MB=str(5 * self.HELD_MB))
        self.assertEqual(status, 0, stderr)

    def test_a_cargo_ended_by_a_signal_reports_the_shell_s_status(self):
        # Invariant: a caller reads a killed cargo as a shell would report it, never as a success or an
        # out-of-range status, and cargo starts with none of the watcher's signals blocked. Mutants
        # killed: Popen's negative return code passed on; the blocked mask inherited.
        for number in (signal.SIGKILL, signal.SIGTERM):
            with self.subTest(signal=number.name):
                self.set_cargo(f"kill -{int(number)} $$")
                status, stderr = self.finish()
                self.assertEqual(status, 128 + number, stderr)

    def test_a_process_that_lost_its_parent_still_counts_and_ends_with_the_build(self):
        # Invariant: the limit covers all a build started, whoever its parent is now, and nothing of a
        # failed build runs on. Mutants killed: the tree listed from cargo down only; survivors left
        # when cargo itself dies.
        orphan = shlex.quote(f"{self.hold()} & sleep {self.steady_s}")
        self.set_cargo(f"/bin/sh -c {orphan}; {self.hold()}")
        status, stderr = self.finish(OVERMATCH_BUILD_MEMORY_MB=str(int(1.7 * self.HELD_MB)))
        self.assertEqual(status, 69, stderr)
        self.assert_gone(self.recorded(2))
        self.pids.unlink()
        self.set_cargo(f"{self.hold()} &\nsleep {self.steady_s}; kill -KILL $$")
        status, stderr = self.finish()
        self.assertEqual(status, 137, stderr)
        self.assert_gone(self.recorded(1))

    def test_the_lock_outlives_the_queue_s_top_process_while_its_build_runs(self):
        # Invariant: one build at a time, which the limit relies on: each guard counts its own tree alone.
        # Mutants killed: the lock held by a process above the build; the lock passed on to cargo, whose
        # leftovers would then hold the queue.
        self.set_cargo(self.hold(self.hold()))
        first = self.start()
        pids = self.recorded(2)
        first.kill()
        first.wait()
        self.set_cargo(f'touch "{self.marker}"')
        second = self.start()
        time.sleep(self.steady_s)
        self.assertFalse(self.marker.exists(), "a second build ran beside the first")
        holders = subprocess.run(["/usr/sbin/lsof", "-t", str(self.root / "build.lock")], capture_output=True, text=True)
        self.assertFalse({str(pid) for pid in pids} & set(holders.stdout.split()), "cargo holds the lock")
        for pid in pids:
            os.kill(pid, signal.SIGKILL)
        _, stderr = second.communicate(timeout=30)
        self.assertEqual(second.returncode, 0, stderr)
        self.assertTrue(self.marker.exists())

    def test_a_stranger_on_a_reused_pid_is_not_the_build_s(self):
        # Invariant: only what the build started is ever ended. Mutant killed: a seen pid trusted
        # without its start time.
        stranger = subprocess.Popen(["/bin/sleep", "60"])
        self.addCleanup(stranger.wait)
        self.addCleanup(stranger.kill)
        tree = build_guard.Tree(stranger.pid)
        self.assertIn(stranger.pid, tree.scan())
        tree.started[stranger.pid] -= 1
        self.assertEqual(tree.scan(), {})

    def test_a_build_whose_memory_cannot_be_read_is_ended(self):
        # Invariant: nothing runs on a figure nobody read. `top` is setuid root, so the kernel refuses
        # its footprint. Mutants killed: an unreadable process counted as 0; a swap read that fails
        # during the build left to a traceback, its tree running.
        self.set_cargo(f"/usr/bin/top -l 0 -s 60 >/dev/null & echo $! >{self.pids}; wait")
        status, stderr = self.finish()
        self.assertEqual(status, 71, stderr)
        self.assertIn("could not be read", stderr)
        self.assert_gone(self.recorded(1))
        self.pids.unlink()
        self.set_cargo(self.hold(self.hold()))
        build = self.start()
        pids = self.recorded(2)
        self.set_swap("unread")
        _, stderr = build.communicate(timeout=30)
        self.assertEqual(build.returncode, 71, stderr)
        self.assertIn("swap unread", stderr)
        self.assert_gone(pids)

    def test_the_swap_reading_is_the_kernel_s_used_figure(self):
        # Mutant killed: another field of the kernel's struct, or its unit, taken for the used bytes.
        def told():
            text = subprocess.run(["/usr/sbin/sysctl", "-n", "vm.swapusage"], capture_output=True, text=True,
                                  env={"LC_ALL": "C"}, check=True).stdout
            return float(re.search(r"used = ([\d.]+)M", text)[1]) * 2**20
        before, read, after = told(), build_guard.swap_in_use(), told()
        slack = 64 * 2**20  # fixture: what other programs may move between the reads
        self.assertTrue(min(before, after) - slack <= read <= max(before, after) + slack, (before, read, after))

    def test_swap_in_use_counts_toward_the_limit_and_an_unread_swap_starts_no_cargo(self):
        # Invariant: a build that fits alone is ended on a machine already deep in swap, the state that
        # forced the restart, and so is one whose swap fills while it runs. Mutants killed: swap left out
        # of the sum; swap read once, before cargo; a failed read taken as none.
        self.set_cargo(self.hold())
        build = self.start(OVERMATCH_BUILD_MEMORY_MB=str(5 * self.HELD_MB))
        self.recorded(1)
        time.sleep(self.steady_s)
        self.assertIsNone(build.poll(), "ended while it fitted")
        self.set_swap(10 * self.HELD_MB)
        _, stderr = build.communicate(timeout=30)
        self.assertEqual(build.returncode, 69, stderr)
        self.assertIn("0.6 GB of swap in use", stderr)
        self.log.unlink()
        self.set_cargo(f'touch "{self.marker}"')
        self.set_swap("unread")
        status, stderr = self.finish()
        self.assertEqual(status, 71, stderr)
        self.assertIn("swap unread", stderr)
        self.assertFalse(self.marker.exists())

    def test_a_watcher_asked_to_stop_takes_its_build_with_it(self):
        # Invariant: no build runs on unwatched, and `nohup`, whose caller ignores SIGHUP, still outlives
        # its terminal. Mutants killed: any one of the four signals unhandled; an ignored one
        # handled; the ending open to a second signal; cargo started with the signals unblocked.
        for number in build_guard.STOPS:  # whatever this suite's own caller ignores
            self.addCleanup(signal.signal, number, signal.signal(number, signal.SIG_DFL))
        watcher = self.root / "watcher"
        self.set_cargo(f'echo "$PPID" >"{watcher}"; {self.hold(self.hold())}')
        for number in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP, signal.SIGQUIT):
            with self.subTest(signal=number.name):
                self.pids.unlink(missing_ok=True)
                self.start()
                pids = self.recorded(2)
                os.kill(int(watcher.read_text()), number)
                self.assert_gone(pids)
        with self.subTest("a burst"):
            # A second signal must not interrupt the ending the first began.
            for _ in range(5):
                self.pids.unlink(missing_ok=True)
                self.start()
                pids = self.recorded(2)
                deadline = time.monotonic() + 0.1
                with contextlib.suppress(ProcessLookupError):
                    while time.monotonic() < deadline:
                        for number in build_guard.STOPS:
                            os.kill(int(watcher.read_text()), number)
                self.assert_gone(pids)
        with self.subTest("a signal between cargo's start and the watch"):
            guard = self.root / "build_guard.py"
            shipped = guard.read_text()
            # Widens that gap, which is microseconds, by half a second.
            guard.write_text(shipped.replace("sys.exit(", """import time
tree = build_guard.Tree
build_guard.Tree = lambda root: (time.sleep(0.5), tree(root))[1]
sys.exit("""))
            self.pids.unlink(missing_ok=True)
            self.set_cargo(f'echo $$ >"{self.pids}"; kill -TERM "$PPID"; exec sleep 60')
            status, stderr = self.finish()
            self.assertEqual(status, 143, stderr)
            self.assert_gone(self.recorded(1))
            guard.write_text(shipped)
            self.set_cargo(f'echo "$PPID" >"{watcher}"; {self.hold(self.hold())}')
        with self.subTest("ignored SIGHUP"):
            self.pids.unlink(missing_ok=True)
            handler = signal.signal(signal.SIGHUP, signal.SIG_IGN)  # what the build inherits
            try:
                build = self.start()
            finally:
                signal.signal(signal.SIGHUP, handler)
            pids = self.recorded(2)
            os.kill(int(watcher.read_text()), signal.SIGHUP)
            time.sleep(self.steady_s)
            self.assertIsNone(build.poll(), "an ignored SIGHUP ended the build")
            os.kill(int(watcher.read_text()), signal.SIGTERM)
            self.assert_gone(pids)

    def test_a_malformed_limit_names_the_setting_and_starts_no_cargo(self):
        for setting in ("", "0", "-1", "6 GB"):
            with self.subTest(setting=setting):
                status, stderr = self.finish(OVERMATCH_BUILD_MEMORY_MB=setting)
                self.assertEqual(status, 64, stderr)
                self.assertIn("OVERMATCH_BUILD_MEMORY_MB", stderr)
                self.assertFalse(self.marker.exists())


class SerialCargoLtoTests(SerialCargoFixture):
    def test_packaging_builds_a_release_on_a_hosted_runner_only(self):
        # Invariant: package-macos.sh, which builds outside the queue, reaches no release build on this
        # machine, while the release workflow's build and a local signing of its app still run. Mutants
        # killed: the refusal removed, applied on a runner, or applied to signing; a missing mode
        # taken as a build.
        (self.repo / "scripts").mkdir()
        for name in ("package-macos.sh", "build_guard.py", "default-api.sh"):
            shutil.copy(SCRIPTS / name, self.repo / "scripts")
        for tool in ("rustup", "security"):
            self.stand_in(tool, ":")
        # The stand-in stops the script at its build step, after recording it.
        self.set_cargo(f'touch "{self.marker}"; exit 3')
        # Signing gets as far as the identity this fixture lacks, exit 65.
        cases = [(["--build-only"], "", 78), (["--build-only"], "true", 3), (["--sign-only"], "", 65),
                 ([], "", 64), ([], "true", 64)]
        for mode, hosted, status in cases:
            with self.subTest(mode=mode, hosted=hosted):
                self.marker.unlink(missing_ok=True)
                env = {**self.env, "GITHUB_ACTIONS": hosted, "VERSION": "0.0.0", "SIGN_IDENTITY": ""}
                run = subprocess.run([str(self.repo / "scripts/package-macos.sh"), *mode], cwd=self.repo,
                                     env=env, capture_output=True, text=True, timeout=10)
                self.assertEqual(run.returncode, status, run.stderr)
                self.assertEqual(self.marker.exists(), status == 3)

    def test_a_build_is_refused_by_the_lto_its_profile_resolves_to(self):
        # Invariant: whole-program LTO never links here, whatever the profile is called and however it
        # is named; every other build, and a check that links nothing, runs. Mutants killed: a list of
        # profile names; inheritance, the alias or the environment override unread; `lto = false`
        # taken as unset; arguments after `--` read as cargo's; a command or its short form missing;
        # an option's value taken for the command; `-vr` or `--manifest-path` unread; what the parser
        # cannot classify let through.
        (self.repo / ".cargo").mkdir()
        (self.repo / ".cargo/config.toml").write_text('[alias]\nshipped = "run --release"\n')
        self.set_level(1)
        other = self.root / "other"
        other.mkdir()
        (other / "Cargo.toml").write_text('[profile.dev]\nlto = "fat"\n')
        off, thin = {"CARGO_PROFILE_RELEASE_LTO": "off"}, {"CARGO_PROFILE_QUICK_LTO": "thin"}
        cases = [(("build", "--release"), {}, 78), (("test", "-r"), {}, 78), (("bench",), {}, 78),
                 (("run", "--profile", "traced"), {}, 78), (("build", "--profile=traced"), {}, 78),
                 (("b", "--release"), {}, 78), (("r", "-r"), {}, 78), (("t", "--release"), {}, 78),
                 (("rustc", "--release"), {}, 78), (("--color", "always", "build", "--release"), {}, 78),
                 (("build", "-vr"), {}, 78), (("build", "-j", "2", "-pr"), {}, 0),
                 (("build", "--manifest-path", str(other / "Cargo.toml")), {}, 78),
                 (("mutants", "--profile", "edit", "--file", "x.rs"), {}, 0), (("mutants", "--release"), {}, 78),
                 (("nextest", "run"), {}, 78), (("build", "--config", "x.toml"), {}, 78),
                 (("-C", "elsewhere", "build"), {}, 78), (("shipped",), {}, 78), (("build", "--profile", "quick"), thin, 78),
                 (("build",), {}, 0), (("test",), {}, 0), (("b",), {}, 0), (("r",), {}, 0), (("t",), {}, 0),
                 (("rustc",), {}, 0), (("build", "--profile", "quick"), {}, 0),
                 (("check", "--release"), {}, 0), (("run", "--", "--release"), {}, 0),
                 (("build", "--profile", "traced"), off, 0)]
        for args, env, status in cases:
            with self.subTest(args=args, env=env):
                self.marker.unlink(missing_ok=True)
                ended, stderr = self.finish(*args, **env)
                self.assertEqual(ended, status, stderr)
                self.assertEqual(self.marker.exists(), status == 0)
                self.assertEqual("serial-cargo: refused:" in stderr, status == 78)


if __name__ == "__main__":
    unittest.main()
