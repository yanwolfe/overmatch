#!/usr/bin/env bash
# One local E3 drive: run.sh NAME BIN_DIR [HOLDARM]. Waits on gate.sh, then runs WORKLOAD (default
# tmp/e3-long.json: E3 with observe_s 720, so a slow machine still covers 600 s of simulated time)
# hidden and silent, with HOLDTRACE into tmp/NAME/. Game state only.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$here/../../.."
name=$1
bin=$2
arm=${3:-}
"$here/gate.sh"
mkdir -p "tmp/$name"
if [[ -n "$arm" ]]; then export HOLDARM="$arm"; else unset HOLDARM; fi
export OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1
start=$(date +%s)
HOLDTRACE="$PWD/tmp/$name/trace.jsonl" python3 scripts/aws/drive_price.py local \
  "${WORKLOAD:-tmp/e3-long.json}" --out "tmp/$name" --bin "$bin" > "tmp/$name/runner.out" 2>&1 \
  && status=0 || status=$?
echo "exit $status for $name (HOLDARM=${arm:-none}), wall $(( $(date +%s) - start )) s"
grep -m4 'hold_trace' "tmp/$name/server.log" || true
