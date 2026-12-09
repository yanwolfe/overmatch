#!/bin/bash
# The wall-release trace's second round, its cited readings (the game's environment destruction
# model, game state only), from the runs `run_batch.sh runs.txt` leaves in the bay's tmp/trace2/runs/
# and the foot census of the 0.5 m bake (the wall-release probe's run_census.sh). vanish.txt reads
# tmp/trace2/vanish/ too: the (e) and (g) starts of the instrument without the departure's unburial
# (`bounded::depart`), run the same way.
set -euo pipefail
out=$(cd "$(dirname "$0")" && pwd)
bay=$(cd "$out/../../.." && pwd)
census=$bay/tmp/probe/census/census-p0.5.jsonl
runs=$bay/tmp/trace2/runs
python3 -B "$out/read_arms.py" table "$runs" "$census" > "$out/table.txt"
python3 -B "$out/read_arms.py" over "$runs" "$census" > "$out/over.txt"
python3 -B "$out/read_arms.py" first "$runs" "$census" > "$out/first.txt"
python3 -B "$out/read_hold.py" "$runs" "$census" > "$out/hold.txt"
python3 -B "$out/read_arms.py" chunk "$runs" "$census" 3 > "$out/sill.txt"
# The stock end-2 start, run again on the instrument as committed into tmp/trace2/confirm/
# (`run_trace.sh end-2-full stock <that dir>`), against the run read, made before the audit and the
# unburial were added.
python3 -B "$out/read_same.py" "$runs/end-2-full-stock.jsonl" "$bay/tmp/trace2/confirm/end-2-full-stock.jsonl" \
  "$runs/end-2-full-stock-trace.jsonl" "$bay/tmp/trace2/confirm/end-2-full-stock-trace.jsonl" > "$out/same.txt"
{
  echo '== the (e) and (g) starts without the unburial'
  python3 -B "$out/read_vanish.py" "$bay/tmp/trace2/vanish"
  echo '== the runs read'
  python3 -B "$out/read_vanish.py" "$runs"
} > "$out/vanish.txt"
