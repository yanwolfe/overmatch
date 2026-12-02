"""census.py CENSUS_LINES TICKS_JSON_GZ : the census probe's lines (`OVERMATCH_CENSUS=1`, every 32nd
tick; CENSUS_LINES holds only the journal's `census: tick ...` text) beside the felled houses and
frozen pieces at that moment (questions 4 and 5 of `hosted-profile-five-questions-2026-12-02.md`).
Game state only.

A census line counts, at one tick: bodies by type; colliders by the type of the body they belong to
(`coll_s`, `coll_d`, `coll_k`; a body that is its own collider counts as the body); colliders that
are children (`ChildOf`) and disabled; entities with a `Transform`, children and parents; the four
collider trees' proxies; and, since the previous tick, the entities whose `Transform`,
`GlobalTransform`, `Position`, `Rotation`, `ColliderTransform`, `Collider`, tree key or tree-changed
mark changed, by the same kinds. The probe numbers its own FixedLast runs from the server's start;
`census_offset.py` finds the constant that maps them onto the recorder's ticks.

Prints, per felled-house count, the last census line at a quiet recorder tick (no awake piece)
before the next house falls, with each count's step from the previous house; then, per freeze
group, the census line before its first freeze and after its last, with the colliders the
recorder counted added since the group before.
"""

from __future__ import annotations

import gzip
import json
import re
import sys

LINE = re.compile(r"census: tick (\d+) (.*)$")
GROUP = re.compile(r"(\w+)\[([^\]]*)\]")
PLAIN = re.compile(r"(sleeping|colliders_child|colliders_disabled|transforms_child|transforms_parent) (\d+)")
TREES = re.compile(r"trees d/k/s/st (\d+)/(\d+)/(\d+)/(\d+)")
SHOWN = ("bodies.body_s", "bodies.body_d", "colliders.coll_s", "colliders.coll_d", "colliders_child", "sleeping",
         "ch_global.coll_s", "ch_position.coll_s", "ch_collider_transform.coll_s", "ch_proxy_key.coll_s",
         "ch_tree_changed.body_s", "ch_global.other")


def parse(rest: str) -> dict[str, int]:
    out: dict[str, int] = {}
    for name, value in PLAIN.findall(rest):
        out[name] = int(value)
    t = TREES.search(rest)
    for k, v in zip(("tree_dynamic", "tree_kinematic", "tree_static", "tree_standalone"), t.groups()):
        out[k] = int(v)
    for group, body in GROUP.findall(rest):
        for part in filter(None, body.split(",")):
            k, v = part.split("=")
            out[f"{group}.{k}"] = int(v)
    return out


def main() -> int:
    from census_offset import offset

    off = offset(sys.argv[1], sys.argv[2])
    shift = off.start  # census tick = recorder tick + shift (or shift + 1; the probe's 32-tick grid hides which)
    census = {}
    for line in open(sys.argv[1]):
        m = LINE.search(line)
        if m:
            census[int(m[1]) - shift] = parse(m[2])
    lines = json.load(gzip.open(sys.argv[2], "rt"))
    by_tick, rows = {}, {}
    for line in lines:
        felled = sum(1 for t in line["targets"] if t["falls"] > 0)
        frozen = sum(t["frozen"] for t in line["targets"])
        for t in line["ticks"]:
            by_tick[t["tick"]] = (felled, frozen, t["awake"])
            rows[t["tick"]] = t
    print(f"census tick = recorder tick + {off.start}..{off.stop - 1}; {len(census)} census lines")
    quiet = {}
    for n in sorted(census):
        if n in by_tick and by_tick[n][2] == 0:
            quiet[by_tick[n][0]] = (n, by_tick[n][1], census[n])
    print("per felled house, the last quiet census line (recorder tick, frozen pieces), then each count; "
          "the step from the house before in brackets")
    prev = None
    for h in sorted(quiet):
        n, frozen, c = quiet[h]
        cells = []
        for k in SHOWN:
            v = c.get(k, 0)
            cells.append(f"{k} {v}" + (f" ({v - prev.get(k, 0):+d})" if prev is not None else ""))
        print(f"  {h} houses (tick {n}, frozen {frozen}): " + "; ".join(cells))
        prev = c
    print("per freeze group: census before and after; colliders added since the group before")
    groups: list[list[int]] = []
    for t in sorted(rows):
        k = rows[t]["work"].get("froze_pieces", 0)
        if k:
            if groups and t - groups[-1][1] <= 8:
                groups[-1][1], groups[-1][2] = t, groups[-1][2] + k
            else:
                groups.append([t, t, k])
    ticks = sorted(census)
    last = 0
    for first, end, pieces in groups:
        before = max(n for n in ticks if n < first)
        after = min(n for n in ticks if n > end + 1)
        added = sum(rows[t]["work"].get("colliders_added", 0) for t in range(last + 1, end + 1) if t in rows)
        prepared = sum(rows[t]["work"].get("prepared_bodies", 0) for t in range(last + 1, end + 1) if t in rows)
        b, a = census[before], census[after]
        pubs = ", ".join(f"{rows[t]['phases_us']['publication_ecs_us'] / 1e3:.2f}" for t in range(first, end + 1)
                         if rows.get(t, {}).get("work", {}).get("froze_pieces", 0))
        print(f"  freezes {first}..{end}: {pieces} pieces, publication_ecs {pubs} ms; colliders added since the group "
              f"before {added} on {prepared} bodies; census {before} -> {after}: static bodies "
              f"{b.get('bodies.body_s', 0)} -> {a.get('bodies.body_s', 0)}, static colliders {b.get('colliders.coll_s', 0)} -> "
              f"{a.get('colliders.coll_s', 0)}, dynamic bodies {b.get('bodies.body_d', 0)} -> {a.get('bodies.body_d', 0)}, "
              f"dynamic colliders {b.get('colliders.coll_d', 0)} -> {a.get('colliders.coll_d', 0)}")
        last = end
    return 0


if __name__ == "__main__":
    sys.exit(main())
