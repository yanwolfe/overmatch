#!/bin/bash
# The hosted runs behind hosted-e3-slice1-2026-12-05.md, from the bay's root, one at a time. Game
# state only. The recipe is hosted-e3-repaired-2026-12-05/run.sh's; the build is the lane's
# instrument commit 2197640f2 (main e93338d6b and the #425 bracket). Logs were masked with a sed pass
# (addresses, ids, zones, 12-digit numbers, local paths) before anything read them.
# The AWS sign-in expired during the E3 session, so its teardown refused and printed no proof, and
# the E4 session (hosted-e3-repaired-2026-12-05/workloads/e4-shuttle-30-fell-3.json) and the
# closing `harness.py teardown` were not run.
set -euo pipefail
aws_env=(env -u CLOUDFLARE_GLOBAL_KEY -u CLOUDFLARE_API_KEY caffeinate -i -s)
mkdir -p tmp/hosted-e3-slice1/logs
"${aws_env[@]}" python3 scripts/aws/harness.py build --builder-type c7a.xlarge --out tmp/hosted-e3-slice1/build
"${aws_env[@]}" python3 scripts/aws/harness.py session --arm main=tmp/hosted-e3-slice1/build \
  --workload scripts/aws/drive/e3-junction-shuttle.json --rounds 1 \
  --server-type c7a.large --client-type c7a.large --out tmp/hosted-e3-slice1/hosted/e3
# Readings.
D=.agents/scratch/hosted-e3-slice1-2026-12-05
python3 "$D/read.py" tmp/hosted-e3-slice1/hosted/e3/e3-junction-shuttle{,-t1,-t2}/main-1 > "$D/e3-readings.txt"
python3 scripts/aws/drive_price.py spread tmp/hosted-e3-slice1/hosted/e3/e3-junction-shuttle{,-t1,-t2}/main-1/results.json > "$D/e3-spread.txt"
python3 "$D/compare.py" .agents/scratch/hosted-e3-repaired-2026-12-05/e3-readings.txt "$D/e3-readings.txt" > "$D/e3-compare.txt"
