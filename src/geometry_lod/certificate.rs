//! The tank build's certificate, read as data (ADR-0035).
//!
//! NO METRE DISTANCES SHIP. The certificate carries a chain's bounding `radius_m` and its rungs'
//! certified `deviation_mm`; the metres a [`VisibilityRange`] is written with are derived here,
//! against the active [`ViewProfile`] — the shared live view (`crate::view`) spent at this
//! ladder's own pixel budget — and are recomputed when that profile moves.
//!
//! # The failure law is map loading's (ADR-0011)
//!
//! A missing certificate, a malformed one, or a trio member whose bytes do not reproduce the
//! sha256 the certificate recorded is a panic in every build, naming the file. The certificate is
//! the seam ADR-0033 §8 demanded: measurements paired with the wrong bytes are a claim about a
//! surface that is not on screen, and the pairing is exactly what a staged publish can interrupt.
//! The sim artifact's hash also carries the door's proof of the armour to a start, which does not
//! repeat it (ADR-0035): [`CertifiedModel`], which only the check makes, is all a tank is read from.
//!
//! EACH SIDE FINGERPRINTS WHAT IT READS. The dedicated server opens only `<id>.sim.glb`, so it
//! verifies `sim_glb_sha`; a client opens both models, their sharp edges and what is made for each year
//! ([`YearFile`]), and verifies them all. [`TrioMember`] is that choice, made by the composition root
//! rather than probed for.
//!
//! A CHAIN ABSENT FROM THE CERTIFICATE IS NOT A FAILURE — that primitive renders at source detail.
//! Coverage is the build's own (`mesh_count` is its tripwire), and a runtime refusal there would
//! turn "this mesh declares no far shape" into a crash.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use bevy::camera::visibility::VisibilityRange;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::kind::{KindId, folder_file};
use crate::view::ViewProfile;

// ---------------------------------------------------------------------------------------------
// The document
// ---------------------------------------------------------------------------------------------

/// `<id>.lod.json` — the whole certificate. Field-for-field the document `scripts/tank/trio.py`
/// writes, with unknown fields refused so a schema that grows arrives as a named panic instead of
/// as a silently ignored half.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Certificate {
    /// sha256 of `<id>.glb`.
    pub(crate) view_glb_sha: String,
    /// sha256 of `<id>.sim.glb`.
    pub(crate) sim_glb_sha: String,
    /// sha256 of `<id>.edges.bin`.
    pub(crate) edges_sha: String,
    /// Where rung mesh records begin in the view glb: mesh indices `[0, mesh_count)` are the
    /// scene's own meshes, `[mesh_count, ..)` are the rungs.
    pub(crate) mesh_count: usize,
    /// Per unique source primitive, keyed `<meshName>#<primitiveIndex>`.
    pub(crate) chains: BTreeMap<String, Chain>,
    /// Per year of the tank's sheet, what is made for it.
    pub(crate) years: BTreeMap<u16, Year>,
}

/// What is made for one year of a tank ([`YearFile`]), and where the blocks of its picture of the open sky
/// lie: three of them, one over the other (`scripts/tank/openness.py`).
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Year {
    /// The [`crate::kind::stance::sources`] it was made from.
    sources: String,
    /// sha256 of [`YearFile::Open`].
    open_sha: String,
    /// sha256 of [`YearFile::Seams`].
    seams_sha: String,
    /// Fixed to the hull, over all that is drawn of it, its belts and wheels included.
    pub(crate) hull: Block,
    /// Fixed to the turret's node.
    pub(crate) turret: Block,
    /// Fixed to the hull, over the ground under and round it.
    pub(crate) ground: Block,
}

/// Where one block of a picture lies.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Block {
    /// Its lowest corner in the frame of what it is fixed to, m.
    pub(crate) low_m: [f32; 3],
    /// The edge of a cell, m.
    pub(crate) cell_m: f32,
    /// How many cells it has along x, y and z.
    pub(crate) cells: [NonZeroU32; 3],
    /// Its lowest layer of the picture: a layer is one height, x across and z down.
    pub(crate) first_layer: u32,
}

/// One source primitive's ladder.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Chain {
    /// The primitive's bounding radius about its own origin, metres — the conservative slack every
    /// switch distance carries (ADR-0033 §9).
    pub(crate) radius_m: f32,
    /// Ordered, deviations strictly ascending. A rung record carries NO material: a rung wears its
    /// source primitive's material at bind time.
    pub(crate) rungs: Vec<Rung>,
}

