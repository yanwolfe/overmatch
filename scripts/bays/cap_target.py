#!/usr/bin/env python3
"""Cap a released bay's target/ and the main checkout's; `release` runs it under the build lock.

    scripts/bays/cap_target.py <bay> --main <main checkout>
    scripts/bays/cap_target.py --foreign <checkout> [--delete]

Three steps, each bounding one way target/ grows, without evicting what the next lane reads; a
fourth way, a file a lane leaves in target/, `--foreign` names (lib.sh's invariant 5) and with
`--delete` deletes. `prune` and `reap_objects` find a profile at target/<profile> or
target/<triple>/<profile> (a `--target` build); the sweep's accounting finds each profile where
cargo-sweep does.

1. Incremental sessions (`prune`). Rust 1.98.0's persist/fs.rs (crate_path,
   find_source_directory_in_iter, lock_file_path) defines the layout and selects the newest
   finalized session:
   https://github.com/rust-lang/rust/blob/1.98.0/compiler/rustc_incremental/src/persist/fs.rs
   Recheck the layout when rust-toolchain.toml changes. Different crate hashes can serve
   different Cargo units; only budget pressure evicts those variants. No link is followed: one
   named `incremental` is refused, since its sessions would go wherever it points, and any other
   is passed over, such as the `<bin>.dSYM` link cargo puts beside a packed binary.
2. Compiler leftovers (`reap_objects`): `*.rcgu.o` in a deps/ folder, older than OBJECT_AGE_S.
   rustc leaves them when a build is killed mid-link, and keeps them under unpacked debug info,
   which no profile here uses; cargo fingerprints none of them, so every unit stays fresh.
3. Dependency artifacts (`sweep`), by cargo-sweep 0.8.0. Its `--maxsize` counts the length of
   every file under target/, hard links once per path, and evicts whole units from every folder
   under target/ that holds a `.fingerprint/`, at every depth tried (to three: a profile, a
   triple's, one in a lane's folder), and nothing else; it evicts first the unit whose newest
   fingerprint access time is oldest (MEASURED 2026-12-03, dry runs on fixtures). So it is given
   DEPENDENCY_CAP_GB plus what it cannot evict as its limit, and neither incremental sessions nor
   files kept in target/ cost a warm dependency. On this volume a read moves an access time only
   when it is before the file's modification time (MEASURED 2026-12-03: a warm `check` moved none;
   once armed, it moved those of 663 units), so every cap ends by arming each fingerprint file
   (`arm`). At the next cap, DERIVED from those two rules: the units no build has read since go
   first, oldest built first, then the rest, earliest first read since that cap first. No sweep
   after arming was run. The order reaches back one cap, and main is armed at every bay's
   release, so its window between two caps may hold no build of its own.

In a bay, that order would keep a rarer profile a lane built last over the hot set it read first,
so both caps evict every other profile folder's sessions and units before HOT_PROFILES': `prune`
sorts them first, and `sweep` first moves their fingerprints' access times DEMOTE_S back, which
`arm` then resets. cargo-sweep 0.8.0 orders a unit by its newest fingerprint access
(fingerprint.rs, `last_used_time` and `remove_older_until_fits`), so the demoted keep their own
order, all before the rest. The main checkout keeps the plain order: what its builds read last is
what it needs, and its target/ seeds every warm bay.

The bay builds only through scripts/serial-cargo, so the build lock alone excludes its builds, and a
failure there exits 1 before main is touched. The main checkout also builds outside the queue: it is
capped only when `pgrep` finds no rustc; a compile, or a `pgrep` that cannot say, leaves it for the
next release, and a failure there is reported without failing the run, so main's target/ never
holds a bay in the pool. The probe misses a compile that starts after it, while the cap runs, and
processes with another name (`clippy-driver`, `rustdoc`, a build script). For such a compile,
DERIVED: `prune` deletes its working incremental session and the sweep a unit it was about to read,
so it fails and a rerun rebuilds and is clean; `arm` can roll a fingerprint it just wrote back to
the modification time read before, costing one spurious rebuild. A game started from that target/
runs on: its open binary and libraries stay, and cargo-sweep leaves the binary cargo places beside
deps/ (MEASURED 2026-12-03, a dry run on a fixture). Past the cap it can lose, DERIVED, a packed
binary's dSYM in deps/, which a profiler attached later reads for lines.
"""

import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import time
import tomllib


