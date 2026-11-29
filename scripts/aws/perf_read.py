#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Reads one profiled drive run of the video game's server (`harness.py drive --perf --out DIR`):
where the server machine's CPU time went, by function, by subsystem and by thread. Game state only.

    scripts/aws/perf_read.py DIR --from-s 18 --to-s 30 [--late] [--stacks PATTERN] > notes.txt

DIR holds `perf.script.gz`: every CPU sampled at a fixed rate with its call chain, idle included,
so a sample count is a share of wall time; `perf.symbols.gz`, the inlined frames and source line
of each server-binary address; and `ticks.json.gz`, the journal's row per tick. Samples and
journal lines are stamped on the machine's monotonic clock, so a sample is placed on the
recorder's clock and inside or outside a tick ([`fit`] says how closely). `--from-s`/`--to-s`
bound the window on the recorder's clock; `--late` keeps only the server's samples inside ticks
over their timestep.

A share is a count of samples (MEASURED by sampling); CPU ms per tick is a count times the
sampling period over the ticks read (DERIVED). Two threads busy for a millisecond are two CPU ms.
Wall ms per tick (DERIVED) splits each instant between the server's threads working at it, read
from the sample each other CPU took nearest in time: a sample alone counts whole, one beside
another working thread a half, and a waiting sample counts only where no thread works. It is what
the tick would lose if the subsystem cost nothing and nothing else moved.

