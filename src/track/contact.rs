//! The running gear's contact with the world, in the game's tank driving physics (game state only):
//! the belt's sampled support and grip (`forces`), the solids it reads (`rubble`, `world_contact`),
//! the rigid stop and side plates (`bump_stop`) and their faces' hook (`stop_contacts`), the belt's
//! face against loose pieces (`run_face`), and the support law's calibration (`envelope`).
//!
//! THE PASS ([`plugin`]). Every awake authority tank's belts are read, settled and closed once in
//! each physics step, inside it:
//! - **Read** ([`BeltRead`]), after the broad phase and before the narrow phase: advances
//!   [`Step`]. Each awake tank places its stations at its belt phase and reads the terrain field
//!   and the solids near it ([`forces::read`]), and writes the rise the faces' hook reads in the
//!   same step ([`TrackRise`]). A sleeping dynamic body a station bears on is woken, so it is in
//!   this step's solver when its force is set.
//! - **Settle** ([`BeltStep`]), in the solver after the joints are prepared and before the contact
//!   constraints: a tank in the solver that Read did not read (one the narrow phase woke, or one
//!   Read woke as a support) is read here, late. Each reading sets its patches on loose bodies
//!   aside ([`forces::SideReading::set_aside`]): their load is the most the belt's face returns to
//!   those bodies ([`LooseLoads`]). The rest is loaded against the hull's motion
//!   ([`forces::SideReading::settle`]) and every force is set: the hull's, what standing matter
//!   cannot return ([`FixedMatter`]), and the opposite on a dynamic support. [`Traction`] holds the
//!   step's load for the drivetrain, which opens after this set.
//! - **Close** ([`BeltClose`]), after the solver and before Avian's sleep pass: the pass's rest
//!   verdict and the drivetrain's ([`BeltHold`]) restart the sleep timer of a tank not at rest.
//!   Avian's rest test reads motion alone; the pass finds a tank at rest only with no sliding
//!   grip, only fixed supports (a moving one supplies no resting reference), and standing matter
//!   that returned all it was asked (matter that gives holds nothing at rest). It judges the
//!   sampled supports alone: grip on a loose piece holds the hull only where the piece is itself
//!   held, which nothing reads (the narrative, *Rest*).
//!
//! WHAT IS READ FROM WHERE, so that nothing counts twice. Two channels hold the hull: the sampled
//! patches, whose forces this pass sets, and the solver's faces (the run, the stop, the side
//! plates), whose answer to a step is found inside it, after Settle.
//! - *From this pass*: the patches' forces, and the law's load on loose pieces, the most the run
//!   returns. The hull is predicted to move under both ([`BeltLoad::reaction`]); what the faces'
//!   friction will be is not known yet, and left out.
//! - *From the last step's solver*, as history: each side's friction and grip limit
//!   ([`stop_contacts::reactions`]), for the Driver's sense and the capacity a stop is planned on,
//!   never for a belt's reaction.
//! - *Inside the solver*: an awake belt meets the faces' friction there. A resting tank's trial
//!   runs no solver, and meets in its place what the faces moved into its belts in its last step
//!   awake (`sim::DrivetrainStep`).
//!
//! Both readings are of one world: nothing integrates between Read and Settle, and the commands
//! applied between them are wakes (Read's and the faces' hook's), so every collider read is still
//! there at Settle. A force set at Settle acts in every substep of the step, and every wake of the
//! step has landed by Settle; `src/tests/avian_step_instants.rs` holds both on the shipped
//! composition. Settle removes no `Sleeping` and holds no `Commands`. The narrative is
//! `.agents/docs/design/track-model/track-contact.md`; the slices are
//! `.agents/scratch/track-contact-build-design-2026-12-04.md`.

pub(crate) mod bump_stop;
pub(crate) mod envelope;
pub mod forces;
pub(crate) mod rubble;
pub(crate) mod run_face;
pub(crate) mod stop_contacts;
pub(crate) mod world_contact;

use std::collections::BTreeMap;
use std::sync::Arc;
#[cfg(feature = "bitprobe")]
use std::sync::OnceLock;

use avian3d::dynamics::solver::solver_body::SolverBodyIndex;
use avian3d::prelude::{
    ColliderOf, ColliderTreeOptimization, ComputedAngularInertia, ComputedCenterOfMass,
    ComputedMass, Forces, Gravity, PhysicsSchedule, PhysicsStepSystems, Position,
    ReadRigidBodyForces, RigidBody, Rotation, SleepTimer, Sleeping, SolverSystems,
    WriteRigidBodyForces,
};
use bevy::ecs::query::QueryData;
use bevy::ecs::system::{StaticSystemParam, SystemParam, SystemParamItem};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};
use bevy::utils::Parallel;

#[cfg(feature = "bitprobe")]
use crate::bitprobe::BitprobeCapture;
use crate::contact_transfer::ContactTransfers;
use crate::cost::stages::{Stage, Stages, Work};
use crate::kind::Kind;
use crate::track::driver;
use crate::track::running_gear::RunningGear;
use crate::track::side::Side;
use crate::track::sim::{
    TrackContacts, TrackDrive, TrackGrip, TrackGripEffect, TrackGripElements, TrackRise,
};
use crate::track::terrain::TrackField;

use forces::{LoosePatch, SideReading, SideReport, SideState};
use rubble::{PieceData, PieceReadData, Push, RubbleBodies, RubbleQuery};
use stop_contacts::{BeltFace, HardReaction};

/// The physics step the pass runs in: Read advances it, so each step has one value.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Step(u64);

/// The Read instant (module doc).
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct BeltRead;

/// The Settle instant (module doc). Every force the belts set, and every [`Traction`], is set
/// inside it.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct BeltStep;

