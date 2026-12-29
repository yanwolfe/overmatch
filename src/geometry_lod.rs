//! GEOMETRY LOD: a tank build's certificate, applied (ADR-0035's Runtime section).
//!
//! One module owns the whole seam. It reads `<id>.lod.json` as data ([`certificate`]), joins its
//! chains to the meshes of the view glb it certifies ([`Chains`], which each kind's
//! [`Look`] holds), and gives every spawned scene primitive a chain names a [`VisibilityRange`]
//! plus one coincident sibling per rung. Nothing a SCENE PRIMITIVE draws swaps at runtime: bevy
//! selects per view, and the entities are all present from the bind.
//!
//! # The mechanism: coincident siblings, one placement
//!
//! A rung is spawned as a CHILD of the rung-0 primitive entity at `Transform::IDENTITY`. Every
//! rung mesh is authored in the same mesh-local frame as its source, so ordinary propagation puts
//! all levels at one world origin — which is what makes the ranges' tiling meaningful (no two
//! levels can be in range on the same frame) and what leaves ONE transform per primitive for
//! anything that moves it. `render_policy` resolves a mesh against its nearest scoped ANCESTOR, so
//! a rung inherits its tank's channel and its shadow policy; this module writes no layer integer
//! and no shadow marker. Despawn is recursive, so a rung dies with the primitive it belongs to.
//!
//! A RUNG WEARS ITS SOURCE PRIMITIVE'S MATERIAL. Rung mesh records carry no glTF material — they
//! are bare far shapes — and the material is cloned off the rung-0 entity at bind time,
//! whichever it wears (the glb's standard material, or the tank surface `tank_surface` swapped in),
//! with its `MeshTag`, whose row is its own (`tank_slot::tag_of_shape`), so a swap changes the silhouette
//! and nothing else.
//!
//! THE TRACK'S SHOES ARE THE EXCEPTION, and they are not spawned here ([`attach_rungs`] is gated on
//! `GltfMeshName`, which the loader writes on scene-primitive leaves only). Every shoe of one side
//! is drawn by one belt entity whose mesh HANDLE selects the rung for all of them
//! (`track::link_view`), because a per-shoe sibling for 194 shoes per tank moving every frame would
//! make the sibling's per-frame cost — propagation, the visibility sweep, the extract scan — the
//! dominant one. A belt carries no `GeometryLodLevel` and no band; it asks its shoes' chains for
//! the level at its own distance ([`Chain::level_at`]).
//!
//! # Switch distances are derived, never shipped
//!
//! The certificate carries deviations and a bounding radius; [`ViewProfile`] carries the view —
//! `crate::view`'s shared facts spent at this ladder's own pixel budget. The metres come out of
//! `view::ViewProfile::switch_distance_m` and are rewritten only when that profile moves — a
//! resolution change, a render-scale change, an optic/fov change, a pixel-budget change — with
//! hysteresis on the field (ADR-0033 §11). Bevy's render table retains every distinct
//! `VisibilityRange` slot for the app's lifetime, so per-frame threshold mutation is off the table
//! by construction.
//!
//! The tank this client drives is the exception to distance ([`DrivenTank`]): its two bands are
//! constants, and they are written when the tank changes hands.
//!
//! Shadows inherit observer-based range selection; no shadow-specific derivation exists.
//!
//! # Who mounts what
//!
//! [`plugin`] runs on the windowed compositions only. Every composition fingerprints the sim
//! artifact as it reads its kinds ([`crate::kind::Kinds::load`]); the view artifact is fingerprinted
//! where a client first asks for it ([`crate::kind::Looks`]).

pub(crate) mod certificate;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::asset::AssetId;
use bevy::camera::visibility::VisibilityRange;
use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMesh, GltfMeshName};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

pub(crate) use certificate::Chain;

use crate::kind::Look;
use crate::tank::Controlled;
use crate::tank_slot;
use crate::tank_surface::TankSurfaceMaterial;
use crate::view::ViewProfile;

/// The tank this client drives, which draws its near parts at every distance and on every setting:
/// the follow camera can stand past a far shape's switch, and it is the tank the player looks at
/// all the time. Both ladders ask here, this one for its bands and `track::link_view` for its belts.
#[derive(SystemParam)]
pub(crate) struct DrivenTank<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    driven: Query<'w, 's, (), With<Controlled>>,
}

