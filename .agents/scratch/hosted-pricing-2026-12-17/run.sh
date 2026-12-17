#!/bin/bash
# The hosted runs behind hosted-pricing-2026-12-17.md, from the bay's root, one harness command at
# a time, each ended by the harness's own teardown and region-wide proof. Game state only. Output
# was masked (addresses, ids, zones, 12-digit numbers, local paths, amounts) before anything read it.
# Arm m is the instrument commit e42b56aed, arm a the alternatives commit 6b3386f99.
set -euo pipefail
aws_env=(env -u CLOUDFLARE_GLOBAL_KEY -u CLOUDFLARE_API_KEY -u CLOUDFLARE_EMAIL caffeinate -i -s)
D=.agents/scratch/hosted-pricing-2026-12-17
# Builds. Arm m's two c7a.xlarge attempts found no capacity in the harness's zone; c7i.xlarge
# built it (the release names no target CPU, so the archives do not depend on the builder).
git checkout e42b56aed
"${aws_env[@]}" python3 scripts/aws/harness.py build --builder-type c7i.xlarge --out tmp/hosted-pricing/build-m
git checkout 6b3386f99
"${aws_env[@]}" python3 scripts/aws/harness.py build --builder-type c7a.xlarge --out tmp/hosted-pricing/build-a
# The session. c7a.large had no capacity in the harness's first two zones, so it ran in the third
# through harness_zone.py, which also outlives this machine's egress address changing (one
# attempt lost a copy to it); ipwatch.py ran every 12 s beside it. Neither touches a drive.
while true; do "${aws_env[@]}" python3 "$D/ipwatch.py"; sleep 12; done &
HARNESS_ZONE_INDEX=2 "${aws_env[@]}" python3 "$D/harness_zone.py" session --arm m=tmp/hosted-pricing/build-m \
  --arm a=tmp/hosted-pricing/build-a --arm m2=tmp/hosted-pricing/build-m \
  --workload scripts/aws/drive/e3-junction-shuttle.json --rounds 1 \
  --server-type c7a.large --client-type c7a.large --out tmp/hosted-pricing/session
kill %1
"${aws_env[@]}" python3 scripts/aws/harness.py teardown
python3 "$D/read.py" tmp/hosted-pricing/session > "$D/readings.txt"
