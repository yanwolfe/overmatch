# pushed_assets.sh — what a range of revisions holds and changes, read as ASSETS.
#
# Sourced by CI's assets job, and by nothing else that ships. Every function here answers a question
# about a REVISION or a RANGE OF REVISIONS, never about the work tree.
#
# The vocabulary is one word: a STEM. An asset is a vehicle's sibling trio in one directory —
# `<id>.blend`, its sheet `<id>.tank.ron` and `<id>.glb` — and the stem is their common path prefix,
# `assets/tiger_1/tiger_1`, which names the whole trio and nothing else. No vehicle is written down
# in this file; a second one is discovered by the same rule that found the first.
#
# These live in their own file so the exercise script can source them and drive the real code.

# ── what a revision holds ────────────────────────────────────────────────────────────────────────

# Whether this clone holds a commit. The all-zero sha of a ref that does not exist, or no longer,
# resolves to nothing, exactly like a sha this clone does not have.
assets_holds() {   # <sha>
    git cat-file -e "${1:-}^{commit}" 2>/dev/null
}

# Every asset in one revision, as stems, sorted. The rule IS the trio: a `.blend` whose sibling
# `.tank.ron` and `.glb` are both there too. A blend with no sheet (`assets/materials/`) is not an asset,
# and a glb with no blend beside it is not one either; neither is discovered.
assets_trios() {   # <rev>
    git ls-tree -r --name-only "$1" | awk '
        /\.blend$/     { blend[substr($0, 1, length($0) - 6)] = 1; next }
        /\.tank\.ron$/ { sheet[substr($0, 1, length($0) - 9)] = 1; next }
        /\.glb$/       { model[substr($0, 1, length($0) - 4)] = 1 }
        END { for (stem in blend) if (stem in sheet && stem in model) print stem }
    ' | LC_ALL=C sort
}

