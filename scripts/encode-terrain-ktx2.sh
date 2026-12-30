#!/bin/sh
# encode-terrain-ktx2.sh — re-encode the surface packs into the KTX2 files the game actually ships:
# the played map's ground (`assets/maps/<id>/derived/ground_*.ktx2`), the constructions' surfaces
# (`assets/constructions/surfaces/surfaces_*.ktx2`), packs (`assets/constructions/<pack>/<pack>_*.ktx2`) and
# props' sheets (`assets/constructions/sheets/<sheet>/<sheet>_*.ktx2`), the Garage's packs
# (`assets/garage/<pack>/<pack>_*.ktx2`) and the trees' barks (`assets/trees/<kind>/bark_*.ktx2`).
#
# WHY KTX2 AND NOT PNG/JPG: bevy's PNG/JPG loaders produce a texture with ONE mip level. A ground
# texture tiled every few metres, sampled at grazing angles across the whole horizon, then misses
# the texture cache on nearly every fetch — the measured 30 fps. KTX2 carries a full mip chain AND
# GPU block compression (UASTC 4x4, transcoded at load to ASTC 4x4 on Apple Silicon / BC7 on
# desktop GPUs — both 8 bpp, vs 32 bpp for the uncompressed RGBA8 upload).
#
# SOURCES stay OUT of the repo (they are lossless masters, ~200 MB): this script fetches them from
# Poly Haven's CDN into $TERRAIN_SRC (default ~/Downloads/overmatch-terrain-src) and reuses
# whatever is already there. Everything but some sheets is CC0 — see each pack's `cc.txt` in the asset folder.
# A bark is a pack of our own, put together from such scans by the script that grows its kind, so it cannot
# be fetched: copy its three masters into $TERRAIN_SRC from `trees/` in the repository overmatch-art, as
# `<kind>_bark_{diff,nor_gl,rough}_2k.jpg`.
#
# A sheet, a picture made for props, is our own too: copy its two from `props/` there, as
# `<sheet>_sheet_{diff,nor_gl}_2k.png`, with a colour on every texel or the mips draw in what is bare.
#
#   usage: scripts/encode-terrain-ktx2.sh [pack | ground | surfaces | <kind>_bark | <sheet>_sheet ...]
#          (default: all but the barks and the sheets)
#   needs: basisu (brew install basis_universal), magick (only for 16-bit source normalization),
#          python3 (reads the ground's packs from the played map's `surface.ron`, the surfaces' from
#          `assets/materials/visuals.ron`), uv (evens a scan, draws a pack)
#
# TWO CUTS, ONE CODEC POLICY. A pack named alone is cut as three standalone maps into its own
# folder. `ground` cuts the SAME three map types as 2D ARRAYS holding the map's four packs, the base
# and then the layers — one array per map type, because the ground material's texture slots are the
# constraint: twelve separate bindings do not fit beside bevy's PBR bind group, three array bindings
# do. A slice cannot be cut on its own. Run it when the packs of the map's `surface.ron`, their order,
# which of them grow straw, or how a scan is evened change: it leaves what it cut in
# `ground_packs.txt` beside the arrays, and the game refuses to start on anything else.
# `surfaces` cuts such arrays of what the constructions wear: a slice for every `Layer` of
# `assets/materials/visuals.ron`, in its order, by its `pack`. It leaves what it cut in `layers.txt`, and
# the game refuses anything else there too.
#
#   pack                                res   source
#   each of the ground's four           2048  4k  one slice of the ground's arrays
#   each of the surfaces'               1024  2k  one slice of the surfaces' arrays
#   dark_planks                         1024  2k  the Garage's boards (scripts/garage/parts.py), a slice besides
#   wood_planks_grey                    1024  2k  the wood of poles and fences (their dressings' `bark`)
#   concrete_floor_damaged_01           2048  4k  the Garage's floor (scripts/garage/parts.py)
#   whitewashed_brick                   1024  2k  the Garage's walls (scripts/garage/parts.py)
#   woven_rods                           512  1k  the woven fence, drawn by `scripts/visuals/woven_rods.py`
#   plaster, shingle, painted_planks    1024  2k  slices of the surfaces, each put together of CC0 scans by
#                                                 `scripts/visuals/<pack>.py`
#   log_ends                            1024  2k  a slice of the surfaces, mirrored out of one scan by
#                                                 `scripts/visuals/log_ends.py`
#   cloth, log_bark, straw              1024  2k  slices of the surfaces, each one scan of ambientCG (`AMBIENT`)
#   <kind>_bark                         BARKS 2k  the bark of a kind of tree (its trees' `bark`)
#   <sheet>_sheet                       1024  2k  a `Sheet` of `assets/materials/visuals.ron`, colour and normals
#
# Every sheet is cut alike, because the game lays them all into two arrays
# (`src/construction_surface/sheets.rs`).
#
# Every pack's albedo ships as Poly Haven's `diff`, and every pack as it was scanned but three kinds. One is
# the wood that is too dark for its place (`LIFTED`). One is a ground pack whose `scan` is `Evened` in
# `surface.ron`: the marks that would stand in rows, one a repeat, come off it first
# (`scripts/visuals/even_scan.py`). And into the blue of the ARM of one that grows straw (`Tufts`) go the tufts
# that the snow pressed flat (`scripts/visuals/flattened_tufts.py`): no ground is metal.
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
#
# A bark is cut to what a tree 8 m off fills on a screen 1440 lines high, 217 pixels a metre (DERIVED, the
# same view), rounded up to a power of two: its picture spans what `bark.ron` beside it says.
set -e
cd "$(git rev-parse --show-toplevel)"