/// The Close instant (module doc).
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct BeltClose;

/// Place [`BeltRead`], [`BeltStep`] and [`BeltClose`] in the physics step (module doc).
pub(crate) fn configure_instants(app: &mut App) {
    app.configure_sets(
        PhysicsSchedule,
        (
            BeltRead
                .after(PhysicsStepSystems::BroadPhase)
                .before(PhysicsStepSystems::NarrowPhase),
            BeltStep
                .in_set(PhysicsStepSystems::Solver)
                .after(SolverSystems::PrepareJoints)
                .before(SolverSystems::PrepareContactConstraints),
            BeltClose
                .after(PhysicsStepSystems::Solver)
                .before(PhysicsStepSystems::Sleeping),
        ),
    );
}

/// A body's motion at the step's start, world: its centre of mass (m) and its linear (m/s) and
/// angular (rad/s) velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HullMotion {
    pub(crate) centre: Vec3,
    pub(crate) linear: Vec3,
    pub(crate) angular: Vec3,
}

impl HullMotion {
    /// The motion of the body `forces` reads, its centre of mass at `local_centre` in its frame.
    pub(crate) fn of(forces: &impl ReadRigidBodyForces, local_centre: Vec3) -> Self {
        Self {
            centre: forces.position() + forces.rotation() * local_centre,
            linear: forces.linear_velocity(),
            angular: forces.angular_velocity(),
        }
    }

    /// The body's velocity at world `point` (m/s).
    pub(crate) fn velocity_at(&self, point: Vec3) -> Vec3 {
        self.linear + self.angular.cross(point - self.centre)
    }
}

/// Standing construction to the belts: a structure that is no loose group of chunks.
/// A frozen piece (`crate::debris::freeze`) is a static body Avian holds fixed until it thaws, with
/// no bounded rows to give through, so it is fixed matter.
pub(crate) type StandingConstruction = (
    With<crate::contact_transfer::StructureBody>,
    Without<crate::construction::breakage::Piece>,
);

/// A belt's force pressing standing matter ([`FixedMatter`]): the structure and its collider, the
/// belt's hull and its motion, where (world) and the force on the matter (N).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ask {
    pub(crate) structure: Entity,
    pub(crate) collider: Entity,
    pub(crate) body: Entity,
    pub(crate) motion: HullMotion,
    pub(crate) point: Vec3,
    pub(crate) force: Vec3,
}

impl Ask {
    /// Hand the hull back the share of the force the matter does not return: it took the whole
    /// reaction at Settle and keeps `kept` of it.
    pub(crate) fn give_back(&self, kept: Kept, forces: &mut impl WriteRigidBodyForces) {
        forces.apply_force_at_point(self.force * (1.0 - kept.share()), self.point);
    }
}

/// The share of an [`Ask`]'s force the matter returns, which the belt's body keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kept(f32);

impl Kept {
    /// Panics outside 0 to 1: matter cannot return more than the belt pressed with.
    pub(crate) fn new(share: f32) -> Self {
        assert!(
            (0.0..=1.0).contains(&share),
            "matter returns a share of the force a belt pressed with, 0 to 1: {share}"
        );
        Self(share)
    }

    pub(crate) fn share(self) -> f32 {
        self.0
    }
}

/// Standing matter under the belts, which may return less than a belt presses with.
pub(crate) trait FixedMatter {
    /// Called once in each step at Settle with every tank's asks, in tank, side and contact
    /// order, before any give-back is set. Returns one [`Kept`] per ask, in order.
    fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept>;
}

/// Matter that returns whatever presses it: the track sandbox's.
impl FixedMatter for () {
    fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept> {
        vec![Kept(1.0); asks.len()]
    }
}

/// The hull as one pass reads it: its motion at the step's start and its explicit response to
/// forces.
struct HullBody {
    motion: HullMotion,
    /// 1/kg, and the world-frame inverse inertia (1/(kg m²)).
    inverse_mass: f32,
    inverse_inertia: Mat3,
    /// The acceleration the world adds to the applied forces (m/s²).
    gravity: Vec3,
}

impl HullBody {
    /// The change over `dt`, under `pushes` (each a force, N, and its point), of the hull's
    /// velocity field as the hull sees it: at `origin`, and in angular velocity. The hull turning
    /// under its own velocity is part of the frame, so a steady turn reads no change.
    fn step(
        &self,
        pushes: impl Iterator<Item = (Vec3, Vec3)>,
        origin: Vec3,
        dt: f32,
    ) -> (Vec3, Vec3) {
        let HullMotion {
            centre,
            linear,
            angular,
        } = self.motion;
        let (force, torque) = pushes
            .fold((Vec3::ZERO, Vec3::ZERO), |(sum, torque), (force, point)| {
                (sum + force, torque + (point - centre).cross(force))
            });
        let spin = self.inverse_inertia * torque * dt;
        let accel = force * self.inverse_mass + self.gravity - angular.cross(linear);
        (accel * dt + spin.cross(origin - centre), spin)
    }
}

/// What the belts met in one step, for the drivetrain ([`Traction`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct BeltLoad {
    /// The belt speeds the pass read at (m/s, `[left, right]`).
    pub(crate) speed: [f32; 2],
    /// The reaction each belt meets from the sampled patches if it holds `speed` while the hull
    /// moves under the forces the pass sets and the law's load on loose pieces (N), and that
    /// reaction's slope against its own speed (N s/m).
    pub(crate) reaction: [f32; 2],
    pub(crate) slope: [f32; 2],
    /// The contacts the Driver feels.
    pub(super) contacts: driver::Contacts,
}

