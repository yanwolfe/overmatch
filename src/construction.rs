//! Constructions in the game's environment destruction model, game state only.
//!
//! A CONSTRUCTION IS DATA (ADR-0034). `assets/constructions/<id>/<id>.construction.ron` ([`schema`]) is the
//! construction as the asset tools' bake wrote it: its convex elements, their fracture chunks,
//! the joints between chunks and the chunks the ground holds. No game code builds or edits one; the bake is `tools/`, which the game
//! never depends on. Read once at startup into the map's [`ConstructionLibrary`], validated there
//! (ADR-0011), and folded into the map's content digest, so two peers spawn the same construction state.
//! What it wears and is drawn in lies in files beside it, which only a process that draws reads
//! ([`ConstructionLibrary::dress`]).
//!
//! THE BODY, INTACT. One static root per construction, and one child per element: its own convex
//! collider (the element's hull) on `[Terrain, Armor]` with filters `ALL`, and its own
//! [`BallisticVolume`] of the element's substance. Hulls contact an element; the walk slows a
//! round by chord × factor through every element it crosses, and an opening is no element, so
//! rounds and sight pass through it. Every construction keeps its authored size; placement supplies only position and yaw.
//!
//! MUTABLE STATE EXISTS AT SPAWN. No chunk is a collider while its element is whole; the
//! first touch swaps the element to its chunks, and the fracture laws ([`fracture`]) wear, crack
//! and drop them ([`breakage`]). Each root carries complete [`breakage::Breakage`] from spawn;
//! neither simulation nor stable chunk addresses depend on view assets.
//!
//! NOT TERRAIN. No element enters the [`crate::world::TerrainMap`] block list, so the terrain
//! field stays immutable and the floor inside is the terrain (playtest fork F9). The belts meet a
//! standing element or chunk only as a collider of the rubble overlay (`track::contact::rubble`'s
//! `RubbleQuery`), as they meet loose pieces. Spawn avoidance reads each
//! construction's bounds through [`crate::world::SpawnObstacles`] instead ([`footprint`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use avian3d::prelude::{CollisionLayers, LayerMask, RigidBody};
use bevy::prelude::*;
use bevy::tasks::block_on;

use crate::Layer;
use crate::assets::require_text;
use crate::ballistics::{BallisticVolume, VolumeMaterial};
use crate::scatter::MapInstance;
use crate::substances::SubstanceRegistry;

pub mod attachments;
pub(crate) mod breakage;
pub mod drawn;
pub(crate) mod fracture;
pub(crate) mod hole;
pub(crate) mod hulls;
pub mod schema;
pub(crate) mod view;

use attachments::Attachments;
use schema::ConstructionAsset;

/// Directory under the asset root holding one folder per construction asset.
const CONSTRUCTIONS_DIR: &str = "constructions";

/// What mends a construction's file or one that dresses it, for the refusal of one.
const BAKE_AGAIN: &str = "rebake it (`bake-constructions`)";

/// The file the bake (`bake-constructions`) writes asset `id` to under the asset `root`, and the
/// loader reads.
pub fn construction_file(root: &Path, id: &str) -> PathBuf {
    root.join(CONSTRUCTIONS_DIR)
        .join(id)
        .join(format!("{id}.construction.ron"))
}

/// The file asset `id`'s dressing is read from ([`view::Dressing`]), beside its
/// [`construction_file`]; the bake writes a grown tree's.
pub fn dressing_file(root: &Path, id: &str) -> PathBuf {
    construction_file(root, id).with_file_name(format!("{id}.dressing.ron"))
}

/// The file the bake writes the shapes of asset `id` to ([`drawn`]), beside its [`construction_file`],
/// where it is not drawn as its hulls.
pub fn view_file(root: &Path, id: &str) -> PathBuf {
    construction_file(root, id).with_file_name(format!("{id}.view.glb"))
}

/// The file the bake writes the parts to that a crushed chunk of asset `id` may leave, beside its
/// [`construction_file`], where it holds a chunk laid of units.
pub fn halves_file(root: &Path, id: &str) -> PathBuf {
    construction_file(root, id).with_file_name(format!("{id}.halves.ron"))
}

/// Resolution: upright-vector tolerance for pure-yaw rounding, never a lean; anchored
/// constructions stand on their foundation plane.
const UPRIGHT_EPSILON: f32 = 1e-6;

/// One construction asset, read and validated: what every instance of it spawns from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ConstructionKind {
    pub(crate) asset: ConstructionAsset,
    /// Per entry of the asset's material table: the substance as the walk reads it.
    materials: Vec<VolumeMaterial>,
    /// Per entry of the asset's material table: the friction its substance's colliders carry
    /// (`substances::HardSubstance::contact_friction`).
    friction: Vec<avian3d::prelude::Friction>,
    /// Per entry of the asset's material table: the flat face its substance's stiffness shows a
    /// body landing on a whole element of it, breakable or not.
    faces: Vec<crate::contact_law::Contactor>,
    /// The bounds of the elements and of every chunk that tiles them, in the construction frame, `(min, max)`: every collider the construction ever stands, intact or broken.
    bounds: (Vec3, Vec3),
    /// What the fracture laws read of it.
    pub(crate) layout: breakage::Layout,
    /// [`Self::dressing`], empty where nothing draws.
    dressing: OnceLock<view::Dressing>,
    /// How its view draws each element's breaks, view only.
    pub(crate) relief: view::Reliefs,
    /// The kind's checked geometry with its joints' facts, as level ground holds it
    /// ([`breakage::footings`]).
    pub(crate) structure: Arc<fracture::bound::Built>,
    /// The hulls of `structure`'s footed parts, in slot order.
    pub(crate) parts: Arc<hulls::Hulls>,
    /// `structure`'s gravity at rest.
    pub(crate) equilibrium: Arc<fracture::parts::Assessment>,
    carry: Asked,
    pub(crate) hulls: hulls::Hulls,
    pub(crate) element_hulls: hulls::Elements,
}

/// What [`ConstructionKind::carry`] keeps, once it is read. It follows from the rest of its kind: two
/// kinds are equal with it or without.
#[derive(Debug, Clone, Default)]
struct Asked(OnceLock<fracture::carry::Kept>);

