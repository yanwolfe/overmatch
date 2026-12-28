//! What solver contacts moved between interacting bodies, one physics step at a time, in the
//! game's environment destruction model (game state only; a contact never doses a tank): the
//! reading a moving group's landing and a body's train are taken from. The model it serves is
//! `.agents/docs/design/construction-destruction.md`, "Bodies in contact".
//!
//! THE READING. Avian's contact solver runs sequential impulses over substeps. Each substep warm
//! starts every contact point with its accumulated impulse scaled by
//! `SolverConfig::warm_start_coefficient` (`w`). Normal impulses accumulate in the biased and
//! relaxing passes; ordinary friction runs only in relaxation, finite-surface friction in both.
//! After the substeps restitution
//! may add one more normal increment. The momentum one substep moves through a point is its post-relax
//! accumulated impulse `I_s` less the share of the previous one warm starting did not reapply,
//! `I_s − (1 − w) I_{s−1}`. Tangents use [`crate::avian_ext::surface_motion::tangent_impulse`].
//! Restitution moves its increment.
//! [`ContactTransfers`] sums exactly that, from Avian's public solver state (`ConstraintGraph`):
//! - before the substeps ([`SolverSystems::PreSubstep`]): one record per point of every constraint
//!   with the point's warm-start impulse as `I_{−1}`;
//! - after each substep's relax pass ([`SubstepSolverSystems::Relax`]): the substep's momentum;
//! - after restitution ([`SolverSystems::Restitution`]): its increment.
//!
//! What a point carries the step through is its least substep's momentum along its normal, times
//! their count ([`ContactGroup::held`]): a lower bound on what it moved over the step, which what
//! it moved in only part of the substeps cannot raise, so it never invents a press.
//!
//! Avian builds a constraint only where at least one body is dynamic. Each structure side
//! reads a signed view of the same record; [`ContactTransfers::solver_groups`] reads every solver
//! constraint once, independently of [`StructureBody`]. The other side
//! may be fixed ground or another moving body. `ContactPoint::normal_impulse` is not this reading:
//! Avian adds the whole accumulated impulse into it on every solve call, twice per substep, and
//! keeps the friction impulse only as the last substep's.
//!
//! WHAT IT HOLDS. The last physics step's points, in Avian's constraint order, until the next step
//! replaces them, with the step's length and a count of the steps summed. A reader retaining
//! [`ContactTransfers::steps`] reads each step once. A body asleep leaves the solver and the
//! reading with it: no law reads a resting contact.
//!
//! Filled on the authority only, where the destruction laws run; a replica's stays empty.

use avian3d::dynamics::solver::SolverConfig;
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::contact::{ContactConstraint, ContactConstraintPoint};
use avian3d::dynamics::solver::schedule::{SolverSystems, SubstepSchedule, SubstepSolverSystems};
use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBodyIndex};
use avian3d::prelude::{
    ComputedCenterOfMass, ContactGraph, PhysicsSchedule, Position, RigidBody, Rotation,
    SubstepCount,
};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut, TaskPool};

use crate::ClientReplica;

/// A body whose construction the destruction laws judge: an anchored or moving chunk group. Its
/// contacts select the structural reporting in [`ContactTransfers::groups`]. Required by the components
/// that make a body a structure, never inserted by hand.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct StructureBody;

/// One contact point over one physics step, oriented from `reference` into `other`.
/// In structural reporting, `reference` has [`StructureBody`]; the generic solver stream uses
/// Avian's first body as that reference side, regardless of classification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ContactTransfer {
    /// The reference body.
    pub(crate) reference: Entity,
    /// The reference body's collider the point lies on.
    pub(crate) reference_collider: Entity,
    /// The other body.
    pub(crate) other: Entity,
    /// The other body's collider.
    pub(crate) other_collider: Entity,
    /// The contact point in world space, as the narrow phase found it at the step's start (m).
    pub(crate) point: Vec3,
    /// The contact normal, unit, from the reference body into the other body.
    pub(crate) normal: Vec3,
    /// The momentum the solver moved into the other body through this point over the step (N·s,
    /// world), normal and friction together; the reference took its opposite.
    pub(crate) impulse: Vec3,
    /// The mass the solver sees along the normal at this point (kg): against a static reference,
    /// the other's own effective mass there, its rotation included.
    #[cfg(test)]
    pub(crate) effective_mass: f32,
    /// How fast the other closed on the reference along the normal before the solve (m/s);
    /// negative when the two were parting.
    pub(crate) closing_speed: f32,
    /// The gap between the two there before the solve (m), negative where they overlapped.
    pub(crate) gap: f32,
    /// The solver's dynamic friction coefficient here, combined from both colliders: the most
    /// tangential impulse it moves per unit of normal impulse. An implicit belt contact has no
    /// solver row, so none; its grip is the belt contact law's, which the patches report.
    pub(crate) friction: f32,
}

impl ContactTransfer {
    /// The same point, read from its other body.
    fn turned(self) -> Self {
        Self {
            reference: self.other,
            reference_collider: self.other_collider,
            other: self.reference,
            other_collider: self.reference_collider,
            normal: -self.normal,
            impulse: -self.impulse,
            ..self
        }
    }
}

/// A structural side's allocation-free view of a canonical solver manifold.
#[derive(Clone, Copy)]
pub(crate) struct ContactGroup<'a> {
    points: &'a [ContactTransfer],
    running: &'a [Running],
    substeps: f32,
    bodies: &'a [BodyAtStep; 2],
    reversed: bool,
}