SESSION = re.compile(r"s-([0-9a-z]+)-([0-9a-z]+)-([0-9a-z]+)")
LOCK = re.compile(r"s-[0-9a-z]+-[0-9a-z]+\.lock")
CRATE = re.compile(r"[A-Za-z0-9_]+-[0-9a-z]+")
GIB = 1024**3
# Operator choice: the profile folders a bay's hot set builds into, evicted after every other
# folder's (module doc): AGENTS.md's commit gates (CI clippy, the server's
# `check --no-default-features`) and a capture's game binaries build into debug/, every targeted
# test into edit/. Each was built into on 98% of bay-days in the queue log's last 30 days, the next,
# perf and release, on 23% and 21% (MEASURED 2026-12-22, 44 bay-days; build_guard.py has since refused
# release here).
HOT_PROFILES = frozenset({"debug", "edit"})
# Resolution: how far back `sweep` moves a rarer folder's fingerprint access times. 2**30 s, 34
# years, is more than any two builds in one target/ lie apart, so every demoted unit sorts before
# every hot one, and less than the 100 years cargo-sweep's `last_used_time` starts from, past which
# the demoted would tie and lose their own order.
DEMOTE_S = 2**30
# Operator choice: a bay's hot set keeps its incremental sessions whole. The four hot builds (CI
# clippy, the server check, the edit lib tests and the capture's dev binaries) left 9.80 GiB of
# them, and a tools-crate test, which builds into edit/ too, 2.09 GiB more (MEASURED 2026-12-22, one
# bay, accounted bytes; .agents/scratch/bay-target-cap-2026-12-22.md). The pool operator sets
# OVERMATCH_BAY_INCREMENTAL_GIB on release to change it.
DEFAULT_BUDGET_GIB = 12
# Resolution: a compile the probe misses, started in main after it, keeps its objects from codegen to
# link; a cold release build took 601 s (MEASURED 2026-10-24). The margin to an hour covers a slower
# compile, such as a profiling build's link with dsymutil.
OBJECT_AGE_S = 3600
# Operator choice: a bay's hot set keeps its dependency artifacts whole. The four hot builds left
# 7.97 GB of them, and a tools-crate test 1.10 GB more (MEASURED 2026-12-22, one bay, file lengths
# as cargo-sweep counts them; .agents/scratch/bay-target-cap-2026-12-22.md). Past 10 GB, rarer
# profiles' units go first, then the hot folders', each in the order of the module doc's step 3.
DEPENDENCY_CAP_GB = 10
# scripts/serial-cargo's test for a compile outside its queue: a command that is a path to rustc.
RUSTC = r"^[^ ]*rustc( |$)"


class CacheLayoutError(ValueError):
    """Refuse an unfamiliar layout before deleting any cache entries."""


class SweepFailed(Exception):
    """cargo-sweep refused or failed; its own words are the cause."""


def accounted_bytes(path: Path) -> int:
    """Conservative retention charge, not physical usage (APFS shares blocks).

    Count hard links once per tree. Charge at least the logical length and the
    allocated blocks, including directories; only df measures physical usage.
    """
    seen = set()
    total = 0
    pending = [path]
    while pending:
        entry = pending.pop()
        info = entry.lstat()
        if not (stat.S_ISREG(info.st_mode) or stat.S_ISDIR(info.st_mode)):
            raise CacheLayoutError(f"{entry}: expected a regular file or directory; inspect it before release")
        inode = (info.st_dev, info.st_ino)
        if inode not in seen:
            seen.add(inode)
            total += max(info.st_size, info.st_blocks * 512)
        if stat.S_ISDIR(info.st_mode):
            pending.extend(entry.iterdir())
    return total


@dataclass
class Variant:
    path: Path
    newest: Path
    lock: Path
    timestamp: int
    charge: int
    hot: bool


@dataclass
class Retained:
    variants: int
    charged_bytes: int


