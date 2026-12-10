#!/usr/bin/env bash
# The wall-release build's census, one bake (the game's environment destruction model, game state
# only): the server alone with the census (`WALL_RAM_CENSUS`) writing, once the map stands, every
# placed construction's chunks that reach under the ground and how its site holds them. Stops the
# server it started, by pid, once the census writes its last line.
#
#   usage: run_census.sh <arm: stock or build> <bake: 0.21, 0.5 or 0.8>
set -u
bay="$(git rev-parse --show-toplevel)"
arm=$1
bake=$2
out=$bay/tmp/probe/census
mkdir -p "$out"
census=$out/census-$arm-$bake.jsonl
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$bay")
bake_env=()
[ "$bake" != 0.21 ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="house_1.pitch-$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 WALL_RAM_CENSUS="$census" \
  ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/tmp/bin/$arm/overmatch-server" > "$out/census-$arm-$bake-server.log" 2>&1 &
server=$!
for i in $(seq 240); do
  grep -q '"done":true' "$census" 2>/dev/null && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
grep -q '"done":true' "$census" 2>/dev/null && echo "census $arm $bake done" || echo "census $arm $bake NOT done"
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
