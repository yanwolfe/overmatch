"""The wall's foot census reader (the game's environment destruction model, game state only).

python3 read_census.py <census jsonl>...

Each census (run_census.sh) lists every law chunk of a placed construction with a hull corner under
the ground (`HeightGrid::height_at`), its depth there (`deepest`, the lowest corner's; `shallowest`,
the highest corner's, negative above the ground), its centroid's height against the ground under
it, and whether the soil holds it (`buried`, decided at spawn by `Site::covers`). Per bake and per
asset: the chunks under the ground, those that straddle it (corners on both sides), those held, the
rule read back (held exactly when the centroid is at or under the ground), and how deep the chunks
the soil does not hold reach.
"""
import json
import sys
from collections import defaultdict


def pct(xs, q):
    xs = sorted(xs)
    if not xs:
        return float('nan')
    return xs[min(len(xs) - 1, int(round(q * (len(xs) - 1))))]


def read(path):
    chunks, constructions, bake = [], [], None
    for line in open(path):
        d = json.loads(line)
        if 'census' in d:
            bake = d['bake'] or 'shipped'
        elif 'chunk' in d:
            chunks.append(d)
        elif 'construction' in d:
            constructions.append(d)
    return bake, chunks, constructions


for path in sys.argv[1:]:
    bake, chunks, constructions = read(path)
    print(f"== {path.rsplit('/', 1)[-1]}: bake {bake}, {len(constructions)} constructions")
    per = defaultdict(lambda: {'n': 0, 'chunks': 0, 'under': 0, 'held': 0})
    for c in constructions:
        a = per[c['asset']]
        a['n'] += 1
        a['chunks'] += c['chunks']
        a['under'] += c['under']
        a['held'] += c['held']
    by_asset = defaultdict(list)
    for c in chunks:
        by_asset[c['asset']].append(c)
    for asset, a in sorted(per.items()):
        cs = by_asset.get(asset, [])
        straddle = [c for c in cs if c['shallowest'] < 0]
        under = [c for c in cs if c['shallowest'] >= 0]
        loose = [c for c in cs if not c['buried']]
        held_straddle = sum(1 for c in straddle if c['buried'])
        rule = sum(1 for c in cs if c['buried'] != (c['centroid_y'] <= c['ground_at_centroid']))
        anchored = sum(1 for c in cs if c['anchored'])
        anchored_loose = sum(1 for c in loose if c['anchored'])
        print(f"  {asset:22s} x{a['n']:3d}: {a['chunks']} chunks, {a['under']} reach under the ground "
              f"({len(under)} wholly, {len(straddle)} straddling), {a['held']} held "
              f"({held_straddle} of the straddling); rule broken by {rule}; ground-jointed {anchored} "
              f"({anchored_loose} not held)")
        if loose:
            d = [c['deepest'] for c in loose]
            m = [c['kg'] for c in loose]
            print(f"      not held: {len(loose)}, deepest corner under the ground m: median {pct(d, 0.5):.3f}, "
                  f"p90 {pct(d, 0.9):.3f}, max {max(d):.3f}; centroid above the ground m: median "
                  f"{pct([c['centroid_y'] - c['ground_at_centroid'] for c in loose], 0.5):.3f}; kg median {pct(m, 0.5):.0f}")
        held = [c for c in cs if c['buried']]
        if held:
            print(f"      held: {len(held)}, centroid under the ground m: median "
                  f"{pct([c['ground_at_centroid'] - c['centroid_y'] for c in held], 0.5):.3f}, max "
                  f"{max(c['ground_at_centroid'] - c['centroid_y'] for c in held):.3f}; highest corner above "
                  f"the ground m: max {max(-c['shallowest'] for c in held):.3f}")
