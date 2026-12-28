//! The construction stage of the map compiler: construction data (`tools/constructions/`) to the construction
//! the game spawns (`assets/constructions/<id>/<id>.construction.ron`, [`overmatch::construction::schema`]).
//!
//! Three steps: a construction's pieces come from its spec ([`spec`]: a building's through
//! [`building`], a grown tree's limbs through [`tree`], or convex pieces stated outright), the common
//! cutter cuts each piece into chunks by the pattern its data names ([`fracture`]), and the contact
//! search finds the joints between chunks and the chunks the ground holds ([`contact`]); nothing is
//! written that [`certify`] refuses. What holds each joint between two components is the attachment kind the
//! spec's join for their elements' part names names ([`spec::Join`]), written by name: the strengths
//! stay in the shared list, which the game reads; each chunk's mass is its volume times its
//! material row's density. The output is canonical
//! ([`write`]): every number rounded to a micrometre (or its unit's millionth) and printed by the
//! same formatter, every list in a fixed order, so two bakes of one spec are the same bytes. A tree's
//! spec also states what the game draws of it, so its bake writes its dressing beside it, both files
//! or neither ([`bake_to`]); every other construction's dressing is authored.

use std::path::{Path, PathBuf};

use glam::{DVec2, DVec3};
use overmatch::construction::schema::{self, ConstructionAsset};

pub mod building;
pub mod certify;
pub mod contact;
pub mod fracture;
pub mod geom;
pub mod spec;
pub mod tree;

use building::Building;
use spec::{Construction, ConstructionSpec};

/// The specs' folder, under the repository root.
pub const SPECS_DIR: &str = "tools/constructions";

/// A building's file suffix ([`Building`]).
pub const BUILDING_SUFFIX: &str = ".building.ron";

/// An explicit construction's file suffix ([`ConstructionSpec`]).
pub const PIECES_SUFFIX: &str = ".pieces.ron";

/// A grown tree's file suffix ([`tree::Tree`]).
pub const TREE_SUFFIX: &str = ".tree.ron";

/// How far a piece's or a chunk's corner may sit off its face's plane, m (Resolution: the writer
/// rounds every coordinate to a micrometre, so a corner nearer its plane than that is on it in the
/// written file).
pub(crate) const PLANE_M: f64 = 1.0e-6;

/// The steps [`canon`] rounds to, in one unit of a number (Resolution: a micrometre, a cubic
/// centimetre, far below anything a player sees).
const STEPS_PER_UNIT: f64 = 1.0e6;

/// Resolution: what no player can tell from nothing, m. A piece that giving way leaves thinner than
/// this is refused ([`building`]), since the solver would carry a body that looks like its neighbour;
/// so are two parts whose parallel faces look at each other over less than this ([`bake`]), since they
/// look joined and no joint holds them. A gap between faces at an angle passes unseen, as does one to
/// the ground.
const THIN_M: f64 = 0.05;

/// `value` rounded to a millionth of its unit, with `-0.0` made `0.0`, as f32: the canonical
/// form of every number the bake writes.
fn canon(value: f64) -> f32 {
    let rounded = (value * STEPS_PER_UNIT).round() / STEPS_PER_UNIT;
    if rounded == 0.0 { 0.0 } else { rounded as f32 }
}

fn canon3(v: DVec3) -> [f32; 3] {
    [canon(v.x), canon(v.y), canon(v.z)]
}

/// A piece's `run` as the bake writes its element's ([`canon`]), which the spec's check holds to
/// the game's load gate.
fn written_run(run: DVec2) -> [f32; 2] {
    [canon(run.x), canon(run.y)]
}

/// Bake `construction` (module doc), weighing each chunk by `density` (kg/m³) of its piece's
/// material key: the shipped registry's through [`schema::substance_density`]. Refuses a material
/// `density` refuses, a cut [`certify`] refuses, two components' parts touching where no join says
/// what holds them or missing each other by less than [`THIN_M`], and a join no two parts make.
pub fn bake(
    construction: &Construction,
    density: impl Fn(&str) -> Result<f64, String>,
) -> Result<ConstructionAsset, String> {
    let cut = construction
        .pieces
        .iter()
        .map(|piece| fracture::chunks(piece, &construction.id))
        .collect::<Result<_, _>>()?;
    assemble(construction, cut, density)
}

