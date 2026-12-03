#!/usr/bin/env python3
"""Cap a released bay's target/ and the main checkout's; `release` holds the pool and build locks.

    scripts/bays/cap_target.py <bay> [--main <checkout>]

Three steps, each bounding one way target/ grows, without evicting what was built last:

1. Incremental sessions (`prune`). Rust 1.98.0's persist/fs.rs (crate_path,
   find_source_directory_in_iter, lock_file_path) defines the layout and selects the newest
   finalized session:
   https://github.com/rust-lang/rust/blob/1.98.0/compiler/rustc_incremental/src/persist/fs.rs
   Recheck the layout when rust-toolchain.toml changes. Different crate hashes can serve
   different Cargo units; only budget pressure evicts those variants.
2. Compiler leftovers (`reap_objects`): `*.rcgu.o` in a deps/ folder. rustc keeps them for a
   profile with unpacked debug info and leaves them when a build is killed mid-link; cargo
   fingerprints none of them, so deleting them leaves every unit fresh.
3. Dependency artifacts (`sweep`), by cargo-sweep 0.8.0 (`cargo install cargo-sweep`), whose
   `--maxsize` evicts whole units, least recently read first (the atime of their fingerprint
   files). It counts the length of every file under target/, hard links once per path, but
   evicts only a profile's deps/, build/ and .fingerprint/ (MEASURED 2026-12-03 on a bay: its
   size to remove equalled that sum less the limit, lanes' folders included). So the limit it is
   given is DEPENDENCY_CAP_GB plus what it cannot evict, and neither incremental sessions nor
   files kept in target/ ever cost a warm dependency.

A bay builds only through scripts/serial-cargo, so the build lock alone excludes its builds, and a
failure there exits 1 before main is touched. The main checkout also builds outside the queue:
while any rustc runs it is left for the next release, and a failure there is reported without
failing the run, so main's target/ never holds a bay in the pool.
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


SESSION = re.compile(r"s-([0-9a-z]+)-([0-9a-z]+)-([0-9a-z]+)")
LOCK = re.compile(r"s-[0-9a-z]+-[0-9a-z]+\.lock")
CRATE = re.compile(r"[A-Za-z0-9_]+-[0-9a-z]+")
GIB = 1024**3
# Operator choice: the three-bay pool retains useful state without allowing the
# MEASURED 33 GB apparent incremental footprint per bay to grow without a bound.
# The pool operator sets OVERMATCH_BAY_INCREMENTAL_GIB on release to change it.
DEFAULT_BUDGET_GIB = 12
# Resolution: an object this old belongs to no compile in flight (a cold release build took
# 601 s, MEASURED 2026-10-24) and to no binary built today whose unpacked debug info names it.
OBJECT_AGE_S = 12 * 3600
# Operator choice: the dependency artifacts of the four profiles lanes build (dev, edit, perf and
# release) came to 15.7 GB in one bay (MEASURED 2026-12-03, file lengths as cargo-sweep counts
# them). 25 GB keeps that set and one more profile or feature variant warm for the next lane,
# and evicts the least recently read beyond it.
DEPENDENCY_CAP_GB = 25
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


@dataclass
class Retained:
    variants: int
    charged_bytes: int


def prune(target: Path, budget_bytes: int) -> Retained:
    if budget_bytes <= 0:
        raise ValueError("incremental budget must be positive")
    target_info = target.lstat()
    if stat.S_ISLNK(target_info.st_mode):
        raise CacheLayoutError(f"{target}: target must not be a symlink")
    if not stat.S_ISDIR(target_info.st_mode):
        raise CacheLayoutError(f"{target}: expected a target directory")

    roots = []
    for first in sorted(target.iterdir()):
        mode = first.lstat().st_mode
        if stat.S_ISLNK(mode):
            raise CacheLayoutError(f"{first}: incremental paths must not contain symlinks")
        if not stat.S_ISDIR(mode):
            continue
        for second in sorted(first.iterdir()):
            mode = second.lstat().st_mode
            if stat.S_ISLNK(mode):
                raise CacheLayoutError(f"{second}: incremental paths must not contain symlinks")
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
            variants.append(Variant(crate, newest, lock, timestamp, charge))

    total = sum(variant.charge for variant in variants)
    evicted = set()
    for variant in sorted(variants, key=lambda v: (v.timestamp, v.path)):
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


def reap_objects(target: Path, now: float) -> int:
    """Delete the `*.rcgu.o` older than OBJECT_AGE_S in each deps/ of a profile or of a target
    triple's profile; returns how many went."""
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


