#!/usr/bin/env bash
# TEMPORARY, never merges (the game's building-destruction model, game state only): one local drive
# of the contact-continuity experiment.
#
#   drive.sh BIN_DIR WORKLOAD OUT_DIR ARM
#
# ARM is CONTACT_CONTINUITY_ARM (drive_price.py strips OVERMATCH_ variables) (base, W, F, WF, N); "none" leaves it unset, as a build
# without the switch needs. Refuses to start beside another game process.
set -euo pipefail
bin=$1 workload=$2 out=$3 arm=$4
if pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; then
  echo "drive.sh: another game process is running" >&2
  exit 2
fi
root=$(cd "$(dirname "$0")/../../.." && pwd -P)
cd "$root"
export OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1
if [[ "$arm" != none ]]; then
  export CONTACT_CONTINUITY_ARM="$arm"
fi
python3 scripts/aws/drive_price.py local "$workload" --out "$out" --bin "$bin" > "$out.stdout" 2>&1 || true
echo "done $(date +%s)" >> "$out.stdout"