SRC="${TERRAIN_SRC:-$HOME/Downloads/overmatch-terrain-src}"
CDN="https://dl.polyhaven.org/file/ph-assets/Textures"

# The folder of the map the game plays, and what its ground's slices are cut from by their owner,
# `surface.ron`, in the arrays' order: the base, then the layers, each `pack`, after it
# `:evened:metres a side:over_m:within` where its scan is, and `:tufts` where it grows straw. The game works out
# the same (`terrain_blend::slices`).
MAP_DIR="assets/maps/$(sed -n 's/^pub(crate) const MAP_ID: &str = "\(.*\)";$/\1/p' src/map.rs)"
GROUND_SLICES="$(python3 -I - "$MAP_DIR/surface.ron" <<'PY'
import sys
sys.path.insert(0, "scripts/prop")
import ron
surface = ron.load(sys.argv[1])
def named(value, name):
    return isinstance(value, dict) and value["__struct__"] == name
def cut(pack):
    parts, scan = [pack["pack"]], pack["scan"][0]
    if named(scan, "Evened"):
        parts += ["evened", *(float(one[0]) for one in (pack["authored_m"], scan["over_m"], scan["within"]))]
    if named(pack["pattern"][0], "Tufts"):
        parts.append("tufts")
    return ":".join(map(str, parts))
print(*map(cut, [surface["base"], *surface["layers"]]))
PY
)"
GROUND_RES=2048

# What the surfaces' slices are cut from by their owner, the visual library, in the arrays' order: a line each,
# the visual, then its pack. The game works out the same (`construction_surface::palette_of`).
SURFACE_LAYERS="$(python3 -I - assets/materials/visuals.ron <<'PY'
import sys
sys.path.insert(0, "scripts/prop")
import ron
for visual, look in ron.load(sys.argv[1])["visuals"].items():
    if isinstance(look, ron.Call) and look.name == "Layer":
        print(visual, look.args[0]["pack"])
PY
)"
SURFACE_RES=1024
SHEET_RES=1024

# The packs cut as standalone maps, each as `pack:texels`: the scatter constructions' into
# `assets/constructions/<pack>/`, the Garage's into `assets/garage/<pack>/`.
BUILDING_PACKS="dark_planks:1024 wood_planks_grey:1024"
GARAGE_PACKS="concrete_floor_damaged_01:2048 whitewashed_brick:1024"

# The packs whose colour is brightened, each as `pack:times as much light`. Weathered pine that has stood
# grey in the sun for years is ASSUMED 0.35 to 0.45 in sRGB when dry, and darker in a wet spring; the boards
# of `wood_planks_grey` were scanned at a mean of 0.27 (MEASURED), and 1.7 brings them to 0.35. The cloth's own dark
# grey goes to near white, so that the colour a dressing gives it can only darken it.
LIFTED="wood_planks_grey:1.7 cloth:7"

# The packs that are one scan of ambientCG, each as `pack:scan`.
AMBIENT="cloth:Fabric030 log_bark:Bark012 straw:ThatchedRoof002A"

