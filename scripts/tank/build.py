"""build.py — the tank build: one command per tank, every file made from its source (ADR 0035).

    python3 scripts/tank/build.py build  assets/<id>/<id>.blend
    python3 scripts/tank/build.py verify assets/<id>/<id>.blend
    python3 scripts/tank/build.py lint   assets/<id>/<id>.blend

A `.blend` goes in; `<id>.glb`, `<id>.sim.glb`, `<id>.edges.bin`, a `<id>.<year>.open.ktx2` and a
`<id>.<year>.seams.bin` for each year of the tank and `<id>.lod.json` come out. The asset door
(`scripts/tank/asset_door.py`) is this build's CERTIFICATION STEP rather than a second entrance: it
cuts the candidate from the stored source, runs the consumer contract, the texture derivation and
the contract again, and hands back bytes nothing has published yet. Every one of its checks is
still the law, stated once, where it always was.

WHAT `build` DOES, IN ORDER
--------------------------
1. the door's chain, ending at a certified candidate in this invocation's work directory;
2. a census of that candidate's primitives — the seam is the PRIMITIVE, so a multi-material object
   has several far shapes and is not refused;
3. the far shapes the source declares, exported and measured by `scripts/tank/far_shapes.py` inside
   Blender. A part that declares none is drawn whole at every distance;
4. those appended to the candidate as additional mesh records, the rungs — the view artifact;
5. that one's near triangles, welded by position — the sim artifact;
6. the sharp edges near each triangle of the view artifact, and the plate it belongs to (`edges.py`);
7. how much of the sky each spot on and round the tank sees, one picture a year (`openness.py`), from
   the view artifact and the way the game says that year stands at rest;
8. where dirt gathers on it in lines and rain drips down its walls, one file a year, found by
   `scripts/tank/seams.py` inside Blender;
9. the certificate;
10. a STAGED publish: the binaries land, and the certificate last, so an interruption leaves a
   certificate naming bytes that are not there and every reader says so.

WHAT `verify` DOES. The same door chain, and then: the tracked trio's own coherence — its
hashes AND every constructive law its certificate body must satisfy — the tracked view glb with its
certified rung records STRIPPED held against the rebuilt candidate by the door's own
section-by-section comparison, the sim artifact re-derived from the tracked view glb and compared
byte for byte, `mesh_count` against the meshes the source actually produces, the far shapes the
source declares, exported and measured again, against the ones that ship, the edge table against what
the view artifact needs, and each year's picture of the open sky and its seams against ones made now.
Those comparisons are the staleness check. It writes nothing.

Exit is non-zero exactly when a stage refused.
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import shutil
import sys
import tempfile
import time
from typing import Dict, List, Optional

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lod"))

import asset_door  # noqa: E402  — the paths above are what make these importable
import edges  # noqa: E402
import glb_ktx2  # noqa: E402
import measure  # noqa: E402
import openness  # noqa: E402
import report  # noqa: E402
import seams  # noqa: E402
import trio as TRIO  # noqa: E402
from asset_door import Refused  # noqa: E402
from report import Check, Finding, Severity, Stage, Subject, SubjectKind  # noqa: E402

MODES = ("build", "verify", "lint")

#: The Blender half: what exports and measures the far shapes a source declares.
FAR_SHAPES = os.path.join("scripts", "tank", "far_shapes.py")
#: What finds a tank's seams and drips there.
SEAMS = os.path.join("scripts", "tank", "seams.py")

#: What can move ANY of the artifacts — the build's declared dependency list, relative to this
#: directory. Read only by `scripts/hooks/test_pushed_assets.sh`, by text: its coverage row holds
#: the CI lane's surface (`assets_shared_lanes`, `scripts/hooks/pushed_assets.sh`) to re-verify
#: every tank trio when an entry moves.
PIPELINE_SOURCES = (
    "build.py", "trio.py", "asset_door.py", "edges.py", "far_shapes.py", "glb_ktx2.py", "openness.py",
    "plates.py", "seams.py",
    "../lod/measure.py", "../visuals/volume_ktx2.py", "../toolchain.py",
    "../encode-tank-ktx2.sh", "../serial-cargo", "../../.agents/blender/export_tank.py",
    # How a tank stands at rest, which what is made for each year is made from.
    "../../src/kind/stance.rs", "../../src/track/circles.rs", "../../src/track/derive.rs",
    "../../src/track/link_view.rs", "../../src/track/loop_geom.rs",
    "../../src/track/marker_model.rs", "../../src/track/oracle.rs", "../../src/track/resting.rs",
    "../../src/track/rig_geom.rs", "../../src/track/route.rs", "../../src/track/running_gear.rs",
    "../../src/track/side.rs", "../../src/track/wrap.rs",
    "../../src/track/contact/envelope.rs", "../../src/track/contact/forces.rs",
)


# ── the build's own findings ─────────────────────────────────────────────────────────────────────

TRIO_INCOHERENT = Check(
    id="build.trio-incoherent",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="the certificate names the bytes beside it: view_glb_sha, sim_glb_sha, edges_sha and the hashes of "
        "each year hash the tracked binaries, mesh_count is the number of meshes the source produces, and "
        "every rung a chain names is a mesh record in the view artifact no scene node references",
)

SIM_NOT_DERIVED = Check(
    id="build.sim-not-derived",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="the sim artifact is what the build derives from the certified view artifact: its rung-0 "
        "triangles, the same positions in the same order, and its material names",
)


FAR_SHAPES_STALE = Check(
    id="build.far-shapes-stale",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="a tank ships the far shapes its source declares and no others, each under the deviation "
        "measured on its own bytes",
)


OPEN_SKY_STALE = Check(
    id="build.open-sky-stale",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="each year of a tank ships one picture of how much of the sky it hides, made from its view "
        "artifact and the way the game stands that year at rest",
)


SEAMS_STALE = Check(
    id="build.seams-stale",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="each year of a tank ships the seams and the drips of what is drawn of it that year",
)


EDGES_STALE = Check(
    id="build.edges-stale",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="a tank ships the sharp edges and the plates of its view artifact, each triangle's list true to "
        "the places it is asked at and each triangle on its own plate",
)


UNCUTTABLE = Check(
    id="build.uncuttable",
    stage=Stage.DERIVATION,
    severity=Severity.ERROR,
    law="the Garage's section can cut every mesh of a tank, a far shape too: it closes, for what lies "
        "inside a surface with a hole is anyone's guess, and it has no second UV set, in which a cut "
        "triangle brings its number to the shader",
)


def finding(check: Check, subject: Subject, evidence: str, repair: str) -> Finding:
    return Finding(check, subject, evidence, repair)


REBUILD = ("run `scripts/tank/build.py build` and commit the trio — the tracked artifacts are not "
           "what this source, this spec sheet and this toolchain produce")


# ── the stages, timed ────────────────────────────────────────────────────────────────────────────

class Timeline:
    """Every stage's wall clock, in the order they ran. Printed whether the build lands or refuses:
    a build that refused at minute nine is the number that decides whether a pool is due."""

    def __init__(self):
        self.rows: List[tuple] = []
        self.started = time.monotonic()

    def stage(self, name: str):
        timeline = self

        class Span:
            def __enter__(self):
                self.at = time.monotonic()
                print("build ▸ {}".format(name), flush=True)
                return self

            def __exit__(self, *_):
                timeline.rows.append((name, time.monotonic() - self.at))
                return False

        return Span()

    def render(self) -> str:
        width = max([len(name) for name, _ in self.rows] + [5])
        lines = ["timings ▸ stage wall clock"]
        for name, seconds in self.rows:
            lines.append("  {}  {:>8.1f} s".format(name.ljust(width), seconds))
        lines.append("  {}  {:>8.1f} s".format("TOTAL".ljust(width),
                                               time.monotonic() - self.started))
        return "\n".join(lines) + "\n"


# ── the shapes a source declares ─────────────────────────────────────────────────────────────────

def far_shapes(root: str, blender: str, blend: str, candidate: str, out: str) -> Dict[str, dict]:
    """The far shapes the source declares, by chain, their glbs in `out`."""
    asset_door.run_stage("far shapes", [
        blender, "--background", "--factory-startup",
        "--python", os.path.join(root, FAR_SHAPES), "--",
        "--blend", blend, "--glb", candidate, "--out", out,
    ], root)
    with open(os.path.join(out, TRIO.FAR_LIST), encoding="utf-8") as handle:
        return json.load(handle)


def same_chains(made: dict, tracked: dict) -> bool:
    """Whether the tracked chains are the ones just made, each deviation to the width of its own
    bracket: this machine and the one that measured the tracked ones need not agree closer."""
    def rest(chain):
        return dict(chain, rungs=[rung["mesh"] for rung in chain["rungs"]])

    def deviations(chain):
        return [rung["deviation_mm"] for rung in chain["rungs"]]

    return {key: rest(chain) for key, chain in made.items()} \
        == {key: rest(chain) for key, chain in tracked.items()} \
        and all(abs(ours - theirs) <= measure.bracket_mm(ours) for key in made
                for ours, theirs in zip(deviations(made[key]), deviations(tracked[key])))


def stale_far_shapes(view_blob: bytes, cert: dict, shapes: Dict[str, dict], out: str,
                     label: str) -> List[Finding]:
    """The tracked view artifact and chains against the far shapes just exported into `out`."""
    source = TRIO.strip_rungs(view_blob, cert["mesh_count"])
    rebuilt, _, chains = assemble(source, shapes, out)
    if rebuilt == view_blob and same_chains(chains, cert["chains"]):
        return []
    moved = sorted(key for key in set(chains) | set(cert["chains"]) if not same_chains(
        *({key: side[key]} if key in side else {} for side in (chains, cert["chains"]))))
    return [finding(
        FAR_SHAPES_STALE, Subject(SubjectKind.FILE, label),
        "the certificate differs from the declared shapes at {}".format(", ".join(moved)) if moved
        else "a far shape's bytes are not the ones its declaration exports to",
        REBUILD,
    )]


# ── the open sky ─────────────────────────────────────────────────────────────────────────────────

def stances(spec: str, root: str, work: str, registry: str) -> Dict[str, dict]:
    """How each year of the tank stands at rest, which the game says of the trio beside `spec`."""
    told = os.path.join(work, "stance.json")
    with open(told, "wb") as handle:
        asset_door.run_stage("stance", asset_door.contract(registry, "--stance", spec), root,
                             stdout=handle)
    with open(told, encoding="utf-8") as handle:
        return json.load(handle)


def open_sky(view_blob: bytes, years: Dict[str, dict]):
    """`(each year's picture, where its blocks lie)`."""
    made = {year: openness.bake(view_blob, stance) for year, stance in years.items()}
    return {year: picture for year, (picture, _) in made.items()}, \
        {year: blocks for year, (_, blocks) in made.items()}


def stale_pictures(tracked: Dict[str, dict], cert: dict, view_blob: bytes, years: Dict[str, dict],
                   label: str) -> List[Finding]:
    """The tracked years' rows and pictures, beside the model `label`, against ones made now."""
    pictures, blocks = open_sky(view_blob, years)

    def moved(year):
        if year not in years:
            return "the tank has no such year"
        if year not in cert["years"]:
            return "the year has no picture"
        now = {"sources": years[year]["sources"], **blocks[year]}
        apart = sorted(field for field in set(now) | set(cert["years"][year]) if not field.endswith("_sha")
                       and now.get(field) != cert["years"][year].get(field))
        if apart:
            return "its row differs from a new one at {}".format(", ".join(apart))
        return openness.difference(tracked[year]["open"], pictures[year])

    found = ((year, moved(year)) for year in sorted(set(years) | set(cert["years"])))
    return [finding(OPEN_SKY_STALE, Subject(SubjectKind.FILE, TRIO.year_path(label, year, "open")),
                    what, REBUILD) for year, what in found if what]


