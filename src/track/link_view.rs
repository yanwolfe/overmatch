//! The TRACK-LINK RENDER LAYER: a tank's own shoe meshes, laid along its belts — shared by the
//! game's [`super::view`] and the sandbox's `track_sandbox::link_view` adapter.
//!
//! The authored shoes stand on the view's pitch-resampled belt stations, so overhang and
//! articulation are visible. Shared placement keeps the game and sandbox on the same meshes;
//! procedural `Cuboid` shoes would give them different answers.
//!
//! # Where the shoes come from
//!
//! A tank's sheet lists the shoes its track repeats (`track.shoes`), each a mesh node of its view
//! glb: material link `m` wears shoe `m mod n` of the `n` listed. The file is checked before it is
//! loaded ([`verify_shoes`]) and read once it has landed ([`TrackShoes::of`]); the kind's [`Look`]
//! holds the result, and a belt holds the look it was spawned from, so two kinds' belts never read
//! each other's shoes. A drawn tank view hides the bare shoes and the marker box
//! ([`hide_bare_shoes`]): beside the right sprocket a shoe would be drawn a second time, and the
//! material-free box white.
//!
//! # The shoes' LOOK is authored, not coded
//!
//! The listed shoes wear one glTF material, so a belt is one draw. On the shipped tanks it is a
//! tiling worn-steel set of MEASURED three maps (albedo, normal, and a packed metalness/roughness)
//! at MEASURED 512² each, with no `metallicFactor` authored so the glTF default of MEASURED 1.0
//! leaves the packed map in charge. The tiling is baked into the UV COORDINATES in the blend, and
//! that part is load-bearing: `bevy_gltf` 0.20.1 honours `KHR_texture_transform` only on
//! `base_color_texture` (bevy #15310), so a Blender Mapping node would tile the albedo and leave the
//! other two at DERIVED 1× (the transform is simply dropped, so those maps keep the authored UVs) —
//! visibly wrong, and awkward to diagnose. Scaling the UVs themselves keeps every map in step and
//! needs no extension at all. This module therefore reads a material and never builds one;
//! re-texturing the track is a blend edit plus a re-export.
//!
//! # Scale contract
//!
//! A shoe's vertices are placed as its mesh stores them, so a scale on its node or above it would be
//! lost: the bake refuses one (`L2.UNIT_SCALE`). Counterexample: a MEASURED 0.8079178 authored scale
//! left unapplied draws the shoe a DERIVED 23.8 % oversize.
//!
//! # The placement rule: anchor on the PINS, never on the link's origin
//!
//! A shoe mesh's own origin is an arbitrary geometric centre — nobody placed it meaningfully, and
//! its Y and Z carry no information at all. What IS meaningful is the link's internal geometry, so
//! the canonical frame is derived from the pin markers ([`canonical_frame`]), which stand at one
//! place in every listed shoe's mesh: one belt has one pin line, and so one frame. They are read
//! once, from the sim file ([`super::marker_model`]), whose nodes are the view file's own:
//!
//!   * ORIGIN — the pin midpoint in the radial/longitudinal axes. That is exactly the point the 2-D
//!     route describes: the route's radius is the PIN-LINE radius, so a link whose pin midpoint rides
//!     the route automatically puts its inner face on the wheel tread and hangs its outer face
//!     `pin_to_outer` below. Laterally the pin markers say NOTHING (a pin is a cylinder spanning the
//!     whole shoe; the artist drops the marker anywhere along the bore — the reason
//!     [`super::marker_model`] projects x out of the pitch), so the lateral datum comes from the one
//!     place that measures it: `RigGeom::link_center_x`, the shoe's own centre, which need not lie on
//!     the pin plane. Anchoring the shoe's centre there reproduces the authored overhang exactly.
//!   * AXES — longitudinal along `pin_start - pin_end`, lateral along model X, the third by cross
//!     product. A shoe authored lying along the belt gets the identity: its authored pose IS a
//!     valid on-track pose (outer face down, guide horn up), which is what makes the derivation
//!     checkable rather than merely plausible.
//!
//! Per frame each link spans two consecutive stations of the belt the view resampled at the link
//! pitch — the same stations the drawn line uses, and, everywhere it touches ground, the same
//! geometry the physics walks: the lower run's convex envelope, tangents and wrap arcs come from
//! [`super::route`]'s one shared builder for both. Articulation over a washboard and scrolling under
//! drive both fall out for free: the stations articulate, and the resample carries the belt phase.
//!
//! The return run deliberately differs: [`super::route::SagClip::EveryCircle`] clips the view's
//! drape against all circles, including its tangent sprocket and idler; the sim drape is unclipped.
//! Without clipping, drawn shoes sink tens of millimetres into end wheels under slack. Clipping
//! the sim adds unbudgeted millimetres of length: phantom strain slides a latched 20° hill hold.
//! The view absorbs that length as uniform strain (`wrap::station_params`); the sim cannot.
//!
//! # The frame table: one record per MATERIAL link
//!
//! [`BeltFrames`] record `m` is material link `m`'s span between drawn pin joints. The GPU
//! ([`super::belt_draw`]), prints and rung selector share it; links have no individual entities.
//! CPU readers share [`BeltFrames::pose`], computed only when the span changes.
//!
//! # The link↔station map ROTATES with the belt phase
//!
//! Joint slots shift material identity by one every pitch of travel (the wrap resamples at
//! `phase mod pitch`), so a FIXED record↔slot binding makes any per-link identity — damage, a
//! texture, a witness paint, a print's press — wander one link per pitch. [`BeltFrames::fit`]
//! rotates the mapping by the whole-pitch quotient ([`phase_decompose`]), so record `m` always
//! holds material link `m` and anything a shoe carries RIDES the belt.
//!
//! # The left track is a MIRROR, not a copy
//!
//! A shoe may be laterally asymmetric (its guide horns, its overhang), so translating the right
//! track across the hull reads visibly wrong. The obvious fix — a negative-X scale — is a
//! NEGATIVE-DETERMINANT transform: it reverses triangle winding, so every face is backwards to the
//! rasteriser (backface culling eats the shoe and lights the inside), and it flips the normals'
//! handedness. So the mirror is baked into a SECOND MESH ASSET instead ([`mirrored_mesh`]): positions
//! and normals negated in x, triangle winding reversed to compensate. Every placement is then a
//! proper rotation.
//!
//! # Distance LOD: ONE mesh per belt, its handle swapped PER BELT
//!
//! The shoes are the largest pool of repeated geometry a tank owns: a shoe for every link of two
//! belts, times the thirty tanks of a 15v15 frame. The lower-detail shoes are machine reductions of
//! the authored ones, cut by `scripts/tank/build.py` into the tank's own view glb as rung mesh
//! records and certified in its `<id>.lod.json`: same mesh-local frame, same material, same vertex
//! layout. A belt draws one integer RUNG, at which each shoe draws its own level of that number, or
//! its chain's last where the chain ends sooner ([`TrackShoes::rung_at`] holds the rule for chains
//! of unlike length and reach). So the rung a belt draws is a [`Mesh3d`] HANDLE — the rung's shoes
//! repeated along the belt ([`super::belt_draw::BeltMeshes`]) — and nothing else about the belt.
//!
//! A belt carries no [`bevy::camera::visibility::VisibilityRange`]. [`select_belt_rungs`] picks the
//! rung of a [`ShoeBelt`] and writes its mesh:
//!
//!   * PER BELT, not per shoe: one selection and one draw for all of a side's shoes.
//!   * From the declared view's distance to the belt's NEAREST SHOE ORIGIN, on this frame's table.
//!     Every other shoe stands further from that eye and so earns a coarser-or-equal rung of its
//!     own: the belt's rung is the finest any of its shoes has earned, and no shoe is ever reduced
//!     before its own certified distance. Same conservative direction as the `+ radius_m` slack
//!     inside `ViewProfile::switch_distance_m`.
//!   * On a TRANSITION only: the steady state is one scan of the belt's table and no write at all.
//!   * On the certificates' half-open `[start, end)` boundaries
//!     ([`crate::geometry_lod::Chain::level_at`]), derived from this frame's view profile.
//!
//! # What the belt selection COSTS
//!
//! One rung for a whole belt is the whole of the cost, and it is spent in a shell around every
//! switch: inside it the belt draws its nearest shoe's rung on shoes whose own distances have earned
//! a coarser one. The shell is as wide as the belt's EXTENT ALONG THE EYE RAY, and the excess RAMPS
//! across it, from nothing where the far shoe crosses to all but a shoe or two where the near one
//! does. The shells move with the view, their WIDTH does not, and the cost is ZERO wherever a belt is
//! more than its own extent past a switch. MEASURED 2026-08-19 on a shoe of 1,520 triangles with four
//! rungs, over 5..150 m and every camera azimuth at the commander field and 1440p, against a
//! selection per shoe: +5.0 % belt triangles.
//!
//! Selecting on the belt's ORIGIN instead would cost less (+0.3 %) and is not available: it draws
//! the near half of every belt coarser than its certified distance, which is the one thing the
//! ladder may not do.
//!
//! Sharing the material has one obligation the assets do not discharge: a track's material may be
//! NORMAL-MAPPED, and bevy's PBR shader drops normal mapping — silently — on a mesh with no
//! `ATTRIBUTE_TANGENT`. The reduced primitives carry no material of their own, which is exactly the
//! case `bevy_gltf` does NOT auto-generate tangents for, so [`lod_shoe_meshes`] builds them as the
//! shoe is read and refuses the file if it cannot. Otherwise a swap would change the LIGHTING as
//! well as the silhouette, and the certified deviations bound the silhouette alone.
//!
//! A mesh handle cannot differ per view (ADR-0035): both LOD ladders select for the declared
//! [`PlayerView`]. Counting cameras cannot determine whose view a rung serves.
//!
//! Whether a swap LOOKS like a swap is the one thing the geometric bound cannot answer;
//! [`crate::lod_showcase`] is the instrument for judging it by eye, and pins a belt's rung through
//! [`ShoeBelt::pin`] rather than writing a ladder of its own.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::asset::{AssetEventSystems, AssetPath};
use bevy::ecs::error::BevyError;
use bevy::gltf::{Gltf, GltfMesh, GltfNode, GltfPrimitive};
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldInstanceReady};

use crate::geometry_lod::{Chains, ResolvedChain};
use crate::kind::{Kind, Look};
use crate::spec::ShoeSpec;
use crate::view::{PlayerView, ViewError, ViewProfile};

use super::contact::forces::{material_link, phase_decompose};
use super::marker_model::LINK_BOX;
use super::side::{PerSide, Side};

/// Mounted once per binary by the game's `view_plugin` or the sandbox's `link_view` adapter.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(super::belt_draw::plugin);
    app.add_observer(hide_bare_shoes);
    // Select on this frame's poses: camera placement and `PhysicsSystems::Writeback` run in
    // `PostUpdate`. `GunnerCameraPlaced` writes its GlobalTransform after propagation, so order
    // after it too, as HUD reprojection does. Bevy's `CheckVisibility` also runs in `PostUpdate`.
    app.add_systems(
        PostUpdate,
        select_belt_rungs
            .in_set(ShoeRungSelected)
            // Before a view is declared and measured there is no selection, and a belt draws the
            // authored shoe it was spawned with. `view::plugin` refuses a composition that never
            // declares one; contradictions inside the selector are bugs.
            .run_if(any_with_component::<PlayerView>)
            .run_if(resource_exists::<ViewProfile>)
            // `geometry_lod::SourceDetailOnly` instruments retain the authored spawn mesh.
            .run_if(not(
                resource_exists::<crate::geometry_lod::SourceDetailOnly>,
            ))
            .after(TransformSystems::Propagate)
            .after(crate::camera::GunnerCameraPlaced)
            // Flush new rung meshes' Added events this frame or render skips the belt for a frame.
            .before(AssetEventSystems),
    );
}

// ---------------------------------------------------------------------------------------------
// The shoes
// ---------------------------------------------------------------------------------------------

/// The shoes one kind's belts repeat, read once off its view glb: material link `m` wears shoe
/// `m mod n` of the `n` its sheet lists. They share one material and, on each side, one frame.
///
/// A belt draws one integer RUNG. At rung `r` a shoe draws its own level `r`, or its chain's last
/// where the chain ends sooner; a shoe with no chain has its authored level alone.
pub(crate) struct TrackShoes {
    /// In list order, never empty. A shoe that comes round again shares its first entry's meshes.
    shoes: Vec<Shoe>,
    /// The one material the listed primitives wear; retexture by re-exporting the blend.
    material: Handle<StandardMaterial>,
    /// Per side: mesh space → the canonical pin frame.
    frame: PerSide<LinkFrame>,
}

/// One listed shoe.
#[derive(Clone)]
struct Shoe {
    /// The model's node that holds it.
    node: String,
    /// The authored shoe, then its chain's rungs: each the right shoe and its baked left mirror
    /// ([`mirrored_mesh`]).
    levels: Vec<PerSide<Handle<Mesh>>>,
    /// Its certified chain. `None`: it is drawn at source detail at every distance.
    chain: Option<Arc<ResolvedChain>>,
}

/// A distance at which the rung a belt draws changes, the eye backing away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RungSwitch {
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// The nearest shoe's distance from the eye, m.
    pub(crate) at_m: f32,
    /// The greatest certified deviation among the shoes that take a coarser level here, mm.
    pub(crate) deviation_mm: f32,
}

const LOADED: &str = "a loaded glb's meshes load with it";

