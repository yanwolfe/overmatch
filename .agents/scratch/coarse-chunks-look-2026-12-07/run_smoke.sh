#!/usr/bin/env bash
# The coarse-chunk look's smoke, one configuration: the handed-over server and client commands,
# plus only OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1. Waits for no other
# game process, starts the server, waits for it to listen, starts the client, waits for the tank to
# spawn, then holds 75 s (a stats line every 10 s, so the last one is 65 s or more after the spawn),
# then stops the two processes it started, by pid.
#
#   usage: run_smoke.sh <label> [<bake>]     e.g. run_smoke.sh p0.5 house_1.pitch-0.5
set -u
bay=<bay>
label=$1
bake=${2:-}
out=$bay/tmp/smoke
spawn_file=$bay/.agents/scratch/coarse-chunks-look-2026-12-07/village-spawn.ron
quiet=(OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1)
bake_env=()
[ -n "$bake" ] && bake_env=(OVERMATCH_CONSTRUCTION_BAKE="$bake")

while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null; do
  echo "$(date +%T) another game process runs; waiting"
  sleep 15
done

env "${quiet[@]}" OVERMATCH_SERVER_BIND=127.0.0.1 OVERMATCH_SERVER_STATS_S=10 \
  OVERMATCH_HARNESS="$spawn_file" ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/target/release/overmatch-server" > "$out/$label-server.log" 2>&1 &
server=$!
echo "$(date +%T) server pid $server"
for i in $(seq 240); do
  grep -q "listening on" "$out/$label-server.log" && break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
echo "$(date +%T) server: $(grep -m1 "listening on" "$out/$label-server.log" | cut -c1-160)"

env "${quiet[@]}" OVERMATCH_SERVER=127.0.0.1:5888 ${bake_env[@]+"${bake_env[@]}"} \
  "$bay/target/release/overmatch" > "$out/$label-client.log" 2>&1 &
client=$!
echo "$(date +%T) client pid $client"
spawned=""
for i in $(seq 360); do
  if grep -q "server: spawned tank" "$out/$label-server.log"; then spawned=$(date +%s); break; fi
  kill -0 "$client" 2>/dev/null || break
  kill -0 "$server" 2>/dev/null || break
  sleep 0.5
done
if [ -n "$spawned" ]; then
  echo "$(date +%T) tank spawned; holding 75 s"
  for i in $(seq 75); do
    kill -0 "$client" 2>/dev/null || break
    kill -0 "$server" 2>/dev/null || break
    sleep 1
  done
else
  echo "$(date +%T) no spawn seen"
fi
kill -0 "$client" 2>/dev/null && echo "client alive at the end" || echo "client exited early"
kill -0 "$server" 2>/dev/null && echo "server alive at the end" || echo "server exited early"
kill "$client" 2>/dev/null; wait "$client" 2>/dev/null
kill "$server" 2>/dev/null; wait "$server" 2>/dev/null
echo "$(date +%T) stopped pids $client and $server"
