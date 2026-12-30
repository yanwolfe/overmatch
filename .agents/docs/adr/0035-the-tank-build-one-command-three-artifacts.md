# 0035 — The tank build: one command, three artifacts

Status: ACCEPTED 2026-08-12. Amends ADR-0033 (packaging, seam granularity, transcription);
0033's doctrine — the global octave grid, the gates, certification order, projection math,
human-rate recompute — stands unchanged.

Amended 2026-10-27: the certificate carries no `blend_digest`; staleness is `build.py verify`'s re-export compare.

Amended 2026-12-27 (#507): a rung is a far shape the `.blend` declares, and the build cuts none
itself (ADR-0033's amendment). `verify` exports and measures them again. The dedup by geometry digest
went with the cutter: each near mesh declares its own far shape, and two equal meshes both or neither.

Amended 2026-12-27 (#566): the certificate also vouches for the armour's meshes, for all that
`bake::manifold_gate` proves of them: whole triangles over the mesh's own vertices, none without area;
coordinates inside the certified range, at unit scale; shells that are closed, wound outward and never
pass through themselves. These are facts of the model alone, so the door proves them
(`bake::verify_asset`) before a certificate is written, CI proves them again of every committed tank,
and a start takes the certificate's word: it reads a tank only from a `CertifiedModel`, which the check
of the hash alone makes. Proving them at every start cost MEASURED 1.6 of 1.7 s a tank on a hosted
two-core machine. The certificate names the model, not the sheet nor the laws: a sheet that newly
declares a drawn part a volume, or a law tightened since, is caught by CI and not by the start that
first reads it. Such a start stops, naming the part, where the part's node is scaled, its triangles are
not whole ones over its own vertices, or a coordinate is not finite or past the 32.8 m a hull mark can
state. The other faults it does not see, and they are not harmless: a round's walk that meets an open or
self-crossing shell can stop the server in play (`ballistics::walk::WalkError`). CI closes that gap, not
the start. The door proves the view artifact; the sim artifact a start reads holds the same triangles,
which `verify` and a test hold it to.

Amended 2026-12-27 (#222): the sim artifact is no longer a byte-strip. It carried the view's vertices,
split for normals and texture coordinates nobody reads there, so a change of a tank's look changed the
server's file and with it the handshake. It now holds the view's triangles, each position once in the
order the triangles first name it, and the materials they wear by name. A client no longer compares the
two files' meshes when a tank's scene lands: the build, a test and the certificate's hashes settle that.
MEASURED: the Tiger's file 3.80 to 1.48 MB, the T-34-85's 3.26 to 1.30 MB.

Amended 2026-12-28 (#523): a fourth kind of artifact, one per year of the tank: `<id>.<year>.open.ktx2`,
how much of the sky each spot on and round the resting tank sees (`scripts/tank/openness.py`). The build
asks the game how that year stands at rest and what is drawn of it (`asset_verify --stance`), so the belts'
law has one owner. The certificate gains the field `open`: per year the picture's sha256, where its three
blocks lie, and `sources`, the game's digest of the view artifact and the lines of the sheet the stance is
read from. A client works that digest out again before play: a missing picture, another's bytes or a sheet
edited since stops the start, naming the file and the build. `verify` makes each picture again and holds
the tracked one to it within one step of 255, which is what catches a change of the belts' law or of the
light's. The server neither ships nor opens a picture.

Amended 2026-12-29 (#222): a fifth kind of artifact, `<id>.edges.bin`: for each triangle of the view
artifact, far shapes included, the sharp edges near it, by which a client draws paint worn off them
(`scripts/tank/edges.py`). It is made from the view artifact alone and certified as `edges_sha`. `verify`
holds the lists to the model by the distances they give, since another machine's last bits may order them
otherwise. The server neither ships nor opens it. Amended 2026-12-30 (#222): it also names the plate each
triangle belongs to (`scripts/tank/plates.py`), so that no two plates are painted alike.

Amended 2026-12-30 (#222): a second artifact for each year, `<id>.<year>.seams.bin`: how far each spot near a
seam of the resting tank is from it, and where rain drips off a fitting (`scripts/tank/seams.py`, run inside
Blender for its search tree). It rests on the same stance as the picture of the open sky, so the certificate's
field `open` becomes `years`: per year one `sources` and the sha256 of both files, `open_sha` and `seams_sha`,
which a client checks as before. `verify` makes the file again and holds the tracked one to it: no more than two
in a thousand of the cells near a seam may differ by more than 1.5 mm, and one drip in a hundred, which another
machine's last bits stay well within. The server neither ships nor opens it.

## Decision

One command per tank — the **build** (`scripts/tank/build.py`; the asset door becomes its
certification step). A `.blend` goes in; three shipped artifacts come out:

1. **`<id>.glb`** — the view artifact: scene, textures, and EVERY LOD level embedded.
   Rung 0 is not stored twice: it IS the meshes the scene nodes already reference; higher
   rungs are additional mesh records in the same file.
2. **`<id>.sim.glb`** — the sim artifact, derived from the certified view glb: its LOD0
   triangles, welded by position, and material names (material = membership), no normals, no
   textures, no UVs, no rungs. The server loads only this; the client loads it for the
   ballistic walk — both sides walk one file by construction, not by convention.
3. **`<id>.lod.json`** — the certificate, four fields, nothing derivable:
   `view_glb_sha` + `sim_glb_sha` (trio coherence), `mesh_count` (coverage tripwire),
   and `chains`: per unique source
   primitive, a bounding `radius_m` and ordered `rungs[{mesh, deviation_mm}]`, deviations
   strictly ascending. NO metre distances ship — the runtime derives switch distances from
   certified deviation × the active view profile (vfov, viewport height px, pixel budget)
   and recomputes them only on human-rate view events (ADR-0033 §9, §11).

## Seam granularity: the glTF primitive

The render atom is the PRIMITIVE — Bevy spawns one entity per primitive — so chains key on
(mesh, primitive), and ADR-0033 §10's multi-primitive refusal is retired deliberately, not
lifted silently. Multi-material objects stay legal for artists. Shared meshes share chains:
dedup is by source-geometry digest (the Tiger's 8 road-wheel nodes consume ONE wheel chain).
Abutting primitives decimate independently; their seam can open by at most the sum of the
two certified deviations, which the budget already bounds at switch distance.

## Runtime

One `geometry_lod` module loads the certificate as data and spawns coincident
`VisibilityRange` siblings (the mechanism the track view proved). Nothing swaps at runtime;
Bevy selects per view. The track view becomes a consumer of the same module (identity and
MirrorX variants). `SHOE_LOD_CHAIN` and every hand-transcribed measurement in Rust are
DELETED — the certificate is the single seam ADR-0033 §8 demanded. Failure law mirrors map
loading (ADR-0011): missing, malformed, or hash-mismatched trio → panic in every build; a
chain absent from the certificate renders at source detail (benign; the build's own tests
own coverage). Authored scale is a lint error (float-dust in composed matrices stays a
warning; the exporter ships translation-only nodes), so the projection carries no scale
term. Shadows inherit observer-based range selection plus the caster-proxy policy;
no shadow-specific derivation exists.

AMENDED 2026-08-19 — the track's POOLED SHOES are the one consumer that swaps. 970 extra entities
per tank, all of them moving, charged propagation, the visibility sweep and the extract scan for
four hidden siblings per drawn shoe: MEASURED 2026-08-19 on an M-series Mac at 2560×1440, the
siblings cost 0.61 ms/frame of aggregate cross-thread `propagate_descendants` going from 2 to 30
tanks (~0.1–0.3 ms wall-clock). So a shoe is one entity whose `Mesh3d` handle its BELT writes,
selected per belt from the same certified switch distances, at the distance to the belt's NEAREST
SHOE — every other shoe is further off and earns a coarser-or-equal rung, so one rung for the side
is conservative by construction. It costs MEASURED +5.0 % belt triangles against a per-shoe
selection, integrated over 5–150 m and azimuth at 45°/1440p.

What this gives up, deliberately: PER-VIEW rung selection. A `VisibilityRange` is evaluated per
view; a mesh handle cannot be, so a belt makes ONE selection, and it is made FOR THE DECLARED
PLAYER VIEW (`view::PlayerView`) — the same one fact both LOD ladders take their projection from,
read here for its eye position. Which view a rung is for is a domain question, so it is answered by
a declaration and never by counting the cameras that happen to exist: a mirror, spotter or
render-to-texture camera is not a player view and re-tunes nothing. (The nearest-active-camera rule
this replaces, shipped 2026-08-19 and retired the same day, derived that domain fact from world
shape — so an overlay camera parked on a belt silently re-tuned it for a view no player has.) The
cost accepted with that: the nearest-camera rule bounded the error in EVERY view at once — no view
was ever shown a rung it had not earned, because the belt tuned for whichever camera was closest.
The declared view abandons that bound. A secondary camera nearer the belt than the player's — a
spotter, a replay pass, a render-to-texture mirror — is shown the player's rung, which is coarser
than its own certified distance, and its screen-space error is unbounded by the certificate. The
budget holds for the one view a player actually looks through; every other view is best-effort. A
declaration that fails to resolve refuses loudly rather than holding its last rung; "no view yet" is
scheduling, not a value the selector encodes. Scene primitives keep the siblings.

AMENDED 2026-12-27 — the tank this client DRIVES draws its near parts at every distance and on every
setting (`geometry_lod::DrivenTank`); the owner's words: "own tank keeps higher detail". The follow
camera can stand past a switch (on LOW past most of them), so by distance alone the player would look
at far wheels or shoes all the time. No far shape hangs under a turret, so a turret that leaves its
tank takes none along. Price: about 0.1 ms on LOW (DERIVED). Rejected: LOW's pixel budget from 2 to 1 for every
tank, 0.81 ms with eight tanks within 42 m (MEASURED, M4), which still leaves the Tiger's wheels
plain. The bands are two constants, so bevy's table gains two slots for good.

## Locality and the source/product boundary

The certificate is PER TANK — building tank #2 touches zero tiger files. Retired with this
ADR: the global `assets/lod_manifest.json`, the four `tiger_1_link.rungN.glb` sidecars, and
`--emit-rust`. Publication is staged: binaries first, certificate last, so an interrupted
publish fails hash-loud rather than pairing stale measurements with new bytes. Source
(`.blend`, `.tank.ron`) is tracked in git; products (`.glb`, `.sim.glb`, `.lod.json`) are
LFS today and a Steam depot when distribution demands it — the boundary is drawn now so
nothing restructures then.

## YAGNI ledger (deliberate absences)

No worker pools until a measured build hurts; no hot reload (regen = restart); no
per-camera band sets (one profile: the declared player view's); no imposters/HLOD
(0033's parked list stands); no certificate schema version until schema #2 exists; no
source-only rows (`mesh_count` is the whole coverage check); no audit distances (tests
derive metres the same way the runtime does — recording both invites drift).