def prune(target: Path, budget_bytes: int, hot: frozenset[str]) -> Retained:
    if budget_bytes <= 0:
        raise ValueError("incremental budget must be positive")
    target_info = target.lstat()
    if stat.S_ISLNK(target_info.st_mode):
        raise CacheLayoutError(f"{target}: target must not be a symlink")
    if not stat.S_ISDIR(target_info.st_mode):
        raise CacheLayoutError(f"{target}: expected a target directory")

    roots = []
    for first in sorted(target.iterdir()):
        if not is_real_dir(first):
            continue
        for second in sorted(first.iterdir()):
            mode = second.lstat().st_mode
            if second.name == "incremental":
                roots.append(second)
            elif stat.S_ISDIR(mode):
                root = second / "incremental"
                try:
                    root.lstat()
                except FileNotFoundError:
                    # Most profile children are artifacts, not target triples.
                    continue
                roots.append(root)
    variants = []
    empty = []
    for root in roots:
        # Validate even entries that will be discarded before any mutation.
        accounted_bytes(root)
        hot_root = is_hot(target, root.parent, hot)
        for crate in sorted(root.iterdir()):
            if not crate.is_dir() or not CRATE.fullmatch(crate.name):
                raise CacheLayoutError(f"{crate}: unrecognized crate directory; inspect it before release")
            finalized = []
            for entry in crate.iterdir():
                session = SESSION.fullmatch(entry.name)
                if entry.is_dir() and session:
                    timestamp = int(session[1], 36)
                    lock = crate / (entry.name.rsplit("-", 1)[0] + ".lock")
                    # rustc discards sessions without their lock file; working
                    # sessions were never published and cannot seed a build.
                    if session[3] != "working" and lock.is_file():
                        finalized.append((timestamp, entry, lock))
                elif not (entry.is_file() and LOCK.fullmatch(entry.name)):
                    raise CacheLayoutError(f"{entry}: unrecognized session entry; recheck the pinned rustc layout")
            if not finalized:
                empty.append(crate)
                continue
            timestamp, newest, lock = max(finalized)
            info = crate.stat()
            charge = max(info.st_size, info.st_blocks * 512)
            charge += accounted_bytes(newest) + accounted_bytes(lock)
            variants.append(Variant(crate, newest, lock, timestamp, charge, hot_root))

    total = sum(variant.charge for variant in variants)
    evicted = set()
    for variant in sorted(variants, key=lambda v: (v.hot, v.timestamp, v.path)):
        if total <= budget_bytes:
            break
        evicted.add(variant.path)
        total -= variant.charge

    for crate in empty:
        shutil.rmtree(crate)
    for variant in variants:
        if variant.path in evicted:
            shutil.rmtree(variant.path)
        else:
            for entry in variant.path.iterdir():
                if entry not in (variant.newest, variant.lock):
                    if entry.is_dir():
                        shutil.rmtree(entry)
                    else:
                        entry.unlink()
    return Retained(len(variants) - len(evicted), total)


def is_real_dir(path: Path) -> bool:
    """A directory and not a link to one. A missing path is no directory: most of a profile's
    children have no deps/, and not every profile has build/."""
    try:
        return stat.S_ISDIR(path.lstat().st_mode)
    except FileNotFoundError:
        return False


def is_hot(target: Path, profile: Path, hot: frozenset[str]) -> bool:
    """Whether `profile` is a host profile folder `hot` names, whose units the caps evict last."""
    return profile.parent == target and profile.name in hot


def reap_objects(target: Path, now: float) -> int:
    """Step 2 of the module doc; returns how many objects went."""
    reaped = 0
    for first in target.iterdir():
        if not is_real_dir(first):
            continue
        for deps in (first / "deps", *(child / "deps" for child in first.iterdir() if is_real_dir(child))):
            if not is_real_dir(deps):
                continue
            for entry in deps.iterdir():
                if not entry.name.endswith(".rcgu.o"):
                    continue
                info = entry.lstat()
                if stat.S_ISREG(info.st_mode) and info.st_mtime < now - OBJECT_AGE_S:
                    entry.unlink()
                    reaped += 1
    return reaped


def refuse(error: OSError) -> None:
    raise error


def lengths(path: Path) -> int:
    """The length of every file under `path`, each path once: cargo-sweep's size of a target."""
    total = 0
    for root, _dirs, files in os.walk(path, onerror=refuse):
        for name in files:
            total += os.lstat(os.path.join(root, name)).st_size
    return total


# What cargo-sweep evicts of a profile: each unit's artifacts, build-script output and fingerprint.
PARTS = ("deps", "build", ".fingerprint")


def profiles(target: Path) -> list[Path]:
    """Every folder under target/ that holds a `.fingerprint/`, at any depth, never through a link:
    where cargo-sweep finds the units it evicts."""
    found = []
    for root, dirs, _files in os.walk(target, onerror=refuse):
        if is_real_dir(Path(root) / ".fingerprint"):
            found.append(Path(root))
            dirs[:] = [name for name in dirs if name not in (*PARTS, "incremental")]
    return found


def evictable(target: Path) -> int:
    """The length of what cargo-sweep can evict under target/."""
    return sum(lengths(profile / part) for profile in profiles(target) for part in PARTS
               if is_real_dir(profile / part))


