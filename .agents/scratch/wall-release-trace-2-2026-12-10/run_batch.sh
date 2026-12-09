#!/usr/bin/env bash
# Run starts of the wall-release trace's second round one after another (the game's environment
# destruction model, game state only): each line of the list is `<drive> <what-if>`, run by
# run_trace.sh; a start whose probe file already ends with its done line is skipped, and one that
# ends without it (a client that loads past the server's connection timeout on a cold cache) runs
# once more.
#
#   usage: run_batch.sh <list file>
set -u
here=<bay>/.agents/scratch/wall-release-trace-2-2026-12-10
runs=<bay>/tmp/trace2/runs
while read -r drive what; do
  [ -z "$drive" ] && continue
  for attempt in 1 2; do
    if grep -q '"done":true' "$runs/$drive-$what.jsonl" 2>/dev/null; then
      echo "done $drive-$what"
      break
    fi
    "$here/run_trace.sh" "$drive" "$what" < /dev/null
  done
done < "$1"
echo "batch done"