impl BeltLoad {
    /// The load of `reports` and of the patches set aside as `loose`, read at belt `speed`, on
    /// `hull` over `dt`, with the solver's faces `hard` over the step before; `origin` is the
    /// hull's origin, where the reaction's slope against the hull's motion is taken.
    fn of(
        reports: &[SideReport; 2],
        loose: &[Vec<LoosePatch>; 2],
        speed: [f32; 2],
        hull: &HullBody,
        origin: Vec3,
        hard: [Option<HardReaction>; 2],
        dt: f32,
    ) -> Self {
        let set = (reports.iter().flat_map(|r| &r.apps)).map(|app| (app.force, app.point));
        let carried =
            (loose.iter().flatten()).map(|patch| (patch.normal * patch.load, patch.point));
        let motion = hull.step(set.chain(carried), origin, dt);
        Self {
            speed,
            reaction: reports
                .each_ref()
                .map(|r| r.belt_reaction - r.reaction_slope.under(motion)),
            slope: reports.each_ref().map(|r| r.reaction_slope.belt),
            contacts: driver::Contacts {
                soft: reports
                    .each_ref()
                    .map(|report| report.contacts.iter().map(|c| c.traction).sum()),
                grip: reports.iter().map(|report| report.grip_budget).sum(),
                rolling: (reports.iter().flat_map(|report| &report.contacts))
                    .map(|c| c.rolling_force)
                    .sum(),
                rolling_budget: reports.iter().map(|report| report.rolling_budget).sum(),
                hard,
            },
        }
    }

    /// The reaction each belt meets at `speeds` (N), along its slope from the speed it was read at.
    pub(crate) fn reaction_at(&self, speeds: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| self.reaction[i] + self.slope[i] * (speeds[i] - self.speed[i]))
    }
}

/// A tank's last settled load and the step it was settled in. Never hashed, replicated or rolled
/// back.
#[derive(Component, Default)]
pub(crate) struct Traction(Option<(Step, BeltLoad)>);

impl Traction {
    /// The load of `step`: a tank in the solver has it once [`BeltStep`] has run.
    pub(crate) fn of(&self, step: Step) -> &BeltLoad {
        match &self.0 {
            Some((at, load)) if *at == step => load,
            other => panic!(
                "a tank in the solver is settled in every step's BeltStep: its traction is of {:?}, \
                 the step is {step:?}",
                other.as_ref().map(|(at, _)| at)
            ),
        }
    }

    /// A sleeping tank's load: the load of the pass that found it at rest.
    pub(crate) fn at_rest(&self) -> &BeltLoad {
        &self
            .0
            .as_ref()
            .expect("a tank rests only after a pass found it at rest")
            .1
    }
}

/// The drivetrain's verdict on a step ([`super::sim::held`]). Never hashed, replicated or
/// rolled back.
#[derive(Component, Default)]
pub(crate) struct BeltHold(Option<(Step, bool)>);

impl BeltHold {
    pub(crate) fn write(&mut self, step: Step, held: bool) {
        self.0 = Some((step, held));
    }

    fn of(&self, step: Step) -> bool {
        match self.0 {
            Some((at, held)) if at == step => held,
            other => panic!(
                "the drivetrain commits every step its tank settled in: its hold is of {:?}, the \
                 step is {step:?}",
                other.map(|(at, _)| at)
            ),
        }
    }
}

/// Where a tank's pass stands in the step. Never hashed, replicated or rolled back.
#[derive(Component, Default)]
pub(crate) struct Pass(Phase);

impl Pass {
    /// Standing matter under the belts returned less than it was asked: the tank is not at rest.
    fn gave_way(&mut self) {
        match &mut self.0 {
            Phase::Settled { rest, .. } => *rest = false,
            _ => panic!("standing matter answers a settled pass"),
        }
    }

    /// Open the pass of `step` on `sides`, read against `solids`, and write the rise the faces'
    /// hook reads.
    fn open(
        &mut self,
        rise: &mut TrackRise,
        step: Step,
        sides: [SideReading; 2],
        solids: &Arc<RubbleBodies<'static>>,
    ) {
        assert!(
            matches!(self.0, Phase::Idle),
            "Close ends every pass in the step it was read in"
        );
        rise.write(&sides);
        self.0 = Phase::Read {
            step,
            sides: Box::new(sides),
            solids: solids.clone(),
        };
    }
}

impl TrackRise {
    /// Each side's links as `sides` hold them, for the faces' hook.
    fn write(&mut self, sides: &[SideReading; 2]) {
        for (links, reading) in self.0.iter_mut().zip(sides) {
            links.clear();
            links.extend_from_slice(reading.rise());
        }
    }
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    /// Read, against the snapshot of the solids it was read with.
    Read {
        step: Step,
        sides: Box<[SideReading; 2]>,
        solids: Arc<RubbleBodies<'static>>,
    },
    /// Settled; `rest` is the pass's verdict (module doc).
    Settled { step: Step, rest: bool },
}

/// Each collider some tank's last settled pass bore on, with the tanks it carries. Written at
/// Settle, so a resting tank keeps the entries of the pass it rested under; a tank whose
/// [`TrackContacts`] go (at despawn) leaves it.
#[derive(Resource, Default)]
pub(crate) struct Supports {
    tanks: bevy::ecs::entity::EntityHashMap<Vec<Entity>>,
    colliders: bevy::ecs::entity::EntityHashMap<Vec<Entity>>,
}

impl Supports {
    /// `tank`'s last pass bore on `colliders`, sorted and distinct.
    fn record(&mut self, tank: Entity, colliders: &[Entity]) {
        if self.colliders.get(&tank).map(Vec::as_slice) == Some(colliders) {
            return;
        }
        self.forget(tank);
        for &collider in colliders {
            self.tanks.entry(collider).or_default().push(tank);
        }
        self.colliders.insert(tank, colliders.to_vec());
    }

