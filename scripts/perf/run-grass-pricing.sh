#!/bin/zsh
# What last year's straw costs a frame on LOW (#552); OFFSCREEN=1 throughout.
# Usage: BIN=<directory holding overmatch> scripts/perf/run-grass-pricing.sh <out-dir>
# Knobs: BIN (required), ASSET_ROOT, DURATION_S (default 60 s), WARMUP_S (15 s), COOLDOWN_S (5 s), all
# ASSUMED; run-ablation.sh owns the gates.
#
# Two views, held for a whole run by a capture plan that takes no frame in it, both under one sky:
# `typical`, along the lane between fields, and `bank`, the eye 2.2 m over the foot of the lane's steep
# bank, in the thickest straw of the map (DERIVED: 86,000 triangles of it in the picture, where the median
# of 160 random views 5 m up has about 20,000).
# Two questions of each: `off` is the straw taken away, tufts and paint (SPIKE_ABLATE=terrain_grass), and
# `fourfold` four tufts for each (grass_fourfold). Each is a mirrored A/B/B/A of equal lengths, with the
# straw as it ships as A: so its cost is less the delta printed for `off`, and three times the cost of the
# tufts alone the delta for `fourfold`.
# After each it prints what the client logged of making the table of tufts, its time included.
# The levers and this script go when the cost is known.
set -u
OUT="${1:?usage: run-grass-pricing.sh <out-dir>}"
[[ "$OUT" == /* ]] || OUT="$PWD/$OUT"
HERE="$(cd "$(dirname "$0")" && pwd)"
: "${BIN:?set BIN to the directory holding the overmatch binary under test}"
export BIN
export OFFSCREEN=1
unset SMOKE OVERMATCH_WINDOW SPIKE_ABLATE
mkdir -p "$OUT"
# The LOW preset's row in assets/ui/settings.ron.
LOW="render_scale: Percent75, lod_pixel_budget: 2.0, shadow_distance: M350, shadow_resolution: X2048, \
shadow_cascades: Two, msaa: Off, bloom: Low, track_prints: Lighting, track_print_range: Middle,"
failed=0

price() {
  local view="$1" start="$2" eye="$3" look="$4" lever name
  local plan="$OUT/$view.plan.ron"
  # The frame is due ten hours in: the plan only holds the camera.
  print -r -- "(frames: (out: \"$OUT/$view.png\", at: [36000.0], camera: Pose(eye: $eye, look: $look)), \
scene: (sky: \"low_sun_after_rain\"))" >"$plan"
  local common="OVERMATCH_START=$start OVERMATCH_CAPTURE=$plan"
  for name lever in off terrain_grass fourfold grass_fourfold; do
    echo "== $view-$name ($(date '+%H:%M:%S'))"
    DURATION_S="${DURATION_S:-60}" WARMUP_S="${WARMUP_S:-15}" COOLDOWN_S="${COOLDOWN_S:-5}" \
      /usr/bin/lockf -k -t 10800 /tmp/overmatch-cargo.lock \
      "$HERE/run-ablation.sh" "$OUT/$view-$name" \
      "straw-a|$LOW|$common" "$name-a|$LOW|$common SPIKE_ABLATE=$lever" \
      "$name-b|$LOW|$common SPIKE_ABLATE=$lever" "straw-b|$LOW|$common" \
      >"$OUT/$view-$name.out" 2>&1 \
      || { echo "   FAILED (see $OUT/$view-$name.out)"; failed=1; continue; }
    tail -n 30 "$OUT/$view-$name.out"
    grep -ho 'straw: .*' "$OUT/$view-$name/straw-a.log"
  done
}

price typical 60,-232,28 "(88.0, 27.4, -180.0)" "(102.1, 24.2, -153.5)"
price bank 190,-20,26 "(152.0, 18.7, -45.0)" "(140.8, 21.2, -17.2)"
exit "$failed"