ATTRIBUTION. A sample's chain is cut at its innermost task or system boundary (`BOUNDARY`): a
thread waiting on its own tasks runs other systems' tasks above its own frames, and those frames
did not ask for that work. Of what is left, the first `OWNERS` rule, in order, that matches any
frame names the subsystem; a frame is matched as `<function> @<source file>:<line>`, so a rule
names source paths, which generic arguments cannot imitate. A sample no rule owns is the ECS's
or the runtime's, by its innermost frame (`RUNTIME`). Waiting is read first, from the leaf
(`WAITS`): a parked thread is nobody's work. Inside a subsystem, the `site` is the innermost frame
that is not a primitive (`PRIMITIVE`: the standard library, vector maths, hash tables, the C
library, the kernel), so a dot product is counted to the loop that takes it.
"""

from __future__ import annotations

import argparse
import bisect
import collections
import gzip
import json
import re
import sys
from pathlib import Path

HEAD = re.compile(r"^(.*?)\s+(-?\d+)/(-?\d+)\s+\[(\d+)\]\s+(\d+\.\d+):\s+(\d+)\s*$")
FRAME = re.compile(r"^\s+([0-9a-f]+)\s+(.*)\s+\((.*?)(?:\+(0x[0-9a-f]+))?\)\s*$")
HASH = re.compile(r"::h[0-9a-f]{16}$")
BINARY = "/opt/overmatch/overmatch-server"
KERNEL = ("[kernel.kallsyms]", "/proc/kcore")
MAIN = "overmatch-serve"
# The builder's own folders before a source path: the registry, the toolchain, its home.
SOURCE = re.compile(r"^(/home/ubuntu/\.cargo/registry/src/[^/]+/|/rustc/[0-9a-f]+/|/home/ubuntu/src/)")

AVIAN, PARRY = r" @vendor/avian3d[^/]*/src/", r" @vendor/parry3d[^/]*/src/"
BOUNDARY = re.compile(r" @async-task-| @bevy_ecs-[^/]+/src/system/(function_system|exclusive_function_system)\.rs"
                      r"| @bevy_ecs-[^/]+/src/schedule/executor/")
PRIMITIVE = re.compile(r" @(library/|glam-|hashbrown-|smallvec-|arrayvec-|indexmap-|foldhash-|libc\.so|kernel$|"
                       r"\[vdso\]|libm\.so|ld-linux|inlined$|overmatch-server$|simba-|nalgebra-|num-traits-|"
                       r"bytemuck-|thin-vec-|fixedbitset-|equivalent-|ordered-float-|bitflags-|glamx-|approx-|"
                       r"glam_matrix_extras-|bevy_platform-|bevy_math-|perf-vdso)")
LOCK = re.compile(r"sync/mutex|sync/rwlock|sync/poison| @parking_lot|lock_contended|__lll_lock|pthread_mutex")
PARK = re.compile(r"^(futex_\w+|__futex\w*|do_futex|__x64_sys_futex|__schedule|schedule|schedule_\w+|try_to_wake_up|"
                  r"wake_up_q|finish_task_switch\S*|__x64_sys_sched_yield|do_sched_yield|__x64_sys_epoll\w*|"
                  r"\w*nanosleep\w*) @kernel$")
WAIT_LOCK = "wait: a lock (mutex spin, or a futex call under a lock)"
WAIT_PARK = "wait: park and wake (executor futex calls, the scheduler switching threads)"
OWNERS = [(name, re.compile(pattern)) for name, pattern in [
    ("instrument: tick recorder, stats line, censuses, stage brackets",
     r" @src/net/(server_stats|loadtest|contact_census|debris_stress|ram)\b| @src/cost\b| @serde_json-| @zmij-|"
     r"clock_gettime| @\[vdso\]"),
    ("seam: reaction bound (src/avian_ext/reaction_bound.rs)", r" @src/avian_ext/reaction_bound"),
    ("seam: breakage bounded, with the fracture bound it prices by", r" @src/construction/breakage/bounded"),
    ("seam: fracture bound, outside breakage bounded", r" @src/construction/fracture/bound"),
    ("contact reduction (src/avian_ext/contact_reduction.rs)", r" @src/avian_ext/contact_reduction"),
    ("contact match (src/avian_ext/contact_match.rs)", r" @src/avian_ext/contact_match"),
    ("compliance (src/avian_ext/compliance.rs)", r" @src/avian_ext/compliance"),
    ("surface motion (src/avian_ext/surface_motion.rs)", r" @src/avian_ext/surface_motion"),
    ("avian_ext, other", r" @src/avian_ext/"),
    ("belts: contact transfer and track", r" @src/contact_transfer| @src/track/"),
    ("debris judging: crumble", r" @src/debris/crumble"),
    ("debris freeze", r" @src/debris/freeze"),
    ("debris, other", r" @src/debris/"),
    ("construction, other: breakage, structure solve, refit, ledger", r" @src/construction/"),
    ("solver: prepare contact constraints", r"prepare_contact_constraints|update_contact_softness"),
    ("solver: warm start", r"\bwarm_start"),
    ("solver: restitution", r"solve_restitution"),
    ("solver: store impulses", r"store_contact_impulses"),
    ("solver: solve contacts (with bias)", r"solve_contacts(_internal)?(::)?<true>"),
    ("solver: relax contacts (no bias)", r"solve_contacts(_internal)?(::)?<false>"),
    ("solver: solve or relax, the pass not named in the chain", r"solve_contacts|" + AVIAN + r"dynamics/solver/contact/"),
    ("solver: integrate velocities and positions", AVIAN + r"dynamics/integrator/|integrate_(positions|velocities)"),
    ("solver: bodies in and out, joints, the rest of the solver", AVIAN + r"dynamics/solver/(solver_body|joint|xpbd|plugin|"
     r"schedule|constraint_graph|mod|softness)"),
    ("islands and sleep", AVIAN + r"dynamics/solver/islands|" + AVIAN + r"dynamics/sleeping"),
    ("narrow phase: GJK/EPA, with the support points they ask for", PARRY + r"query/(gjk|epa)/"),
    ("narrow phase: feature clipping and feature search", PARRY + r"(query/clip/|shape/polygonal_feature|query/sat/)|"
     r"support_feature|support_face"),
    ("narrow phase: heightfield and composite shapes", PARRY + r"(query/contact_manifolds/contact_manifolds_"
     r"(heightfield|composite|trimesh|voxels)|shape/heightfield|partitioning/)"),
    ("narrow phase: manifold dispatch, matching and contact update", AVIAN + r"collision/(narrow_phase|contact_types|"
     r"collider/parry)|" + PARRY + r"query/"),
    ("broad phase and collider tree", AVIAN + r"(collision/broad_phase|collider_tree)| @obvhs-"),
    ("physics, other avian and parry", r" @vendor/(avian3d|parry3d)"),
    ("replication and serialization", r" @(lightyear|bevy_replicon|aeronet|bincode|postcard|bitcode|netcode|"
     r"vendor/lightyear)[^/]*/| @src/net/(replication|protocol|visibility|send)|__x64_sys_(send|recv)\w* @kernel|"
     r"udp_sendmsg"),
    ("game, other (src/)", r" @src/"),
]]
RUNTIME = [(name, re.compile(pattern)) for name, pattern in [
    ("ECS: command application, spawn and despawn, archetype moves, observers",
     r" @bevy_ecs-[^/]+/src/(system/commands|world/command_queue|archetype|bundle|storage/|world/entity_access|"
     r"world/spawn|world/entity_ref|relationship|lifecycle|observer|world/deferred_world|hierarchy|entity/)"),
    ("ECS: schedule, executor and system dispatch", r" @bevy_ecs-[^/]+/src/(schedule|system)/| @bevy_app-"),
    ("ECS: task pool (spawn, queue, steal, wake)", r" @(bevy_tasks|async-executor|async-task|concurrent-queue|"
     r"event-listener|parking|async-channel|futures-lite)-"),
    ("ECS: queries, change detection, the rest of bevy", r" @bevy_"),
]]
UNOWNED = [(name, re.compile(pattern)) for name, pattern in [
    ("allocator, no owner in the chain", r"malloc|_int_free|cfree|realloc| @library/alloc/"),
    ("kernel, no owner in the chain", r" @kernel$"),
    ("standard library and C library, no owner in the chain", r""),
]]
ALLOC_LEAF = re.compile(r"^(_int_malloc|_int_free\w*|malloc|free|cfree\S*|realloc|calloc|_int_realloc|_int_memalign|"
                        r"malloc_consolidate|__libc_\w+|unlink_chunk\S*|sysmalloc|systrim\S*|tcache_\w+|"
                        r"(__rustc::)?__(rust|rdl|rg)_\w+|checked_request2size|malloc_usable_size|alloc_perturb|"
                        r"munmap_chunk|mremap_chunk|__brk|__sbrk|__madvise|__default_morecore|arena_\w+) @")
COPY_LEAF = re.compile(r"^(__)?mem(cpy|move|set|cmp)\w* @|^compiler_builtins::mem::")


def fn_name(symbol: str) -> str:
    return HASH.sub("", symbol.strip())


def read_symbols(path: Path) -> dict[int, list[tuple[str, str]]]:
    """Server-binary file offset to its frames, innermost inlined first: (function, file:line)."""
    table = {}
    with gzip.open(path, "rt", errors="replace") as text:
        head, _, body = text.read().partition("\n")
        shift = int(head.removeprefix("shift "))
        for block in body.split("\n\n"):
            lines = block.strip("\n").split("\n")
            if len(lines) >= 3:
                table[int(lines[0], 16) - shift] = [(fn_name(lines[i]), SOURCE.sub("", lines[i + 1].rsplit(":", 1)[0]))
                                                    for i in range(1, len(lines) - 1, 2)]
    return table


def read_samples(path: Path, symbols: dict):
    """Each sample: (comm, pid, tid, cpu, time, frames innermost first, leaf). A frame is
    `<function> @<where>`; `leaf` is the innermost function the binary really holds, its inlined
    callees inside it."""
    head, frames, leaf = None, [], None
    with gzip.open(path, "rt", errors="replace") as text:
        for line in text:
            if not line.strip():
                if head:
                    yield (*head, frames, leaf or "(no frame)")
                head, frames, leaf = None, [], None
            elif not line[0].isspace():
                found = HEAD.match(line)
                if not found:
                    raise SystemExit(f"{path}: unreadable sample line {line[:120]!r}")
                head = (found[1].strip(), int(found[2]), int(found[3]), int(found[4]), float(found[5]))
            elif found := FRAME.match(line):
                dso, offset = found[3], found[4]
                expanded = symbols.get(int(offset, 16)) if dso == BINARY and offset else None
                if expanded and expanded[0][0] != "??":
                    frames.extend(f"{function} @{where}" for function, where in expanded)
                else:
                    frames.append(f"{fn_name(found[2])} @{'kernel' if dso in KERNEL else dso.rsplit('/', 1)[-1]}")
                leaf = leaf or frames[-1]
    if head:
        yield (*head, frames, leaf or "(no frame)")


def read_ticks(path: Path):
    """The recorder's zero on the monotonic clock, and the tick rows (`harness.tick_record`)."""
    with gzip.open(path, "rt") as text:
        lines = json.load(text)
    # A line is stamped when the journal received it, after the recorder read its clock: the
    # least difference over the lines is the nearest to the recorder's zero.
    zero = min(line["stamp_s"] - line["elapsed_s"] for line in lines)
    return zero, [row for line in lines for row in line["ticks"]]


