#!/usr/bin/env bash
# Landing-bearing counts (game state only): every drive the counts read, one after another, each
# through the diagnosis's runner (it starts only when no other game process runs). Usage:
#   run_all.sh DIAG_BIN_DIR BASE_BIN_DIR OUT_ROOT
# DIAG_BIN_DIR holds this branch's binaries, BASE_BIN_DIR the measurement lane's tip (a941ee61b),
# driven once on 0074 for the neutrality proof.
set -uo pipefail
diag=$1 base=$2 out=$3
here=$(cd "$(dirname "$0")/../../.." && pwd -P)
recipes=$here/.agents/scratch/resting-shell-overload
run() { # BIN SITE NAME
  echo "$(date +%T) start $3" >&2
  bash "$recipes/run_drive.sh" "$1" "$recipes/fell-$2.json" "$out/$3" diag
  echo "$(date +%T) end $3 status $?" >&2
}
run "$diag" 0074 0074-a
run "$base" 0074 0074-base
run "$diag" 0074 0074-b
for site in 0025 0072 0004 0005 all-18; do
  run "$diag" $site $site-a
  run "$diag" $site $site-b
done
