"""Every piece kill line 1 reads over, with its clause and what it carried into the step.
python3 over.py [-q] <census jsonl or -> <start jsonl>...

Per piece over 2V + g dt at its first step (a release) or its hull step (`read_build.py` owns both
readings): the clause, kg, parent, chunks freed by the contact law, its chunks' classes where the
census has them, V and its source, its fastest chunk at the step's end and the step before, the
hull's speed, and the step's contacts by kind (points, deepest overlap m, impulse on it N·s, pair
energy J). Each is sorted by what it brought into the step: `release` (a released piece's first
step), `born on the hull` (a split's child whose first step the hull touches), `carried` (the step
before, its fastest chunk already passed the line), `gained` (it did not), `woke` (no row the step
before: asleep). Ends with the count of each, over the starts given; -q prints the counts only."""
import json
import sys
from collections import Counter

sys.path.insert(0, sys.path[0])
from read_build import G, Start, norm  # noqa: E402

args = sys.argv[1:]
quiet = args[0] == '-q'
if quiet:
    args = args[1:]
classes = {}
if args[0] != '-':
    for line in open(args[0]):
        d = json.loads(line)
        if 'chunk' in d and d['instance'] == 'house_0026':
            classes[d['chunk']] = d['class'] + '/' + d['hold']
counts = Counter()
for path in args[1:]:
    s = Start(path)
    g_dt = G * s.dt
    for b in s.births:
        rows = s.rows(b)
        if not rows:
            continue
        first = rows[0] if rows[0][0] == b['step'] and b['parent'] == -1 else None
        hull = next(((st, r) for st, r in rows if 'hull' in r[9] or 'run' in r[9]), None)
        seen = set()
        for clause, pick in (('release', first), ('hull step', hull)):
            if pick is None or pick[0] in seen:
                continue
            seen.add(pick[0])
            step, r = pick
            v, _ = s.reference(step, r)
            line = 2 * v + g_dt if v is not None else None
            if line is None or r[6] <= line:
                continue
            before = next((rr for st, rr in rows if st == step - 1), None)
            if clause == 'release':
                kind = 'release'
            elif step == b['step']:
                kind = 'born on the hull'
            elif before is None:
                kind = 'woke'
            else:
                kind = 'carried' if before[6] > line else 'gained'
            counts[kind] += 1
            if quiet:
                continue
            kinds = {k: [x[0], round(x[1], 3), round(norm(x[2])), round(x[4], 1)] for k, x in r[9].items()}
            chunk_classes = sorted({classes.get(c, 'above') for c in b['chunks']})
            print(f"{s.arm}-{s.bake}-{s.drive} {kind}, {clause} +{step - s.first}: piece {b['birth']} {r[1]:.0f} kg "
                  f"parent {b['parent']} freed {b['freed']} chunks {len(b['chunks'])} {chunk_classes}: fastest "
                  f"{r[6]:.2f} (before {f'{before[6]:.2f}' if before else '-'}) V {v:.2f} "
                  f"({'push' if r[10] is not None else 'hull'}), hull {s.hull_speed(step):.2f}, x {r[6] / line:.2f}; {kinds}")
print(dict(counts))
