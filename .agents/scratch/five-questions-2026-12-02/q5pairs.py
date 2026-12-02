"""q5pairs.py CACHE_DIR DRIVE_DIR... : per freeze tick, the pieces frozen against the contact-graph
edges the freeze removed (the recorder's `avian.pairs`, every edge touching or not, the tick before
against the tick after) and the samples in each observer the freeze's commands set off (question 5
of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

Observers, by the frame that names them:
- `ColliderOf` re-insert: the insert of `ColliderOf` with its `on_discard` / `on_insert` hooks
  (Avian's `on_collider_body_changed::<RigidBody, true>` re-inserts `ColliderOf` on each collider of
  a body whose `RigidBody` is inserted; the discard hook removes it from `RigidBodyColliders`, a
  `Vec`, by `rposition`);
- tree move: `collider_tree/update.rs` under `Insert<RigidBody>` (the proxy leaves the dynamic tree
  and is inserted into the static tree);
- contact removal: `remove_body_on<Insert<RigidBody>>` (every contact-graph edge of the body's
  colliders removed; `StableGraph::remove_edge` walks the other end's edge list);
- islands: `SleepIslands` / `WakeIslands` command applies;
- the rest of the freeze tick's publication.
"""

from __future__ import annotations

import collections
import os
import statistics
import sys
from pathlib import Path

from perfcache import Drive

GROUPS = (("ColliderOf re-insert", ("ColliderOf as bevy_ecs::relationship::Relationship>::on_discard",
                                     "ColliderOf as bevy_ecs::relationship::Relationship>::on_insert",
                                     "insert_with_caller::<avian3d::collision::collider::collider_hierarchy::ColliderOf>")),
          ("contact removal", ("remove_body_on<bevy_ecs::lifecycle::Insert<avian3d::dynamics::rigid_body::RigidBody>>",)),
          ("tree move", ("avian3d::collider_tree::update::{impl#1}::build::{clo",)),
          ("islands", ("SleepIslands as bevy_ecs", "WakeIslands as bevy_ecs")),
          ("freeze system", (" @src/debris/freeze.rs",)))


def group(frames: list[str]) -> str:
    for name, keys in GROUPS:
        if any(k in f for f in frames for k in keys):
            return name
    if any("insert_with_caller<(avian3d::dynamics::rigid_body::RigidBody" in f for f in frames):
        return "the rest of the switch insert"
    return "elsewhere"


def main() -> int:
    cache_dir = Path(sys.argv[1])
    period_us = 1e6 / float(os.environ.get("OM_PERF_HZ", "1999"))
    for folder in sys.argv[2:]:
        d = Drive(Path(folder), cache_dir)
        by_tick = collections.defaultdict(list)
        for i in range(len(d.samples)):
            if d.is_server(i):
                k = d.tick_of(i)
                if k is not None:
                    by_tick[k].append(i)
        freeze = [k for k, r in enumerate(d.rows) if r["work"].get("froze_pieces", 0) > 0]
        print(f"== {Path(folder).parent.name}/{Path(folder).name}: per freeze tick (us of samples a group)")
        names = [g for g, _ in GROUPS] + ["the rest of the switch insert", "elsewhere"]
        out = []
        for k in freeze:
            r = d.rows[k]
            # The freeze runs after the step: tick k's step counted the pairs before it, k + 1's after.
            before, after = r["avian"]["pairs"], d.rows[k + 1]["avian"]["pairs"]
            c = collections.Counter(group(d.frames(i)) for i in by_tick[k])
            pub = r["phases_us"]["publication_ecs_us"]
            out.append((r["work"]["froze_pieces"], before - after, pub, c))
            print(f"   tick {r['tick']}: froze {r['work']['froze_pieces']}, pairs {before} -> {after} (removed "
                  f"{before - after}), publication_ecs {pub:.0f} us; "
                  + ", ".join(f"{g} {c[g] * period_us:.0f}" for g in names if c[g]))
        big = [o for o in out if o[0] >= 10]
        print(f"   the {len(big)} freezes of ten pieces or more: publication_ecs mean "
              f"{statistics.fmean(o[2] for o in big):.0f} us; by group, us a freeze (samples): "
              + ", ".join(f"{g} {sum(o[3][g] for o in big) * period_us / len(big):.0f} ({sum(o[3][g] for o in big)})"
                          for g in names))
    return 0


if __name__ == "__main__":
    sys.exit(main())
