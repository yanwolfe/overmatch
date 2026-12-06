#!/usr/bin/env bash
# The single-piece runs: brick and block, 1, 4, 16 and 64 times their mass and inertia, three nudges,
# the pivot and the 1 and 5 m/s straights. Run from the bay's root, on c5b10112a, after
# `scripts/serial-cargo test --profile perf --lib --features dev_ui,bitprobe --no-run` (its hash below).
set -euo pipefail
bin=target/perf/deps/overmatch-33f64f780127ece9
cases=under/brick,straight-1/brick,straight-5/brick,under/block,straight-1/block,straight-5/block
for scale in 1 4 16 64; do
  for nudge in 0 0.5 -0.5; do
    while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do sleep 30; done
    OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 \
      THROW_CASES=$cases THROW_DENSITY=$scale THROW_NUDGE_MM=$nudge \
      "$bin" headless_test::track_scorecard::throw_probe::throw_probe --exact --ignored --nocapture \
      > "tmp/throw/s${scale}_n${nudge}.log" 2>&1
    echo "done scale $scale nudge $nudge"
  done
done
