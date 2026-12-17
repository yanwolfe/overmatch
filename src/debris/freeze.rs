//! Settled loose pieces turned static ("frozen") and back ("thawed"), in the game's environment
//! destruction (game state only), on the authority alone. Paths below are under
//! `vendor/avian3d-0.8.0-overmatch/src/`.
//!
//! WHY. A sleeping island keeps every pair that overlaps in bounds without touching active, and
//! the narrow phase recomputes those every tick ([`super`] module doc). The broad phase pairs no
//! two static colliders, so a settled pile turned static leaves the narrow phase nothing to do.
//!
//! FREEZE ([`freeze`], after the step's splits). An island Avian has put to sleep whose every body
//! is a loose piece, that touches something outside itself, that no mover reaches ([`Reach`]) and
//! that nothing has woken since the step, turns static whole in one tick: rubble interlocks, so the
//! island is the unit, and a whole island leaves no piece resting on a dynamic one. A piece's pose
//! or velocity written since the step wakes its island at the next one (`wake_on_changed`), so the
//! freeze leaves it to that wake rather than zero a push. An island holding any other body (a
//! tank, a launched turret) stays asleep, and so does one touching nothing (a piece asleep in zero
//! gravity). Each piece takes [`RigidBody::Static`], zero velocity and [`Frozen`], and loses
//! `Sleeping`. The island depends on its pieces' colliders and on every collider they touched as it
//! froze, a frozen piece's included ([`FrozenIslands`]): Avian's sleep under gravity is the
//! evidence that those held it. The freeze queues no thaw, so it ends no rest.
//!
//! NO MOVER MEETS A FROZEN PIECE, BUT A FREED SUPPORT FOR ONE STEP. Touching bodies that are not
//! static share an Avian island, and Avian makes a contact only in the narrow phase, from the poses
//! and velocities the thaw has just read: a body that comes to touch a frozen piece is a mover
//! whose reach met it, and thawed it, before the step that made the contact. The one exception: a
//! thaw that frees a frozen piece may leave what froze on it frozen until the next thaw (support,
//! below). A sleeping island can still come to touch a frozen one without moving, as the body type
//! switch that froze a piece re-derives its collider's transform, scale and placement, by a float
//! step (support, below); a contact between sides at rest wakes neither (`avian_ext::island_wake`),
//! and the island freezes on the frozen piece. So what an island touches as it freezes is fixed
//! matter.
//!
//! THAW ([`thaw`], in Avian's step after it places child colliders and before its broad phase: the
//! last system before the narrow phase reads poses and velocities, after everything else a tick
//! changes). A frozen island turns dynamic whole. Avian zeroes a body's rest timer as it rejoins
//! an island (`dynamics/solver/islands/sleeping.rs`, `wake_on_enable_rigid_body`), so the island
//! rests a full `TimeToSleep` again before it can sleep and freeze. Three causes:
//! - reach: a mover (an awake body that is not static, and each piece this thaw frees) with a
//!   collider with mutual layer permission that could contact a frozen piece in this step. Avian
//!   makes contacts once per step, in the narrow phase, from the poses and linear velocities the
//!   step starts with, between colliders closer than `max(dt |Δv|, contact tolerance)` plus their
//!   collision margins, each a collider's own or else its body's
//!   (`collision/narrow_phase/system_param.rs`, `update_contacts`). A frozen piece's bounds hold
//!   its shape grown by the tolerance and its collider's own margin (`collider_tree/update.rs`,
//!   `update_moved_collider_aabbs`), and the freeze refuses a piece whose body margin its colliders
//!   lack, so a mover collider's shape bounds at its pose, grown by `dt |v|` and its margin, meet
//!   every frozen collider it could touch. Rotation and acceleration add nothing: they act in the
//!   substeps, after the step's contacts are made, and a body they carry into a frozen piece meets
//!   it at the next step's thaw, which reads the pose it reached;
//! - load: game code pushed a frozen piece (Avian's `Forces` writes a static body's velocity as any
//!   other's) and said so where it pushed ([`Loads`]), as a velocity written onto a sleeping body
//!   wakes its island (`dynamics/solver/islands/sleeping.rs`, `wake_on_changed`);
//! - support: a collider the island depends on goes, leaves its body, is disabled, turns sensor,
//!   or is re-posed, reshaped or re-layered in place (`super::wake_on_static_moved` notes those);
//!   or its body goes, stops being static or is disabled. A frozen piece is such a body: the thaw
//!   that frees it frees what froze on it too, by reach, as the two touched within the tolerance a
//!   frozen collider's bounds are grown by, or else by its type switch at the next thaw. A collider
//!   with no body is never a support: Avian builds it no contact constraint, and the freeze counts
//!   only pairs that build one. A frozen piece's own collider changed in place holds while the
//!   piece's pose keeps the bits it froze at ([`Frozen`]): Avian rewrites a pose with the value it
//!   holds (placing child colliders, syncing transforms) and rescales a body's colliders by the
//!   rounding of its pose whenever it re-derives their transforms (`update_collider_scale`, at each
//!   body type switch among others), no game code edits a loose piece's collider in place, and
//!   anything else that writes a pose moves the piece.
//!
//! A frozen piece presses standing construction as a sleeping one does: no law reads a resting
//! contact (`contact_transfer`).
//!
//! ORDER. Avian finds a switched body's new pairs, and so builds and solves its contacts, in the
//! order the bodies switched (`collider_tree/update.rs`, `MovedProxies`: insertion order). Freeze
//! and thaw each switch a tick's pieces in the order of their pose bits as they froze
//! ([`Frozen`]), the entity only breaking a tie: an entity id follows a run's allocation history,
//! which two runs of one scene need not share. The budget walks candidate islands by ascending
//! Avian `IslandId`, a slot in Avian's `StableVec` of islands (`data_structures/stable_vec.rs`)
//! that follows the run's island history, not entity or hash order.
//!
//! COST, MEASURED on the hosted two-core server over E3's three trajectories, two tanks working the
//! hall and the house (`.agents/scratch/hosted-pricing-2026-12-17.md`), of an 8.6 to 14.7 ms mean
//! tick: the freeze took at most 0.12 ms a tick in this order with its reach serial at every size,
//! and the thaw at most 0.12 ms with its reach split at every size. Both bound this code within the
//! measured spread (DERIVED): its reach is serial up to [`REACH_SERIAL_BODIES`] bodies, where that
//! form was faster to 64 and tied from 65 (the freeze's slower in sign), and split above, where the
//! split was faster or tied. By the code (DERIVED): the thaw evaluates each awake body that is not
//! static and each piece it frees, one static-tree query per body with a contactable collider
//! ([`Reach::frozen`]); the freeze indexes candidate islands' merged bounds within the tick, then
//! tests swept boxes against colliders only in leaves a mover's union meets ([`Reach::islands`]).
//! The candidates are every whole-piece sleeping island nothing has woken, which
//! [`FREEZE_PIECE_BUDGET`] does not bound (it bounds the switches); the freeze gathers sleeping
//! membership, then bounds for unwoken, piece-only islands, and support only for those the reach
//! leaves. Neither reach runs when nothing is frozen or no island is a candidate. The `Changed<…>`
//! filter of `super::wake_on_static_moved` walks every attached collider each step and stays
//! unindexed.
//!
//! ADR-0014 EXCEPTION: settled rubble may rejoin the fixed structure where that is faster and
//! simpler, so a piece's body type and [`Frozen`] change after spawn. Both are server state alone:
//! no client receives a piece's body (`net::debris_stress`, carriers), and nothing here rolls back.

use avian3d::collider_tree::ColliderTrees;
use avian3d::dynamics::solver::islands::{BodyIslandNode, IslandId, PhysicsIslands};
use avian3d::parry::{bounding_volume::Aabb, partitioning::Bvh};
use avian3d::prelude::*;
use avian3d::schedule::LastPhysicsTick;
use bevy::ecs::change_detection::Tick;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{SystemChangeTick, SystemParam};
use bevy::prelude::*;
use bevy::utils::Parallel;
use std::collections::{BTreeMap, BTreeSet};

use super::DebrisPiece;
use crate::cost::stages::{Stages, Work};

/// Resolution: switch at most eight pieces per tick to bound body-type rebuild work. An island
/// passes alone regardless of size so its own size cannot starve it.
const FREEZE_PIECE_BUDGET: usize = 8;

/// Resolution: the most bodies a reach tests serially; more split over the compute pool. On the
/// hosted two-core server (MEASURED over E3's three trajectories,
/// `.agents/scratch/hosted-pricing-2026-12-17.md`) the serial pass was faster by 1 to 5 µs a call
/// up to 64 bodies and the two tied from 65 to 128. Above, the split was faster by 12 to 26 µs a
/// freeze call and, up to 256 bodies, by 5 to 10 µs a thaw call; the thaw's calls of 257 to 512
/// tied.
const REACH_SERIAL_BODIES: usize = 128;

/// The stats line's `live` count (`net::debris_stress`): awake dynamic loose pieces.
#[derive(SystemParam)]
pub(crate) struct AwakePieces<'w, 's> {
    pieces:
        Query<'w, 's, &'static RigidBody, (With<DebrisPiece>, Without<Sleeping>, Without<Frozen>)>,
}

impl AwakePieces<'_, '_> {
    pub(crate) fn count(&self) -> usize {
        self.pieces.iter().filter(|body| body.is_dynamic()).count()
    }
}

/// A frozen piece, in frozen island `island` of [`FrozenIslands`], at the pose bits it froze at.
#[derive(Component, Debug)]
pub(crate) struct Frozen {
    island: u64,
    pose: [u32; 7],
}

#[cfg(test)]
impl Frozen {
    /// A marker in no island, for a reader's test that never thaws it.
    pub(crate) fn fixture() -> Self {
        Self {
            island: u64::MAX,
            pose: [0; 7],
        }
    }
}

fn pose_bits(position: &Position, rotation: &Rotation) -> [u32; 7] {
    let (p, r) = (position.0, rotation.0);
    [p.x, p.y, p.z, r.x, r.y, r.z, r.w].map(f32::to_bits)
}

/// A frozen island: its pieces, in entity order, their colliders, and the colliders they touched
/// as it froze.
struct Island {
    pieces: Vec<Entity>,
    own: Vec<Entity>,
    touched: Vec<Entity>,
}

/// What became of a collider a frozen island depends on, judged at the next thaw.
#[derive(Clone, Copy)]
enum Change {
    /// It went, was disabled or turned sensor, or its body was disabled.
    Lost,
    /// Its attachment, or its body's type, changed from this body.
    Attachment(Entity),
    /// It was re-posed, reshaped or re-layered in place.
    InPlace,
}