# The packs a script of ours draws, `scripts/visuals/<pack>.py`, each as `pack:texels`.
DRAWN_PACKS="woven_rods:512"

# The trees' barks, each as `kind:texels across the limb x texels along it`.
BARKS="willow:512x1024 poplar:512x256 fruit:256x512 linden:256x256"

TARGETS="${*:-ground surfaces $(echo "$BUILDING_PACKS $GARAGE_PACKS $DRAWN_PACKS" | sed 's/:[0-9]*//g')}"

command -v basisu >/dev/null || { echo "need basisu: brew install basis_universal" >&2; exit 1; }
mkdir -p "$SRC"

# What pack $1 stands with in the list $2; fails for a pack the list does not hold.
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
    case "$(size_in "$1" "$BUILDING_PACKS $GARAGE_PACKS")$(printf '%s\n' "$SURFACE_LAYERS" | grep " $1\$")" in
        "" | 2048) echo 4k ;;
        *)         echo 2k ;;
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

# Fetch the maps $2.. of ambientCG's pack $1 into $SRC if one is not already there.
fetch_ambient() {
    scan="$1"; shift
    for map; do
        [ -f "$SRC/${scan}_2K-JPG_$map.jpg" ] && continue
        echo "fetch ▸ $scan"
        curl -sSfL --max-time 900 -o "$SRC/$scan.zip" "https://ambientcg.com/get?file=${scan}_2K-JPG.zip"
        unzip -o -q "$SRC/$scan.zip" "*.jpg" -d "$SRC"
    done
}

# Pull the pack $1 of `AMBIENT` down and lay its maps out as the drawn packs' are.
stage_ambient() {
    scan="$(size_in "$1" "$AMBIENT")"
    fetch_ambient "$scan" Color NormalGL AmbientOcclusion Roughness
    scan="$SRC/${scan}_2K-JPG"
    magick "${scan}_Color.jpg" -colorspace RGB -evaluate multiply "$(size_in "$1" "$LIFTED" || echo 1)" \
        -colorspace sRGB -depth 8 -define png:color-type=2 "$SRC/$1_diff.png"
    magick "${scan}_NormalGL.jpg" -depth 8 -define png:color-type=2 "$SRC/$1_nor_gl.png"
    magick -size 2048x2048 \( "${scan}_AmbientOcclusion.jpg" -colorspace Gray -set colorspace sRGB \) \
        \( "${scan}_Roughness.jpg" -colorspace Gray -set colorspace sRGB \) xc:black \
        -set colorspace sRGB -combine -depth 8 -define png:color-type=2 "$SRC/$1_arm.png"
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

# The picture a pack's albedo is cut from: its master, or that brightened. $1 = pack.
albedo_source() {
    master="$(source_of "$1" diff jpg)"
    if times="$(size_in "$1" "$LIFTED")"; then
        magick "$master" -colorspace RGB -evaluate multiply "$times" -colorspace sRGB -depth 8 \
            "$SRC/$1_albedo_lifted.png" || exit 1
        echo "$SRC/$1_albedo_lifted.png"
    else
        echo "$master"
    fi
}

# The picture a ground slice is cut from. $1 = slice, $2 = map kind (albedo | nor_gl | arm), $3 = its master.
# Run in a subshell: it parts the slice at its colons.
ground_source() {
    kind="$2"
    picture="$3"
    IFS=:
    # shellcheck disable=SC2086
    set -- $1
    unset IFS
    pack="$1"
    shift
    if [ "$1" = evened ]; then
        uv run scripts/visuals/even_scan.py "$kind" "$2" "$3" "$4" "$picture" "$SRC/${pack}_${kind}_even.png" >&2 \
            || exit 1
        picture="$SRC/${pack}_${kind}_even.png"
        shift 4
    fi
    if [ "$1" = tufts ] && [ "$kind" = arm ]; then
        cp "$picture" "$SRC/${pack}_arm_tufts.png"
        picture="$SRC/${pack}_arm_tufts.png"
        uv run scripts/visuals/flattened_tufts.py "$picture" >&2 || exit 1
    fi
    echo "$picture"
}

# Cut one KTX2. $1 = map kind (albedo | nor_gl | arm), $2 = side in texels or `across x along`, $3 = output path, rest
# = source files in LAYER ORDER. More than one source writes a 2D ARRAY, one layer per file, which
# is why every layer must be cut at the same side.
#
# ALBEDO is colour: sRGB metrics (basisu's default) and sRGB-correct mip filtering, or every mip
# level darkens. NORMAL is direction data — `-normal_map` switches the codec to linear metrics and
# drops the RDO passes that smear directions, `-mip_renorm` re-normalizes each mip to unit length
# (box-filtering unit vectors shortens them, which reads as flattening relief), and the effort
# level is higher because normals show artifacts first. ARM is AO / roughness / metallic scalars (a
# ground pack's flattened tufts in place of the last): linear metrics and linear mip filtering, an
# sRGB curve applied to them is simply wrong.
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
    basisu -uastc -ktx2 -ktx2_zstandard_level 9 -mipmap -resample "${side%x*}" "${side#*x}" \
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
    albedo="$(albedo_source "$pack")"
    encode albedo "$res" "$out/${pack}_diff.ktx2" "$albedo"
    encode nor_gl "$res" "$out/${pack}_nor_gl.ktx2" "$(source_of "$pack" nor_gl png)"
    encode arm "$res" "$out/${pack}_arm.ktx2" "$(source_of "$pack" arm png)"
    echo "ktx2  ▸ $pack at ${res}² — $(du -ch "$out"/*.ktx2 | tail -1 | cut -f1)"
}