/// The construction `cut` makes of `construction` (one range of chunks per piece, in order),
/// certified ([`certify`]): [`bake`] past its cutter.
fn assemble(
    construction: &Construction,
    cut: Vec<Vec<geom::Polyhedron>>,
    density: impl Fn(&str) -> Result<f64, String>,
) -> Result<ConstructionAsset, String> {
    let pieces = &construction.pieces;
    let densities = pieces
        .iter()
        .map(|piece| density(&piece.material).map_err(|err| format!("{}: {err}", piece.name)))
        .collect::<Result<Vec<f64>, String>>()?;
    certify::cut(construction, &cut, &densities)?;
    let outlines: Vec<_> = pieces.iter().map(|piece| &piece.solid).collect();
    let apart = |a: usize, b: usize| pieces[a].component != pieces[b].component;
    let within = THIN_M - geom::WELD_M;
    if let Some((a, b, gap)) = contact::near_miss(&outlines, apart, within) {
        return Err(format!(
            "{} and {} face each other over a gap of {gap:.4} m, which joins nothing: close it, or \
             leave {THIN_M} m or more",
            pieces[a].name, pieces[b].name
        ));
    }
    let mut materials: Vec<&str> = pieces.iter().map(|piece| piece.material.as_str()).collect();
    materials.sort_unstable();
    materials.dedup();
    let index = |material: &str| {
        u8::try_from(
            materials
                .iter()
                .position(|&m| m == material)
                .expect("every piece's material is in the table"),
        )
        .map_err(|_| "more materials than a u8 names")
    };
    let mut components: Vec<String> = Vec::new();
    for piece in pieces {
        if !components.contains(&piece.component) {
            components.push(piece.component.clone());
        }
    }
    let mut solids = Vec::new();
    let mut elements = Vec::new();
    let mut chunks = Vec::new();
    let hull = |solid: &geom::Polyhedron| solid.corners.iter().map(|&p| canon3(p)).collect();
    for (e, (piece, range)) in pieces.iter().zip(&cut).enumerate() {
        let material = index(&piece.material)?;
        let rho = densities[e];
        let first = u32::try_from(solids.len()).expect("chunk count fits u32");
        for solid in range.iter().cloned() {
            let volume = solid.volume();
            chunks.push(schema::Chunk {
                element: u16::try_from(e).map_err(|_| "more elements than a u16 names")?,
                material,
                hull: hull(&solid),
                volume_m3: canon(volume),
                centroid: canon3(solid.centroid()),
                mass_kg: canon(volume * rho),
            });
            solids.push(solid);
        }
        elements.push(schema::Element {
            name: piece.name.clone(),
            part: piece.part.clone(),
            component: u16::try_from(
                components
                    .iter()
                    .position(|c| *c == piece.component)
                    .expect("every piece's component is in the table"),
            )
            .map_err(|_| "more components than a u16 names")?,
            material,
            surface_frame: piece.surface_frame,
            hull: hull(&piece.solid),
            run: written_run(piece.run),
            chunks: [
                first,
                u32::try_from(solids.len()).expect("chunk count fits u32"),
            ],
        });
    }
    let index32 = |k: usize| u32::try_from(k).expect("chunk count fits u32");
    let attachments = attachment_kinds(construction);
    let mut used = vec![false; construction.joins.len()];
    let joints = contact::joints(&solids)
        .into_iter()
        .map(|joint| {
            Ok(schema::Joint {
                a: index32(joint.a),
                b: index32(joint.b),
                area_m2: canon(joint.area),
                centroid: canon3(joint.centroid),
                normal: canon3(joint.normal),
                bond: bond(
                    construction,
                    &attachments,
                    &chunks,
                    (joint.a, joint.b),
                    &mut used,
                )?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if let Some(k) = used.iter().position(|used| !used) {
        return Err(format!(
            "the join of {:?} holds no joint: no two parts of those parts touch",
            construction.joins[k].parts
        ));
    }
    let foundation_attachment = u8::try_from(
        attachments
            .iter()
            .position(|kind| kind == &construction.foundation_attachment)
            .expect("the table holds the foundation kind"),
    )
    .map_err(|_| "more attachment kinds than a u8 names")?;
    let asset = ConstructionAsset {
        id: construction.id.clone(),
        format: schema::Revision,
        foundation_y_m: canon(construction.foundation_y),
        materials: materials.iter().map(|&m| m.to_owned()).collect(),
        attachments,
        components,
        joints,
        elements,
        chunks,
        anchors: contact::anchors(&solids, construction.foundation_y)
            .into_iter()
            .map(|anchor| schema::Anchor {
                chunk: index32(anchor.chunk),
                attachment: foundation_attachment,
                area_m2: canon(anchor.area),
                centroid: canon3(anchor.centroid),
            })
            .collect(),
    };
    asset.check()?;
    certify::graph(construction, &cut, &asset)?;
    Ok(asset)
}

/// The attachment kinds the joins and foundation name, each once, in name order.
fn attachment_kinds(construction: &Construction) -> Vec<String> {
    let mut kinds: Vec<String> = construction
        .joins
        .iter()
        .map(|join| join.by.clone())
        .collect();
    kinds.push(construction.foundation_attachment.clone());
    kinds.sort();
    kinds.dedup();
    kinds
}

/// What holds the joint between chunks `a` and `b`: inside one component its seam, a section
/// between two lengths of one member ([`fracture::Pattern::Lengths`], whose every cut lies square
/// to the grain); between two, the kind in `attachments` that the construction's join for their
/// elements' part names names ([`spec::Join`]), marked in `used` (one flag per join). Refuses a
/// pair of part names no join holds.
fn bond(
    construction: &Construction,
    attachments: &[String],
    chunks: &[schema::Chunk],
    (a, b): (usize, usize),
    used: &mut [bool],
) -> Result<schema::Bond, String> {
    let (pa, pb) = (
        &construction.pieces[usize::from(chunks[a].element)],
        &construction.pieces[usize::from(chunks[b].element)],
    );
    if chunks[a].element == chunks[b].element
        && let fracture::Pattern::Lengths(_) = pa.pattern
    {
        return Ok(schema::Bond::Section);
    }
    if pa.component == pb.component {
        return Ok(schema::Bond::Seam);
    }
    let k = construction
        .joins
        .iter()
        .position(|join| join.joins((&pa.part, &pb.part)))
        .ok_or_else(|| {
            format!(
                "{} and {} touch, and no join holds a {:?} to a {:?}",
                pa.name, pb.name, pa.part, pb.part
            )
        })?;
    used[k] = true;
    let index = attachments
        .iter()
        .position(|kind| *kind == construction.joins[k].by)
        .expect("the table holds every kind a join names");
    Ok(schema::Bond::Attached(
        u8::try_from(index).map_err(|_| "more attachment kinds than a u8 names")?,
    ))
}

/// The canonical text of `asset`, baked from the spec file `spec` (under the repository root):
/// RON, one element, chunk, joint or anchor per line.
pub fn write(asset: &ConstructionAsset, spec: &str) -> String {
    let config = ron::ser::PrettyConfig::new()
        .depth_limit(2)
        .struct_names(true);
    written(asset, config, spec)
}

/// The canonical text of `dressing`, baked from the spec file `spec`: RON, one kite or one field of a
/// limb's drawn wood per line.
pub fn write_dressing(dressing: &tree::Dressing, spec: &str) -> String {
    written(dressing, ron::ser::PrettyConfig::new().depth_limit(4), spec)
}

fn written(value: &impl serde::Serialize, config: ron::ser::PrettyConfig, spec: &str) -> String {
    let config = config.new_line("\n").indentor("    ");
    let body = ron::ser::to_string_pretty(value, config).expect("the bake's data serializes");
    format!(
        "// Written by the construction bake (`tools/`, `bake-constructions`) from `{spec}`.\n\
         // Do not edit: change the spec or the bake and bake again.\n{body}\n"
    )
}

/// Makes the default-sized global compute pool the game's load gate solves each construction's sets
/// on ([`admitted`]). The bake has no app: `bake-constructions` calls this where it starts, and each
/// test that reaches the gate calls it first.
pub fn compute_pool() {
    bevy_tasks::ComputeTaskPool::get_or_init(bevy_tasks::TaskPool::default);
}

/// The canonical text of `asset` baked from the spec file `spec` ([`write`]), refused, naming `spec`,
/// unless the game's load gate admits it, and `dressing`, its dressing's text where the bake writes
/// one ([`overmatch::construction::admit`]). [`certify`] proves the cut in f64; the game reads the f32
/// the writer rounds to, where a hull far from the frame's origin can collapse, and the gate's refusal
/// names that hull's field and its repair.
pub fn admitted(
    asset: &ConstructionAsset,
    dressing: Option<&str>,
    spec: &str,
) -> Result<String, String> {
    let text = write(asset, spec);
    overmatch::construction::admit(&asset.id, &text, dressing)
        .map_err(|err| format!("{spec}: the game's load gate refuses its bake: {err}"))?;
    Ok(text)
}

/// Resolution: the most bytes a baked construction's text may hold, the orchestrator's standing
/// repository rule that no file over 1 MB is committed outside LFS (a rule of practice, written
/// nowhere else in the repository), read here as 10⁶ bytes. The text grows with the chunk and joint
/// counts, so this bounds every cut.
pub const BAKED_BYTES_MAX: usize = 1_000_000;

/// `text`, a file of the admitted bake of `spec`, refused when it is over [`BAKED_BYTES_MAX`].
fn within_budget(spec: &str, text: &str) -> Result<(), String> {
    if text.len() <= BAKED_BYTES_MAX {
        return Ok(());
    }
    Err(format!(
        "{spec}: its bake is {} bytes, over the {BAKED_BYTES_MAX} a construction file may hold; \
         coarsen its cut (a building's `piece_m`, its timber's `pitch_m` or its boards' `width_m`; \
         a piece's own `pitch_m` or `size_m`), or draw a tree in fewer triangles",
        text.len()
    ))
}

/// One admitted bake written under the caller's output root.
pub struct Written {
    pub asset: ConstructionAsset,
    /// Every file's.
    pub bytes: usize,
    /// Whether every file already held its bytes.
    pub unchanged: bool,
}

/// Authored-data refusals and filesystem failures retain distinct outcomes at the command edge.
#[derive(Debug)]
pub enum BakeError {
    Admission(String),
    Io {
        path: PathBuf,
        operation: &'static str,
        source: std::io::Error,
    },
    Filename {
        directory: PathBuf,
        name: std::ffi::OsString,
    },
}

impl std::fmt::Display for BakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Admission(reason) => f.write_str(reason),
            Self::Io {
                path,
                operation,
                source,
            } => write!(f, "{}: cannot {operation}: {source}", path.display()),
            Self::Filename { directory, name } => write!(
                f,
                "{}: spec filename {name:?}: use a UTF-8 filename",
                directory.display()
            ),
        }
    }
}

impl std::error::Error for BakeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Admission(_) | Self::Filename { .. } => None,
        }
    }
}