# ── the seams ────────────────────────────────────────────────────────────────────────────────────

def seams_of(root: str, blender: str, view_blob: bytes, years: Dict[str, dict], work: str) -> Dict[str, bytes]:
    """Each year's file of seams and drips."""
    view, told, out = (os.path.join(work, name) for name in ("seams.glb", "seams.json", "seams"))
    with open(view, "wb") as handle:
        handle.write(view_blob)
    with open(told, "w", encoding="utf-8") as handle:
        json.dump(years, handle)
    asset_door.run_stage("seams", [
        blender, "--background", "--factory-startup", "--python", os.path.join(root, SEAMS), "--",
        "--glb", view, "--stances", told, "--out", out,
    ], root)
    made = {}
    for year in years:
        with open(os.path.join(out, year + TRIO.YEAR_SUFFIXES["seams"]), "rb") as handle:
            made[year] = handle.read()
    return made


# ── assembling the trio ──────────────────────────────────────────────────────────────────────────

def assemble(candidate_blob: bytes, shapes: Dict[str, dict], out: str):
    """The view artifact, its mesh count and the certificate's chains, from the far shapes in `out`.

    THE PACKING ORDER IS THE CHAIN'S NAME, so two builds of one source are one set of bytes.
    """
    embedded, chains = [], {}
    for chain in sorted(shapes):
        shape = shapes[chain]
        name = "{}_LOD1".format(chain)
        with open(os.path.join(out, shape["glb"]), "rb") as handle:
            embedded.append((name, handle.read()))
        chains[chain] = {"radius_m": shape["radius_m"],
                         "rungs": [{"mesh": name, "deviation_mm": shape["deviation_mm"]}]}
    view_blob, mesh_count = TRIO.embed_rungs(candidate_blob, embedded)
    return view_blob, mesh_count, chains


