#!/bin/sh
# encode-terrain-ktx2.sh — re-encode the surface packs into the KTX2 files the game actually ships:
# the played map's ground (`assets/maps/<id>/derived/ground_*.ktx2`), the scatter constructions'
# (`assets/constructions/<pack>/<pack>_*.ktx2`) and the Garage's (`assets/garage/<pack>/<pack>_*.ktx2`).
#
# WHY KTX2 AND NOT PNG/JPG: bevy's PNG/JPG loaders produce a texture with ONE mip level. A ground
# texture tiled every few metres, sampled at grazing angles across the whole horizon, then misses
# the texture cache on nearly every fetch — the measured 30 fps. KTX2 carries a full mip chain AND
# GPU block compression (UASTC 4x4, transcoded at load to ASTC 4x4 on Apple Silicon / BC7 on
# desktop GPUs — both 8 bpp, vs 32 bpp for the uncompressed RGBA8 upload).
#
# SOURCES stay OUT of the repo (they are lossless masters, ~200 MB): this script fetches them from
# Poly Haven's CDN into $TERRAIN_SRC (default ~/Downloads/overmatch-terrain-src) and reuses
# whatever is already there. Everything is CC0 — see each pack's `cc.txt` in the asset folder.
#
#   usage: scripts/encode-terrain-ktx2.sh [pack | ground ...]   (default: everything below)
#   needs: basisu (brew install basis_universal), magick (only for 16-bit source normalization),
#          python3 (reads the ground's packs from the played map's `surface.ron`), uv (evens a scan)
#
# TWO CUTS, ONE CODEC POLICY. A pack named alone is cut as three standalone maps into its own
# folder. `ground` cuts the SAME three map types as 2D ARRAYS holding the map's four packs, the base
# and then the layers — one array per map type, because the ground material's texture slots are the
# constraint: twelve separate bindings do not fit beside bevy's PBR bind group, three array bindings
# do. A slice cannot be cut on its own. Run it when the packs of the map's `surface.ron`, their order
# or which of them grow straw change: it leaves the names it cut in `ground_packs.txt` beside the
# arrays, and the game refuses to start on others.
#
#   pack                                res   source
#   each of the ground's four           2048  4k  one slice of the ground's arrays
#   brick_wall_006                      1024  2k  the primary construction lane (visuals.ron "brick")
#   dark_planks                         1024  2k  the secondary construction lane (visuals.ron "dark_planks")
#   concrete_floor_damaged_01           2048  4k  the Garage's floor (scripts/garage/parts.py)
#   whitewashed_brick                   1024  2k  the Garage's walls (scripts/garage/parts.py)
#
# Every pack's albedo ships as Poly Haven's `diff`, and every pack as it was scanned but one kind: a ground
# pack that grows straw (`pattern: Tufts`). How light and dark such ground lies is the map's own picture
# (`derived/terrain_straw.png`), so the scan's marks come off it first (`scripts/visuals/even_scan.py`):
# nothing else covers them, and they would stand in rows, one a repeat.
#
# A ground pack is cut at 2048²: a scan 1.3 to 2 m wide then has 1000 to 1600 texels a metre. A view
# 1440 lines high and 45 degrees tall (the commander's, assets/ui/camera.ron) draws that many pixels a
# metre on ground 1.1 to 1.7 m from the eye, nearer than a camera above a tank comes (DERIVED). At
# 4096² the four would take 256 MB of video memory in place of 64 (DERIVED: 8 bits a texel, a third
# more for the mips) for detail no view shows. A scan many metres wide would need the texels.
#
# A construction pack is cut at 1024²: a house face spans metres, not a horizon, and the LOW preset's
# GPU is a GTX 1650-class part. A 1024² cut comes from 2k masters: two master texels per shipped
# texel is all the resample's filter uses.
set -e
cd "$(git rev-parse --show-toplevel)"

SRC="${TERRAIN_SRC:-$HOME/Downloads/overmatch-terrain-src}"
CDN="https://dl.polyhaven.org/file/ph-assets/Textures"