# Every blend a revision holds is at `assets/<id>/<id>.blend`, or the range is refused.
#
# The canonical location is a directory directly under `assets/` named by the blend it holds (the
# shape `assets/materials/materials.blend` already has) — the shape the trio rule looks for and every
# derived path is cut from. `.gitignore` cannot state that: its negation is broad by construction
# (`!assets/*/*.blend` unignores `assets/tiger_1/scratch.blend` as readily as the source beside it),
# and a pattern language with no backreference has no way to say "named after its directory". So the
# law lives here, where it is executable, and the lane refuses a revision carrying a blend of any
# other shape rather than letting an authoring scratch file be tracked forever as though it were a
# source.
assets_blend_shape() {   # <rev>
    _stray=$(git ls-tree -r --name-only "$1" | awk '
        /\.blend$/ {
            depth = split($0, part, "/")
            stem = substr(part[depth], 1, length(part[depth]) - 6)
            if (!(depth == 3 && part[1] == "assets" && stem == part[2])) print
        }
    ')
    [ -n "$_stray" ] || return 0
    printf '\033[31m  a tracked blend is not a canonical source\033[0m — %s\n' \
        "a tracked blend is exactly assets/<id>/<id>.blend" >&2
    printf '%s\n' "$_stray" | sed 's/^/    /' >&2
    printf '  move it out of the asset directory, or name it after the directory it is in — every\n' >&2
    printf '  other blend is authoring scratch, and .gitignore unignores this shape too broadly to say so\n' >&2
    return 1
}

# The stems on stdin whose trio has a file in the changed set.
assets_changed_trios() {   # <changed-paths-file>; stems on stdin
    while read -r _stem; do
        if grep -qxF -e "$_stem.blend" -e "$_stem.tank.ron" -e "$_stem.glb" \
                     -e "$_stem.sim.glb" -e "$_stem.edges.bin" -e "$_stem.lod.json" "$1" ||
           awk -v stem="$_stem." 'index($0, stem) == 1 && /\.(open\.ktx2|seams\.bin)$/ { found = 1 }
                                  END { exit !found }' "$1"; then
            printf '%s\n' "$_stem"
        fi
    done
}

# THE SHARED SURFACE: what the build reads besides a trio's own files. A path in it moving means the
# build now answers differently about bytes that did not move, so every trio is re-verified:
#
#   - `scripts/tank/{build,trio,far_shapes,asset_door,edges,glb_ktx2,openness,plates,seams,report}.py`,
#     `scripts/toolchain.py`, `scripts/lod/measure.py` and `scripts/visuals/volume_ktx2.py` (the build
#     and its door);
#   - `scripts/encode-tank-ktx2.sh` and `.agents/blender/export_tank.py` (the door's encoder and source
#     pass), and `scripts/serial-cargo` (the door compiles the contract through it);
#   - `src/kind/stance.rs` and the modules of `src/track/` that lay a resting belt (the stance
#     what is made for each year is made from);
#   - `assets/materials/` (the source links `materials.blend` and the build reads `materials.ron`);
#   - the Rust consumer contract with the modules it certifies against,
#     `src/{bake,spec,exact,substances}*` and `src/bin/asset_verify.rs`.
#
# `src/substances.rs` is in the contract because it INTERPRETS the registry: it decides what the
# shared material data means to the gate and hands the canon file its key list, so it moves verdicts
# exactly as `assets/materials/` does. `src/bin/asset_verify.rs` is in it because it is the
# contract's EXECUTABLE surface: the adapter owns the exit status and the report the lane reads — a
# push that moves only it changes verdicts while touching no law.
#
# `src/lib.rs` is NOT in this list. The crate root is where the contract modules are wired into the
# crate at all, but it is also the whole game's root and moves on nearly every refactor — as a path
# it would re-cut every asset for pushes that never went near the contract. It is read by CONTENT
# instead: `assets_lib_exposure`, below.
#
# THE SURFACE IS THE BUILD'S OWN DECLARED DEPENDENCIES, NOT A SEPARATE OPINION: `scripts/tank/build.py`'s
# `PIPELINE_SOURCES` names what can move its artifacts, and `test_pushed_assets.sh` holds every entry of
# it to this pattern.
ASSETS_SURFACE='^(assets/materials/|scripts/toolchain\.py$|scripts/encode-tank-ktx2\.sh$|scripts/serial-cargo$|scripts/tank/(build|trio|far_shapes|asset_door|edges|glb_ktx2|openness|plates|seams|report)\.py$|scripts/lod/measure\.py$|scripts/visuals/volume_ktx2\.py$|\.agents/blender/export_tank\.py$|src/(bake|spec|exact|substances)|src/bin/asset_verify\.rs$|src/kind/stance\.rs$|src/track/(circles|derive|link_view|loop_geom|marker_model|oracle|resting|rig_geom|route|running_gear|side|wrap|contact/envelope|contact/forces)\.rs$)'

assets_shared_surface() {   # changed paths on stdin
    grep -qE "$ASSETS_SURFACE"
}

# Whether a range rewires the contract in the crate root. Only a diff inside `src/lib.rs` that
# touches a declaration of one of the four certified modules is contract exposure — swapping
# `mod bake;` for a cfg-gated or inline stub changes what the door's binary certifies against while
# touching no path `assets_shared_surface` watches. Everything else lib.rs does is game code, and a
# change that BREAKS the exposure outright is clippy's to refuse: it compiles the contract binary.
#
# FAIL TOWARD RUNNING: a baseline this clone cannot resolve (a branch's first push, a tag) answers
# yes whenever the changed set names lib.rs at all. A comment line mentioning a declaration trips it
# too — toward running, which is the cheap direction to be wrong in.
assets_lib_exposure() {   # <base> <head>; changed paths on stdin
    grep -q '^src/lib\.rs$' || return 1
    assets_holds "${1:-}" || return 0
    git diff -U0 "$1" "${2:-}" -- src/lib.rs 2>/dev/null |
        grep -qE '^[+-].*mod[[:space:]]+(bake|exact|spec|substances)[[:space:]]*[;{]'
}

# Whether a changed set moves every verdict: the shared surface, or a contract rewire in `src/lib.rs`.
assets_moves_all() {   # <changed-paths-file> <base> <head>
    assets_lib_exposure "$2" "$3" < "$1" || assets_shared_surface < "$1"
}

# A SELECTION is a file of lines: the word `all`, which selects every trio, or stems. A canonical stem
# holds a `/` (`assets_blend_shape`), so the two never meet.
#
# The trios of <rev> a selection names, sorted. A stem <rev> does not hold as a trio — one the range
# deleted — names nothing to verify.
assets_selected_trios() {   # <rev> <selection-file>
    assets_trios "$1" | while read -r _stem; do
        if grep -qxF -e all -e "$_stem" "$2"; then
            printf '%s\n' "$_stem"
        fi
    done
}

# ── whether a range of revisions can have moved any verdict ──────────────────────────────────────

# Whether anything an asset verdict is a function of changed between two revisions, and which.
#
# The shared surface (`assets_moves_all`) and the trio rule, asked over a range. The answer is left as a
# selection in `<scratch-dir>/selection`: every trio where the range moves the surface, else every trio
# it changes.
#
# FAIL TOWARD RUNNING. Every way of not knowing — a head this clone cannot resolve, a baseline that
# is absent, all zeros (a branch's first push, a tag, a shallow clone) or unrelated to the head
# after a force-push — answers YES, selects every trio and pays the 35 minutes. The opposite error
# is a lane that skips the push which broke an asset and reports success, and a lane nobody can
# trust to have run is not cheaper than one that runs.
#
# The baseline is the MERGE BASE, not the raw baseline sha: a pull request's base branch moves under
# it, and a two-tree diff against a moved base attributes other people's commits to this one. That
# error is toward running too, but it makes the reason it printed a lie.
#
# Prints one line saying which it was and why. Exit 0 = affected, 1 = not.
assets_range_affected() {   # <base> <head> <scratch-dir>
    printf 'all\n' > "$3/selection"
    if ! assets_holds "${2:-}"; then
        printf 'assets ▸ affected: %s is not a commit this clone holds\n' "${2:-<empty>}"
        return 0
    fi
    if ! assets_holds "${1:-}"; then
        printf 'assets ▸ affected: no baseline (%s) — every asset is in range\n' "${1:-<empty>}"
        return 0
    fi
    _base=$(git merge-base "$1" "$2" 2>/dev/null) || _base=
    if [ -z "$_base" ]; then
        printf 'assets ▸ affected: %s and %s have no merge base\n' "$1" "$2"
        return 0
    fi
    _changed=$3/range-changed
    git diff --name-only "$_base" "$2" > "$_changed" || {
        printf 'assets ▸ affected: %s..%s cannot be diffed\n' "$_base" "$2"
        return 0
    }
    _all=
    if assets_moves_all "$_changed" "$_base" "$2"; then _all=all; fi
    # BOTH ENDPOINTS' trios. A range that DELETES an asset holds it at the baseline and nowhere in
    # the head, so a head-side listing drops the stem before selection and the lane never runs; the
    # deleted paths are in the diff, and the trio they belong to is in the baseline's list.
    _stems=$({ assets_trios "$_base"; assets_trios "$2"; } | LC_ALL=C sort -u |
             assets_changed_trios "$_changed")
    {
        [ -z "$_all" ] || printf '%s\n' "$_all"
        [ -z "$_stems" ] || printf '%s\n' "$_stems"
    } > "$3/selection"
    if [ -z "$_all$_stems" ]; then
        printf 'assets ▸ unaffected: %s..%s changes no asset trio and no shared surface (%s path(s))\n' \
            "$_base" "$2" "$(wc -l < "$_changed" | tr -d ' ')"
        return 1
    fi
    _why=
    [ -z "$_all" ] || _why='moves the shared surface'
    [ -z "$_stems" ] || _why="${_why:+$_why; }changes $(printf '%s' "$_stems" | tr '\n' ' ')"
    printf 'assets ▸ affected: %s..%s %s\n' "$_base" "$2" "$_why"
    return 0
}

# The same decision, as the CI lane asks it: off the event, into `$GITHUB_OUTPUT`.
#
# A HAND-STARTED RUN IS ALWAYS AFFECTED, and that is what bounds the gate: a `workflow_dispatch`
# selects every trio and re-cuts it from Blender whatever changed, which is the move
# before a release. (`schedule` is answered the same way; no cron triggers CI, and the answer must
# not become "skip" if one is ever added.) `GITHUB_EVENT_NAME` is empty outside a runner, where this
# file is being driven by the suite over ranges it built itself.
#
# It writes `affected=true|false` and `stems`, the trios the verify step re-verifies, one per line
# — the CHECKOUT's (`HEAD`) trios the selection names, because the checkout is what that step reads
# off disk; on a pull request it is the merge commit, which holds the base's trios and the pull
# request's. `stems` is a multiline output rather than a file path: one channel, the one `affected`
# already uses and the suite already reads, and no file whose lifetime has to span two steps. Its
# delimiter is drawn at random, so no line of the list can end it early. Nothing else is written,
# because a workflow step that decides anything is a step no suite can run.
assets_ci_scope() {   # env: GITHUB_EVENT_NAME, ASSETS_BASE, ASSETS_HEAD, GITHUB_OUTPUT
    _scratch=$(mktemp -d)
    case "${GITHUB_EVENT_NAME:-}" in
        schedule|workflow_dispatch)
            printf 'assets ▸ affected: a %s run verifies every asset\n' "$GITHUB_EVENT_NAME"
            printf 'all\n' > "$_scratch/selection"
            _affected=true ;;
        *)
            if assets_range_affected "${ASSETS_BASE:-}" "${ASSETS_HEAD:-}" "$_scratch"; then
                _affected=true
            else
                _affected=false
            fi ;;
    esac
    _stems=
    [ "$_affected" = false ] || _stems=$(assets_selected_trios HEAD "$_scratch/selection")
    rm -rf "$_scratch"
    if [ -n "${GITHUB_OUTPUT:-}" ]; then
        _end=assets_stems_$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
        {
            printf 'affected=%s\n' "$_affected"
            printf 'stems<<%s\n' "$_end"
            [ -z "$_stems" ] || printf '%s\n' "$_stems"
            printf '%s\n' "$_end"
        } >> "$GITHUB_OUTPUT"
    fi
    [ -z "$_stems" ] || printf '%s\n' "$_stems" | sed 's/^/assets ▸ verify: /'
    printf '%s\n' "$_affected"
}