def uncuttable(view_blob: bytes) -> List[Finding]:
    js, _ = glb_ktx2.parse_glb(view_blob, "<view>")

    def refused(name, index, evidence, repair):
        return finding(UNCUTTABLE, Subject(SubjectKind.MESH, "{}#{}".format(name, index)),
                       evidence, repair)

    return [refused(name, index, "{} edge(s) have a triangle on one side alone".format(edges),
                    "close the mesh in the source scene, or merge corners that only look like one")
            for name, index, edges in TRIO.unclosed(view_blob)] + [
        refused(mesh.get("name"), index, "it carries TEXCOORD_1",
                "take the second UV layer off the mesh in the source scene")
        for mesh in js["meshes"] for index, primitive in enumerate(mesh["primitives"])
        if "TEXCOORD_1" in primitive["attributes"]]


# ── the modes ────────────────────────────────────────────────────────────────────────────────────

def staged_candidate(blend: str, spec: str, glb: str, root: str, work: str, blender: str) -> str:
    """The door's certified candidate, in this invocation's work directory and published nowhere.

    Every check the door makes has run by the time this returns; what has NOT happened is the
    replacement of the tracked model, which is this build's to do once the rungs are in.

    The door's CHAIN is driven rather than its wrapper, so a refusal arrives as the door's own
    `Refused` — its stage and its findings — and this build's verdict line names the stage that
    actually said no instead of naming the door.
    """
    out = os.path.join(work, os.path.basename(glb))
    asset_door.chain("export", blend, spec, glb, root, work, blender, stage_to=out)
    return out


