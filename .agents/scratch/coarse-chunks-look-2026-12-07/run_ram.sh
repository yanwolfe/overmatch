#!/usr/bin/env bash
# The coarse-chunk look's ram check, one configuration (the game's destruction model, game state
# only): the smoke's pair, but the server drives the player's tank (village-ram.ron) at full
# throttle into house_0026, and its recorder (OVERMATCH_LOADTEST, a far-off event naming
# house_0026, so it fells nothing and reports that house's census) starts the drive once the
# tank stands in combat. Holds 45 s from that start, a stats line every 5 s, then stops the two
# processes it started, by pid.
#
#   usage: run_ram.sh <label> [<bake>]     e.g. run_ram.sh p0.5 house_1.pitch-0.5
set -u
bay=<bay>
label=$1
bake=${2:-}
out=$bay/tmp/ram
ram_file=$bay/.agents/scratch/coarse-chunks-look-2026-12-07/village-ram.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1)
bake_env=()
[ -n "$bake" ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=5 \
  OVERMATCH_HARNESS="$ram_file" \
  OVERMATCH_LOADTEST='{"tanks":1,"events":[{"at_s":1000000,"instances":["house_0026"]}]}' \
  ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/target/release/overmatch-server" > "$out/$label-server.log" 2>&1 &
server=$!
echo "$(date +%T) server pid $server"
for i in $(seq 240); do
  grep -q "listening on" "$out/$label-server.log" && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done

env "${quiet[@]}" OVERMATCH_SERVER=127.0.0.1:5888 ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/target/release/overmatch" > "$out/$label-client.log" 2>&1 &
client=$!
echo "$(date +%T) client pid $client"
started=""
for i in $(seq 360); do
  if grep -q '^loadtest .*"started":true' "$out/$label-server.log"; then started=1; break; fi
  kill -0 "$client" 2>/dev/null || break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
if [ -n "$started" ]; then
  echo "$(date +%T) drive started; holding 45 s"
  for i in $(seq 45); do
    kill -0 "$client" 2>/dev/null || break
    kill -0 "$server" 2>/dev/null || break
    sleep 1
  done
else
  echo "$(date +%T) no drive start seen"
fi
kill -0 "$client" 2>/dev/null && echo "client alive at the end" || echo "client exited early"
kill -0 "$server" 2>/dev/null && echo "server alive at the end" || echo "server exited early"
kill "$client" 2>/dev/null; wait "$client" 2>/dev/null
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
echo "$(date +%T) stopped pids $client and $server"
