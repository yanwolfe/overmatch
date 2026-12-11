"""The broad-phase peak probe's starts (the game's track physics on loose building pieces, game state
only): bp_table.py <label> <bp jsonl>.

Per start, the step with the most broad-phase candidates and its columns: the moved proxies the
broad phase starts from, how many are loose pieces' (proxies and bodies), the pieces thawed and
woken in that step, awake and frozen; then the steps around it, and the steps that thawed pieces.
"""
import json
import sys

label, path = sys.argv[1], sys.argv[2]
rows = [json.loads(line) for line in open(path)]
rows.sort(key=lambda r: (r["case"], r["seed"]))


def step(s):
    return (
        f'{s["tick"]:4d} cand {s["candidates"]:6d} contacts {s["contacts"]:5d} moved {s["moved_proxies"]:4d} '
        f'(pieces {s["moved_piece_proxies"]:4d} proxies, {s["moved_piece_bodies"]:4d} bodies) '
        f'thawed {s["thawed"]:4d} woken {s["woken"]:4d} awake {s["awake"]:4d} frozen {s["frozen"]:4d} '
        f'fastest {s["fastest"]:.2f} hull_z {s["hull_z"]:+.2f}'
    )


print(
    "| Arm | Drive | Seed | Pieces | Frozen at start | Steps | Crossed | Candidates mean / p50 / p99 | "
    "Peak (tick) | Moved proxies at peak (pieces', bodies) | Thawed / woken at peak | Awake / frozen at peak |"
)
print("|---|---|---|---|---|---|---|---|---|---|---|---|")
for r in rows:
    p = r["top"][0]
    print(
        f'| {label} | {r["case"]} | {r["seed"]} | {r["pieces"]} | {r["frozen_at_start"]} | {r["steps"]} | '
        f'{r["crossed"]} | {r["candidates_mean"]:.0f} / {r["candidates_p50"]} / {r["candidates_p99"]} | '
        f'{p["candidates"]} ({p["tick"]}) | {p["moved_proxies"]} ({p["moved_piece_proxies"]}, '
        f'{p["moved_piece_bodies"]}) | {p["thawed"]} / {p["woken"]} | {p["awake"]} / {p["frozen"]} |'
    )
print()
for r in rows:
    print(f'== {label} {r["case"]} seed {r["seed"]}: top five steps')
    for s in r["top"]:
        print("  ", step(s))
    print("   around the peak:")
    for s in r["around_peak"]:
        print("  ", step(s))
    thaws = r["thaw_steps"]
    print(f"   {len(thaws)} steps thawed pieces; the five largest:")
    for s in sorted(thaws, key=lambda s: -s["thawed"])[:5]:
        print("  ", step(s))