impl PartialEq for Asked {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// What the laws read of a kind's geometry ([`ConstructionKind::law_state`]).
pub(crate) struct LawState {
    /// Its structure as baked.
    pub(crate) baked: fracture::bound::Built,
    pub(crate) structure: Arc<fracture::bound::Built>,
    pub(crate) parts: Arc<hulls::Hulls>,
    pub(crate) equilibrium: Arc<fracture::parts::Assessment>,
}

impl ConstructionKind {
    /// Resolve asset `id`'s text against the substance registry and the attachment kinds. Every
    /// refusal is a broken ship (ADR-0011): the message names what, the caller names the file.
    fn resolve(
        id: &str,
        text: &str,
        registry: &SubstanceRegistry,
        attachments: &Attachments,
    ) -> Result<Self, String> {
        let asset = ConstructionAsset::from_ron(text)?;
        if asset.id != id {
            return Err(format!("names itself {:?}", asset.id));
        }
        let materials = asset
            .materials
            .iter()
            .map(|name| VolumeMaterial::of(registry, name).map_err(|err| err.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let friction = asset
            .materials
            .iter()
            .map(|name| registry.contact_friction(name))
            .collect::<Result<Vec<_>, _>>()?;
        let bounds = asset
            .elements
            .iter()
            .flat_map(schema::Element::points)
            .chain(
                asset
                    .chunks
                    .iter()
                    .flat_map(|chunk| chunk.hull.iter().map(|point| Vec3::from_array(*point))),
            )
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p), hi.max(p))
            });
        let law_materials = asset
            .materials
            .iter()
            .map(|name| fracture::Material::of(registry, name))
            .collect::<Result<Vec<_>, _>>()?;
        // A breakable substance's moduli are its law's; one that never breaks states a metal's.
        let faces = asset
            .materials
            .iter()
            .zip(&law_materials)
            .map(|(name, law)| match law {
                Some(law) => Ok(crate::contact_law::Contactor::flat(law.contact)),
                None => registry
                    .hard(name)
                    .map_err(|err| err.to_string())?
                    .facts
                    .map(|facts| {
                        crate::contact_law::Contactor::face(
                            facts.youngs_modulus,
                            facts.poisson_ratio,
                        )
                    })
                    .ok_or_else(|| {
                        format!(
                            "substance {name:?} states neither bulk nor material facts: no \
                             stiffness for a body landing on an element of it"
                        )
                    }),
            })
            .collect::<Result<Vec<_>, String>>()?;
        let layout = breakage::Layout::of(&asset, &law_materials, attachments)?;
        let relief = view::Reliefs::of(&asset, &layout, registry)?;
        let element_hulls = hulls::Elements::new(&asset)?;
        let LawState {
            baked,
            structure,
            parts,
            equilibrium,
        } = Self::law_state(&layout, &asset)?;
        let hulls = hulls::Hulls::new(&layout.blocks, &baked)?;
        Ok(Self {
            hulls,
            element_hulls,
            dressing: OnceLock::new(),
            relief,
            asset,
            materials,
            friction,
            faces,
            bounds,
            layout,
            structure,
            parts,
            equilibrium,
            carry: Asked::default(),
        })
    }

    /// The centroid law chunk `c` was baked with, whole, however its site foots it: what its holes are
    /// kept about ([`hole::Hole`]).
    pub(crate) fn baked_centroid(&self, c: usize) -> Vec3 {
        Vec3::from_array(self.asset.chunks[self.layout.chunks[c] as usize].centroid)
    }

    /// The law state of `layout`, `asset`'s. Refuses a chunk no ground joint holds through its joints,
    /// and what level ground's footing refuses.
    pub(crate) fn law_state(
        layout: &breakage::Layout,
        asset: &ConstructionAsset,
    ) -> Result<LawState, String> {
        let baked = fracture::bound::Built::new(layout.checked_structure(asset)?);
        // Whatever a site foots ([`breakage::Site`]): the ground holds nothing here.
        if let Some(group) = fracture::loose_groups(&baked, &fracture::State::new(&baked)).first() {
            return Err(format!(
                "chunk {} reaches no ground joint through `joints`: a site that bares it would \
                 leave it loose; join every chunk to an anchor on the foundation plane",
                group[0]
            ));
        }
        let (level, parts) = breakage::on_level(&layout.blocks, &baked).map_err(|unfaced| {
            format!("on level ground, {unfaced}: cut the chunk so its part there keeps that face")
        })?;
        let structure = Arc::new(level);
        let equilibrium = Arc::new(fracture::parts::Assessment::at_rest(&structure));
        Ok(LawState {
            baked,
            structure,
            parts: Arc::new(parts),
            equilibrium,
        })
    }

    /// What asking whether its joints can hold an instance keeps of it: found by the first asking, beside
    /// the tick, so a client, which asks nothing, never pays it: 0.10 to 0.19 s for each of the two
    /// largest kinds (MEASURED, hosted runners). The bake refused a kind that has none ([`admit`]).
    pub(crate) fn carry(&self) -> &fracture::carry::Kept {
        self.carry.0.get_or_init(|| {
            self.carried().unwrap_or_else(|refusal| {
                panic!(
                    "construction {}: {refusal}; bake it again (`bake-constructions`), which refuses it",
                    self.asset.id
                )
            })
        })
    }

    /// Asks once whether its joints hold it, untouched on level ground. Refuses what they do not: every
    /// instance would lose it as the match starts.
    fn carried(&self) -> Result<fracture::carry::Kept, String> {
        use fracture::carry::{Answer, Kept, Plan, ask};
        let (structure, layout) = (&self.structure, &self.layout);
        let plan = Plan::new(structure);
        let state = fracture::State::new(structure);
        let element = |c: usize| {
            let e = usize::from(layout.element_of[c]);
            self.asset.elements[e].name.as_str()
        };
        match block_on(ask(structure, &layout.blocks, &plan, &state, None)) {
            Answer::Holds(rests) => Ok(Kept { plan, rests }),
            Answer::LetGo { gone, .. } => {
                let falls: BTreeSet<&str> = gone.blocks.iter().map(|&c| element(c)).collect();
                let parts = gone.joints.first().map_or(String::new(), |&j| {
                    let joint = &structure.joints[j];
                    let on = joint.across(joint.a).map_or("the ground", element);
                    format!(
                        ", the first of {} joints that part being {j}, {} on {on}",
                        gone.joints.len(),
                        element(joint.a)
                    )
                });
                Err(format!(
                    "its joints cannot hold {falls:?} under its own weight{parts}: hold them by an \
                     attachment that bears that, or lay them so that the weight closes it"
                ))
            }
            Answer::Open { blocks, forces } => Err(format!(
                "whether its joints hold its {blocks} blocks under its own weight has no answer: the \
                 solve over {forces} forces does not end; look for joints or chunks far thinner than \
                 the others"
            )),
        }
    }

    /// The friction element `k`'s colliders carry, standing or loose: its substance's.
    pub(crate) fn element_friction(&self, k: usize) -> avian3d::prelude::Friction {
        self.friction[usize::from(self.asset.elements[k].material)]
    }

    /// The flat face element `k` shows a body landing on it: its substance's stiffness.
    pub(crate) fn element_face(&self, k: usize) -> crate::contact_law::Contactor {
        self.faces[usize::from(self.asset.elements[k].material)]
    }

    /// The friction law chunk `c`'s collider carries, standing or loose: its element's.
    pub(crate) fn chunk_friction(&self, c: usize) -> avian3d::prelude::Friction {
        self.element_friction(usize::from(self.layout.element_of[c]))
    }

    /// What its view adds to the law geometry. View only.
    pub(crate) fn dressing(&self) -> &view::Dressing {
        (self.dressing.get()).expect(
            "whatever draws a map's constructions dresses their library first \
             (`ConstructionLibrary::dress`)",
        )
    }

    /// The bounds of the elements and their chunks in the construction frame,
    /// `(min, max)`.
    pub(crate) fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }
}

/// The map's load gate ([`ConstructionLibrary::load`]) on asset `id`'s file text, against the shipped
/// substances and attachment kinds, at its authored size, and what follows from the shipped files alone and
/// is too dear for every load: whether its joints hold it ([`ConstructionKind::carry`]), and that no break
/// folds a face its relief draws ([`view::refuse_folds`]). The bake runs it on each asset before it writes
/// it, so a refusal stops there in the game's own words.
pub fn admit(id: &str, text: &str) -> Result<(), String> {
    admitted(id, text).map(drop)
}

