#!/usr/bin/env bash
# The nine E3 drives, one at a time, arms interleaved within each trajectory: P (tmp/bin-P, main
# less the friction warm start), M (tmp/bin-M, main) and R (M with HOLDARM=reach=1), each on the
# literal run and the `pp` and `pg` nudges. Each drive's trace and server log are compressed once
# it ends.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$here/../../.."
one() {
  "$here/run.sh" "$1" "$2" "${3:-}"
  gzip -f "tmp/$1/trace.jsonl" "tmp/$1/server.log"
  df -k /System/Volumes/Data | tail -1
}
one P-lit tmp/bin-P
one M-lit tmp/bin-M
one R-lit tmp/bin-M reach=1
one P-pp tmp/bin-P pp=1.0001
one M-pp tmp/bin-M pp=1.0001
one R-pp tmp/bin-M reach=1,pp=1.0001
one P-pg tmp/bin-P pg=1.0001
one M-pg tmp/bin-M pg=1.0001
one R-pg tmp/bin-M reach=1,pg=1.0001
echo "batch done $(date +%T)"