    fn forget(&mut self, tank: Entity) {
        for collider in self.colliders.remove(&tank).into_iter().flatten() {
            let carried = self
                .tanks
                .get_mut(&collider)
                .expect("every recorded collider indexes the tanks that bore on it");
            carried.retain(|&other| other != tank);
            if carried.is_empty() {
                self.tanks.remove(&collider);
            }
        }
    }
}

/// The support law's load on the loose bodies under each side of each tank settled in this step,
/// patch by patch: the most the belt's face returns to them (`run_face`). Written at Settle for its
/// `step`; a tank with no entry was not settled in it.
#[derive(Resource, Default)]
pub(crate) struct LooseLoads {
    step: Step,
    tanks: bevy::ecs::entity::EntityHashMap<[Vec<LoosePatch>; 2]>,
}

impl LooseLoads {
    /// `tank`'s patches on `side` in `step`; `None` for a tank not settled in it. A face that read
    /// another step's would leave the rows of a tank woken in this one without a bound.
    pub(crate) fn get(&self, step: Step, tank: Entity, side: Side) -> Option<&[LoosePatch]> {
        assert_eq!(
            self.step, step,
            "the faces read what the BeltStep of their own step set aside"
        );
        (self.tanks.get(&tank)).map(|sides| sides[side.index()].as_slice())
    }

    /// Fixture: `tank` settled in the first [`Step`], with its patches by side.
    #[cfg(test)]
    pub(crate) fn fixture(tank: Entity, patches: [Vec<LoosePatch>; 2]) -> Self {
        Self {
            step: Step::default(),
            tanks: [(tank, patches)].into_iter().collect(),
        }
    }
}

fn forget_supports(gone: On<Remove<TrackContacts>>, mut index: ResMut<Supports>) {
    index.forget(gone.entity);
}

/// The support index [`Rest`] reads and its forgetting. Mounted by [`plugin`],
/// [`super::sim::sim_plugin`] and `crate::debris`, whichever comes first; without the pass the
/// index stays empty.
pub(crate) struct RestPlugin;

impl Plugin for RestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Supports>()
            .add_observer(forget_supports);
    }
}

/// Mount [`RestPlugin`] unless another caller has.
pub(crate) fn mount_rest(app: &mut App) {
    if !app.is_plugin_added::<RestPlugin>() {
        app.add_plugins(RestPlugin);
    }
}

/// The only waker of a resting tank outside Avian's own island wake and the faces' hook.
#[derive(SystemParam)]
pub(crate) struct Rest<'w, 's> {
    supports: Res<'w, Supports>,
    sleeping: Query<'w, 's, (), With<Sleeping>>,
    belts: Query<'w, 's, (), With<TrackGripElements>>,
}

impl Rest<'_, '_> {
    /// Wake `tank`, whose drive would move it. Removing `Sleeping` is Avian's own wake of its
    /// island (`wake_on_remove_sleeping`, which zeroes the timer).
    pub(crate) fn demand(&self, tank: Entity, commands: &mut Commands) {
        assert!(
            self.belts.contains(tank),
            "only a tank with belts has a drive to demand: {tank}"
        );
        if !self.sleeping.contains(tank) {
            return; // Awake: its own next pass meets the drive.
        }
        commands.entity(tank).remove::<Sleeping>();
    }

    /// Wake every resting tank whose last pass bore on `collider`, which changed: it goes, is
    /// disabled, turns sensor or moves (`crate::debris`). An awake one meets the change in its own
    /// next pass.
    pub(crate) fn support_changed(&self, collider: Entity, commands: &mut Commands) {
        for &tank in self.supports.tanks.get(&collider).into_iter().flatten() {
            if self.sleeping.contains(tank) {
                commands.entity(tank).try_remove::<Sleeping>();
            }
        }
    }
}

/// The world each read stands on: each tank's running gear, the terrain field and the solids.
#[derive(SystemParam)]
pub(crate) struct Ground<'w, 's> {
    kinds: Query<'w, 's, &'static Kind>,
    field: Option<Res<'w, TrackField>>,
    rubble: RubbleQuery<'w, 's>,
    sleeping: Query<'w, 's, (), With<Sleeping>>,
    stages: Option<Res<'w, Stages>>,
}

/// One tank to read: its pose and belt state.
struct Source {
    tank: Entity,
    affine: Affine3A,
    drive: TrackDrive,
    grip: TrackGrip,
}

impl Source {
    fn of(
        tank: Entity,
        position: &Position,
        rotation: &Rotation,
        drive: &TrackDrive,
        grip: &TrackGrip,
    ) -> Self {
        Self {
            tank,
            affine: Affine3A::from_rotation_translation(rotation.0, position.0),
            drive: *drive,
            grip: *grip,
        }
    }
}

/// One source's sides as read, and the sleeping dynamic bodies they bear on.
struct Reading {
    sides: [SideReading; 2],
    asleep: Vec<Entity>,
}

impl Ground<'_, '_> {
    /// The running gear `source` stands on.
    fn gear(&self, source: &Source) -> &RunningGear {
        (self.kinds.get(source.tank))
            .expect("a tank's belts come with its kind")
            .running_gear()
    }

