#!/usr/bin/env bash
# The follow-up: each phase's fastest piece, the first 12 seeds of both drives, at 1 and 16 times.
# Run from the bay's root, on c5b10112a, after the perf test build (run_throw.sh).
set -euo pipefail
bin=target/perf/deps/overmatch-33f64f780127ece9
for scale in 16 1; do
  while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do sleep 30; done
  start=$(date +%s)
  OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 PIECE_MASS_SCALE=$scale SOFTRUN_SEEDS=12 \
    "$bin" headless_test::track_scorecard::soft_run_probe::soft_run_probe --exact --ignored --nocapture \
    > "tmp/heap/phase-${scale}.log" 2>&1 || echo "scale $scale: the probe failed"
  echo "done scale $scale in $(( $(date +%s) - start )) s"
done
