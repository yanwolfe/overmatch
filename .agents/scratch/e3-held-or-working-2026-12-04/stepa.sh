#!/usr/bin/env bash
# Step A's six short drives (62 s observed, read over 52 s): arms M and R on the three
# trajectories, from tmp/bin-D (the lane build with the trace's diagonal bin; the instrument only
# reads, so each drive steps the same world as the batch's drive of that arm and trajectory).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$here/../../.."
export WORKLOAD=tmp/e3-short.json
"$here/run.sh" A-M-lit tmp/bin-D
"$here/run.sh" A-M-pp tmp/bin-D pp=1.0001
"$here/run.sh" A-M-pg tmp/bin-D pg=1.0001
"$here/run.sh" A-R-lit tmp/bin-D reach=1
"$here/run.sh" A-R-pp tmp/bin-D reach=1,pp=1.0001
"$here/run.sh" A-R-pg tmp/bin-D reach=1,pg=1.0001
echo "step A done $(date +%T)"