# One pack a script of ours draws, three standalone maps in its own folder.
encode_drawn() {
    side="$(size_in "$1" "$DRAWN_PACKS")"
    out="assets/constructions/$1"
    mkdir -p "$out"
    uv run "scripts/visuals/$1.py" "$SRC"
    encode albedo "$side" "$out/$1_diff.ktx2" "$SRC/$1_diff.png"
    encode nor_gl "$side" "$out/$1_nor_gl.ktx2" "$SRC/$1_nor_gl.png"
    encode arm "$side" "$out/$1_arm.ktx2" "$SRC/$1_arm.png"
    echo "ktx2  ▸ $1 at ${side}² — $(du -ch "$out"/*.ktx2 | tail -1 | cut -f1)"
}

# The ground's three arrays: one per map type, $GROUND_SLICES in their order.
encode_ground() {
    out="$MAP_DIR/derived"
    mkdir -p "$out"
    albedo_sources=""
    nor_sources=""
    arm_sources=""
    for slice in $GROUND_SLICES; do
        pack="${slice%%:*}"
        stage_sources "$pack"
        albedo="$(ground_source "$slice" albedo "$(source_of "$pack" diff jpg)")"
        nor="$(ground_source "$slice" nor_gl "$(source_of "$pack" nor_gl png)")"
        arm="$(ground_source "$slice" arm "$(source_of "$pack" arm png)")"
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
    printf '%s\n' $GROUND_SLICES > "$out/ground_packs.txt"
    echo "ktx2  ▸ the ground at ${GROUND_RES}², slices: $GROUND_SLICES —" \
        "$(du -ch "$out"/ground_*.ktx2 | tail -1 | cut -f1)"
}

