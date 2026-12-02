#!/usr/bin/env bash
# Landing-bearing counts, play causes (game state only): a play drive with the joint-cause dump on
# for the whole run, each through the diagnosis's runner (it starts only when no other game process
# runs). Groups of 10 chunks and more print their full records. The recipe is
# `scripts/aws/drive/$RECIPE.json`: by default the junction-and-house rubble drive (two tanks
# shuttling through breaches in the hall's junction and the village house's long wall); the ram
# drive is `RECIPE=house-and-hall` (two tanks at a held 15 km/h through the house's and the hall's
# long walls, once). Usage: run_play.sh DIAG_BIN_DIR OUT_ROOT [NAME...]   (default play-a play-b)
set -uo pipefail
diag=$1 out=$2
shift 2
here=$(cd "$(dirname "$0")/../../.." && pwd -P)
recipe=${RECIPE:-junction-and-house-rubble}
export REST_DIAG_MIN=10
names=("$@")
(( ${#names[@]} )) || names=(play-a play-b)
for name in "${names[@]}"; do
  echo "$(date +%T) start $name ($recipe)" >&2
  bash "$here/.agents/scratch/resting-shell-overload/run_drive.sh" "$diag" \
    "$here/scripts/aws/drive/$recipe.json" "$out/$name" diag
  echo "$(date +%T) end $name status $?" >&2
done