impl ContactGroup<'_> {
    /// The reference body and the other as the step found them.
    pub(crate) fn bodies(&self) -> [BodyAtStep; 2] {
        let &[a, b] = self.bodies;
        if self.reversed { [b, a] } else { [a, b] }
    }

    pub(crate) fn iter(&self) -> Self {
        *self
    }

    /// What each of its points moved along its normal through the whole step, N·s (module doc).
    pub(crate) fn held(self) -> impl Iterator<Item = f32> {
        (self.running.iter()).map(move |point| point.least * self.substeps)
    }
}

impl Iterator for ContactGroup<'_> {
    type Item = ContactTransfer;

    fn next(&mut self) -> Option<Self::Item> {
        let (&point, rest) = self.points.split_first()?;
        self.points = rest;
        self.running = &self.running[1..];
        Some(if self.reversed { point.turned() } else { point })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.points.len(), Some(self.points.len()))
    }
}

impl ExactSizeIterator for ContactGroup<'_> {}

/// One body of a constraint at the step's start: its pose, and what the solver let the constraint
/// move of it, in world terms, locked axes and the pair's dominance included. The transfer witness
/// checks point effective masses against it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BodyAtStep {
    pub(crate) position: Vec3,
    pub(crate) rotation: Quat,
    /// Its centre of mass from `position`, m, in world axes.
    pub(crate) com: Vec3,
    /// 1/kg along each axis; zero for a body the constraint cannot move.
    pub(crate) inverse_mass: Vec3,
    /// 1/(kg m²), about its centre of mass.
    pub(crate) inverse_inertia: Mat3,
}

#[cfg(test)]
impl BodyAtStep {
    /// A fixture body no contact moves, at the origin.
    pub(crate) const STILL: Self = Self {
        position: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        com: Vec3::ZERO,
        inverse_mass: Vec3::ZERO,
        inverse_inertia: Mat3::ZERO,
    };
}

/// Every solver contact's transfer over the last physics step (module doc).
#[derive(Resource, Debug, Default)]
pub(crate) struct ContactTransfers {
    points: Vec<ContactTransfer>,
    /// Per structural constraint: its two bodies ([`Structural::bodies`]).
    bodies: Vec<[BodyAtStep; 2]>,
    /// The last step's length, s.
    dt: f32,
    /// The steps summed.
    steps: u64,
    /// The last step's substeps.
    substeps: u32,
    /// One record per constraint: its graph address, first point slot, and structural sides.
    kept: Vec<Kept>,
    /// Per point, beside `points`.
    running: Vec<Running>,
    /// Each structural side: its body, its constraint in `kept`, and whether it is that
    /// constraint's second. Ordered, so a body's lie together, in solver order.
    sides: Vec<(Entity, usize, bool)>,
}

/// What a point's step comes to between two readings of the solver.
#[derive(Debug, Clone, Copy)]
struct Running {
    /// The accumulated normal and friction impulse at the last reading (N·s, the friction in the
    /// constraint's tangent basis).
    normal: f32,
    friction: Vec2,
    /// The least one substep moved along the normal, N·s.
    least: f32,
}

#[derive(Debug, Clone, Copy)]
struct Kept {
    color: usize,
    index: usize,
    first: usize,
    /// None where neither body is a structure.
    structural: Option<Structural>,
}

/// What a constraint with a [`StructureBody`] keeps for its structures' views.
#[derive(Debug, Clone, Copy)]
struct Structural {
    /// Which of its two bodies are structures.
    sides: [bool; 2],
    /// Its slot in [`ContactTransfers::bodies`].
    bodies: usize,
}

struct PreparedContact {
    color: usize,
    index: usize,
    /// [`Structural::sides`] and the two bodies.
    structural: Option<([bool; 2], [BodyAtStep; 2])>,
    points: Vec<ContactTransfer>,
    running: Vec<Running>,
}

type ContactBodies<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        &'static Rotation,
        &'static ComputedCenterOfMass,
    ),
    With<RigidBody>,
>;

impl ContactTransfers {
    /// A reading of one step of `dt` s holding `groups`, each one constraint's points between bodies
    /// no contact moves: what a physics step publishes, for a consumer's test.
    #[cfg(test)]
    pub(crate) fn fixture(groups: Vec<Vec<ContactTransfer>>, dt: f32) -> Self {
        Self::struck(
            (groups.into_iter())
                .map(|points| (points, [BodyAtStep::STILL; 2]))
                .collect(),
            dt,
        )
    }

    /// [`Self::fixture`] with each constraint's reference and other body.
    #[cfg(test)]
    pub(crate) fn struck(groups: Vec<(Vec<ContactTransfer>, [BodyAtStep; 2])>, dt: f32) -> Self {
        let mut transfers = Self {
            dt,
            steps: 1,
            substeps: 1,
            ..Self::default()
        };
        for (points, bodies) in groups {
            let index = transfers.kept.len();
            let running = (points.iter())
                .map(|point| Running {
                    normal: 0.0,
                    friction: Vec2::ZERO,
                    least: point.impulse.dot(point.normal),
                })
                .collect();
            transfers.keep((0, index), Some(([true, false], bodies)), points, running);
        }
        transfers.sides.sort_unstable();
        transfers
    }

