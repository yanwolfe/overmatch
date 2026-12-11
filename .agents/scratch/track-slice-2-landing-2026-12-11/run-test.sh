#!/bin/sh
# Runs the built lib test binary on one filter, unattended, into tmp/<log>: run-test.sh <log> <filter> [extra args]
set -u
bay="$(git rev-parse --show-toplevel)"
cd "$bay"
log="$1"
shift
bin="$(ls -t target/edit/deps/overmatch-* | grep -v '\.d$' | head -1)"
echo "binary $bin" > "tmp/$log"
start=$(date +%s)
OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 "$bin" "$@" --nocapture >> "tmp/$log" 2>&1
code=$?
echo "run exit $code in $(( $(date +%s) - start )) s" >> "tmp/$log"
