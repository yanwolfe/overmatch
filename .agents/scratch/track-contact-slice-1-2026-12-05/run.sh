#!/bin/sh
# usage: tmp/compare/run.sh <test-binary> <label>
# Runs the before/after fixtures once from the bay root; output in tmp/compare/<label>-*.log.
set -u
BIN="$1"
LABEL="$2"
OUT="tmp/compare"
export OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$PWD"
"$BIN" --ignored --nocapture --exact headless_test::track_scorecard::track_scorecard \
  > "$OUT/$LABEL-scorecard.log" 2>&1
"$BIN" --ignored --nocapture --exact track_sandbox::bed::friction_bed \
  > "$OUT/$LABEL-bed.log" 2>&1
"$BIN" --nocapture --test-threads=1 \
  headless_test::track_scorecard::a_ \
  headless_test::track_scorecard::drive_demand \
  headless_test::track_scorecard::the_drivetrains_books_close_over_standing_matter \
  headless_test::contact_law_roll_kick_decays \
  headless_test::an_unstaffed_pivot_hands_its_passive_hold_to_park_and_sleeps \
  headless_test::full_simulation_replay_is_bit_exact_through_the_flat_and_slope_scripts \
  construction::breakage::bounded \
  > "$OUT/$LABEL-rest.log" 2>&1
echo done > "$OUT/$LABEL.done"