fn admitted(id: &str, text: &str) -> Result<ConstructionKind, String> {
    let kind = ConstructionKind::resolve(
        id,
        text,
        SubstanceRegistry::shipped_static(),
        Attachments::shipped_static(),
    )?;
    kind.carried()?;
    view::refuse_folds(&kind)?;
    Ok(kind)
}

/// [`admit`] of an asset that is `drawn` in shapes, with the text of its [`halves_file`], and the bytes of its
/// [`view_file`]: those shapes, and the parts of them that `dressing`, its dressing's text, says break with
/// their solid, cut along its chunks. `cuts` is how each of its elements was cut into those. The files have
/// been through the gate that reads them in the game ([`ConstructionLibrary::dress`]).
pub fn admit_drawn(
    id: &str,
    text: &str,
    dressing: &str,
    drawn: &drawn::Drawn,
    gaps_m: &[f32],
    cuts: &[drawn::ElementCut],
    halves: Option<&str>,
) -> Result<Vec<u8>, String> {
    let kind = admitted(id, text)?;
    let undressed = |error: String| format!("its dressing: {error}");
    let view = view::bake(dressing, drawn, gaps_m, cuts, text, &kind).map_err(undressed)?;
    let (asset, layout, blamed) = (&kind.asset, &kind.layout, view::ShapeFile::Authored);
    let files = view::Files {
        dressing,
        shapes: Some(&view),
        halves,
    };
    view::Dressing::resolve(files, text, asset, layout, blamed).map_err(undressed)?;
    Ok(view)
}

/// The game's load gate on `halves`, the text of asset `id`'s [`halves_file`], beside its construction's
/// `text` ([`admit`]): what the bake runs on it before it writes it.
pub fn admit_halves(id: &str, text: &str, halves: &str) -> Result<(), String> {
    let kind = ConstructionKind::resolve(
        id,
        text,
        SubstanceRegistry::shipped_static(),
        Attachments::shipped_static(),
    )?;
    view::Halves::resolve(Some(halves), id, &kind.layout).map(drop)
}

/// Every construction asset the selected map places, keyed by asset id.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ConstructionLibrary {
    kinds: BTreeMap<String, Arc<ConstructionKind>>,
    /// The texts the kinds were read from, in id order, for the map's content digest.
    texts: Vec<Arc<str>>,
}

impl ConstructionLibrary {
    /// Read and validate the assets `ids` name under `root`. Every file must exist and hold
    /// (ADR-0011): a map that places a construction this build cannot read is present-but-broken.
    pub(crate) fn load<'a>(root: &Path, ids: impl IntoIterator<Item = &'a str>) -> Self {
        let ids: BTreeSet<&str> = ids.into_iter().collect();
        let registry = SubstanceRegistry::shipped_static();
        let attachments = Attachments::shipped_static();
        let mut library = Self::default();
        for id in ids {
            let path = construction_file(root, id);
            let text = require_text(&path, BAKE_AGAIN);
            let kind =
                ConstructionKind::resolve(id, &text, registry, attachments).unwrap_or_else(|err| {
                    panic!("construction: {}: {err}; {BAKE_AGAIN}", path.display())
                });
            library.texts.push(text.into());
            library.kinds.insert(id.to_owned(), Arc::new(kind));
        }
        library
    }

    /// Dress every kind for its view, from its [`dressing_file`], its [`view_file`] and its [`halves_file`]
    /// under `root`; one that is dressed keeps what it wears. Each must hold (ADR-0011).
    pub(crate) fn dress(&self, root: &Path) {
        for ((id, kind), text) in self.kinds.iter().zip(&self.texts) {
            kind.dressing.get_or_init(|| {
                let path = dressing_file(root, id);
                let dressing = require_text(&path, BAKE_AGAIN);
                // Its dressing says whether it needs the one, its matter the other.
                let (shapes, halves) = (view_file(root, id), halves_file(root, id));
                let shapes = found(&shapes, std::fs::read(&shapes));
                let halves = found(&halves, std::fs::read_to_string(&halves));
                let files = view::Files {
                    dressing: &dressing,
                    shapes: shapes.as_deref(),
                    halves: halves.as_deref(),
                };
                crate::provenance::shipped(&path.display().to_string(), || {
                    let (asset, layout, blamed) =
                        (&kind.asset, &kind.layout, view::ShapeFile::Baked);
                    view::Dressing::resolve(files, text, asset, layout, blamed)
                })
                .unwrap_or_else(|err| panic!("construction: {err}"))
            });
        }
    }

    pub(crate) fn get(&self, id: &str) -> Option<&Arc<ConstructionKind>> {
        self.kinds.get(id)
    }

    pub(crate) fn kinds(&self) -> impl Iterator<Item = &ConstructionKind> {
        self.kinds.values().map(Arc::as_ref)
    }

    /// The bytes of every file the library was read from, in id order.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &[u8]> {
        self.texts.iter().map(|text| text.as_bytes())
    }
}

/// What was `read` of the file at `path`; `None` where there is none.
fn found<T>(path: &Path, read: std::io::Result<T>) -> Option<T> {
    match read {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => panic!("construction: {}: {error}", path.display()),
    }
}

/// One element's collider entity: the index of its element in the asset.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct Element(pub(crate) u16);

/// A construction's root: a structure, whose contacts the solver's reading keeps.
#[derive(Component, Debug, Clone, Copy)]
#[require(crate::contact_transfer::StructureBody)]
pub(crate) struct Body;

/// The collision filter of an intact element and of a standing chunk: hulls contact it and
/// rounds walk it.
pub(crate) fn element_layers() -> CollisionLayers {
    CollisionLayers::new([Layer::Terrain, Layer::Armor], LayerMask::ALL)
}

/// Element `k`'s collider entity, less its parent: its authored hull and a
/// ballistic volume of its substance.
fn element_bundle(kind: &ConstructionKind, k: usize) -> impl Bundle {
    let element = &kind.asset.elements[k];
    let material = usize::from(element.material);
    (
        Transform::IDENTITY,
        kind.element_hulls[k].clone(),
        element_layers(),
        kind.element_friction(k),
        BallisticVolume {
            material: kind.materials[material],
            substance: kind.asset.materials[material].clone(),
        },
        Element(u16::try_from(k).expect("the schema bounds the element count")),
    )
}

/// One construction of `kind` as every Battle starts it at `pose`, the ground pose: the authored XZ,
/// the grid's Y, the authored yaw, on `site`, the ground under that pose, which foots each chunk by
/// its corners ([`breakage::footings`]). Refused (ADR-0011): a tilted instance, since a construction stands on
/// its foundation plane, and one whose ground leaves a footed part the laws cannot take
/// ([`breakage::Unsited`]), which the map must place on other ground.
pub(crate) fn sited(
    kind: &Arc<ConstructionKind>,
    identity: &MapInstance,
    pose: Isometry3d,
    site: breakage::Site,
) -> breakage::Sited {
    assert!(
        (pose.rotation * Vec3::Y).y >= 1.0 - UPRIGHT_EPSILON,
        "construction: instance {} is tilted ({:?}); a construction stands upright",
        identity.id,
        pose.rotation,
    );
    breakage::Sited::new(kind.clone(), identity.ordinal, site).unwrap_or_else(|refusal| {
        panic!(
            "construction: instance {} of {} cannot stand on its ground: {refusal}; place it \
             on other ground",
            identity.id, kind.asset.id
        )
    })
}

