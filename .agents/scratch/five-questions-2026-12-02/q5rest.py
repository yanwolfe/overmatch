"""q5rest.py CACHE_DIR DRIVE_DIR... : inside the large freezes' switch insert (the freeze's
`insert((RigidBody::Static, ...))` command), outside the three named observers, the observer or
hook each sample runs, named by the innermost observer runner, hook or command frame. Game state
only."""

import collections
import re
import sys
from pathlib import Path

from perfcache import Drive
from q5pairs import group

KIND = re.compile(r"(observer_system_runner::<([^,]*), |trigger_on_[a-z_]+|<([A-Za-z_:<>]+) as bevy_ecs::system::commands::command::Command>::apply|BundleRemover>::remove|BundleInserter|move_entity|insert<)")

for folder in sys.argv[2:]:
    d = Drive(Path(folder), Path(sys.argv[1]))
    big = {k for k, r in enumerate(d.rows) if r["work"].get("froze_pieces", 0) >= 10}
    c = collections.Counter()
    for i in range(len(d.samples)):
        if not d.is_server(i) or d.tick_of(i) not in big:
            continue
        fr = d.frames(i)
        if group(fr) != "the rest of the switch insert":
            continue
        at = next(k for k, f in enumerate(fr) if "insert_with_caller<(avian3d::dynamics::rigid_body::RigidBody" in f)
        named = [f for f in fr[:at] if KIND.search(f) or "observer" in f]
        key = named[-1] if named else fr[0]
        key = re.sub(r"bevy_ecs::[a-z_:]*", "", key.split(" @")[0])
        c[key[:200]] += 1
    print(f"== {Path(folder).name}: {sum(c.values())} samples")
    for k, v in c.most_common(12):
        print(f"   {v:3d}  {k}")