/// Bake, admit the serialized output through the game's gate, then write changed bytes only: the
/// construction, and the dressing of a spec that states one. Admission and the comparison with what
/// is there precede every filesystem mutation, so a refused spec creates no output directory and
/// writes neither file.
pub fn bake_to(root: &Path, spec: &Spec) -> Result<Written, BakeError> {
    let asset = bake(&spec.construction, schema::substance_density)
        .map_err(|err| BakeError::Admission(format!("{}: {err}", spec.path)))?;
    let dressing = (spec.dressing.as_ref()).map(|dressing| write_dressing(dressing, &spec.path));
    let text = admitted(&asset, dressing.as_deref(), &spec.path).map_err(BakeError::Admission)?;
    let id = &spec.construction.id;
    let mut files = vec![(asset_path(root, id), text)];
    files.extend(dressing.map(|text| (dressing_path(root, id), text)));
    let mut changed = Vec::with_capacity(files.len());
    for (path, text) in &files {
        within_budget(&spec.path, text).map_err(BakeError::Admission)?;
        match std::fs::read_to_string(path) {
            Ok(old) if old == *text => {}
            Ok(_) => changed.push((path, text)),
            // A first bake has no previous output to compare.
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => changed.push((path, text)),
            Err(source) => {
                return Err(BakeError::Io {
                    path: path.clone(),
                    operation: "compare output",
                    source,
                });
            }
        }
    }
    for (path, text) in &changed {
        let dir = path.parent().expect("an asset path has a folder");
        std::fs::create_dir_all(dir).map_err(|source| BakeError::Io {
            path: dir.to_path_buf(),
            operation: "create output directory",
            source,
        })?;
        std::fs::write(path, text).map_err(|source| BakeError::Io {
            path: path.to_path_buf(),
            operation: "write output",
            source,
        })?;
    }
    Ok(Written {
        asset,
        bytes: files.iter().map(|(_, text)| text.len()).sum(),
        unchanged: changed.is_empty(),
    })
}