impl DrivenTank<'_, '_> {
    /// Whether `part` hangs under it.
    pub(crate) fn wears(&self, part: Entity) -> bool {
        (self.parents.iter_ancestors(part)).any(|ancestor| self.driven.contains(ancestor))
    }
}

/// The certificate key of one source primitive: `<meshName>#<primitiveIndex>`.
pub(crate) fn chain_key(mesh: &str, primitive: usize) -> String {
    format!("{mesh}#{primitive}")
}

/// Which level of which chain a render entity is: `0` is the source primitive, `1 + i` is the
/// chain's rung `i`. Written on rung 0 and on every sibling, so the adaptive layer can rewrite a
/// range without re-deriving which entity is what.
#[derive(Component, Clone)]
pub(crate) struct GeometryLodLevel {
    chain: Arc<ResolvedChain>,
    level: usize,
}

impl GeometryLodLevel {
    /// The range this level owns under `view`. On the tank this client drives ([`DrivenTank`]) the
    /// source owns every distance and a rung none.
    fn band(&self, view: ViewProfile, driven: bool) -> VisibilityRange {
        if driven {
            let start = if self.level == 0 { 0.0 } else { f32::INFINITY };
            return VisibilityRange::abrupt(start, f32::INFINITY);
        }
        (self.chain.chain.bands(view).into_iter().nth(self.level))
            .expect("a level is the source or one of its chain's rungs (attach_rungs)")
    }
}

#[cfg(test)]
impl GeometryLodLevel {
    pub(crate) fn chain(&self) -> &ResolvedChain {
        &self.chain
    }

    /// 0 for the source, 1 for its nearest far shape.
    pub(crate) fn level(&self) -> usize {
        self.level
    }

    /// The source and the one rung of a fixture chain.
    pub(crate) fn fixture() -> [Self; 2] {
        let chain = Chain {
            radius_m: 1.0,
            rungs: vec![certificate::Rung {
                mesh: "rung".to_owned(),
                deviation_mm: 10.0,
            }],
        };
        let chain = Arc::new(ResolvedChain::fixture("mesh#0", chain));
        [0, 1].map(|level| Self {
            chain: Arc::clone(&chain),
            level,
        })
    }
}

#[cfg(test)]
impl PartialEq for GeometryLodLevel {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.chain, &other.chain) && self.level == other.level
    }
}

/// What a mesh drawn over a scene primitive takes from it, with `clone_components`, to be drawn at
/// that primitive's level of detail and no other: the copy hangs under the same tank, so
/// [`adapt_bands`] moves both bands alike. A primitive at source detail has neither, and draws at
/// every distance.
pub(crate) type LodBand = (GeometryLodLevel, VisibilityRange);

/// This scene primitive has been through the chain scan. Primitives the certificate does not name
/// carry this and nothing else.
#[derive(Component)]
pub(crate) struct GeometryLodScanned;

/// Every scene primitive under this entity renders at source detail: scanned, never banded. A view
/// whose own camera frames it at a scale the battlefield's bands do not measure (the pen cam's
/// stage) carries it on its root.
#[derive(Component, Clone, Copy, Default)]
pub(crate) struct SourceDetail;

/// AN INSTRUMENT DRAWS WHAT IT MEASURES: this composition renders every certified surface at the
/// level the artist authored, at every distance.
///
/// Inserted by the SANDBOXES, and by nothing that has a player. They are the tools the belt wrap,
/// the suspension envelope, the tooth mesh and the penetration march are certified with, and the
/// calibrations they carry are millimetre-scale — `track_sandbox::suspension_viz` asks a person to
/// read a tooth against a tick, and a far shoe leaves out whole fingers. An instrument must not
/// silently reduce the thing it is used to certify, and it does not need the ladder for anything:
/// nothing is measured about its own frame cost.
///
/// BOTH ladders the certificate feeds obey it — [`attach_rungs`] spawns no sibling and writes no
/// band, and `track::link_view`'s belt selector is not scheduled, so a track belt keeps the
/// authored shoes it spawns with. The terrain ladder is a different certificate.
#[derive(Resource)]
pub(crate) struct SourceDetailOnly;

// ---------------------------------------------------------------------------------------------
// The plugins
// ---------------------------------------------------------------------------------------------