def sweep(checkout: Path, cap: int, hot: frozenset[str]) -> tuple[int, int]:
    """Evict whole units, as ordered in the module doc, until they fit in `cap` bytes; returns their
    bytes before and after. With no `hot` folder, every unit is of one class and none is demoted."""
    target = checkout / "target"
    before = evictable(target)
    if before <= cap:
        return before, before
    for profile in profiles(target) if hot else ():
        if not is_hot(target, profile, hot):
            for path in fingerprint_files(profile):
                info = os.lstat(path)
                os.utime(path, ns=(info.st_atime_ns - DEMOTE_S * 10**9, info.st_mtime_ns), follow_symlinks=False)
    # cargo-sweep reads MB as 10**6 bytes (MEASURED 2026-12-03 against its size to remove).
    limit_mb = (lengths(target) - before + cap) // 10**6
    try:
        done = subprocess.run(["cargo", "sweep", "--maxsize", f"{limit_mb}MB", str(checkout)],
                              cwd=checkout, capture_output=True, text=True)
    except FileNotFoundError as error:
        raise SweepFailed(f"cargo is not on PATH ({error.strerror})") from error
    if done.returncode != 0:
        missing = "no such command" in done.stderr
        raise SweepFailed(f"`cargo sweep --maxsize {limit_mb}MB` exited {done.returncode}: "
                          f"{done.stderr.strip()[-400:]}"
                          + ("; install it: cargo install cargo-sweep" if missing else ""))
    return before, evictable(target)


def arm(target: Path) -> None:
    """Set each fingerprint file's access time before its modification time, which this volume
    needs before a read moves it (module doc). One second before is the offset the run that saw
    663 units' reads move used. The modification time, which cargo reads, is rewritten with the
    value read at `lstat`, so a fingerprint written in between is rolled back (module doc)."""
    for profile in profiles(target):
        for path in fingerprint_files(profile):
            info = os.lstat(path)
            os.utime(path, ns=(info.st_mtime_ns - 10**9, info.st_mtime_ns), follow_symlinks=False)


def fingerprint_files(profile: Path) -> list[str]:
    """Every regular file under the profile's `.fingerprint/`, never through a link."""
    found = []
    for root, _dirs, files in os.walk(profile / ".fingerprint", onerror=refuse):
        for name in files:
            path = os.path.join(root, name)
            if stat.S_ISREG(os.lstat(path).st_mode):
                found.append(path)
    return found


# What cargo 1.98 itself writes at target/'s top level besides profile and target-triple folders, from
# its sources at https://github.com/rust-lang/cargo/tree/rust-1.98.0/: src/cargo/core/compiler/
# layout.rs (`doc`, `cargo-timings`, `tmp` for integration tests and benches, `package`,
# `.metabuild`), crates/cargo-util/src/paths.rs (`CACHEDIR.TAG`), src/cargo/util/context/mod.rs
# (`.rustc_info.json`) and src/cargo/core/compiler/future_incompat.rs
# (`.future-incompat-report.json`). Recheck when rust-toolchain.toml changes.
CARGO_TOP = frozenset({"CACHEDIR.TAG", ".rustc_info.json", ".future-incompat-report.json", "doc",
                       "cargo-timings", "tmp", "package", ".metabuild"})
# The folders cargo fixes for its built-in profiles (src/cargo/core/profiles.rs,
# `predefined_dir_names`); every other profile builds into a folder of its own name.
PROFILE_FOLDER = {"dev": "debug", "test": "debug", "bench": "release"}


def foreign(checkout: Path) -> list[Path]:
    """Each top-level entry of the checkout's target/ that is not cargo's: neither a name of CARGO_TOP
    nor a real folder named for a profile (cargo's built-in ones and each the checkout's Cargo.toml
    declares) or for a target triple `rustc --print target-list` names. Raises when it cannot tell."""
    target = checkout / "target"
    if not os.path.lexists(target):
        return []
    if not is_real_dir(target):
        raise CacheLayoutError(f"{target}: expected a directory")
    with open(checkout / "Cargo.toml", "rb") as manifest:
        declared = tomllib.load(manifest).get("profile", {})
    profiles = {PROFILE_FOLDER.get(name, name) for name in (*PROFILE_FOLDER, "release", *declared)}
    unknown = [entry for entry in sorted(target.iterdir()) if entry.name not in CARGO_TOP
               and not (entry.name in profiles and is_real_dir(entry))]
    if not unknown:
        return []
    listed = subprocess.run(["rustc", "--print", "target-list"], cwd=checkout, capture_output=True, text=True)
    if listed.returncode != 0:
        raise CacheLayoutError(f"`rustc --print target-list` exited {listed.returncode}: {listed.stderr.strip()[-400:]}")
    triples = set(listed.stdout.split())
    return [entry for entry in unknown if not (entry.name in triples and is_real_dir(entry))]


