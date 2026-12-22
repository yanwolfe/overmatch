#!/bin/bash
# One bench process at a time, only when the machine's memory pressure reads 1 (normal).
# Run from the repository root:
#   .agents/scratch/landing-premise-2026-12-22/run.sh ITEM [ARG...]
for try in 1 2 3 4 5 6; do
  lvl=$(sysctl -n kern.memorystatus_vm_pressure_level)
  [ "$lvl" = 1 ] && break
  echo "memory pressure $lvl: waiting" >&2
  sleep 20
done
[ "$lvl" = 1 ] || { echo "memory pressure $lvl: not run" >&2; exit 3; }
export OMP_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1 OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
exec python3.14 .agents/scratch/landing-premise-2026-12-22/premise.py "$@"