# The folder of the map the game plays, and its ground's packs from their owner, `surface.ron`, in the
# order of the arrays' slices (`terrain_surface::TerrainSurface::packs`): the base, then the layers.
MAP_DIR="assets/maps/$(sed -n 's/^pub(crate) const MAP_ID: &str = "\(.*\)";$/\1/p' src/map.rs)"
ground_packs() {
    python3 -I - "$MAP_DIR/surface.ron" "$1" <<'PY'
import sys
sys.path.insert(0, "scripts/prop")
import ron
surface = ron.load(sys.argv[1])
packs = [surface["base"], *surface["layers"]]
if sys.argv[2] == "straw":
    straw = [pack for pack in packs if pack["pattern"][0].name == "Tufts"]
    print(" ".join("{}:{}".format(pack["pack"], pack["authored_m"][0]) for pack in straw))
else:
    print(" ".join(pack["pack"] for pack in packs))
PY
}
GROUND_PACKS="$(ground_packs all)"
# Those of them that grow straw, each as `pack:metres a side`.
STRAW_PACKS="$(ground_packs straw)"
GROUND_RES=2048

# The packs cut as standalone maps, each as `pack:texels`: the scatter constructions' into
# `assets/constructions/<pack>/`, the Garage's into `assets/garage/<pack>/`.
BUILDING_PACKS="brick_wall_006:1024 dark_planks:1024"
GARAGE_PACKS="concrete_floor_damaged_01:2048 whitewashed_brick:1024"

TARGETS="${*:-ground $(echo "$BUILDING_PACKS $GARAGE_PACKS" | sed 's/:[0-9]*//g')}"

command -v basisu >/dev/null || { echo "need basisu: brew install basis_universal" >&2; exit 1; }
mkdir -p "$SRC"

# What pack $1 stands with in the list $2, its texels or metres; fails for a pack the list does not hold.
size_in() {
    for entry in $2; do
        if [ "${entry%:*}" = "$1" ]; then
            echo "${entry#*:}"
            return 0
        fi
    done
    return 1
}

# The master resolution a pack is cut from (see the table above).
source_res_of() {
    case "$(size_in "$1" "$BUILDING_PACKS $GARAGE_PACKS")" in
        1024) echo 2k ;;
        *)    echo 4k ;;
    esac
}

# A source map's path in $SRC. $1 = pack, $2 = map, $3 = extension.
source_of() {
    echo "$SRC/$1_$2_$(source_res_of "$1").$3"
}

# Fetch a source map into $SRC if it is not already there. $1 = pack, $2 = map, $3 = extension.
fetch() {
    master="$(source_res_of "$1")"
    file="$1_$2_$master.$3"
    [ -f "$SRC/$file" ] && return 0
    echo "fetch ▸ $file"
    curl -sSf --max-time 900 -o "$SRC/$file" "$CDN/$3/$master/$1/$file"
}

# Poly Haven ships some packs' data maps as 16-BIT PNGs. Bevy would upload those as Rgba16Unorm
# (a wgpu format behind an optional feature) and basisu gains nothing from the extra depth, so
# truncate to 8-bit — bit depth only, no colour-space change.
to_8bit() {
    depth="$(magick identify -format '%z' "$1")" || {
        echo "magick cannot read $1; delete it so the next run fetches it again" >&2
        exit 1
    }
    case "$depth" in
        16) echo "8-bit ▸ $(basename "$1")"
            magick "$1" -depth 8 -define png:color-type=2 -strip "$1.8" && mv "$1.8" "$1" ;;
    esac
}

# Pull a pack's three masters down and normalize their bit depth.
stage_sources() {
    fetch "$1" diff jpg
    fetch "$1" nor_gl png
    fetch "$1" arm png
    to_8bit "$(source_of "$1" nor_gl png)"
    to_8bit "$(source_of "$1" arm png)"
}

# The picture a ground slice is cut from. $1 = pack, $2 = map kind (albedo | nor_gl | arm), $3 = its master.
ground_source() {
    if metres="$(size_in "$1" "$STRAW_PACKS")"; then
        uv run scripts/visuals/even_scan.py "$2" "$metres" "$3" "$SRC/$1_$2_even.png" >&2 || exit 1
        echo "$SRC/$1_$2_even.png"
    else
        echo "$3"
    fi
}

