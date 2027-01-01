#!/bin/bash
# The server asset allowlist, shared by CI packaging and the hosted harness.

# THE ASSET SET IS AN ALLOWLIST, stated POSITIVELY: these are the paths `overmatch-server`
# OPENS, not `assets/` minus whatever seemed heavy. The server mounts `SimPlugin` and no client
# plugin, so it is a short list — and it is not derivable from the client's, which is why it is
# written down here with what opens each one:
#
#   maps/*/level.json, maps/*/*.png  crate::map::parse and terrain_grid's height decode
#                                    (src/world.rs, src/terrain_grid.rs), plus the handshake
#                                    content digest. EVERY map: the heightmap's file name is read
#                                    OUT of level.json, so it cannot be resolved at packaging
#                                    time. `derived/` is excluded — `map_ui.png` is
#                                    loaded only by `net::spawn_map`, a client plugin, and the
#                                    ground's texture arrays only where there is a window.
#                                    `view/` is excluded: how each sky looks is client-only.
#   maps/*/prototypes.ron            crate::map::read_prototypes, the construction asset each id a
#                                    map places stands for, and the content digest; `map::load`
#                                    panics without it
#   maps/*/surface.ron               crate::terrain_surface::read, the ground type each painted layer
#                                    is, and the content digest; both panic without it
#   maps/*/ponds.ron                 crate::ponds::footprints, the water no new tank stands in
#                                    (world::spawn_environment), and the content digest; both panic
#                                    without it
#   maps/*/skies.ron                 crate::sky::listed::read, the names a Battle's sky is picked from,
#                                    and the content digest; both panic without it
#   constructions/**/*.construction.ron
#                                    ConstructionLibrary::load and the content digest read the
#                                    admitted geometry on every peer. `*.dressing.ron`, `*.view.glb` and
#                                    `*.halves.ron` beside it, and trees/, hold how a kind looks and what
#                                    its rubble shows; no server reader.
#   <id>/<id>.sim.glb                the bake's consumer contract, the geometry_lod trio
#                                    fingerprint, and the track rig's marker read — the ONE
#                                    geometry artifact the server opens (ADR 0035)
#   <id>/<id>.lod.json               geometry_lod::certificate::load, which panics without it
#   <id>/<id>.{tank,livery,words,history}.ron
#                                    kind::Kinds::load refuses a tank's folder without any of them;
#                                    their text is the binary's own
#   terrain/ground_types.ron         crate::ground_types::GroundTypes::load_shipped, the friction
#                                    the terrain collider carries (world::spawn_environment);
#                                    it panics without it
#
# WHAT IS DELIBERATELY ABSENT, each proven client-only by the plugin that loads it: `<id>.glb`,
# the 64 MB view artifact, and `<id>.edges.bin`, `<id>.wear.ron`, `<id>.<year>.open.ktx2` and
# `<id>.<year>.seams.bin`, where a tank wears and holds dirt and the shade it lies in (kind::look::plugin, mounted only by the client roots);
# `photographs/`, shown in the Garage (photographs::plugin, mounted only by garage::plugin);
# `shells/`, the tank-gun rounds' models, loaded only by what draws them (ballistics::view_plugin,
# tank_viewer, damage_cam::pen_cam): each `.model.ron` is in the binary, and the server mounts
# ballistics::sim_plugin, which spawns a bare projectile and opens nothing; the terrain KTX2 (behind `!windows.is_empty()`, and the server builds no primary window); the
# vfx atlases, the shaders and the fonts (vfx/render_scale/ui_font plugins, client roots only);
# and `materials/materials.ron` and the `ballistics/`, `guns/` and `rounds/` RON, which are
# `include_str!`d into the binary rather than read.
#
# The vehicles are DISCOVERED by the same trio rule the door and the hook use, so a second
# vehicle ships without a line here. A named path that is missing is a FAILURE, not a smaller
# tarball: the server would boot and panic on its host — so the check is here, before the
# twenty-minute build, rather than at `cp` time.
#
# ONE LIST, TWO CONSUMERS: the file written here is what the LFS pull hydrates AND what the tar
# packs. The `--include` list cannot drift from the tarball's contents because it IS the
# tarball's contents; the pointer check after the pull is the tripwire that says so.
set -euo pipefail
trios=$(
  git ls-files |
  awk '
    /\.blend$/     { blend[substr($0, 1, length($0) - 6)] = 1; next }
    /\.tank\.ron$/ { sheet[substr($0, 1, length($0) - 9)] = 1; next }
    /\.glb$/       { model[substr($0, 1, length($0) - 4)] = 1 }
    END { for (stem in blend) if (stem in sheet && stem in model) print stem }
  ' | LC_ALL=C sort
)
if [[ -z "$trios" ]]; then
  echo "::error::No asset trio found — the server tarball would carry no vehicle"
  exit 1
fi
stems=()
while IFS= read -r stem; do stems+=("$stem"); done <<< "$trios"
paths=()
for stem in "${stems[@]}"; do
  paths+=("${stem}.sim.glb" "${stem}.lod.json" "${stem}.tank.ron"
    "${stem}.livery.ron" "${stem}.words.ron" "${stem}.history.ron")
done
# Each listing is checked before its output is consumed; process substitutions hide failures.
maps=$(find assets/maps -type f \( -name '*.json' -o -name '*.png' -o -name '*.ron' \) \
  -not -path 'assets/maps/*/derived/*' -not -path 'assets/maps/*/view/*')
constructions=$(find assets/constructions -type f -name '*.construction.ron')
listed=$(printf '%s\n' "$maps" "$constructions" assets/terrain/ground_types.ron | LC_ALL=C sort)
while IFS= read -r path; do
  if [[ -n "$path" ]]; then paths+=("$path"); fi
done <<< "$listed"
for path in "${paths[@]}"; do
  if [[ ! -f "${path}" ]]; then
    echo "::error::${path} is on the server's allowlist and is not in this checkout"
    exit 1
  fi
done
printf 'server asset: %s\n' "${paths[@]}"
printf '%s\n' "${paths[@]}" > "$1"
