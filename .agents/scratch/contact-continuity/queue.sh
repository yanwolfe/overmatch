#!/usr/bin/env bash
# TEMPORARY, never merges (the game's building-destruction model, game state only): run drives one
# after another. Each line of PLAN is "WORKLOAD OUT_DIR ARM"; before each drive the queue waits,
# checking every minute, while another game process runs.
#
#   queue.sh BIN_DIR PLAN
set -uo pipefail
bin=$1 plan=$2
here=$(cd "$(dirname "$0")" && pwd -P)
while read -r workload out arm; do
  [[ -z "$workload" || "$workload" == \#* ]] && continue
  while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
    echo "waiting $(date +%s) for another game process" >> "$plan.log"
    sleep 60
  done
  echo "start $(date +%s) $out $arm" >> "$plan.log"
  "$here/drive.sh" "$bin" "$workload" "$out" "$arm"
  echo "end $(date +%s) $out" >> "$plan.log"
done < "$plan"
echo "queue done $(date +%s)" >> "$plan.log"