    /// Read every source against one snapshot of the solids near them, read through `bodies`.
    /// Returns each source's reading, in source order, and the snapshot.
    fn read<D: QueryData<ReadOnly = PieceReadData>, F: bevy::ecs::query::QueryFilter>(
        &self,
        sources: &[Source],
        bodies: &Query<D, F>,
    ) -> (Vec<Reading>, Arc<RubbleBodies<'static>>) {
        let oracle = (self.field.as_deref().and_then(|field| field.field.as_ref()))
            .expect("a dynamic tank is admitted only after its world publishes the terrain field");
        // Bevy 0.20.1's slice map returns chunks in input order, whichever worker ran them.
        let pool = ComputeTaskPool::get();
        let near: Vec<Vec<Entity>> = (sources.par_splat_map(pool, None, |_, chunk| {
            (chunk.iter())
                .map(|source| {
                    let mut near = self.rubble.near(
                        source.affine.translation.into(),
                        self.gear(source).rubble_radius(),
                    );
                    if let Some(stages) = self.stages.as_deref() {
                        stages.add(Work::BeltNearColliders, near.len() as u64);
                    }
                    near.retain(|&collider| self.rubble.owners.body(collider) != source.tank);
                    near
                })
                .collect::<Vec<_>>()
        }))
        .into_iter()
        .flatten()
        .collect();
        let mut every: Vec<Entity> = near.iter().flatten().copied().collect();
        every.sort_unstable();
        every.dedup();
        let mut solids = RubbleBodies::gather(&self.rubble, &every, bodies);
        solids.stages = self.stages.as_deref().cloned();
        let pairs: Vec<(&Source, &[Entity])> = (sources.iter())
            .zip(near.iter().map(Vec::as_slice))
            .collect();
        let read = (pairs.par_splat_map(pool, None, |_, chunk| {
            (chunk.iter())
                .map(|&(source, near)| {
                    let gear = self.gear(source);
                    let pieces = solids.for_source(source.tank, near);
                    let sides = Side::ALL.map(|side| {
                        let si = side.index();
                        let state = SideState {
                            speed: source.drive.sides[si].speed,
                            phase: source.drive.sides[si].phase,
                            grip: Vec2::from(source.grip.sides[si]),
                        };
                        forces::read(
                            &gear.side_input(side),
                            state,
                            source.affine,
                            gear.params(),
                            oracle,
                            &pieces,
                        )
                    });
                    let asleep = (sides.iter().flat_map(SideReading::colliders))
                        .filter_map(|collider| solids.moving_body(collider))
                        .filter(|&body| self.sleeping.contains(body))
                        .collect();
                    Reading { sides, asleep }
                })
                .collect::<Vec<_>>()
        }))
        .into_iter()
        .flatten()
        .collect();
        (read, Arc::new(solids))
    }
}

/// One tank as Read reads it and opens its pass.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct Opening {
    position: &'static Position,
    rotation: &'static Rotation,
    drive: &'static TrackDrive,
    grip: &'static TrackGrip,
    rise: &'static mut TrackRise,
    pass: &'static mut Pass,
}

/// Read (module doc), in parallel by tank; the sleeping supports are woken in ascending order.
pub(crate) fn read(
    mut step: ResMut<Step>,
    ground: Ground,
    bodies: Query<PieceReadData>,
    carriers: Query<(Entity, &RigidBody), (With<TrackGripElements>, Without<Sleeping>)>,
    mut tanks: Query<Opening>,
    mut commands: Commands,
) {
    let _stage = Stages::start(ground.stages.as_deref(), Stage::BeltRead);
    step.0 += 1;
    let sources: Vec<Source> = (carriers.iter())
        .filter(|(_, body)| body.is_dynamic())
        .map(|(tank, _)| {
            let held = tanks
                .get(tank)
                .expect("a dynamic belt carrier carries its spawn-built belt state and pose");
            Source::of(tank, held.position, held.rotation, held.drive, held.grip)
        })
        .collect();
    if sources.is_empty() {
        return; // No awake authority tank.
    }
    let (readings, solids) = ground.read(&sources, &bodies);
    let mut wakes: Vec<Entity> = (readings.iter())
        .flat_map(|reading| reading.asleep.iter().copied())
        .collect();
    wakes.sort_unstable();
    wakes.dedup();
    for body in wakes {
        commands.entity(body).remove::<Sleeping>();
    }
    let step = *step;
    for (source, reading) in sources.iter().zip(readings) {
        let mut tank = tanks
            .get_mut(source.tank)
            .expect("a source was read from this query");
        tank.pass.open(&mut tank.rise, step, reading.sides, &solids);
    }
}

/// One tank as Settle reads and writes it.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct Belted {
    entity: Entity,
    position: &'static Position,
    rotation: &'static Rotation,
    body: &'static RigidBody,
    forces: Forces,
    center_of_mass: &'static ComputedCenterOfMass,
    mass: &'static ComputedMass,
    inertia: &'static ComputedAngularInertia,
    drive: &'static TrackDrive,
    grip: &'static mut TrackGrip,
    elements: &'static mut TrackGripElements,
    effect: &'static mut TrackGripEffect,
    contacts: &'static mut TrackContacts,
    rise: &'static mut TrackRise,
    pass: &'static mut Pass,
    traction: &'static mut Traction,
    in_solver: bevy::ecs::query::Has<SolverBodyIndex>,
}

/// What one tank's settle leaves for the shared commit and the faces ([`LooseLoads`]).
#[derive(Default)]
struct Settled {
    asks: Vec<Ask>,
    pushes: Vec<Push>,
    colliders: Vec<Entity>,
    loose: [Vec<LoosePatch>; 2],
}

/// The inputs every tank's settle shares.
struct Shared<'a, 'w, 's> {
    step: Step,
    dt: f32,
    gravity: Vec3,
    hard: &'a BTreeMap<Entity, Vec<stop_contacts::BeltImpulse>>,
    hard_dt: f32,
    faces: &'a Query<'w, 's, (&'static BeltFace, &'static ColliderOf)>,
    /// The tank the differential probe captures, the greatest settled, and its capture.
    #[cfg(feature = "bitprobe")]
    probe: Option<(Entity, OnceLock<BitprobeCapture>)>,
}