def fit(zero: float, rows: list[dict], times: list[float]) -> float:
    """Seconds to move the recorder's zero so that the most of the server's samples fall inside
    the ticks that ran on time (DERIVED). The journal's stamp trails the recorder's clock read by
    the stats line's own printing, milliseconds against ticks of one. Ticks on time are short and
    a timestep apart, so their overlap with the samples has one sharp peak per timestep; the one
    searched is the first before the stamp, to 0.05 ms. Late ticks are left out of the fit: they
    run back to back, their overlap is flat over the whole search, and they outnumber the rest in
    a loaded run."""
    on_time = [row for row in rows if row["tick_us"] < row["dt_s"] * 1e6]
    if not on_time:
        raise SystemExit("no tick on time to fit the samples' clock to")
    ends = [row["elapsed_s"] for row in on_time]
    starts = [end - row["tick_us"] / 1e6 for end, row in zip(ends, on_time)]
    times = [at - zero for at in times]

    def inside(shift: float) -> int:
        count = 0
        for at in times:
            k = bisect.bisect_left(ends, at - shift)
            count += k < len(ends) and starts[k] <= at - shift
        return count

    coarse = max((-step * 5e-4 for step in range(int(rows[0]["dt_s"] / 5e-4))), key=inside)
    return max((coarse + step * 5e-5 for step in range(-10, 11)), key=inside)