/// Spawn `start` ([`sited`] at `pose`) as the body `identity` names. Returns the root; the body is
/// whole without a view.
/// The root carries `Visibility` because a view, where one draws, is its child and inherits
/// visibility through it.
pub(crate) fn stand(
    commands: &mut Commands,
    identity: MapInstance,
    pose: Isometry3d,
    start: &breakage::Sited,
) -> Entity {
    let kind = &start.kind;
    let root = commands
        .spawn((
            Name::new(format!("construction {}", identity.id)),
            Transform::from_isometry(pose),
            Visibility::default(),
            RigidBody::Static,
            identity,
            Body,
            start.start(),
        ))
        .id();
    for k in 0..kind.asset.elements.len() {
        commands.spawn((ChildOf(root), element_bundle(kind, k)));
    }
    root
}

/// Site one construction ([`sited`]) and [`stand`] it at once: for tests and the dev capture's wall. A map's
/// are sited while it loads ([`crate::scatter`]).
pub(crate) fn spawn(
    commands: &mut Commands,
    kind: &Arc<ConstructionKind>,
    identity: MapInstance,
    pose: Isometry3d,
    site: breakage::Site,
) -> Entity {
    let start = sited(kind, &identity, pose, site);
    stand(commands, identity, pose, &start)
}

