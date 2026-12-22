#!/usr/bin/env python3
"""What keeps a build from taking this machine down; scripts/serial-cargo runs both parts.

    scripts/build_guard.py profile <cargo arguments>   refuse whole-program LTO, before the queue;
        scripts/package-macos.sh, which builds outside it, asks this too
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
EX_OSERR = 71  # the build's memory or the machine's swap could not be read
EX_UNAVAILABLE = 69  # the build went over the memory limit
EX_CONFIG = 78  # its profile runs whole-program LTO

# Operator choice, for the build's footprint and the machine's swap in use together, on 16 GB of RAM. In
# the restart it guards against, one rustc held 7.5 GB in compressed pages alone and about 16 GB of swap
# files existed at the first low-swap kill (READ 2026-12-22, the kernel log: 7123 MiB), so this sum stood
# at up to 23.6 GB, 9.6 GB above the limit (DERIVED; up to, as not every swap file need be full). What
# exactly makes the kernel fail is not known.
# Peaks, build alone and with swap (MEASURED 2026-12-22, one build at a time): cold CI clippy 5.2 GB alone;
# `edit` lib tests with an incremental session 6.1 and 8.9, another over 6.9 and 11.2; dev binaries without
# one 9.2 and 12.2. No run of the `edit` lib tests without one finished: ended at 10.8 and 14.0 here, and
# under an 11 GB limit at 7.2 to 7.5 alone with `-j 2`, `-j 1`, 16 codegen units, or `-j 2` without line
# tables. One rustc holds it, over 5 GB of it in the front end, before LLVM starts, where none of those
# settings reaches.
# OVERMATCH_BUILD_MEMORY_MB, the operator's lever, sets another.
LIMIT_MB = 14000
# Resolution: the time a build can grow unseen. That rustc reached 7.5 GB in 106 s, 0.04 GB a poll
# on average (DERIVED); a poll of 41 processes, swap included, takes 0.35 ms (MEASURED 2026-12-22).
POLL_S = 0.5

# cargo's commands that generate code, with their short forms, and cargo-mutants, which runs `test`.
# `check`, `clippy` and `doc` run no LTO.
CODEGEN = {"build", "b", "run", "r", "test", "t", "bench", "rustc", "mutants"}
NO_CODEGEN = {"check", "c", "clippy", "doc", "d", "fmt", "tree", "metadata", "fetch", "update", "clean",
              "locate-project", "sweep", "help", "version"}
BUILT_IN_PARENT = {"test": "dev", "bench": "release"}
NO_WHOLE_PROGRAM_LTO = {None, False, "false", "off", "n", "no"}

STOPS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT)

libproc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
libc = ctypes.CDLL(None, use_errno=True)


def failed(call: str) -> OSError:
    """The error errno names; its class tells an ended process (ProcessLookupError) from the rest."""
    number = ctypes.get_errno()
    return OSError(number, f"{call}: {os.strerror(number)}")


def children(pid: int) -> list[int]:
    size = 256
    while True:
        pids = (ctypes.c_int * size)()
        ctypes.set_errno(0)
        count = libproc.proc_listchildpids(pid, pids, ctypes.sizeof(pids))
        if count <= 0 and ctypes.get_errno():
            raise failed(f"proc_listchildpids({pid})")
        if count < size:
            return pids[:count]
        size *= 2


def usage(pid: int) -> tuple[int, int]:
    """`ri_phys_footprint`, in bytes, and `ri_proc_start_abstime` of <sys/resource.h>'s rusage_info_v0."""
    info = (ctypes.c_uint64 * 12)()
    if libproc.proc_pid_rusage(pid, 0, info) != 0:
        raise failed(f"proc_pid_rusage({pid})")
    return info[9], info[10]


def swap_in_use() -> int:
    """`xsu_used` of <sys/sysctl.h>'s xsw_usage, in bytes."""
    swap = (ctypes.c_uint64 * 4)()
    size = ctypes.c_size_t(ctypes.sizeof(swap))
    if libc.sysctlbyname(b"vm.swapusage", swap, ctypes.byref(size), None, 0) != 0:
        raise failed("sysctlbyname(vm.swapusage)")
    return swap[2]