/// One rung: the mesh record's name in the view glb, and the certified upper bound on its worst
/// deviation from the level it replaces.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rung {
    pub(crate) mesh: String,
    pub(crate) deviation_mm: f32,
}

// ---------------------------------------------------------------------------------------------
// The trio on disk
// ---------------------------------------------------------------------------------------------

/// A shipped artifact the certificate fingerprints.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TrioMember {
    /// `<id>.glb` — scene, textures, every rung. The render path's file.
    View,
    /// `<id>.sim.glb` — the near triangles, welded by position, and material names. The ballistic
    /// walk's file, on the server and on the client alike.
    Sim,
    /// `<id>.edges.bin` — the sharp edges near each triangle of the view artifact, and the plate it
    /// belongs to (`scripts/tank/edges.py`), a client's alone.
    Edges,
}

impl TrioMember {
    /// The artifact's file name suffix under `assets/<id>/<id>`.
    pub(crate) const fn suffix(self) -> &'static str {
        match self {
            Self::View => ".glb",
            Self::Sim => ".sim.glb",
            Self::Edges => ".edges.bin",
        }
    }

    /// The certificate field this member's bytes must reproduce.
    fn recorded_sha(self, certificate: &Certificate) -> &str {
        match self {
            Self::View => &certificate.view_glb_sha,
            Self::Sim => &certificate.sim_glb_sha,
            Self::Edges => &certificate.edges_sha,
        }
    }
}

/// A shipped artifact made for each year of a tank, a client's alone.
#[derive(Clone, Copy, Debug)]
pub(crate) enum YearFile {
    /// `<id>.<year>.open.ktx2` — how much of the sky each spot on and round the tank sees, a 3D picture.
    Open,
    /// `<id>.<year>.seams.bin` — where dirt gathers in lines and rain drips (`scripts/tank/seams.py`).
    Seams,
}

/// `assets/<id>/<id>.lod.json`.
pub(crate) fn certificate_path(root: &Path, id: &str) -> PathBuf {
    root.join(folder_file(id, ".lod.json"))
}

/// `assets/<id>/<id><suffix>`.
pub(crate) fn member_path(root: &Path, id: &str, member: TrioMember) -> PathBuf {
    root.join(folder_file(id, member.suffix()))
}

/// The command that makes a tank's trio, for the refusals that ask for a rebuild.
pub(crate) fn rebuild_command(id: &str) -> String {
    format!("`python3 scripts/tank/build.py build assets/{id}/{id}.blend`")
}

/// Read and parse `<id>.lod.json`, or abort naming it.
pub(crate) fn load(root: &Path, id: &str) -> Certificate {
    let path = certificate_path(root, id);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "geometry_lod: the certificate {} could not be read ({err}). The trio `<id>.glb`, \
             `<id>.sim.glb`, `<id>.lod.json` ships together — rebuild it with {}",
            path.display(),
            rebuild_command(id),
        )
    });
    parse(&text, &path)
}

/// The pure half of [`load`]: text in, certificate out, panic naming the file on anything else.
pub(crate) fn parse(text: &str, path: &Path) -> Certificate {
    let certificate: Certificate = serde_json::from_str(text).unwrap_or_else(|err| {
        panic!(
            "geometry_lod: the certificate {} is malformed ({err}). It carries exactly \
             view_glb_sha, sim_glb_sha, edges_sha, mesh_count, chains and years — rebuild the trio rather \
             than editing it",
            path.display(),
        )
    });
    validate(&certificate, path);
    certificate
}