    /// Record one constraint after the last: its graph address, its structures and bodies, its
    /// points and what they run on.
    fn keep(
        &mut self,
        (color, index): (usize, usize),
        structural: Option<([bool; 2], [BodyAtStep; 2])>,
        points: Vec<ContactTransfer>,
        running: Vec<Running>,
    ) {
        let structural = structural.map(|(sides, bodies)| {
            let first = points.first().expect("a solver constraint has a point");
            let ends = [(first.reference, false), (first.other, true)];
            for (&(body, second), _) in ends.iter().zip(sides).filter(|&(_, side)| side) {
                self.sides.push((body, self.kept.len(), second));
            }
            self.bodies.push(bodies);
            Structural {
                sides,
                bodies: self.bodies.len() - 1,
            }
        });
        self.kept.push(Kept {
            color,
            index,
            first: self.points.len(),
            structural,
        });
        self.points.extend(points);
        self.running.extend(running);
    }

    /// The last step's length, s: what its points' blows and presses were moved within.
    pub(crate) fn dt(&self) -> f32 {
        self.dt
    }

    /// How many steps the reading has summed, the last step's points the latest.
    pub(crate) fn steps(&self) -> u64 {
        self.steps
    }

    /// Each structural side's view of its solver constraints, in solver order.
    pub(crate) fn groups(&self) -> impl Iterator<Item = ContactGroup<'_>> {
        (self.kept.iter().enumerate())
            .filter_map(|(index, kept)| Some((index, kept.structural?)))
            .flat_map(move |(index, structural)| {
                (structural.sides.into_iter().zip([false, true]))
                    .filter(|&(structure, _)| structure)
                    .map(move |(_, second)| self.group(index, second))
            })
    }

    /// Each structure a constraint touched, once, in entity order.
    pub(crate) fn touched(&self) -> impl Iterator<Item = Entity> {
        (self.sides.chunk_by(|a, b| a.0 == b.0)).map(|sides| sides[0].0)
    }

    /// Structure `body`'s view of each constraint that touched it, in solver order.
    pub(crate) fn touching(&self, body: Entity) -> impl Iterator<Item = ContactGroup<'_>> + Clone {
        let first = self.sides.partition_point(|side| side.0 < body);
        (self.sides[first..].iter())
            .take_while(move |side| side.0 == body)
            .map(move |&(_, index, second)| self.group(index, second))
    }

    /// The view of constraint `index` from its first structure's side, or its second's.
    fn group(&self, index: usize, second: bool) -> ContactGroup<'_> {
        let kept = &self.kept[index];
        let structural = (kept.structural).expect("a side is a structure's of its constraint");
        let points = self.points_of(index);
        ContactGroup {
            points: &self.points[points.clone()],
            running: &self.running[points],
            substeps: self.substeps as f32,
            bodies: &self.bodies[structural.bodies],
            reversed: second,
        }
    }

    /// Where constraint `index`'s points are.
    fn points_of(&self, index: usize) -> std::ops::Range<usize> {
        let end = (self.kept.get(index + 1)).map_or(self.points.len(), |next| next.first);
        self.kept[index].first..end
    }

    /// Every solver constraint once, oriented from Avian's first body into its second.
    pub(crate) fn solver_groups(&self) -> impl Iterator<Item = &[ContactTransfer]> {
        (0..self.kept.len()).map(move |index| &self.points[self.points_of(index)])
    }

    /// Every solver point on a collider `face` admits, read from that collider's body, in solver
    /// order: what a track's faces moved into what they met. A point between two such colliders is
    /// read from each, its reference's body first.
    pub(crate) fn on(
        &self,
        face: impl Fn(Entity) -> bool,
    ) -> impl Iterator<Item = ContactTransfer> {
        (self.solver_groups().flatten())
            .flat_map(|&point| [point, point.turned()])
            .filter(move |end| face(end.reference_collider))
    }
}

/// A point's accumulated friction impulse, in its constraint's tangent basis (N·s); none without
/// friction.
fn friction(point: &ContactConstraintPoint) -> Vec2 {
    point
        .tangent_part
        .as_ref()
        .map_or(Vec2::ZERO, |part| part.impulse)
}

/// Each constraint reads immutable solver state; only collection assigns global point slots.
fn prepare_constraint(
    color: usize,
    index: usize,
    constraint: &ContactConstraint,
    contacts: &ContactGraph,
    structures: &Query<&RigidBody, With<StructureBody>>,
    bodies: &ContactBodies,
    solver_bodies: &SolverBodies,
) -> PreparedContact {
    let (_, pair) = contacts
        .get_by_id(constraint.contact_id)
        .expect("a contact constraint is built from a pair in the contact graph");
    // Avian 0.8 prepares constraints only for pairs with two rigid-body owners.
    let body1 = pair
        .body1
        .expect("a prepared contact has its first rigid body");
    let body2 = pair
        .body2
        .expect("a prepared contact has its second rigid body");
    let manifold = &pair.manifolds[constraint.manifold_index];
    assert_eq!(
        manifold.points.len(),
        constraint.points.len(),
        "a contact constraint holds its manifold's points one for one"
    );
    let structures = [body1, body2].map(|body| structures.contains(body));
    // Only a landing reads the bodies, and only a structure lands.
    let structural = structures.contains(&true).then(|| {
        // The dominant side of a pair takes no part of its impulse (`ContactConstraint::generate`).
        let sides: [(Entity, SolverBodyIndex, bool); 2] = [
            (
                body1,
                constraint.body_index1,
                constraint.relative_dominance <= 0,
            ),
            (
                body2,
                constraint.body_index2,
                constraint.relative_dominance >= 0,
            ),
        ];
        let bodies = sides.map(|(body, index, yields)| {
            let (position, rotation, com) = bodies.get(body).expect(
                "each contact side is a rigid body with its required pose and centre of mass",
            );
            let (inverse_mass, inverse_inertia) = if yields && index.is_valid() {
                let inertia = solver_bodies
                    .get_inertia(index)
                    .expect("a live solver index addresses its inertia");
                (
                    inertia.effective_inv_mass(),
                    inertia.effective_inv_angular_inertia().to_mat3(),
                )
            } else {
                (Vec3::ZERO, Mat3::ZERO) // Static, or dominant.
            };
            BodyAtStep {
                position: position.0,
                rotation: rotation.0,
                com: rotation.0 * com.0,
                inverse_mass,
                inverse_inertia,
            }
        });
        (structures, bodies)
    });
    let mut points = Vec::with_capacity(constraint.points.len());
    let mut running = Vec::with_capacity(constraint.points.len());
    for (point, contact) in constraint.points.iter().zip(&manifold.points) {
        points.push(ContactTransfer {
            reference: body1,
            reference_collider: pair.collider1,
            other: body2,
            other_collider: pair.collider2,
            point: contact.point,
            normal: constraint.normal,
            impulse: Vec3::ZERO,
            #[cfg(test)]
            effective_mass: point.normal_part.effective_mass,
            closing_speed: -point.normal_speed,
            // Avian stores a point's separation less its anchors' own along the normal, which each
            // solve adds back (`ContactConstraint::solve`). A belt's row starts at the belt
            // (`run_face::datum`).
            gap: point.initial_separation + (point.anchor2 - point.anchor1).dot(constraint.normal),
            friction: constraint.friction,
        });
        running.push(Running {
            normal: point.normal_part.impulse,
            friction: friction(point),
            least: f32::INFINITY,
        });
    }
    PreparedContact {
        color,
        index,
        structural,
        points,
        running,
    }
}