def build(blend: str, spec: str, glb: str, root: str, work: str, blender: str,
          timeline: Timeline) -> int:
    with timeline.stage("door (export chain)"):
        candidate = staged_candidate(blend, spec, glb, root, work, blender)
    with open(candidate, "rb") as handle:
        candidate_blob = handle.read()

    with timeline.stage("census"):
        gltf, binary = measure.glb_chunks_from_bytes(candidate_blob, candidate)
        rows = TRIO.census(gltf, binary)
        for row in rows:
            if "refusal" in row:
                print("build ▸ census: {} carries no chain — {}".format(
                    row["chain"], row["refusal"]), flush=True)
        print("build ▸ census: {} primitive(s) over {} mesh(es), {} triangles".format(
            len(rows), len(gltf.get("meshes", [])), sum(row.get("tris", 0) for row in rows)),
              flush=True)

    with timeline.stage("far shapes"):
        out = os.path.join(work, "far-shapes")
        shapes = far_shapes(root, blender, blend, candidate, out)

    with timeline.stage("assemble"):
        view_blob, mesh_count, chains = assemble(candidate_blob, shapes, out)
        findings = uncuttable(view_blob)
    if findings:
        raise Refused("assemble", findings)

    with timeline.stage("sim artifact"):
        sim_blob = TRIO.sim_bytes(view_blob, mesh_count)

    with timeline.stage("edges"):
        edges_blob = edges.table(view_blob)

        def certificate(rows):
            return TRIO.certificate(*map(TRIO.sha256_bytes, (view_blob, sim_blob, edges_blob)),
                                    mesh_count, chains, rows)

    with timeline.stage("open sky"):
        # The game reads a tank from its folder, so it is asked of this one before the tracked one:
        # the models made here beside what is written by hand.
        folder = os.path.join(work, os.path.splitext(os.path.basename(glb))[0])
        os.mkdir(folder)
        for written in sorted(glob.glob(os.path.join(os.path.dirname(spec), "*.ron"))):
            shutil.copy(written, folder)
        staged_spec = os.path.join(folder, os.path.basename(spec))
        TRIO.publish(os.path.join(folder, os.path.basename(glb)), view_blob, sim_blob, edges_blob,
                     {}, certificate({}))
        years = stances(staged_spec, root, work, asset_door.registry_of(blend))
        pictures, blocks = open_sky(view_blob, years)

    with timeline.stage("seams"):
        lines = seams_of(root, blender, view_blob, years, work)

    with timeline.stage("publish"):
        by_year = {year: {"open": pictures[year], "seams": lines[year]} for year in years}
        rows = {year: {"sources": years[year]["sources"],
                       **{what + "_sha": TRIO.sha256_bytes(blob) for what, blob in made.items()},
                       **blocks[year]} for year, made in by_year.items()}
        published = TRIO.publish(glb, view_blob, sim_blob, edges_blob, by_year, certificate(rows))
    for path in (*published, *(TRIO.year_path(glb, year, what) for year in years for what in by_year[year])):
        print("build ▸ published {} — {:.1f} MB, sha256 {}".format(
            os.path.relpath(path, root), os.path.getsize(path) / 1e6, TRIO.sha256_file(path),
        ), flush=True)
    print("build ▸ {} primitive(s) have a far shape".format(len(chains)), flush=True)
    return 0