/// Where the game reads construction `id` from, under the repository root.
pub fn asset_path(root: &Path, id: &str) -> PathBuf {
    overmatch::construction::construction_file(&root.join("assets"), id)
}

/// Where the game reads construction `id`'s dressing from, under the repository root.
pub fn dressing_path(root: &Path, id: &str) -> PathBuf {
    overmatch::construction::dressing_file(&root.join("assets"), id)
}

/// Reads a spec's text: its construction, and its dressing where the form states one.
type Reader = fn(&str) -> Result<(Construction, Option<tree::Dressing>), String>;

/// Each authored form's file suffix and its reader.
const FORMS: [(&str, Reader); 3] = [
    (BUILDING_SUFFIX, |text| {
        Ok((Building::from_ron(text)?, None))
    }),
    (PIECES_SUFFIX, |text| {
        Ok((ConstructionSpec::from_ron(text)?, None))
    }),
    (TREE_SUFFIX, |text| {
        let (construction, dressing) = tree::Tree::from_ron(text)?.resolve()?;
        Ok((construction, Some(dressing)))
    }),
];

/// One spec under [`SPECS_DIR`]: its path under the repository root, its construction, and its
/// dressing where the bake writes one.
pub struct Spec {
    pub path: String,
    pub construction: Construction,
    pub dressing: Option<tree::Dressing>,
}