/// Before the substeps: record each solver constraint once. `time` is the physics clock Avian
/// runs its schedule on.
fn keep(
    stages: Option<Res<crate::cost::stages::Stages>>,
    graph: Res<ConstraintGraph>,
    contacts: Res<ContactGraph>,
    structures: Query<&RigidBody, With<StructureBody>>,
    (bodies, solver_bodies): (ContactBodies, Res<SolverBodies>),
    (time, substeps): (Res<Time>, Res<SubstepCount>),
    mut transfers: ResMut<ContactTransfers>,
) {
    let _contacts =
        crate::cost::stages::Stages::start(stages.as_deref(), crate::cost::stages::Stage::Contacts);
    let transfers = &mut *transfers;
    transfers.points.clear();
    transfers.bodies.clear();
    transfers.kept.clear();
    transfers.running.clear();
    transfers.sides.clear();
    transfers.dt = time.delta_secs();
    transfers.substeps = substeps.0;
    transfers.steps += 1;
    let constraints: Vec<_> = graph
        .colors
        .iter()
        .enumerate()
        .flat_map(|(color, colored)| {
            colored
                .contact_constraints
                .iter()
                .enumerate()
                .map(move |(index, constraint)| (color, index, constraint))
        })
        .collect();
    let prepared = constraints.par_splat_map(ComputeTaskPool::get(), None, |_, constraints| {
        constraints
            .iter()
            .map(|&(color, index, constraint)| {
                prepare_constraint(
                    color,
                    index,
                    constraint,
                    &contacts,
                    &structures,
                    &bodies,
                    &solver_bodies,
                )
            })
            .collect::<Vec<_>>()
    });
    // Constraint order owns publication; workers never choose accumulator offsets or map order.
    for contact in prepared.into_iter().flatten() {
        let address = (contact.color, contact.index);
        transfers.keep(address, contact.structural, contact.points, contact.running);
    }
    transfers.sides.sort_unstable();
    if let Some(stages) = stages.as_deref() {
        stages.add(
            crate::cost::stages::Work::ContactRecords,
            transfers.kept.len() as u64,
        );
    }
}

/// Substeps depend on the preceding reading of each point; separate constraints own disjoint
/// accumulator slices. All workers finish before the next solver pass can change its inputs.
fn update_contacts(
    pool: &TaskPool,
    kept: &[Kept],
    points: &mut [ContactTransfer],
    running: &mut [Running],
    update: impl Fn(&Kept, &mut [ContactTransfer], &mut [Running]) + Send + Sync,
) {
    let total = points.len();
    let (mut points, mut running) = (points, running);
    let mut slots = Vec::with_capacity(kept.len());
    for (index, at) in kept.iter().enumerate() {
        let end = kept.get(index + 1).map_or(total, |next| next.first);
        let count = end - at.first;
        let (owned_points, remaining_points) = points.split_at_mut(count);
        let (owned_running, remaining_running) = running.split_at_mut(count);
        slots.push((at, owned_points, owned_running));
        (points, running) = (remaining_points, remaining_running);
    }
    slots.par_splat_map_mut(pool, None, |_, slots| {
        for (at, points, running) in slots {
            update(at, points, running);
        }
    });
}

/// After a substep's relax pass: the momentum the substep moved through every kept point.
fn add_substep(
    graph: Res<ConstraintGraph>,
    config: Res<SolverConfig>,
    mut transfers: ResMut<ContactTransfers>,
    stages: Option<Res<crate::cost::stages::Stages>>,
) {
    let _contacts =
        crate::cost::stages::Stages::start(stages.as_deref(), crate::cost::stages::Stage::Contacts);
    let unapplied = 1.0 - config.warm_start_coefficient;
    let ContactTransfers {
        points,
        kept,
        running,
        ..
    } = &mut *transfers;
    update_contacts(
        ComputeTaskPool::get(),
        kept,
        points,
        running,
        |constraint_at, points, running| {
            let constraint =
                &graph.colors[constraint_at.color].contact_constraints[constraint_at.index];
            let [tangent1, tangent2] = constraint.tangent_directions();
            for (slot, point) in constraint.points.iter().enumerate() {
                let (normal_now, friction_now) = (point.normal_part.impulse, friction(point));
                let before = running[slot];
                let normal = normal_now - unapplied * before.normal;
                let tangent = crate::avian_ext::surface_motion::tangent_impulse(
                    constraint,
                    slot,
                    before.friction,
                    unapplied,
                );
                points[slot].impulse +=
                    normal * constraint.normal + tangent.x * tangent1 + tangent.y * tangent2;
                running[slot] = Running {
                    normal: normal_now,
                    friction: friction_now,
                    least: before.least.min(normal),
                };
            }
        },
    );
}