def first(rules, frames) -> str | None:
    for name, pattern in rules:
        if any(pattern.search(frame) for frame in frames):
            return name
    return None


def owner(frames: list[str]) -> str:
    """The subsystem a sample is counted to (module doc, ATTRIBUTION)."""
    kernel = sum(frame.endswith(" @kernel") for frame in frames)
    if any(PARK.search(frame) for frame in frames[:kernel]):
        return WAIT_LOCK if any(LOCK.search(frame) for frame in frames[kernel:kernel + 6]) else WAIT_PARK
    if frames and LOCK.search(frames[0]):
        return WAIT_LOCK
    cut = next((i for i, frame in enumerate(frames) if BOUNDARY.search(frame)), len(frames))
    if found := first(OWNERS, frames[:cut]):
        return found
    for frame in frames:
        for name, pattern in RUNTIME:
            if pattern.search(frame):
                return name
    return first(UNOWNED, frames[:1]) or UNOWNED[-1][0]


def site(frames: list[str]) -> str:
    """The innermost frame that is not a primitive: the code that does the work, with its line."""
    return next((frame for frame in frames if not PRIMITIVE.search(frame)), frames[0] if frames else "(no frame)")


def module(frame: str) -> str:
    """A frame's source file, or what stands for it."""
    return re.sub(r":\d+$", "", frame.rsplit(" @", 1)[-1])


def caller(frames: list[str], leafs: re.Pattern) -> str | None:
    """The site that called a leaf matching `leafs`, or None for another leaf."""
    return site(frames[1:]) if frames and leafs.search(frames[0]) else None


def short(frame: str, width: int) -> str:
    function, _, where = frame.rpartition(" @")
    return f"{where}  {function[:width]}"


