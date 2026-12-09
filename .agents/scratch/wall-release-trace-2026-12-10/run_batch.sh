#!/usr/bin/env bash
# Run starts of the wall-release trace one after another (the game's environment destruction model,
# game state only): each line of the list is `<drive> <hz> <what-if>`, run by run_trace.sh; a start
# whose probe file already ends with its done line is skipped, and one that ends without it (a
# client that loads past the server's connection timeout on a cold cache) runs once more.
#
#   usage: run_batch.sh <list file>
set -u
here=<bay>/.agents/scratch/wall-release-trace-2026-12-10
runs=<bay>/tmp/trace/runs
while read -r drive hz what; do
  [ -z "$drive" ] && continue
  for attempt in 1 2; do
    if grep -q '"done":true' "$runs/$drive-$hz-$what.jsonl" 2>/dev/null; then
      echo "done $drive-$hz-$what"
      break
    fi
    "$here/run_trace.sh" "$drive" "$hz" "$what" < /dev/null
  done
done < "$1"
echo "batch done"