/// The bands' writers. Mounted on windowed compositions only.
pub(crate) fn plugin(app: &mut App) {
    app.add_observer(join_chains).add_systems(
        Update,
        (
            // THE BIND WAITS FOR THE VIEW. A band is metres derived from the profile, so a
            // primitive bound before there are facts would carry thresholds nobody measured — and
            // there is no profile to derive them from anyway (`crate::view`: no default view). A
            // primitive stays unscanned and at source detail until the frame the profile exists,
            // which is the first frame with a window and a declared camera.
            attach_rungs.run_if(
                resource_exists::<ViewProfile>.and_then(not(resource_exists::<SourceDetailOnly>)),
            ),
            compose_view_profile.run_if(resource_exists::<crate::view::ViewFacts>),
            adapt_bands
                .run_if(
                    resource_exists::<ViewProfile>.and_then(
                        resource_changed::<ViewProfile>
                            .or_else(any_match_filter::<Added<Controlled>>)
                            .or_else(any_component_removed::<Controlled>),
                    ),
                )
                .after(compose_view_profile),
        )
            .chain()
            // The facts are read once per frame, upstream of every consumer: without this the
            // profile would compose from LAST frame's view and the bands would lag a resize.
            .after(crate::view::track_view_facts),
    );
}

// ---------------------------------------------------------------------------------------------
// Chain resolution
// ---------------------------------------------------------------------------------------------

/// One chain, joined to the meshes it addresses.
pub(crate) struct ResolvedChain {
    /// The certificate key, `<meshName>#<primitiveIndex>`.
    key: String,
    /// The certificate's own record: bounding radius and ordered deviations.
    chain: Chain,
    /// One handle per rung, in chain order — the embedded rung mesh records, by name.
    rungs: Vec<Handle<Mesh>>,
}

impl ResolvedChain {
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn chain(&self) -> &Chain {
        &self.chain
    }

    pub(crate) fn rungs(&self) -> &[Handle<Mesh>] {
        &self.rungs
    }

    /// `chain` joined to no mesh.
    #[cfg(test)]
    pub(crate) fn fixture(key: &str, chain: Chain) -> Self {
        Self {
            key: key.to_owned(),
            rungs: vec![Handle::default(); chain.rungs.len()],
            chain,
        }
    }
}

/// Every chain one tank's certificate names, joined to its loaded view glb.
///
/// The join is by MESH ASSET, not by node name: the certificate keys a chain on the source
/// primitive, and glTF meshes are shared between nodes (one wheel mesh serves every wheel node), so
/// an asset id is exactly the identity a chain is per. It is one file's own: no two tanks' chains
/// share a mesh.
#[cfg_attr(test, derive(Default))]
pub(crate) struct Chains(HashMap<AssetId<Mesh>, Arc<ResolvedChain>>);

impl Chains {
    /// Join `certificate` to `gltf`, the loaded view glb `file`. The file has reproduced the
    /// certificate's sha256 by now, so a chain or a rung it does not hold is a certificate that
    /// disagrees with its own bytes about what is in them, and stops the game.
    pub(crate) fn resolve(
        certificate: &certificate::Certificate,
        gltf: &Gltf,
        gltf_meshes: &Assets<GltfMesh>,
        file: &str,
    ) -> Self {
        let loaded = |mesh: &Handle<GltfMesh>| {
            gltf_meshes
                .get(mesh)
                .expect("a loaded glb's meshes load with it")
        };
        let absent = |key: &str, what: &str, name: &str| -> ! {
            panic!(
                "geometry_lod: the certificate's chain `{key}` names the {what} `{name}` and \
                 {file} holds none, though its bytes reproduce the recorded sha256 — rebuild the \
                 trio"
            )
        };
        let mut sources: HashMap<String, &Handle<Mesh>> = HashMap::new();
        for mesh in gltf.meshes.iter().map(loaded) {
            for primitive in &mesh.primitives {
                sources.insert(chain_key(&mesh.name, primitive.index), &primitive.mesh);
            }
        }
        let join = |(key, chain): (&String, &Chain)| {
            let source = (sources.get(key))
                .unwrap_or_else(|| absent(key, "source primitive", key))
                .id();
            let rung = |rung: &certificate::Rung| {
                let mesh = gltf.named_meshes.get(rung.mesh.as_str()).map(loaded);
                (mesh.and_then(|mesh| mesh.primitives.first()))
                    .unwrap_or_else(|| absent(key, "rung mesh", &rung.mesh))
                    .mesh
                    .clone()
            };
            let resolved = ResolvedChain {
                key: key.clone(),
                chain: chain.clone(),
                rungs: chain.rungs.iter().map(rung).collect(),
            };
            (source, Arc::new(resolved))
        };
        Self(certificate.chains.iter().map(join).collect())
    }