/// The shape [`Chain::bands`] is only meaningful over: every number finite and positive, every
/// chain carrying at least one rung, and deviations STRICTLY ASCENDING.
///
/// Parsing is not enough. A document can deserialize, reproduce both recorded hashes and still be
/// nonsense — descending deviations produce a band that ends before it starts, a repeated deviation
/// produces an empty one, a negative radius pulls a switch inside the camera. Bevy reads a range as
/// `distance >= start && distance < end`, so those are not loud failures at the seam: they are a
/// level that never draws, or two that draw at once, discovered by eye. The certificate is required
/// data (ADR-0011), so a violated invariant here is a panic in every build.
fn validate(certificate: &Certificate, path: &Path) {
    let refuse = |what: String| -> ! {
        panic!(
            "geometry_lod: the certificate {} is malformed — {what}. Rebuild the trio rather than \
             editing it",
            path.display(),
        )
    };
    for (key, chain) in &certificate.chains {
        if !chain.radius_m.is_finite() || chain.radius_m <= 0.0 {
            refuse(format!(
                "chain `{key}` carries radius_m {} and a bounding radius is a positive length",
                chain.radius_m
            ));
        }
        if chain.rungs.is_empty() {
            refuse(format!(
                "chain `{key}` carries no rung; a chain with nothing under it is an ABSENT chain, \
                 which the certificate records by not naming the primitive at all"
            ));
        }
        let mut previous = 0.0_f32;
        for rung in &chain.rungs {
            if rung.mesh.is_empty() {
                refuse(format!("chain `{key}` carries a rung with no mesh name"));
            }
            if !rung.deviation_mm.is_finite() || rung.deviation_mm <= previous {
                refuse(format!(
                    "chain `{key}` rung `{}` carries deviation_mm {} against the {previous} before \
                     it; deviations are finite, positive and strictly ascending, or the bands they \
                     derive gap and overlap",
                    rung.mesh, rung.deviation_mm,
                ));
            }
            previous = rung.deviation_mm;
        }
    }
    for (year, open) in &certificate.years {
        let mut layer = 0;
        for (name, block) in [
            ("hull", &open.hull),
            ("turret", &open.turret),
            ("ground", &open.ground),
        ] {
            let placed = block.low_m.iter().all(|low| low.is_finite());
            if !placed || !block.cell_m.is_finite() || block.cell_m <= 0.0 {
                refuse(format!(
                    "the {name} block of {year} has its corner at {:?} and cells of {} m",
                    block.low_m, block.cell_m
                ));
            }
            if block.first_layer != layer {
                refuse(format!(
                    "the {name} block of {year} starts at layer {} and the one under it ends at \
                     {layer}",
                    block.first_layer
                ));
            }
            layer += block.cells[1].get();
        }
    }
}

/// A trio member on disk whose bytes its certificate names. [`verify_member`] alone makes one.
pub(crate) struct CertifiedModel(PathBuf);

impl CertifiedModel {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

/// Tank `id`'s trio member, held to its own certificate.
pub(crate) fn certified(root: &Path, id: &str, member: TrioMember) -> CertifiedModel {
    verify_member(&load(root, id), root, id, member)
}

/// Fingerprint one trio member against the certificate, or abort naming both.
///
/// The whole file is hashed: the recorded sha is over the artifact's bytes as published, and a
/// partial read certifies a prefix.
pub(crate) fn verify_member(
    certificate: &Certificate,
    root: &Path,
    id: &str,
    member: TrioMember,
) -> CertifiedModel {
    let path = member_path(root, id, member);
    verify_bytes(&path, member.recorded_sha(certificate), root, id);
    CertifiedModel(path)
}

/// Where `file` of year `id` lies and the year's row, once the certificate names its bytes; or abort naming
/// it. `sources` is what one made now would be made from ([`crate::kind::stance::sources`]).
pub(crate) fn verify_year<'a>(
    certificate: &'a Certificate,
    root: &Path,
    id: &KindId,
    sources: &str,
    file: YearFile,
) -> (PathBuf, &'a Year) {
    let suffix = match file {
        YearFile::Open => "open.ktx2",
        YearFile::Seams => "seams.bin",
    };
    let path = root.join(folder_file(&id.tank, &format!(".{}.{suffix}", id.year)));
    let stale = |why: &str| -> ! {
        panic!(
            "geometry_lod: {}, a file of {id}, {why} — make it with {}",
            path.display(),
            rebuild_command(&id.tank),
        )
    };
    let Some(year) = certificate.years.get(&id.year) else {
        stale("was never made: the certificate has no row for the year")
    };
    if year.sources != sources {
        stale("is stale: the model, or the sheet's belts, turret or drawn parts, changed since")
    }
    let recorded = match file {
        YearFile::Open => &year.open_sha,
        YearFile::Seams => &year.seams_sha,
    };
    verify_bytes(&path, recorded, root, &id.tank);
    (path, year)
}

