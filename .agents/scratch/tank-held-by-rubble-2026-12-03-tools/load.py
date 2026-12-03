import json, math


def load(path):
    rows = []
    for line in open(path):
        try:
            rows.append(json.loads(line))
        except ValueError:
            pass
    by = {}
    for r in rows:
        by.setdefault(r['e'], []).append(r)
    out = {}
    for e, rs in by.items():
        origin = None
        for r in rs:
            if origin is None and r['cmd'][0] != 0:
                origin = r['pos']
            r['d'] = math.dist(r['pos'], origin) if origin else 0.0
        out[e] = rs
    return out
