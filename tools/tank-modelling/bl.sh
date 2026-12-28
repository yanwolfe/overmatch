#!/bin/bash
# One background Blender, with checks round it:  bl.sh <script.py> [arguments]
# Waits while the machine is short of memory or another Blender runs; exit 9 when that still holds after 20 minutes.
# Short is: less than a quarter of memory free, or the system's critical level (4). Its warning level (2) can stand
# for hours over idle programs, so it does not count.
# Exit 8 when macOS wrote a crash report during the run: read it before trying again.
set -u
BLENDER=${OVERMATCH_BLENDER:-$(command -v blender || echo /Applications/Blender.app/Contents/MacOS/Blender)}
REPORTS="$HOME/Library/Logs/DiagnosticReports"
script=$1; shift
crashes() { ls "$REPORTS" 2>/dev/null | grep -c '^Blender-'; }

for ((waited = 0; ; waited += 60)); do
  pressure=$(sysctl -n kern.memorystatus_vm_pressure_level 2>/dev/null || echo 1)
  free=$(sysctl -n kern.memorystatus_level 2>/dev/null || echo 100)
  if ! pgrep -ix blender >/dev/null && [ "$pressure" -lt 4 ] && [ "$free" -ge 25 ]; then break; fi
  if [ "$waited" -ge 1200 ]; then echo "another Blender is open, or memory is short: not started"; exit 9; fi
  sleep 60
done

before=$(crashes)
"$BLENDER" -b --factory-startup --disable-autoexec --python-exit-code 3 --python "$script" -- "$@"
code=$?
sleep 2
if [ "$(crashes)" != "$before" ]; then
  echo "NEW CRASH REPORT:"; ls -t "$REPORTS" | grep '^Blender-' | head -1; exit 8
fi
exit $code
