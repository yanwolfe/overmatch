#!/usr/bin/env bash
# The heap runs: the 48-start probe's pivot and straight, every loose piece at 1 and 16 times its
# mass and inertia. Run from the bay's root, after the perf test build (run_throw.sh). These runs
# came before c5b10112a gained its per-phase throw records; on c5b10112a every other reading is the
# same (phase_read.py checks it on 24 starts per scale).
set -euo pipefail
bin=target/perf/deps/overmatch-33f64f780127ece9
for scale in 1 16; do
  while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do sleep 30; done
  start=$(date +%s)
  OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 PIECE_MASS_SCALE=$scale \
    "$bin" headless_test::track_scorecard::soft_run_probe::soft_run_probe --exact --ignored --nocapture \
    > "tmp/heap/heap-${scale}.log" 2>&1 || echo "scale $scale: the probe failed"
  echo "done scale $scale in $(( $(date +%s) - start )) s"
done