def verify(blend: str, spec: str, glb: str, root: str, work: str, blender: str,
           timeline: Timeline) -> int:
    """The tracked trio against what this source and this pipeline produce now.

    STALENESS IS THE RE-EXPORT COMPARE. The candidate is cut afresh from the stored source by the
    current pipeline under the pinned toolchain, so an input change that moves a byte of it — the
    source, the material library it links, the spec sheet's canon, the pipeline's own code, a pin —
    leaves the tracked view glb differing from it, and `compare` refuses. The prop build's `verify`
    is the same law for a tree: its re-export is compared with the tracked glb byte for byte.

    Far shapes are part of the stored source, so they are held the same way: exported and measured
    again, their bytes must be the tracked ones, and their deviations to the measure's own width.
    """
    view_path, sim_path, edges_path, cert_path = TRIO.paths(glb)
    findings: List[Finding] = []
    for path in (view_path, sim_path, edges_path, cert_path):
        if not os.path.isfile(path):
            raise Refused("trio", [finding(
                TRIO_INCOHERENT, Subject(SubjectKind.FILE, os.path.relpath(path, root)),
                "the trio is incomplete: this artifact is not here",
                REBUILD,
            )])
    with open(view_path, "rb") as handle:
        view_blob = handle.read()
    with open(sim_path, "rb") as handle:
        sim_blob = handle.read()
    with open(edges_path, "rb") as handle:
        edges_blob = handle.read()
    with open(cert_path, "rb") as handle:
        cert = json.loads(handle.read().decode())
    by_year = TRIO.read_years(glb)

    with timeline.stage("certificate"):
        failures = TRIO.coherence(cert, view_blob, sim_blob, edges_blob, by_year)
        findings += [
            finding(TRIO_INCOHERENT, Subject(SubjectKind.FILE, os.path.relpath(cert_path, root)),
                    text, REBUILD)
            for text in failures
        ]
    if findings:
        raise Refused("certificate", findings)

    with timeline.stage("sim artifact"):
        rebuilt = TRIO.sim_bytes(view_blob, cert["mesh_count"])
        if rebuilt != sim_blob:
            findings.append(finding(
                SIM_NOT_DERIVED, Subject(SubjectKind.FILE, os.path.relpath(sim_path, root)),
                "the sim artifact is {} byte(s) and the one derived from the tracked view artifact "
                "is {} byte(s)".format(len(sim_blob), len(rebuilt)),
                REBUILD,
            ))
        else:
            view_triangles = TRIO.triangles(view_blob, cert["mesh_count"])
            sim_triangles = TRIO.triangles(sim_blob, cert["mesh_count"])
            moved = sorted(
                key for key in view_triangles
                if view_triangles[key] != sim_triangles.get(key)
            )
            if moved:
                findings.append(finding(
                    SIM_NOT_DERIVED, Subject(SubjectKind.FILE, os.path.relpath(sim_path, root)),
                    "{} primitive(s) hold different triangles on the two sides, the first "
                    "being {}".format(len(moved), moved[0]),
                    REBUILD,
                ))
    if findings:
        raise Refused("sim artifact", findings)

    with timeline.stage("door (export chain)"):
        candidate = staged_candidate(blend, spec, glb, root, work, blender)

    with timeline.stage("compare"):
        # THE TRACKED FILE'S OWN CONTAINER, before anything is taken out of it. `strip_rungs`
        # re-serializes canonically, so framing, an extra chunk or non-canonical JSON/padding would
        # be laundered by the comparison below — the door's container law is asked here, of the
        # bytes on disk.
        label = os.path.relpath(view_path, root)
        view_js, view_bin = glb_ktx2.parse_glb(view_blob, label)
        findings += asset_door.container_sections(view_blob, view_js, view_bin, label)
        stripped = TRIO.strip_rungs(view_blob, cert["mesh_count"])
        source_js, _ = glb_ktx2.read_glb(candidate)
        if len(source_js.get("meshes", [])) != cert["mesh_count"]:
            findings.append(finding(
                TRIO_INCOHERENT, Subject(SubjectKind.FILE, os.path.relpath(cert_path, root)),
                "mesh_count is {} and the source produces {} mesh(es)".format(
                    cert["mesh_count"], len(source_js.get("meshes", []))),
                REBUILD,
            ))
        findings += asset_door.divergence(stripped, os.path.relpath(view_path, root), candidate)
    if findings:
        raise Refused("compare", findings)

    with timeline.stage("far shapes"):
        out = os.path.join(work, "far-shapes")
        findings += stale_far_shapes(
            view_blob, cert, far_shapes(root, blender, blend, candidate, out), out, label)
        findings += uncuttable(view_blob)
    if findings:
        raise Refused("far shapes", findings)

    with timeline.stage("edges"):
        findings += [finding(EDGES_STALE, Subject(SubjectKind.FILE, os.path.relpath(edges_path, root)),
                             text, REBUILD) for text in edges.faults(view_blob, edges_blob)]
    if findings:
        raise Refused("edges", findings)

    with timeline.stage("open sky"):
        years = stances(spec, root, work, asset_door.registry_of(blend))
        findings += stale_pictures(by_year, cert, view_blob, years, label)
    if findings:
        raise Refused("open sky", findings)

    with timeline.stage("seams"):
        for year, made in seams_of(root, blender, view_blob, years, work).items():
            what = seams.difference(by_year[year]["seams"], made)
            if what:
                findings.append(finding(
                    SEAMS_STALE, Subject(SubjectKind.FILE, TRIO.year_path(label, year, "seams")), what, REBUILD))
    if findings:
        raise Refused("seams", findings)
    print("build ▸ compare: {} carries the rebuilt candidate under {} chain(s) naming {} rung(s)"
          .format(os.path.relpath(view_path, root), len(cert["chains"]),
                  sum(len(chain["rungs"]) for chain in cert["chains"].values())), flush=True)
    return 0


