#!/usr/bin/env bash
# Waits, checking each minute, while the game runs on this Mac (the owner may be playing) or memory
# pressure is not normal. Called before every build and every drive.
set -euo pipefail
while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null ||
      [[ "$(sysctl -n kern.memorystatus_vm_pressure_level)" != 1 ]]; do
  echo "waiting: game process or memory pressure ($(date +%T))"
  sleep 60
done