def name(pid: int) -> str:
    text = ctypes.create_string_buffer(64)
    return text.value.decode(errors="replace") if libproc.proc_name(pid, text, len(text)) > 0 else str(pid)


class Tree:
    """Every process the build started that still runs. One whose parent ended is no longer listed under
    it, so each is kept once seen, by pid and start time: a pid alone may since be a stranger's. One that
    starts and loses its parent between two scans is missed."""

    def __init__(self, root: int):
        self.started = {root: usage(root)[1]}
        self.unreadable = None  # the last scan's first error other than an ended process

    def scan(self) -> dict[int, int]:
        """The footprint of each, in bytes; 0 for one it cannot read, which `unreadable` then names."""
        self.unreadable = None
        sizes = {}
        found = [(pid, False) for pid in self.started]
        for pid, listed in found:
            if pid in sizes:
                continue
            try:
                size, start = usage(pid)
                if not listed and self.started[pid] != start:
                    raise ProcessLookupError
                self.started[pid] = start
            except ProcessLookupError:
                self.started.pop(pid, None)
                continue
            except OSError as error:
                self.unreadable = self.unreadable or error
                if not listed:
                    continue  # it may be a stranger by now; its parent's listing would say
                size = 0
            sizes[pid] = size
            try:
                found.extend((child, True) for child in children(pid))
            except OSError as error:
                self.unreadable = self.unreadable or error
        return sizes


def signal_all(pids, number: int) -> None:
    for pid in pids:
        try:
            os.kill(pid, number)
        except (ProcessLookupError, PermissionError):
            pass  # ended, or another user's, which this user cannot end


def ignore_stops() -> None:
    for number in STOPS:
        signal.signal(number, signal.SIG_IGN)


def end(cargo: subprocess.Popen, tree: Tree) -> None:
    """Kills the whole tree. Stopped first: a stopped process starts no child the kill would miss, and
    its own stay listed under it. No signal interrupts this."""
    ignore_stops()
    stopped = set()
    while new := set(tree.scan()) - stopped:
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
    try:
        swap_in_use()
    except OSError as error:
        print(f"serial-cargo: {error}; cargo did not start", file=sys.stderr)
        return EX_OSERR

    def interrupted(number, _frame):
        ignore_stops()
        raise SystemExit(128 + number)

    # Cargo never outlives a watcher asked to stop; what the caller ignores (`nohup`) stays ignored.
    # SIGKILL cannot be handled: a watcher killed by it leaves its build running unwatched, an
    # accepted gap.
    for number in STOPS:
        if signal.getsignal(number) != signal.SIG_IGN:
            signal.signal(number, interrupted)
    peak = peak_sum = 0
    # Blocked until the `try` that ends cargo is entered; cargo itself starts with the caller's mask.
    mask = signal.pthread_sigmask(signal.SIG_BLOCK, STOPS)
    cargo = subprocess.Popen(["cargo", *args],
                             preexec_fn=lambda: signal.pthread_sigmask(signal.SIG_SETMASK, mask))
    tree = Tree(cargo.pid)
    try:
        signal.pthread_sigmask(signal.SIG_SETMASK, mask)
        while cargo.poll() is None:
            sizes = tree.scan()
            try:
                if tree.unreadable:
                    raise tree.unreadable
                swap = swap_in_use()
            except OSError as error:
                end(cargo, tree)
                print(f"serial-cargo: ended this build: its memory could not be read ({error})", file=sys.stderr)
                return EX_OSERR
            held = sum(sizes.values())
            peak, peak_sum = max(peak, held), max(peak_sum, held + swap)
            if held + swap > limit:
                largest = max(sizes, key=sizes.get)
                largest_name = name(largest)
                end(cargo, tree)
                print(f"serial-cargo: ended this build before the machine ran out of memory: its {len(sizes)} "
                      f"processes held {held / 1e9:.1f} GB, compressed memory included, with {swap / 1e9:.1f} GB of "
                      f"swap in use, together over the {limit / 1e9:g} GB limit; the largest, {largest_name}, held "
                      f"{sizes[largest] / 1e9:.1f} GB. If swap is the larger part, quit other programs or restart "
                      "the Mac; else build fewer targets at once.", file=sys.stderr)
                return EX_UNAVAILABLE
            try:
                cargo.wait(POLL_S)
            except subprocess.TimeoutExpired:
                pass
    finally:
        if cargo.returncode != 0:  # still running, or ended without waiting for its own
            end(cargo, tree)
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


