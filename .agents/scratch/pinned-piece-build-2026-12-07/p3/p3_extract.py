"""P3: the SOFTRUN records as JSONL, and the fastest throw's step for the three fastest starts."""
import json
import sys

sys.path.insert(0, ".agents/scratch/track-contact-slice-2-2026-12-05")
from probe_table import load  # noqa: E402

rows = load("tmp/p3.log")
out = ".agents/scratch/pinned-piece-build-2026-12-07/p3"
with open(out + "/softrun.jsonl", "w") as f:
    for row in rows:
        f.write(json.dumps(row) + "\n")
throws = sorted(
    (r for r in rows if r.get("throw")),
    key=lambda r: -(sum(v * v for v in r["throw"]["v_after"]) ** 0.5),
)
with open(out + "/fastest-throws.txt", "w") as f:
    for r in throws[:3]:
        t = r["throw"]
        speed = sum(v * v for v in t["v_after"]) ** 0.5
        f.write(f"{r['case']} seed {r['seed']}: tick {t['tick']}, mass {t['mass']:.2f} kg, "
                f"{speed:.1f} m/s after (v_before {t['v_before']}), spin {t['w_after']:.1f} rad/s, "
                f"run law before {t['law_before_n']} N, now {t['law_now_n']} N\n")
        for pair in t["pairs"]:
            f.write(f"    {json.dumps(pair)}\n")
print(len(rows), "records")
print(open(out + "/fastest-throws.txt").read()[:3000])
