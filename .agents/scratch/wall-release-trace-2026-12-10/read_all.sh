#!/bin/bash
# The wall-release trace's cited readings (the game's environment destruction model, game state
# only), from the runs `run_batch.sh` leaves in the bay's tmp/trace/runs/. Ticks and entities are
# each run's own: a block's first step and the presser named in the report.
set -euo pipefail
out=$(cd "$(dirname "$0")" && pwd)
bay=$(cd "$out/../../.." && pwd)
read=$out/read_trace.py
cd "$bay/tmp/trace/runs"
python3 "$read" case end-2-full-32-stock-trace.jsonl end-2-full-32-stock.jsonl 493 6388 > "$out/case-end-32.txt"
python3 "$read" case end-2-full-128-stock-trace.jsonl end-2-full-128-stock.jsonl 1742 6388 > "$out/case-end-128.txt"
python3 "$read" case face-0-full-32-stock-trace.jsonl face-0-full-32-stock.jsonl 433 6636 6655 > "$out/case-face-32.txt"
python3 "$read" case end-2-full-32-d-trace.jsonl end-2-full-32-d.jsonl 412 6388 > "$out/case-end-32-d.txt"
python3 "$read" case face-0-full-32-d-trace.jsonl face-0-full-32-d.jsonl 412 6622 6641 > "$out/case-face-32-d.txt"
{
  python3 "$read" held end-2-full-32-stock-trace.jsonl 492 6214
  python3 "$read" held end-2-full-128-stock-trace.jsonl 1741 6214
  python3 "$read" held face-0-full-32-stock-trace.jsonl 432 6422 3
  python3 "$read" warmed end-2-full-32-a-trace.jsonl 413
  python3 "$read" warmed end-2-full-128-a-trace.jsonl 1731
  python3 "$read" warmed face-0-full-32-a-trace.jsonl 414
} > "$out/held.txt"
python3 "$read" whatif \
  end-2-full-32-stock.jsonl end-2-full-32-a.jsonl end-2-full-32-b.jsonl end-2-full-32-c.jsonl end-2-full-32-d.jsonl \
  end-2-full-128-stock.jsonl end-2-full-128-a.jsonl end-2-full-128-b.jsonl end-2-full-128-c.jsonl end-2-full-128-d.jsonl \
  face-0-full-32-stock.jsonl face-0-full-32-a.jsonl face-0-full-32-b.jsonl face-0-full-32-c.jsonl face-0-full-32-d.jsonl \
  > "$out/whatif.txt"
python3 "$out/../wall-release-probe-2026-12-10/read_release.py" second \
  face-0-full-32-stock.jsonl face-0-full-32-a.jsonl face-0-full-32-b.jsonl face-0-full-32-c.jsonl face-0-full-32-d.jsonl \
  > "$out/second.txt"
# The foot census of the 0.5 m bake (the wall-release probe's run_census.sh): the support cells.
grep '"instance":"house_0026"' "$bay/tmp/probe/census/census-p0.5.jsonl" \
  | grep -E '"chunk":(8|11|83|92),' > "$out/cells.txt"
