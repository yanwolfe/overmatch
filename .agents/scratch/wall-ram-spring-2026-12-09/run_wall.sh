#!/usr/bin/env bash
# The wall-ram spring probe, one start (the game's destruction model, game state only): the coarse
# chunk lane's ram pair (`run_ram.sh`), its server driving the player's tank by one drive script
# into house_0026, with the probe (`WALL_RAM_PROBE`, `src/wall_ram_probe.rs` at the instrument
# commit) recording every physics step until 3.5 s after the first touch. Stops the two processes
# it started, by pid, once the probe writes its last line.
#
#   usage: run_wall.sh <drive, e.g. end-0> <label, e.g. p0.5> [<bake, e.g. house_1.pitch-0.5>]
set -u
bay=<bay>
drive=$1
label=$2
bake=${3:-}
out=$bay/tmp/probe/runs
mkdir -p "$out"
probe=$out/$drive-$label.jsonl
script=$bay/.agents/scratch/wall-ram-spring-2026-12-09/$drive.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1)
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
  "$bay/target/perf/overmatch-server" > "$out/$drive-$label-server.log" 2>&1 &
server=$!
echo "$(date +%T) $drive $label: server pid $server"
for i in $(seq 240); do
  grep -q "listening on" "$out/$drive-$label-server.log" && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done

env "${quiet[@]}" OVERMATCH_SERVER=127.0.0.1:5888 ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/target/perf/overmatch" > "$out/$drive-$label-client.log" 2>&1 &
client=$!
echo "$(date +%T) $drive $label: client pid $client"
for i in $(seq 360); do
  grep -q '"done":true' "$probe" 2>/dev/null && break
  kill -0 "$client" 2>/dev/null || break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
grep -q '"done":true' "$probe" 2>/dev/null && echo "probe done" || echo "probe NOT done"
kill "$client" 2>/dev/null; wait "$client" 2>/dev/null
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
echo "$(date +%T) $drive $label: stopped pids $client and $server"