# The constructions' surfaces: three arrays, one per map type, $SURFACE_LAYERS in their order.
encode_surfaces() {
    out="assets/constructions/surfaces"
    mkdir -p "$out"
    albedo_sources=""
    nor_sources=""
    arm_sources=""
    for pack in $(printf '%s\n' "$SURFACE_LAYERS" | cut -d ' ' -f 2); do
        case "$pack" in
            plaster)
                fetch_ambient PaintedPlaster017 Color NormalGL
                fetch_ambient Plaster007 Color ;;
            painted_planks)
                fetch wood_peeling_paint_weathered diff jpg
                fetch wood_peeling_paint_weathered nor_gl png
                to_8bit "$(source_of wood_peeling_paint_weathered nor_gl png)" ;;
            shingle)
                fetch wood_planks_grey diff jpg
                fetch wood_planks_grey disp jpg ;;
            log_ends)
                fetch_ambient TreeEnd002 Color NormalGL Roughness ;;
            cloth | log_bark | straw)
                stage_ambient "$pack"
                albedo_sources="$albedo_sources $SRC/${pack}_diff.png"
                nor_sources="$nor_sources $SRC/${pack}_nor_gl.png"
                arm_sources="$arm_sources $SRC/${pack}_arm.png"
                continue ;;
            *)
                stage_sources "$pack"
                albedo_sources="$albedo_sources $(albedo_source "$pack")"
                nor_sources="$nor_sources $(source_of "$pack" nor_gl png)"
                arm_sources="$arm_sources $(source_of "$pack" arm png)"
                continue ;;
        esac
        uv run "scripts/visuals/$pack.py" "$SRC"
        albedo_sources="$albedo_sources $SRC/${pack}_diff.png"
        nor_sources="$nor_sources $SRC/${pack}_nor_gl.png"
        arm_sources="$arm_sources $SRC/${pack}_arm.png"
    done
    # No names while the arrays are being cut, so a run that stops half way leaves none that hold.
    : > "$out/layers.txt"
    # shellcheck disable=SC2086
    encode albedo "$SURFACE_RES" "$out/surfaces_diff.ktx2" $albedo_sources
    # shellcheck disable=SC2086
    encode nor_gl "$SURFACE_RES" "$out/surfaces_nor_gl.ktx2" $nor_sources
    # shellcheck disable=SC2086
    encode arm "$SURFACE_RES" "$out/surfaces_arm.ktx2" $arm_sources
    printf '%s\n' "$SURFACE_LAYERS" > "$out/layers.txt"
    echo "ktx2  ▸ the surfaces at ${SURFACE_RES}² —" "$(du -ch "$out"/*.ktx2 | tail -1 | cut -f1)"
}

# One kind's bark: three maps, the ARM made of its roughness, with nothing shaded and no metal.
encode_bark() {
    kind="${1%_bark}"
    side="$(size_in "$kind" "$BARKS")" || { echo "unknown target: $1" >&2; exit 1; }
    out="assets/trees/$kind"
    mkdir -p "$out"
    for map in diff nor_gl rough; do
        [ -f "$SRC/$1_${map}_2k.jpg" ] || { echo "copy $1_${map}_2k.jpg into $SRC first (above)" >&2; exit 1; }
    done
    magick -size 2048x2048 xc:white \( "$SRC/$1_rough_2k.jpg" -colorspace Gray -set colorspace sRGB \) xc:black \
        -set colorspace sRGB -combine -depth 8 -define png:color-type=2 "$SRC/$1_arm_2k.png"
    encode albedo "$side" "$out/bark_diff.ktx2" "$SRC/$1_diff_2k.jpg"
    encode nor_gl "$side" "$out/bark_nor_gl.ktx2" "$SRC/$1_nor_gl_2k.jpg"
    encode arm "$side" "$out/bark_arm.ktx2" "$SRC/$1_arm_2k.png"
    echo "ktx2  ▸ $1 at $side — $(du -ch "$out"/bark_*.ktx2 | tail -1 | cut -f1)"
}

# One sheet of props: colour and normals.
encode_sheet() {
    sheet="${1%_sheet}"
    out="assets/constructions/sheets/$sheet"
    mkdir -p "$out"
    for map in diff nor_gl; do
        [ -f "$SRC/$1_${map}_2k.png" ] || { echo "copy $1_${map}_2k.png into $SRC first (above)" >&2; exit 1; }
    done
    encode albedo "$SHEET_RES" "$out/${sheet}_diff.ktx2" "$SRC/$1_diff_2k.png"
    encode nor_gl "$SHEET_RES" "$out/${sheet}_nor_gl.ktx2" "$SRC/$1_nor_gl_2k.png"
    echo "ktx2  ▸ $1 at ${SHEET_RES}² — $(du -ch "$out"/*.ktx2 | tail -1 | cut -f1)"
}

for target in $TARGETS; do
    case "$target" in
        ground) encode_ground ;;
        surfaces) encode_surfaces ;;
        *_bark) encode_bark "$target" ;;
        *_sheet) encode_sheet "$target" ;;
        *)
            if size_in "$target" "$DRAWN_PACKS" >/dev/null; then
                encode_drawn "$target"
            else
                encode_pack "$target"
            fi ;;
    esac
done

# NO -y_flip anywhere: basisu leaves row order alone, so the encoded texture matches the source
# PNG's top-down order exactly as bevy's PNG path did. Flipping would mirror the normal map's
# green axis against the mesh tangent basis and invert every bump into a dent.
echo "done ▸ sources kept in $SRC (outside the repo)"