impl TrackShoes {
    /// The shoes `kind`'s sheet lists, off its loaded view glb `glb`, whose scene is `scene`. The
    /// file's document has passed [`verify_shoes`]; what only its loaded meshes show is checked
    /// here, for a belt of the kind's link count.
    pub(crate) fn of(
        kind: &Kind,
        glb: &Gltf,
        scene: &WorldAsset,
        nodes: &Assets<GltfNode>,
        gltf_meshes: &Assets<GltfMesh>,
        chains: &Chains,
        meshes: &mut Assets<Mesh>,
    ) -> Self {
        let listed = &kind.sheet().track.shoes;
        let source = |shoe: &ShoeSpec| &shoe_primitive(glb, &shoe.node, nodes, gltf_meshes).mesh;
        let mut shoes: Vec<Shoe> = Vec::with_capacity(listed.len());
        for shoe in listed {
            let again = shoes.iter().find(|read| read.node == shoe.node).cloned();
            shoes.push(again.unwrap_or_else(|| Shoe::of(&shoe.node, source(shoe), chains, meshes)));
        }
        // A primitive names its glTF material alone; the scene holds the material Bevy made of it.
        let first = source(&listed[0]);
        let mut worn = (scene.world)
            .try_query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>()
            .expect("a view glb's scene draws meshes in its materials");
        let material = (worn.iter(&scene.world))
            .find(|(mesh, _)| mesh.0 == *first)
            .map(|(_, material)| material.0.clone())
            .expect("the scene draws its shoe nodes' primitives");
        // Pins cannot locate the shoe laterally. `RigGeom` measures its lateral bias from the box
        // and the pin plane; at unit scale that difference is already in mesh units.
        let gear = kind.running_gear().geometry();
        let pins = gear.model.pins;
        let shoes = Self {
            shoes,
            material,
            frame: frames(pins.start, pins.end, gear.shoe_center_offset()),
        };
        super::belt_draw::certify(&shoes, gear.link_count, meshes);
        shoes
    }

    /// Which track this is, for a cache two kinds share: the first shoe's authored mesh, an asset of
    /// the kind's own view glb.
    pub(crate) fn id(&self) -> AssetId<Mesh> {
        self.shoes[0].levels[0].get(Side::Right).id()
    }

    /// The view glb the shoes were read from, for a refusal; `None` for a fixture's.
    pub(crate) fn file(&self) -> Option<&AssetPath<'static>> {
        self.shoes[0].levels[0].get(Side::Right).path()
    }

    /// Which entry of the list material link `link` wears.
    pub(crate) fn worn_by(&self, link: usize) -> usize {
        link % self.shoes.len()
    }

    /// Whether the model's node `node` holds a listed shoe. To be asked of a node alone: Bevy names
    /// a mesh primitive after its mesh, and another part's mesh may bear a shoe's name.
    pub(crate) fn lists(&self, node: &str) -> bool {
        self.shoes.iter().any(|shoe| shoe.node == node)
    }

    /// How many rungs a belt has: the levels of the shoe that has the most.
    pub(crate) fn rungs(&self) -> usize {
        let levels = self.shoes.iter().map(|shoe| shoe.levels.len());
        levels.max().expect("a track lists at least one shoe")
    }

    /// The mesh each listed shoe draws at `rung` on `side`, in list order; rung 0 is the authored
    /// shoes. A rung past the last draws the last: a pin ([`ShoeBelt::pin`]) is the only source of
    /// one, and a pinned belt showing the coarsest shoes it has beats one showing none.
    pub(crate) fn rung_meshes(
        &self,
        rung: usize,
        side: Side,
    ) -> impl Iterator<Item = &Handle<Mesh>> {
        (self.shoes.iter()).map(move |shoe| shoe.levels[rung.min(shoe.last())].get(side))
    }

    /// The rung a belt draws whose nearest shoe is `distance_m` from the eye: the coarsest at which
    /// NO SHOE IS DRAWN COARSER THAN ITS OWN CHAIN ALLOWS THERE. That is the least own level among
    /// the shoes not yet at their last, and the last rung once all are: a shoe at its last level
    /// draws the same mesh at every coarser rung, so it holds the belt back from none.
    fn rung_at(&self, view: ViewProfile, distance_m: f32) -> usize {
        (self.shoes.iter())
            .map(|shoe| (shoe.level_at(view, distance_m), shoe.last()))
            .filter(|(own, last)| own < last)
            .map(|(own, _)| own)
            .min()
            .unwrap_or(self.rungs() - 1)
    }

    /// Every distance at which [`Self::rung_at`] changes under `view`, nearest first. A rung no
    /// distance selects is in none of them.
    pub(crate) fn switches(&self, view: ViewProfile) -> Vec<RungSwitch> {
        // The belt's rung can only change where some shoe's own level does.
        let mut distances: Vec<f32> = (self.shoes.iter())
            .filter_map(|shoe| shoe.chain.as_ref())
            .flat_map(|chain| chain.chain().switches(view))
            .collect();
        distances.sort_by(f32::total_cmp);
        let mut switches = Vec::new();
        let mut from = 0; // Nearer than every switch, each shoe is at its source.
        for at_m in distances {
            let to = self.rung_at(view, at_m);
            if to != from {
                let coarser = self
                    .shoes
                    .iter()
                    .filter_map(|shoe| shoe.deviation(from, to));
                switches.push(RungSwitch {
                    from,
                    to,
                    at_m,
                    deviation_mm: coarser.fold(0.0, f32::max),
                });
                from = to;
            }
        }
        switches
    }

    /// This side's mesh→canonical-frame correction, `Copy` so a consumer can capture it at bind and
    /// never touch the shoes again in its hot loop.
    pub(crate) fn frame(&self, side: Side) -> LinkFrame {
        *self.frame.get(side)
    }

    pub(crate) fn material(&self) -> &Handle<StandardMaterial> {
        &self.material
    }

    /// Fixture shoes, each its node's name and its levels (the authored one first), in `material`,
    /// with identity frames and no chains.
    #[cfg(test)]
    pub(crate) fn fixture(
        shoes: Vec<(&str, Vec<PerSide<Handle<Mesh>>>)>,
        material: Handle<StandardMaterial>,
    ) -> Self {
        let shoe = |(node, levels): (&str, _)| Shoe {
            node: node.to_owned(),
            levels,
            chain: None,
        };
        Self {
            shoes: shoes.into_iter().map(shoe).collect(),
            material,
            frame: PerSide::default(),
        }
    }
}

impl Shoe {
    /// The shoe on node `node`, whose authored mesh is `source`.
    fn of(node: &str, source: &Handle<Mesh>, chains: &Chains, meshes: &mut Assets<Mesh>) -> Self {
        let left = mirrored_mesh(meshes.get(source).expect(LOADED));
        let mut levels = vec![PerSide::new(meshes.add(left), source.clone())];
        // Joined by mesh asset, as every drawn part's chain is, so no name can put another part's
        // rungs on the belt.
        let chain = chains.of_mesh(source.id()).cloned();
        for (index, rung) in chain.iter().flat_map(|chain| chain.rungs()).enumerate() {
            let pair = lod_shoe_meshes(node, index + 1, meshes.get(rung).expect(LOADED));
            levels.push(pair.map(|shoe| meshes.add(shoe)));
        }
        Self {
            node: node.to_owned(),
            levels,
            chain,
        }
    }

    /// Its coarsest level.
    fn last(&self) -> usize {
        self.levels.len() - 1
    }

    /// The level its own chain allows at `distance_m`.
    fn level_at(&self, view: ViewProfile, distance_m: f32) -> usize {
        (self.chain.as_ref()).map_or(0, |chain| chain.chain().level_at(view, distance_m))
    }

    /// The certified deviation (mm) of the level it takes as the belt goes from rung `from` to the
    /// coarser `to`; `None` if it stays at its last.
    fn deviation(&self, from: usize, to: usize) -> Option<f32> {
        let level = to.min(self.last());
        let chain = self.chain.as_ref().filter(|_| level > from)?;
        Some(chain.chain().rungs[level - 1].deviation_mm)
    }
}

/// The correction that turns a shoe mesh's arbitrary origin into a frame you can place: a rotation
/// that maps MESH axes onto the canonical (lateral, inner, longitudinal) = (x, y, z) triple, and the
/// mesh-local point that becomes the frame's origin.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct LinkFrame {
    /// Mesh → canonical rotation (the inverse of the canonical basis expressed in mesh space).
    correction: Quat,
    /// The anchor in MESH-LOCAL coordinates: the pin midpoint radially and longitudinally, the
    /// shoe's own lateral centre laterally (the pins cannot answer laterally — see the module doc).
    origin: Vec3,
}

impl LinkFrame {
    /// A mesh-local point in the canonical frame: `x` lateral, `y` toward the inner face, `z`
    /// longitudinal, the origin on the pin line at the shoe's lateral centre.
    pub(crate) fn mesh_to_canonical(&self, point: Vec3) -> Vec3 {
        self.correction * (point - self.origin)
    }

    /// The canonical frame in mesh space: composed after a link's pose ([`BeltFrames::pose`]), it
    /// places the canonical frame where [`link_transform`] put the shoe.
    pub(crate) fn canonical_to_mesh(&self) -> bevy::math::Affine3A {
        bevy::math::Affine3A::from_rotation_translation(self.correction.inverse(), self.origin)
    }

    /// The mesh → canonical rotation as a matrix and the mesh-local anchor: what the belt's vertex
    /// shader reads to place a shoe vertex as [`Self::mesh_to_canonical`] does.
    pub(crate) fn correction_and_origin(&self) -> (Mat3, Vec3) {
        (Mat3::from_quat(self.correction), self.origin)
    }
}

/// One link's place on its belt: the two drawn pin joints it lies across, side-plane `(z, y)` in
/// the belt's frame. A link spans its joints rigidly — never stretched to the chord, never bent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinkSpan {
    a: Vec2,
    b: Vec2,
}

impl LinkSpan {
    /// Where a link lies before its first fit, a kilometre below its belt: read far away by the
    /// rung selector, never grounded by the prints (`stamper::SINK_LIMIT_M`), on no screen.
    const PARKED: Self = Self {
        a: Vec2::new(-0.5, -1000.0),
        b: Vec2::new(0.5, -1000.0),
    };

    /// The two joints, `[a, b]`.
    pub(crate) fn joints(self) -> [Vec2; 2] {
        [self.a, self.b]
    }
}

/// What [`BeltFrames::fit`] does with a link no station reaches this frame (a table that briefly
/// outruns its station list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stragglers {
    /// Leave it where it last lay.
    Keep,
    /// Park it below the belt ([`LinkSpan::PARKED`]), off every screen.
    Park,
}

/// ONE SIDE'S FRAME TABLE: where every material link of the belt lies this frame.
///
/// Record `m` is material link `m` for the belt's whole life ([`Self::fit`] rotates the
/// station↔record map with the phase), so a consumer keyed by `(belt, m)` follows one physical shoe.
/// Every reader takes poses from here: the GPU draw ([`super::belt_draw`]), the rung selector and
/// the prints. Change detection on this component is the upload trigger, so a write that changes no
/// record must not mark it.
///
/// Each record keeps its link's CPU pose beside its span, written only when the span is: a settled
/// belt costs its CPU readers no trigonometry, and a moving one costs one pose per changed link per
/// frame however many readers there are.
#[derive(Component, Clone, Debug)]
pub(crate) struct BeltFrames {
    /// This side's mesh → canonical-pin-frame correction.
    frame: LinkFrame,
    /// The shoe's own lateral centre in the belt's frame (`RigGeom::link_center_x`) — NOT the pin
    /// plane: a shoe need not be centred on its pins.
    lateral_x: f32,
    spans: Vec<LinkSpan>,
    /// `poses[m]` is [`link_transform`] of `spans[m]`: every span write goes through
    /// [`Self::lay`] or [`Self::resize`], which write the pose with it.
    poses: Vec<Affine3A>,
}

impl BeltFrames {
    /// A table of `count` links on `side`'s frame, every link parked until the first fit.
    pub(crate) fn new(frame: LinkFrame, lateral_x: f32, count: usize) -> Self {
        let mut frames = Self {
            frame,
            lateral_x,
            spans: Vec::new(),
            poses: Vec::new(),
        };
        frames.resize(count);
        frames
    }

    /// The material link count: one record per link.
    pub(crate) fn count(&self) -> usize {
        self.spans.len()
    }

    /// Material link `link`'s span.
    pub(crate) fn span(&self, link: usize) -> LinkSpan {
        self.spans[link]
    }

    /// The shoe's lateral centre in the belt's frame.
    pub(crate) fn lateral_x(&self) -> f32 {
        self.lateral_x
    }

    /// The mesh → canonical correction every link of this side shares.
    pub(crate) fn frame(&self) -> &LinkFrame {
        &self.frame
    }

    /// Material link `link`'s pose in the belt's frame: the shoe mesh's own transform, exactly as
    /// [`link_transform`] places it, computed when its span was written.
    pub(crate) fn pose(&self, link: usize) -> Affine3A {
        self.poses[link]
    }

    /// Grow or shrink the table to `count` links, a new link parked. The sandbox's live link
    /// count; the game's count is fixed for a belt's life.
    pub(crate) fn resize(&mut self, count: usize) {
        let parked = self.pose_of(LinkSpan::PARKED);
        self.spans.resize(count, LinkSpan::PARKED);
        self.poses.resize(count, parked);
    }

    fn pose_of(&self, span: LinkSpan) -> Affine3A {
        link_transform(&self.frame, self.lateral_x, span.a, span.b).compute_affine()
    }

    /// Lay link `link` across `span`, and its pose with it; whether the record changed.
    fn lay(&mut self, link: usize, span: LinkSpan) -> bool {
        if self.spans[link] == span {
            return false;
        }
        self.spans[link] = span;
        self.poses[link] = self.pose_of(span);
        true
    }

    /// Lay the table on this frame's drawn pin joints; whether any record changed.
    ///
    /// `stations` are side-plane `(z, y)` in loop order: link `i` spans stations `i` and `i+1`, the
    /// last wrapping to the first, so `count` stations carry exactly `count` links. Station `i` is
    /// worn by material link `(i − q) mod n`, `q` the whole-pitch quotient of `phase`
    /// ([`phase_decompose`]), so a link's identity rides the belt instead of wandering one link per
    /// pitch. A degenerate chord leaves its link where it lay; a link no station reaches is handled
    /// by `stragglers`.
    pub(crate) fn fit(
        &mut self,
        stations: &[Vec2],
        phase: f64,
        pitch: f32,
        stragglers: Stragglers,
    ) -> bool {
        let n = self.spans.len();
        if n == 0 {
            return false;
        }
        let q = phase_decompose(phase, pitch).0;
        let link = |i: usize| material_link(i, q, n);
        let count = stations.len();
        let m = if count < 3 { 0 } else { count.min(n) };
        let mut changed = false;
        for i in 0..m {
            let (a, b) = (stations[i], stations[(i + 1) % count]);
            if a.distance_squared(b) < 1e-8 {
                continue;
            }
            changed |= self.lay(link(i), LinkSpan { a, b });
        }
        // The rotation is a bijection over `0..n`, so the links with no station this frame are
        // exactly the images of `m..n`.
        if stragglers == Stragglers::Park {
            for i in m..n {
                changed |= self.lay(link(i), LinkSpan::PARKED);
            }
        }
        changed
    }