class Unclassified(Exception):
    """Cargo arguments whose profile this parser cannot tell; the text names the one it stopped at."""


def value_of(args: list[str], option: str) -> str | None:
    """The value of a long option, given as `--option value` or `--option=value`."""
    for i, arg in enumerate(args):
        if arg.startswith(option + "="):
            return arg.split("=", 1)[1]
        if arg == option:
            if i + 1 == len(args):
                raise Unclassified(f"`{arg}` without a value")
            return args[i + 1]
    return None


def command_at(args: list[str]) -> int | None:
    """Where the command stands, after a toolchain and cargo's own options; None without one."""
    i = 1 if args and args[0].startswith("+") else 0
    while i < len(args) and args[i].startswith("-"):
        if args[i] in ("--color", "--manifest-path"):
            i += 1
        elif not re.fullmatch(r"-[vqVh]+|--(verbose|quiet|version|help|list|locked|offline|frozen|(color|manifest-path)=.*)",
                              args[i]):
            raise Unclassified(f"`{args[i]}` before the command")
        i += 1
    return i if i < len(args) else None


def chosen_profile(args: list[str], aliases: dict) -> str | None:
    """The profile a code-generating cargo command builds, its alias expanded; None for a command that
    generates none. It refuses what it cannot classify rather than follow cargo's whole grammar."""
    at = command_at(args)
    if at is None:
        return None
    if args[at] in aliases:
        alias = aliases[args[at]]
        args = [*args[:at], *(alias.split() if isinstance(alias, str) else alias), *args[at + 1:]]
        at = command_at(args)
    if args[at] in NO_CODEGEN:
        return None
    if args[at] not in CODEGEN:
        raise Unclassified(f"the command `{args[at]}`")
    if value_of(args, "--config") is not None:
        raise Unclassified("`--config`, which can set a profile")
    # A cluster of short options, up to the first that takes a value: -F, -j, -p or -Z.
    clusters = [re.match(r"-([a-zA-Z]*?)([FjpZ].*)?$", arg) for arg in args if re.match(r"-[^-]", arg)]
    for cluster in clusters:
        if cluster is None or set(cluster[1]) - set("hqrv"):
            raise Unclassified("a short option")
    if "--release" in args or any("r" in cluster[1] for cluster in clusters):
        return "release"
    return value_of(args, "--profile") or ("bench" if args[at] == "bench" else "dev")


def refuse_lto(args: list[str]) -> int:
    args = args[:args.index("--")] if "--" in args else args
    try:
        manifest_path = value_of(args, "--manifest-path")
        located = subprocess.run(["cargo", "locate-project", "--workspace", "--message-format", "plain",
                                  *(["--manifest-path", manifest_path] if manifest_path else [])],
                                 capture_output=True, text=True)
        if located.returncode != 0:
            return 0  # no project here to read a profile from: cargo names that itself
        manifest = Path(located.stdout.strip())
        config = manifest.parent / ".cargo/config.toml"
        aliases = tomllib.loads(config.read_text()).get("alias", {}) if config.exists() else {}
        profile = chosen_profile(args, aliases)
    except Unclassified as unclassified:
        print(f"serial-cargo: refused: cannot tell which profile this builds from {unclassified}. Write the "
              "command first, then its options, and name the profile with `--profile`. cargo did not start",
              file=sys.stderr)
        return EX_CONFIG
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


def main() -> int:
    return {"profile": refuse_lto, "watch": watch}[sys.argv[1]](sys.argv[2:])


if __name__ == "__main__":
    sys.exit(main())
