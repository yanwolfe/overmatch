#!/usr/bin/env bash
# Landing-bearing counts (game state only): the offline counts over every recorded drive, one after
# another, each after the gate (no game process, memory pressure 1). Runs the lib test executable
# that `scripts/serial-cargo test --lib --features dev_ui,bitprobe --no-run` built, so no count holds
# the build lock. Usage:
#   run_counts.sh TEST_EXECUTABLE RUNS_DIR OUT_DIR
set -uo pipefail
bin=$1 runs=$2 out=$3
here=$(cd "$(dirname "$0")/../../.." && pwd -P)
mkdir -p "$out"
count() { # TEST DRIVE OUTPUT [ENV...]
  local test=$1 drive=$2 file=$3
  shift 3
  bash "$here/.agents/scratch/landing-bearing-counts/gate.sh"
  echo "$(date +%T) start $test $drive" >&2
  (cd "$here" && env REST_DIAG_DUMP="$runs/$drive/server.log" REST_DIAG_OUT="$out/$file" \
    LBC_THREADS=3 "$@" "$bin" --ignored --exact "debris::crumble::rest_diag::offline::counts::$test" \
    >"$out/$file.log" 2>&1)
  echo "$(date +%T) end $test $drive status $?" >&2
}
for drive in 0074-a 0074-b 0025-a 0025-b 0072-a 0072-b 0004-a 0004-b 0005-a 0005-b all-18-b; do
  count landing_bearing_c1 "$drive" "c1-$drive.jsonl"
done
for drive in 0074-a 0074-b 0025-a 0025-b 0072-a 0072-b 0004-a 0004-b 0005-a 0005-b; do
  count landing_bearing_c3 "$drive" "c3-$drive.jsonl" "REST_DIAG_IDS=house_${drive%-*}"
done
for drive in all-18-b 0074-a 0074-b; do
  count landing_bearing_c4 "$drive" "c4-$drive.jsonl"
done
# The knock of the design's 6.1: the 660-chunk piece's 631.4 N s landing at 0.278 m/s.
count landing_bearing_c2 0074-a c2-0074-a.jsonl LBC_TICK=617
count landing_bearing_c2 0074-b c2-0074-b.jsonl LBC_TICK=437
