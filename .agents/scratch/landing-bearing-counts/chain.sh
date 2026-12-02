#!/usr/bin/env bash
# Landing-bearing counts (game state only): the remaining runs, one after another, each after the
# gate. The third play drive (play-a ran beside another session's game), the play replays of both
# valid drives, then every offline count. Usage:
#   chain.sh PLAY_BIN_DIR TEST_EXECUTABLE LBC_DIR
set -uo pipefail
play=$1 bin=$2 lbc=$3
here=$(cd "$(dirname "$0")/../../.." && pwd -P)
scripts=$here/.agents/scratch/landing-bearing-counts
bash "$scripts/run_play.sh" "$play" "$lbc/play" play-c
for drive in play-b play-c; do
  bash "$scripts/gate.sh"
  echo "$(date +%T) start replay $drive" >&2
  (cd "$here" && env REST_DIAG_DUMP="$lbc/play/$drive/server.log" \
    REST_DIAG_OUT="$lbc/play/replay-${drive#play-}.jsonl" LBC_THREADS=3 "$bin" --ignored --exact \
    debris::crumble::rest_diag::offline::counts::landing_bearing_play >"$lbc/play/replay-$drive.log" 2>&1)
  echo "$(date +%T) end replay $drive status $?" >&2
done
bash "$scripts/run_counts.sh" "$bin" "$lbc/runs" "$lbc/counts"
echo "$(date +%T) chain finished" >&2