/// Every frozen island, the colliders each depends on, and what changed for them since the last
/// thaw.
#[derive(Resource, Default)]
pub(crate) struct FrozenIslands {
    next: u64,
    islands: BTreeMap<u64, Island>,
    by_collider: EntityHashMap<Vec<u64>>,
    changed: Vec<(Entity, Change)>,
    /// Islands game code pushed a piece of ([`Loads`]).
    loaded: Vec<u64>,
}

impl FrozenIslands {
    fn note(&mut self, collider: Entity, change: Change) {
        if self.by_collider.contains_key(&collider) {
            self.changed.push((collider, change));
        }
    }

    /// A static body's collider re-posed, reshaped or re-layered in place since the last step.
    pub(super) fn changed_in_place(&mut self, collider: Entity) {
        self.note(collider, Change::InPlace);
    }
}

#[cfg(test)]
impl FrozenIslands {
    /// Each frozen island whose support no longer stands, and why: it touched nothing as it froze,
    /// or a collider it touched has gone, is disabled, is a sensor or is no enabled fixed body's.
    pub(crate) fn unsupported(&self, world: &World) -> Vec<(u64, &'static str)> {
        let disabled = |entity| {
            world.get::<Disabled>(entity).is_some()
                || world.get::<ColliderDisabled>(entity).is_some()
        };
        let mut lost = Vec::new();
        for (&id, island) in &self.islands {
            if island.touched.is_empty() {
                lost.push((id, "it rests on nothing"));
            }
            for &collider in &island.touched {
                if world.get_entity(collider).is_err() {
                    lost.push((id, "its support is gone"));
                } else if disabled(collider) {
                    lost.push((id, "its support is disabled"));
                } else if world.get::<Sensor>(collider).is_some() {
                    lost.push((id, "its support is a sensor"));
                } else if world.get::<ColliderOf>(collider).is_some_and(|of| {
                    disabled(of.body)
                        || world.get::<RigidBodyDisabled>(of.body).is_some()
                        || !world
                            .get::<RigidBody>(of.body)
                            .is_some_and(RigidBody::is_static)
                }) {
                    lost.push((id, "its support is not an enabled fixed body's"));
                }
            }
        }
        lost
    }
}

/// Pushes by game code on bodies that may be frozen: the island of a frozen piece pushed thaws at
/// the next step's thaw. Every game-code velocity write that can meet a frozen piece reports here:
/// the field and blast impulses (`construction::breakage`). The tank's hit impulses and the belt's
/// pushes write tanks and dynamic bodies only.
#[derive(SystemParam)]
pub(crate) struct Loads<'w, 's> {
    frozen: Query<'w, 's, &'static Frozen>,
    islands: ResMut<'w, FrozenIslands>,
}

impl Loads<'_, '_> {
    pub(crate) fn is_frozen(&self, body: Entity) -> bool {
        self.frozen.contains(body)
    }

    /// Game code just wrote `body`'s velocity.
    pub(crate) fn pushed(&mut self, body: Entity) {
        if let Ok(frozen) = self.frozen.get(body) {
            self.islands.loaded.push(frozen.island);
        }
    }
}

pub(crate) fn sim_plugin(app: &mut App) {
    app.init_resource::<FrozenIslands>()
        .add_observer(body_disabled)
        .add_observer(entity_disabled)
        .add_observer(collider_gone)
        .add_observer(collider_left)
        .add_observer(collider_disabled)
        .add_observer(collider_sensed)
        .add_systems(
            PhysicsSchedule,
            thaw.after(super::wake_on_static_moved)
                .before(PhysicsStepSystems::BroadPhase)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        )
        .add_systems(
            FixedPostUpdate,
            freeze
                .after(PhysicsSystems::Writeback)
                .after(crate::construction::breakage::SplitSet)
                .before(crate::state::SimPhase::Publish)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        );
}

/// A body disabled: none of its colliders holds anything up.
fn body_disabled(
    disabled: On<Add<RigidBodyDisabled>>,
    colliders: Query<&RigidBodyColliders>,
    mut islands: ResMut<FrozenIslands>,
) {
    for collider in colliders.get(disabled.entity).into_iter().flatten() {
        islands.note(collider, Change::Lost);
    }
}

/// An entity disabled whole: a collider, or a body with its colliders.
fn entity_disabled(
    disabled: On<Add<Disabled>>,
    colliders: Query<&RigidBodyColliders, Allow<Disabled>>,
    mut islands: ResMut<FrozenIslands>,
) {
    islands.note(disabled.entity, Change::Lost);
    for collider in colliders.get(disabled.entity).into_iter().flatten() {
        islands.note(collider, Change::Lost);
    }
}

/// A collider going, with a body or without one.
fn collider_gone(gone: On<Discard<ColliderMarker>>, mut islands: ResMut<FrozenIslands>) {
    islands.note(gone.entity, Change::Lost);
}

/// A collider leaving its body, despawned or rehomed. Every `Insert<RigidBody>`, a body type switch
/// included, re-inserts `ColliderOf` on the colliders in the body's hierarchy (Avian's
/// `on_collider_body_changed::<RigidBody, true>`), so the thaw checks where the collider is then.
fn collider_left(
    left: On<Discard<ColliderOf>>,
    of: Query<&ColliderOf>,
    mut islands: ResMut<FrozenIslands>,
) {
    let body = of
        .get(left.entity)
        .expect("a discarded ColliderOf is on its collider in its own Discard observer")
        .body;
    islands.note(left.entity, Change::Attachment(body));
}

fn collider_disabled(disabled: On<Add<ColliderDisabled>>, mut islands: ResMut<FrozenIslands>) {
    islands.note(disabled.entity, Change::Lost);
}

/// A sensor holds nothing up.
fn collider_sensed(sensed: On<Add<Sensor>>, mut islands: ResMut<FrozenIslands>) {
    islands.note(sensed.entity, Change::Lost);
}

/// The bodies that can make contacts in this step, and what their colliders can touch in it
/// (module doc, reach).
#[derive(SystemParam)]
struct Reach<'w, 's> {
    /// Avian keeps an island node on each enabled body that is not static.
    movers: Query<'w, 's, Entity, (With<BodyIslandNode>, Without<Sleeping>)>,
    bodies: Query<
        'w,
        's,
        (
            &'static LinearVelocity,
            &'static RigidBodyColliders,
            Option<&'static CollisionMargin>,
        ),
    >,
    /// Colliders that can make a contact, at their placed poses, with the bounds Avian's queries
    /// test them by (`Collider` requires `CollisionLayers` and `ColliderAabb`): a sensor or a
    /// disabled collider makes none.
    solids: Query<
        'w,
        's,
        (
            &'static Collider,
            &'static Position,
            &'static Rotation,
            Option<&'static CollisionMargin>,
            &'static CollisionLayers,
            &'static ColliderAabb,
        ),
        (Without<Sensor>, Without<ColliderDisabled>),
    >,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    trees: Res<'w, ColliderTrees>,
    /// The coming step's: Avian's own clock in its step, the fixed clock after it.
    time: Res<'w, Time>,
}

/// Bounds and the layers of the collider they bound: a mover's swept box, or a kept collider's
/// `ColliderAabb`.
type Solid = (ColliderAabb, CollisionLayers);

/// Whether a kept collider's `bounds` meet one of a mover's `swept` boxes whose layers interact
/// with its `layers`.
fn meets(swept: &[Solid], (bounds, layers): Solid) -> bool {
    swept
        .iter()
        .any(|(reach, source)| source.interacts_with(layers) && bounds.intersects(reach))
}

/// The merged bounds of `solids`, or `None` for none. A merge is a min and a max per axis, so the
/// union is the same in any order and grouping.
fn union(solids: &[Solid]) -> Option<ColliderAabb> {
    (solids.iter())
        .map(|&(bounds, _)| bounds)
        .reduce(ColliderAabb::merged)
}

/// One system's reach work: the bodies it evaluated, the collider-tree queries it cast, and the
/// bodies that reached a kept one.
#[derive(Default)]
struct Tally {
    movers: u64,
    queries: u64,
    finds: u64,
}

impl Tally {
    fn absorb(&mut self, other: Tally) {
        self.movers += other.movers;
        self.queries += other.queries;
        self.finds += other.finds;
    }

    fn report(&self, stages: &Stages) {
        stages.add(Work::ReachMovers, self.movers);
        stages.add(Work::ReachQueries, self.queries);
        stages.add(Work::ReachFinds, self.finds);
    }
}

impl Reach<'_, '_> {
    /// The awake bodies that are not static.
    fn movers(&self) -> Vec<Entity> {
        self.movers.iter().collect()
    }

    /// `collider`'s bounds and layers, or `None` for one outside [`Reach::solids`].
    fn solid(&self, collider: Entity) -> Option<Solid> {
        (self.solids.get(collider).ok()).map(|(.., layers, bounds)| (*bounds, *layers))
    }

    /// `body`'s swept boxes, into `swept`: each solid collider with nonempty masks, its shape's
    /// bounds at its pose grown by the step's travel and its margin (module doc, reach). Their
    /// union, or `None` for a body that can contact nothing. Read from the pose, not from the
    /// collider's `ColliderAabb`: a pose written since the last step reaches that only in this
    /// step's broad phase, after the thaw (`collider_tree/update.rs`,
    /// `update_moved_collider_aabbs`).
    fn swept(&self, body: Entity, swept: &mut Vec<Solid>) -> Option<ColliderAabb> {
        swept.clear();
        let Ok((linear, colliders, body_margin)) = self.bodies.get(body) else {
            return None; // A disabled body, or one with no collider, touches nothing.
        };
        let travel = linear.length() * self.time.delta_secs();
        for collider in colliders.iter() {
            let Ok((shape, at, turn, margin, layers, _)) = self.solids.get(collider) else {
                continue; // Outside `solids`.
            };
            if layers.memberships == LayerMask::NONE || layers.filters == LayerMask::NONE {
                continue; // An empty mask interacts with no partner.
            }
            let margin = margin.or(body_margin).map_or(0.0, |margin| margin.0);
            swept.push((
                shape
                    .aabb(at.0, *turn, 0.0)
                    .grow(Vec3::splat(travel + margin)),
                *layers,
            ));
        }
        union(swept)
    }