# Cut one KTX2. $1 = map kind (albedo | nor_gl | arm), $2 = side in texels, $3 = output path, rest
# = source files in LAYER ORDER. More than one source writes a 2D ARRAY, one layer per file, which
# is why every layer must be cut at the same side.
#
# ALBEDO is colour: sRGB metrics (basisu's default) and sRGB-correct mip filtering, or every mip
# level darkens. NORMAL is direction data — `-normal_map` switches the codec to linear metrics and
# drops the RDO passes that smear directions, `-mip_renorm` re-normalizes each mip to unit length
# (box-filtering unit vectors shortens them, which reads as flattening relief), and the effort
# level is higher because normals show artifacts first. ARM is AO / roughness / metallic scalars:
# linear metrics and linear mip filtering, an sRGB curve applied to them is simply wrong.
encode() {
    kind="$1"; side="$2"; output="$3"; shift 3
    case "$kind" in
        albedo) codec="-uastc_level 2 -mip_srgb" ;;
        nor_gl) codec="-uastc_level 3 -normal_map -mip_linear -mip_renorm" ;;
        arm)    codec="-uastc_level 2 -linear -mip_linear" ;;
        *) echo "unknown map kind: $kind" >&2; exit 1 ;;
    esac
    inputs=""
    layers=0
    for source; do
        inputs="$inputs -file $source"
        layers=$((layers + 1))
    done
    array=""
    if [ "$layers" -gt 1 ]; then
        array="-tex_type 2darray"
    fi
    # Word splitting on $codec / $array / $inputs is the point — they are argument lists.
    # shellcheck disable=SC2086
    basisu -uastc -ktx2 -ktx2_zstandard_level 9 -mipmap -resample "$side" "$side" \
        $array $codec $inputs -output_file "$output" >/dev/null
}

# One pack, three standalone maps in its own folder.
encode_pack() {
    pack="$1"
    if res="$(size_in "$pack" "$BUILDING_PACKS")"; then
        out="assets/constructions/$pack"
    elif res="$(size_in "$pack" "$GARAGE_PACKS")"; then
        out="assets/garage/$pack"
    else
        echo "unknown target: $pack" >&2
        exit 1
    fi
    mkdir -p "$out"
    stage_sources "$pack"
    encode albedo "$res" "$out/${pack}_diff.ktx2" "$(source_of "$pack" diff jpg)"
    encode nor_gl "$res" "$out/${pack}_nor_gl.ktx2" "$(source_of "$pack" nor_gl png)"
    encode arm "$res" "$out/${pack}_arm.ktx2" "$(source_of "$pack" arm png)"
    echo "ktx2  ▸ $pack at ${res}² — $(du -ch "$out"/*.ktx2 | tail -1 | cut -f1)"
}

# The ground's three arrays: one per map type, $GROUND_PACKS as slices 0..3 in that order.
encode_ground() {
    out="$MAP_DIR/derived"
    mkdir -p "$out"
    albedo_sources=""
    nor_sources=""
    arm_sources=""
    for pack in $GROUND_PACKS; do
        stage_sources "$pack"
        albedo="$(ground_source "$pack" albedo "$(source_of "$pack" diff jpg)")"
        nor="$(ground_source "$pack" nor_gl "$(source_of "$pack" nor_gl png)")"
        arm="$(ground_source "$pack" arm "$(source_of "$pack" arm png)")"
        albedo_sources="$albedo_sources $albedo"
        nor_sources="$nor_sources $nor"
        arm_sources="$arm_sources $arm"
    done
    # No names while the arrays are being cut, so a run that stops half way leaves none that hold.
    : > "$out/ground_packs.txt"
    # shellcheck disable=SC2086
    encode albedo "$GROUND_RES" "$out/ground_diff.ktx2" $albedo_sources
    # shellcheck disable=SC2086
    encode nor_gl "$GROUND_RES" "$out/ground_nor_gl.ktx2" $nor_sources
    # shellcheck disable=SC2086
    encode arm "$GROUND_RES" "$out/ground_arm.ktx2" $arm_sources
    # shellcheck disable=SC2086
    printf '%s\n' $GROUND_PACKS > "$out/ground_packs.txt"
    echo "ktx2  ▸ the ground at ${GROUND_RES}², slices: $GROUND_PACKS —" \
        "$(du -ch "$out"/ground_*.ktx2 | tail -1 | cut -f1)"
}

for target in $TARGETS; do
    case "$target" in
        ground) encode_ground ;;
        *)      encode_pack "$target" ;;
    esac
done

# NO -y_flip anywhere: basisu leaves row order alone, so the encoded texture matches the source
# PNG's top-down order exactly as bevy's PNG path did. Flipping would mirror the normal map's
# green axis against the mesh tangent basis and invert every bump into a dent.
echo "done ▸ sources kept in $SRC (outside the repo)"
