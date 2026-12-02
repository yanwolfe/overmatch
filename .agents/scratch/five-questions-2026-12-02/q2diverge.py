"""q2diverge.py BASE_DRIVE OTHER_DRIVE... : the first recorder tick at which each drive's world
differs from the base drive's, by the step's own counts (contact-graph pairs, touching pairs,
contact points, contact records), and how many ticks they share. The belts' terrain samples are
left out: they differ between any two drives near tick 30 (240 against 120) without the world
departing. Game state only."""

import gzip
import json
import sys
from pathlib import Path


def counts(folder):
    lines = json.load(gzip.open(Path(folder) / "ticks.json.gz", "rt"))
    rows = sorted((t for line in lines for t in line["ticks"]), key=lambda t: t["tick"])
    return {r["tick"]: (r["avian"]["pairs"], r["avian"]["touching_pairs"], r["avian"]["points"],
                        r["work"].get("contact_records", 0)) for r in rows}


base = counts(sys.argv[1])
for folder in sys.argv[2:]:
    other = counts(folder)
    common = sorted(set(base) & set(other))
    first = next((k for k in common if base[k] != other[k]), None)
    same = sum(base[k] == other[k] for k in common)
    print(f"{Path(folder).parent.name}/{Path(folder).name}: {same} of {len(common)} ticks equal to the base; first "
          f"difference at tick {first}: base {base.get(first)} against {other.get(first)}")
