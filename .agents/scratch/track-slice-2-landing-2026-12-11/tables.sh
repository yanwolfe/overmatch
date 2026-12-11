#!/bin/sh
# The landing report's trace tables, from the carry trace's two runs (the game's track physics on
# loose building pieces, game state only): tables.sh <trace 1 jsonl> <trace 2 jsonl>. Writes the
# trace-*.txt files beside this script. Read-only on the traces.
set -eu
bay="$(git rev-parse --show-toplevel)"
dir="$bay/.agents/scratch/track-slice-2-landing-2026-12-11"
one="$1"
two="$2"
{
    echo "== trace 1"
    python3 "$dir/trace_read.py" "$one" summary
    echo "== trace 2"
    python3 "$dir/trace_read.py" "$two" summary
} > "$dir/trace-summary.txt"
{
    for case in "hall_1 0 Across -0.5" "hall_1 0 Across +0.0" "house_1 1 Across +0.0" \
        "hall_1 1 Across +0.0" "house_1 1 Along +0.0"; do
        echo "== $case (trace 1, 16-tick windows)"
        python3 "$dir/trace_timeline.py" "$one" "$case" 16
    done
    for case in "hall_1 0 Along +0.0" "house_1 0 Along +0.0" "house_1 0 Across +0.0" \
        "house_1 0 Across +0.5"; do
        echo "== $case (trace 2, 32-tick windows)"
        python3 "$dir/trace_timeline.py" "$two" "$case" 32
    done
} > "$dir/trace-timelines.txt"
{
    echo "== hall_1 0 Across -0.5, ticks 296 to 345 (trace 1)"
    python3 "$dir/trace_window.py" "$one" "hall_1 0 Across -0.5" 296 346
} > "$dir/trace-k1-window.txt"
{
    echo "== house_1 1 Across +0.0, ticks 0 to 19 (trace 1)"
    python3 "$dir/trace_window.py" "$one" "house_1 1 Across +0.0" 0 20
    echo "== house_1 1 Across +0.0, ticks 176 to 199 (trace 1)"
    python3 "$dir/trace_window.py" "$one" "house_1 1 Across +0.0" 176 200
    echo "== hall_1 1 Across +0.0, ticks 0 to 11 (trace 1)"
    python3 "$dir/trace_window.py" "$one" "hall_1 1 Across +0.0" 0 12
    echo "== hall_1 1 Across +0.0, ticks 180 to 195 (trace 1)"
    python3 "$dir/trace_window.py" "$one" "hall_1 1 Across +0.0" 180 196
} > "$dir/trace-k2-windows.txt"
python3 "$dir/trace_loads.py" "$one" "$two" > "$dir/trace-loads.txt"
python3 "$dir/trace_peaks.py" "$one" "$two" > "$dir/trace-peaks.txt"
python3 "$dir/trace_split.py" "$one" "$two" > "$dir/trace-split.txt"