/// After restitution: the increment it added along every kept point's normal.
fn add_restitution(
    graph: Res<ConstraintGraph>,
    mut transfers: ResMut<ContactTransfers>,
    stages: Option<Res<crate::cost::stages::Stages>>,
) {
    let _contacts =
        crate::cost::stages::Stages::start(stages.as_deref(), crate::cost::stages::Stage::Contacts);
    let ContactTransfers {
        points,
        kept,
        running,
        ..
    } = &mut *transfers;
    update_contacts(
        ComputeTaskPool::get(),
        kept,
        points,
        running,
        |constraint_at, points, running| {
            let constraint =
                &graph.colors[constraint_at.color].contact_constraints[constraint_at.index];
            for (slot, point) in constraint.points.iter().enumerate() {
                let normal_now = point.normal_part.impulse;
                points[slot].impulse += (normal_now - running[slot].normal) * constraint.normal;
                running[slot].normal = normal_now;
            }
        },
    );
}

/// Fix the order of ConstraintGraph writes and this geometry-only snapshot; either order works.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PrepareReading;

/// Mount the reading in Avian's solver.
pub(crate) fn sim_plugin(app: &mut App) {
    app.init_resource::<ContactTransfers>()
        .add_systems(
            PhysicsSchedule,
            (
                keep.in_set(SolverSystems::PreSubstep)
                    .in_set(PrepareReading)
                    .run_if(not(resource_exists::<ClientReplica>)),
                add_restitution
                    .after(SolverSystems::Restitution)
                    .before(SolverSystems::Finalize),
            ),
        )
        .add_systems(
            SubstepSchedule,
            add_substep
                .after(SubstepSolverSystems::Relax)
                .before(SubstepSolverSystems::Damping),
        );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use avian3d::prelude::{
        Collider, ColliderDensity, ComputedMass, ConstantForce, Friction, Gravity, LinearVelocity,
        Physics, Restitution, RigidBody, SleepingDisabled, SpeculativeCcd,
    };
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    /// Avian at the game's fixed tick, one tick per update, no gravity, with the reading
    /// mounted and the solver's warm start scaled by `warm_start` (fixture data).
    fn world(warm_start: f32) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            // Avian's collider cache reads `AssetEvent<Mesh>`.
            AssetPlugin::default(),
            crate::offline_physics(),
            sim_plugin,
        ))
        .init_asset::<Mesh>()
        .insert_resource(Gravity::ZERO)
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app.world_mut()
            .resource_mut::<SolverConfig>()
            .warm_start_coefficient = warm_start;
        // The first updates start the clocks; every update after them steps physics once.
        for _ in 0..3 {
            app.update();
        }
        app
    }

    /// A structure: a static root holding a 0.5 m thick wall whose face toward −x stands at
    /// x = −0.25, as a construction holds its elements (fixture data).
    fn wall(app: &mut App) -> Entity {
        let root = app
            .world_mut()
            .spawn((Transform::IDENTITY, RigidBody::Static, StructureBody))
            .id();
        app.world_mut().spawn((
            ChildOf(root),
            Transform::IDENTITY,
            Collider::cuboid(0.5, 4.0, 4.0),
            Friction::new(0.6),
            Restitution::new(0.5),
        ));
        root
    }

    /// A 1 m, 1000 kg dynamic cube centred at `at`, moving at `velocity` (fixture data).
    fn cube(app: &mut App, at: Vec3, velocity: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                Transform::from_translation(at),
                RigidBody::Dynamic,
                Collider::cuboid(1.0, 1.0, 1.0),
                ColliderDensity(1000.0),
                Friction::new(0.6),
                Restitution::new(0.5),
                LinearVelocity(velocity),
            ))
            .id()
    }

    /// One step: the body's momentum change, the transfer the reading summed into it, the step's
    /// length, and whether the body's touching pair with `structure` names the structure first
    /// (none out of contact); panics unless the update stepped physics exactly once and every
    /// point on the body names `structure`.
    fn step(app: &mut App, body: Entity, structure: Entity) -> (Vec3, Vec3, f32, Option<bool>) {
        let momentum = |app: &App| {
            let world = app.world();
            world.get::<ComputedMass>(body).expect("a body").value()
                * world.get::<LinearVelocity>(body).expect("a body").0
        };
        let (before, clock) = (
            momentum(app),
            app.world().resource::<Time<Physics>>().elapsed(),
        );
        app.update();
        let time = app.world().resource::<Time<Physics>>();
        let dt = time.delta_secs();
        assert_eq!(
            time.elapsed() - clock,
            time.delta(),
            "the update steps physics once"
        );
        let mut transfer = Vec3::ZERO;
        for points in app.world().resource::<ContactTransfers>().groups() {
            let [fixed, moving] = points.bodies();
            for point in points.filter(|point| point.other == body) {
                assert_eq!(point.reference, structure, "the point names its structure");
                transfer += point.impulse;
                assert_eq!(
                    (fixed.inverse_mass, fixed.inverse_inertia),
                    (Vec3::ZERO, Mat3::ZERO),
                    "the static side moves by no contact"
                );
                let arm = (point.point - moving.position - moving.com).cross(point.normal);
                let inverse_mass = point.normal.dot(moving.inverse_mass * point.normal)
                    + arm.dot(moving.inverse_inertia * arm);
                assert!(
                    (inverse_mass.recip() - point.effective_mass).abs()
                        <= 2e-5 * point.effective_mass,
                    "the body kept at the step's start reproduces the solver's effective mass"
                );
            }
        }
        let structure_first = app
            .world()
            .resource::<ContactGraph>()
            .iter_active_touching()
            .find(|pair| pair.body1 == Some(body) || pair.body2 == Some(body))
            .map(|pair| pair.body1 == Some(structure));
        (momentum(app) - before, transfer, dt, structure_first)
    }

    /// The whole-solver stream ([`ContactTransfers::solver_groups`]) holds every solver contact,
    /// independently of structural reporting; the ram and census instruments rely on it. Missing
    /// plain-body contacts or counting both structural sides twice breaks the equality with the
    /// source's actual momentum change.
    #[test]
    fn solver_inputs_do_not_depend_on_structure_markers() {
        for structural in [false, true] {
            let mut app = world(1.0);
            let fixed = wall(&mut app);
            let moving = cube(&mut app, Vec3::new(-1.3, 0.0, 0.0), Vec3::X * 3.0);
            if structural {
                app.world_mut().entity_mut(moving).insert(StructureBody);
            } else {
                app.world_mut().entity_mut(fixed).remove::<StructureBody>();
            }
            app.update();
            let mut observed = false;
            for _ in 0..24 {
                let momentum = |app: &App| {
                    app.world().get::<ComputedMass>(moving).unwrap().value()
                        * app.world().get::<LinearVelocity>(moving).unwrap().0
                };
                let before = momentum(&app);
                app.update();
                let reading = app.world().resource::<ContactTransfers>();
                let received: Vec3 = reading
                    .solver_groups()
                    .flatten()
                    .map(|point| {
                        if point.other == moving {
                            point.impulse
                        } else {
                            assert_eq!(point.reference, moving, "the fixture has one contact pair");
                            -point.impulse
                        }
                    })
                    .sum();
                // Resolution: f32 accumulation against the fixture's initial 3000 N s momentum.
                assert!((momentum(&app) - before - received).length() <= 1e-4 * 3000.0);
                if !structural {
                    assert_eq!(
                        reading.groups().count(),
                        0,
                        "plain bodies have no structural report"
                    );
                }
                observed |= received != Vec3::ZERO;
            }
            assert!(
                observed,
                "the solver stream must include the contact with markers {structural}"
            );
        }
    }

    /// THE READING IS THE MOMENTUM THE SOLVER MOVED (the game's environment destruction model):
    /// in every step, the transfer summed into a body that touches only a structure equals the
    /// body's momentum change less its applied force's `F·dt`, normal and friction together, with
    /// the warm start whole or halved; and a body pressed on the structure by a steady force reads
    /// `F·dt` a step. A landing's crumble relies on it. A reading of
    /// `ContactPoint::normal_impulse` (2.000 × `F·dt` under this press at the whole warm start,
    /// 4.000 × at the halved one, MEASURED where the reading holds 1.000 ×), of the normal part alone
    /// (the oblique strike's friction), without restitution's increment (the strike's rebound),
    /// without the warm start's unapplied share (the halved warm start) or with the body's side of
    /// the pair taken wrong (the strike's pair names the body first, the press's the structure)
    /// fails here. Fixture numbers are fixture data.
    #[test]
    fn the_reading_is_the_momentum_the_solver_moved() {
        for warm_start in [1.0, 0.5] {
            // An oblique strike at 4 m/s into the face, 1.5 m/s along it: friction and the
            // rebound both act.
            let mut app = world(warm_start);
            let structure = wall(&mut app);
            let striker = cube(
                &mut app,
                Vec3::new(-1.3, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 1.5),
            );
            app.update();
            let (mut normal, mut along) = (0.0_f32, 0.0_f32);
            let mut orders = Vec::new();
            for tick in 0..24 {
                let (change, transfer, _, structure_first) = step(&mut app, striker, structure);
                assert!(
                    (change - transfer).length() <= 1e-4 * 4000.0,
                    "w {warm_start}, strike tick {tick}: momentum change {change} against the \
                     reading {transfer}"
                );
                normal -= transfer.x;
                along -= transfer.z;
                orders.extend(structure_first);
            }
            assert!(
                !orders.is_empty() && orders.iter().all(|first| !first),
                "w {warm_start}: the strike's pair names the moving body first: {orders:?}"
            );
            assert!(
                normal > 1.05 * 4000.0,
                "w {warm_start}: the striker rebounds, {normal} N·s against 4000 N·s closing"
            );
            assert!(
                along > 0.1 * 1500.0,
                "w {warm_start}: friction acts along the face, {along} N·s"
            );

            // A press: a cube at rest, the wall spawned against its face, then 5 kN into it. The
            // cube never sleeps, as a body its engine drives: Avian lets a body under a
            // `ConstantForce` sleep, and a sleeping body leaves the solver.
            let mut app = world(warm_start);
            let pressed = cube(&mut app, Vec3::new(-0.75, 0.0, 0.0), Vec3::ZERO);
            app.world_mut().entity_mut(pressed).insert(SleepingDisabled);
            app.update();
            let structure = wall(&mut app);
            app.world_mut()
                .entity_mut(pressed)
                .insert(ConstantForce::new(5000.0, 0.0, 0.0));
            let mut orders = Vec::new();
            for tick in 0..60 {
                let (change, transfer, dt, structure_first) = step(&mut app, pressed, structure);
                let applied = Vec3::X * 5000.0 * dt;
                assert!(
                    (change - applied - transfer).length() <= 1e-4 * applied.length(),
                    "w {warm_start}, press tick {tick}: momentum change {change} against the \
                     reading {transfer} and F·dt {applied}"
                );
                if tick >= 20 {
                    assert!(
                        (transfer + applied).length() <= 0.005 * applied.length(),
                        "w {warm_start}, press tick {tick}: the reading {transfer} against F·dt \
                         {applied}"
                    );
                }
                orders.extend(structure_first);
            }
            assert!(
                !orders.is_empty() && orders.iter().all(|first| *first),
                "w {warm_start}: the press's pair names the structure first: {orders:?}"
            );
        }
    }

    /// The game's environment destruction readers need every structural side's whole manifold,
    /// while the whole-solver stream holds each solver constraint once. Reversing a side changes only its
    /// body/collider addresses and impulse/normal signs, never its point order or scalars.
    #[test]
    fn structural_views_match_each_solver_constraint_in_both_body_orders() {
        // Fixture: a cube meets a wall either by approach or by a steady force from rest.
        let mut orders = std::collections::BTreeSet::new();
        for press in [false, true] {
            for markers in [[false, false], [true, false], [false, true], [true, true]] {
                let mut app = world(1.0);
                let (fixed, moving) = if press {
                    let moving = cube(&mut app, Vec3::new(-0.75, 0.0, 0.0), Vec3::ZERO);
                    app.update();
                    let fixed = wall(&mut app);
                    app.world_mut()
                        .entity_mut(moving)
                        .insert(ConstantForce::new(5000.0, 0.0, 0.0));
                    (fixed, moving)
                } else {
                    let fixed = wall(&mut app);
                    let moving = cube(&mut app, Vec3::new(-1.3, 0.0, 0.0), Vec3::X * 3.0);
                    (fixed, moving)
                };
                if !markers[0] {
                    app.world_mut().entity_mut(fixed).remove::<StructureBody>();
                }
                if markers[1] {
                    app.world_mut().entity_mut(moving).insert(StructureBody);
                }
                app.world_mut().entity_mut(moving).insert(SleepingDisabled);
                let mut observed = false;
                for _ in 0..24 {
                    app.update();
                    let reading = app.world().resource::<ContactTransfers>();
                    let graph = app.world().resource::<ConstraintGraph>();
                    let constraints: Vec<_> = graph
                        .colors
                        .iter()
                        .flat_map(|color| &color.contact_constraints)
                        .collect();
                    let canonical: Vec<_> = reading.solver_groups().collect();
                    assert_eq!(
                        canonical.len(),
                        constraints.len(),
                        "the solver stream holds each constraint once"
                    );
                    let contacts = app.world().resource::<ContactGraph>();
                    let mut expected = Vec::new();
                    for (points, constraint) in canonical.into_iter().zip(constraints) {
                        assert!(!points.is_empty());
                        assert_eq!(points.len(), constraint.points.len());
                        let (_, pair) = contacts.get_by_id(constraint.contact_id).unwrap();
                        let body1 = pair.body1.unwrap();
                        let body2 = pair.body2.unwrap();
                        let manifold = &pair.manifolds[constraint.manifold_index];
                        for ((point, solver), contact) in
                            points.iter().zip(&constraint.points).zip(&manifold.points)
                        {
                            assert_eq!((point.reference, point.other), (body1, body2));
                            assert_eq!(
                                (point.reference_collider, point.other_collider),
                                (pair.collider1, pair.collider2)
                            );
                            assert_eq!(point.point, contact.point);
                            assert_eq!(point.normal, constraint.normal);
                            assert_eq!(point.effective_mass, solver.normal_part.effective_mass);
                            assert_eq!(point.closing_speed, -solver.normal_speed);
                        }
                        orders.insert(body1 == fixed);
                        observed = true;
                        for reference_first in [true, false] {
                            let reference = if reference_first { body1 } else { body2 };
                            if (reference == fixed && markers[0])
                                || (reference == moving && markers[1])
                            {
                                expected.push(
                                    points
                                        .iter()
                                        .map(|&point| {
                                            if reference_first {
                                                point
                                            } else {
                                                ContactTransfer {
                                                    reference: point.other,
                                                    reference_collider: point.other_collider,
                                                    other: point.reference,
                                                    other_collider: point.reference_collider,
                                                    normal: -point.normal,
                                                    impulse: -point.impulse,
                                                    ..point
                                                }
                                            }
                                        })
                                        .collect::<Vec<_>>(),
                                );
                            }
                        }
                    }
                    let actual: Vec<_> = reading
                        .groups()
                        .map(|points| points.collect::<Vec<_>>())
                        .collect();
                    assert_eq!(
                        actual, expected,
                        "structural views preserve the canonical manifold"
                    );
                }
                assert!(observed, "each marker combination meets the wall");
            }
        }
        assert_eq!(orders, [false, true].into_iter().collect());
    }

    /// A POINT'S GAP IS THE DISTANCE BETWEEN THE TWO SURFACES THERE, wherever the bodies' centres
    /// lie: a body closing at `v` from `h` away is due `h / v` after the step's start, by which a
    /// landing tells the points that struck together from those still clear (`debris::crumble`'s
    /// `due`). Mutants: the separation Avian stores, off by the centres' distance along the normal
    /// (here 3 m); the penetration, its sign turned. Fixture: a 6 m bar flying end on into the
    /// wall, square and leaning, where its upper and lower corners are 2 cm apart.
    #[test]
    fn a_points_gap_is_the_distance_between_the_surfaces_there() {
        const FACE_X: f32 = -0.25; // `wall`'s face toward −x.
        let (half, speed) = (Vec3::new(3.0, 0.5, 0.5), 4.0);
        for lean in [0.0, 0.02] {
            let mut app = world(1.0);
            wall(&mut app);
            let start = Vec3::new(FACE_X - half.x - 0.3, 0.0, 0.0);
            let bar = app
                .world_mut()
                .spawn((
                    Transform::from_translation(start).with_rotation(Quat::from_rotation_z(lean)),
                    RigidBody::Dynamic,
                    Collider::cuboid(2.0 * half.x, 2.0 * half.y, 2.0 * half.z),
                    ColliderDensity(1000.0),
                    LinearVelocity(Vec3::X * speed),
                    // Met while still clear, as a swept pair is.
                    SpeculativeCcd::default(),
                ))
                .id();
            app.update();
            let mut heights = Vec::new();
            for _ in 0..8 {
                let at = app.world().get::<Position>(bar).expect("a body").0;
                let turn = app.world().get::<Rotation>(bar).expect("a body").0;
                app.update();
                for point in (app.world().resource::<ContactTransfers>().groups()).flatten() {
                    let side = (turn.inverse() * (point.point - at)).signum();
                    let height = FACE_X - (at + turn * (half * side)).x;
                    let (due, true_due) = (point.gap / point.closing_speed, height / speed);
                    assert!(
                        (point.gap - height).abs() <= 1e-5 && (due - true_due).abs() <= 1e-5,
                        "lean {lean}: a corner {height} m from the wall reads {} m, due after \
                         {due} s and not {true_due} s",
                        point.gap
                    );
                    heights.push(height);
                }
                if !heights.is_empty() {
                    break;
                }
            }
            let nearest = heights.iter().copied().fold(f32::INFINITY, f32::min);
            assert!(
                nearest > 0.0,
                "lean {lean}: met clear of the wall, {heights:?}"
            );
            let apart = heights.iter().any(|height| height - nearest > 0.01);
            assert_eq!(apart, lean != 0.0, "{heights:?}");
        }
    }

    /// Destruction-model load readers need the actual exchange from finite surfaces too. A
    /// scaled custom warm start updates its accumulator, so subtracting an unapplied share again
    /// makes the reading disagree with the rigid body's momentum.
    #[test]
    fn finite_surface_readback_is_the_momentum_the_solver_moved() {
        use avian3d::dynamics::solver::solver_body::{SolverBodies, SurfaceCoordinate};
        #[derive(Component)]
        struct MovingSurface;
        fn bind(
            mut graph: ResMut<ConstraintGraph>,
            mut bodies: ResMut<SolverBodies>,
            surfaces: Query<(), With<MovingSurface>>,
        ) {
            for row in graph
                .colors
                .iter_mut()
                .flat_map(|color| &mut color.contact_constraints)
            {
                for (side, index) in [row.body_index1, row.body_index2].into_iter().enumerate() {
                    let Some(owner) = bodies.get_entity(index) else {
                        continue;
                    }; // Static side.
                    if !surfaces.contains(owner) {
                        continue;
                    } // Ordinary fixture body.
                    row.surface_coordinates[side] = Some(SurfaceCoordinate {
                        index: 0,
                        direction: if side == 0 { -Vec3::Z } else { Vec3::Z },
                    });
                    let body = bodies.get_mut(index).unwrap();
                    if body.surface_scratch.is_none() {
                        // Fixture: one surface, initially 1.5 m/s, scalar inertia 500 kg.
                        crate::track::surface_motion::free_fixture([1.5, 0.0], 500.0).install(body);
                    }
                }
            }
        }
        for coefficient in [1.0, 0.5] {
            let mut app = world(coefficient);
            app.add_systems(
                PhysicsSchedule,
                bind.in_set(SolverSystems::PreSubstep)
                    .after(
                        avian3d::dynamics::integrator::IntegrationSystems::UpdateVelocityIncrements,
                    )
                    .before(keep),
            );
            let moving = cube(&mut app, Vec3::new(-0.75, 0.0, 0.0), Vec3::ZERO);
            app.world_mut()
                .entity_mut(moving)
                .insert((MovingSurface, SleepingDisabled));
            app.update();
            let fixed = wall(&mut app);
            // Fixture: a constant 5 kN press; only contact and this force change momentum.
            let force = Vec3::X * 5000.0;
            app.world_mut()
                .entity_mut(moving)
                .insert(ConstantForce::new(force.x, force.y, force.z));
            let mut friction_seen = false;
            for _ in 0..32 {
                let (change, transferred, dt, _) = step(&mut app, moving, fixed);
                let applied = force * dt;
                // Resolution: f32 accumulation through substeps, relative to exchanged momentum.
                assert!(
                    (change - applied - transferred).length()
                        <= 1e-4 * (1.0 + change.length() + applied.length()),
                    "finite-surface reading {transferred:?} disagrees with momentum {change:?} at warm scale {coefficient}"
                );
                friction_seen |= transferred.z.abs() > 1e-3;
            }
            assert!(
                friction_seen,
                "the fixture must exchange tangential momentum"
            );
        }
    }
}