/// A construction's bounds at `pose`, in the [`crate::world::TerrainMap`] block encoding (a unit cube
/// posed and scaled): what spawn avoidance refuses a spawn inside of.
pub(crate) fn footprint(kind: &ConstructionKind, pose: Isometry3d) -> Transform {
    let (min, max) = kind.bounds();
    Transform {
        translation: Vec3::from(pose.translation) + pose.rotation * ((min + max) * 0.5),
        rotation: pose.rotation,
        scale: max - min,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use avian3d::prelude::Collider;

    use super::*;
    use crate::map::tests::shipped_assets;

    /// Makes the default-sized global compute pool every per-set solve of a construction runs on
    /// (`Kernel::sets`), the load gate's designs first. Every test path that reaches the gate (a
    /// construction, map or rubble load, `Assessment::at_rest`) with no app whose `TaskPoolPlugin`
    /// built the pool calls this first, itself or in its fixture.
    pub(crate) fn compute_pool() {
        bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
    }

    /// `text` as construction `id`, through the loader against the shipped tables
    /// ([`compute_pool`]), drawn bare.
    pub(crate) fn resolved(id: &str, text: &str) -> Result<ConstructionKind, String> {
        compute_pool();
        let mut kind = ConstructionKind::resolve(
            id,
            text,
            SubstanceRegistry::shipped_static(),
            Attachments::shipped_static(),
        )?;
        kind.dressing = view::Dressing::bare(&kind.layout).into();
        Ok(kind)
    }

    /// Fixture: a column of three unit cubes, joined over their full faces, anchored at its base.
    /// It has no house topology or view asset; all masses derive from the registry's material density.
    pub(crate) fn column_construction() -> Arc<ConstructionKind> {
        column_construction_from(0.0)
    }

    /// Fixture: one wall of `material` laid `frame`, `size` m (length along X, height, thickness
    /// along Z) about the origin on grade, cut into `cells` equal cuboid cells per axis, every
    /// shared face a seam and the bottom course anchored; laid along an axis of its cells, each
    /// line of cells along it is a member cut into lengths, whose joints are sections. Cells count
    /// along X, then up, then through the thickness: cell `(i, j, k)` is
    /// `i + cells[0] * (j + cells[1] * k)`.
    pub(crate) fn wall_construction(
        size: Vec3,
        cells: [usize; 3],
        material: &str,
        frame: schema::SurfaceFrame,
    ) -> Arc<ConstructionKind> {
        let density = fracture::Material::shipped(material, frame).density;
        let [nx, ny, nz] = cells;
        let step = size / Vec3::new(nx as f32, ny as f32, nz as f32);
        let low = Vec3::new(-size.x / 2.0, 0.0, -size.z / 2.0);
        let hull = |lo: Vec3, hi: Vec3| -> Vec<[f32; 3]> {
            (0..8)
                .map(|k| {
                    Vec3::select(BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), hi, lo).to_array()
                })
                .collect()
        };
        let index = |i: usize, j: usize, k: usize| (i + nx * (j + ny * k)) as u32;
        let corner =
            |i: usize, j: usize, k: usize| low + step * Vec3::new(i as f32, j as f32, k as f32);
        let mut chunks = Vec::new();
        let mut joints = Vec::new();
        let mut anchors = Vec::new();
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    let (lo, hi) = (corner(i, j, k), corner(i + 1, j + 1, k + 1));
                    let centre = (lo + hi) / 2.0;
                    let volume = step.x * step.y * step.z;
                    chunks.push(schema::Chunk {
                        element: 0,
                        material: 0,
                        hull: hull(lo, hi),
                        volume_m3: volume,
                        mass_kg: density * volume,
                        centroid: centre.to_array(),
                    });
                    let faces = [
                        (i + 1 < nx, [i + 1, j, k], Vec3::X, step.y * step.z),
                        (j + 1 < ny, [i, j + 1, k], Vec3::Y, step.x * step.z),
                        (k + 1 < nz, [i, j, k + 1], Vec3::Z, step.x * step.y),
                    ];
                    for (inside, [bi, bj, bk], normal, area) in faces {
                        if inside {
                            let lengths = frame == schema::SurfaceFrame::Grain(normal.to_array());
                            joints.push(schema::Joint {
                                a: index(i, j, k),
                                b: index(bi, bj, bk),
                                area_m2: area,
                                centroid: (centre + normal * step / 2.0).to_array(),
                                normal: normal.to_array(),
                                bond: if lengths {
                                    schema::Bond::Section
                                } else {
                                    schema::Bond::Seam
                                },
                            });
                        }
                    }
                    if j == 0 {
                        anchors.push(schema::Anchor {
                            chunk: index(i, j, k),
                            attachment: 0,
                            area_m2: step.x * step.z,
                            centroid: [centre.x, 0.0, centre.z],
                        });
                    }
                }
            }
        }
        joints.sort_by_key(|joint| (joint.a, joint.b));
        let asset = ConstructionAsset {
            id: "wall_fixture".into(),
            format: schema::Revision,
            foundation_y_m: 0.0,
            materials: vec![material.into()],
            attachments: vec!["mortared".into()],
            components: vec!["wall".into()],
            elements: vec![schema::Element {
                name: "wall".into(),
                part: "pier".into(),
                component: 0,
                material: 0,
                surface_frame: frame,
                hull: hull(low, low + size),
                run: [1.0, 0.0],
                chunks: [0, (nx * ny * nz) as u32],
            }],
            chunks,
            joints,
            anchors,
        };
        Arc::new(resolved(&asset.id, &ron::ser::to_string(&asset).unwrap()).unwrap())
    }

    /// Fixture: a wall 1 m long and one 0.25 m cell thick, two courses of 0.2 m high cells, four a
    /// course, the bottom course anchored ([`wall_construction`]).
    pub(crate) fn two_course_wall() -> Arc<ConstructionKind> {
        let upright = schema::SurfaceFrame::Upright;
        wall_construction(Vec3::new(1.0, 0.4, 0.25), [4, 2, 1], "Brick", upright)
    }

    /// Fixture: ground rising `rise` m a metre along world x through the origin, 80 m square on a
    /// nine-sample side: a plane, which the grid's triangles hold exactly.
    pub(crate) fn planar_ground(rise: f32) -> crate::terrain_grid::HeightGrid {
        let extent = crate::terrain_grid::TerrainExtent {
            world_size_m: 80.0,
            ..crate::terrain_grid::FIXTURE_EXTENT
        };
        let side = 9_usize;
        let node =
            |i: usize| -extent.half_extent() + extent.world_size_m * i as f32 / (side - 1) as f32;
        let samples: Vec<f32> = (0..side * side).map(|k| rise * node(k % side)).collect();
        crate::terrain_grid::HeightGrid::new(samples.into(), side as u32, extent)
    }

    /// Fixture: [`two_course_wall`] 0.3 m down in ground rising 0.1 m a metre along x
    /// ([`planar_ground`]), which buries its lower course and foots its upper course on seam feet
    /// ([`fracture::Structure::seam_footed`]): the kind, the ground and the pose.
    pub(crate) fn footed_wall() -> (
        Arc<ConstructionKind>,
        crate::terrain_grid::HeightGrid,
        Isometry3d,
    ) {
        let pose = Isometry3d::from_translation(Vec3::new(0.0, -0.3, 0.0));
        (two_course_wall(), planar_ground(0.1), pose)
    }

    /// [`column_construction`] with its base at height `base` in its frame, m.
    pub(crate) fn column_construction_from(base: f32) -> Arc<ConstructionKind> {
        let upright = schema::SurfaceFrame::Upright;
        column_of(base, "mortared", "Brick", upright, schema::Bond::Seam)
    }

    /// Fixture: [`column_construction`] anchored by a root plate, which holds its base by an area
    /// share of its footprint ([`fracture::Bond::AreaShare`]).
    pub(crate) fn rooted_column() -> Arc<ConstructionKind> {
        let (root_plate, upright) = ("broadleaf_root_plate", schema::SurfaceFrame::Upright);
        column_of(0.0, root_plate, "Brick", upright, schema::Bond::Seam)
    }

    /// Fixture: a column of three 1 m cubes of the shipped `substance` laid `frame`, its base at
    /// height `base` in its frame (m) and anchored by `attachment`, its two joints bonded `bond`.
    pub(crate) fn column_of(
        base: f32,
        attachment: &str,
        substance: &str,
        frame: schema::SurfaceFrame,
        bond: schema::Bond,
    ) -> Arc<ConstructionKind> {
        Column {
            base,
            attachment,
            substance,
            frame,
            bond,
            width: 1.0,
            length: 1.0,
            taper: 0.0,
        }
        .kind()
    }

    /// Fixture: a column as [`column_of`]'s, of three lengths `length` m tall, `width` m square at
    /// its base, its +X face leaning in by `taper` m a metre of height.
    pub(crate) struct Column<'a> {
        pub(crate) base: f32,
        pub(crate) attachment: &'a str,
        pub(crate) substance: &'a str,
        pub(crate) frame: schema::SurfaceFrame,
        pub(crate) bond: schema::Bond,
        pub(crate) width: f32,
        pub(crate) length: f32,
        pub(crate) taper: f32,
    }

    impl Column<'_> {
        pub(crate) fn kind(self) -> Arc<ConstructionKind> {
            let Self {
                base,
                width,
                length,
                ..
            } = self;
            let density = fracture::Material::shipped(self.substance, self.frame).density;
            let half = 0.5 * width;
            // Its height and its width along X at the foot of length `c`.
            let height = |c: usize| base + c as f32 * length;
            let across = |c: usize| width - self.taper * (c as f32 * length);
            let hull = |lo: usize, hi: usize| {
                let mut corners = Vec::with_capacity(8);
                for right in [false, true] {
                    for c in [lo, hi] {
                        let x = if right { across(c) - half } else { -half };
                        corners.extend([-half, half].map(|z| [x, height(c), z]));
                    }
                }
                corners
            };
            let chunk = |c: usize| {
                // A right trapezoid's area and centroid, times its thickness.
                let (foot, head) = (across(c), across(c + 1));
                let sum = foot + head;
                let volume = 0.5 * sum * length * width;
                schema::Chunk {
                    element: 0,
                    material: 0,
                    hull: hull(c, c + 1),
                    volume_m3: volume,
                    mass_kg: density * volume,
                    centroid: [
                        (foot * foot + foot * head + head * head) / (3.0 * sum) - half,
                        height(c) + length * (foot + 2.0 * head) / (3.0 * sum),
                        0.0,
                    ],
                }
            };
            let face = |c: usize| [0.5 * across(c) - half, height(c), 0.0];
            let asset = ConstructionAsset {
                id: "column_fixture".into(),
                format: schema::Revision,
                foundation_y_m: base,
                materials: vec![self.substance.into()],
                attachments: vec![self.attachment.into()],
                components: vec!["column".into()],
                elements: vec![schema::Element {
                    name: "column".into(),
                    part: "pier".into(),
                    component: 0,
                    material: 0,
                    surface_frame: self.frame,
                    hull: hull(0, 3),
                    run: [1.0, 0.0],
                    chunks: [0, 3],
                }],
                chunks: (0..3).map(chunk).collect(),
                joints: (0..2)
                    .map(|a| schema::Joint {
                        a: a as u32,
                        b: a as u32 + 1,
                        area_m2: width * across(a + 1),
                        centroid: face(a + 1),
                        normal: [0.0, 1.0, 0.0],
                        bond: self.bond,
                    })
                    .collect(),
                anchors: vec![schema::Anchor {
                    chunk: 0,
                    attachment: 0,
                    area_m2: width * across(0),
                    centroid: face(0),
                }],
            };
            Arc::new(resolved(&asset.id, &ron::ser::to_string(&asset).unwrap()).unwrap())
        }
    }

    /// Fixture: a strong cement-lime mortar, for a test whose masonry has to carry its own weight far
    /// under its strength, whatever mortar the shipped brick is laid in.
    pub(crate) const STRONG_MORTAR: fracture::Seam = fracture::Seam {
        fixing: None,
        tensile: 0.69e6,
        bending: 0.69e6,
        fracture_energy: 10.0,
        shear: fracture::Shear {
            cohesion: 0.165e6,
            energy: 28.4,
        },
    };

    /// Fixture: `asset` scaled uniformly by `scale`, its geometry, masses and areas kept
    /// consistent, through the loader.
    pub(crate) fn scaled(
        mut asset: ConstructionAsset,
        scale: f32,
    ) -> Result<ConstructionKind, String> {
        let point = |p: &mut [f32; 3]| {
            for x in p {
                *x *= scale;
            }
        };
        asset.foundation_y_m *= scale;
        for element in &mut asset.elements {
            element.hull.iter_mut().for_each(point);
        }
        for chunk in &mut asset.chunks {
            chunk.hull.iter_mut().for_each(point);
            point(&mut chunk.centroid);
            chunk.volume_m3 *= scale.powi(3);
            chunk.mass_kg *= scale.powi(3);
        }
        for joint in &mut asset.joints {
            point(&mut joint.centroid);
            joint.area_m2 *= scale.powi(2);
        }
        for anchor in &mut asset.anchors {
            point(&mut anchor.centroid);
            anchor.area_m2 *= scale.powi(2);
        }
        resolved(
            &asset.id,
            &ron::ser::to_string(&asset).expect("a construction asset serializes"),
        )
    }

    /// The fixture house: the shipped construction these helpers read.
    const HOUSE_ID: &str = "house_1";

    /// The immutable shipped fixture, resolved through the real loader once per test process.
    /// Loader refusal tests read their own inputs; sharing this fixture repeats no hull construction.
    pub(crate) fn shipped_house() -> Arc<ConstructionKind> {
        static HOUSE: std::sync::OnceLock<Arc<ConstructionKind>> = std::sync::OnceLock::new();
        HOUSE
            .get_or_init(|| {
                compute_pool();
                dressed_library([HOUSE_ID])
                    .get(HOUSE_ID)
                    .expect("the shipped house")
                    .clone()
            })
            .clone()
    }

    /// The shipped house's file text ([`shipped_house`]).
    pub(crate) fn shipped_house_text() -> String {
        std::fs::read_to_string(construction_file(&shipped_assets(), HOUSE_ID))
            .expect("the shipped house's file")
    }

    /// Every construction under `assets/constructions/`, resolved through the real loader once per
    /// test process.
    pub(crate) fn shipped_library() -> &'static ConstructionLibrary {
        static LIBRARY: std::sync::OnceLock<ConstructionLibrary> = std::sync::OnceLock::new();
        LIBRARY.get_or_init(|| {
            compute_pool();
            let assets = shipped_assets();
            let ids: Vec<String> = std::fs::read_dir(assets.join(CONSTRUCTIONS_DIR))
                .expect("the shipped constructions folder")
                .map(|entry| entry.expect("a readable entry").path())
                .filter_map(|dir| {
                    let id = dir.file_name()?.to_str()?.to_owned();
                    construction_file(&assets, &id).is_file().then_some(id)
                })
                .collect();
            assert!(!ids.is_empty(), "no shipped construction");
            dressed_library(ids.iter().map(String::as_str))
        })
    }

    /// The shipped constructions `ids`, read as a client reads them.
    fn dressed_library<'a>(ids: impl IntoIterator<Item = &'a str>) -> ConstructionLibrary {
        let library = ConstructionLibrary::load(&shipped_assets(), ids);
        library.dress(&shipped_assets());
        library
    }

    /// Every kind of [`shipped_library`], in id order.
    pub(crate) fn shipped_kinds() -> impl Iterator<Item = &'static Arc<ConstructionKind>> {
        shipped_library().kinds.values()
    }

    /// A library holding `kinds`, keyed by their asset ids, for a fixture map that places them.
    pub(crate) fn library_of(
        kinds: impl IntoIterator<Item = Arc<ConstructionKind>>,
    ) -> ConstructionLibrary {
        ConstructionLibrary {
            kinds: kinds
                .into_iter()
                .map(|kind| (kind.asset.id.clone(), kind))
                .collect(),
            texts: Vec::new(),
        }
    }

    /// The shipped house's text after `edit`, resolved through the loader: a fixture for what no
    /// shipped asset holds.
    pub(crate) fn shipped_house_with(
        edit: impl FnOnce(String) -> String,
    ) -> Result<ConstructionKind, String> {
        resolved(HOUSE_ID, &edit(shipped_house_text()))
    }

    /// A construction file's `text` with its material table's `from` entry named `to`.
    pub(crate) fn material_renamed(text: &str, from: &str, to: &str) -> String {
        let (head, table) = text.split_once("materials: [").expect("a material table");
        let table = table.replacen(&format!("\"{from}\""), &format!("\"{to}\""), 1);
        format!("{head}materials: [{table}")
    }

    /// The shipped house with its material table's `from` entry named `to`
    /// ([`shipped_house_with`]): a fixture for a substance no shipped asset places.
    pub(crate) fn shipped_house_of(from: &str, to: &str) -> Result<ConstructionKind, String> {
        shipped_house_with(|text| material_renamed(&text, from, to))
    }

    /// AN ELEMENT THAT NEVER BREAKS HAS A FACE: a substance with no bulk law states a metal's
    /// moduli, and a landing on its element reads them; one stating neither is refused before
    /// play, naming it. A mutant reading a face from the element's law chunks finds none.
    #[test]
    fn an_element_that_never_breaks_shows_its_substances_stiffness() {
        let kind = shipped_house_of("Wood", "RHA").expect("steel elements are admitted");
        let facts = SubstanceRegistry::shipped_static()
            .hard("RHA")
            .unwrap()
            .facts
            .expect("RHA states material facts");
        let steel = (0..kind.asset.elements.len())
            .find(|&k| kind.layout.elements[k].is_none())
            .expect("the steel elements never break");
        assert_eq!(
            kind.element_face(steel),
            crate::contact_law::Contactor::face(facts.youngs_modulus, facts.poisson_ratio)
        );
        let err = shipped_house_of("Wood", "Cast").unwrap_err();
        assert!(err.contains("\"Cast\" states neither"), "{err}");
    }

    /// `kind` spawned at `pose` into a fresh world; its root.
    fn spawned(kind: &Arc<ConstructionKind>, pose: Transform) -> (World, Entity) {
        let mut world = World::new();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        let identity = MapInstance {
            id: "house_0001".to_owned(),
            ordinal: 0,
        };
        let root = spawn(
            &mut commands,
            kind,
            identity,
            pose.to_isometry(),
            breakage::Site::Level,
        );
        queue.apply(&mut world);
        (world, root)
    }

    /// THE INTACT BODY IS ITS ELEMENTS (the game's environment destruction model): one static root
    /// and, under it, one convex collider per element on the layers rounds and hulls read, each a
    /// ballistic volume of its element's own substance from the shipped registry, and no chunk is
    /// a collider. A spawn that built a collider per chunk, dropped the armour layer (rounds would
    /// fly through walls) or wore one substance for the whole house (a brick roof) fails here.
    #[test]
    fn a_house_spawns_one_ballistic_collider_per_element() {
        let kind = shipped_house();
        let elements = kind.asset.elements.len();
        assert!(
            kind.asset.chunks.len() > elements,
            "premise: an element of the fixture house holds more than one chunk, so a collider per \
             chunk differs from one per element"
        );
        // Fixture: any pose; no count, layer or substance below depends on it.
        let (mut world, root) = spawned(&kind, Transform::from_xyz(5.0, 2.0, -3.0));
        let mut seen = 0;
        let mut children = world.query::<(
            &ChildOf,
            &Element,
            &Collider,
            &CollisionLayers,
            &BallisticVolume,
        )>();
        for (parent, element, _, layers, volume) in children.iter(&world) {
            assert_eq!(parent.parent(), root);
            let authored = &kind.asset.elements[usize::from(element.0)];
            let substance = &kind.asset.materials[usize::from(authored.material)];
            assert_eq!(&volume.substance, substance, "{}", authored.name);
            assert_eq!(
                volume.material,
                VolumeMaterial::of(SubstanceRegistry::shipped_static(), substance).unwrap()
            );
            assert_eq!(*layers, element_layers());
            seen += 1;
        }
        assert_eq!(seen, elements, "one collider per element");
        assert_eq!(world.query::<&Collider>().iter(&world).count(), elements);
        let substances: BTreeSet<String> = world
            .query::<&BallisticVolume>()
            .iter(&world)
            .map(|volume| volume.substance.clone())
            .collect();
        assert_eq!(
            substances,
            kind.asset
                .elements
                .iter()
                .map(|element| kind.asset.materials[usize::from(element.material)].clone())
                .collect()
        );
        assert!(world.get::<RigidBody>(root).is_some());
    }

    /// EVERY SHIPPED CONSTRUCTION IS ADMITTED AND STANDS AS ITS ELEMENTS (the game's environment
    /// destruction model), whatever it builds: each asset under `assets/constructions/` passes the
    /// map's load gate (law blocks, collider mass and inertia, attachments and root plates) and
    /// spawns one collider per element and none per chunk, its whole chunk table in its breakage
    /// state from spawn. A refused asset or a spawn of a collider per chunk fails here.
    #[test]
    fn every_shipped_construction_is_admitted_and_stands_as_its_elements() {
        for (id, kind) in &shipped_library().kinds {
            let (mut world, root) = spawned(kind, Transform::IDENTITY);
            let colliders = world.query::<&Collider>().iter(&world).count();
            assert_eq!(colliders, kind.asset.elements.len(), "{id}");
            let breakage = world
                .get::<breakage::Breakage>(root)
                .expect("a construction carries its breakage state from spawn");
            assert_eq!(
                breakage.kind.asset.chunks.len(),
                kind.asset.chunks.len(),
                "{id}"
            );
        }
    }

    /// THE BAKE ADMITS BY THE LOAD GATE (the game's environment destruction model): [`admit`] runs
    /// the gate a map runs, on the text the bake is about to write, so the bake refuses what a map
    /// would, in the gate's words. Fixture: the shipped house with one chunk's hull pressed to a
    /// slab half as thick as the law's plane tolerance, which the schema passes and the law block
    /// refuses.
    #[test]
    fn the_bake_admits_by_the_load_gate() {
        let kind = shipped_house();
        let mut asset = kind.asset.clone();
        admit(
            &asset.id,
            &ron::to_string(&asset).expect("the schema serializes"),
        )
        .expect("the shipped house is admitted");
        let c = kind.layout.chunks[0] as usize;
        asset.chunks[c].hull = (0..8)
            .map(|i| {
                [
                    [0.0, 0.08][i & 1],
                    [0.0, 0.08][(i >> 1) & 1],
                    [0.0, fracture::ON_PLANE / 2.0][i >> 2],
                ]
            })
            .collect();
        let text = ron::to_string(&asset).expect("the schema serializes");
        let error = admit(&asset.id, &text).unwrap_err();
        assert!(
            error.contains(&format!("chunks[{c}].hull")) && error.contains("law block"),
            "{error}"
        );
    }

    /// EVERY CHUNK CARRIES ITS SUBSTANCE'S FRICTION UNDER THE ONE RULE, standing or loose: a
    /// collider's friction is its material's row (`substances::PAIR_RULE`), so a pair of two
    /// chunks, or of a chunk and anything else stating the rule, is the geometric mean of the two
    /// rows. A chunk under any other rule (the `Max` that let one side win), or without its row's
    /// value, fails here; so does a pair whose coefficient is not `√(a·b)`.
    #[test]
    fn every_chunk_carries_its_substances_friction_under_the_one_rule() {
        use crate::substances::{PAIR_RULE, contact_friction};
        let kind = shipped_house();
        let other = contact_friction(0.3);
        assert!(!kind.layout.chunks.is_empty());
        for c in 0..kind.layout.chunks.len() {
            let friction = kind.chunk_friction(c);
            let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
            let row = SubstanceRegistry::shipped_static()
                .hard(&kind.asset.materials[usize::from(element.material)])
                .unwrap()
                .friction
                .unwrap();
            assert_eq!(friction, contact_friction(row));
            assert_eq!(friction.combine_rule, PAIR_RULE);
            let pair = friction.combine(other).dynamic_coefficient;
            assert!(
                (pair - (row * 0.3).sqrt()).abs() < 1e-6,
                "{pair} against {row}"
            );
        }
    }

    /// A tilted construction is refused where it is still a pose (ADR-0011): its foundation plane
    /// would not be level and its anchors would hold nothing.
    #[test]
    #[should_panic(expected = "a construction stands upright")]
    fn a_tilted_construction_is_refused() {
        spawned(
            &shipped_house(),
            Transform::from_rotation(Quat::from_rotation_x(0.3)),
        );
    }

    /// A FILE THAT BREAKS THE CONTRACT DOES NOT LOAD: the shipped house parses and holds, and the
    /// same text naming another id, with an anchor lifted off the foundation plane, a joint out
    /// of order, an element whose chunk range skips a chunk, a seam between two components or a
    /// bond inside one, a section between two components or inside an upright wall, a bond
    /// naming an attachment kind past the table, a kind named twice, a kind the shared list does
    /// not hold, or a material the registry does not know, is refused naming why. The laws read a
    /// joint's strength from its bond, so a mislabelled joint would hold a rest in tension, let a
    /// wall's own seam fall open, nail a roof down by nothing, or carry a wall whole as a member.
    #[test]
    fn a_construction_file_that_breaks_the_contract_is_refused() {
        let text = shipped_house_text();
        resolved(HOUSE_ID, &text).expect("the shipped house holds");
        assert!(resolved("house_2", &text).is_err());
        let mut asset = ConstructionAsset::from_ron(&text).unwrap();
        asset.elements[0].part = " ".into();
        assert!(asset.check().unwrap_err().contains(".part is blank"));
        let mut asset = ConstructionAsset::from_ron(&text).unwrap();
        asset.anchors[0].centroid[1] += 0.1;
        assert!(
            asset
                .check()
                .unwrap_err()
                .contains("off the foundation plane")
        );
        let mut asset = ConstructionAsset::from_ron(&text).unwrap();
        asset.joints.swap(0, 1);
        assert!(asset.check().unwrap_err().contains("out of order"));
        let mut asset = ConstructionAsset::from_ron(&text).unwrap();
        asset.elements[1].chunks[0] += 1;
        assert!(
            asset
                .check()
                .unwrap_err()
                .contains("do not continue the chunk range")
        );
        let asset = ConstructionAsset::from_ron(&text).unwrap();
        let attached = |bond: schema::Bond| matches!(bond, schema::Bond::Attached(_));
        let seam = (asset.joints.iter())
            .find(|joint| !attached(joint.bond))
            .expect("the shipped house holds seams");
        let element = |c: u32| asset.chunks[c as usize].element;
        assert!(
            element(seam.a) == element(seam.b)
                && asset.elements[usize::from(element(seam.a))].surface_frame
                    == schema::SurfaceFrame::Upright,
            "premise: the house's first seam lies inside one upright element, so a section there \
             is refused for the frame alone"
        );
        for (from, to, refusal) in [
            (true, schema::Bond::Seam, "seam between"),
            (false, schema::Bond::Attached(0), "inside one"),
            (true, schema::Bond::Section, "is a section"),
            (false, schema::Bond::Section, "is a section"),
        ] {
            let mut wrong = asset.clone();
            let joint = wrong
                .joints
                .iter_mut()
                .find(|joint| attached(joint.bond) == from)
                .expect("the shipped house holds seams and attached bonds");
            joint.bond = to;
            assert!(wrong.check().unwrap_err().contains(refusal), "{refusal}");
        }
        let mut wrong = asset.clone();
        let joint = wrong
            .joints
            .iter_mut()
            .find(|joint| attached(joint.bond))
            .expect("the shipped house holds attached bonds");
        joint.bond = schema::Bond::Attached(u8::MAX);
        assert!(wrong.check().unwrap_err().contains("past the table"));
        let mut wrong = asset;
        wrong.attachments.push(wrong.attachments[0].clone());
        assert!(wrong.check().unwrap_err().contains("named twice"));
        let glued = text.replacen("\"plank_edge_nailed\"", "\"glued\"", 1);
        assert_ne!(glued, text, "the shipped house names a nailed joint");
        let err = resolved(HOUSE_ID, &glued).unwrap_err();
        for part in ["attachments[", "\"glued\"", attachments::ATTACHMENTS_PATH] {
            assert!(err.contains(part), "{part}: {err}");
        }
        let unknown = text.replacen("\"Brick\"", "\"Adobe\"", 1);
        let err = resolved(HOUSE_ID, &unknown).unwrap_err();
        assert!(err.contains("Adobe"), "{err}");
    }

    /// A FILE OF ANOTHER REVISION IS REFUSED BY ITS REVISION, NAMING THE FIX: the shipped house
    /// written back to format 8 (fixture data: that revision, and no element's run, which 9 added)
    /// is refused at its revision rather than at the field it lacks, and the map's loader names the
    /// bake that renews it. An operator relies on the message to tell a stale file from a broken
    /// one. Mutants: a reader that checks the revision after the full parse, or a loader that drops
    /// the fix.
    #[test]
    fn a_file_of_another_revision_is_refused_naming_the_fix() {
        let text = shipped_house_text();
        let mut stale = text.replacen(&format!("format: {},", schema::FORMAT), "format: 8,", 1);
        while let Some(at) = stale.find(", run: (") {
            let end = at + stale[at..].find(')').expect("a run closes") + 1;
            stale.replace_range(at..end, "");
        }
        assert!(
            stale.contains("format: 8,") && !stale.contains("run:"),
            "a format 8 file"
        );
        let root = std::env::temp_dir().join(format!("overmatch-stale-{}", std::process::id()));
        let file = construction_file(&root, HOUSE_ID);
        std::fs::create_dir_all(file.parent().expect("a construction's folder")).unwrap();
        std::fs::write(&file, &stale).unwrap();
        let refused = std::panic::catch_unwind(|| ConstructionLibrary::load(&root, [HOUSE_ID]));
        std::fs::remove_dir_all(&root).unwrap();
        let payload = refused.expect_err("a format 8 file is refused");
        let message = payload
            .downcast_ref::<String>()
            .expect("a formatted refusal");
        let fix = format!(
            "format 8 where this build reads {}; rebake it (`bake-constructions`)",
            schema::FORMAT
        );
        assert!(message.contains(&fix), "{message}");
    }

    /// A CHUNK NO JOINT PATH HOLDS TO THE GROUND DOES NOT LOAD: a site buries only what its ground
    /// covers (`breakage::Site`), so a chunk held by burial alone would hang loose wherever a
    /// slope bares it. `breakage::Sited` relies on it and checks no site for loose chunks.
    /// Fixture: the shipped house without its anchors. Mutant: the refusal removed (the house
    /// loads).
    #[test]
    fn a_chunk_no_joints_hold_to_the_ground_is_refused_before_play() {
        let mut asset = ConstructionAsset::from_ron(&shipped_house_text()).unwrap();
        asset.anchors.clear();
        let err = resolved(HOUSE_ID, &ron::ser::to_string(&asset).unwrap()).unwrap_err();
        assert!(err.contains("reaches no ground joint"), "{err}");
    }

    /// A CONSTRUCTION ITS JOINTS CANNOT HOLD IS NOT BAKED: every instance would lose a block as the
    /// match starts, untouched. `breakage::Sited` relies on it and asks about no site on level ground.
    /// Fixture: a wall of two cells, each 4 m long and 1 m high, without the anchor of one, which hangs
    /// from the other by the mortar of their upright face. Mutant: the answer that lets go is admitted.
    #[test]
    fn a_construction_its_joints_cannot_hold_is_refused_before_play() {
        let (size, upright) = (Vec3::new(8.0, 1.0, 0.25), schema::SurfaceFrame::Upright);
        let anchored = wall_construction(size, [2, 1, 1], "Brick", upright);
        let mut asset = anchored.asset.clone();
        asset.anchors.retain(|anchor| anchor.chunk == 0);
        let admit = |asset: &ConstructionAsset| {
            compute_pool();
            admit(&asset.id, &ron::ser::to_string(asset).unwrap())
        };
        admit(&anchored.asset).expect("both cells stand on the ground");
        let err = admit(&asset).unwrap_err();
        assert!(err.contains("its joints cannot hold"), "{err}");
    }

    /// A NON-FINITE OR MALFORMED GEOMETRIC FACT DOES NOT LOAD: NaN passes every `>` and `<`
    /// comparison the contract once made, so a NaN element or chunk hull corner, joint normal or
    /// anchor centroid, an element hull of three corners, or an element run that is NaN or no unit
    /// direction, would reach the colliders, faces and laws that read them. Each is refused naming
    /// its element, chunk, joint or anchor.
    #[test]
    fn a_non_finite_or_malformed_geometric_fact_is_refused() {
        let asset = ConstructionAsset::from_ron(&shipped_house_text()).unwrap();
        let refused = |edit: &dyn Fn(&mut ConstructionAsset), part: &str| {
            let mut wrong = asset.clone();
            edit(&mut wrong);
            let err = wrong.check().expect_err(part);
            assert!(err.contains(part), "{part}: {err}");
        };
        refused(&|a| a.foundation_y_m = f32::NAN, "foundation_y_m");
        refused(&|a| a.elements[0].hull[0][0] = f32::NAN, "hull");
        refused(&|a| a.elements[0].hull.truncate(3), "four");
        refused(&|a| a.elements[0].run = [f32::NAN, 0.0], "run");
        refused(&|a| a.elements[0].run = [0.6, 0.6], "run");
        refused(&|a| a.chunks[0].hull[0][1] = f32::NAN, "hull or centroid");
        refused(
            &|a| a.joints[0].normal = [f32::NAN; 3],
            "normal is not unit",
        );
        refused(
            &|a| a.joints[0].centroid[2] = f32::NAN,
            "centroid is not finite",
        );
        refused(
            &|a| a.anchors[0].centroid[0] = f32::NAN,
            "centroid is not finite",
        );
    }

    /// AN ELEMENT HULL THAT BOUNDS NO SOLID DOES NOT LOAD: an intact element's collider, its law
    /// shape and its drawn faces are all its hull, so a hull with every corner on one plane (the
    /// shipped first element flattened onto its first corner's height, fixture data) is refused
    /// before play naming the element's field, never left to fail when its collider is built.
    #[test]
    fn an_element_hull_that_bounds_no_solid_is_refused_before_play() {
        let mut asset = ConstructionAsset::from_ron(&shipped_house_text()).unwrap();
        let height = asset.elements[0].hull[0][1];
        for corner in &mut asset.elements[0].hull {
            corner[1] = height;
        }
        let err = resolved(HOUSE_ID, &ron::ser::to_string(&asset).unwrap()).unwrap_err();
        assert!(err.contains("elements[0].hull"), "{err}");
    }
}