/// Hold the bytes at `path` to the sha256 tank `id`'s certificate records, or abort naming both.
fn verify_bytes(path: &Path, recorded: &str, root: &Path, id: &str) {
    let measured = sha256_file(path).unwrap_or_else(|err| {
        panic!(
            "geometry_lod: {} could not be read ({err}), and the certificate {} names its \
             sha256 — the trio is incomplete",
            path.display(),
            certificate_path(root, id).display(),
        )
    });
    assert!(
        measured == recorded,
        "geometry_lod: {} hashes to {measured} and the certificate {} records {recorded}. The \
         certificate's measurements belong to other bytes than the ones on disk — rebuild the \
         trio with {}",
        path.display(),
        certificate_path(root, id).display(),
        rebuild_command(id),
    );
}

/// [`sha256`] of a file, streamed — the artifacts run to tens of megabytes and never need to be
/// resident to be fingerprinted.
pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    sha256(std::fs::File::open(path)?)
}

pub(crate) fn sha256(mut from: impl std::io::Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1 << 16];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
            out
        }))
}

impl Rung {
    /// The certified deviation in METRES — the unit the projection works in
    /// ([`ViewProfile::switch_distance_m`]). The certificate quotes millimetres because that is the
    /// scale a silhouette deviation is measured at; this is the one place the two meet.
    pub(crate) fn deviation_m(&self) -> f32 {
        self.deviation_mm / 1000.0
    }
}

impl Chain {
    /// Where each rung TAKES OVER, nearest first: `switches[i]` is the distance beyond which
    /// `rungs[i]` is legal. Strictly ascending, because the certified deviations are.
    ///
    /// [`Self::bands`] is the same list stated as ranges for the consumers bevy selects for;
    /// [`Self::level_at`] answers one distance for those that select by hand
    /// ([`crate::track::link_view`]'s belts).
    pub(crate) fn switches(&self, view: ViewProfile) -> Vec<f32> {
        self.rungs
            .iter()
            .map(|rung| view.switch_distance_m(rung.deviation_m(), self.radius_m))
            .collect()
    }

    /// The level that owns `distance_m` under `view`: 0 the source, `1 + i` rung `i`. A boundary
    /// belongs to the level that takes over there, as in [`Self::bands`]; a distance nearer than
    /// every switch is the source's.
    pub(crate) fn level_at(&self, view: ViewProfile, distance_m: f32) -> usize {
        (self.rungs).partition_point(|rung| {
            view.switch_distance_m(rung.deviation_m(), self.radius_m) <= distance_m
        })
    }

