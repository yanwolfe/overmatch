#!/usr/bin/env python3
"""What keeps a build from taking this machine down; scripts/serial-cargo runs both parts.

    scripts/build_guard.py profile <cargo arguments>   refuse whole-program LTO, before the queue; the
        packaging scripts, which build outside it, ask this too
    scripts/build_guard.py watch <cargo arguments>     run cargo within LIMIT_MB; its status is cargo's

`watch` sums the physical footprint of cargo and all its descendants every POLL_S. The footprint
counts compressed and swapped-out pages, which resident size leaves out, and which are where a
runaway rustc's memory goes once RAM is full. To that it adds the machine's swap in use, since the
same build that fits on a fresh machine exhausts one already deep in swap. A build's own swapped pages
count twice, which errs toward ending it. Over the limit it ends that tree, and nothing else. To file
descriptor 3, for the queue log, it writes the peaks of the tree and of the sum, tab-separated, in MB
(10**6 bytes). macOS only, like serial-cargo.
"""

import ctypes
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time
import tomllib

EX_USAGE = 64
EX_OSERR = 71  # the machine's swap could not be read
EX_UNAVAILABLE = 69  # the build went over the memory limit
EX_CONFIG = 78  # its profile runs whole-program LTO

# Operator choice, for the build's footprint and the machine's swap in use together, on 16 GB of RAM: 3 GB
# under the 17 GB (DERIVED: one rustc's 7.1 GB and about 10 GB of swap, READ 2026-12-22, the system log)
# at which this machine exhausted its swap and had to be restarted.
# Peaks, build alone and with swap (MEASURED 2026-12-22, one build at a time): cold CI clippy 5.2 GB alone;
# `edit` lib tests with an incremental session 6.1 and 8.9; dev binaries without one 9.2 and 12.2. The
# `edit` lib tests without one do not fit: ended at 10.8 with 3.2 of swap.
# OVERMATCH_BUILD_MEMORY_MB sets another; test_build_lock.py uses it.
LIMIT_MB = 14000
# Operator choice, UNMEASURED: cargo's parallel jobs, which through its jobserver also cap the codegen
# threads inside each rustc; meant to bring the `edit` lib tests without a session under the limit.
# Neither the peak nor the added time at this value is known. `-j` or CARGO_BUILD_JOBS overrides it.
JOBS = 4
# Resolution: the time a build can grow unseen. That rustc reached 7.1 GB in 106 s, 0.03 GB a poll
# on average (DERIVED); a poll costs about 9 us a process (MEASURED 2026-12-22).
POLL_S = 0.5

# cargo's commands that generate code, with their short forms; `check`, `clippy` and `doc` run no LTO.
CODEGEN = {"build", "b", "run", "r", "test", "t", "bench", "rustc"}
BUILT_IN_PARENT = {"test": "dev", "bench": "release"}
NO_WHOLE_PROGRAM_LTO = {None, False, "false", "off", "n", "no"}

libproc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)


def children(pid: int) -> list[int]:
    size = 256
    while True:
        pids = (ctypes.c_int * size)()
        count = libproc.proc_listchildpids(pid, pids, ctypes.sizeof(pids))
        if count < size:
            return pids[:max(count, 0)]
        size *= 2


def tree(root: int) -> list[int]:
    found = [root]
    for pid in found:
        found.extend(children(pid))
    return found


def footprint(pid: int) -> int:
    """`ri_phys_footprint` of <sys/resource.h>'s rusage_info_v0, in bytes; 0 for a process that ended."""
    info = (ctypes.c_uint64 * 12)()
    return info[9] if libproc.proc_pid_rusage(pid, 0, info) == 0 else 0


def swap_in_use() -> int:
    read = subprocess.run(["sysctl", "-n", "vm.swapusage"], capture_output=True, text=True)
    used = re.search(r"used = ([0-9.]+)M", read.stdout)
    if used is None:
        raise OSError(f"`sysctl -n vm.swapusage` exited {read.returncode} and printed {read.stdout!r}")
    return int(float(used[1]) * 2**20)


def signal_all(pids, number: int) -> None:
    for pid in pids:
        try:
            os.kill(pid, number)
        except ProcessLookupError:
            pass


def end(cargo: subprocess.Popen) -> None:
    """Kills cargo's whole tree. Stopped first: a stopped process starts no child the kill would miss,
    and its own stay listed under it."""
    stopped = set()
    while new := set(tree(cargo.pid)) - stopped:
        signal_all(new, signal.SIGSTOP)
        stopped |= new
    signal_all(stopped, signal.SIGKILL)
    cargo.wait()


