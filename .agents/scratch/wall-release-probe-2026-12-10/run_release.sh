#!/usr/bin/env bash
# The wall-release probe, one start (the game's environment destruction model, game state only):
# the wall-ram spring lane's pair (`wall-ram-spring-2026-12-09/run_wall.sh`), its server driving the
# player's tank by one drive of drives/ into house_0026, with the probe (`WALL_RAM_PROBE`,
# `src/wall_ram_probe.rs` at 60dc321be) recording every physics step until 5 s after
# the first touch. The binaries are a copy of one perf build (`tmp/bin/<hz>/`, built with
# `WALL_RAM_SIM_HZ=<hz>`). Stops the two processes it started, by pid, once the probe writes its
# last line.
#
#   usage: run_release.sh <drive, e.g. end-0-h1.2> <hz, e.g. 32> <label, e.g. p0.5> [<bake>]
set -u
bay=<bay>
drive=$1
hz=$2
label=$3
bake=${4:-}
bin=$bay/tmp/bin/$hz
out=$bay/tmp/probe/runs
mkdir -p "$out"
name=$drive-$label-$hz
probe=$out/$name.jsonl
script=$bay/.agents/scratch/wall-release-probe-2026-12-10/drives/$drive.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$bay")
bake_env=()
[ -n "$bake" ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=5 \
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