    /// `test` for each of `bodies` with a contactable collider, given its swept boxes and their
    /// union: it adds what they reach to its run's set and says whether they reached anything.
    /// Past [`REACH_SERIAL_BODIES`] the bodies split over the compute pool, each worker keeping
    /// its own set and box buffer; the union of the sets and the summed tally are the same for
    /// any split.
    fn each<T: Ord + Send + 'static>(
        &self,
        bodies: &[Entity],
        test: impl Fn(&[Solid], ColliderAabb, &mut BTreeSet<T>, &mut Tally) -> bool + Sync,
    ) -> (BTreeSet<T>, Tally) {
        use bevy::tasks::{ComputeTaskPool, ParallelSlice};
        let run = |chunk: &[Entity]| {
            let (mut reached, mut tally, mut swept) =
                (BTreeSet::new(), Tally::default(), Vec::new());
            for &body in chunk {
                tally.movers += 1;
                if let Some(union) = self.swept(body, &mut swept)
                    && test(&swept, union, &mut reached, &mut tally)
                {
                    tally.finds += 1;
                }
            }
            (reached, tally)
        };
        if bodies.len() <= REACH_SERIAL_BODIES {
            return run(bodies);
        }
        let mut out = (BTreeSet::new(), Tally::default());
        for (mut reached, tally) in
            bodies.par_splat_map(ComputeTaskPool::get(), None, |_, chunk| run(chunk))
        {
            out.0.append(&mut reached);
            out.1.absorb(tally);
        }
        out
    }

    /// The frozen pieces passing `keep` with a solid collider that a solid collider of one of
    /// `bodies` could make a contact with in this step (module doc, reach): one query of Avian's
    /// static tree per body.
    ///
    /// THE STATIC TREE HOLDS EVERY PIECE THE REACH CAN STILL FREE. A frozen piece is a static
    /// body, and Avian keeps every enabled collider of a static body in its static tree, moving it
    /// there as the body's type switches (`collider_tree/update.rs`, the `Insert<RigidBody>`
    /// observer). Every piece collider is the piece itself or has `ChildOf`, asserted where
    /// [`freeze`]'s `bounds` closure walks each piece's colliders. A body type switch re-attaches
    /// it and [`collider_left`] notes it: its island thaws by support before the reach, and what
    /// the reach finds of it decides nothing. That rests on every frozen piece having a collider
    /// indexed: an island is linked by its pieces' contacts, one that touches nothing never
    /// freezes, and the freeze indexes each of its pieces' colliders as its own.
    ///
    /// A BODY'S ONE QUERY FINDS WHAT A QUERY PER SWEPT BOX WOULD. The tree reports every collider
    /// held in a leaf whose box meets the box asked, and each collider's box in the tree contains
    /// its `ColliderAabb` (Avian grows the tree box as it writes the bounds), both by inclusive
    /// comparisons. Each swept box lies inside their union, so the union's query reports every
    /// collider whose `ColliderAabb` meets one of them; keeping those whose `ColliderAabb` meets
    /// one by the same test keeps exactly them.
    fn frozen(
        &self,
        bodies: &[Entity],
        keep: impl Fn(Entity) -> bool + Sync,
    ) -> (BTreeSet<Entity>, Tally) {
        let tree = &self.trees.static_tree;
        self.each(bodies, |swept, union, reached, tally| {
            tally.queries += 1;
            let mut found = false;
            tree.aabb_traverse(union.into(), |proxy| {
                let collider = tree
                    .get_proxy(proxy)
                    .expect("a traversed proxy is its tree's")
                    .collider;
                let &ColliderOf { body } = self.collider_of.get(collider).expect(
                    "a static-tree collider is attached and enabled: Avian moves one that loses \
                     its body to the standalone tree and drops one disabled whole",
                );
                if keep(body)
                    && self
                        .solid(collider)
                        .is_some_and(|target| meets(swept, target))
                {
                    found = true;
                    reached.insert(body);
                }
                true
            });
            found
        })
    }

    /// Candidate islands met by a mover's swept boxes. The tick's index prunes merged bounds;
    /// each retained leaf uses the exact collider and mutual-layer tests.
    fn islands(
        &self,
        bodies: &[Entity],
        candidates: Vec<(u32, ColliderAabb, &[Solid])>,
    ) -> (BTreeSet<u32>, Tally) {
        if bodies.is_empty() {
            // Skip the index build; `each` owns the empty result.
            return (BTreeSet::new(), Tally::default());
        }
        // The index's branch topology depends on all candidates, so it is built serially; the
        // queries split as [`Reach::each`] does. DERIVED: O(n log n) in candidate islands, not
        // capped by FREEZE_PIECE_BUDGET. MEASURED on the hosted two-core server: 0.28 to 0.33 µs
        // a leaf, 5 to 8 µs a tick over E3.
        let index = Bvh::from_iter(
            default(),
            candidates
                .iter()
                .enumerate()
                .map(|(i, (_, bounds, _))| (i, Aabb::new(bounds.min, bounds.max))),
        );
        self.each(bodies, |swept, union, reached, _| {
            let mut found = false;
            for leaf in index.intersect_aabb(&Aabb::new(union.min, union.max)) {
                let (island, _, solids) = candidates[leaf as usize];
                if solids.iter().any(|&target| meets(swept, target)) {
                    found = true;
                    reached.insert(island);
                }
            }
            found
        })
    }
}

#[derive(SystemParam)]
struct Freeze<'w, 's> {
    sleeping: Query<
        'w,
        's,
        (
            Entity,
            &'static BodyIslandNode,
            &'static RigidBodyColliders,
            (Ref<'static, Position>, Ref<'static, Rotation>),
            (Ref<'static, LinearVelocity>, Ref<'static, AngularVelocity>),
        ),
        (With<DebrisPiece>, With<Sleeping>, Without<Frozen>),
    >,
    links: Query<'w, 's, (Has<ChildOf>, Has<CollisionMargin>), Allow<Disabled>>,
    physics: Res<'w, PhysicsIslands>,
    graph: Res<'w, ContactGraph>,
    islands: ResMut<'w, FrozenIslands>,
    reach: Reach<'w, 's>,
    last_step: Res<'w, LastPhysicsTick>,
    tick: SystemChangeTick,
    stages: Option<Res<'w, Stages>>,
    /// Each worker's sleeping membership and the islands written since the step.
    gathered: Local<'s, Parallel<(BTreeMap<u32, Vec<Entity>>, BTreeSet<u32>)>>,
}

/// One candidate island's pieces and solid colliders.
struct Gathered {
    /// Ascending, by [`Gathered::of`], its one constructor: `support` binary-searches them.
    pieces: Vec<Entity>,
    solids: Vec<Solid>,
}

impl Gathered {
    fn of(mut pieces: Vec<Entity>) -> Self {
        pieces.sort_unstable();
        Self {
            pieces,
            solids: Vec::new(),
        }
    }
}

/// What [`freeze`] found holding one candidate island.
enum Support {
    /// Nothing held it: no evidence of support.
    Nothing,
    /// Its pieces' colliders, and the colliders holding them, sorted and deduplicated.
    Held {
        own: Vec<Entity>,
        touched: Vec<Entity>,
    },
}

