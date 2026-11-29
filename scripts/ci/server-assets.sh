#!/bin/bash
# The server asset allowlist, shared by CI packaging and the hosted harness.
set -euo pipefail
stems=()
while IFS= read -r stem; do stems+=("$stem"); done < <(
  git ls-files |
  awk '
    /\.blend$/     { blend[substr($0, 1, length($0) - 6)] = 1; next }
    /\.tank\.ron$/ { sheet[substr($0, 1, length($0) - 9)] = 1; next }
    /\.glb$/       { model[substr($0, 1, length($0) - 4)] = 1 }
    END { for (stem in blend) if (stem in sheet && stem in model) print stem }
  ' | LC_ALL=C sort
)
if [[ ${#stems[@]} -eq 0 ]]; then
  echo "::error::No asset trio found — the server tarball would carry no vehicle"
  exit 1
fi
paths=()
for stem in "${stems[@]}"; do
  paths+=("${stem}.sim.glb" "${stem}.lod.json" "${stem}.tank.ron")
done
while IFS= read -r path; do paths+=("$path"); done < <(
  {
    find assets/maps -type f \( -name '*.json' -o -name '*.png' -o -name '*.ron' \) \
      -not -path 'assets/maps/*/derived/*' \
      -not -path 'assets/maps/*/view/*'
    find assets/constructions -type f \( -name '*.construction.ron' -o -name '*.dressing.ron' \)
    echo assets/terrain/ground_types.ron
  } | LC_ALL=C sort
)
for path in "${paths[@]}"; do
  if [[ ! -f "${path}" ]]; then
    echo "::error::${path} is on the server's allowlist and is not in this checkout"
    exit 1
  fi
done
printf 'server asset: %s\n' "${paths[@]}"
printf '%s\n' "${paths[@]}" > "$1"