    /// The chain a spawned primitive's mesh is the source of, or `None` — source detail.
    pub(crate) fn of_mesh(&self, mesh: AssetId<Mesh>) -> Option<&Arc<ResolvedChain>> {
        self.0.get(&mesh)
    }
}

// ---------------------------------------------------------------------------------------------
// The bind
// ---------------------------------------------------------------------------------------------

/// The chain of its tank's [`Look`] this scene primitive is the source of. Joined in the flush the
/// scene lands in, while the primitive still hangs under its tank: a turret that has come off hangs
/// under a body of its own by the time there is a view to band its primitives for.
#[derive(Component)]
struct JoinedChain(Arc<ResolvedChain>);

/// Join every primitive of a landed tank view to its chain. A round's scene lands under no
/// [`Look`]: no certificate covers it, and it draws at source detail.
fn join_chains(
    landed: On<WorldInstanceReady>,
    looks: Query<&Look>,
    scenes: Res<WorldInstanceSpawner>,
    primitives: Query<&Mesh3d, With<GltfMeshName>>,
    mut commands: Commands,
) {
    let Ok(look) = looks.get(landed.entity) else {
        return;
    };
    for entity in scenes.iter_instance_entities(landed.instance_id) {
        if let Ok(mesh) = primitives.get(entity)
            && let Some(chain) = look.chains().of_mesh(mesh.0.id())
        {
            commands
                .entity(entity)
                .insert(JoinedChain(Arc::clone(chain)));
        }
    }
}

/// The material a rung clones off its source primitive.
enum RungMaterial {
    Standard(Handle<StandardMaterial>),
    Surface(Handle<TankSurfaceMaterial>),
}

