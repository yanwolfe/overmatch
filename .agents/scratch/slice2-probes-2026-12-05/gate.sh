#!/usr/bin/env bash
# Waits, checking each minute, while a game process runs on this Mac or memory pressure is not
# normal. Called before every drive.
set -euo pipefail
while pgrep -x overmatch-server >/dev/null || pgrep -x overmatch >/dev/null ||
      [[ "$(sysctl -n kern.memorystatus_vm_pressure_level)" != 1 ]]; do
  echo "waiting: game process or memory pressure ($(date +%T))"
  sleep 60
done