    /// The bounds of every shoe in the belt's frame, each grown by `reach` — the farthest any
    /// vertex of any rung stands from the canonical origin. A vertex lies at its link's anchor
    /// plus a rotation of its canonical offset, so `anchor ± reach` holds it on every axis.
    pub(crate) fn bounds(&self, reach: f32) -> (Vec3, Vec3) {
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for span in &self.spans {
            let mid = (span.a + span.b) * 0.5;
            let anchor = Vec3::new(self.lateral_x, mid.y, mid.x);
            low = low.min(anchor);
            high = high.max(anchor);
        }
        (low - Vec3::splat(reach), high + Vec3::splat(reach))
    }
}

/// ONE SIDE'S BELT: the entity that draws every shoe on that side, and the rung they all draw.
///
/// The unit of LOD selection ([`select_belt_rungs`]), of drawing and of lifetime: a despawn of the
/// belt takes its table with it and gives its block of the shared GPU table back
/// ([`super::belt_draw::BeltDraw`]). Spawned by [`spawn_belt`] and posed nowhere: it sits at
/// identity in the frame its parent works in, so its table's poses are in that frame. The rung it
/// draws is its `Mesh3d` and nothing else.
#[derive(Component)]
pub(crate) struct ShoeBelt {
    /// The look of the tank it hangs from: whose shoes it repeats.
    look: Look,
    /// Which side's meshes this belt wears — the left ones are the right's genuine mirrors.
    side: Side,
    /// A dev instrument's override ([`crate::lod_showcase`]) — the rung this belt draws at every
    /// distance. `None` on every production belt; nothing else writes it.
    pin: Option<usize>,
}

impl ShoeBelt {
    /// Pin this belt to one rung whatever distance it is at — [`crate::lod_showcase`]'s clamp, and
    /// the one thing in the tree that overrides the selection.
    pub(crate) fn pin(&mut self, rung: usize) {
        self.pin = Some(rung);
    }

    /// Which side's shoes hang from this belt.
    pub(crate) fn side(&self) -> Side {
        self.side
    }

    /// The shoes this belt repeats.
    pub(crate) fn shoes(&self) -> &TrackShoes {
        self.look.shoes()
    }
}

/// The scene document of the view glb at asset path `path`, read from its JSON chunk alone: a
/// glTF 2.0 binary is a 12-byte header (`glTF`, version, length) and then its chunks, the JSON
/// chunk first (glTF 2.0, "GLB File Format Specification"). The binary chunk, the bulk of a view
/// glb, is neither read nor copied here; the asset server loads it for the view.
pub(crate) fn view_document(path: &str) -> gltf::Document {
    use std::io::Read;
    fn refuse(path: &str, why: impl std::fmt::Display) -> ! {
        panic!(
            "{path}: {why}; export the view as a glTF 2.0 binary (an LFS pointer needs \
             `git lfs pull`)"
        )
    }
    let resolved = crate::assets::asset_root().join(path);
    let mut file = std::fs::File::open(&resolved).unwrap_or_else(|error| {
        refuse(
            path,
            format_args!("cannot open {}: {error}", resolved.display()),
        )
    });
    let mut header = [0u8; 20];
    file.read_exact(&mut header)
        .unwrap_or_else(|error| refuse(path, format_args!("no complete GLB header: {error}")));
    let word = |at: usize| {
        u32::from_le_bytes(
            header[at..at + 4]
                .try_into()
                .expect("a four-byte slice of the header"),
        )
    };
    if &header[0..4] != b"glTF" || word(4) != 2 || &header[16..20] != b"JSON" {
        refuse(path, "not a glTF 2.0 binary whose first chunk is its JSON");
    }
    let length = usize::try_from(word(12)).expect("a u32 chunk length fits a 64-bit usize");
    let mut json = vec![0; length];
    file.read_exact(&mut json)
        .unwrap_or_else(|error| refuse(path, format_args!("a truncated JSON chunk: {error}")));
    let root = gltf::json::Root::from_slice(&json).unwrap_or_else(|error| refuse(path, error));
    gltf::Document::from_json(root).unwrap_or_else(|error| refuse(path, error))
}

/// Refuse the view file at asset path `path` whose nodes for `shoes`, the sheet's list, cannot be
/// one belt: each must draw one triangle-list primitive, and they become one mesh in one draw, so
/// they must wear one material and carry one set of vertex attributes. What the sim file shows of
/// the same nodes (their pins, places and scale) is checked there ([`super::marker_model`], the
/// bake), and what only a loaded mesh shows by [`TrackShoes::of`].
pub(crate) fn verify_shoes(document: &gltf::Document, path: &str, shoes: &[ShoeSpec]) {
    let scene = (document.scenes().next())
        .unwrap_or_else(|| panic!("{path}: scene 0 is missing; export an active scene"));
    let mut drawn = HashMap::new();
    let mut stack: Vec<_> = scene.nodes().collect();
    while let Some(node) = stack.pop() {
        if let (Some(name), Some(mesh)) = (node.name(), node.mesh()) {
            drawn.insert(name, mesh);
        }
        stack.extend(node.children());
    }
    let mut first: Option<(usize, Vec<String>)> = None;
    for (index, shoe) in shoes.iter().enumerate() {
        let node = shoe.node.as_str();
        let refuse =
            |why: String| -> ! { panic!("{path}: track.shoes[{index}].node `{node}` {why}") };
        let mesh = (drawn.get(node))
            .unwrap_or_else(|| refuse("draws no mesh in scene 0; export the shoe on it".into()));
        let primitives: Vec<_> = mesh.primitives().collect();
        let [primitive] = primitives.as_slice() else {
            let count = primitives.len();
            refuse(format!(
                "holds {count} primitives, and a belt repeats one; join its geometry under one \
                 material"
            ))
        };
        if primitive.mode() != gltf::mesh::Mode::Triangles {
            refuse("is no triangle list; triangulate it before export".into());
        }
        let Some(material) = primitive.material().index() else {
            refuse("has no material; assign the track's".into())
        };
        let mut attributes: Vec<String> = (primitive.attributes())
            .map(|(semantic, _)| semantic.to_string())
            .collect();
        attributes.sort();
        let (shared, carried) = first.get_or_insert_with(|| (material, attributes.clone()));
        if material != *shared {
            refuse(format!(
                "wears glTF material {material}, and track.shoes[0] material {shared}; a belt is one \
                 draw, so assign every listed shoe the same material"
            ));
        }
        if attributes != *carried {
            refuse(format!(
                "carries the vertex attributes {attributes:?}, and track.shoes[0] {carried:?}; a belt \
                 is one mesh, so export every listed shoe with the same ones"
            ));
        }
    }
}

/// Hide the bare shoes and the marker box of a root that shows a tank, in the flush its scene lands
/// in, a hot reload's included, so that no frame draws them: the warm-up has no specimen of them in
/// the player's view as the glb dresses them, and relies on none being drawn. Both kinds are named,
/// rather than the box left to a shoe's visibility.
fn hide_bare_shoes(
    landed: On<WorldInstanceReady>,
    looks: Query<&Look>,
    children: Query<&Children>,
    // Nodes alone: a mesh primitive bears its mesh's name ([`TrackShoes::lists`]).
    nodes: Query<&Name, Without<Mesh3d>>,
    mut commands: Commands,
) {
    let Ok(look) = looks.get(landed.entity) else {
        return; // A round or a prop: it shows no tank.
    };
    for node in children.iter_descendants(landed.entity) {
        let bare = (nodes.get(node))
            .is_ok_and(|name| look.shoes().lists(name) || name.as_str() == LINK_BOX);
        if bare {
            commands.entity(node).insert(Visibility::Hidden);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The canonical frame
// ---------------------------------------------------------------------------------------------

/// Reflection across the hull's lateral mid-plane — the ONE operation the left track differs by.
fn mirror(v: Vec3) -> Vec3 {
    Vec3::new(-v.x, v.y, v.z)
}

/// Both sides' frames from the shoes' shared markers. `shoe_offset` is the shoe centre's outboard
/// bias from the pin plane, in metres (a shoe is unit-scaled, so mesh units ARE metres).
///
/// The left frame is built from MIRRORED markers rather than by negating something afterwards: run
/// the identical construction on the mirrored shoe and the result is the exact conjugate
/// `M·R·M` of the right one, which is what makes the two tracks true mirror images of each other.
fn frames(pin_start: Vec3, pin_end: Vec3, shoe_offset: f32) -> PerSide<LinkFrame> {
    PerSide::new(
        canonical_frame(mirror(pin_start), mirror(pin_end), -shoe_offset),
        canonical_frame(pin_start, pin_end, shoe_offset),
    )
}

/// The canonical link frame of one side: mesh axes → (lateral, inner, longitudinal) = (x, y, z),
/// with the origin on the pin line.
///
/// The axis triple is built so that it is RIGHT-HANDED by construction (`lat × inner = long`), which
/// is what keeps the resulting instance transform a proper rotation. The longitudinal sense is
/// `pin_start - pin_end`: a shoe whose pins run along its mesh's +z gets the identity, so its
/// authored pose is already a legal on-track pose (outer face `-y` down, guide horn `+y` up).
fn canonical_frame(pin_start: Vec3, pin_end: Vec3, shoe_offset: f32) -> LinkFrame {
    let long = (pin_start - pin_end)
        .try_normalize()
        .expect("`marker_model` refuses pins without a finite positive span");
    // Model X, orthogonalised against the pin axis: markers placed by hand are never exactly
    // perpendicular to it, and an un-orthogonalised basis is not a rotation.
    let lat = (Vec3::X - long * Vec3::X.dot(long)).try_normalize().expect(
        "the pins' span has a positive side-plane part, so it cannot be parallel to model X",
    );
    let inner = long.cross(lat);
    let basis = Mat3::from_cols(lat, inner, long);
    let pin_mid = (pin_start + pin_end) * 0.5;
    LinkFrame {
        correction: Quat::from_mat3(&basis).inverse(),
        // Radially and longitudinally the pin midpoint IS the anchor (the route is the pin line).
        // Laterally it is not an anchor at all — the marker's x is an arbitrary point along the pin
        // bore — so the shoe's own measured centre takes over.
        origin: pin_mid + Vec3::X * shoe_offset,
    }
}

/// Hull-local transform of one link spanning side-plane stations `a -> b`.
///
/// `a`/`b` are side-plane `(z, y)` — the belt line's own coordinates — and `lateral_x` is the shoe
/// centre's hull-local `x` on this side. The rotation is the route's own tangent angle
/// (`from_rotation_x(-atan2)` maps local `+z` onto the chord) composed with the frame's correction,
/// so the whole "where is this mesh's nose" question is answered once at build time and never in the
/// hot loop.
///
/// The belt's vertex shader (`shaders/track_belt.wesl`, `link_position`) evaluates the same
/// placement per vertex from the same span: `swing(correction · (p − origin)) + anchor`, the swing
/// built from the normalised chord rather than an angle. The two agree to float rounding, and
/// `the_shader_placement_is_the_cpu_placement` holds them together.
fn link_transform(frame: &LinkFrame, lateral_x: f32, a: Vec2, b: Vec2) -> Transform {
    let chord = b - a;
    let rotation = Quat::from_rotation_x(-chord.y.atan2(chord.x)) * frame.correction;
    let mid = (a + b) * 0.5;
    let anchor = Vec3::new(lateral_x, mid.y, mid.x);
    Transform {
        // The anchor is where the frame's ORIGIN must land, and the mesh carries that origin
        // unscaled before rotation — so the pose's translation backs it out.
        translation: anchor - rotation * frame.origin,
        rotation,
        scale: Vec3::ONE,
    }
}

/// The genuine mirror of a mesh across x: positions and normals negated, triangle winding reversed.
///
/// Both halves are load-bearing. Negating x alone leaves every triangle wound backwards (a
/// reflection reverses orientation), so backface culling would eat the shoe and lighting would read
/// from the inside; reversing the winding alone would mirror nothing. Doing it in the ASSET is what
/// keeps every placement positive-determinant — a `Vec3::new(-1, 1, 1)` scale in a link's pose
/// would push exactly this winding flip into the renderer, where it cannot be fixed.
fn mirrored_mesh(source: &Mesh) -> Mesh {
    assert_eq!(
        source.primitive_topology(),
        PrimitiveTopology::TriangleList,
        "track links: the shoe mesh must be a triangle list to be mirrored; re-export it \
         triangulated"
    );
    let mut mesh = source.clone();
    for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
        if let Some(VertexAttributeValues::Float32x3(values)) = mesh.attribute_mut(attribute) {
            for v in values.iter_mut() {
                v[0] = -v[0];
            }
        }
    }
    // Tangents are authored or supplied by the loader / `lod_shoe_meshes`. Reflection
    // `M = diag(-1, 1, 1)` preserves UVs, so `T = dP/du` becomes `T' = M T`.
    // For `B = (N × T) w`, `M a × M b = −M (a × b)` implies `w' = −w` to get `B' = M B`.
    // Missing that sign lights left-track normal-map details from the opposite side.
    if let Some(VertexAttributeValues::Float32x4(values)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_TANGENT)
    {
        for v in values.iter_mut() {
            v[0] = -v[0];
            v[3] = -v[3];
        }
    }
    match mesh.indices_mut() {
        Some(Indices::U16(indices)) => {
            for tri in indices.as_chunks_mut::<3>().0 {
                tri.swap(1, 2);
            }
        }
        Some(Indices::U32(indices)) => {
            for tri in indices.as_chunks_mut::<3>().0 {
                tri.swap(1, 2);
            }
        }
        // An un-indexed soup: give it the index buffer that reverses each triangle in place, which
        // is the same reversal without touching (and re-permuting) every vertex attribute.
        None => {
            let count = mesh.count_vertices() as u32;
            mesh.insert_indices(Indices::U32(
                (0..count)
                    .map(|i| i / 3 * 3 + [0, 2, 1][(i % 3) as usize])
                    .collect(),
            ));
        }
    }
    mesh
}

/// The one primitive of the shoe on node `node` of the loaded view glb `glb`.
fn shoe_primitive<'a>(
    glb: &Gltf,
    node: &str,
    nodes: &Assets<GltfNode>,
    gltf_meshes: &'a Assets<GltfMesh>,
) -> &'a GltfPrimitive {
    glb.named_nodes
        .get(node)
        .and_then(|node| nodes.get(node)?.mesh.as_ref())
        .and_then(|mesh| gltf_meshes.get(mesh)?.primitives.first())
        .expect("`verify_shoes` refuses a view glb whose shoe node draws no primitive")
}

