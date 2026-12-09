#!/usr/bin/env bash
# The heap check (the game's track and rubble physics, game state only): the 48-start heap probe's
# first 12 seeds of the pivot and the straight on each named bake, every loose piece at its own
# mass. Run from the bay's root on 4d1e39f3d, after
# `scripts/serial-cargo test --locked --profile perf --lib --features dev_ui,bitprobe --no-run`;
# its binary is the first argument. `today` runs the shipped bake, to check the tree against the
# mass-scaling lane's phase-1.jsonl.
#
#   usage: run_heap.sh <test binary> <label>=<bake or today>...
set -euo pipefail
bin=$1
shift
for job in "$@"; do
  label=${job%%=*}
  bake=${job#*=}
  while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do sleep 30; done
  start=$(date +%s)
  if [ "$bake" = today ]; then
    OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 SOFTRUN_SEEDS=12 \
      "$bin" headless_test::track_scorecard::soft_run_probe::soft_run_probe --exact --ignored \
      --nocapture > "tmp/heap/heap-$label.log" 2>&1 || echo "$label: the probe failed"
  else
    OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 SOFTRUN_SEEDS=12 \
      OVERMATCH_CONSTRUCTION_BAKE="$bake" \
      "$bin" headless_test::track_scorecard::soft_run_probe::soft_run_probe --exact --ignored \
      --nocapture > "tmp/heap/heap-$label.log" 2>&1 || echo "$label: the probe failed"
  fi
  echo "done $label in $(( $(date +%s) - start )) s"
done
