#!/bin/bash
# The Garage's room for the game, from br2's Blender scene, and the yard before its doors: room.glb, light.ktx2, curve.ktx2,
# yard.ktx2, night.ktx2, rain.ktx2, baked.ron and cc.txt in assets/garage/. About a quarter of an hour.
#
# Reads the `baked` block of assets/garage/room.ron (the numbers), parts.py (what goes out) and the art folder: ROOM_ART, by
# default garage/ in the private art repository beside the main checkout. The scene is opened as a copy and never saved.
# Needs Blender, basisu, magick, python3.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE" && git rev-parse --show-toplevel)
MAIN=$(dirname "$(cd "$HERE" && git rev-parse --path-format=absolute --git-common-dir)")
ART=${ROOM_ART:-$MAIN/../overmatch-art/garage}
OUT=$REPO/assets/garage WORK=$REPO/tmp/garage-export
PACKS=$WORK/packs
BL=$REPO/tools/tank-modelling/bl.sh
mkdir -p "$PACKS"

turn() {    # one stage's turn at Blender; bl.sh gives up after 20 minutes in the queue, a stage does not
  local code=0
  "$BL" "$@" || code=$?
  while [ "$code" = 9 ]; do code=0; "$BL" "$@" || code=$?; done
  return "$code"
}

for t in basisu magick python3; do command -v "$t" >/dev/null || { echo "need $t" >&2; exit 1; }; done
[ -f "$ART/room-2.blend" ] || { echo "no scene at $ART/room-2.blend: set ROOM_ART to the art folder" >&2; exit 1; }

# The scene's copy, with its pictures beside it as the scene names them.
cp "$ART/room-2.blend" "$WORK/room.blend"
ln -sfn "$ART/textures" "$WORK/textures"
ln -sfn "$ART/models" "$WORK/models"

# The packs' colours as the game ships them, unpacked: what the stains and the bake are reckoned with.
(cd "$HERE" && python3 -Bc 'import parts; [print(name, folder) for name, (folder, _) in parts.PACKS.items()]') | while read -r name folder; do
  (cd "$WORK" && basisu -unpack -no_ktx -format_only 6 -file "$REPO/assets/$folder/${name}_diff.ktx2" -output_path "$WORK" >/dev/null)
  mv "$WORK/${name}_diff_unpacked_rgb_BC7_RGBA_level_0_face_0_layer_0000.png" "$PACKS/${name}_diff.png"
  find "$WORK" -maxdepth 1 -name "${name}_diff_*" -delete
done

room() { turn "$HERE/export_room.py" "$WORK/room.blend" "$PACKS" "$ART/credits.txt" "$OUT" "$@"; }
yard() { turn "$HERE/yard_bake.py" "$WORK/room.blend" "$OUT" "$@"; }

# Each stage takes its own turn at Blender. The room is written last: room.glb holds the yard's ground, baked.ron its numbers.
for stage in shape bounce whole stand; do room "$stage"; done
for stage in ground night files; do yard "$stage"; done
room write
