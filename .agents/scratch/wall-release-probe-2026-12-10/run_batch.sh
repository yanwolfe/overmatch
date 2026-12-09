#!/usr/bin/env bash
# Run starts of the wall-release probe one after another (the game's environment destruction model,
# game state only): each line of the list is `<drive> <hz> <label> [<bake>]`, run by run_release.sh;
# a start whose probe file already ends with its done line is skipped, and one that ends without it
# (a client that loads past the server's connection timeout on a cold cache) runs once more.
#
#   usage: run_batch.sh <list file>
set -u
here=<bay>/.agents/scratch/wall-release-probe-2026-12-10
runs=<bay>/tmp/probe/runs
while read -r drive hz label bake; do
  [ -z "$drive" ] && continue
  for attempt in 1 2; do
    if grep -q '"done":true' "$runs/$drive-$label-$hz.jsonl" 2>/dev/null; then
      echo "done $drive-$label-$hz"
      break
    fi
    "$here/run_release.sh" "$drive" "$hz" "$label" ${bake:+"$bake"} < /dev/null
  done
done < "$1"
echo "batch done"
