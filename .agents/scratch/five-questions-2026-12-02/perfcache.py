"""perfcache.py: one profiled drive's samples (`harness.py drive --perf --out DIR`), parsed once by
`scripts/aws/perf_read.py`'s rules and cached as a pickle. Game state only.

    from perfcache import Drive
    d = Drive(DIR, CACHE_DIR)   # d.samples, d.rows, d.owner(i), d.tick_of(i), d.cut(i) ...

A sample is (comm, pid, tid, cpu, monotonic s, frame ids innermost first); `table` maps a frame id to
`<function> @<source>`. `zero` is the recorder's zero on the monotonic clock after `perf_read.fit`,
so a sample's recorder time is `at - zero`. Classification reproduces `perf_read.owner` exactly,
with each regex evaluated once per distinct frame.
"""

from __future__ import annotations

import bisect
import pickle
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts" / "aws"))
import perf_read as pr  # noqa: E402

NARROW = re.compile(r" @vendor/avian3d[^/]*/src/collision/narrow_phase/")
NONE = 1 << 30


class Drive:
    def __init__(self, folder: Path, cache_dir: Path):
        folder, cache_dir = Path(folder), Path(cache_dir)
        cache = cache_dir / f"{folder.parent.name}-{folder.name}.pkl"
        if cache.exists():
            with open(cache, "rb") as f:
                data = pickle.load(f)
        else:
            symbols = pr.read_symbols(folder / "perf.symbols.gz")
            index: dict[str, int] = {}
            samples = []
            for comm, pid, tid, cpu, at, frames, _leaf in pr.read_samples(folder / "perf.script.gz", symbols):
                samples.append((sys.intern(comm), pid, tid, cpu, at,
                                tuple(index.setdefault(f, len(index)) for f in frames)))
            table = [""] * len(index)
            for f, i in index.items():
                table[i] = f
            zero, rows = pr.read_ticks(folder / "ticks.json.gz")
            server_pid = next(pid for comm, pid, tid, *_ in samples if comm == pr.MAIN and pid == tid)
            shift = pr.fit(zero, rows, [s[4] for s in samples if s[1] == server_pid])
            data = dict(table=table, samples=samples, zero=zero + shift, shift=shift, rows=rows,
                        server_pid=server_pid)
            cache_dir.mkdir(parents=True, exist_ok=True)
            with open(cache, "wb") as f:
                pickle.dump(data, f, protocol=5)
        self.__dict__.update(data)
        t = self.table
        self.kernel = [f.endswith(" @kernel") for f in t]
        self.park = [bool(pr.PARK.search(f)) for f in t]
        self.lock = [bool(pr.LOCK.search(f)) for f in t]
        self.boundary = [bool(pr.BOUNDARY.search(f)) for f in t]
        self.narrow = [bool(NARROW.search(f)) for f in t]
        self.owner_rule = [next((k for k, (_, p) in enumerate(pr.OWNERS) if p.search(f)), NONE) for f in t]
        self.runtime_rule = [next((k for k, (_, p) in enumerate(pr.RUNTIME) if p.search(f)), NONE) for f in t]
        self.rows = sorted(self.rows, key=lambda r: r["elapsed_s"])
        self.ends = [self.zero + r["elapsed_s"] for r in self.rows]
        self.starts = [e - r["tick_us"] / 1e6 for e, r in zip(self.ends, self.rows)]
        self.dt = self.rows[0]["dt_s"]
        self.samples.sort(key=lambda s: s[4])
        self.cpus = sorted({s[3] for s in self.samples})
        self.by_cpu = {c: [i for i, s in enumerate(self.samples) if s[3] == c] for c in self.cpus}
        self.cpu_times = {c: [self.samples[i][4] for i in self.by_cpu[c]] for c in self.cpus}
        self._owner: dict[int, str] = {}

    # --- per sample -------------------------------------------------------------------------
    def is_server(self, i: int) -> bool:
        return self.samples[i][1] == self.server_pid

    def is_idle(self, i: int) -> bool:
        return self.samples[i][1] == 0

    def frames(self, i: int) -> list[str]:
        return [self.table[f] for f in self.samples[i][5]]

    def cut(self, i: int) -> tuple[int, ...]:
        """The chain up to its innermost task or system boundary (perf_read's ATTRIBUTION)."""
        ids = self.samples[i][5]
        k = next((j for j, f in enumerate(ids) if self.boundary[f]), len(ids))
        return ids[:k]

    def owner(self, i: int) -> str:
        """`perf_read.owner`, cached."""
        if i in self._owner:
            return self._owner[i]
        ids = self.samples[i][5]
        kernel = sum(self.kernel[f] for f in ids)
        if any(self.park[f] for f in ids[:kernel]):
            name = pr.WAIT_LOCK if any(self.lock[f] for f in ids[kernel:kernel + 6]) else pr.WAIT_PARK
        elif ids and self.lock[ids[0]]:
            name = pr.WAIT_LOCK
        else:
            cut = self.cut(i)
            rule = min((self.owner_rule[f] for f in cut), default=NONE)
            if rule < NONE:
                name = pr.OWNERS[rule][0]
            else:
                found = next((self.runtime_rule[f] for f in ids if self.runtime_rule[f] < NONE), None)
                if found is not None:
                    name = pr.RUNTIME[found][0]
                else:
                    frames = [self.table[f] for f in ids[:1]]
                    name = pr.first(pr.UNOWNED, frames) or pr.UNOWNED[-1][0]
        self._owner[i] = name
        return name

    def waiting(self, i: int) -> bool:
        return self.owner(i).startswith("wait:")

    def in_narrow(self, i: int) -> bool:
        """The chain, cut at its innermost boundary, passes through Avian's narrow phase."""
        return any(self.narrow[f] for f in self.cut(i))

    def tick_of(self, i: int) -> int | None:
        at = self.samples[i][4]
        k = bisect.bisect_left(self.ends, at)
        return k if k < len(self.ends) and self.starts[k] <= at else None

    def rec_s(self, i: int) -> float:
        return self.samples[i][4] - self.zero

    def nearest_other(self, i: int, cpu: int) -> int:
        times = self.cpu_times[cpu]
        at = self.samples[i][4]
        k = min(bisect.bisect_left(times, at), len(times) - 1)
        best = min((j for j in (k - 1, k) if j >= 0), key=lambda j: abs(times[j] - at))
        return self.by_cpu[cpu][best]

    def has(self, i: int, pattern: re.Pattern, cut: bool = False) -> bool:
        ids = self.cut(i) if cut else self.samples[i][5]
        return any(pattern.search(self.table[f]) for f in ids)