def watch(args: list[str]) -> int:
    setting = os.environ.get("OVERMATCH_BUILD_MEMORY_MB", str(LIMIT_MB))
    if not (setting.isascii() and setting.isdigit() and int(setting) > 0):
        print("serial-cargo: OVERMATCH_BUILD_MEMORY_MB must be a positive integer in MB; unset it for "
              "the default; cargo did not start", file=sys.stderr)
        return EX_USAGE
    limit = int(setting) * 10**6

    def interrupted(number, _frame):
        raise SystemExit(128 + number)

    # Cargo never outlives a watcher asked to stop; what the caller ignores (`nohup`) stays ignored.
    # SIGKILL cannot be handled: a watcher killed by it leaves its build running unwatched, an
    # accepted gap.
    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        if signal.getsignal(number) != signal.SIG_IGN:
            signal.signal(number, interrupted)
    try:
        swap_in_use()
    except OSError as error:
        print(f"serial-cargo: {error}; cargo did not start", file=sys.stderr)
        return EX_OSERR
    peak = peak_sum = 0
    cargo = subprocess.Popen(["cargo", *args], env={"CARGO_BUILD_JOBS": str(JOBS), **os.environ})
    try:
        while cargo.poll() is None:
            sizes = {pid: footprint(pid) for pid in tree(cargo.pid)}
            held, swap = sum(sizes.values()), swap_in_use()
            peak, peak_sum = max(peak, held), max(peak_sum, held + swap)
            if held + swap > limit:
                largest = max(sizes, key=sizes.get)
                name = subprocess.run(["ps", "-o", "comm=", "-p", str(largest)], capture_output=True, text=True)
                end(cargo)
                print(f"serial-cargo: ended this build before the machine ran out of memory: its {len(sizes)} "
                      f"processes held {held / 1e9:.1f} GB, compressed memory included, with {swap / 1e9:.1f} GB of "
                      f"swap in use, together over the {limit / 1e9:g} GB limit; the largest, "
                      f"{Path(name.stdout.strip()).name or largest}, held {sizes[largest] / 1e9:.1f} GB. If swap is "
                      "the larger part, quit other programs or restart the Mac; else build fewer targets at once.",
                      file=sys.stderr)
                return EX_UNAVAILABLE
            try:
                cargo.wait(POLL_S)
            except subprocess.TimeoutExpired:
                pass
    finally:
        if cargo.returncode is None:
            end(cargo)
        os.write(3, f"{peak // 10**6}\t{peak_sum // 10**6}".encode())
    return cargo.returncode if cargo.returncode >= 0 else 128 - cargo.returncode


def lto(name: str, profiles: dict):
    """The `lto` in force for a profile: its environment override, its own setting, else its parent's."""
    seen = set()
    while name is not None and name not in seen:
        seen.add(name)
        settings = profiles.get(name, {})
        override = os.environ.get(f"CARGO_PROFILE_{name.upper().replace('-', '_')}_LTO")
        if override is not None:
            return override
        if "lto" in settings:
            return settings["lto"]
        name = settings.get("inherits", BUILT_IN_PARENT.get(name))
    return None


def chosen_profile(args: list[str], aliases: dict) -> str | None:
    """The profile a code-generating cargo command builds, its alias expanded; None for any other."""
    args = args[:args.index("--")] if "--" in args else list(args)
    at = next((i for i, arg in enumerate(args) if not arg.startswith(("-", "+"))), None)
    if at is None:
        return None
    if args[at] in aliases:
        alias = aliases[args[at]]
        args[at:at + 1] = alias.split() if isinstance(alias, str) else alias
    if args[at] not in CODEGEN:
        return None
    for i, arg in enumerate(args):
        if arg in ("--release", "-r"):
            return "release"
        if arg.startswith("--profile="):
            return arg.split("=", 1)[1]
        if arg == "--profile" and i + 1 < len(args):
            return args[i + 1]
    return "bench" if args[at] == "bench" else "dev"


def refuse_lto(args: list[str]) -> int:
    located = subprocess.run(["cargo", "locate-project", "--workspace", "--message-format", "plain"],
                             capture_output=True, text=True)
    if located.returncode != 0:
        return 0  # no project here to read a profile from: cargo names that itself
    manifest = Path(located.stdout.strip())
    config = manifest.parent / ".cargo/config.toml"
    aliases = tomllib.loads(config.read_text()).get("alias", {}) if config.exists() else {}
    profile = chosen_profile(args, aliases)
    if profile is None:
        return 0
    setting = lto(profile, tomllib.loads(manifest.read_text()).get("profile", {}))
    if setting in NO_WHOLE_PROGRAM_LTO:
        return 0
    print(f"serial-cargo: refused: profile `{profile}` runs whole-program LTO (lto = {setting!r}), whose link "
          "step can exhaust this machine's memory. Build it hosted: `gh workflow run release.yml` (without a "
          "tag it publishes nothing). For optimized code here, use `--profile perf`. cargo did not start",
          file=sys.stderr)
    return EX_CONFIG


if __name__ == "__main__":
    sys.exit({"profile": refuse_lto, "watch": watch}[sys.argv[1]](sys.argv[2:]))