/// Freeze every sleeping island of loose pieces that touches fixed matter, that no mover reaches
/// and that nothing has woken since the step, within the tick's budget (module doc). Gathering
/// the sleeping pieces, the reach and each candidate's support read only the step's state; the
/// budget applies after them in island order, then the switches in pose order.
fn freeze(p: Freeze, mut commands: Commands) {
    let Freeze {
        sleeping,
        links,
        physics,
        graph,
        mut islands,
        reach,
        last_step,
        tick,
        stages,
        mut gathered,
    } = p;
    let since_step = |at: Tick| at.is_newer_than(last_step.0, tick.this_run());
    let parts = &*gathered;
    sleeping
        .par_iter()
        .for_each(|(piece, node, _, (at, turn), (linear, angular))| {
            let id = node.island_id().0;
            let written = [
                at.last_changed(),
                turn.last_changed(),
                linear.last_changed(),
                angular.last_changed(),
            ];
            parts.scope(|(members, woken)| {
                members.entry(id).or_default().push(piece);
                if written.into_iter().any(since_step) {
                    woken.insert(id);
                }
            });
        });
    let mut members: BTreeMap<u32, Vec<Entity>> = BTreeMap::new();
    let mut woken = BTreeSet::new();
    for (part, written) in gathered.iter_mut() {
        for (id, mut found) in std::mem::take(part) {
            members.entry(id).or_default().append(&mut found);
        }
        woken.append(written);
    }
    let mut visits = members.values().map(Vec::len).sum::<usize>() as u64;
    // A sleeping island with any other body keeps every piece of it.
    members.retain(|&id, asleep| {
        let island = physics
            .get(IslandId(id))
            .expect("a sleeping body's island exists");
        !woken.contains(&id) && island.body_count() as usize == asleep.len()
    });
    // Support first, in one pass with the bounds, cost the freeze 25 to 59 µs a tick more besides
    // its reach on the hosted two-core server (MEASURED over E3's three trajectories,
    // `.agents/scratch/hosted-pricing-2026-12-17.md`).
    let bounds = |pieces: Vec<Entity>| {
        let mut island = Gathered::of(pieces);
        for &piece in &island.pieces {
            let (_, _, colliders, ..) = sleeping.get(piece).expect("a sleeping island's piece");
            let (_, body_margin) = links.get(piece).expect("a sleeping island's piece");
            for collider in colliders.iter() {
                let (child, margin) = links.get(collider).expect("a body's collider exists");
                assert!(
                    collider == piece || child,
                    "a piece's collider is the piece itself \
                     (`net::debris_stress::release_breaches`) or its child \
                     (`construction::breakage::spawn_prepared` gives fresh and rehomed colliders \
                     alike `ChildOf`), so Avian re-inserts ColliderOf at each body type switch and \
                     the support thaw sees it before the static-only reach (`Reach::frozen`)"
                );
                assert!(
                    margin || !body_margin,
                    "a piece's body carries no CollisionMargin its colliders lack: neither piece \
                     spawn (`construction::breakage::spawn_prepared`, \
                     `net::debris_stress::release_breaches`) gives a piece a margin, and the reach \
                     tests a kept piece by its colliders' own (module doc, reach)"
                );
                if let Some(solid) = reach.solid(collider) {
                    island.solids.push(solid);
                }
            }
        }
        island
    };
    let support = |island: &Gathered| {
        let pieces = &island.pieces;
        let (mut own, mut touched) = (Vec::new(), Vec::new());
        for &piece in pieces.iter() {
            let (_, _, colliders, ..) = sleeping.get(piece).expect("a sleeping island's piece");
            for collider in colliders.iter() {
                own.push(collider);
                for pair in graph.contact_pairs_with(collider) {
                    if !pair.is_touching() || !pair.generates_constraints() {
                        continue;
                    }
                    let (other, body) = if pair.collider1 == collider {
                        (pair.collider2, pair.body2)
                    } else {
                        (pair.collider1, pair.body1)
                    };
                    if body.is_none_or(|body| pieces.binary_search(&body).is_err()) {
                        touched.push(other);
                    }
                }
            }
        }
        if touched.is_empty() {
            Support::Nothing
        } else {
            touched.sort_unstable();
            touched.dedup();
            Support::Held { own, touched }
        }
    };
    use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut};
    let mut members: Vec<_> = members.into_iter().collect();
    let mut candidates: Vec<(u32, Gathered)> = if members.is_empty() {
        Vec::new()
    } else {
        members
            .par_splat_map_mut(ComputeTaskPool::get(), None, |_, chunk| {
                chunk
                    .iter_mut()
                    .map(|(id, pieces)| (*id, bounds(std::mem::take(pieces))))
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect()
    };
    // An island with no solid collider is in no mover's reach.
    let reachable: Vec<_> = candidates
        .iter()
        .filter_map(|(id, island)| Some((*id, union(&island.solids)?, island.solids.as_slice())))
        .collect();
    let (reached, tally) = if reachable.is_empty() {
        (BTreeSet::new(), Tally::default())
    } else {
        let movers = reach.movers();
        visits += movers.len() as u64;
        reach.islands(&movers, reachable)
    };
    // A reached island would thaw at the next step.
    candidates.retain(|(id, _)| !reached.contains(id));
    let supports = if candidates.is_empty() {
        Vec::new()
    } else {
        candidates.par_splat_map(ComputeTaskPool::get(), None, |_, chunk| {
            chunk
                .iter()
                .map(|(_, island)| support(island))
                .collect::<Vec<_>>()
        })
    };
    let mut froze = 0;
    let mut switches = Vec::new();
    for ((_, island), support) in candidates.into_iter().zip(supports.into_iter().flatten()) {
        let pieces = island.pieces;
        if froze > 0 && froze + pieces.len() > FREEZE_PIECE_BUDGET {
            break;
        }
        let (own, touched) = match support {
            Support::Nothing => continue,
            Support::Held { own, touched } => (own, touched),
        };
        froze += pieces.len();
        let id = islands.next;
        islands.next += 1;
        for &collider in own.iter().chain(&touched) {
            islands.by_collider.entry(collider).or_default().push(id);
        }
        switches.extend(pieces.iter().map(|&piece| {
            let (.., (at, turn), _) = sleeping.get(piece).expect("a sleeping island's piece");
            (pose_bits(&at, &turn), piece, id)
        }));
        islands.islands.insert(
            id,
            Island {
                pieces,
                own,
                touched,
            },
        );
    }
    // Pose order, the entity only breaking a tie (module doc, ORDER).
    switches.sort_unstable_by_key(|&(pose, piece, _)| (pose, piece));
    for (pose, piece, island) in switches {
        // ADR-0014 exception (module doc). Static before `Sleeping` goes, so the wake its
        // removal queues finds the piece outside its island.
        commands
            .entity(piece)
            .insert((
                RigidBody::Static,
                LinearVelocity::ZERO,
                AngularVelocity::ZERO,
                Frozen { island, pose },
            ))
            .remove::<Sleeping>();
    }
    if let Some(stages) = stages.as_deref() {
        stages.add(Work::FrozePieces, froze as u64);
        stages.add(Work::FreezeVisits, visits);
        tally.report(stages);
    }
}

#[derive(SystemParam)]
struct Thaw<'w, 's> {
    islands: ResMut<'w, FrozenIslands>,
    /// Disabled pieces too: a disabled piece thaws with its island, so it comes back enabled as
    /// the dynamic body Avian returns to an island and the solver as `Disabled` goes
    /// (`dynamics/solver/islands/mod.rs`, `dynamics/solver/solver_body/plugin.rs`).
    frozen: Query<'w, 's, (&'static Frozen, &'static Position, &'static Rotation), Allow<Disabled>>,
    attached: Query<'w, 's, &'static ColliderOf>,
    disabled: Query<'w, 's, (), With<ColliderDisabled>>,
    bodies: Query<'w, 's, &'static RigidBody, Without<RigidBodyDisabled>>,
    reach: Reach<'w, 's>,
    stages: Option<Res<'w, Stages>>,
}

/// Thaw every frozen island losing support, pushed or reached (module doc).
fn thaw(p: Thaw, mut commands: Commands) {
    let Thaw {
        mut islands,
        frozen,
        attached,
        disabled,
        bodies,
        reach,
        stages,
    } = p;
    let changed = std::mem::take(&mut islands.changed);
    let loaded = std::mem::take(&mut islands.loaded);
    if islands.islands.is_empty() {
        return;
    }
    let mut visits = (changed.len() + loaded.len()) as u64;
    let mut tally = Tally::default();
    let holds = |collider: Entity, change: Change| match change {
        Change::Lost => false,
        Change::Attachment(body) => {
            attached.get(collider).is_ok_and(|of| of.body == body)
                && bodies.get(body).is_ok_and(RigidBody::is_static)
                && !disabled.contains(collider)
        }
        // A frozen piece's own collider holds while the piece's pose bits do (module doc): no game
        // code edits a loose piece's collider in place.
        Change::InPlace => attached.get(collider).is_ok_and(|of| {
            frozen
                .get(of.body)
                .is_ok_and(|(piece, at, turn)| piece.pose == pose_bits(at, turn))
        }),
    };
    let mut thawing = BTreeSet::new();
    for (collider, change) in changed {
        if !holds(collider, change) {
            thawing.extend(islands.by_collider.get(&collider).into_iter().flatten());
        }
    }
    let by_support = thawing.len();
    let mut by_load = 0;
    for island in loaded {
        // A push on an island an earlier cause in this thaw already frees counts once.
        if thawing.insert(island) {
            by_load += 1;
        }
    }
    let island_of = |piece: Entity| frozen.get(piece).expect("a reached frozen piece").0.island;
    let movers = reach.movers();
    visits += movers.len() as u64;
    let (reached, work) = reach.frozen(&movers, |body| frozen.contains(body));
    tally.absorb(work);
    let mut by_reach = 0;
    for piece in reached {
        if thawing.insert(island_of(piece)) {
            by_reach += 1;
        }
    }
    // Each piece freed is a mover in this step too, with whatever velocity a push gave it. A
    // piece's reach reads only its own pose and velocity, so the islands freed together are one
    // wave, evaluated together, and the thawed set is the same closure in any order.
    let mut releasing: Vec<u64> = thawing.iter().copied().collect();
    let mut pieces = Vec::new();
    while !releasing.is_empty() {
        let mut freed = Vec::new();
        for id in releasing.drain(..) {
            let island = islands
                .islands
                .remove(&id)
                .expect("a thawing island is frozen");
            for collider in island.own.iter().chain(&island.touched) {
                let ids = islands
                    .by_collider
                    .get_mut(collider)
                    .expect("an island's colliders are indexed");
                ids.retain(|other| *other != id);
                if ids.is_empty() {
                    islands.by_collider.remove(collider);
                }
            }
            // A piece gone since it froze has nothing to thaw.
            freed.extend(
                island
                    .pieces
                    .into_iter()
                    .filter(|&piece| frozen.contains(piece)),
            );
        }
        visits += freed.len() as u64;
        let (further, work) = reach.frozen(&freed, |body| {
            frozen
                .get(body)
                .is_ok_and(|(other, ..)| !thawing.contains(&other.island))
        });
        tally.absorb(work);
        for piece in further {
            let id = island_of(piece);
            if thawing.insert(id) {
                by_reach += 1;
                releasing.push(id);
            }
        }
        pieces.append(&mut freed);
    }
    // Frozen pose order, the entity only breaking a tie (module doc, ORDER).
    pieces.sort_unstable_by_key(|&piece| {
        let (frozen, ..) = frozen.get(piece).expect("a thawing piece is frozen");
        (frozen.pose, piece)
    });
    for &piece in &pieces {
        // The thaw takes over the body type: a thawed piece is dynamic whatever type it was given
        // while frozen (ADR-0014 exception, module doc).
        commands
            .entity(piece)
            .remove::<Frozen>()
            .insert(RigidBody::Dynamic);
    }
    if let Some(stages) = stages.as_deref() {
        stages.add(Work::ThawedPieces, pieces.len() as u64);
        stages.add(Work::ThawSupport, by_support as u64);
        stages.add(Work::ThawLoad, by_load as u64);
        stages.add(Work::ThawReach, by_reach as u64);
        stages.add(Work::FreezeVisits, visits);
        tally.report(stages);
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::Layer;
    use crate::debris::tests::{SIDE, piece, settling, slab};

    /// Fixture gravity, m/s².
    const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

    fn is_frozen(app: &App, piece: Entity) -> bool {
        app.world().get::<Frozen>(piece).is_some()
    }

    /// Avian's contact tolerance, m.
    fn tolerance(app: &App) -> f32 {
        let world = app.world();
        world.resource::<NarrowPhaseConfig>().contact_tolerance
            * world.resource::<PhysicsLengthUnit>().0
    }

    /// Run until every one of `pieces` is frozen, at most 10 s; the updates it took.
    fn until_frozen(app: &mut App, pieces: &[Entity]) -> u32 {
        1 + (0..crate::sim_tick::seconds(10))
            .find(|_| {
                app.update();
                pieces.iter().all(|&piece| is_frozen(app, piece))
            })
            .expect("the pieces came to rest and froze within 10 s")
    }

    /// `n` pieces stacked on a top at `top`, at `x` (fixture data).
    fn stack(app: &mut App, x: f32, top: f32, n: usize) -> Vec<Entity> {
        (0..n)
            .map(|level| piece(app, Vec3::new(x, top + SIDE * (level as f32 + 0.5), 0.0)))
            .collect()
    }

    /// [`mover`]'s width and depth, m (fixture data).
    const MOVER_WIDTH: f32 = 0.6;

    /// A box [`MOVER_WIDTH`] wide and deep and 0.4 m tall, 1000 kg/m³ dense (fixture data).
    fn mover_box() -> (Collider, ColliderDensity) {
        (
            Collider::cuboid(MOVER_WIDTH, 0.4, MOVER_WIDTH),
            ColliderDensity(1000.0),
        )
    }

    /// A hovering [`mover_box`] body at `at`, sliding along +x at `speed`.
    fn mover(app: &mut App, at: Vec3, speed: f32) -> EntityWorldMut<'_> {
        app.world_mut().spawn((
            Position(at),
            Rotation::default(),
            RigidBody::Dynamic,
            GravityScale(0.0),
            mover_box(),
            LinearVelocity(Vec3::X * speed),
        ))
    }

    /// Where a [`mover`] stands `gap` m to −x of a piece centred on the y axis on a slab topped at
    /// 0, its bottom 0.25 m over the slab (fixture data).
    fn beside(gap: f32) -> Vec3 {
        Vec3::new(-(SIDE / 2.0 + gap + MOVER_WIDTH / 2.0), 0.45, 0.0)
    }

    /// A [`mover`] at [`beside`].
    fn mover_beside(app: &mut App, gap: f32, speed: f32) -> EntityWorldMut<'_> {
        mover(app, beside(gap), speed)
    }

    /// Every frozen island touched something as it froze, and all of it stands: it exists, is
    /// enabled and is fixed.
    fn assert_supported(app: &App) {
        let world = app.world();
        let lost = world.resource::<FrozenIslands>().unsupported(world);
        assert!(
            lost.is_empty(),
            "a frozen island lost its support: {lost:?}"
        );
    }

    /// A FROZEN PIECE ALWAYS HAS SUPPORT: a stack of two frozen on a slab (the child collider of a
    /// static root) thaws whole in the update after the slab goes, goes with its root, is
    /// disabled, turns sensor, is reshaped or re-layered in place, moves with its root, leaves its
    /// root for a dynamic body, or its root turns dynamic or is disabled, and falls; every update,
    /// every frozen island still rests on what it froze on. A mutant that drops any one support
    /// check leaves the stack hanging static where the slab was. The stack froze as one island:
    /// the upper piece, settling, reached the lower one.
    #[test]
    fn a_frozen_piece_always_has_support() {
        type Change = fn(&mut World, Entity, Entity);
        let changes: [(&str, Change); 12] = [
            ("goes", |world, slab, _| {
                world.despawn(slab);
            }),
            ("goes with its root", |world, _, root| {
                world.despawn(root);
            }),
            ("is disabled", |world, slab, _| {
                world.entity_mut(slab).insert(ColliderDisabled);
            }),
            ("is disabled whole", |world, slab, _| {
                world.entity_mut(slab).insert(Disabled);
            }),
            ("turns sensor", |world, slab, _| {
                world.entity_mut(slab).insert(Sensor);
            }),
            ("is reshaped", |world, slab, _| {
                *world.get_mut::<Collider>(slab).unwrap() = Collider::cuboid(20.0, 0.2, 20.0);
            }),
            ("is re-layered", |world, slab, _| {
                world
                    .entity_mut(slab)
                    .insert(CollisionLayers::new([Layer::Terrain], LayerMask::NONE));
            }),
            ("moves with its root", |world, _, root| {
                world.get_mut::<Position>(root).unwrap().0 += Vec3::NEG_Y;
            }),
            ("leaves its root", |world, slab, root| {
                let at = *world.get::<Position>(root).unwrap();
                let body = world
                    .spawn((Transform::from_translation(at.0), at, RigidBody::Dynamic))
                    .id();
                world.entity_mut(slab).insert(ChildOf(body));
            }),
            ("its root turns dynamic", |world, _, root| {
                world.entity_mut(root).insert(RigidBody::Dynamic);
            }),
            ("its root is disabled", |world, _, root| {
                world.entity_mut(root).insert(RigidBodyDisabled);
            }),
            ("its root is disabled whole", |world, _, root| {
                world.entity_mut(root).insert(Disabled);
            }),
        ];
        for (change, apply) in changes {
            let mut app = settling(GRAVITY);
            let at = Vec3::Y * 0.5;
            let root = app
                .world_mut()
                .spawn((
                    Transform::from_translation(at),
                    Position(at),
                    RigidBody::Static,
                ))
                .id();
            let support = app
                .world_mut()
                .spawn((
                    ChildOf(root),
                    Transform::IDENTITY,
                    Collider::cuboid(20.0, 1.0, 20.0),
                    CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
                ))
                .id();
            let pieces = stack(&mut app, 0.0, 1.0, 2);
            until_frozen(&mut app, &pieces);
            assert_supported(&app);
            let island = |app: &App, piece| app.world().get::<Frozen>(piece).unwrap().island;
            assert_eq!(island(&app, pieces[0]), island(&app, pieces[1]));
            let top = app.world().get::<Position>(pieces[1]).unwrap().0.y;
            apply(app.world_mut(), support, root);
            app.update();
            for &piece in &pieces {
                assert!(!is_frozen(&app, piece), "thawed as its support {change}");
                assert!(app.world().get::<RigidBody>(piece).unwrap().is_dynamic());
            }
            for _ in 0..16 {
                app.update();
                assert_supported(&app);
            }
            assert!(
                app.world().get::<Position>(pieces[1]).unwrap().0.y < top - 0.05,
                "the stack falls as its support {change}"
            );
        }
    }

    /// A FROZEN PIECE WHOSE POSE IS WRITTEN THAWS, AND ONE WRITTEN WITH ITS OWN BITS STAYS: a
    /// stack frozen on a slab keeps frozen through a write of the pose its upper piece holds and a
    /// rescale of that piece's collider to its own scale, as Avian's own writes are, and thaws
    /// whole in the update after a write that moves that piece without velocity; the piece put up
    /// falls back. A thaw that ignored a frozen piece's own collider would leave it hanging where
    /// it was put; one that took every write for a move, or Avian's rescale for a reshape, would
    /// thaw it on Avian's writes, as each body type switch rescales (module doc).
    #[test]
    fn a_frozen_piece_whose_pose_is_written_thaws() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let pieces = stack(&mut app, 0.0, 0.0, 2);
        until_frozen(&mut app, &pieces);
        let moved = pieces[1];
        let held = *app.world().get::<Position>(moved).unwrap();
        *app.world_mut().get_mut::<Position>(moved).unwrap() = held;
        let mut collider = app.world_mut().get_mut::<Collider>(moved).unwrap();
        let scale = collider.scale();
        collider.set_scale(scale, 10);
        app.update();
        app.update();
        for &piece in &pieces {
            assert!(
                is_frozen(&app, piece),
                "a write of its own pose, or Avian's rescale of its collider, moves nothing"
            );
        }
        // Fixture: 0.3 m up, without velocity.
        app.world_mut().get_mut::<Position>(moved).unwrap().0 += Vec3::Y * 0.3;
        app.update();
        for &piece in &pieces {
            assert!(!is_frozen(&app, piece), "the whole island thawed");
        }
        for _ in 0..32 {
            app.update();
        }
        assert!(
            app.world().get::<Position>(moved).unwrap().0.y < held.0.y + 0.25,
            "the piece put up falls back"
        );
    }

    /// A FROZEN PIECE IGNORES A MOVER WHOSE LAYERS FORBID THEIR CONTACT: a reach that drops either
    /// direction of the layer test, or pools a body's layers across its colliders, thaws it.
    #[test]
    fn a_mover_without_mutual_contact_permission_does_not_thaw_a_piece() {
        for (case, source) in [
            (
                "source refuses target",
                CollisionLayers::new([Layer::Vehicle], [Layer::Terrain]),
            ),
            (
                "target refuses source",
                CollisionLayers::new([Layer::Armor], LayerMask::ALL),
            ),
        ] {
            // The cases rest on the shipped piece layers: the near collider is refused, and the
            // permitting one would be admitted, so a pooled or one-way reach has something to find.
            let target = crate::construction::breakage::piece_layers();
            let permitting = CollisionLayers::new([Layer::Vehicle], LayerMask::ALL);
            assert!(!source.interacts_with(target), "{case}: premise");
            assert!(permitting.interacts_with(target), "{case}: premise");
            let mut app = settling(GRAVITY);
            slab(&mut app, 0.0);
            let rubble = piece(&mut app, Vec3::Y * (SIDE / 2.0));
            until_frozen(&mut app, &[rubble]);
            // Fixture: the hovering box crosses the cube from a 3 cm gap at 4 m/s.
            let body = mover_beside(&mut app, 0.03, 4.0).insert(source).id();
            // Fixture: a permitting collider 2 m aside cannot lend its layers to the near one.
            app.world_mut().spawn((
                ChildOf(body),
                Transform::from_xyz(0.0, 0.0, 2.0),
                Collider::cuboid(SIDE, SIDE, SIDE),
                permitting,
            ));
            // Fixture: enough fixed updates to cross the cube, including its far face.
            for update in 0..16 {
                app.update();
                assert!(
                    app.world()
                        .resource::<ContactGraph>()
                        .get(body, rubble)
                        .is_none(),
                    "{case}: the masks forbid a contact pair"
                );
                assert!(
                    is_frozen(&app, rubble),
                    "{case}, update {update}: a non-contacting mover must leave the piece frozen"
                );
            }
        }
    }

    /// A PIECE WITHIN REACH OF A MOVING BODY IS AWAKE BEFORE CONTACT: a hovering body kept awake at
    /// rest beside a piece on the ground, a tank's stand-in (no piece) or a loose piece, which the
    /// piece freezes beside, pushed towards it slow or fast on the update the piece first reads
    /// frozen, finds it dynamic in every step that solves a contact between them and moving in the
    /// first update the two touch; the slow push moves it on. A contact with a static piece meets
    /// infinite mass. The gap is past Avian's contact tolerance and inside the step's travel at
    /// either speed: a mutant that drops the reach thaw, or the reach's travel, reds this. The push
    /// on the first frozen update holds the reach to a piece frozen in the last tick, which the
    /// static tree holds from the moment the piece turns static (`Reach::frozen`). The fast push's
    /// follow-through needs a velocity-based speculative contact, which Avian 0.8 makes opt-in
    /// (`SpeculativeCcd`) and the game has not decided for its bodies (#371): without one that
    /// step carries the mover through the piece.
    #[test]
    fn a_piece_within_reach_of_a_moving_body_is_awake_before_contact() {
        // Fixture: a 3 cm gap; a slow push, and one whose step carries the mover's front past the
        // piece's far face by half the mover's width, so the two overlap at the step's end.
        let gap = 0.03;
        let fast = (gap + SIDE + MOVER_WIDTH / 2.0) / crate::sim_tick::SIM_STEP.dt();
        for (speed, follows_through) in [(4.0, true), (fast, false)] {
            for mover_is_a_piece in [false, true] {
                let case = format!("{speed} m/s, mover a piece: {mover_is_a_piece}");
                let mut app = settling(GRAVITY);
                let tolerance = tolerance(&app);
                let dt = app
                    .world()
                    .resource::<Time<Fixed>>()
                    .timestep()
                    .as_secs_f32();
                assert!(
                    tolerance < gap && gap < speed * dt,
                    "premise: the gap is past the contact tolerance and inside the step's travel"
                );
                slab(&mut app, 0.0);
                let rubble = piece(&mut app, Vec3::Y * (SIDE / 2.0));
                let mut body = mover_beside(&mut app, gap, 0.0);
                // Awake when pushed, so the push acts in the next step: a velocity written on a
                // sleeping body wakes it only in Avian's sleeping set, after the solver
                // (`wake_on_changed`), one step late.
                body.insert(SleepingDisabled);
                if mover_is_a_piece {
                    body.insert((
                        DebrisPiece,
                        CollisionLayers::new([Layer::Debris], LayerMask::ALL),
                    ));
                } else {
                    body.insert(CollisionLayers::new([Layer::Vehicle], LayerMask::ALL));
                }
                let body = body.id();
                // A body at rest beside it reaches nothing, so the piece freezes.
                until_frozen(&mut app, &[rubble]);
                let start = app.world().get::<Position>(rubble).unwrap().0;
                app.world_mut().get_mut::<LinearVelocity>(body).unwrap().0 = Vec3::X * speed;
                let first_touch = (0..crate::sim_tick::seconds(1)).find(|update| {
                    app.update();
                    let world = app.world();
                    let pair = world.resource::<ContactGraph>().get(body, rubble);
                    if pair.is_some_and(|(_, pair)| !pair.manifolds.is_empty()) {
                        assert!(
                            world.get::<RigidBody>(rubble).unwrap().is_dynamic(),
                            "update {update}: the step met the rubble static ({case})"
                        );
                    }
                    pair.is_some_and(|(edge, _)| edge.is_touching())
                });
                assert!(
                    first_touch.is_some(),
                    "the mover reached the rubble ({case})"
                );
                assert!(
                    app.world().get::<LinearVelocity>(rubble).unwrap().0.x > 0.0,
                    "the first touch moved it ({case})"
                );
                if !follows_through {
                    continue;
                }
                for _ in 0..32 {
                    app.update();
                }
                assert!(
                    app.world().get::<Position>(rubble).unwrap().0.x - start.x > 0.05,
                    "the rubble was pushed ({case})"
                );
            }
        }
    }

    /// A SPINNING OR ACCELERATING BODY MEETS NO FROZEN PIECE: a long hovering bar spinning about
    /// its centre, its end sweeping through a piece frozen on the ground, and a hovering body
    /// driven from rest at the piece by a constant acceleration, find it dynamic in every step that
    /// solves a contact with it, and move it. Neither rotation nor acceleration widens Avian's
    /// contact margin (module doc, reach): a body they carry into a frozen piece without a contact
    /// meets it at the next step's thaw, which reads the pose it reached. A reach that passed over
    /// a body with no linear velocity (the bar spins in place; the other starts at rest) meets
    /// this static.
    #[test]
    fn a_spinning_or_accelerating_body_meets_no_frozen_piece() {
        // Fixture: a 4 m bar at 15 rad/s, its end 30 m/s across the piece; a [`mover`] at rest
        // 0.1 m off under 2000 m/s², which its first step carries into the piece with no contact.
        let cases: [(&str, fn(&mut App) -> Entity); 2] = [
            ("a spinning bar", |app| {
                app.world_mut()
                    .spawn((
                        Position(Vec3::new(0.0, SIDE * 0.75, 0.0)),
                        Rotation::default(),
                        RigidBody::Dynamic,
                        GravityScale(0.0),
                        Collider::cuboid(0.2, 0.2, 4.0),
                        ColliderDensity(1000.0),
                        AngularVelocity(Vec3::Y * 15.0),
                        CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
                    ))
                    .id()
            }),
            ("an accelerating body", |app| {
                let at = Vec3::new(1.9 - SIDE / 2.0 - 0.1 - MOVER_WIDTH / 2.0, SIDE * 0.75, 0.0);
                mover(app, at, 0.0)
                    .insert((
                        ConstantLinearAcceleration(Vec3::X * 2000.0),
                        CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
                    ))
                    .id()
            }),
        ];
        for (case, spawn) in cases {
            let mut app = settling(GRAVITY);
            slab(&mut app, 0.0);
            let rubble = piece(&mut app, Vec3::new(1.9, SIDE / 2.0, 0.0));
            until_frozen(&mut app, &[rubble]);
            let start = app.world().get::<Position>(rubble).unwrap().0;
            let body = spawn(&mut app);
            let first_touch = (0..crate::sim_tick::seconds(1)).find(|update| {
                app.update();
                let world = app.world();
                let pair = world.resource::<ContactGraph>().get(body, rubble);
                if pair.is_some_and(|(_, pair)| !pair.manifolds.is_empty()) {
                    assert!(
                        world.get::<RigidBody>(rubble).unwrap().is_dynamic(),
                        "update {update}: the step met the rubble static ({case})"
                    );
                }
                pair.is_some_and(|(edge, _)| edge.is_touching())
            });
            assert!(first_touch.is_some(), "{case} reached the rubble");
            for _ in 0..16 {
                app.update();
            }
            assert!(
                app.world()
                    .get::<Position>(rubble)
                    .unwrap()
                    .0
                    .distance(start)
                    > 0.05,
                "{case} moved the rubble"
            );
        }
    }

    /// A BODY REACHES BY EACH OF ITS COLLIDERS, AND NOT BETWEEN THEM: a hovering body with two
    /// colliders 2 m apart, at rest over two pieces frozen on the ground, then sent down at them,
    /// thaws both in the step whose travel spans the gap, and leaves frozen a third piece under
    /// the gap between its colliders, inside their joint bounds but out of either collider's
    /// reach. A reach that tested one of the colliders leaves the piece under the other static as
    /// it is struck; one that tested their joint bounds thaws a piece no collider can touch in
    /// the step, which the freeze's saving relies on staying frozen.
    #[test]
    fn a_body_reaches_by_each_of_its_colliders_and_not_between_them() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        // Fixture: pieces under the body's colliders at x = ±1 m, and one under the gap.
        let [under_left, between, under_right] =
            [-1.0, 0.0, 1.0].map(|x| piece(&mut app, Vec3::new(x, SIDE / 2.0, 0.0)));
        let pieces = [under_left, between, under_right];
        until_frozen(&mut app, &pieces);
        // A gap over the pieces' tops of twice Avian's contact tolerance, which a body at rest does
        // not reach, and a speed that travels twice the gap in one step.
        let tolerance = tolerance(&app);
        let dt = app
            .world()
            .resource::<Time<Fixed>>()
            .timestep()
            .as_secs_f32();
        let gap = 2.0 * tolerance;
        let speed = 2.0 * gap / dt;
        let at = Vec3::Y * (SIDE + gap + SIDE / 2.0);
        let body = app
            .world_mut()
            .spawn((
                Transform::from_translation(at),
                Position(at),
                Rotation::default(),
                RigidBody::Dynamic,
                GravityScale(0.0),
            ))
            .id();
        for x in [-1.0, 1.0] {
            app.world_mut().spawn((
                ChildOf(body),
                Transform::from_xyz(x, 0.0, 0.0),
                Collider::cuboid(SIDE, SIDE, SIDE),
                ColliderDensity(1000.0),
                CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
            ));
        }
        app.update();
        app.update();
        for piece in pieces {
            assert!(
                is_frozen(&app, piece),
                "a body at rest over it reaches nothing"
            );
        }
        app.world_mut().get_mut::<LinearVelocity>(body).unwrap().0 = Vec3::NEG_Y * speed;
        app.update();
        assert!(
            !is_frozen(&app, under_left),
            "the left collider reached its piece"
        );
        assert!(
            !is_frozen(&app, under_right),
            "the right collider reached its piece"
        );
        assert!(
            is_frozen(&app, between),
            "no collider reaches the piece under the gap"
        );
    }

    /// A MOVER REACHES BY ITS COLLISION MARGIN: a hovering body at rest beside a piece frozen on a
    /// slab, its one collider a child, off the piece by more than Avian's contact tolerance and
    /// less than the tolerance and a margin together, touches it in the next update and finds it
    /// thawed, whether the margin is the child collider's own or its body's. Avian's contact
    /// reaches across either (module doc, reach): a reach that dropped the margin, or read only
    /// the collider's or only the body's, leaves the piece static as the contact is made.
    #[test]
    fn a_mover_reaches_by_its_collision_margin() {
        for on_body in [false, true] {
            let mut app = settling(GRAVITY);
            slab(&mut app, 0.0);
            let rubble = piece(&mut app, Vec3::Y * (SIDE / 2.0));
            until_frozen(&mut app, &[rubble]);
            // Fixture: a gap of twice the tolerance and a margin of twice the gap.
            let gap = 2.0 * tolerance(&app);
            let at = beside(gap);
            let body = (app.world_mut())
                .spawn((
                    Transform::from_translation(at),
                    Position(at),
                    Rotation::default(),
                    RigidBody::Dynamic,
                    GravityScale(0.0),
                ))
                .id();
            let collider = (app.world_mut())
                .spawn((
                    ChildOf(body),
                    Transform::IDENTITY,
                    mover_box(),
                    CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
                ))
                .id();
            (app.world_mut())
                .entity_mut(if on_body { body } else { collider })
                .insert(CollisionMargin(2.0 * gap));
            app.update();
            let case = if on_body {
                "the body's"
            } else {
                "the collider's own"
            };
            let touching = (app.world().resource::<ContactGraph>())
                .contact_edges_with(rubble)
                .any(|edge| edge.is_touching() && [edge.body1, edge.body2].contains(&Some(body)));
            assert!(
                touching,
                "premise: Avian's contact reaches across {case} margin"
            );
            assert!(!is_frozen(&app, rubble), "{case} margin reached the piece");
        }
    }

    /// A SLEEPING ISLAND IN A MOVER'S REACH DOES NOT FREEZE: two stacks of two pieces asleep on a
    /// slab, an island each, beside a hovering bar gliding along its own length, level with the
    /// lower pieces or the upper ones and clear of the others by more than a step's travel and the
    /// contact tolerance, a gap off them that the step's travel spans and the tolerance does not:
    /// no piece freezes while the bar passes, and every piece freezes once it is gone; beside a bar
    /// whose layers forbid their contact the stacks freeze as they would alone. The bar reaches one
    /// collider of each island, at either level: a freeze that dropped its reach, tested it without
    /// the layers, or stopped at the first island a mover reaches reds this; an island it froze
    /// would thaw at the next step. Index pruning has its own boundary-contact witness
    /// (`island_reach_keeps_boundary_contacts_and_checks_each_leaf`).
    #[test]
    fn a_sleeping_island_in_a_movers_reach_does_not_freeze() {
        let target = crate::construction::breakage::piece_layers();
        let permitted = CollisionLayers::new([Layer::Vehicle], LayerMask::ALL);
        let forbidden = CollisionLayers::new([Layer::Vehicle], [Layer::Terrain]);
        assert!(permitted.interacts_with(target), "premise");
        assert!(!forbidden.interacts_with(target), "premise");
        // Fixture: a bar a quarter of a piece tall, level with the lower or the upper pieces, and
        // stacks 1 m apart along it.
        let height = SIDE / 4.0;
        let stacks = [-0.5, 0.5];
        for level in [0.0, 1.0] {
            for (layers, reaches) in [(permitted, true), (forbidden, false)] {
                let case = format!("level {level}, contact permitted: {reaches}");
                let mut app = settling(GRAVITY);
                slab(&mut app, 0.0);
                let pieces: Vec<Entity> = (stacks.into_iter())
                    .flat_map(|z| [0.5, 1.5].map(|y| Vec3::new(0.0, SIDE * y, z)))
                    .map(|at| piece(&mut app, at))
                    .collect();
                let tolerance = tolerance(&app);
                let dt = app
                    .world()
                    .resource::<Time<Fixed>>()
                    .timestep()
                    .as_secs_f32();
                // A gap twice the tolerance, which a step at the bar's speed travels twice.
                let gap = 2.0 * tolerance;
                let speed = 2.0 * gap / dt;
                assert!(
                    (SIDE - height) / 2.0 > speed * dt + tolerance,
                    "premise: the bar's reach meets only the pieces level with it"
                );
                // Fixture: a bar long enough to stay beside both stacks for 7 s.
                let half_length = 8.0 * speed;
                let bar = (app.world_mut())
                    .spawn((
                        Position(Vec3::new(beside(gap).x, SIDE * (level + 0.5), 0.0)),
                        Rotation::default(),
                        RigidBody::Dynamic,
                        GravityScale(0.0),
                        Collider::cuboid(MOVER_WIDTH, height, 2.0 * half_length),
                        ColliderDensity(1000.0),
                        LinearVelocity(Vec3::Z * speed),
                        layers,
                    ))
                    .id();
                let passing = |app: &App| {
                    let back = app.world().get::<Position>(bar).unwrap().0.z - half_length;
                    back < stacks[0] - SIDE / 2.0
                };
                // Fixture: 4 s for the stacks to settle and sleep, inside the bar's pass.
                let mut slept = false;
                for _ in 0..crate::sim_tick::seconds(4) {
                    app.update();
                    let world = app.world();
                    for &piece in &pieces {
                        let pair = world.resource::<ContactGraph>().get(bar, piece);
                        assert!(
                            pair.is_none_or(|(edge, _)| !edge.is_touching()),
                            "{case}: the bar glides past without a contact"
                        );
                    }
                    slept |= (pieces.iter()).all(|&piece| world.get::<Sleeping>(piece).is_some());
                    if pieces.iter().any(|&piece| is_frozen(&app, piece)) {
                        break;
                    }
                }
                if reaches {
                    assert!(passing(&app), "{case}: the bar is still beside the stacks");
                    for &piece in &pieces {
                        assert!(
                            !is_frozen(&app, piece),
                            "{case}: an island in a mover's reach stays unfrozen"
                        );
                    }
                    assert!(slept, "{case}: the stacks fell asleep beside the bar");
                    app.world_mut().despawn(bar);
                    until_frozen(&mut app, &pieces);
                } else {
                    until_frozen(&mut app, &pieces);
                    assert!(passing(&app), "{case}: the stacks froze beside the bar");
                }
            }
        }
    }

    /// The freeze relies on reach retaining boundary contacts on every axis and every leaf,
    /// regardless of candidate count or order, and rejecting gaps and forbidden layers.
    /// Mutants: index only the first candidate; use strict overlap; skip the exact leaf test.
    #[test]
    fn island_reach_keeps_boundary_contacts_and_checks_each_leaf() {
        let mut app = settling(Vec3::ZERO);
        // Fixture: unit mover and disjoint unit candidates, each contributing a union face.
        // The mover is at rest and carries no margin, so its swept box is exact.
        let body = app
            .world_mut()
            .spawn((
                RigidBody::Dynamic,
                Position(Vec3::ZERO),
                Rotation::default(),
                Collider::cuboid(1.0, 1.0, 1.0),
                CollisionLayers::default(),
            ))
            .id();
        app.update();
        let boxes =
            [Vec3::ZERO, Vec3::X * 4.0, Vec3::Y * 4.0, Vec3::Z * 4.0].map(|min| ColliderAabb {
                min,
                max: min + Vec3::ONE,
            });
        for order in [
            vec![0],
            vec![2],
            vec![0, 1, 2],
            vec![2, 1, 0],
            vec![0, 1, 2, 3],
            vec![3, 2, 1, 0],
            vec![1, 3, 0, 2],
        ] {
            for &i in &order {
                for axis in 0..3 {
                    let mut contact = boxes[i];
                    contact.min[axis] = boxes[i].max[axis];
                    contact.max[axis] += 1.0;
                    app.world_mut()
                        .entity_mut(body)
                        .insert(Position((contact.min + contact.max) / 2.0));
                    let order = order.clone();
                    app.world_mut()
                        .run_system_once(move |reach: Reach| {
                            for layers in [CollisionLayers::default(), CollisionLayers::NONE] {
                                let solids = boxes.map(|bounds| [(bounds, layers)]);
                                let candidates = order
                                    .iter()
                                    .map(|&i| (i as u32, boxes[i], solids[i].as_slice()))
                                    .collect();
                                let (found, _) = reach.islands(&[body], candidates);
                                let expected = if layers == CollisionLayers::NONE {
                                    BTreeSet::new()
                                } else {
                                    BTreeSet::from([i as u32])
                                };
                                assert_eq!(
                                    found, expected,
                                    "leaf {i}, axis {axis}, order {order:?}"
                                );
                            }
                        })
                        .unwrap();
                }
            }
            app.world_mut()
                .entity_mut(body)
                .insert(Position(Vec3::splat(2.5)));
            app.world_mut()
                .run_system_once(move |reach: Reach| {
                    let solids = boxes.map(|bounds| [(bounds, CollisionLayers::default())]);
                    let candidates = || {
                        order
                            .iter()
                            .map(|&i| (i as u32, boxes[i], solids[i].as_slice()))
                            .collect()
                    };
                    assert!(
                        reach.islands(&[body], candidates()).0.is_empty(),
                        "a union's gap is no island"
                    );
                })
                .unwrap();
        }
    }

    /// A FROZEN PIECE MADE NON-STATIC THAWS ITS ISLAND: a piece frozen alone on a slab, and a stack
    /// of two frozen there, each with its top piece made kinematic, thaw whole in the next update,
    /// every piece dynamic: the thaw takes over the body type. The thaw's reach looks only in
    /// Avian's static tree, which a piece leaves as it stops being static (`Reach::frozen`), so the
    /// lone piece, with no frozen neighbour for a reach to find, thaws by support alone: a support
    /// thaw that missed a frozen piece's own type change leaves it marked frozen and out of every
    /// reach, and a thaw that left a non-static piece its type leaves it kinematic.
    #[test]
    fn a_frozen_piece_made_non_static_thaws_its_island() {
        for n in [1, 2] {
            let mut app = settling(GRAVITY);
            slab(&mut app, 0.0);
            let pieces = stack(&mut app, 0.0, 0.0, n);
            until_frozen(&mut app, &pieces);
            app.world_mut()
                .entity_mut(pieces[n - 1])
                .insert(RigidBody::Kinematic);
            app.update();
            for &piece in &pieces {
                assert!(!is_frozen(&app, piece), "a stack of {n} thawed whole");
                assert!(
                    app.world().get::<RigidBody>(piece).unwrap().is_dynamic(),
                    "a stack of {n}: the thaw takes over the body type"
                );
            }
        }
    }

    /// A PIECE A THAW FREES REACHES IN THE SAME THAW: two pieces frozen on a slab as islands of
    /// their own, a gap apart that the contact tolerance does not span, and one pushed towards the
    /// other at a speed whose step travels twice the gap, both thaw in the next update. A thaw that
    /// evaluated only the bodies awake before it would leave the other static as the first meets
    /// it.
    #[test]
    fn a_piece_a_thaw_frees_reaches_in_the_same_thaw() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let tolerance = tolerance(&app);
        let dt = app
            .world()
            .resource::<Time<Fixed>>()
            .timestep()
            .as_secs_f32();
        let gap = 2.0 * tolerance;
        let speed = 2.0 * gap / dt;
        let [pushed, met] = [-1.0, 1.0].map(|side| {
            piece(
                &mut app,
                Vec3::new(side * (SIDE + gap) / 2.0, SIDE / 2.0, 0.0),
            )
        });
        until_frozen(&mut app, &[pushed, met]);
        let island = |piece| app.world().get::<Frozen>(piece).unwrap().island;
        assert_ne!(island(pushed), island(met), "premise: two islands");
        app.world_mut()
            .run_system_once(
                move |mut velocities: Query<&mut LinearVelocity>, mut loads: Loads| {
                    velocities.get_mut(pushed).unwrap().0 = Vec3::X * speed;
                    loads.pushed(pushed);
                },
            )
            .unwrap();
        app.update();
        assert!(!is_frozen(&app, pushed), "the push thawed its island");
        assert!(!is_frozen(&app, met), "the freed piece reached the other");
    }

    /// A PUSH ON A PIECE FALLING ASLEEP IS KEPT: a piece pushed in the tick Avian puts it to sleep,
    /// after the step and before the freeze (where a field's or a blast's impulse lands), stays
    /// dynamic and moves off, as a push on any sleeping body does. A freeze that took its island
    /// would zero the push.
    #[test]
    fn a_push_on_a_piece_falling_asleep_is_kept() {
        /// The piece, its push (N s), and whether it was pushed.
        #[derive(Resource)]
        struct Push(Entity, Vec3, bool);
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let rubble = piece(&mut app, Vec3::Y * (SIDE / 2.0));
        app.update();
        let start = app.world().get::<Position>(rubble).unwrap().0;
        // Fixture: 3 m/s along +x, past what friction stops within the run.
        let impulse = Vec3::X * 3.0 * app.world().get::<ComputedMass>(rubble).unwrap().value();
        app.insert_resource(Push(rubble, impulse, false))
            .add_systems(
                FixedPostUpdate,
                (|mut push: ResMut<Push>,
                  asleep: Query<(), With<Sleeping>>,
                  mut forces: Query<Forces>| {
                    if !push.2 && asleep.contains(push.0) {
                        push.2 = true;
                        forces.get_mut(push.0).unwrap().apply_linear_impulse(push.1);
                    }
                })
                .after(PhysicsSystems::Writeback)
                .before(freeze),
            );
        (0..crate::sim_tick::seconds(10))
            .find(|_| {
                app.update();
                app.world().resource::<Push>().2
            })
            .expect("the piece fell asleep within 10 s");
        assert!(!is_frozen(&app, rubble), "the pushed island stays dynamic");
        for _ in 0..16 {
            app.update();
        }
        assert!(
            app.world().get::<Position>(rubble).unwrap().0.x - start.x > 0.05,
            "the push moved it"
        );
    }

    /// A THAWED STACK RESUMES WITH THE ENGINE'S REST TIMER RESTARTED: a stack frozen on a slab,
    /// given an impulse through Avian's `Forces` worth a tenth of the rest speed, thaws whole in
    /// the next update and freezes again only after resting a full `TimeToSleep`. The tripwire on
    /// Avian zeroing the timer of a body that rejoins an island (module doc): a timer carried from
    /// before the freeze would let the island sleep and freeze in the next step. A field's push
    /// on a frozen piece (`construction::breakage`) relies on the impulse reaching its velocity
    /// and on its report through [`Loads`].
    #[test]
    fn a_thawed_stack_rests_a_full_window_before_it_freezes_again() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let pieces = stack(&mut app, 0.0, 0.0, 2);
        until_frozen(&mut app, &pieces);
        let pushed = pieces[1];
        let rest = app.world().get::<SleepThreshold>(pushed).unwrap().linear
            * app.world().resource::<PhysicsLengthUnit>().0;
        let mass = app.world().get::<ComputedMass>(pushed).unwrap().value();
        let impulse = Vec3::X * 0.1 * rest * mass;
        app.world_mut()
            .run_system_once(move |mut forces: Query<Forces>, mut loads: Loads| {
                forces
                    .get_mut(pushed)
                    .unwrap()
                    .apply_linear_impulse(impulse);
                loads.pushed(pushed);
            })
            .unwrap();
        app.update();
        for &piece in &pieces {
            assert!(!is_frozen(&app, piece), "the whole island thawed");
        }
        let dt = app
            .world()
            .resource::<Time<Fixed>>()
            .timestep()
            .as_secs_f32();
        let window = app.world().resource::<TimeToSleep>().0;
        // The thaw's own update ran the first step of rest.
        let rested = (1 + until_frozen(&mut app, &pieces)) as f32 * dt;
        assert!(
            rested >= window,
            "froze again after {rested} s, inside Avian's {window} s rest window"
        );
    }

    /// A FROZEN PIECE DISABLED THAWS, AND ENABLED AGAIN IT TAKES A PUSH: a piece frozen on a slab
    /// and then disabled whole thaws with its island while disabled, comes back enabled as a
    /// dynamic body, and a push reported through [`Loads`] moves it. A thaw that passed over a
    /// disabled piece would leave it static, marked frozen in an island that no longer exists, and
    /// the push's report would name that island.
    #[test]
    fn a_frozen_piece_disabled_and_enabled_again_takes_a_push() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let rubble = piece(&mut app, Vec3::Y * (SIDE / 2.0));
        until_frozen(&mut app, &[rubble]);
        app.world_mut().entity_mut(rubble).insert(Disabled);
        app.update();
        assert!(!is_frozen(&app, rubble), "the disabled piece thawed");
        assert!(app.world().get::<RigidBody>(rubble).unwrap().is_dynamic());
        app.world_mut().entity_mut(rubble).remove::<Disabled>();
        app.update();
        let start = app.world().get::<Position>(rubble).unwrap().0;
        // Fixture: 3 m/s along +x, past what friction stops within the run.
        let impulse = Vec3::X * 3.0 * app.world().get::<ComputedMass>(rubble).unwrap().value();
        app.world_mut()
            .run_system_once(move |mut forces: Query<Forces>, mut loads: Loads| {
                forces
                    .get_mut(rubble)
                    .unwrap()
                    .apply_linear_impulse(impulse);
                loads.pushed(rubble);
            })
            .unwrap();
        for _ in 0..16 {
            app.update();
        }
        assert!(
            app.world().get::<Position>(rubble).unwrap().0.x - start.x > 0.05,
            "the push moved it"
        );
    }

    /// A SLEEPING ISLAND THAT MEETS A FROZEN ONE FREEZES ON IT: a hovering piece asleep beside a
    /// piece frozen on a slab, touching nothing, comes to touch it as the frozen piece's collider
    /// grows in place, with no body awake. From the touch on, in every update, the frozen piece
    /// stays frozen and the hovering one asleep or frozen; it freezes on the frozen piece, whose
    /// collider then holds it: despawned, the hovering piece is dynamic in the next update. The
    /// freeze ends no rest, as the server's tick and `avian_ext::island_wake`'s ruling rely on. A
    /// freeze that thawed the frozen piece it met wakes the pair; one that passed over a meeting
    /// island never freezes it; one that froze it without the frozen collider among those it
    /// depends on leaves it resting on nothing, and static once its support is gone.
    #[test]
    fn a_sleeping_island_that_meets_a_frozen_one_freezes_on_it() {
        let mut app = settling(GRAVITY);
        slab(&mut app, 0.0);
        let frozen = piece(&mut app, Vec3::Y * (SIDE / 2.0));
        until_frozen(&mut app, &[frozen]);
        // Fixture: 1.5 times Avian's contact tolerance off the frozen piece's +x face, so the two
        // make no contact until it grows, and 0.1 m off the slab.
        let tolerance = tolerance(&app);
        let gap = 1.5 * tolerance;
        let hovering = piece(&mut app, Vec3::new(SIDE + gap, SIDE / 2.0 + 0.1, 0.0));
        app.world_mut()
            .entity_mut(hovering)
            .insert(GravityScale(0.0));
        (0..crate::sim_tick::seconds(10))
            .find(|_| {
                app.update();
                app.world().get::<Sleeping>(hovering).is_some()
            })
            .expect("the hovering piece fell asleep within 10 s");
        assert!(
            is_frozen(&app, frozen),
            "a body at rest beside it reaches nothing"
        );
        assert!(
            !is_frozen(&app, hovering),
            "a piece touching nothing stays asleep"
        );
        // Fixture: the frozen piece widened along x until the gap is half the contact tolerance.
        // A stand-in for any cause of the touch, which the rule does not read: Avian applies a
        // root collider's `Transform` scale as it applies a child collider's re-derived scale
        // (`update_collider_scale`).
        app.world_mut()
            .get_mut::<Transform>(frozen)
            .unwrap()
            .scale
            .x = 1.0 + 2.0 * (gap - tolerance / 2.0) / SIDE;
        // Fixture: a second from the touch. The hovering piece touches nothing else, so it can
        // freeze only on the frozen piece, and its freeze drops the pair (`remove_body_on`).
        for update in 0..crate::sim_tick::seconds(1) {
            app.update();
            assert!(
                is_frozen(&app, frozen),
                "update {update}: the frozen piece stays frozen"
            );
            assert!(
                is_frozen(&app, hovering) || app.world().get::<Sleeping>(hovering).is_some(),
                "update {update}: nothing woke the hovering piece"
            );
        }
        assert!(
            is_frozen(&app, hovering),
            "the hovering piece froze on the frozen one"
        );
        assert_supported(&app);
        app.world_mut().despawn(frozen);
        app.update();
        assert!(
            !is_frozen(&app, hovering),
            "the hovering piece thawed as its support went"
        );
        assert!(app.world().get::<RigidBody>(hovering).unwrap().is_dynamic());
    }

    /// Three stacks of three side by side, settling and freezing on a slab as one island, then a
    /// mover sliding into them: the pieces, and every piece's pose bits and whether it is frozen,
    /// every update from the stacks' spawn.
    fn freeze_thaw_trace(app: &mut App) -> (Vec<Entity>, Vec<(Vec<[u32; 7]>, Vec<bool>)>) {
        slab(app, 0.0);
        let pieces: Vec<_> = [-SIDE, 0.0, SIDE]
            .into_iter()
            .flat_map(|x| stack(app, x, 0.0, 3))
            .collect();
        let step = |app: &mut App| {
            app.update();
            let world = app.world();
            let poses = (pieces.iter())
                .map(|&piece| {
                    let at = world.get::<Position>(piece).unwrap();
                    pose_bits(at, world.get::<Rotation>(piece).unwrap())
                })
                .collect();
            let frozen: Vec<bool> = pieces.iter().map(|&piece| is_frozen(app, piece)).collect();
            (poses, frozen)
        };
        let mut trace = Vec::new();
        loop {
            // Fixture: at most 10 s to rest and freeze.
            assert!(
                trace.len() < crate::sim_tick::seconds(10) as usize,
                "the stacks came to rest and froze within 10 s"
            );
            let (poses, frozen) = step(app);
            let all = !frozen.contains(&false);
            trace.push((poses, frozen));
            if all {
                break;
            }
        }
        mover(app, Vec3::new(-3.0, SIDE * 0.75, 0.0), 3.0)
            .insert(CollisionLayers::new([Layer::Vehicle], LayerMask::ALL));
        trace.extend((0..crate::sim_tick::seconds(5)).map(|_| step(app)));
        (pieces, trace)
    }

    /// THE THAW'S ORDER, AND WHICH PIECES FREEZE AND WHEN, FOLLOW NO ENTITY ID: the same scene,
    /// built on fresh entities, after other entities shift every id's bits while keeping their
    /// order, and on freed ids reused last-freed first, which reorders them, repeats every pose bit
    /// and every freeze and thaw from the stacks' spawn. A thaw switching in a hash set's order
    /// parts at the shift, one in entity order at the reuse (module doc, ORDER); a same-recipe
    /// replay of the ram instrument relies on neither. A freeze switching in entity order stays
    /// green: no solve here reads a frozen piece's switch order, so the freeze holds the thaw's key
    /// by construction.
    #[test]
    fn thaw_order_and_what_freezes_when_follow_no_entity_id() {
        let trace = |prepare: fn(&mut App)| {
            let mut app = settling(GRAVITY);
            prepare(&mut app);
            freeze_thaw_trace(&mut app)
        };
        let (fresh, plain) = trace(|_| {});
        assert!(
            plain.iter().any(|(_, frozen)| frozen.contains(&false)),
            "the mover thawed the fixture"
        );
        // Fixture: more shifting or freed entities than the scene spawns.
        let (_, shifted) = trace(|app| {
            app.world_mut()
                .spawn_batch((0..333).map(|_| Name::new("shift")));
        });
        let (reused, reordered) = trace(|app| {
            let freed: Vec<Entity> = app
                .world_mut()
                .spawn_batch((0..256).map(|_| Name::new("freed")))
                .collect();
            for entity in freed {
                assert!(app.world_mut().despawn(entity), "a fresh entity despawns");
            }
        });
        let order = |pieces: &[Entity]| {
            let mut ranks: Vec<usize> = (0..pieces.len()).collect();
            ranks.sort_by_key(|&i| pieces[i]);
            ranks
        };
        assert_ne!(
            order(&fresh),
            order(&reused),
            "the freed entities reorder the pieces"
        );
        for (layout, trace) in [("shifted", shifted), ("reused", reordered)] {
            for (update, (a, b)) in plain.iter().zip(&trace).enumerate() {
                assert_eq!(
                    a, b,
                    "{layout} ids, update {update} after the stacks' spawn"
                );
            }
        }
    }
}