/// Settle (module doc), with standing matter `M`: tanks settle in parallel, each setting its own
/// hull's forces, then [`commit`].
#[expect(
    clippy::too_many_arguments,
    reason = "a system's parameters are its world access, and a bundle of them with this one \
              user would hide nothing"
)]
pub(crate) fn settle<M: SystemParam + 'static>(
    step: Res<Step>,
    time: Res<Time>,
    gravity: Res<Gravity>,
    ground: Ground,
    transfers: Res<ContactTransfers>,
    faces: Query<(&'static BeltFace, &'static ColliderOf)>,
    mut bodies: ParamSet<(Query<PieceData>, Query<Belted>)>,
    mut matter: StaticSystemParam<M>,
    mut supports: ResMut<Supports>,
    mut loose: ResMut<LooseLoads>,
    #[cfg(feature = "bitprobe")] mut capture: Option<ResMut<BitprobeCapture>>,
) where
    for<'w, 's> SystemParamItem<'w, 's, M>: FixedMatter,
{
    let _stage = Stages::start(ground.stages.as_deref(), Stage::BeltSettle);
    #[cfg(feature = "bitprobe")]
    if let Some(capture) = capture.as_deref_mut() {
        capture.clear_tick();
    }
    let step = *step;
    read_late(step, &ground, &mut bodies);
    let hard = stop_contacts::by_owner(&transfers, &faces);
    let shared = Shared {
        step,
        dt: time.delta_secs(),
        gravity: gravity.0,
        hard: &hard,
        hard_dt: transfers.dt(),
        faces: &faces,
        #[cfg(feature = "bitprobe")]
        probe: capture.as_ref().and_then(|_| {
            (bodies.p1().iter())
                .filter(|tank| matches!(tank.pass.0, Phase::Read { .. }))
                .map(|tank| tank.entity)
                .max()
                .map(|tank| (tank, OnceLock::new()))
        }),
    };
    let mut settled: Parallel<Vec<(Entity, Settled)>> = Parallel::default();
    bodies.p1().par_iter_mut().for_each(|mut tank| {
        let Phase::Read {
            step,
            sides,
            solids,
        } = std::mem::take(&mut tank.pass.0)
        else {
            assert!(
                !(tank.body.is_dynamic() && tank.in_solver),
                "a dynamic tank in the solver at Settle was read in this step"
            );
            return; // Asleep, or a replica.
        };
        assert!(tank.in_solver, "a tank read in a step is in its solver");
        assert_eq!(step, shared.step, "Close ends every pass in its own step");
        let outcome = settle_tank(&mut tank, *sides, &solids, &shared);
        settled.scope(|all| all.push((tank.entity, outcome)));
    });
    let mut all = Vec::new();
    settled.drain_into(&mut all);
    all.sort_unstable_by_key(|(tank, _)| *tank);
    loose.step = step;
    loose.tanks.clear();
    (loose.tanks).extend(
        (all.iter_mut()).map(|(tank, outcome)| (*tank, std::mem::take(&mut outcome.loose))),
    );
    commit(&all, &mut matter, &mut bodies, &mut supports);
    #[cfg(feature = "bitprobe")]
    if let Some(capture) = capture.as_deref_mut()
        && let Some((tank, probe)) = shared.probe
    {
        *capture = BitprobeCapture {
            tanks_seen: all.len() as u32,
            tank: Some(tank),
            ..probe
                .into_inner()
                .expect("the probe's tank was read in this step, so it settled")
        };
    } // Otherwise no tank was read this step, and the capture stays clear.
}

/// The late read (module doc): every dynamic tank in the solver whose pass Read did not open.
fn read_late(
    step: Step,
    ground: &Ground,
    bodies: &mut ParamSet<(Query<PieceData>, Query<Belted>)>,
) {
    let sources: Vec<Source> = (bodies.p1().iter())
        .filter(|tank| {
            tank.body.is_dynamic() && tank.in_solver && matches!(tank.pass.0, Phase::Idle)
        })
        .map(|tank| {
            Source::of(
                tank.entity,
                tank.position,
                tank.rotation,
                tank.drive,
                tank.grip,
            )
        })
        .collect();
    if sources.is_empty() {
        return; // Every tank in the solver was read at Read.
    }
    // A sleeping dynamic support that is not loose wakes through the commit's force (`commit`); a
    // loose piece wakes with the tank's island, through the run's contact.
    let (readings, solids) = ground.read(&sources, &bodies.p0());
    let mut tanks = bodies.p1();
    for (source, reading) in sources.iter().zip(readings) {
        let mut tank = tanks
            .get_mut(source.tank)
            .expect("a late source was read from this query");
        tank.pass.open(&mut tank.rise, step, reading.sides, &solids);
    }
}

