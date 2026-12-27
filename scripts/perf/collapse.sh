#!/usr/bin/env bash
# The video game's environment destruction instrument: real match or tankless diagnosis.
# Match: scripts/perf/collapse.sh --schedule scripts/perf/match-collapse.json
# Diagnostic: --duration 60 --bursts 20 --period 1 [--sample] [--out DIR]
# Cargo checks freshness once, then the run takes the same machine lock without nesting it.
set -euo pipefail
cd "$(dirname "$0")/../.."
exec python3 scripts/perf/collapse.py "$@"
