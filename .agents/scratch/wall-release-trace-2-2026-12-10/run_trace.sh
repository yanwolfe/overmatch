#!/usr/bin/env bash
# The wall-release trace's second round, one start (the game's environment destruction model, game
# state only): the first round's pair (`../wall-release-trace-2026-12-10/run_trace.sh`) with the
# instrument commit that adds what-ifs (e), (f) and (g) (cb4ebbfa4), its trace window 1.1 s. The server drives
# the player's tank by one drive of the wall-release probe's drives/ into house_0026 at the 0.5 m
# bake, with the probe (`WALL_RAM_PROBE`) recording every physics step until 5 s after the first
# touch, the trace (`WALL_RELEASE_TRACE`) every solver phase of the steps in its window, and one
# what-if (`WALL_RELEASE_WHATIF`) or none. The binaries are a copy of one perf build of the
# instrument commit at 32 Hz (`tmp/bin/32/`). Stops the two processes it started, by pid, once the
# probe writes its last line.
#
#   usage: run_trace.sh <drive, e.g. end-2-full> <what-if: stock, e, f or g> [<out dir>]
# The out dir defaults to tmp/trace2/runs; another holds a repeat apart from the runs read.
set -u
bay=<bay>
drive=$1
what=$2
bin=$bay/tmp/bin/32
out=${3:-$bay/tmp/trace2/runs}
mkdir -p "$out"
name=$drive-$what
probe=$out/$name.jsonl
trace=$out/$name-trace.jsonl
script=$bay/.agents/scratch/wall-release-probe-2026-12-10/drives/$drive.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 BEVY_ASSET_ROOT="$bay")
bake=(OVERMATCH_CONSTRUCTION_BAKE=house_1.pitch-0.5)
what_env=()
[ "$what" != stock ] && what_env=(WALL_RELEASE_WHATIF="$what")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" "${bake[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=5 \
  OVERMATCH_HARNESS="$script" WALL_RAM_PROBE="$probe" WALL_RELEASE_TRACE="$trace" \
  OVERMATCH_LOADTEST='{"tanks":1,"events":[{"at_s":1000000,"instances":["house_0026"]}]}' \
  ${what_env[@]+"${what_env[@]}"} \
  "$bin/overmatch-server" > "$out/$name-server.log" 2>&1 &
server=$!
echo "$(date +%T) $name: server pid $server"
for i in $(seq 240); do
  grep -q "listening on" "$out/$name-server.log" && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done

env "${quiet[@]}" "${bake[@]}" OVERMATCH_SERVER=127.0.0.1:5888 \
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
