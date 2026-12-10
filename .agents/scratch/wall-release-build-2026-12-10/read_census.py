"""The wall-release build's census reader (the game's environment destruction model, game state only).

python3 read_census.py <census jsonl>...

Per file and asset: chunks reaching under the ground, by class (clear, buried, footed) and a footed
chunk's hold (its baked anchors, or a seam foot); the anchored-seat share, footed chunks held by
baked anchors over all footed; an anchored one's seat depth under the ground against its part's
height over it; a seam foot's area against the baked joints born separated under its cut; the
deepest part corner under the ground; and per construction its greatest change of slope.
"""
import json
import statistics
import sys


def q(xs, f):
    if not xs:
        return '-'
    xs = sorted(xs)
    return f'{xs[min(len(xs) - 1, int(f * len(xs)))]:.3f}'


for path in sys.argv[1:]:
    rows, constructions = [], []
    head = None
    for line in open(path):
        d = json.loads(line)
        if 'census' in d:
            head = d
        elif 'chunk' in d:
            rows.append(d)
        elif 'ordinal' in d:
            constructions.append(d)
    print(f"== {path}: bake {head['bake'] or 'shipped'}, {len(constructions)} constructions")
    assets = sorted({c['asset'] for c in constructions})
    for asset in assets:
        cs = [c for c in constructions if c['asset'] == asset]
        rs = [r for r in rows if r['asset'] == asset]
        n = len(cs)
        total = {k: sum(c[k] for c in cs) for k in ('chunks', 'under', 'clear', 'buried', 'footed_anchor', 'footed_seam', 'born_separated')}
        footed = total['footed_anchor'] + total['footed_seam']
        share = total['footed_anchor'] / footed if footed else None
        anchored = [r for r in rs if r['class'] == 'footed' and r['hold'] == 'anchor']
        seats = [r['seat'] for r in anchored if r['seat'] is not None]
        ratios = [r['seat'] / r['part_high'] for r in anchored if r['seat'] is not None and r['part_high'] > 0]
        seams = [r for r in rs if r['class'] == 'footed' and r['hold'] == 'seam']
        areas = [r['foot_area'] / r['under_cut_area'] for r in seams if r['under_cut_area'] > 0]
        bare = sum(1 for r in seams if r['under_cut_area'] == 0)
        deepest = [r['part_deepest'] for r in rs if r['class'] == 'footed']
        slopes = [c['slope_change'] for c in cs]
        print(f"  {asset:22s} x{n:3d}: {total['chunks']} chunks, {total['under']} reach under the ground: "
              f"{total['clear']} clear, {total['buried']} buried, {footed} footed ({total['footed_anchor']} on "
              f"anchors, {total['footed_seam']} on a seam foot); anchored-seat share "
              f"{'-' if share is None else f'{share:.3f}'}; {total['born_separated']} joints born separated")
        if seats:
            print(f"      anchored: seat under the ground m median {q(seats, 0.5)} max {q(seats, 1.0)}; "
                  f"seat over the part's height median {q(ratios, 0.5)} p90 {q(ratios, 0.9)} max {q(ratios, 1.0)}")
        if seams:
            print(f"      seam feet: area over the joints born under the cut median {q(areas, 0.5)} p10 "
                  f"{q(areas, 0.1)} p90 {q(areas, 0.9)}; {bare} with no such joint")
        if deepest:
            print(f"      part's deepest corner under the ground m: median {q(deepest, 0.5)} max {q(deepest, 1.0)}")
        print(f"      greatest change of slope under it: median {q(slopes, 0.5)} max {q(slopes, 1.0)}")
    for c in constructions:
        if c['construction'] == 'house_0026':
            print(f"  house_0026: {c}")
