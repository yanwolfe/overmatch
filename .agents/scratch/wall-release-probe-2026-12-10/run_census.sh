#!/usr/bin/env bash
# The wall's foot census, one bake (the game's environment destruction model, game state only):
# the server alone, with the census (`WALL_RAM_CENSUS`, `src/wall_ram_probe.rs` at 60dc321be)
# writing every placed construction's chunks that reach under the ground once the map
# stands. Stops the server it started, by pid, once the census writes its last line.
#
#   usage: run_census.sh <label, e.g. p0.5> [<bake, e.g. house_1.pitch-0.5>]
set -u
bay=<bay>
label=$1
bake=${2:-}
out=$bay/tmp/probe/census
mkdir -p "$out"
census=$out/census-$label.jsonl
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$bay")
bake_env=()
[ -n "$bake" ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 WALL_RAM_CENSUS="$census" \
  ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/tmp/bin/32/overmatch-server" > "$out/census-$label-server.log" 2>&1 &
server=$!
echo "$(date +%T) census $label: server pid $server"
for i in $(seq 240); do
  grep -q '"done":true' "$census" 2>/dev/null && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
grep -q '"done":true' "$census" 2>/dev/null && echo "census done" || echo "census NOT done"
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
echo "$(date +%T) census $label: stopped pid $server"