# ── the command line ─────────────────────────────────────────────────────────────────────────────

def parse(argv: Optional[List[str]] = None):
    parser = argparse.ArgumentParser(prog="build.py", allow_abbrev=False)
    parser.add_argument("mode", choices=MODES)
    parser.add_argument("blend", help="assets/<id>/<id>.blend — the sole model truth")
    parser.add_argument("--spec", help="TEST ONLY: the spec sheet, which otherwise derives from "
                                       "the blend's stem")
    parser.add_argument("--glb", help="TEST ONLY: the tracked model, which otherwise derives from "
                                      "the blend's stem")
    return parser.parse_args(argv)


def run(mode: str, blend: str, spec: Optional[str] = None, glb: Optional[str] = None) -> int:
    """One invocation. Returns the exit code: non-zero exactly when a stage refused."""
    blend = os.path.abspath(blend)
    stem = os.path.splitext(blend)[0]
    spec = os.path.abspath(spec or stem + ".tank.ron")
    glb = os.path.abspath(glb or stem + ".glb")
    if mode == "lint":
        return asset_door.door("lint", blend, spec, glb)

    timeline = Timeline()
    findings, blender = asset_door.preflight(mode)
    stage = "toolchain"
    if not findings:
        try:
            root = asset_door.repo_root()
            with tempfile.TemporaryDirectory(prefix="tank-build-") as work:
                if mode == "build":
                    build(blend, spec, glb, root, work, blender, timeline)
                else:
                    verify(blend, spec, glb, root, work, blender, timeline)
        except Refused as refusal:
            stage, findings = refusal.stage, refusal.findings
        else:
            print(timeline.render(), end="", flush=True)
            print("build ▸ {} certified".format(mode), flush=True)
            return 0

    report.emit(report.sorted_findings(findings))
    print(timeline.render(), end="", flush=True)
    print("build ▸ {} refused at {}{}".format(
        mode, stage, " — the tracked trio is unchanged" if mode == "build" else "",
    ), flush=True)
    report.refuse(stage)
    return 1


def main() -> int:
    arguments = parse()
    return run(arguments.mode, arguments.blend, arguments.spec, arguments.glb)


if __name__ == "__main__":
    sys.exit(main())
