#!/usr/bin/env bash
# One K0 drive: run.sh NAME [HOLDARM], from the lane branch's dev build. Waits (checking each
# minute) while a game process runs or memory pressure is not normal, then runs the local drive
# with HOLDTRACE into tmp/NAME/. WORKLOAD names another workload file: the reruns used a copy of
# junction-and-house-rubble.json with observe_s 85, so a slow machine still covers the horizon.
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
name=$1
arm=${2:-}
for i in $(seq 120); do
  if ! pgrep -x overmatch-server >/dev/null && ! pgrep -x overmatch >/dev/null &&
     [[ "$(sysctl -n kern.memorystatus_vm_pressure_level)" == 1 ]]; then
    break
  fi
  echo "waiting: game process or memory pressure ($(date +%T))"
  sleep 60
done
mkdir -p "tmp/$name"
if [[ -n "$arm" ]]; then export HOLDARM="$arm"; else unset HOLDARM; fi
HOLDTRACE="$PWD/tmp/$name/trace.jsonl" python3 scripts/aws/drive_price.py local \
  "${WORKLOAD:-scripts/aws/drive/junction-and-house-rubble.json}" --out "tmp/$name" > "tmp/$name/runner.out" 2>&1 \
  && status=0 || status=$?
echo "exit $status for $name (HOLDARM=${arm:-none})"
grep -m3 'hold_trace' "tmp/$name/server.log" || true