def outside_compile() -> str | None:
    """Why the main checkout is left as it is, or None when `pgrep` finds no rustc (exit 1)."""
    probe = subprocess.run(["pgrep", "-f", RUSTC], capture_output=True, text=True)
    if probe.returncode == 1:
        return None
    if probe.returncode == 0:
        return "a compile outside the queue is running"
    how = f"ended by signal {-probe.returncode}" if probe.returncode < 0 else f"exited {probe.returncode}"
    return f"pgrep {how} ({probe.stderr.strip()}), so whether a compile runs is unknown"


def gate(checkout: Path, delete: bool) -> int:
    """`--foreign`: print what `foreign` finds, one entry a line, or with `delete` delete each, naming
    it; 1 when it cannot tell or cannot delete."""
    try:
        for entry in foreign(checkout):
            folder = is_real_dir(entry)
            name = entry.name + ("/" if folder else "")
            if not delete:
                print(name)
                continue
            print(f"cap-target: deleting {entry.parent}/{name}, which is not cargo's", file=sys.stderr)
            if folder:
                shutil.rmtree(entry)
            else:
                entry.unlink()
    except (OSError, ValueError) as error:
        print(f"cap-target: {checkout}/target: {error}", file=sys.stderr)
        return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("bay", type=Path, nargs="?", help="the released bay")
    parser.add_argument("--main", type=Path, help="the main checkout, which also builds outside the queue")
    parser.add_argument("--foreign", type=Path, metavar="CHECKOUT",
                        help="print each entry of CHECKOUT's target/ that is not cargo's, one a line")
    parser.add_argument("--delete", action="store_true", help="with --foreign: delete each, naming it")
    args = parser.parse_args(argv)
    if args.foreign is not None:
        if args.bay is not None or args.main is not None:
            parser.error("--foreign takes neither a bay nor --main")
        return gate(args.foreign.resolve(), args.delete)
    if args.bay is None or args.main is None or args.delete:
        parser.error("the cap takes a bay and --main; --delete goes with --foreign")
    # Absolute before anything is read: a relative path would cap whatever the working folder holds.
    bay, main_checkout = args.bay.resolve(), args.main.resolve()
    try:
        setting = os.environ.get("OVERMATCH_BAY_INCREMENTAL_GIB", str(DEFAULT_BUDGET_GIB))
        if not re.fullmatch(r"[1-9][0-9]*", setting):
            raise ValueError("OVERMATCH_BAY_INCREMENTAL_GIB must be a positive integer in GiB")
        budget = int(setting) * GIB
        print(f"cap-target: {bay}: {cap(bay, budget, HOT_PROFILES)}", file=sys.stderr)
    except (OSError, ValueError, SweepFailed) as error:
        print(f"cap-target: {bay}: {error}", file=sys.stderr)
        return 1
    try:
        waiting = outside_compile()
        done = (f"{waiting}; its target/ is left for the next release" if waiting
                else cap(main_checkout, budget, frozenset()))
    except (OSError, ValueError, SweepFailed) as error:
        done = f"{error}; its target/ is not capped this time"
    print(f"cap-target: {main_checkout}: {done}", file=sys.stderr)
    return 0


def cap(checkout: Path, budget: int, hot: frozenset[str]) -> str:
    """The three steps on `checkout`'s target/, `hot`'s profile folders evicted last, then `arm`;
    returns what they did."""
    target = checkout / "target"
    if not os.path.lexists(target):
        return "no target/ yet, nothing to cap"
    kept = prune(target, budget, hot)
    reaped = reap_objects(target, time.time())
    before, after = sweep(checkout, DEPENDENCY_CAP_GB * 10**9, hot)
    arm(target)
    return (f"incremental {kept.variants} variants, {kept.charged_bytes / GIB:.2f}/{budget / GIB:g} GiB "
            f"accounted; {reaped} compiler objects reaped; dependency artifacts {before / 1e9:.1f} -> "
            f"{after / 1e9:.1f} GB of a {DEPENDENCY_CAP_GB} GB cap (file lengths; physical space: df)")


if __name__ == "__main__":
    sys.exit(main())
