#!/bin/sh
# encode-visuals-ktx2.sh — cut the shared visual library (`assets/materials/visuals.ron`) into the
# KTX2 files the tank surface material binds (`assets/materials/visuals/<visual>/<visual>_*.ktx2`),
# and generate the shared marks (`assets/materials/marks.ktx2`): camouflage patterns and turret digits.
#
# One codec policy with `scripts/encode-terrain-ktx2.sh` (UASTC 4x4 + zstd, full mip chain; see its
# header for why KTX2 and why each map kind gets its own flags). A visual here ships its relief alone, at
# 1024², for a tank's paint covers the rest:
#
#   <visual>_nor_gl.ktx2  tangent-space normal, OpenGL convention (+Y green toward the image's top)
#
# SOURCES stay OUT of the repo (lossless masters): fetched into $VISUALS_SRC (default
# ~/Downloads/overmatch-visuals-src) and reused when already there. Every pack is CC0; each visual's
# folder carries a `cc.txt` naming its source.
#
#   usage: scripts/encode-visuals-ktx2.sh [visual | marks | noise ...]   (default: everything below)
#   needs: basisu (brew install basis_universal), magick, unzip, python3 with numpy and Pillow
#
#   visual           source     pack
#   rolled_steel     ambientCG  Metal046A
#   cast_steel       ambientCG  Metal052C
#   machined_steel   ambientCG  Metal009
#
# `marks` is generated, not fetched: one picture whose layers `assets/materials/marks.ron` names, in
# its order. `scripts/visuals/camo_<pattern>.py` writes a pattern and `scripts/visuals/turret_digits.py`
# a hand's ten digits, each a linear RGB mask.
# `noise` is generated too: `scripts/visuals/surface_noise.py` writes `surface_noise.ktx2` itself,
# uncompressed, since block codecs have no third dimension.
set -e
cd "$(git rev-parse --show-toplevel)"

SRC="${VISUALS_SRC:-$HOME/Downloads/overmatch-visuals-src}"
OUT="assets/materials/visuals"
MARKS="assets/materials/marks"
RES=1024

ALL="rolled_steel cast_steel machined_steel marks noise"
TARGETS="${*:-$ALL}"

for tool in basisu magick unzip python3; do
    command -v "$tool" >/dev/null || { echo "need $tool" >&2; exit 1; }
done
mkdir -p "$SRC"

# The ambientCG pack a visual is cut from, or nothing for an unknown target.
acg_pack() {
    case "$1" in
        rolled_steel)   echo Metal046A ;;
        cast_steel)     echo Metal052C ;;
        machined_steel) echo Metal009 ;;
        *)              echo "" ;;
    esac
}

# Cut one KTX2: $1 = map kind (nor_gl | mask), $2 = output path, then its source image, or
# one for each layer.
encode() {
    kind="$1"; out="$2"; shift 2
    case "$kind" in
        nor_gl) codec="-uastc_level 3 -normal_map -mip_linear -mip_renorm" ;;
        mask)   codec="-uastc_level 2 -linear -mip_linear" ;;
        *) echo "unknown map kind: $kind" >&2; exit 1 ;;
    esac
    [ $# -eq 1 ] || codec="$codec -tex_array"
    # Word splitting on $codec is the point: it is an argument list.
    # shellcheck disable=SC2086
    basisu -uastc -ktx2 -ktx2_zstandard_level 9 -mipmap -resample "$RES" "$RES" \
        $codec "$@" -output_file "$out" >/dev/null
}

# 16-bit masters to 8-bit, bit depth only (basisu gains nothing from the extra depth).
to_8bit() {
    magick "$1" -depth 8 -strip "PNG24:$2"
}

# An ambientCG pack: fetch the 2K PNG zip and cut the normal map.
cut_acg() {
    visual="$1"; pack="$2"
    zip="$SRC/${pack}_2K-PNG.zip"
    if [ ! -f "$zip" ]; then
        echo "fetch ▸ ${pack}_2K-PNG.zip"
        curl -sSfL --max-time 900 -o "$zip" "https://ambientcg.com/get?file=${pack}_2K-PNG.zip"
    fi
    work="$SRC/$pack"
    mkdir -p "$work"
    unzip -o -q "$zip" -d "$work"
    base="$work/${pack}_2K-PNG"
    mkdir -p "$OUT/$visual"
    to_8bit "${base}_NormalGL.png" "$work/nor_gl.png"
    encode nor_gl "$OUT/$visual/${visual}_nor_gl.ktx2" "$work/nor_gl.png"
}

for target in $TARGETS; do
    if [ "$target" = marks ]; then
        # Every name in the file's order: a pattern has a script of its own, the rest are hands.
        names="$(sed -n 's/^ *(\{0,1\}name: "\([^"]*\)",.*$/\1/p' "$MARKS.ron")"
        set --
        for name in $names; do
            if [ -f "scripts/visuals/camo_$name.py" ]; then
                python3 "scripts/visuals/camo_$name.py" "$SRC/$name.png"
            else
                python3 scripts/visuals/turret_digits.py "$name" "$SRC/$name.png"
            fi
            set -- "$@" "$SRC/$name.png"
        done
        encode mask "$MARKS.ktx2" "$@"
        echo "ktx2  ▸ marks, $# layers — $(du -h "$MARKS.ktx2" | cut -f1)"
        continue
    fi
    if [ "$target" = noise ]; then
        python3 scripts/visuals/surface_noise.py assets/materials/surface_noise.ktx2
        continue
    fi
    acg="$(acg_pack "$target")"
    if [ -n "$acg" ]; then
        cut_acg "$target" "$acg"
    else
        echo "unknown target: $target" >&2; exit 1
    fi
    echo "ktx2  ▸ $target at ${RES}² — $(du -ch "$OUT/$target"/*.ktx2 | tail -1 | cut -f1)"
done

# NO -y_flip: basisu keeps the source's row order, so the encoded normal map's green axis stays
# toward the image's top, the convention the surface shader's projections are built to.
echo "done ▸ sources kept in $SRC (outside the repo)"