def table(title: str, counts: collections.Counter, total: int, per_tick_ms: float, top: int,
          walls: dict | None = None) -> list[str]:
    """`walls`: each row's samples weighted by their share of their instant (module doc), and the
    count of those taken while no other thread of the server worked."""
    lines = [title, f"  {'samples':>8} {'share %':>8} {'CPU ms/tick':>11}"
             + (f" {'wall ms/tick':>12} {'alone ms':>9}" if walls else "")]
    for name, n in counts.most_common(top):
        wall = f" {walls[name][0] * per_tick_ms:12.3f} {walls[name][1] * per_tick_ms:9.3f}" if walls else ""
        lines.append(f"  {n:8d} {100 * n / total:8.2f} {n * per_tick_ms:11.3f}{wall}  {name}")
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("dir", type=Path)
    parser.add_argument("--from-s", type=float, required=True)
    parser.add_argument("--to-s", type=float, required=True)
    parser.add_argument("--late", action="store_true")
    parser.add_argument("--top", type=int, default=40)
    parser.add_argument("--stacks", help="also list the call chains through frames matching this pattern")
    parser.add_argument("--depth", type=int, default=10, help="frames of each listed chain")
    args = parser.parse_args()

    zero, rows = read_ticks(args.dir / "ticks.json.gz")
    samples = list(read_samples(args.dir / "perf.script.gz", read_symbols(args.dir / "perf.symbols.gz")))
    server_pid = next(pid for comm, pid, tid, *_ in samples if comm == MAIN and pid == tid)
    shift = fit(zero, rows, [s[4] for s in samples if s[1] == server_pid])
    zero += shift
    rows = [row for row in rows if args.from_s <= row["elapsed_s"] <= args.to_s]
    if not rows:
        raise SystemExit("no tick row in the window")
    ends = [zero + row["elapsed_s"] for row in rows]
    starts = [end - row["tick_us"] / 1e6 for end, row in zip(ends, rows)]
    late = [row["tick_us"] > row["dt_s"] * 1e6 for row in rows]
    begin, finish = zero + args.from_s, zero + args.to_s

    def tick_of(at: float) -> int | None:
        k = bisect.bisect_left(ends, at)
        return k if k < len(ends) and starts[k] <= at else None

    samples = [s for s in samples if begin <= s[4] <= finish]
    cpus = sorted({s[3] for s in samples})
    wall = collections.Counter(s[3] for s in samples)
    one_cpu = len(samples) / len(cpus)
    period_ms = 1e3 * (finish - begin) / one_cpu
    kept_ticks = [k for k in range(len(rows)) if late[k] or not args.late]
    per_tick_ms = period_ms / len(kept_ticks)
    tick_ms = sum(rows[k]["tick_us"] for k in kept_ticks) / 1e3 / len(kept_ticks)

    out = [f"recorder's zero moved {shift * 1e3:+.2f} ms from the journal's stamp to fit the samples to the ticks (DERIVED)",
           f"window {args.from_s:g} to {args.to_s:g} s of the recorder's clock; {len(rows)} ticks, {sum(late)} over "
           f"their timestep; {len(samples)} samples on {len(cpus)} CPUs, {one_cpu / (finish - begin):.0f} per CPU and second",
           f"ticks read: {'the late ones' if args.late else 'all'}, {len(kept_ticks)}; mean tick {tick_ms:.2f} ms wall "
           f"(MEASURED by the recorder); awake bodies per tick, mean "
           f"{sum(rows[k]['awake'] for k in kept_ticks) / len(kept_ticks):.0f}", ""]

    # Who holds each CPU, over the whole window.
    kinds, threads, names = collections.Counter(), collections.Counter(), {}
    spans = ("in a late tick", "in a tick on time", "outside a tick")
    for comm, pid, tid, cpu, at, frames, _ in samples:
        kinds[(cpu, "idle" if pid == 0 else "server" if pid == server_pid else "other")] += 1
        if pid == server_pid:
            inside = tick_of(at)
            threads[(tid, spans[2] if inside is None else spans[0] if late[inside] else spans[1])] += 1
            names[tid] = comm
    out.append("each CPU over the window, % of its samples: " + "; ".join(
        f"cpu{cpu} server {100 * kinds[(cpu, 'server')] / wall[cpu]:.1f}, idle {100 * kinds[(cpu, 'idle')] / wall[cpu]:.1f}, "
        f"other processes {100 * kinds[(cpu, 'other')] / wall[cpu]:.1f}" for cpu in cpus))
    out.append(f"the server's threads, on a CPU for % of the window's wall time ({' / '.join(spans)}):")
    for tid in sorted(names, key=lambda t: -sum(threads[(t, span)] for span in spans)):
        parts = [threads[(tid, span)] for span in spans]
        if sum(parts) / one_cpu >= 0.0005:
            out.append(f"  {names[tid]:16} {'main' if tid == server_pid else 'tid +' + str(tid - server_pid):8} "
                       f"{100 * sum(parts) / one_cpu:6.1f}  ({' / '.join(f'{100 * p / one_cpu:.1f}' for p in parts)})")

    # How many of the server's threads hold a CPU at one instant inside the ticks read: each
    # sample of the first CPU paired with the nearest sample of each other CPU.
    by_cpu = {cpu: [s for s in samples if s[3] == cpu] for cpu in cpus}
    times = {cpu: [s[4] for s in by_cpu[cpu]] for cpu in cpus}
    together, working, who = collections.Counter(), collections.Counter(), collections.Counter()
    for sample in by_cpu[cpus[0]]:
        k = tick_of(sample[4])
        if k is None or (args.late and not late[k]):
            continue
        at_once = [sample]
        for cpu in cpus[1:]:
            i = min(bisect.bisect_left(times[cpu], sample[4]), len(times[cpu]) - 1)
            at_once.append(by_cpu[cpu][min((j for j in (i - 1, i) if j >= 0), key=lambda j: abs(times[cpu][j] - sample[4]))])
        busy = [s for s in at_once if s[1] == server_pid and not owner(s[5]).startswith("wait:")]
        together[sum(s[1] == server_pid for s in at_once)] += 1
        working[len(busy)] += 1
        who["+".join(sorted("main" if s[2] == server_pid else "worker" for s in busy)) or "none"] += 1
    n = sum(together.values())
    out.append(f"inside the ticks read, at one instant (% of {n} instants, DERIVED from samples paired across CPUs "
               "within one period): the server's threads on a CPU: " +
               ", ".join(f"{k}: {100 * v / n:.1f}" for k, v in sorted(together.items())) + "; of them working (not "
               "parking, waking or waiting on a lock): " +
               ", ".join(f"{k}: {100 * v / n:.1f}" for k, v in sorted(working.items())) + "; working, by thread: " +
               ", ".join(f"{k} {100 * v / n:.1f}" for k, v in who.most_common()))
    out.append("")

    kept, outside = [], collections.Counter()
    for sample in samples:
        if sample[1] != server_pid:
            continue
        k = tick_of(sample[4])
        if k is None:
            outside[owner(sample[5])] += 1
        elif late[k] or not args.late:
            kept.append(sample)
    total = len(kept)
    out.append(f"the server's on-CPU samples inside the ticks read: {total}, {total * per_tick_ms:.2f} CPU ms per tick "
               f"(DERIVED), {total * per_tick_ms / tick_ms:.2f} CPUs busy per second of tick")
    owned = [(owner(s[5]), s) for s in kept]
    walls: dict[str, list[float]] = collections.defaultdict(lambda: [0.0, 0.0])
    for name, sample in owned:
        others = []
        for cpu in cpus:
            if cpu != sample[3]:
                i = min(bisect.bisect_left(times[cpu], sample[4]), len(times[cpu]) - 1)
                near = by_cpu[cpu][min((j for j in (i - 1, i) if j >= 0), key=lambda j: abs(times[cpu][j] - sample[4]))]
                if near[1] == server_pid and abs(near[4] - sample[4]) < 1.5e-3 * period_ms:
                    others.append(not owner(near[5]).startswith("wait:"))
        if not name.startswith("wait:"):
            walls[name][0] += 1 / (1 + sum(others))
            walls[name][1] += not any(others)
        elif not any(others):
            walls[name][0] += 1 / (1 + len(others))
            walls[name][1] += not others
    wall_ms = sum(wall for wall, _ in walls.values()) * per_tick_ms
    out.append(f"wall time inside the ticks read with a server thread on a CPU: {wall_ms:.2f} ms per tick (DERIVED), "
               f"{100 * wall_ms / tick_ms:.0f} % of the mean tick; the rest has every thread parked or is the samples' "
               "placing error")
    for label, picked in (("the main thread", [o for o, s in owned if s[2] == server_pid]),
                          ("the other threads", [o for o, s in owned if s[2] != server_pid])):
        out += table(f"inclusive by subsystem, {label}:", collections.Counter(picked), total, per_tick_ms, 99) + [""]
    out += table("inclusive by subsystem, every thread:", collections.Counter(o for o, _ in owned), total, per_tick_ms,
                 99, walls) + [""]
    overhead = [(o, s) for o, s in owned if o.startswith("wait:") or o == RUNTIME[2][0]]
    asked = collections.Counter(
        ("main thread: " if s[2] == server_pid else "other thread: ")
        + (first(OWNERS, s[5]) or first(RUNTIME[:2], s[5]) or "no system or task in the chain: a worker between tasks")
        for _, s in overhead)
    out += table(f"waiting and task-pool samples ({len(overhead)}, {100 * len(overhead) / total:.2f} %) by the subsystem "
                 "whose scope or task the thread sits in (the whole chain, not cut at the task):", asked, total,
                 per_tick_ms, 24) + [""]
    out.append("inside each subsystem of 1 % or more, self time by source file of the site, 0.2 % or more:")
    for name, count in collections.Counter(o for o, _ in owned).most_common():
        if count / total < 0.01:
            continue
        files = collections.Counter(module(site(s[5])) for o, s in owned if o == name)
        out.append(f"  {100 * count / total:6.2f} %  {name}")
        out += [f"      {100 * n / total:6.2f} %  {file}" for file, n in files.most_common(12) if n / total >= 0.002]
    out.append("")
    out += table(f"self time by function, top {args.top} (a function as the binary holds it, its inlined callees "
                 "inside it):", collections.Counter(short(re.sub(r":\d+$", "", s[6]), 170) for s in kept), total, per_tick_ms, args.top) + [""]
    out += table(f"self time by site, top {args.top} (the innermost frame that is not a primitive, with its line):",
                 collections.Counter(short(site(s[5]), 110) for s in kept), total, per_tick_ms, args.top) + [""]
    for what, leafs in (("allocator", ALLOC_LEAF), ("byte copy, fill and compare", COPY_LEAF)):
        callers = collections.Counter(short(found, 110) for s in kept if (found := caller(s[5], leafs)))
        out += table(f"{what} self time by calling site ({sum(callers.values())} samples, "
                     f"{100 * sum(callers.values()) / total:.2f} %):", callers, total, per_tick_ms, 30) + [""]
        out += table(f"{what} self time by subsystem:",
                     collections.Counter(o for o, s in owned if s[5] and leafs.search(s[5][0])), total, per_tick_ms, 20) + [""]
    out += table("the server's samples outside every tick (frame work: send, receive, the stats line, pacing), by "
                 "subsystem; shares are of the in-tick total:", outside, total, per_tick_ms, 15)
    if args.stacks:
        wanted = re.compile(args.stacks)
        chains = collections.Counter()
        for sample in kept:
            at = next((i for i, frame in enumerate(sample[5]) if wanted.search(frame)), None)
            if at is not None:
                chains["\n" + "\n".join(f"{'':34}{short(frame, 90)}" for frame in sample[5][at:at + args.depth])] += 1
        out += [""] + table(f"call chains from the innermost frame matching /{args.stacks}/ outwards "
                            f"({sum(chains.values())} samples, {100 * sum(chains.values()) / total:.2f} %):",
                            chains, total, per_tick_ms, args.top)
    print("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