/// The stem of the spec file `name` and its form's reader. Refuses a file of no form in [`FORMS`].
fn form(name: &str) -> Result<(&str, Reader), BakeError> {
    (FORMS.iter())
        .find_map(|&(suffix, read)| Some((name.strip_suffix(suffix)?, read)))
        .ok_or_else(|| {
            let forms = FORMS
                .map(|(suffix, _)| format!("<id>{suffix}"))
                .join(" or ");
            BakeError::Admission(format!(
                "{SPECS_DIR}/{name}: name it {forms}, the forms the bake reads"
            ))
        })
}

/// The file name of every spec under the repository root's [`SPECS_DIR`], in order, hidden files
/// aside. Refuses a file of no form and two of one stem, which is the id each bakes.
pub fn spec_names(root: &Path) -> Result<Vec<String>, BakeError> {
    let dir = root.join(SPECS_DIR);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|source| BakeError::Io {
            path: dir.clone(),
            operation: "list specs",
            source,
        })?
        .map(|entry| {
            let entry = entry.map_err(|source| BakeError::Io {
                path: dir.clone(),
                operation: "read spec directory entry",
                source,
            })?;
            spec_filename(&dir, entry.file_name())
        })
        .collect::<Result<_, _>>()?;
    names.retain(|name| !name.starts_with('.')); // The system's own, a file browser's `.DS_Store`.
    names.sort();
    for (k, name) in names.iter().enumerate() {
        let (stem, _) = form(name)?;
        if (names[..k].iter()).any(|other| form(other).is_ok_and(|(other, _)| other == stem)) {
            return Err(BakeError::Admission(format!(
                "{SPECS_DIR}/{name}: another spec already bakes this id"
            )));
        }
    }
    Ok(names)
}

/// The spec of the file `name` ([`spec_names`]). Refuses one whose id is not its stem.
pub fn read_spec(root: &Path, name: &str) -> Result<Spec, BakeError> {
    let _shipped = spec::Shipped::enter();
    let path = format!("{SPECS_DIR}/{name}");
    let refused = |err: String| BakeError::Admission(format!("{path}: {err}"));
    let (stem, read) = form(name)?;
    let text = std::fs::read_to_string(root.join(&path)).map_err(|source| BakeError::Io {
        path: root.join(&path),
        operation: "read spec",
        source,
    })?;
    let (construction, dressing) = read(&text).map_err(refused)?;
    if stem != construction.id {
        return Err(refused(format!(
            "id {:?} is not the file's stem",
            construction.id
        )));
    }
    Ok(Spec {
        path,
        construction,
        dressing,
    })
}

/// Every spec, or the first refusal.
#[cfg(test)]
fn specs(root: &Path) -> Result<Vec<Spec>, BakeError> {
    (spec_names(root)?.iter())
        .map(|name| read_spec(root, name))
        .collect()
}

fn spec_filename(directory: &Path, name: std::ffi::OsString) -> Result<String, BakeError> {
    name.into_string().map_err(|name| BakeError::Filename {
        directory: directory.to_path_buf(),
        name,
    })
}

#[cfg(test)]
mod tests;
