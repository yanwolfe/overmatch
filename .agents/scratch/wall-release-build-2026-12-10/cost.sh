#!/usr/bin/env bash
# One cost reading of the map's spawn (the game's environment destruction model, game state only):
# starts the server binary under tmp/bin/<label>/ with no client, waits for its second stats line,
# prints the spawn timings and the resident memory, and stops it by pid.
#   usage: tmp/cost.sh <label> <run>
set -u
bay="$(git rev-parse --show-toplevel)"
label=$1
run=$2
out=$bay/tmp/cost
mkdir -p "$out"
log=$out/$label-$run.log
while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done
env OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 OVERMATCH_SERVER_BIND=127.0.0.1 \
  OVERMATCH_SERVER_STATS_S=5 BEVY_ASSET_ROOT="$bay" \
  "$bay/tmp/bin/$label/overmatch-server" > "$log" 2>&1 &
server=$!
for i in $(seq 240); do
  [ "$(grep -c '^server_stats' "$log")" -ge 2 ] && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
library=$(grep -o 'library_ms=[0-9.]*' "$log" | head -1)
construct=$(grep -o 'construct_ms=[0-9.]*' "$log" | head -1)
rss=$(grep '^server_stats' "$log" | sed -n 2p | grep -o '"rss_mb":[0-9.]*')
echo "$label $run $library $construct $rss"