/// Reduction `rung` of the shoe on node `node`, as `[left, right]`, both with tangents.
///
/// `scripts/lod/generate.py` bakes mikktspace tangents; shipped-byte tests guard that contract.
/// For an export without them, generate before mirroring: `bevy_gltf` 0.20.1 only generates when
/// the primitive's own material `needs_tangents` (normal or clearcoat-normal texture), whereas
/// these bare reductions use glTF's default material. The bound shoe wears the track's material,
/// normal map included, which Bevy PBR reads only under `VERTEX_TANGENTS`: without tangents,
/// normal-map lighting is silently lost; geometry is unchanged.
///
/// Generate once on the authored shoe; [`mirrored_mesh`] reflects analytically (`T' = M T`,
/// `w' = −w`). Generating again after reflection would cost twice and ask mikktspace to rederive
/// handedness instead of testing that identity per vertex. Existing authored tangents are kept.
fn lod_shoe_meshes(node: &str, rung: usize, source: &Mesh) -> PerSide<Mesh> {
    let mut right = source.clone();
    if !right.contains_attribute(Mesh::ATTRIBUTE_TANGENT) {
        right.generate_tangents().unwrap_or_else(|err| {
            panic!(
                "track links: rung {rung} of shoe `{node}` cannot be given tangents ({err}), and a \
                 normal-mapped track would light it flat; rebuild the rung with UVs, normals and an \
                 indexed triangle list"
            )
        });
    }
    let left = mirrored_mesh(&right);
    PerSide::new(left, right)
}

// ---------------------------------------------------------------------------------------------
// The belt
// ---------------------------------------------------------------------------------------------

/// Where the belt writes its rung mesh handle, in `PostUpdate`: anything that copies a belt's
/// handle for the same frame (the x-ray's mask copies) orders after it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ShoeRungSelected;

/// Spawn one side's BELT of `look`'s shoes under `parent` (a hull-local frame in both consumers):
/// its table, and the GPU draw that reads it (`draw`, [`super::belt_draw::BeltAssets::draw`]), at
/// rung 0.
pub(crate) fn spawn_belt(
    commands: &mut Commands,
    look: &Look,
    side: Side,
    parent: Entity,
    frames: BeltFrames,
    draw: impl Bundle,
) -> Entity {
    commands
        .spawn((
            ShoeBelt {
                look: look.share(),
                side,
                pin: None,
            },
            frames,
            draw,
            // IDENTITY: the table's poses are in the frame `parent` already works in, so the belt
            // must add nothing to it.
            Transform::IDENTITY,
            Visibility::default(),
            ChildOf(parent),
        ))
        .id()
}

