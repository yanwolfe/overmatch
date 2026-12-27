#!/bin/bash
# The Garage's room for the game, from br2's Blender scene, and the yard before its doors: room.glb, light.ktx2, curve.ktx2,
# yard.ktx2, night.ktx2, rain.ktx2, baked.ron and cc.txt in assets/garage/. About a quarter of an hour.
#
# Reads the `baked` block of assets/garage/room.ron (the numbers), parts.py (what goes out), the colours of the packs it wears and
# the art folder: ROOM_ART, by default garage/ in the private art repository beside the main checkout. It copies them all first and
# works from the copies, so a source that changes while it runs is in none of its files; baked.ron says which sources they were.
# Run again on the same sources it writes the same files, but for light.ktx2 and yard.ktx2, a few of whose texels come out one step
# apart before compression, and their digests in baked.ron: the light bake adds up its samples in another order each time.
# Needs python3, and Blender and basisu as scripts/toolchain.py pins them.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE" && git rev-parse --show-toplevel)
MAIN=$(dirname "$(cd "$HERE" && git rev-parse --path-format=absolute --git-common-dir)")
ART=${ROOM_ART:-$MAIN/../overmatch-art/garage}
OUT=$REPO/assets/garage WORK=$REPO/tmp/garage-export
BL=$REPO/tools/tank-modelling/bl.sh

turn() {    # one stage's turn at Blender; bl.sh gives up after 20 minutes in the queue, a stage does not
  local code=0
  "$BL" "$@" || code=$?
  while [ "$code" = 9 ]; do code=0; "$BL" "$@" || code=$?; done
  return "$code"
}

python3 "$REPO/scripts/toolchain.py"
[ -f "$ART/room-2.blend" ] || { echo "no scene at $ART/room-2.blend: set ROOM_ART to the art folder" >&2; exit 1; }

# The copies: of this repository in repo/, of the art in art/, where the scene finds its pictures beside it.
mkdir -p "$WORK/repo/assets/garage" "$WORK/art" "$WORK/packs"
rsync -a --delete --exclude __pycache__ "$REPO/scripts/" "$WORK/repo/scripts/"
cp "$OUT/room.ron" "$WORK/repo/assets/garage/"
rsync -a --delete "$ART/room-2.blend" "$ART/credits.txt" "$ART/textures" "$ART/models" "$WORK/art/"
SCRIPTS=$WORK/repo/scripts/garage

# The packs' colours as the game ships them, and unpacked: what the stains and the bake are reckoned with.
(cd "$SCRIPTS" && python3 -Bc 'import parts; [print(p, maps + "_diff.ktx2") for p, (maps, _) in parts.PACKS.items()]') | while read -r name file; do
  mkdir -p "$(dirname "$WORK/repo/assets/$file")"
  cp "$REPO/assets/$file" "$WORK/repo/assets/$file"
  (cd "$WORK" && "${OVERMATCH_BASISU:-basisu}" -unpack -no_ktx -format_only 6 -file "$WORK/repo/assets/$file" -output_path "$WORK" >/dev/null)
  mv "$WORK/${name}_diff_unpacked_rgb_BC7_RGBA_level_0_face_0_layer_0000.png" "$WORK/packs/${name}_diff.png"
  find "$WORK" -maxdepth 1 -name "${name}_diff_*" -delete
done

room() { turn "$SCRIPTS/export_room.py" "$WORK" "$OUT" "$@"; }
yard() { turn "$SCRIPTS/yard_bake.py" "$WORK" "$OUT" "$@"; }

# Each stage takes its own turn at Blender. The room is written last: room.glb holds the yard's ground, baked.ron its numbers.
for stage in shape bounce whole stand; do room "$stage"; done
for stage in ground night files; do yard "$stage"; done
room write
