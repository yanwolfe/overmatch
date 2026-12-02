"""q3.py CACHE_DIR FIRST_TICK LAST_TICK DRIVE_DIR... : the factorization's time inside the hall's
fall (question 3 of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

Reads the server's samples inside the ticks FIRST_TICK to LAST_TICK (the recorder's tick numbers;
a server-driven workload steps one world, so a tick number names the same moment in every drive).
A sample is inside `FactorPattern::refactor` (`src/construction/fracture/parts.rs`, lines 610 to
738 at the profiled commit) when a frame of its chain is that function, inlined or not. Its caller
is the structure solve (`Assessment`'s refactor and settle, under `breakage::evaluate_owner`) or the
seam's pricing (`kernel::Kernel::of`, the preload kernels). Its region is read from the frames
inside the refactor frame and that frame's own source line:

- pattern rebuild: `FactorPattern::prepare` (lines 523 to 601: the set build and compare, the
  order search, the column and `prior` allocation);
- zeroing: lines 626 to 629 (every column's fill);
- cache answer: `StiffnessCache::get` (`parts/stiffness.rs` 152 to 173, with `computed_from` and
  `same_bits`) without `EdgeStiffness::of`: the map lookup and the bit compare;
- stiffness computed: `EdgeStiffness::of` (`parts/stiffness.rs` 42 to 87), `Edge::resultant`
  beneath it counted apart;
- scatter: the assembly loop's own lines (641 to 678) and the `slot` closure (631 to 640), the
  slot's binary search counted apart;
- elimination: lines 679 to 729;
- the rest of refactor (other lines, and line 0: code with no source line).
"""

from __future__ import annotations

import collections
import os
import re
import statistics
import sys
from pathlib import Path

from perfcache import Drive

FRAME = re.compile(r"^(.*) @(\S+?)(?::(\d+))?$")
PARTS = "src/construction/fracture/parts.rs"
STIFF = "src/construction/fracture/parts/stiffness.rs"


def parse(frame: str) -> tuple[str, str, int]:
    m = FRAME.match(frame)
    return (m[1], m[2], int(m[3]) if m[3] else -1) if m else (frame, "", -1)


def is_refactor(name: str, src: str, line: int) -> bool:
    return src == PARTS and (name.endswith("FactorPattern>::refactor") or (name == "refactor" and 610 <= line <= 738))


def region(frames: list[str]) -> tuple[str, str] | None:
    parsed = [parse(f) for f in frames]
    at = next((k for k, p in enumerate(parsed) if is_refactor(*p)), None)
    if at is None:
        return None
    outer = parsed[at + 1:]
    if any("Kernel>::of" in n or "kernel.rs" in s or "breakage/bounded" in s for n, s, _ in outer):
        caller = "seam pricing (preload kernels)"
    elif any("Assessment>::" in n or "evaluate_owner" in n for n, _, _ in outer):
        caller = "structure solve"
    else:
        caller = "other caller"
    inner = parsed[:at]
    name, src, line = parsed[at]
    if any((n.endswith("FactorPattern>::prepare") or (n == "prepare" and s == PARTS and 523 <= ln <= 601))
           for n, s, ln in inner):
        return caller, "pattern rebuild (prepare)"
    if any(s == STIFF and 42 <= ln <= 87 for _, s, ln in inner) or any("EdgeStiffness>::of" in n for n, _, _ in inner):
        if any("resultant" in n for n, _, _ in inner):
            return caller, "stiffness computed: Edge::resultant"
        return caller, "stiffness computed: the rest of EdgeStiffness::of"
    if any(s == STIFF for _, s, _ in inner) or any("same_bits" in n or "StiffnessCache>::get" in n for n, _, _ in inner):
        return caller, "cache answer: map lookup and bit compare"
    closure = [(n, s, ln) for n, s, ln in inner if s == PARTS and 631 <= ln <= 640]
    if closure or 631 <= line <= 640:
        if any("binary_search" in n for n, _, _ in inner):
            return caller, "scatter: slot's binary search"
        return caller, "scatter: slot, the rest"
    if 626 <= line <= 629:
        return caller, "zeroing"
    if 641 <= line <= 678:
        if any("binary_search" in n for n, _, _ in inner):
            return caller, "scatter: slot's binary search"
        return caller, "scatter: assembly loop"
    if 679 <= line <= 729:
        return caller, "elimination"
    return caller, f"the rest of refactor (line {line})" if line > 0 else "the rest of refactor (no source line)"


def main() -> int:
    cache_dir, lo, hi = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    period_ms = 1e3 / float(os.environ.get("OM_PERF_HZ", "1999"))
    for folder in sys.argv[4:]:
        d = Drive(Path(folder), cache_dir)
        ks = [k for k, r in enumerate(d.rows) if lo <= r["tick"] <= hi]
        rows = [d.rows[k] for k in ks]
        n = len(rows)
        kset = set(ks)
        inside = [i for i in range(len(d.samples)) if d.is_server(i) and d.tick_of(i) in kset]
        mean = lambda f: statistics.fmean(f(r) for r in rows)  # noqa: E731
        w = lambda key: mean(lambda r: r["work"][key])  # noqa: E731
        print(f"== {Path(folder).parent.name}/{Path(folder).name}: ticks {rows[0]['tick']}-{rows[-1]['tick']} ({n}); "
              f"a sample {period_ms:.2f} ms; zero moved {d.shift * 1e3:+.2f} ms")
        print(f"   recorder: tick {mean(lambda r: r['tick_us']) / 1e3:.2f} ms; structure_us wall "
              f"{mean(lambda r: r['structure_us']) / 1e3:.2f}, CPU {mean(lambda r: r['stages_cpu_us']['structure_us']) / 1e3:.2f}; "
              f"bound_us wall {mean(lambda r: r['bound_us']) / 1e3:.2f}, CPU {mean(lambda r: r['stages_cpu_us']['bound_us']) / 1e3:.2f}; "
              f"factor attempts {w('factor_attempts'):.1f}, ordering builds {w('factor_ordering_builds'):.1f}, factor ops "
              f"{w('factor_ops') / 1e6:.2f} M, failed {w('factor_failed_ops') / 1e6:.2f} M; stiffness reused "
              f"{w('edge_stiffness_reused'):.0f}, computed {w('edge_stiffness_computed'):.0f}")
        regions = collections.Counter()
        structure = 0
        for i in inside:
            frames = d.frames(i)
            if any("evaluate_owner" in f for f in frames):
                structure += 1
            r = region(frames)
            if r is not None:
                regions[r] += 1
        print(f"   server samples in the window {len(inside)} ({len(inside) * period_ms / n:.2f} CPU ms a tick); "
              f"under evaluate_owner {structure} ({structure * period_ms / n:.2f} ms a tick)")
        for caller in sorted({c for c, _ in regions}):
            total = sum(v for (c, _), v in regions.items() if c == caller)
            print(f"   refactor under the {caller}: {total} samples, {total * period_ms / n:.2f} ms a tick")
            for (c, name), v in sorted(regions.items(), key=lambda x: -x[1]):
                if c == caller:
                    print(f"     {v:5d}  {100 * v / total:5.1f} %  {v * period_ms / n:6.3f} ms a tick  {name}")
        reused = w("edge_stiffness_reused")
        hit = sum(v for (c, name), v in regions.items() if name.startswith(("cache answer", "scatter")))
        print(f"   per reused block, the cache answer and the scatter over every block reused (both callers): "
              f"{hit * period_ms / n * 1e3 / reused:.3f} us ({hit} samples, {reused:.0f} blocks a tick)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