def dependency_bytes(target: Path) -> tuple[int, int]:
    """What cargo-sweep can evict (each profile's deps/, build/ and .fingerprint/), and all it counts.
    A target triple's profiles count as unevictable: no checkout here builds one (none had a triple
    folder, 2026-12-03); the cross build runs on the harness's builder."""
    evictable = 0
    for profile in target.iterdir():
        if is_real_dir(profile) and is_real_dir(profile / ".fingerprint"):
            evictable += sum(lengths(profile / part) for part in ("deps", "build", ".fingerprint")
                             if is_real_dir(profile / part))
    return evictable, lengths(target)


def sweep(checkout: Path, cap: int) -> tuple[int, int]:
    """Evict the least recently read dependency artifacts until they fit in `cap` bytes; returns
    their bytes before and after."""
    target = checkout / "target"
    before, total = dependency_bytes(target)
    if before <= cap:
        return before, before
    # cargo-sweep reads MB as 10**6 bytes (MEASURED 2026-12-03 against its size to remove).
    limit_mb = (total - before + cap) // 10**6
    done = subprocess.run(["cargo", "sweep", "--maxsize", f"{limit_mb}MB", str(checkout)],
                          cwd=checkout, capture_output=True, text=True)
    if done.returncode != 0:
        raise SweepFailed(f"`cargo sweep --maxsize {limit_mb}MB` exited {done.returncode}: "
                          f"{done.stderr.strip()[-400:]}")
    return before, dependency_bytes(target)[0]


def compiling() -> bool:
    probe = subprocess.run(["pgrep", "-f", RUSTC], capture_output=True, text=True)
    if probe.returncode > 1:
        raise OSError(f"pgrep exited {probe.returncode}: {probe.stderr.strip()}")
    return probe.returncode == 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("bay", type=Path, help="the released bay")
    parser.add_argument("--main", type=Path, help="the main checkout, which also builds outside the queue")
    args = parser.parse_args(argv)
    try:
        setting = os.environ.get("OVERMATCH_BAY_INCREMENTAL_GIB", str(DEFAULT_BUDGET_GIB))
        if not re.fullmatch(r"[1-9][0-9]*", setting):
            raise ValueError("OVERMATCH_BAY_INCREMENTAL_GIB must be a positive integer in GiB")
        budget = int(setting) * GIB
        print(f"cap-target: {args.bay}: {cap(args.bay, budget)}", file=sys.stderr)
    except (OSError, ValueError, SweepFailed) as error:
        print(f"cap-target: {args.bay}: {error}", file=sys.stderr)
        return 1
    if args.main:
        try:
            done = ("a compile outside the queue is running; its target/ is left for the next release"
                    if compiling() else cap(args.main, budget))
        except (OSError, ValueError, SweepFailed) as error:
            done = f"{error}; its target/ is not capped this time"
        print(f"cap-target: {args.main}: {done}", file=sys.stderr)
    return 0


def cap(checkout: Path, budget: int) -> str:
    """The three steps on `checkout`'s target/; returns what they did."""
    target = checkout / "target"
    if not os.path.lexists(target):
        return "no target/ yet, nothing to cap"
    kept = prune(target, budget)
    reaped = reap_objects(target, time.time())
    before, after = sweep(checkout, DEPENDENCY_CAP_GB * 10**9)
    return (f"incremental {kept.variants} variants, {kept.charged_bytes / GIB:.2f}/{budget / GIB:g} GiB "
            f"accounted; {reaped} compiler objects reaped; dependency artifacts {before / 1e9:.1f} -> "
            f"{after / 1e9:.1f} GB of a {DEPENDENCY_CAP_GB} GB cap (file lengths; physical space: df)")


if __name__ == "__main__":
    sys.exit(main())
