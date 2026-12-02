#!/usr/bin/env bash
# Landing-bearing counts (game state only): wait, checking each minute, until no game process runs
# and the memory pressure level reads 1. Run before every compile and every offline test run.
set -uo pipefail
while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null \
  || [[ $(sysctl -n kern.memorystatus_vm_pressure_level) != 1 ]]; do
  sleep 60
done