/// Give every freshly spawned scene primitive its band, and one coincident sibling per rung.
///
/// `GltfMeshName` is the scene-primitive discriminator: it is written by the glTF loader on
/// primitive leaves and by nothing else, so a mesh spawned in code (a track belt) and the rung
/// siblings spawned below are never rescanned. `Without<GeometryLodScanned>` rather than
/// `Added<Mesh3d>` because a scene may land before there is a view to band it for.
fn attach_rungs(
    mut commands: Commands,
    view: Res<ViewProfile>,
    fresh: Query<
        (
            Entity,
            Option<&JoinedChain>,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&MeshMaterial3d<TankSurfaceMaterial>>,
            Option<&MeshTag>,
            Option<&Name>,
        ),
        (With<GltfMeshName>, Without<GeometryLodScanned>),
    >,
    parents: Query<&ChildOf>,
    source_detail: Query<(), With<SourceDetail>>,
    driven: DrivenTank,
) {
    for (entity, joined, standard, surface, tag, name) in &fresh {
        let mut primitive = commands.entity(entity);
        primitive.insert(GeometryLodScanned);
        if parents
            .iter_ancestors(entity)
            .any(|ancestor| source_detail.contains(ancestor))
        {
            continue;
        }
        // A primitive no chain names is art the certificate does not cover: it draws at source
        // detail and takes no band.
        let Some(JoinedChain(chain)) = joined else {
            continue;
        };
        // Bound before the band goes on: a rung carries no material of its own and clones its
        // source's, so a certified primitive with none would draw its source to the band's edge
        // and nothing past it.
        let material = match (standard, surface) {
            (Some(standard), _) => RungMaterial::Standard(standard.0.clone()),
            (None, Some(surface)) => RungMaterial::Surface(surface.0.clone()),
            (None, None) => panic!(
                "geometry_lod: `{}` matches chain `{}` and carries no material: the glTF loader \
                 gives every primitive one, so a certified primitive without one is a scene \
                 the view did not build",
                name.map_or("<unnamed>", Name::as_str),
                chain.key(),
            ),
        };
        let driven = driven.wears(entity);
        let level = |level| {
            let level = GeometryLodLevel {
                chain: Arc::clone(chain),
                level,
            };
            let band = level.band(*view, driven);
            (level, band)
        };
        primitive.insert(level(0));
        let tag = tag.cloned();
        primitive.with_children(|parent| {
            for (index, mesh) in chain.rungs.iter().enumerate() {
                let mut rung = parent.spawn((
                    level(index + 1),
                    Mesh3d(mesh.clone()),
                    // IDENTITY: every rung is authored in its source primitive's mesh-local frame,
                    // so riding the parent puts it exactly where the source was.
                    Transform::IDENTITY,
                ));
                match &material {
                    RungMaterial::Standard(material) => {
                        rung.insert(MeshMaterial3d(material.clone()))
                    }
                    RungMaterial::Surface(material) => {
                        rung.insert(MeshMaterial3d(material.clone()))
                    }
                };
                if let Some(tag) = &tag {
                    rung.insert(tank_slot::tag_of_shape(tag, index + 1));
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------------------------
// The adaptive layer
// ---------------------------------------------------------------------------------------------

/// Compose this ladder's [`ViewProfile`]: the shared [`ViewFacts`] spent at the player's pixel
/// budget.
///
/// NOT A READER OF THE VIEW. `view::track_view_facts` is the one system that reads a `Projection`,
/// a `Window` and the render scale, and it already carries the dead band on the field; what is
/// local to this ladder is the BUDGET (`settings::LodPixelBudget`, the detail row), which is a
/// tuning knob and not view state. The profile therefore moves on exactly two human-rate events:
/// the facts moved, or the player moved the row.
///
/// It INSERTS the profile rather than updating a default one, and is scheduled behind the facts
/// existing: there is no view to spend a budget on until somebody has read the declared camera, so
/// this ladder has no profile either (`crate::view`: no default view).
pub(crate) fn compose_view_profile(
    mut commands: Commands,
    facts: Res<crate::view::ViewFacts>,
    budget: Option<Res<crate::settings::LodPixelBudget>>,
    view: Option<ResMut<ViewProfile>>,
) {
    let wanted = ViewProfile::of(
        *facts,
        budget.map_or(crate::view::DEFAULT_BUDGET_PX, |budget| budget.0),
    );
    match view {
        Some(mut view) => {
            if *view == wanted {
                return;
            }
            *view = wanted;
        }
        None => commands.insert_resource(wanted),
    }
    info!(
        "geometry_lod: view profile → {:.4} rad × {:.0} px at {:.2} px budget, bands rewritten",
        wanted.facts.vfov_rad, wanted.facts.height_px, wanted.budget_px,
    );
}

/// Rewrite the bands when the profile moves or the driven tank changes hands. THE ONE WRITER, apart
/// from the bind and a [`LodBand`] as it is taken.
///
/// `GeometryLodLevel` is exactly the set of entities bevy selects for. A track belt carries none:
/// its rung is a fact it owns and rewrites (`track::link_view`), and a band on it would be a second
/// writer of it.
fn adapt_bands(
    view: Res<ViewProfile>,
    driven: DrivenTank,
    mut levels: Query<(Entity, &GeometryLodLevel, &mut VisibilityRange)>,
) {
    for (entity, level, mut range) in &mut levels {
        range.set_if_neq(level.band(*view, driven.wears(entity)));
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::view::ViewFacts;

    /// A new view moves every level to its band there, and a mesh drawn over a level with it. The
    /// x-ray's marks rely on it: each takes its level's [`LodBand`] once, when it is spawned.
    #[test]
    fn a_new_view_moves_a_level_and_the_mesh_drawn_over_it_alike() {
        let view = |height_px| {
            let facts = ViewFacts::new(1.0, height_px).expect("a measured view");
            ViewProfile::of(facts, 1.0)
        };
        let levels = GeometryLodLevel::fixture();
        let band = |level: &GeometryLodLevel, height_px| level.band(view(height_px), false);
        let at = |height_px| levels.each_ref().map(|level| band(level, height_px));
        let (before, after) = (at(1080.0), at(2160.0));
        assert!(before != after, "the view moves the switch");
        let mut world = World::new();
        world.insert_resource(view(2160.0));
        let drawn = [0, 1].map(|index| {
            let over = world.spawn_empty().id();
            let mut mesh = world.spawn((levels[index].clone(), before[index].clone()));
            mesh.clone_components::<LodBand>(over);
            [mesh.id(), over]
        });
        world.run_system_once(adapt_bands).unwrap();
        for (level, (meshes, band)) in drawn.iter().zip(&after).enumerate() {
            for mesh in meshes {
                let held = world.get::<VisibilityRange>(*mesh);
                assert!(held == Some(band), "level {level}");
            }
        }
    }

    /// The tank this client drives draws its source from any distance, every other tank by distance,
    /// and the rule goes with the driving; a player relies on it ([`DrivenTank`]). Mutants: a bind
    /// that asks the distance alone, and a tank that is taken, handed over or given up with no new
    /// bands before the view next moves.
    #[test]
    fn the_driven_tank_draws_its_source_at_every_distance_and_no_other_does() {
        let mut app = App::new();
        app.add_plugins(plugin);
        let facts = ViewFacts::new(1.0, 1080.0).expect("a measured view");
        let view = ViewProfile::of(facts, 1.0);
        app.insert_resource(view);
        let [source, _] = GeometryLodLevel::fixture();
        let switch = source.chain().chain().switches(view)[0];
        let tanks = [(); 2].map(|()| app.world_mut().spawn_empty().id());
        for driven in [None, Some(0), Some(1), None] {
            for (index, &tank) in tanks.iter().enumerate() {
                let mut tank = app.world_mut().entity_mut(tank);
                if driven == Some(index) {
                    tank.insert(Controlled);
                } else {
                    tank.remove::<Controlled>();
                }
            }
            app.update();
            // A part whose scene lands while the tank is already driven, or not.
            for &tank in &tanks {
                app.world_mut().spawn((
                    GltfMeshName("part".to_owned()),
                    JoinedChain(Arc::clone(&source.chain)),
                    MeshMaterial3d::<StandardMaterial>::default(),
                    ChildOf(tank),
                ));
            }
            app.update();
            for (index, &tank) in tanks.iter().enumerate() {
                for part in children(app.world(), tank) {
                    for (distance, by_distance) in [(0.0, 0), (switch, 1), (switch * 100.0, 1)] {
                        let own = driven == Some(index);
                        assert_eq!(
                            drawn(app.world(), part, distance),
                            [if own { 0 } else { by_distance }],
                            "tank {index} at {distance} m, driven: {driven:?}"
                        );
                    }
                }
            }
        }
    }

    fn children(world: &World, of: Entity) -> Vec<Entity> {
        world.get::<Children>(of).expect("it has some").to_vec()
    }

    /// The levels of a bound `part` that draw `distance` metres from the eye.
    fn drawn(world: &World, part: Entity, distance: f32) -> Vec<usize> {
        let mut levels = children(world, part);
        levels.insert(0, part);
        levels.retain(|&level| {
            let band = world.get::<VisibilityRange>(level);
            band.expect("a band").is_visible_at_all(distance)
        });
        let level = |entity| world.get::<GeometryLodLevel>(entity);
        (levels.into_iter())
            .map(|entity| level(entity).expect("a level").level)
            .collect()
    }

    /// EVERY RUNG MESH RECORD SHIPS TANGENTS.
    ///
    /// A rung carries no glTF material, which is exactly the case `bevy_gltf` does not generate
    /// tangents for — and it renders under its SOURCE's material, which on this model is
    /// normal-mapped. bevy's PBR shader drops normal mapping, silently, on a mesh with no
    /// `ATTRIBUTE_TANGENT`, so an untangented rung would change the LIGHTING as well as the
    /// silhouette and the certified deviation is a claim about the silhouette alone.
    #[test]
    fn every_shipped_rung_record_carries_tangents() {
        for id in crate::kind::shipped_tanks() {
            rung_records_carry_tangents(id);
        }
    }

    fn rung_records_carry_tangents(id: &str) {
        let root = crate::assets::asset_root();
        let certificate = certificate::load(&root, id);
        let path = certificate::member_path(&root, id, certificate::TrioMember::View);
        let gltf::Gltf { document, .. } = gltf::Gltf::open(&path).expect("the view glb opens");
        let named: std::collections::HashMap<&str, gltf::Mesh> = document
            .meshes()
            .filter_map(|mesh| mesh.name().map(|name| (name, mesh)))
            .collect();
        for (key, chain) in &certificate.chains {
            for rung in &chain.rungs {
                let mesh = named
                    .get(rung.mesh.as_str())
                    .unwrap_or_else(|| panic!("{key}: the view glb holds no `{}`", rung.mesh));
                for primitive in mesh.primitives() {
                    assert!(
                        primitive.get(&gltf::Semantic::Tangents).is_some(),
                        "{key}: rung `{}` ships no TANGENT accessor — it renders under its \
                         source's normal-mapped material and would light flat",
                        rung.mesh,
                    );
                    assert!(
                        primitive.material().index().is_none(),
                        "{key}: rung `{}` carries a material of its own — a rung wears its \
                         source primitive's material at bind time",
                        rung.mesh,
                    );
                }
            }
        }
    }
}