/// Select from the declared [`PlayerView`]'s eye to the nearest shoe mesh origin, transformed
/// by this frame's belt `GlobalTransform`. The whole belt draws that rung conservatively: every
/// other shoe earns a coarser-or-equal rung. Parked, unfitted links read a kilometre away.
///
/// ADR-0035 permits one mesh handle per belt for all views. As with `view::track_view_facts`,
/// resolve the declaration, never the nearest of all cameras: a mirror, spotter or texture pass
/// must not retune player LOD. [`plugin`] gates on a view existing, so a declaration
/// that fails to resolve here is a contradiction reported as [`ViewError`], never a silent hold.
///
/// Steady state scans once per belt and writes nothing. Look up by count as well as rung for the
/// sandbox's live count knob; [`super::belt_draw::BeltMeshes::rung_or_build`] builds a new
/// count/rung combination on its first selected frame.
fn select_belt_rungs(
    view: Res<ViewProfile>,
    mut cache: ResMut<super::belt_draw::BeltMeshes>,
    mut assets: ResMut<Assets<Mesh>>,
    views: Query<&GlobalTransform, With<PlayerView>>,
    mut belts: Query<(&ShoeBelt, &BeltFrames, &GlobalTransform, &mut Mesh3d)>,
) -> Result<(), BevyError> {
    // `PlayerView` requires its camera and pose: count declarations exactly as
    // `view::track_view_facts` does, so neither reader can resolve what the other refuses.
    let Ok(eye) = views.single() else {
        return Err(ViewError::resolving(views.iter().count()).into());
    };
    let eye = eye.translation();
    for (belt, frames, at, mut mesh) in &mut belts {
        let wanted = match belt.pin {
            Some(rung) => rung,
            None => {
                // An empty table has no nearest shoe or selection to write.
                if frames.count() == 0 {
                    continue;
                }
                // Squared throughout, one square root per belt: the comparison is monotone in it.
                let mut nearest_sq = f32::INFINITY;
                for link in 0..frames.count() {
                    let origin = at.transform_point(frames.pose(link).translation.into());
                    let distance = eye.distance_squared(origin);
                    assert!(
                        distance.is_finite(),
                        "admitted shoe frames and the declared eye fit finite belt-selection distances"
                    );
                    nearest_sq = nearest_sq.min(distance);
                }
                belt.shoes().rung_at(*view, nearest_sq.sqrt())
            }
        };
        let handle =
            cache.rung_or_build(frames.count(), wanted, belt.side, belt.shoes(), &mut assets);
        mesh.set_if_neq(Mesh3d(handle));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::geometry_lod::certificate::{self, Chain};

    /// Every bare shoe and the marker box are hidden by the end of the frame their scene lands in. The
    /// warm-up relies on it, with no specimen of them: drawn for one frame, each would build its
    /// pipelines as the player's own tank arrives in the match. A part whose MESH bears a shoe's name
    /// stays drawn, as does everything under a root that shows no tank.
    #[test]
    fn the_bare_shoes_are_hidden_in_the_frame_their_scene_lands() {
        use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldSerializationPlugin};
        let landed = |look: Option<Look>| {
            let mut app = App::new();
            app.add_plugins((
                TaskPoolPlugin::default(),
                AssetPlugin::default(),
                WorldSerializationPlugin,
            ))
            .init_asset::<Mesh>()
            .register_type::<Mesh3d>()
            .add_observer(hide_bare_shoes);
            let mut scene = World::new();
            let plain = (scene.spawn((Name::new("Plain"), Visibility::Inherited))).id();
            scene.spawn((Name::new(LINK_BOX), Visibility::Inherited, ChildOf(plain)));
            scene.spawn((Name::new("Horned"), Visibility::Inherited));
            let hull = (scene.spawn((Name::new("Hull"), Visibility::Inherited))).id();
            scene.spawn((
                Name::new("Horned"),
                Mesh3d(Handle::default()),
                Visibility::Inherited,
                ChildOf(hull),
            ));
            let scene = app
                .world_mut()
                .resource_mut::<Assets<WorldAsset>>()
                .add(WorldAsset::new(scene));
            let mut root = app.world_mut().spawn(WorldAssetRoot(scene));
            if let Some(look) = look {
                root.insert(look);
            }
            let mut nodes = (app.world_mut()).query::<(&Name, Has<Mesh3d>, &Visibility)>();
            let landed = (0..8).find_map(|_| {
                app.update();
                let hidden: Vec<_> = (nodes.iter(app.world()))
                    .map(|(name, mesh, &seen)| (name.to_string(), mesh, seen == Visibility::Hidden))
                    .collect();
                (!hidden.is_empty()).then_some(hidden)
            });
            let mut landed = landed.expect("the scene lands within a few frames");
            landed.sort();
            landed
        };
        let shoes = ["Plain", "Horned"].map(|node| (node, vec![PerSide::default()]));
        let shoes = TrackShoes::fixture(shoes.into(), Handle::default());
        let expected = |tank: bool| {
            [
                ("Horned", false, tank),
                ("Horned", true, false),
                ("Hull", false, false),
                (LINK_BOX, false, tank),
                ("Plain", false, tank),
            ]
            .map(|(name, mesh, hidden)| (name.to_owned(), mesh, hidden))
        };
        let look = Look::fixture(Handle::default(), shoes);
        assert_eq!(landed(Some(look)), expected(true));
        assert_eq!(landed(None), expected(false));
    }

    /// The loading screen relies on it to refuse, naming the file, the field and the node, a view
    /// file whose listed shoes cannot be one mesh in one draw: found in the draw, each would be a torn
    /// or a wrongly lit track. A shoe that comes round again is one shoe, listed twice.
    #[test]
    fn the_view_file_gate_names_the_shoe_it_refuses() {
        let shoe = |node: &str| ShoeSpec {
            node: node.into(),
            pin_start: format!("{node}_Start"),
            pin_end: format!("{node}_End"),
        };
        let listed = ["Plain", "Horned", "Plain"].map(shoe);
        let primitive = serde_json::json!({
            "attributes": {"POSITION": 0, "NORMAL": 0}, "material": 1
        });
        let sound = serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [
                {"name": "Hull", "children": [1, 2]},
                {"name": "Plain", "mesh": 0},
                {"name": "Horned", "mesh": 1}
            ],
            "buffers": [{"byteLength": 36, "uri": "fixture.bin"}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]}],
            "materials": [{}, {}],
            "meshes": [{"primitives": [primitive.clone()]}, {"primitives": [primitive.clone()]}]
        });
        let verify = |json: &serde_json::Value| {
            let gltf = gltf::Gltf::from_slice(&serde_json::to_vec(json).unwrap()).unwrap();
            std::panic::catch_unwind(|| verify_shoes(&gltf.document, "fixture.glb", &listed))
                .map_err(|refusal| *refusal.downcast::<String>().expect("a formatted refusal"))
        };
        assert_eq!(verify(&sound), Ok(()));

        type Break = fn(&mut serde_json::Value);
        let breaks: [(&str, Break); 6] = [
            ("draws no mesh", |json| {
                json["nodes"][2]["name"] = "Other".into()
            }),
            ("2 primitives", |json| {
                let primitives = json["meshes"][1]["primitives"].as_array_mut().unwrap();
                primitives.push(primitives[0].clone());
            }),
            ("no triangle list", |json| {
                json["meshes"][1]["primitives"][0]["mode"] = 1.into();
            }),
            ("no material", |json| {
                let primitive = json["meshes"][1]["primitives"][0].as_object_mut();
                primitive.unwrap().remove("material");
            }),
            ("glTF material 0", |json| {
                json["meshes"][1]["primitives"][0]["material"] = 0.into();
            }),
            ("vertex attributes", |json| {
                json["meshes"][1]["primitives"][0]["attributes"]["TANGENT"] = 0.into();
            }),
        ];
        for (why, spoil) in breaks {
            let mut broken = sound.clone();
            spoil(&mut broken);
            let refusal = verify(&broken).expect_err(why);
            assert!(
                refusal.starts_with("fixture.glb: track.shoes[1].node `Horned` ")
                    && refusal.contains(why),
                "{why}: {refusal}"
            );
        }
    }

    /// FIXTURE: an asymmetric shoe, its pin markers in mesh-local metres and its bias
    /// `link_center_x - plane_x`. Its centre lies well off the pin plane, so a placement that takes
    /// one for the other fails.
    const PIN_START: Vec3 = Vec3::new(0.017_796_993, -0.026_107_691, 0.058_478_355);
    const PIN_END: Vec3 = Vec3::new(0.018_031_836, -0.026_122_428, -0.071_948_05);
    const SHOE_OUTBOARD: f32 = 0.016_85;
    /// FIXTURE: its `link_center_x`, the lateral datum a right-side shoe is anchored on.
    const LATERAL_X: f32 = 1.548;

    fn fixture_frames() -> PerSide<LinkFrame> {
        frames(PIN_START, PIN_END, SHOE_OUTBOARD)
    }

    /// FIXTURE: the chain of a shoe reaching `radius_m` from its origin, reduced once for each of
    /// `deviations_mm`.
    fn chain(radius_m: f32, deviations_mm: &[f32]) -> Chain {
        let rung = |&deviation_mm: &f32| certificate::Rung {
            mesh: String::new(),
            deviation_mm,
        };
        Chain {
            radius_m,
            rungs: deviations_mm.iter().map(rung).collect(),
        }
    }

    /// Shoes reduced by `chains`, one distinct empty mesh per shoe, side and level: only which handle
    /// a belt wears is under test.
    fn fixture_shoes(assets: &mut Assets<Mesh>, chains: Vec<Option<Chain>>) -> TrackShoes {
        let mut fresh = || {
            assets.add(Mesh::new(
                PrimitiveTopology::TriangleList,
                bevy::asset::RenderAssetUsages::default(),
            ))
        };
        let shoe = |chain: Option<Chain>| {
            let levels = 1 + chain.as_ref().map_or(0, |chain| chain.rungs.len());
            Shoe {
                node: String::new(),
                levels: (0..levels)
                    .map(|_| PerSide::new(fresh(), fresh()))
                    .collect(),
                chain: chain.map(|chain| Arc::new(ResolvedChain::fixture("", chain))),
            }
        };
        TrackShoes {
            shoes: chains.into_iter().map(shoe).collect(),
            material: Handle::default(),
            frame: fixture_frames(),
        }
    }

    /// The look of a tank of one shoe, reduced more than once.
    fn fixture_look(assets: &mut Assets<Mesh>) -> Look {
        let chain = chain(0.3, &[3.0, 9.0, 27.0]);
        Look::fixture(Handle::default(), fixture_shoes(assets, vec![Some(chain)]))
    }

    /// The look of a tank of one shoe, reduced once, to `deviation_mm`.
    fn one_switch_look(assets: &mut Assets<Mesh>, deviation_mm: f32) -> Look {
        let chain = chain(0.3, &[deviation_mm]);
        Look::fixture(Handle::default(), fixture_shoes(assets, vec![Some(chain)]))
    }

    /// Where each of the rungs of `look`'s belts takes over in the corpus view, nearest first.
    fn switches(look: &Look) -> Vec<f32> {
        let switches = look.shoes().switches(ViewProfile::corpus());
        switches.iter().map(|switch| switch.at_m).collect()
    }

    /// NO SHOE IS DRAWN COARSER THAN ITS OWN CHAIN ALLOWS, at any distance, and a belt is never finer
    /// than that takes; the switches the showcase stages are where the drawn rung changes, all of
    /// them. The fixtures cross: chains of unlike length, radius and spacing, one shoe finished long
    /// before the next has begun, and shoes with no chain. Mutants: the rung of the first shoe's
    /// chain, or of the longest, which reduces the others early; a shoe at its last level, or with no
    /// chain, holding the belt at the source; a switch to a rung no distance selects.
    #[test]
    fn no_shoe_is_drawn_coarser_than_its_own_chain_allows() {
        let view = ViewProfile::corpus();
        let short = || Some(chain(0.2, &[4.0, 40.0]));
        let long = || Some(chain(0.6, &[2.0, 10.0, 90.0, 200.0]));
        let late = || Some(chain(0.3, &[60.0]));
        let lists: [Vec<Option<Chain>>; 6] = [
            vec![None],
            vec![short(), long()],
            vec![long(), short(), short()],
            vec![late(), short()],
            vec![long(), late(), None],
            vec![None, short()],
        ];
        for (list, chains) in lists.into_iter().enumerate() {
            let mut assets = Assets::<Mesh>::default();
            let shoes = fixture_shoes(&mut assets, chains.clone());
            // The level of its own a shoe is drawn at when the belt draws `rung`.
            let drawn = |rung: usize| -> Vec<usize> {
                (shoes.rung_meshes(rung, Side::Left).zip(&shoes.shoes))
                    .map(|(mesh, shoe)| {
                        let is_it = |level: &PerSide<Handle<Mesh>>| level.get(Side::Left) == mesh;
                        shoe.levels.iter().position(is_it).expect("one of its own")
                    })
                    .collect()
            };
            let mut distances = vec![0.0, 1.0e6];
            for at_m in (chains.iter().flatten()).flat_map(|chain| chain.switches(view)) {
                distances.extend([at_m - 0.01, at_m, at_m + 0.01]);
            }
            distances.sort_by(f32::total_cmp);

            let switches = shoes.switches(view);
            let joined = switches.windows(2).all(|pair| pair[0].to == pair[1].from);
            assert!(joined, "list {list}: {switches:?}");
            for distance in distances {
                let allowed: Vec<usize> = (shoes.shoes.iter())
                    .map(|shoe| shoe.level_at(view, distance))
                    .collect();
                let within = |rung: &usize| {
                    let drawn = drawn(*rung);
                    drawn.iter().zip(&allowed).all(|(drawn, own)| drawn <= own)
                };
                let coarsest = (0..shoes.rungs()).rev().find(within);
                let rung = shoes.rung_at(view, distance);
                assert_eq!(Some(rung), coarsest, "list {list} at {distance} m");
                let passed = switches.iter().rfind(|switch| switch.at_m <= distance);
                let staged = passed.map_or(0, |switch| switch.to);
                assert_eq!(staged, rung, "list {list} at {distance} m: {switches:?}");
            }
        }
    }

    /// A pair the showcase stages is labelled with the certified error a person is asked to judge:
    /// the greatest of the shoes that change there. FIXTURE: the late shoe holds the belt at its
    /// source until every rung of the early one is passed, so one switch takes both to their last.
    #[test]
    fn a_switch_carries_the_greatest_deviation_it_brings() {
        let view = ViewProfile::corpus();
        let (early, late) = (chain(0.3, &[2.0, 10.0]), chain(0.3, &[60.0]));
        let at_m = late.switches(view)[0];
        let mut assets = Assets::<Mesh>::default();
        let shoes = fixture_shoes(&mut assets, vec![Some(early), Some(late)]);
        let only = RungSwitch {
            from: 0,
            to: 2,
            at_m,
            deviation_mm: 60.0,
        };
        assert_eq!(shoes.switches(view), [only]);
    }

    /// The belt meshes a belt of each of `counts` links draws, ALL DISTINCT per count, rung and
    /// side, so a test can tell both the rung and the count a belt landed on.
    fn fixture_belt_meshes(
        shoes: &TrackShoes,
        assets: &mut Assets<Mesh>,
        counts: &[usize],
    ) -> super::super::belt_draw::BeltMeshes {
        let mut belt_meshes = super::super::belt_draw::BeltMeshes::default();
        for &count in counts {
            let rungs = (0..shoes.rungs())
                .map(|_| {
                    PerSide::new(
                        assets.add(Mesh::new(
                            PrimitiveTopology::TriangleList,
                            bevy::asset::RenderAssetUsages::default(),
                        )),
                        assets.add(Mesh::new(
                            PrimitiveTopology::TriangleList,
                            bevy::asset::RenderAssetUsages::default(),
                        )),
                    )
                })
                .collect();
            belt_meshes.insert_fixture(count, shoes, rungs);
        }
        belt_meshes
    }

    /// The table of a belt whose links' mesh ORIGINS stand at `origins`, side-plane `(z, y)` in the
    /// belt's frame: an identity correction and a zero lateral centre, each link a short level chord
    /// about its origin, so its pose IS the origin. All-zero origins are a POINT BELT, whose
    /// selection distance is exactly the camera's distance to the belt origin.
    fn table_at(origins: &[Vec2]) -> BeltFrames {
        let mut frames = BeltFrames::new(LinkFrame::default(), 0.0, origins.len());
        for (link, &at) in origins.iter().enumerate() {
            frames.lay(
                link,
                LinkSpan {
                    a: at - Vec2::X * 0.05,
                    b: at + Vec2::X * 0.05,
                },
            );
        }
        frames
    }

    /// `count` co-located links.
    fn point_belt(count: usize) -> Vec<Vec2> {
        vec![Vec2::ZERO; count]
    }

    /// One side's belt against a real `World`, as a consumer spawns it, at rung 0 of its count.
    fn spawn_table(
        world: &mut World,
        look: &Look,
        side: Side,
        parent: Entity,
        frames: BeltFrames,
        rung0: Handle<Mesh>,
    ) -> Entity {
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        let belt = spawn_belt(&mut commands, look, side, parent, frames, Mesh3d(rung0));
        queue.apply(world);
        belt
    }

    /// The mesh asset an entity draws — the whole of what a rung IS under the swap.
    fn mesh_of(world: &World, entity: Entity) -> bevy::asset::AssetId<Mesh> {
        world
            .entity(entity)
            .get::<Mesh3d>()
            .expect("a belt is a mesh")
            .0
            .id()
    }

    /// FIXTURE displaced parent, turned a quarter about up (`+z` → world `+x`, toward
    /// [`look_from`]). An origin anchor hides missing global translation; an unrotated one hides
    /// missing rotation when the selector transforms the belt's table.
    const ANCHOR: Vec3 = Vec3::new(-137.0, 4.5, 61.0);

    fn anchor_pose() -> Transform {
        Transform::from_translation(ANCHOR).with_rotation(Quat::from_rotation_y(FRAC_PI_2))
    }

    /// The look every belt of a [`selector_app`] hangs from, unless a test names another.
    #[derive(Resource)]
    struct Worn(Look);

    /// A live selector: `look`'s belt meshes for `counts` as a resource, the reference view,
    /// transform propagation mounted, one camera the test moves by hand, and the displaced anchor
    /// every fixture belt hangs from.
    fn selector_app(
        look: Look,
        mut assets: Assets<Mesh>,
        counts: &[usize],
    ) -> (App, Entity, Entity) {
        let belt_meshes = fixture_belt_meshes(look.shoes(), &mut assets, counts);
        let mut app = App::new();
        app.add_plugins(bevy::transform::TransformPlugin);
        app.insert_resource(Worn(look));
        app.insert_resource(ViewProfile::corpus());
        app.insert_resource(belt_meshes);
        app.insert_resource(assets);
        // The production edge: the poses this reads are written upstream in `PostUpdate`.
        app.add_systems(
            PostUpdate,
            select_belt_rungs.after(TransformSystems::Propagate),
        );
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), PlayerView))
            .id();
        let anchor = app.world_mut().spawn(anchor_pose()).id();
        (app, camera, anchor)
    }

    /// The mesh a belt of `count` links draws at `rung` on `side`, in a running [`selector_app`].
    fn belt_mesh(app: &App, count: usize, rung: usize, side: Side) -> bevy::asset::AssetId<Mesh> {
        let shoes = app.world().resource::<Worn>().0.shoes();
        app.world()
            .resource::<super::super::belt_draw::BeltMeshes>()
            .rung(count, rung, side, shoes)
            .expect("a fixture count")
            .id()
    }

    /// Stand the camera `distance_m` from the belts' origin and run one frame.
    fn look_from(app: &mut App, camera: Entity, distance_m: f32) {
        *app.world_mut()
            .get_mut::<Transform>(camera)
            .expect("the test camera") = Transform::from_translation(ANCHOR + Vec3::X * distance_m);
        app.update();
    }

    /// A belt under a running [`selector_app`], at rung 0 of its count.
    fn spawn_table_in(app: &mut App, side: Side, frames: BeltFrames, parent: Entity) -> Entity {
        let look = app.world().resource::<Worn>().0.share();
        let rung0 = app
            .world()
            .resource::<super::super::belt_draw::BeltMeshes>()
            .rung(frames.count(), 0, side, look.shoes())
            .expect("a fixture count")
            .clone();
        spawn_table(app.world_mut(), &look, side, parent, frames, rung0)
    }

    /// Two kinds' belts of ONE link count, side by side: each is reduced by its own shoes' chains,
    /// to its own shoes' mesh. The player relies on it wherever two kinds meet. Mutants: a mesh
    /// cache keyed by the count alone, which hangs the first tank's shoes on the second; a ladder
    /// shared by every belt.
    #[test]
    fn two_kinds_belts_of_one_count_keep_their_own_shoes_and_switches() {
        const COUNT: usize = 2;
        let mut assets = Assets::<Mesh>::default();
        let near = one_switch_look(&mut assets, 3.0);
        // Fixture: a shoe whose reduction is coarser, so it takes over later.
        let far = one_switch_look(&mut assets, 12.0);
        let between = (switches(&near)[0] + switches(&far)[0]) * 0.5;

        let (mut app, camera, parent) = selector_app(near, assets, &[COUNT]);
        let far_rungs = [(); 2].map(|()| {
            let mut fresh = || {
                app.world_mut()
                    .resource_mut::<Assets<Mesh>>()
                    .add(Mesh::new(
                        PrimitiveTopology::TriangleList,
                        bevy::asset::RenderAssetUsages::default(),
                    ))
            };
            PerSide::new(fresh(), fresh())
        });
        let side = Side::Right;
        let far_ids = far_rungs.clone().map(|rung| rung.get(side).id());
        app.world_mut()
            .resource_mut::<super::super::belt_draw::BeltMeshes>()
            .insert_fixture(COUNT, far.shoes(), far_rungs.to_vec());

        let table = || table_at(&point_belt(COUNT));
        let near_belt = spawn_table_in(&mut app, side, table(), parent);
        let rung0 = far_rungs[0].get(side).clone();
        let far_belt = spawn_table(app.world_mut(), &far, side, parent, table(), rung0);

        look_from(&mut app, camera, between);
        assert_eq!(
            mesh_of(app.world(), near_belt),
            belt_mesh(&app, COUNT, 1, side)
        );
        assert_eq!(mesh_of(app.world(), far_belt), far_ids[0]);
        look_from(&mut app, camera, switches(&far)[0] + 1.0);
        assert_eq!(mesh_of(app.world(), far_belt), far_ids[1]);
    }

    /// THE BELT SELECTS ON ITS NEAREST SHOE — one link's placed origin from the table, not a bound
    /// around all of them — and draws that shoe's rung for the whole side.
    ///
    /// Two facts in one fixture. The switch lands where the NEAREST shoe crosses it, so a belt whose
    /// near end is `SPREAD_M` toward the camera switches `SPREAD_M` later in belt-origin distance
    /// and not a metre earlier; and the FAR shoes, which have earned coarser rungs of their own,
    /// draw the near one's — conservative by construction, and one draw for the side.
    ///
    /// The same holds on a table [`BeltFrames::fit`] lays on an articulated wrap: a drooped pose
    /// lowered by the conform reach, where the nearest shoe is wherever the wrap put it. There the
    /// drawn rung must be exactly the finest any shoe earns at its own distance.
    #[test]
    fn a_belt_selects_on_its_nearest_shoe() {
        use crate::track::derive::SuspensionParams;
        use crate::track::rig_geom::{Pose, fixture_rig};
        use crate::track::route::{build_route, resample};

        /// How far the near and far shoes stand from the belt origin, along the camera's own axis.
        const SPREAD_M: f32 = 2.0;
        /// The view's downward probe, and the sandbox's conform reach.
        const CONFORM_M: f32 = crate::track::contact::forces::PROBE_REACH;
        let rig = fixture_rig();
        let mut assets = Assets::<Mesh>::default();
        let look = fixture_look(&mut assets);
        let side = Side::Right;
        let switches = switches(&look);
        let (mut app, camera, parent) = selector_app(look, assets, &[4, rig.link_count]);
        let rungs: Vec<_> = (0..=switches.len())
            .map(|rung| belt_mesh(&app, 4, rung, side))
            .collect();

        // The anchor carries belt `+z` onto world `+x`, TOWARD the camera ([`look_from`]); `+y`
        // stays up, across the camera's axis.
        let spread = spawn_table_in(
            &mut app,
            side,
            table_at(&[
                Vec2::X * SPREAD_M,
                Vec2::ZERO,
                Vec2::X * -SPREAD_M,
                Vec2::Y * SPREAD_M,
            ]),
            parent,
        );

        for (index, &switch) in switches.iter().enumerate() {
            // A hair nearer than the switch, measured on the NEAREST shoe: the finer rung holds —
            // and the far shoes, already past it on their own distances, draw it too.
            look_from(&mut app, camera, switch + SPREAD_M - 0.01);
            assert_eq!(
                mesh_of(app.world(), spread),
                rungs[index],
                "with its nearest shoe a hair inside {switch} m the belt must draw rung {index}",
            );
            // ...and a hair past it the whole belt takes the coarser rung together.
            look_from(&mut app, camera, switch + SPREAD_M + 0.01);
            assert_eq!(
                mesh_of(app.world(), spread),
                rungs[index + 1],
                "at {switch} m on the nearest shoe rung {} must take over for the whole belt",
                index + 1,
            );
        }
        // Back to the muzzle: the selection is a function of the distance, not a ratchet.
        look_from(&mut app, camera, 0.0);
        assert_eq!(mesh_of(app.world(), spread), rungs[0]);

        // The articulated, conformed belt, fitted exactly as the consumers fit it.
        let route = build_route(
            &rig.circles(side, Pose::Droop, &SuspensionParams::default()),
            rig.belt_len(),
        );
        let stations: Vec<Vec2> = resample(&route.pts, rig.pitch, 0.0)
            .iter()
            .map(|p| Vec2::new(p.x, p.y - CONFORM_M))
            .collect();
        let mut frames = BeltFrames::new(
            *fixture_frames().get(side),
            rig.link_center_x(side),
            rig.link_count,
        );
        assert!(frames.fit(&stations, 0.0, rig.pitch, Stragglers::Keep));
        let anchor = anchor_pose().compute_affine();
        // The oracle places each link from its span, independent of the table's own poses.
        let placed: Vec<Vec3> = (0..frames.count())
            .map(|link| {
                let [a, b] = frames.span(link).joints();
                let pose = link_transform(frames.frame(), frames.lateral_x(), a, b);
                anchor.transform_point3(pose.translation)
            })
            .collect();
        let wrapped = spawn_table_in(&mut app, side, frames, parent);
        let rungs: Vec<_> = (0..=switches.len())
            .map(|rung| belt_mesh(&app, rig.link_count, rung, side))
            .collect();
        // Stand off along +x far enough that the whole belt is behind the camera plane, so a nudge
        // of the standoff is a nudge of the nearest shoe's distance.
        let reach = placed
            .iter()
            .map(|&at| (at - ANCHOR).x)
            .fold(0.0_f32, f32::max);
        for &switch in &switches {
            for nudge in [-0.05_f32, 0.05] {
                look_from(&mut app, camera, switch + nudge + reach);
                let eye = ANCHOR + Vec3::X * (switch + nudge + reach);
                let finest = placed
                    .iter()
                    .map(|&at| {
                        let distance = eye.distance(at);
                        switches.iter().filter(|&&start| start <= distance).count()
                    })
                    .min()
                    .expect("a full table");
                assert_eq!(
                    mesh_of(app.world(), wrapped),
                    rungs[finest],
                    "nudge {nudge} m about {switch} m: the wrapped belt must draw rung {finest}, \
                     the finest its nearest shoe earns",
                );
            }
        }
    }

    /// Belts select for the declared view even with an overlay on the belt and the view beyond
    /// the switch. A `Single<..., With<Camera3d>>` silently skips on two cameras; choosing the
    /// nearest of all cameras lets overlays, mirrors or texture passes retune player LOD.
    #[test]
    fn a_second_camera_is_not_a_second_view() {
        let mut assets = Assets::<Mesh>::default();
        let look = one_switch_look(&mut assets, 3.0);
        let side = Side::Right;
        let switch = switches(&look)[0];
        let (mut app, view, parent) = selector_app(look, assets, &[2]);
        let (base, coarser) = (belt_mesh(&app, 2, 0, side), belt_mesh(&app, 2, 1, side));
        let belt = spawn_table_in(&mut app, side, table_at(&point_belt(2)), parent);
        // The sandbox's overlay camera: a 3-D camera sharing the scene, declaring nothing.
        let overlay = app
            .world_mut()
            .spawn((Camera3d::default(), Transform::default()))
            .id();
        let stand = |app: &mut App, entity: Entity, distance_m: f32| {
            *app.world_mut()
                .get_mut::<Transform>(entity)
                .expect("a test camera") =
                Transform::from_translation(ANCHOR + Vec3::Z * distance_m);
        };

        // Both past the switch: the belt reduces, and a second camera did not silence the system.
        stand(&mut app, overlay, switch * 2.0);
        look_from(&mut app, view, switch * 3.0);
        assert_eq!(
            mesh_of(app.world(), belt),
            coarser,
            "a second camera must not stop the selector — the belt is frozen at rung 0",
        );

        // The undeclared camera steps right onto the belt. It is not a view, so nothing moves.
        stand(&mut app, overlay, 0.0);
        look_from(&mut app, view, switch * 3.0);
        assert_eq!(
            mesh_of(app.world(), belt),
            coarser,
            "a camera nobody looks through must not pull the ladder finer",
        );

        // And the declared view alone governs: it steps inside the switch and the belt follows.
        look_from(&mut app, view, switch - 1.0);
        assert_eq!(
            mesh_of(app.world(), belt),
            base,
            "the declared view is the view the rung is selected for",
        );
    }

    /// An unresolved declaration reports and leaves the belt unchanged. A silent `return Ok(())`
    /// passes the other tests: no selection looks like an unchanged rung. Count declarations as
    /// `view::track_view_facts` does; required camera/pose components prevent disagreeing readers.
    #[test]
    fn a_selector_that_cannot_resolve_the_view_reports_rather_than_holding() {
        use bevy::ecs::system::RunSystemOnce;

        let declare_wrongly = |declare: &dyn Fn(&mut World)| -> BevyError {
            let mut assets = Assets::<Mesh>::default();
            let look = fixture_look(&mut assets);
            let belt_meshes = fixture_belt_meshes(look.shoes(), &mut assets, &[2]);
            let side = Side::Right;
            let authored = belt_meshes
                .rung(2, 0, side, look.shoes())
                .expect("a fixture count")
                .clone();

            let mut world = World::new();
            let parent = world.spawn(anchor_pose()).id();
            let belt = spawn_table(
                &mut world,
                &look,
                side,
                parent,
                table_at(&point_belt(2)),
                authored.clone(),
            );
            world.insert_resource(ViewProfile::corpus());
            world.insert_resource(belt_meshes);
            world.insert_resource(assets);
            declare(&mut world);

            let selected: Result<(), BevyError> = world
                .run_system_once(select_belt_rungs)
                .expect("the selector runs");
            let reported = selected
                .expect_err("a declaration that does not resolve is a report, never a held rung");
            assert_eq!(
                mesh_of(&world, belt),
                authored.id(),
                "a selector that cannot resolve the view writes nothing: {reported}",
            );
            reported
        };

        // Nothing declares a view. The scheduling gate keeps this off a real frame; reaching the
        // system means the composition has no player view at all.
        let err = declare_wrongly(&|_| {});
        assert!(
            err.to_string().contains("no player view"),
            "the report names the fault: {err}",
        );

        // Two declarations: a contradiction, not a selection.
        let err = declare_wrongly(&|world| {
            world.spawn(PlayerView);
            world.spawn(PlayerView);
        });
        assert!(
            err.to_string().contains("2 entities declare"),
            "the report counts the declarations: {err}",
        );
    }

    /// Unchanged rungs write neither `Mesh3d` nor `ShoeBelt`: downstream readers must not re-extract
    /// or rerun for an unmoved belt or a camera move within its band.
    #[test]
    fn an_unmoved_belt_writes_no_handle() {
        #[derive(Resource, Default)]
        struct Churn(usize);

        fn count_churn(
            mut churn: ResMut<Churn>,
            meshes: Query<(), Changed<Mesh3d>>,
            belts: Query<(), Changed<ShoeBelt>>,
        ) {
            churn.0 += meshes.iter().count() + belts.iter().count();
        }

        // FIXTURE: links per side.
        const COUNT: usize = 97;
        let mut assets = Assets::<Mesh>::default();
        let look = fixture_look(&mut assets);
        let switch = switches(&look)[0];
        let (mut app, camera, parent) = selector_app(look, assets, &[COUNT]);
        app.init_resource::<Churn>()
            .add_systems(PostUpdate, count_churn.after(select_belt_rungs));
        spawn_table_in(&mut app, Side::Right, table_at(&point_belt(COUNT)), parent);

        // The frame the belt lands: it writes, because a fresh belt spawns at rung 0.
        look_from(&mut app, camera, switch * 2.0);
        assert!(app.world().resource::<Churn>().0 > 0, "the swap must land");

        // Every frame after it, with the camera and the table unmoved.
        for _ in 0..3 {
            app.world_mut().resource_mut::<Churn>().0 = 0;
            app.update();
            assert_eq!(
                app.world().resource::<Churn>().0,
                0,
                "an unmoved belt rewrote a handle it had already written — a re-extract per frame \
                 for nothing",
            );
        }
        // ...and a camera that moves WITHOUT crossing a switch is just as quiet.
        app.world_mut().resource_mut::<Churn>().0 = 0;
        look_from(&mut app, camera, switch * 2.0 + 5.0);
        assert_eq!(app.world().resource::<Churn>().0, 0);
    }

    /// A BELT WHOSE COUNT CHANGES draws its new count's mesh at its rung, not the authored shoe and
    /// not the old count's stack: the sandbox's live link-count knob resizes a belt in place, and a
    /// mesh of the wrong count draws shoes from records that do not exist.
    #[test]
    fn a_resized_belt_takes_its_new_counts_mesh_at_its_rung() {
        let mut assets = Assets::<Mesh>::default();
        let look = fixture_look(&mut assets);
        let side = Side::Left;
        let switch = switches(&look)[0];
        let (mut app, camera, parent) = selector_app(look, assets, &[2, 3]);
        let belt = spawn_table_in(&mut app, side, table_at(&point_belt(2)), parent);
        // The belt sits between the tank root and the drawn mesh's view chain, and bevy's
        // visibility is a chain of components: the belt must carry its own.
        assert!(
            app.world().entity(belt).contains::<Visibility>(),
            "the belt must carry a `Visibility` or it is never drawn",
        );
        assert!(
            !app.world()
                .entity(belt)
                .contains::<crate::geometry_lod::GeometryLodLevel>(),
            "a belt is invisible to `adapt_bands`, which would otherwise write a band the belt \
             already owns",
        );
        look_from(&mut app, camera, switch + 1.0);
        assert_eq!(mesh_of(app.world(), belt), belt_mesh(&app, 2, 1, side));

        app.world_mut()
            .get_mut::<BeltFrames>(belt)
            .expect("the table")
            .resize(3);
        app.update();
        assert_eq!(
            mesh_of(app.world(), belt),
            belt_mesh(&app, 3, 1, side),
            "a resized belt already past the switch must draw its new count at its rung",
        );
    }

    /// The authored pose is a LEGAL on-track pose: the fixture shoe lies along the belt, so a link
    /// laid on a level, front→rear chord must come out unrotated — outer face down, guide horn up,
    /// lateral axis along the hull's. If the correction were transposed, mis-handed, or built off the
    /// wrong pin end, this is the assertion that would move.
    #[test]
    fn the_level_chord_reproduces_the_authored_pose() {
        let frame = *fixture_frames().get(Side::Right);
        assert!(
            frame.correction.angle_between(Quat::IDENTITY) < 0.01,
            "the shoe is authored square: {:?}",
            frame.correction,
        );

        // A level chord one pitch long, running front→rear (+z), at the belly. A shoe is unit
        // scale, so the marker span IS the pitch — no factor anywhere.
        let pitch = (PIN_START - PIN_END).with_x(0.0).length();
        assert!(
            (pitch - 0.130_43).abs() < 1e-4,
            "the unit-scale markers must span the measured pitch, got {pitch}",
        );
        let (a, b) = (Vec2::new(-pitch / 2.0, 0.4), Vec2::new(pitch / 2.0, 0.4));
        let t = link_transform(&frame, LATERAL_X, a, b);
        assert!(t.rotation.angle_between(Quat::IDENTITY) < 0.01);
        assert_eq!(t.scale, Vec3::ONE, "nothing may re-introduce a scale");

        // The frame's ORIGIN lands on the anchor: the pin midpoint on the route, the shoe's centre
        // on `link_center_x`.
        let origin_world = t.transform_point(frame.origin);
        assert!(
            (origin_world - Vec3::new(LATERAL_X, 0.4, 0.0)).length() < 1e-4,
            "origin landed at {origin_world}",
        );

        // ...and the pin midpoint itself sits 16.85 mm INBOARD of it, which is the authored overhang
        // reproduced rather than re-typed.
        let pin_mid = (PIN_START + PIN_END) * 0.5;
        let pin_world = t.transform_point(pin_mid);
        assert!(
            (pin_world.x - (LATERAL_X - SHOE_OUTBOARD)).abs() < 1e-4,
            "pin plane landed at {}",
            pin_world.x,
        );
        // Radially and longitudinally the pin midpoint IS the anchor.
        assert!((pin_world.y - 0.4).abs() < 1e-4 && pin_world.z.abs() < 1e-4);
    }

    /// Articulation: the link follows its chord. A chord climbing at 30° must rotate the shoe by
    /// exactly 30° about the hull's lateral axis — this is the whole reason the belt visibly hinges
    /// over a washboard instead of shearing through it.
    #[test]
    fn the_link_follows_its_chord() {
        let frame = *fixture_frames().get(Side::Right);
        let angle = std::f32::consts::FRAC_PI_6;
        let (a, b) = (
            Vec2::ZERO,
            Vec2::new(angle.cos(), angle.sin()) * 0.13, // (z, y)
        );
        let t = link_transform(&frame, LATERAL_X, a, b);
        // The link's PIN AXIS — not model +z — is what must land on the chord. The two differ by
        // 0.1° on this fixture (its markers drift 0.24 mm laterally along the pin bore), and
        // asserting on the pin axis is the whole point of deriving the frame from the markers.
        let chord = Vec3::new(0.0, angle.sin(), angle.cos());
        let pin_axis = t.rotation * (PIN_START - PIN_END).normalize();
        assert!(
            (pin_axis - chord).length() < 1e-4,
            "pin axis {pin_axis} is not along the chord {chord}",
        );
        // Model +z lands within that same 0.1° of it — the pins really are near-square to the shoe,
        // which is why the shoe reads as unrotated in the first place.
        let nose = t.rotation * Vec3::Z;
        assert!(
            nose.angle_between(chord) < 0.01,
            "nose {nose} is more than 0.6 deg off the chord",
        );
        // ...and the outer face (local -y) still points away from the wheels, i.e. below the chord.
        let outer = t.rotation * Vec3::NEG_Y;
        assert!(outer.y < 0.0, "outer face turned upward: {outer}");
    }

    /// The left track is the exact mirror of the right: for EVERY mesh vertex, placing the mirrored
    /// mesh with the left frame must land on the reflection of where the right one landed. This is
    /// the property a naive negative-X scale also has — and the reason it is not usable is the
    /// winding, which the next test covers.
    #[test]
    fn the_left_side_is_the_right_sides_reflection() {
        let f = fixture_frames();
        let (a, b) = (Vec2::new(-0.06, 0.42), Vec2::new(0.07, 0.51));
        let right = link_transform(f.get(Side::Right), LATERAL_X, a, b);
        let left = link_transform(f.get(Side::Left), -LATERAL_X, a, b);
        for v in [
            Vec3::ZERO,
            Vec3::new(0.45, 0.09, 0.10),
            Vec3::new(-0.40, -0.12, -0.11),
            PIN_START,
            PIN_END,
        ] {
            let mirrored = left.transform_point(mirror(v));
            let expected = mirror(right.transform_point(v));
            assert!(
                (mirrored - expected).length() < 1e-4,
                "vertex {v} landed at {mirrored}, expected {expected}",
            );
        }
        // Both instance transforms are PROPER rotations - no hidden reflection anywhere.
        for t in [right, left] {
            assert_eq!(t.scale, Vec3::ONE);
            assert!((t.rotation.length() - 1.0).abs() < 1e-4);
        }
    }

    /// The asset-level mirror: x negated on positions AND normals, and the winding reversed so the
    /// reflected triangles still face outward. The orientation check is the real assertion — a
    /// mirror that forgets the winding renders inside-out, which is exactly the bug this avoids.
    #[test]
    fn the_mirrored_mesh_keeps_its_faces_outward() {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        let positions = vec![[0.2, 0.0, 0.0], [0.9, 0.0, 0.0], [0.5, 1.0, 0.0]];
        // A face wound CCW as seen from +z, so its geometric normal is +z.
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3]);
        mesh.insert_indices(Indices::U32(vec![0, 1, 2]));

        let mirrored = mirrored_mesh(&mesh);
        let Some(VertexAttributeValues::Float32x3(p)) =
            mirrored.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions survive the mirror")
        };
        for (got, want) in p.iter().zip(&positions) {
            assert_eq!(got[0], -want[0], "x must be negated");
            assert_eq!(got[1], want[1]);
        }
        let Some(VertexAttributeValues::Float32x3(n)) = mirrored.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals survive the mirror")
        };
        assert_eq!(n[0], [0.0, 0.0, 1.0], "a +z normal has no x to negate");

        let Some(Indices::U32(indices)) = mirrored.indices() else {
            panic!("indices survive the mirror")
        };
        assert_eq!(indices, &vec![0, 2, 1], "the winding must reverse");

        // The property those two facts exist to buy: the triangle's GEOMETRIC normal (from the
        // reversed winding, on the reflected positions) still agrees with its vertex normal. Skip
        // either half of the mirror and this flips.
        let v = |i: usize| Vec3::from(p[indices[i] as usize]);
        let geometric = (v(1) - v(0)).cross(v(2) - v(0)).normalize();
        assert!(
            geometric.dot(Vec3::from(n[0])) > 0.99,
            "the mirrored face is inside-out: {geometric}",
        );
    }

    /// A flat quad in the xy plane with a plain UV mapping, indexed as two triangles — the smallest
    /// thing mikktspace will produce a well-defined tangent frame for.
    fn tangent_fixture() -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
        // v runs DOWN the quad (the glTF convention), so the bitangent is genuinely independent of
        // the tangent's sign and `w` is not free to be either.
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_UV_0,
            vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        );
        mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        mesh
    }

    /// The tangent's HANDEDNESS across the mirror, per vertex, as the identity it is claimed to be:
    /// the reflected bitangent must equal the reflection of the bitangent. `B = (N × T) w` and a
    /// determinant-(−1) map obeys `M a × M b = −M (a × b)`, so negating `T.x` alone would leave the
    /// left track's bitangents pointing the wrong way and every normal-mapped detail lit from the
    /// wrong side — a bug with no silhouette and no error message.
    #[test]
    fn the_mirror_reflects_the_tangent_frame_and_not_just_the_tangent() {
        let mut source = tangent_fixture();
        source
            .generate_tangents()
            .expect("the fixture quad has positions, normals, UVs and indices");
        let mirrored = mirrored_mesh(&source);

        let frame = |mesh: &Mesh| {
            let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("normals")
            };
            let Some(VertexAttributeValues::Float32x4(t)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
            else {
                panic!("tangents survive the mirror")
            };
            (n.clone(), t.clone())
        };
        let (source_n, source_t) = frame(&source);
        let (mirror_n, mirror_t) = frame(&mirrored);

        let reflect = Vec3::new(-1.0, 1.0, 1.0);
        for v in 0..source_t.len() {
            let tangent = |t: &[f32; 4]| Vec3::new(t[0], t[1], t[2]);
            let bitangent = |n: &[f32; 3], t: &[f32; 4]| Vec3::from(*n).cross(tangent(t)) * t[3];
            assert!(
                tangent(&source_t[v]).length() > 0.9,
                "vertex {v} has no usable tangent to mirror",
            );
            assert!(
                (tangent(&mirror_t[v]) - reflect * tangent(&source_t[v])).length() < 1e-5,
                "vertex {v}: the tangent is not the reflected tangent",
            );
            let want = reflect * bitangent(&source_n[v], &source_t[v]);
            let got = bitangent(&mirror_n[v], &mirror_t[v]);
            assert!(
                (got - want).length() < 1e-5,
                "vertex {v}: the mirrored bitangent is {got}, but the reflection of the source's \
                 is {want} — the handedness `w` did not follow the reflection",
            );
        }
    }

    /// Every reduced shoe the shipped tanks list: the tank, the shoe's node and its chain. A shoe
    /// with no chain is drawn as authored and has no reduction to read.
    fn shipped_shoe_chains() -> Vec<(&'static str, String, Chain)> {
        use crate::geometry_lod::certificate::TrioMember;
        let mut reduced = Vec::new();
        for kind in crate::kind::shipped_kinds() {
            let id = kind.id();
            let certificate = certificate::load(&crate::assets::asset_root(), id);
            let document = view_document(&crate::kind::folder_file(id, TrioMember::View.suffix()));
            let listed = kind.sheet().track.shoes.iter();
            let nodes: std::collections::BTreeSet<_> = listed.map(|shoe| &shoe.node).collect();
            for node in nodes {
                let mesh = (document.nodes())
                    .find(|held| held.name() == Some(node.as_str()))
                    .and_then(|held| held.mesh()?.name())
                    .expect("a shipped shoe's node holds a named mesh");
                let key = crate::geometry_lod::chain_key(mesh, 0);
                if let Some(chain) = certificate.chains.get(&key) {
                    reduced.push((id, node.clone(), chain.clone()));
                }
            }
        }
        reduced
    }

    /// Read the shipped attributes unchanged, then use the real [`lod_shoe_meshes`] bind path.
    /// `scripts/lod/generate.py` exports TANGENT; the certificate has no tangent field and ADR-0036
    /// §4 retires upstream tangent gates, so this is the remaining guard against runtime
    /// mikktspace (which can default tangents on real geometry). Checking regenerated attributes
    /// would certify different bytes. No material: keep bevy_gltf from generating tangents and
    /// share the authored shoe's material at every rung.
    fn shipped_reduced_shoe(id: &str, glb: &str) -> Mesh {
        use crate::geometry_lod::certificate::{TrioMember, member_path};
        let path = member_path(&crate::assets::asset_root(), id, TrioMember::View);
        let gltf::Gltf { document, mut blob } =
            gltf::Gltf::open(&path).unwrap_or_else(|e| panic!("{glb} must open: {e}"));
        let buffers = [blob.take().expect("the glb carries its binary chunk")];
        let primitive = document
            .meshes()
            .find(|mesh| mesh.name() == Some(glb))
            .unwrap_or_else(|| panic!("the view glb holds the rung record `{glb}`"))
            .primitives()
            .next()
            .unwrap_or_else(|| panic!("{glb}'s mesh carries one primitive"));
        assert!(
            primitive.get(&gltf::Semantic::Tangents).is_some(),
            "{glb}'s primitive ships NO TANGENT - the build stopped baking them, so the shoe now \
             relies on a runtime mikktspace pass that nothing certified",
        );
        assert!(
            primitive.material().index().is_none(),
            "{glb}'s primitive now carries a material - bevy_gltf may generate its tangents",
        );

        let reader = primitive.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let mut shoe = Mesh::new(
            PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        shoe.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            reader
                .read_positions()
                .unwrap_or_else(|| panic!("{glb} carries positions"))
                .collect::<Vec<_>>(),
        );
        shoe.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            reader
                .read_normals()
                .unwrap_or_else(|| panic!("{glb} carries normals"))
                .collect::<Vec<_>>(),
        );
        shoe.insert_attribute(
            Mesh::ATTRIBUTE_UV_0,
            reader
                .read_tex_coords(0)
                .unwrap_or_else(|| panic!("{glb} carries TEXCOORD_0"))
                .into_f32()
                .collect::<Vec<_>>(),
        );
        shoe.insert_attribute(
            Mesh::ATTRIBUTE_TANGENT,
            reader
                .read_tangents()
                .unwrap_or_else(|| panic!("{glb} carries TANGENT"))
                .collect::<Vec<_>>(),
        );
        shoe.insert_indices(Indices::U32(
            reader
                .read_indices()
                .unwrap_or_else(|| panic!("{glb} is indexed"))
                .into_u32()
                .collect(),
        ));
        shoe
    }

    /// A bound mesh's tangents, positions and indices — the three attributes the gates below charge
    /// against each other. Panics rather than returns, because every one of them is a bind-time
    /// invariant, not a case to handle.
    fn bound_attributes(mesh: &Mesh, what: &str) -> (Vec<[f32; 4]>, Vec<Vec3>, Vec<u32>) {
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            panic!(
                "{what} has no tangents - it renders under the track's normal-mapped material and \
                 would light flat",
            )
        };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions survive the bind ({what})")
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("the bound mesh is indexed ({what})")
        };
        (
            tangents.clone(),
            positions.iter().copied().map(Vec3::from).collect(),
            indices.clone(),
        )
    }

    /// NO SHIPPED SHOE CARRIES A DEFAULTED TANGENT — the standing gate on what the glbs actually
    /// hold, and on the fact that bevy generates none of it.
    ///
    /// # Why a zeroed tangent is a defect and not a gap
    ///
    /// mikktspace hands back NO tangent frame for a vertex it cannot solve, and `bevy_mesh`'s
    /// `set_tangent` writes its default — `[0, 0, 0, 1]` — in that case, which the shader treats as
    /// a valid frame and lights garbage from. So "the attribute exists" is not the assertion. A
    /// quadric collapse leaves such vertices behind on the slivers its edge collapses produce, and
    /// they light a streak of wrong normal under the track's normal-mapped material with no
    /// silhouette change and no error message anywhere.
    ///
    /// The shipped TANGENT accessor must exist ([`shipped_reduced_shoe`]); binding must leave the
    /// right tangents unchanged and reflect the left analytically. A runtime pass would certify
    /// a different mesh. No defaulted tangent is allowed, even below a pixel: report pixel size
    /// to explain visibility, never to decide admission.
    ///
    /// # MEASURED asset counterexamples
    ///
    /// | asset | tris | worst defaulted triangle | switches at | px there |
    /// |---|---|---|---|---|
    /// | glb-route planar 60° + collapse 400 | 386 | 33.87 mm | 350 m | 1.74 |
    /// | `.blend` route, planar 10° + collapse | 477 | 50.13 mm | 350 m | 2.58 |
    /// | pipeline v2 `rung1`, tangents generated at BIND | 855 | 50.16 mm | 55.9 m | **16.15** |
    /// | pipeline v2 `rung1`, tangents BAKED at export | 854 | none | 55.9 m | — |
    ///
    /// Needle cleanup removes slivers (one triangle each in L1/L2/L3: MEASURED
    /// 855/581/315 → 854/580/314), and baking makes tangents inspectable before shipping.
    /// Cleanup prevents defective tangents; baking alone can preserve them. The manifest's
    /// `tangent_default_verts: 0` did not prevent Bevy defaulting a vertex: `scripts/lod/measure.py`
    /// counts vertices whose faces all have zero UV area, which none of that vertex's faces did.
    /// Source-data numeric checks cannot certify the runtime solver: test shipped bytes through
    /// the real bind path.
    ///
    /// If this ever goes red again the FIX IS AN ASSET (or the generator's cleanup), not a number.
    /// If it has to be parked, park it as `#[ignore = "..."]` naming what it waits on — never by
    /// widening a budget.
    #[test]
    fn no_shipped_shoe_carries_a_defaulted_tangent() {
        // EVERY level is surveyed before anything is asserted, and the whole survey is the failure
        // message. A test that panicked on the first bad level would report one row of a ladder
        // whose other rows are the evidence for what is actually wrong with it.
        let mut report = String::new();
        let mut failed = false;

        let shipped = shipped_shoe_chains();
        assert!(
            !shipped.is_empty(),
            "no shipped shoe is reduced: this surveys nothing"
        );
        let levels = (shipped.iter())
            .flat_map(|shoe| (0..shoe.2.rungs.len()).map(move |index| (shoe, index)));
        for ((id, node, chain), index) in levels {
            let name = chain.rungs[index].mesh.as_str();
            let glb = &format!("{id} {name}");
            let from_m = chain.switches(ViewProfile::corpus())[index];
            let shoe = shipped_reduced_shoe(id, name);
            let bound = lod_shoe_meshes(node, index + 1, &shoe);
            // Certify shipped bytes, not a runtime re-solve; see the test's bind invariant.
            let (shipped, ..) = bound_attributes(&shoe, &format!("shipped {glb}"));
            let (right, ..) = bound_attributes(bound.get(Side::Right), &format!("bound {glb}"));
            assert_eq!(
                shipped, right,
                "{glb}: the bind re-solved tangents the export already baked",
            );
            // What the pixel budget covers, in metres, at the distance this level takes over — the
            // SAME exact projection `ViewProfile::switch_distance_m` inverts, less the bounding
            // radius slack it adds (the conservative direction here: a smaller pixel to clear).
            let view = ViewProfile::corpus();
            let pixel_m = (from_m - chain.radius_m) * 2.0 * (view.facts.vfov_rad / 2.0).tan()
                / view.facts.height_px
                * view.budget_px;
            let Some(VertexAttributeValues::Float32x2(uvs)) = shoe.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("{glb} carries TEXCOORD_0")
            };

            for (side, mesh) in bound.iter() {
                let what = format!("{side:?} {glb}");
                let (tangents, positions, indices) = bound_attributes(mesh, &what);
                assert_eq!(
                    tangents.len(),
                    positions.len(),
                    "one tangent per vertex ({what})",
                );
                let usable = |v: u32| {
                    let t = tangents[v as usize];
                    Vec3::new(t[0], t[1], t[2]).length() > 0.5 && t[3].abs() > 0.5
                };
                let defaulted_verts = (0..tangents.len() as u32).filter(|&v| !usable(v)).count();
                // The WORST offender, so a failure names the triangle to go and look at rather than
                // whichever one the index order happened to reach first.
                let mut worst: Option<(f32, [u32; 3])> = None;
                let mut touching = 0usize;
                let mut uv_degenerate = 0usize;
                for tri in indices.as_chunks::<3>().0 {
                    if tri.iter().all(|&v| usable(v)) {
                        continue;
                    }
                    touching += 1;
                    // The pipeline's OWN criterion, run here so the two gates can be compared: twice
                    // the signed area of the triangle's UV image. `measure.py` calls a face
                    // tangent-defaulting when this is under `uv_area_eps` (1e-12).
                    let uv = |i: usize| Vec2::from(uvs[tri[i] as usize]);
                    let (a, b) = (uv(1) - uv(0), uv(2) - uv(0));
                    if (a.x * b.y - a.y * b.x).abs() < 1e-12 {
                        uv_degenerate += 1;
                    }
                    let p = |i: usize| positions[tri[i] as usize];
                    let extent = [
                        (p(1) - p(0)).length(),
                        (p(2) - p(1)).length(),
                        (p(0) - p(2)).length(),
                    ]
                    .into_iter()
                    .fold(0.0_f32, f32::max);
                    if worst.is_none_or(|(e, _)| extent > e) {
                        worst = Some((extent, [tri[0], tri[1], tri[2]]));
                    }
                }
                let Some((extent, tri)) = worst else {
                    report.push_str(&format!("  LOD{} {what}: clean\n", index + 1));
                    continue;
                };
                // The tangents themselves, for the worst triangle's bad vertices. `[0, 0, 0, 1]`
                // exactly is `bevy_mesh`'s DEFAULT — mikktspace declined to solve the vertex.
                // Anything else small is a fan whose contributions CANCELLED, which is a different
                // asset defect with the same consequence in the shader, and only this line tells
                // the two apart.
                let bad: Vec<_> = tri
                    .iter()
                    .filter(|&&v| !usable(v))
                    .map(|&v| (v, tangents[v as usize]))
                    .collect();
                // ANY defaulted tangent fails, not just a resolvable one — the levels are
                // certified to have none. The extent is what the report explains it WITH.
                failed = true;
                report.push_str(&format!(
                    "  LOD{level} {what}: {defaulted_verts} defaulted verts on {touching} triangles \
                     ({uv_degenerate} of them UV-degenerate by measure.py's own test); worst is \
                     {tri:?} at {:.2} mm on its longest edge, and one {:.2} px budget at \
                     the {from_m:.1} m this level takes over is {:.2} mm — {:.2} px of garbage \
                     normal frame; bad tangents {bad:?}\n",
                    extent * 1000.0,
                    view.budget_px,
                    pixel_m * 1000.0,
                    extent / pixel_m,
                    level = index + 1,
                ));
            }
        }

        assert!(
            !failed,
            "a SHIPPED shoe carries a defaulted tangent, under the track's normal-mapped \
             material:\n{report}\nFIX THE ASSET (weld or drop the degenerate sliver in the \
             reduction, and bake the tangents at export), never a budget here. The px figures are \
             how visible it is, not the bar it has to clear — the levels are certified to carry \
             NONE. Note also that the build's own UV-area check is not this claim: it counts faces \
             with zero UV AREA, and a mesh has passed that gate while still defaulting a vertex \
             here.",
        );
    }

    /// STABLE LINK IDENTITY, the whole reason a shoe's identity rides the belt: driving one pitch
    /// forward must move each material link ONE station along the loop, so the record that held
    /// station `i` now holds station `i+1`, and a whole loop of travel brings it home. A fixed
    /// record↔station binding fails this — every record would keep the station it started on, and
    /// a print's press (keyed by record) would wander one link per pitch.
    #[test]
    fn a_pitch_of_travel_walks_every_link_one_station() {
        const N: usize = 8;
        const PITCH: f32 = 0.13;
        let frame = *fixture_frames().get(Side::Right);
        // A closed octagon of stations, all distinct so a mis-map is visible in the span.
        let stations: Vec<Vec2> = (0..N)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / N as f32;
                Vec2::new(a.cos(), a.sin())
            })
            .collect();
        let station_of = |phase: f64| -> Vec<usize> {
            let mut frames = BeltFrames::new(frame, LATERAL_X, N);
            frames.fit(&stations, phase, PITCH, Stragglers::Keep);
            (0..N)
                .map(|link| {
                    let [a, _] = frames.span(link).joints();
                    stations
                        .iter()
                        .position(|&station| station == a)
                        .expect("every record lies on a station")
                })
                .collect()
        };

        let at_rest = station_of(0.0);
        // Every record got exactly one station, and every station exactly one record.
        let mut seen = at_rest.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..N).collect::<Vec<_>>(), "the map is a bijection");

        // The phase's whole-pitch quotient alone moves the map: a sub-pitch phase keeps it.
        assert_eq!(station_of(f64::from(PITCH) * 0.5), at_rest);
        let one_pitch = station_of(f64::from(PITCH));
        for link in 0..N {
            assert_eq!(
                one_pitch[link],
                (at_rest[link] + 1) % N,
                "link {link} did not walk one station forward",
            );
        }
        // ...a pitch backward walks it back...
        let back = station_of(-f64::from(PITCH));
        for link in 0..N {
            assert_eq!(back[link], (at_rest[link] + N - 1) % N);
        }
        // ...and a whole loop of travel returns every link to where it started (the material loop
        // closes: `count` pitches ≡ 0).
        assert_eq!(station_of(f64::from(PITCH) * N as f64), at_rest);
    }

    /// THE COUNT: a table holds one record per material link whatever the station list does. A
    /// table that outruns its stations leaves its stragglers where they lay (the game: a link must
    /// never jump) or parks them below the belt (the sandbox: a stale link hanging in the air is a
    /// bug in every screenshot), and a refit of identical stations changes nothing — the upload,
    /// the bounds and every reader key on that change.
    #[test]
    fn a_table_keeps_one_record_per_link_and_reports_only_real_changes() {
        const PITCH: f32 = 0.13;
        let frame = *fixture_frames().get(Side::Right);
        let full: Vec<Vec2> = (0..8)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                Vec2::new(a.cos(), a.sin())
            })
            .collect();
        let short: Vec<Vec2> = (0..5).map(|i| Vec2::new(i as f32 * PITCH, 0.4)).collect();

        let mut frames = BeltFrames::new(frame, LATERAL_X, 8);
        assert!(
            (0..8).all(|link| frames.span(link) == LinkSpan::PARKED),
            "a fresh table is parked"
        );
        assert!(frames.fit(&full, 0.0, PITCH, Stragglers::Keep));
        assert!(
            !frames.fit(&full, 0.0, PITCH, Stragglers::Keep),
            "a refit of the same stations must not report a change"
        );
        let laid: Vec<LinkSpan> = (0..8).map(|link| frames.span(link)).collect();

        let mut kept = frames.clone();
        assert!(kept.fit(&short, 0.0, PITCH, Stragglers::Keep));
        assert_eq!(
            kept.count(),
            8,
            "the count is the material loop's, not the station list's"
        );
        let moved = (0..8).filter(|&link| kept.span(link) != laid[link]).count();
        assert_eq!(
            moved, 5,
            "one link per station moves; the stragglers keep their spans"
        );

        let mut parked = frames.clone();
        parked.fit(&short, 0.0, PITCH, Stragglers::Park);
        let stragglers = (0..8)
            .filter(|&link| parked.span(link) == LinkSpan::PARKED)
            .count();
        assert_eq!(stragglers, 3, "every straggler is parked");

        frames.resize(10);
        assert_eq!(frames.count(), 10);
        assert_eq!(
            frames.span(9),
            LinkSpan::PARKED,
            "a grown table parks its new links"
        );
        frames.resize(4);
        assert_eq!(frames.count(), 4);
    }

    /// A TABLE'S POSES ARE ITS SPANS' PLACEMENTS, bit for bit, after every kind of write: a fit, a
    /// refit that moves some links and keeps or parks the rest, a phase that rotates the map, and a
    /// resize either way. The prints and the rung selector read [`BeltFrames::pose`] instead of
    /// placing the span themselves, so a write that skipped its pose would stamp and select on a
    /// shoe the GPU no longer draws there.
    #[test]
    fn every_pose_is_its_spans_placement_after_every_write() {
        const PITCH: f32 = 0.13;
        fn check(frames: &BeltFrames, after: &str) {
            for link in 0..frames.count() {
                let [a, b] = frames.span(link).joints();
                assert_eq!(
                    frames.pose(link),
                    link_transform(frames.frame(), frames.lateral_x(), a, b).compute_affine(),
                    "link {link} after {after}",
                );
            }
        }
        let ring = |n: usize, radius: f32| -> Vec<Vec2> {
            (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / n as f32;
                    Vec2::new(a.cos(), a.sin()) * radius
                })
                .collect()
        };
        let short: Vec<Vec2> = (0..5).map(|i| Vec2::new(i as f32 * PITCH, 0.4)).collect();
        for (side, lateral_x) in [(Side::Left, -LATERAL_X), (Side::Right, LATERAL_X)] {
            let mut frames = BeltFrames::new(*fixture_frames().get(side), lateral_x, 8);
            check(&frames, "spawn");
            frames.fit(&ring(8, 1.0), 0.0, PITCH, Stragglers::Keep);
            check(&frames, "a fit");
            frames.fit(&short, 0.0, PITCH, Stragglers::Keep);
            check(&frames, "a short refit that keeps its stragglers");
            frames.fit(&short, 0.0, PITCH, Stragglers::Park);
            check(&frames, "a short refit that parks its stragglers");
            frames.fit(
                &ring(8, 1.1),
                f64::from(PITCH) * 3.0,
                PITCH,
                Stragglers::Keep,
            );
            check(&frames, "three pitches of travel");
            frames.resize(11);
            check(&frames, "growing");
            frames.resize(5);
            check(&frames, "shrinking");
        }
    }

    /// THE SHADER PLACES WHAT THE CPU PLACES. The belt's vertex stage (`track_belt.wesl`,
    /// `link_position`) and the CPU readers ([`BeltFrames::pose`]: the prints, the rung selector)
    /// read the same span and must put every vertex in the same place, or the prints stamp shoes
    /// the player does not see. This mirrors the WGSL expression term for term — the swing from
    /// the unit chord, applied to the corrected offset, plus the anchor — and checks it against
    /// [`link_transform`] on both sides, every quadrant of chord, and the mesh's own corners.
    #[test]
    fn the_shader_placement_is_the_cpu_placement() {
        fn swing(q: Vec3, dir: Vec2) -> Vec3 {
            Vec3::new(q.x, q.y * dir.x + q.z * dir.y, q.z * dir.x - q.y * dir.y)
        }
        fn shader(frame: &LinkFrame, lateral_x: f32, span: LinkSpan, p: Vec3) -> Vec3 {
            let (correction, origin) = frame.correction_and_origin();
            let chord = span.b - span.a;
            let dir = if chord.length() > 0.0 {
                chord / chord.length()
            } else {
                Vec2::X
            };
            let mid = (span.a + span.b) * 0.5;
            swing(correction * (p - origin), dir) + Vec3::new(lateral_x, mid.y, mid.x)
        }
        let corners = [
            Vec3::new(0.3, -0.05, 0.08),
            Vec3::new(-0.3, 0.06, -0.07),
            Vec3::new(0.01, 0.12, 0.0),
        ];
        for (side, frame) in fixture_frames().iter() {
            let lateral_x = LATERAL_X * side.sign();
            for step in 0..16 {
                let angle = std::f32::consts::TAU * step as f32 / 16.0 + 0.1;
                let a = Vec2::new(0.4, -0.2);
                let span = LinkSpan {
                    a,
                    b: a + Vec2::new(angle.cos(), angle.sin()) * 0.13,
                };
                let pose = link_transform(frame, lateral_x, span.a, span.b);
                for &p in &corners {
                    let cpu = pose.transform_point(p);
                    let gpu = shader(frame, lateral_x, span, p);
                    assert!(
                        cpu.distance(gpu) < 1e-5,
                        "{side:?} chord at {angle} rad: the shader puts {p} at {gpu}, the CPU at \
                         {cpu}",
                    );
                    // Directions (normals, tangents) rotate by the same swing.
                    let n = (p - Vec3::Y * 0.01).normalize();
                    let (correction, _) = frame.correction_and_origin();
                    let dir = (span.b - span.a).normalize();
                    assert!((pose.rotation * n).distance(swing(correction * n, dir)) < 1e-5);
                }
            }
        }
    }

    /// Every shipped tank's view file passes the checks a client makes before it asks for the file,
    /// a kind no lineup fields yet included: its first match would stop at the loading screen.
    #[test]
    fn every_shipped_view_file_passes_its_gate() {
        use crate::geometry_lod::certificate::TrioMember;
        for kind in crate::kind::shipped_kinds() {
            let file = crate::kind::folder_file(kind.id(), TrioMember::View.suffix());
            let document = view_document(&file);
            verify_shoes(&document, &file, &kind.sheet().track.shoes);
            crate::tank_surface::verify_rest_document(&document, &file, kind.sheet());
        }
    }
}
