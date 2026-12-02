#!/usr/bin/env bash
# Landing-bearing counts (game state only): the ram drive, the owner's case (a tank at a held
# 15 km/h into a standing house wall and through), twice on this branch and once on the base build
# for the play instrumentation's neutrality, then the play replays of both. Starts when the first
# chain's process is gone. Usage: chain2.sh FIRST_CHAIN_PID PLAY_BIN_DIR BASE_BIN_DIR TEST_EXECUTABLE LBC_DIR
set -uo pipefail
first=$1 play=$2 base=$3 bin=$4 lbc=$5
here=$(cd "$(dirname "$0")/../../.." && pwd -P)
scripts=$here/.agents/scratch/landing-bearing-counts
while kill -0 "$first" 2>/dev/null; do sleep 20; done
export RECIPE=house-and-hall
bash "$scripts/run_play.sh" "$play" "$lbc/play" ram-a
bash "$scripts/run_play.sh" "$base" "$lbc/play" ram-base
bash "$scripts/run_play.sh" "$play" "$lbc/play" ram-b
for drive in ram-a ram-b; do
  bash "$scripts/gate.sh"
  echo "$(date +%T) start replay $drive" >&2
  (cd "$here" && env REST_DIAG_DUMP="$lbc/play/$drive/server.log" \
    REST_DIAG_OUT="$lbc/play/replay-$drive.jsonl" LBC_THREADS=3 "$bin" --ignored --exact \
    debris::crumble::rest_diag::offline::counts::landing_bearing_play >"$lbc/play/replay-$drive.log" 2>&1)
  echo "$(date +%T) end replay $drive status $?" >&2
done
echo "$(date +%T) chain2 finished" >&2
