#!/usr/bin/env bash
# One local E3 drive of the workload's trajectory K: run.sh K. Waits, checking each minute, while
# the game runs on this Mac or memory pressure is not normal; then drives
# scripts/aws/drive/e3-junction-shuttle.json's trajectory K hidden and silent, the server bound to
# 127.0.0.1 (`drive_price.py local`), into tmp/e3-tK.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$here/../../.."
k=$1
while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null ||
      [[ "$(sysctl -n kern.memorystatus_vm_pressure_level)" != 1 ]]; do
  echo "waiting: game process or memory pressure ($(date +%T))"
  sleep 60
done
mkdir -p "tmp/e3-t$k"
export OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1
start=$(date +%s)
python3 scripts/aws/drive_price.py local scripts/aws/drive/e3-junction-shuttle.json --trajectory "$k" \
  --out "tmp/e3-t$k" --bin target/debug > "tmp/e3-t$k/runner.out" 2>&1 && status=0 || status=$?
echo "trajectory $k: exit $status, wall $(( $(date +%s) - start )) s"
