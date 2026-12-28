#!/usr/bin/env bash
# The video game's environment destruction instrument.
# A match: scripts/perf/collapse.sh --schedule scripts/perf/match-collapse.json
# A ram:   scripts/perf/collapse.sh --ram scripts/perf/ram.json [--contact NAME]
# Cargo checks freshness once, then the run takes the same machine lock without nesting it.
set -euo pipefail
cd "$(dirname "$0")/../.."
exec python3 scripts/perf/collapse.py "$@"