/// Settle one tank: load its `sides`, read against `solids`, against its hull, set its hull's
/// forces, and write its grip, telemetry, verdict and [`Traction`]. Returns what the shared commit
/// sets.
fn settle_tank(
    tank: &mut BeltedItem,
    mut sides: [SideReading; 2],
    solids: &RubbleBodies,
    shared: &Shared,
) -> Settled {
    let step = shared.step;
    let rotation = tank.rotation.0;
    // avian3d 0.8 dynamics/integrator/mod.rs: the increments are inverse mass times force plus
    // gravity, and the rotated inverse inertia times torque. A tank locks no axis and carries no
    // damping; the solver's gyroscopic term is left out.
    let hull = HullBody {
        motion: HullMotion::of(&tank.forces, tank.center_of_mass.0),
        inverse_mass: tank.mass.inverse(),
        inverse_inertia: tank.inertia.rotated(rotation).inverse().to_mat3(),
        gravity: shared.gravity,
    };
    let loose = sides.each_mut().map(|side| {
        side.set_aside(
            |collider| solids.loose_body(collider),
            |p| hull.motion.velocity_at(p),
        )
    });
    tank.rise.write(&sides);
    let [left, right] = sides;
    let elements = &mut tank.elements.sides;
    #[cfg_attr(
        not(feature = "bitprobe"),
        expect(
            unused_mut,
            reason = "only bitprobe takes its probes out of the reports"
        )
    )]
    let mut reports = [
        left.settle(shared.dt, |p| hull.motion.velocity_at(p), &mut elements[0]),
        right.settle(shared.dt, |p| hull.motion.velocity_at(p), &mut elements[1]),
    ];
    for (si, report) in reports.iter().enumerate() {
        tank.grip.sides[si] = [report.state.grip.x, report.state.grip.y];
    }
    #[cfg(feature = "bitprobe")]
    if let Some((selected, captured)) = &shared.probe
        && *selected == tank.entity
    {
        captured
            .set(BitprobeCapture {
                contact_inputs: reports
                    .each_mut()
                    .map(|report| std::mem::take(&mut report.bitprobe_contacts)),
                element_outputs: reports
                    .each_mut()
                    .map(|report| std::mem::take(&mut report.bitprobe_elements)),
                belt_reaction: [reports[0].belt_reaction, reports[1].belt_reaction],
                ..Default::default()
            })
            .expect("a parallel query visits its selected capture tank exactly once");
    }
    let hard = stop_contacts::reactions(
        // No entry: no solver contact touched this tank's belt faces over the step before.
        shared.hard.get(&tank.entity).map_or(&[], Vec::as_slice),
        shared.hard_dt,
        shared.faces,
    );
    let speed = tank.drive.sides.map(|side| side.speed);
    tank.traction.0 = Some((
        step,
        BeltLoad::of(
            &reports,
            &loose,
            speed,
            &hull,
            tank.position.0,
            hard,
            shared.dt,
        ),
    ));
    let grips = reports.iter().any(|report| report.grip_budget > 0.0);
    let grip_slides = grips && !reports.iter().any(|report| report.grip_reserve);
    let contacts = || reports.iter().flat_map(|report| &report.contacts);
    let rest =
        !grip_slides && contacts().all(|contact| contact.collider.is_none_or(|c| solids.fixed(c)));
    tank.pass.0 = Phase::Settled { step, rest };
    let mut colliders: Vec<Entity> = contacts().filter_map(|contact| contact.collider).collect();
    colliders.sort_unstable();
    colliders.dedup();
    let outcome = Settled {
        asks: solids.asks(tank.entity, hull.motion, contacts()),
        pushes: rubble::reactions(solids, contacts()),
        colliders,
        loose,
    };
    let mut effect = TrackGripEffect {
        traction_capacity_n: hard.iter().flatten().map(|hard| hard.grip).sum(),
        ..default()
    };
    for (si, report) in reports.into_iter().enumerate() {
        effect.belt_reaction[si] = report.belt_reaction;
        for contact in &report.contacts {
            effect.tangential_force += contact.tangential_force();
            effect.rolling_force += contact.rolling_force;
            effect.traction_capacity_n += contact.mu * contact.load_elastic;
            effect.tangential_torque +=
                (contact.point - hull.motion.centre).cross(contact.tangential_force());
        }
        // Left then right, each in emission order. The pass's verdict alone restarts the rest
        // timer (Close), so a force leaves it alone, as a solver contact does.
        for app in &report.apps {
            tank.forces
                .non_waking()
                .apply_force_at_point(app.force, app.point);
        }
        tank.contacts.0[si] = report.contacts;
    }
    #[cfg(any(test, feature = "bitprobe"))]
    {
        effect.field_digest = crate::track::sim::coarse_grip_digest(&tank.elements);
    }
    *tank.effect = effect;
    outcome
}

/// The shared commit, in ascending tank order: standing matter is asked once; each belt keeps what
/// its matter returns, and a tank whose matter returned less is not at rest; each dynamic support
/// takes the opposite force; the support index is written.
fn commit<M: SystemParam + 'static>(
    settled: &[(Entity, Settled)],
    matter: &mut StaticSystemParam<M>,
    bodies: &mut ParamSet<(Query<PieceData>, Query<Belted>)>,
    supports: &mut Supports,
) where
    for<'w, 's> SystemParamItem<'w, 's, M>: FixedMatter,
{
    let asks: Vec<Ask> = (settled.iter())
        .flat_map(|(_, outcome)| outcome.asks.iter().copied())
        .collect();
    let kept = matter.yield_to(&asks);
    assert_eq!(
        kept.len(),
        asks.len(),
        "standing matter answers every ask once"
    );
    let mut tanks = bodies.p1();
    for (ask, kept) in asks.iter().zip(kept) {
        if kept.share() < 1.0 {
            let mut tank = tanks
                .get_mut(ask.body)
                .expect("a belt's force on matter is asked for its settled tank");
            tank.pass.gave_way();
            ask.give_back(kept, &mut tank.forces.non_waking());
        }
    }
    let mut pieces = bodies.p0();
    for (tank, outcome) in settled {
        for push in &outcome.pushes {
            let (mut forces, ..) = pieces.get_mut(push.body).expect(
                "a support read at Read stands at Settle: only wakes are applied between them",
            );
            // The waking call: a support asleep here (one a late-read tank bears on) restarts its
            // timer, wakes at this step's sleep pass and takes the force in its first step awake,
            // one step late. Read wakes every other sleeping support before the solver.
            forces.apply_force_at_point(push.force, push.point);
        }
        supports.record(*tank, &outcome.colliders);
    }
}