    /// The complementary ranges this chain's levels own: `[0, s₁) [s₁, s₂) … [sₙ, ∞)`, one entry
    /// per level with rung 0 (the source primitive) first.
    ///
    /// Each range ends exactly where the next begins, and `VisibilityRange::is_visible_at_all` is
    /// half-open `[start, end)` (bevy_camera 0.20.1 `visibility/range.rs`), so every distance in
    /// `[0, ∞)` is owned by exactly one level — no gap, no double-draw.
    ///
    /// `abrupt`, so `use_aabb` stays false and the distance is measured to the entity ORIGIN, which
    /// is what [`ViewProfile::switch_distance_m`]'s radius slack is priced against. Abrupt rather
    /// than crossfaded: a dithered range compiles a second permutation of every pipeline it touches
    /// for a sub-budget transition.
    pub(crate) fn bands(&self, view: ViewProfile) -> Vec<VisibilityRange> {
        let starts = self.switches(view);
        (0..=starts.len())
            .map(|level| {
                let start = if level == 0 { 0.0 } else { starts[level - 1] };
                let end = starts.get(level).copied().unwrap_or(f32::INFINITY);
                VisibilityRange::abrupt(start, end)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic trio on disk: two artifacts of arbitrary bytes and a certificate that names
    /// their real hashes. Enough to exercise the whole failure law without copying 68 MB.
    struct Trio {
        root: PathBuf,
    }

    impl Trio {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "overmatch-trio-{label}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(root.join("t")).unwrap();
            let trio = Self { root };
            trio.write(TrioMember::View, b"view bytes");
            trio.write(TrioMember::Sim, b"sim bytes");
            trio.write(TrioMember::Edges, b"edges");
            std::fs::write(trio.of_year("open.ktx2"), b"open sky").unwrap();
            std::fs::write(trio.of_year("seams.bin"), b"seams").unwrap();
            trio.write_certificate(&trio.certificate_text());
            trio
        }

        fn of_year(&self, suffix: &str) -> PathBuf {
            self.root.join(format!("t/t.1944.{suffix}"))
        }

        fn write(&self, member: TrioMember, bytes: &[u8]) {
            std::fs::write(member_path(&self.root, "t", member), bytes).unwrap();
        }

        fn write_certificate(&self, text: &str) {
            std::fs::write(certificate_path(&self.root, "t"), text).unwrap();
        }

        fn certificate_text(&self) -> String {
            self.certificate_with(
                r#"{"radius_m": 0.5, "rungs": [{"mesh": "M#0_LOD1", "deviation_mm": 4.0}]}"#,
            )
        }

        /// The same coherent document around a chosen `M#0` chain body — the hashes stay right, so
        /// only the semantics are under test.
        fn certificate_with(&self, chain: &str) -> String {
            format!(
                r#"{{"view_glb_sha": "{}", "sim_glb_sha": "{}", "edges_sha": "{}",
                    "mesh_count": 1, "chains": {{"M#0": {chain}}},
                    "years": {{"1944": {{"sources": "today's", "open_sha": "{}", "seams_sha": "{}",
                        "hull": {{"low_m": [-2, 0, -3], "cell_m": 0.05, "cells": [80, 40, 120],
                                  "first_layer": 0}},
                        "turret": {{"low_m": [-1, 0, -5], "cell_m": 0.05, "cells": [40, 30, 130],
                                    "first_layer": 40}},
                        "ground": {{"low_m": [-5, -2, -6], "cell_m": 0.2, "cells": [50, 19, 60],
                                    "first_layer": 70}}}}}}}}"#,
                sha256_file(&member_path(&self.root, "t", TrioMember::View)).unwrap(),
                sha256_file(&member_path(&self.root, "t", TrioMember::Sim)).unwrap(),
                sha256_file(&member_path(&self.root, "t", TrioMember::Edges)).unwrap(),
                sha256_file(&self.of_year("open.ktx2")).unwrap(),
                sha256_file(&self.of_year("seams.bin")).unwrap(),
            )
        }

        /// Load and verify both members, exactly as a client composition does.
        fn read(&self) -> Certificate {
            let certificate = load(&self.root, "t");
            verify_member(&certificate, &self.root, "t", TrioMember::View);
            verify_member(&certificate, &self.root, "t", TrioMember::Sim);
            certificate
        }

        /// What [`Self::read`] says of a trio it has to refuse.
        fn refusal(&self) -> String {
            let refusal = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.read()))
                .expect_err("the trio must be refused, not accepted");
            (refusal.downcast_ref::<String>())
                .expect("a refusal is a formatted panic")
                .clone()
        }
    }

    impl Drop for Trio {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.root).ok();
        }
    }

    /// The baseline the mutants are measured against: a coherent trio loads, and the chain it
    /// names is the one it read.
    #[test]
    fn a_coherent_trio_loads() {
        let trio = Trio::new("coherent");
        let certificate = trio.read();
        assert_eq!(certificate.mesh_count, 1);
        assert_eq!(certificate.chains["M#0"].rungs[0].mesh, "M#0_LOD1");
    }

    /// A FLIPPED BYTE in the view artifact. The certificate's deviations were measured on other
    /// bytes than the ones that would render.
    #[test]
    #[should_panic(expected = "hashes to")]
    fn a_flipped_byte_in_the_view_artifact_aborts() {
        let trio = Trio::new("view-flip");
        trio.write(TrioMember::View, b"view byteS");
        trio.read();
    }

    /// A FLIPPED BYTE in the sim artifact — the file both sides walk.
    #[test]
    #[should_panic(expected = "hashes to")]
    fn a_flipped_byte_in_the_sim_artifact_aborts() {
        let trio = Trio::new("sim-flip");
        trio.write(TrioMember::Sim, b"sim byteS");
        trio.read();
    }

    /// A DELETED certificate. There is no code default for a chain set.
    #[test]
    #[should_panic(expected = "could not be read")]
    fn a_deleted_certificate_aborts() {
        let trio = Trio::new("no-cert");
        std::fs::remove_file(certificate_path(&trio.root, "t")).unwrap();
        trio.read();
    }

    /// A MALFORMED certificate — here, two fields short.
    #[test]
    #[should_panic(expected = "is malformed")]
    fn a_malformed_certificate_aborts() {
        let trio = Trio::new("malformed");
        trio.write_certificate(r#"{"view_glb_sha": "v", "sim_glb_sha": "s", "mesh_count": 1}"#);
        trio.read();
    }

    /// A member the certificate names and the tree does not hold.
    #[test]
    #[should_panic(expected = "the trio is incomplete")]
    fn a_missing_artifact_aborts() {
        let trio = Trio::new("no-sim");
        std::fs::remove_file(member_path(&trio.root, "t", TrioMember::Sim)).unwrap();
        trio.read();
    }

    /// WHAT WAS MADE FOR A YEAR AND IS NOT TODAY'S stops the start, naming the file: its shade or its dirt
    /// would lie beside the parts it belongs to, which nobody reads as an error. Mutants: any one of the
    /// checks taken out; one file held to the other's hash.
    #[test]
    fn a_year_s_file_that_is_not_today_s_aborts() {
        for (file, suffix) in [
            (YearFile::Open, "open.ktx2"),
            (YearFile::Seams, "seams.bin"),
        ] {
            let trio = Trio::new(suffix);
            let refusal = |year: u16, sources: &str| {
                let tank = "t".to_owned();
                let read = || {
                    let id = KindId { tank, year };
                    verify_year(&trio.read(), &trio.root, &id, sources, file);
                };
                let refusal = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read));
                refusal.map_err(|text| text.downcast_ref::<String>().unwrap().clone())
            };
            let refused = |year: u16, sources: &str, why: &str| {
                let text = refusal(year, sources).expect_err(why);
                assert!(
                    text.contains(&format!("t.{year}.{suffix}")) && text.contains(why),
                    "{text}"
                );
            };
            assert_eq!(refusal(1944, "today's"), Ok(()));
            refused(1945, "today's", "no row");
            refused(1944, "tomorrow's", "is stale");
            std::fs::write(trio.of_year(suffix), b"another").unwrap();
            refused(1944, "today's", "hashes to");
            std::fs::remove_file(trio.of_year(suffix)).unwrap();
            refused(1944, "today's", "could not be read");
        }
    }

    /// A CHAIN THAT PARSES AND MEANS NOTHING. Every one of these reproduces both recorded hashes
    /// and deserializes cleanly; what they violate is the shape [`Chain::bands`] is defined over.
    /// Descending or repeated deviations put a band's end before (or on) its start, which bevy
    /// reads as never-visible; a non-positive radius pulls a switch inside the camera. None of that
    /// is loud at the seam — it is a level that stops drawing, found by eye — so the loader is where
    /// it has to refuse, in every build.
    #[test]
    fn a_chain_whose_numbers_are_nonsense_aborts() {
        for (label, chain, expected) in [
            (
                "descending",
                r#"{"radius_m": 0.5, "rungs": [{"mesh": "a", "deviation_mm": 9.0},
                                               {"mesh": "b", "deviation_mm": 4.0}]}"#,
                "strictly ascending",
            ),
            (
                "repeated",
                r#"{"radius_m": 0.5, "rungs": [{"mesh": "a", "deviation_mm": 4.0},
                                               {"mesh": "b", "deviation_mm": 4.0}]}"#,
                "strictly ascending",
            ),
            (
                "negative deviation",
                r#"{"radius_m": 0.5, "rungs": [{"mesh": "a", "deviation_mm": -4.0}]}"#,
                "strictly ascending",
            ),
            (
                "negative radius",
                r#"{"radius_m": -0.5, "rungs": [{"mesh": "a", "deviation_mm": 4.0}]}"#,
                "positive length",
            ),
            (
                "zero radius",
                r#"{"radius_m": 0.0, "rungs": [{"mesh": "a", "deviation_mm": 4.0}]}"#,
                "positive length",
            ),
            (
                "no rung",
                r#"{"radius_m": 0.5, "rungs": []}"#,
                "carries no rung",
            ),
            (
                "unnamed rung",
                r#"{"radius_m": 0.5, "rungs": [{"mesh": "", "deviation_mm": 4.0}]}"#,
                "no mesh name",
            ),
        ] {
            let trio = Trio::new("nonsense");
            trio.write_certificate(&trio.certificate_with(chain));
            let text = trio.refusal();
            assert!(
                text.contains("is malformed") && text.contains(expected),
                "a {label} chain must be refused NAMING what is wrong with it, got: {text}",
            );
        }
    }

    /// A PICTURE'S BLOCKS THAT OVERLAP OR LIE NOWHERE would shade a wheel by the turret's cells, so the
    /// loader refuses them as it does a chain.
    #[test]
    fn a_block_that_lies_nowhere_aborts() {
        for (stands, instead, expected) in [
            ("[-1, 0, -5]", "[-1, 0, 1e39]", "the turret block of 1944"),
            (
                r#""cell_m": 0.2"#,
                r#""cell_m": 0.0"#,
                "the ground block of 1944",
            ),
            (
                r#""first_layer": 70"#,
                r#""first_layer": 69"#,
                "starts at layer 69",
            ),
        ] {
            let trio = Trio::new("nowhere");
            trio.write_certificate(&trio.certificate_text().replace(stands, instead));
            let text = trio.refusal();
            assert!(
                text.contains("is malformed") && text.contains(expected),
                "{instead}: {text}"
            );
        }
    }

    /// THE SHIPPED TRIOS. The ones that matter: every tank folder's certificate describes the two
    /// artifacts beside it and each year's files, byte for byte, and passes [`validate`].
    #[test]
    fn every_shipped_trio_is_coherent() {
        let root = crate::assets::asset_root();
        for id in crate::kind::shipped_tanks() {
            let certificate = load(&root, id);
            verify_member(&certificate, &root, id, TrioMember::View);
            verify_member(&certificate, &root, id, TrioMember::Sim);
            assert!(
                !certificate.chains.is_empty(),
                "{id}: the certificate names no chain at all",
            );
        }
        for kind in crate::kind::shipped_kinds() {
            let certificate = load(&root, &kind.id().tank);
            let sources = crate::kind::stance::sources(kind, &certificate);
            for file in [YearFile::Open, YearFile::Seams] {
                verify_year(&certificate, &root, kind.id(), &sources, file);
            }
        }
    }

    /// One rung's band through [`Chain::bands`], DERIVED by hand at the corpus view:
    /// `0.027841808 m × 2160 / (2·tan(0.06)) + 0.380365 = 500.9314 m`. The chain's own
    /// `radius_m` is the slack term: a band that dropped it opens 0.38 m early. (The projection
    /// itself is pinned in `crate::view`; this pins the MILLIMETRE seam feeding it.)
    #[test]
    fn a_certified_rung_derives_the_distance_it_was_cut_for() {
        let view = ViewProfile::corpus();
        let chain = Chain {
            radius_m: 0.380365,
            rungs: vec![Rung {
                mesh: "probe".to_owned(),
                deviation_mm: 27.841808,
            }],
        };
        let by_hand = 0.027_841_808 * 2160.0 / (2.0 * 0.06_f32.tan()) + chain.radius_m;
        let derived = chain.bands(view)[1].start_margin.start;
        assert!(
            (derived - by_hand).abs() < 0.01,
            "D = dev_m × height_px / (2·tan(vfov/2)·budget_px) + radius = {by_hand}, got {derived}",
        );
    }

    /// THE BANDS TILE `[0, ∞)`: one level per distance, no gap and no double-draw, with the
    /// half-open `[start, end)` boundary belonging to the level that takes over there, and a belt,
    /// which selects by hand, draws that same level. Fixture: every shipped chain.
    #[test]
    fn every_distance_is_owned_by_exactly_one_level() {
        let root = crate::assets::asset_root();
        let view = ViewProfile::corpus();
        let certificates = crate::kind::shipped_tanks().map(|id| load(&root, id));
        for (key, chain) in certificates.flat_map(|certificate| certificate.chains) {
            let bands = chain.bands(view);
            assert_eq!(
                bands.len(),
                chain.rungs.len() + 1,
                "{key}: one band per level, rung 0 included",
            );
            let mut probes: Vec<f32> = vec![0.0, 1e-3];
            for band in &bands {
                let start = band.start_margin.start;
                if start.is_finite() {
                    probes.extend([start - 1e-2, start, start + 1e-2]);
                }
            }
            probes.push(1e6);
            for probe in probes.into_iter().filter(|d| *d >= 0.0) {
                let owners: Vec<usize> = (0..bands.len())
                    .filter(|&level| {
                        let band = &bands[level];
                        probe >= band.start_margin.start && probe < band.end_margin.end
                    })
                    .collect();
                assert_eq!(owners, [chain.level_at(view, probe)], "{key}: {probe} m");
            }
        }
    }
}
