#!/usr/bin/env bash
# The wall-release build's probe, one start (the game's environment destruction model, game state
# only): the wall-ram probe's server and client pair (`../wall-ram-spring-2026-12-09/run_wall.sh`),
# the server driving the player's tank by one of that folder's six drives into house_0026 with the
# probe (`WALL_RAM_PROBE`) recording every physics step until 5 s after the first touch, and its
# stats line once a second. The binaries are one perf build of a probe branch, stock or build,
# copied to tmp/bin/<arm>/. Stops the two processes it started, by pid, once the probe writes its
# last line.
#
#   usage: run_wall.sh <arm: stock or build> <drive, e.g. end-0> <bake: 0.21, 0.5 or 0.8>
set -u
bay="$(git rev-parse --show-toplevel)"
arm=$1
drive=$2
bake=$3
bin=$bay/tmp/bin/$arm
out=$bay/tmp/probe/runs
mkdir -p "$out"
name=$arm-$bake-$drive
probe=$out/$name.jsonl
script=$bay/.agents/scratch/wall-ram-spring-2026-12-09/$drive.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$bay")
bake_env=()
[ "$bake" != 0.21 ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="house_1.pitch-$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=1 \
  OVERMATCH_HARNESS="$script" WALL_RAM_PROBE="$probe" \
  OVERMATCH_LOADTEST='{"tanks":1,"events":[{"at_s":1000000,"instances":["house_0026"]}]}' \
  ${bake_env[@]+"${bake_env[@]}"} \
  "$bin/overmatch-server" > "$out/$name-server.log" 2>&1 &
server=$!
echo "$(date +%T) $name: server pid $server"
for i in $(seq 240); do
  grep -q "listening on" "$out/$name-server.log" && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done

env "${quiet[@]}" OVERMATCH_SERVER=127.0.0.1:5888 ${bake_env[@]+"${bake_env[@]}"} \
  "$bin/overmatch" > "$out/$name-client.log" 2>&1 &
client=$!
echo "$(date +%T) $name: client pid $client"
for i in $(seq 400); do
  grep -q '"done":true' "$probe" 2>/dev/null && break
  kill -0 "$client" 2>/dev/null || break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
grep -q '"done":true' "$probe" 2>/dev/null && echo "probe done" || echo "probe NOT done"
kill "$client" 2>/dev/null; wait "$client" 2>/dev/null
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
echo "$(date +%T) $name: stopped pids $client and $server"
