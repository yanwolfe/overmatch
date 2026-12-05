#!/usr/bin/env bash
# The nine drives, one at a time, arms interleaved within each trajectory, all from tmp/bin-X (E3's
# build with this lane's instrument): M (main, no arm), R (`reach=1`, the belt-reach trial) and Ra
# (`reach=1,admit=1`, the trial with run pairs that bear nothing dropped by the hook), each on the
# literal run and the `pp` and `pg` nudges. Each drive's trace and server log are compressed once
# it ends. Game state only.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
cd "$here/../../.."
one() {
  "$here/run.sh" "$1" tmp/bin-X "${2:-}"
  gzip -f "tmp/$1/trace.jsonl" "tmp/$1/server.log"
  df -k /System/Volumes/Data | tail -1
}
one M-lit
one R-lit reach=1
one Ra-lit reach=1,admit=1
one M-pp pp=1.0001
one R-pp reach=1,pp=1.0001
one Ra-pp reach=1,admit=1,pp=1.0001
one M-pg pg=1.0001
one R-pg reach=1,pg=1.0001
one Ra-pg reach=1,admit=1,pg=1.0001
echo "batch done $(date +%T)"
