#!/bin/bash
# The hosted runs behind hosted-e3-repaired-2026-12-05.md, from the bay's root, one at a time, each
# ended by the harness's own teardown and region-wide proof. Game state only. Output was masked with
# a sed pass (addresses, ids, zones, 12-digit numbers, local paths) before anything read it.
set -euo pipefail
aws_env=(env -u CLOUDFLARE_GLOBAL_KEY -u CLOUDFLARE_API_KEY caffeinate -i -s)
"${aws_env[@]}" python3 scripts/aws/harness.py build --builder-type c7a.xlarge --out tmp/hosted-e3-repaired/build
"${aws_env[@]}" python3 scripts/aws/harness.py session --arm main=tmp/hosted-e3-repaired/build \
  --workload scripts/aws/drive/e3-junction-shuttle.json --rounds 1 \
  --server-type c7a.large --client-type c7a.large --out tmp/hosted-e3-repaired/hosted/e3
# E4 with E3's three nudges (workloads/e4-shuttle-30-fell-3.json, copied to tmp/workloads/).
"${aws_env[@]}" python3 scripts/aws/harness.py session --arm main=tmp/hosted-e3-repaired/build \
  --workload tmp/workloads/e4-shuttle-30-fell-3.json --rounds 1 \
  --server-type c7a.large --client-type c7a.large --out tmp/hosted-e3-repaired/hosted/e4
"${aws_env[@]}" python3 scripts/aws/harness.py teardown
# Readings.
D=.agents/scratch/hosted-e3-repaired-2026-12-05
python3 "$D/read.py" tmp/hosted-e3-repaired/hosted/e3/e3-junction-shuttle{,-t1,-t2}/main-1 > "$D/e3-readings.txt"
python3 "$D/read.py" tmp/hosted-e3-repaired/hosted/e4/e4-shuttle-30-fell-3{,-t1,-t2}/main-1 > "$D/e4-readings.txt"
python3 scripts/aws/drive_price.py spread tmp/hosted-e3-repaired/hosted/e3/e3-junction-shuttle{,-t1,-t2}/main-1/results.json > "$D/e3-spread.txt"
python3 scripts/aws/drive_price.py spread tmp/hosted-e3-repaired/hosted/e4/e4-shuttle-30-fell-3{,-t1,-t2}/main-1/results.json > "$D/e4-spread.txt"