/// Close (module doc). Serial: per tank, one match and at most one store, so the loop holds no
/// evaluation another worker could take; a parallel dispatch is unpriced against it.
#[expect(
    clippy::type_complexity,
    reason = "one tank's pass, the drivetrain's verdict and the sleep timer it restarts"
)]
pub(crate) fn close(
    step: Res<Step>,
    stages: Option<Res<Stages>>,
    mut tanks: Query<
        (
            &RigidBody,
            bevy::ecs::query::Has<SolverBodyIndex>,
            &mut Pass,
            &BeltHold,
            Option<&mut SleepTimer>,
        ),
        With<TrackGripElements>,
    >,
) {
    let _stage = Stages::start(stages.as_deref(), Stage::BeltClose);
    let step = *step;
    for (body, in_solver, mut pass, hold, timer) in &mut tanks {
        match std::mem::take(&mut pass.0) {
            Phase::Settled { step: at, rest } => {
                assert_eq!(at, step, "Close ends every pass in its own step");
                if !(rest && hold.of(step)) {
                    timer
                        .expect("a tank in the solver carries Avian's sleep timer")
                        .0 = 0.0;
                }
            }
            Phase::Read { .. } => panic!("a pass read in a step is settled in it"),
            Phase::Idle => assert!(
                !(body.is_dynamic() && in_solver),
                "a dynamic tank in the solver at Close had its pass in that step"
            ),
        }
    }
}

/// The pass reads spatial queries inside the step, which an in-place tree optimization leaves
/// unavailable (`ColliderTreeOptimization::optimize_in_place`).
fn refuse_in_place_tree(tree: Res<ColliderTreeOptimization>) {
    assert!(
        !tree.optimize_in_place,
        "the belts read the collider tree between the broad and narrow phases: leave \
         ColliderTreeOptimization::optimize_in_place false"
    );
}

/// Mount the pass (module doc) once, with standing matter `M`: the game passes
/// `crate::construction::breakage::bounded::BeltYield`, the track sandbox `()`. Also mounts the
/// faces' admission and binding, the belt's face and the support index. Added after the
/// physics plugins.
pub(crate) fn plugin<M: SystemParam + 'static>(app: &mut App)
where
    for<'w, 's> SystemParamItem<'w, 's, M>: FixedMatter,
{
    assert!(
        !app.world().contains_resource::<Step>(),
        "the belts' pass is mounted once per app"
    );
    mount_rest(app);
    configure_instants(app);
    app.add_plugins((world_contact::plugin, run_face::plugin))
        .init_resource::<Step>()
        .init_resource::<LooseLoads>()
        .add_systems(Startup, refuse_in_place_tree)
        .add_systems(
            PhysicsSchedule,
            (
                read.in_set(BeltRead),
                settle::<M>.in_set(BeltStep),
                close.in_set(BeltClose),
                stop_contacts::prepare_belt_surfaces
                    .in_set(SolverSystems::PreSubstep)
                    .before(crate::contact_transfer::PrepareReading),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::forces::{ForceApp, ReactionSlope};
    use super::*;
    use crate::track::derive::G;

    /// A HULL THE LAW HOLDS STILL IS PREDICTED TO STAND STILL, whichever channel carries its
    /// weight: the sampled patches' reaction is read against the hull's motion over the step, so a
    /// tank half on ground and half on rubble would otherwise charge its belts for a fall and a turn
    /// it does not make. Mutants: the load on loose pieces left out; put at the hull's centre.
    /// Fixture: a 30 t hull, half its weight on one patch behind its centre and half on a loose one
    /// before it, the reaction falling by 1 N for each m/s and rad/s.
    #[test]
    fn a_hull_half_on_loose_pieces_is_predicted_to_stand_still() {
        const MASS: f32 = 30_000.0;
        let dt = crate::sim_tick::SIM_STEP.dt();
        let hull = HullBody {
            motion: HullMotion {
                centre: Vec3::ZERO,
                linear: Vec3::ZERO,
                angular: Vec3::ZERO,
            },
            inverse_mass: 1.0 / MASS,
            inverse_inertia: Mat3::from_diagonal(Vec3::splat(1.0 / MASS)),
            gravity: Vec3::NEG_Y * G,
        };
        let half = MASS * G / 2.0;
        let mut reports = [SideReport::default(), SideReport::default()];
        reports[0].apps.push(ForceApp {
            force: Vec3::Y * half,
            point: Vec3::new(0.0, -1.0, 1.5),
            collider: None,
        });
        for report in &mut reports {
            report.reaction_slope = ReactionSlope {
                belt: 0.0,
                linear: Vec3::ONE,
                angular: Vec3::ONE,
            };
        }
        let ahead = LoosePatch {
            body: Entity::PLACEHOLDER,
            place: Vec2::new(0.0, -1.5),
            load: half,
            point: Vec3::new(0.0, -1.0, -1.5),
            normal: Vec3::Y,
        };
        let reaction = |loose: [Vec<LoosePatch>; 2]| {
            let still = [0.0; 2];
            BeltLoad::of(&reports, &loose, still, &hull, Vec3::ZERO, [None; 2], dt).reaction
        };
        // Resolution: f32 round-off of the balance.
        let rounding = 1e-4 * G * dt;
        assert!(
            reaction([vec![ahead], Vec::new()])
                .iter()
                .all(|r| r.abs() < rounding),
            "a balanced hull is predicted to move"
        );
        assert!(
            reaction([Vec::new(), Vec::new()])
                .iter()
                .all(|r| r.abs() > rounding),
            "fixture: the hull falls and turns without its loose support"
        );
    }
}
