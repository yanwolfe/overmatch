//! AUTHORITY: the game's building model meeting bodies (game state only). A standing cell returns
//! a body no more than its bonds can ([`fracture::bound`]), and its bonds take the work the body
//! does on it; a block one of whose ways of giving is spent ([`settle`]) is freed at rest and is
//! ordinary rubble from the next step on. Which cells answer is [`fracture::bound`]'s, and no rule
//! reads which dynamic body presses. A static or kinematic body is not read: the solver moves
//! neither it nor a fixed owner, so their contact returns nothing to bound.
//!
//! * [`bound_contacts`], inside the physics step after the narrow phase: groups each body's
//!   contact points on one construction into blocks ([`Standing::blocks`]), prices each
//!   ([`Standing::give_along`]), bounds what the points leaning each way return between them at
//!   that way's strength, and bounds the work all the block's points do between them at the
//!   least work its ways have left (`avian_ext::reaction_bound`). A point the law does not move
//!   (an unbreakable element, buried matter, a face slid along) stays rigid.
//! * [`BeltYield`], inside the step at the belts' Settle (`track::contact`), before
//!   [`bound_contacts`]: what standing matter returns a belt, which has no solver point.
//! * [`release`], after the step: counts the step's work on each cell ([`Live::work`]) and frees
//!   the blocks whose work is done ([`settle`]).
//!
//! One physics step runs between two [`release`]s: [`Pressed`] holds one step's points and group
//! indices, and `Bounds` holds a step's impulses and groups only until the next step starts.
//! [`bound_contacts`] asserts it.
//!
//! Resolution: the step ([`crate::sim_tick::SIM_STEP`]). Contacts are found once per step, from
//! the step's start poses, so a block spent inside a step answers nothing for the rest of it and
//! leaves at rest after it, and the cells behind it are met at the next step: a breach advances one
//! generation of blocks per step. Cells freed per second, the time a spent block stays silent, a
//! body's overlap with fresh fragments and the swept cut follow the tick; each block's force, work
//! and give, and the energy a pressing body loses, do not. The measurements, options and prices are
//! in
//! `.agents/scratch/strength-limited-contact-design-2026-11-21.md`, "What the tick decides"; the
//! step itself is playtest fork F22.
//!
//! The support check hears none of this: a freed owner is queued for it as changed, and it reads
//! weights alone.

use avian3d::collision::contact_types::{ContactGraph, ContactPair};
use avian3d::dynamics::integrator::VelocityIntegrationData;
use avian3d::dynamics::rigid_body::forces::AccumulatedLocalAcceleration;
use avian3d::dynamics::solver::schedule::SolverSystems;
use avian3d::prelude::{
    AngularVelocity, ComputedCenterOfMass, ComputedMass, ConstantForce, ConstantLinearAcceleration,
    ConstantLocalForce, ConstantLocalLinearAcceleration, Gravity, GravityScale, LinearVelocity,
    PhysicsSchedule, PhysicsStepSystems,
};

use super::fracture::bound::{Push, Rationed, Scratch, Standing, Way, Yield, taken};
use super::*;
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::track::contact::{Ask, FixedMatter, HullMotion, Kept};
use bevy::tasks::ParallelSliceMut;
use bevy::utils::Parallel;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One block a body presses on one construction ([`Standing::blocks`]), as the step priced it.
#[derive(Debug, Clone)]
struct Block {
    body: Entity,
    /// Ordered.
    cells: Vec<usize>,
    /// Each push's way to give, and its group of bounded points (`Bounds::group`).
    gives: Vec<(Yield, usize)>,
}

/// The speed of a body moving at `linear` and turning at `angular` (world) into a cell along
/// unit `into`, at `arm` from its centre of mass, m/s.
fn speed_into(linear: Vec3, angular: Vec3, arm: Vec3, into: Vec3) -> f32 {
    (linear + angular.cross(arm)).dot(into)
}

/// One body's press on one standing cell over a step.
#[derive(Debug, Clone, Copy)]
enum Point {
    /// A solver contact point on `cell`; its share of the work its block's points did is read
    /// after the solve (`Bounds::work`).
    Solved { cell: usize, at: At },
    /// A belt's ask. The belt law has no solver point and sets its friction itself, so the force
    /// is its support and both tangent terms (`track::contact::rubble::source_force`);
    /// [`BeltYield`] bounds the sum of a block's forces whole, and the work is counted along each
    /// whole force, where a solver point's is its normal impulse's alone.
    Asked {
        body: Entity,
        cell: usize,
        /// Where it presses, from the body's centre of mass at the step's start, m, world.
        arm: Vec3,
        /// Unit, from the body into the cell, world.
        into: Vec3,
        /// The body's speed into the cell there at the step's start, before the step's
        /// forces, m/s.
        entering: f32,
        /// What the belt's body kept of the force, N·s.
        kept: f32,
    },
}

/// What pressed one owner over a step, in the order the step met it: a belt's forces before the
/// contacts, bodies in entity order.
#[derive(Default, Debug)]
struct Press {
    points: Vec<Point>,
    blocks: Vec<Block>,
    /// The cells (ordered) each belt bears on as one block, how they give to it, and whether
    /// the belt crossed the give they had left while pressing harder than the most they return
    /// ([`Rationed`]).
    belts: Vec<(Vec<usize>, Yield, bool)>,
}

/// What pressed each owner since the last [`release`], which takes it every tick.
#[derive(Resource, Default, Debug)]
pub(crate) struct Pressed(BTreeMap<Entity, Press>);

/// One block's step, for the operator's instruments: the way its work reaches first, which is
/// the way it parts by. Work is kept per cell, never per way, and a step's impulse belongs to
/// points that several ways' groups share, so no way is the one that took the step's work:
/// `closing` and `returned` are this way's, and it may have carried nothing this step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlockRow {
    pub(crate) body: Entity,
    pub(crate) cells: usize,
    pub(crate) way: Way,
    /// N and J ([`fracture::bound::Price`]).
    pub(crate) price: [f64; 2],
    /// The body's speed along the push at the step's start, m/s.
    pub(crate) closing: f64,
    /// The work its cells' bonds have taken after the step, J.
    pub(crate) taken: f64,
    /// What its points returned along the push over the step, N·s.
    pub(crate) returned: f32,
}

/// The last step's account, for headless witnesses and operator instruments.
#[derive(Resource, Default, Debug)]
pub(crate) struct BoundAccount {
    pub(crate) blocks: Vec<BlockRow>,
    /// Freed cells: construction and chunk.
    pub(crate) freed: Vec<(u16, u16)>,
}

type Owners<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Position,
        &'static Rotation,
        &'static mut Breakage,
    ),
    Without<Piece>,
>;

type Owned<'w, 's> = Query<
    'w,
    's,
    (
        &'static ColliderOf,
        Option<&'static Element>,
        Option<&'static ChunkCollider>,
    ),
>;

/// A body the solver holds: its `SolverBodyIndex` requires the integration data.
type Movers<'w, 's> = Query<
    'w,
    's,
    (
        &'static RigidBody,
        &'static Position,
        &'static Rotation,
        &'static LinearVelocity,
        &'static AngularVelocity,
        &'static ComputedCenterOfMass,
        &'static VelocityIntegrationData,
        Option<&'static AccumulatedLocalAcceleration>,
        Option<&'static GravityScale>,
        (
            &'static ComputedMass,
            Option<&'static ConstantForce>,
            Option<&'static ConstantLocalForce>,
            Option<&'static ConstantLinearAcceleration>,
            Option<&'static ConstantLocalLinearAcceleration>,
        ),
    ),
>;

/// The standing cell of `owner` a collider of it shows at world `point`: a chunk's own, or the
/// nearest of an unbroken element's. `None` for matter the law does not move: an unbreakable
/// element, a buried cell.
fn cell(
    owner: &Breakage,
    pose: &Transform,
    element: Option<&Element>,
    chunk: Option<&ChunkCollider>,
    point: Vec3,
) -> Option<usize> {
    let c = match (chunk, element) {
        (Some(chunk), _) => usize::from(chunk.0),
        (None, Some(element)) => nearest_chunk(
            &owner.kind.layout,
            usize::from(element.0),
            pose.rotation.inverse() * (point - pose.translation),
        )?,
        (None, None) => panic!("a standing owner's colliders are elements and chunks"),
    };
    (owner.live.state.standing(c) && !owner.live.structure.buried(c)).then_some(c)
}

/// One contact point on a standing cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Touch {
    point: At,
    cell: usize,
    /// World.
    at: Vec3,
    /// Unit, from the body into the cell, in the owner's frame.
    into: DVec3,
}

/// The ways a body moving at `velocity` under `acceleration` (both in the owner's frame) pushes
/// the cells it meets at `touches`: along its travel, along the force that persists on it, and
/// along each face it presses. Each push's lean is the mean over the points that lean its way.
fn pushes(velocity: DVec3, acceleration: DVec3, touches: &[Touch]) -> Vec<Push> {
    let mut ways: Vec<DVec3> = [velocity, acceleration]
        .into_iter()
        .filter_map(DVec3::try_normalize)
        .collect();
    for touch in touches {
        if !ways.contains(&touch.into) {
            ways.push(touch.into);
        }
    }
    ways.into_iter()
        .map(|along| {
            let leans = (touches.iter())
                .map(|touch| touch.into.dot(along))
                .filter(|&lean| lean > 0.0);
            let (sum, count) =
                leans.fold((0.0, 0.0), |(sum, count), lean| (sum + lean, count + 1.0));
            Push {
                along,
                closing: velocity.dot(along),
                lean: if count > 0.0 { sum / count } else { 0.0 },
            }
        })
        .collect()
}

/// One body's press on one owner before its blocks are priced: every point on a standing cell,
/// and its blocks.
struct Pressing {
    body: Entity,
    points: Vec<Point>,
    blocks: Vec<Unpriced>,
}

/// One block before pricing ([`Standing::blocks`]): its cells (ordered), the touches on
/// them, the pushes it is priced along, and the work its cells' bonds have taken, J.
struct Unpriced {
    cells: Vec<usize>,
    on: Vec<Touch>,
    pushes: Vec<Push>,
    done: f64,
}

/// How a block gives along one push: the way, the points that lean its way, and its strength
/// over the step, N·s.
type Give = (Yield, Vec<Member>, f32);

impl Unpriced {
    /// How the block of `standing` gives along `push`, over a step of `dt` s: one unit of
    /// [`bound`]'s pricing. `None` when no way is open along it.
    fn give(&self, standing: Standing, push: Push, dt: f64, scratch: &mut Scratch) -> Option<Give> {
        let given = standing.give_along(&self.cells, push, scratch)?;
        // Every push bounds the points that lean its way, between them, at what the cells hold
        // (`Bounds::group`); a point in several groups takes the least.
        let members = (self.on.iter())
            .filter_map(|touch| {
                let lean = touch.into.dot(given.push.along) as f32;
                (lean > 0.0).then_some(Member {
                    at: touch.point,
                    lean,
                })
            })
            .collect();
        let most = (given.price.force * dt) as f32;
        Some((given, members, most))
    }
}

/// The blocks `body` presses at `touches` on the owner `standing` reads, and the pushes each is
/// priced along; `to_owner` turns the world into the owner's frame.
fn pressing(
    standing: Standing,
    to_owner: Quat,
    movers: &Movers,
    gravity: Vec3,
    body: Entity,
    touches: &[Touch],
) -> Pressing {
    // The velocities are the step's start: Avian adds a step's forces to its solver bodies
    // inside the substep (`integrate_velocities`) and writes them back to these components
    // after the solve.
    let (_, at, facing, linear, angular, centre, increment, local, scale, constant) =
        (movers.get(body)).expect("the body was read from this query");
    let (mass, force, local_force, steady, local_steady) = constant;
    let centre = at.0 + facing.0 * centre.0;
    // What Avian integrates before its contact solve: the forces applied to the body, its
    // constant ones and gravity (`pre_process_velocity_increments`).
    let acceleration = increment.linear_increment
        + force.map_or(Vec3::ZERO, |force| force.0 * mass.inverse())
        + steady.map_or(Vec3::ZERO, |steady| steady.0)
        + facing.0
            * (local.map_or(Vec3::ZERO, |local| local.linear)
                + local_force.map_or(Vec3::ZERO, |force| force.0 * mass.inverse())
                + local_steady.map_or(Vec3::ZERO, |steady| steady.0))
        + gravity * scale.map_or(1.0, |scale| scale.0);
    // Every point on a standing cell is read, in a bounded block or not.
    let points = (touches.iter())
        .map(|touch| Point::Solved {
            cell: touch.cell,
            at: touch.point,
        })
        .collect();
    let mut cells: Vec<usize> = touches.iter().map(|touch| touch.cell).collect();
    cells.sort_unstable();
    cells.dedup();
    let blocks = (standing.blocks(&cells).into_iter())
        .map(|cells| {
            let on: Vec<Touch> = (touches.iter())
                .filter(|touch| cells.binary_search(&touch.cell).is_ok())
                .copied()
                .collect();
            let met = on.iter().map(|touch| touch.at).sum::<Vec3>() / on.len() as f32;
            let velocity = linear.0 + angular.0.cross(met - centre);
            let pushes = pushes(
                (to_owner * velocity).as_dvec3(),
                (to_owner * acceleration).as_dvec3(),
                &on,
            );
            let done = taken(standing.work, &cells);
            Unpriced {
                cells,
                on,
                pushes,
                done,
            }
        })
        .collect();
    Pressing {
        body,
        points,
        blocks,
    }
}

/// `owner`'s structure as the law reads it. The gravity field it fills is a cache of the
/// state, so the caller passes the owner past change detection.
fn standing(owner: &mut Breakage) -> Standing<'_> {
    let live = &mut owner.live;
    Standing {
        structure: &live.structure,
        state: &live.state,
        shapes: &owner.kind.layout.blocks,
        preload: live
            .gravity
            .get(&live.structure, &live.state, &live.assessment),
        work: &live.work,
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct BoundContacts<'w, 's> {
    contacts: Res<'w, ContactGraph>,
    owned: Owned<'w, 's>,
    owners: Owners<'w, 's>,
    bodies: Query<'w, 's, &'static RigidBody>,
    movers: Movers<'w, 's>,
    gravity: Res<'w, Gravity>,
    time: Res<'w, Time>,
    bounds: ResMut<'w, Bounds>,
    pressed: ResMut<'w, Pressed>,
    stages: Option<Res<'w, Stages>>,
    scratch: Local<'s, Parallel<Scratch>>,
}

/// Resolution: owners' prefixes are tasks from this many; one owner has nothing to split. Not
/// measured: a higher floor waits on the prefixes' wall time on a hosted step (#416).
const PARALLEL_OWNERS: usize = 2;

/// `work` on each of `owners`, in their order whichever of `pool`'s workers takes which. An
/// owner's work reads its own state and the step's immutable inputs alone, so each is a task.
fn per_owner<T: Send, R: Send + 'static>(
    pool: &TaskPool,
    mut owners: &mut [T],
    work: impl Fn(&mut T) -> R + Sync,
) -> Vec<R> {
    if owners.len() < PARALLEL_OWNERS {
        return owners.iter_mut().map(work).collect();
    }
    let done = owners.par_splat_map_mut(pool, None, |_, owners| {
        owners.iter_mut().map(&work).collect::<Vec<R>>()
    });
    done.into_iter().flatten().collect()
}

/// Resolution: the fewest units that open a region; fewer are priced inline. Premise: a region
/// pays once each of two workers' halves holds 50 µs of work. Input: a unit costs 9.2 to 9.5 µs,
/// the whole stage's 2.83 to 2.92 CPU ms a tick in the hosted junction rubble before force-first
/// pricing (`.agents/scratch/hosted-profile-32hz-2026-12-01.md`) over the local junction drive's
/// mean of 307 units, so it overstates today's unit. 2 × 50 / 9.2 rounds up to 11. DERIVED,
/// hosted not measured (#416).
const PARALLEL_UNITS: usize = 11;

/// `work` on each of `units`, from [`PARALLEL_UNITS`] units by as many of `pool`'s workers as it
/// has threads, each claiming one index at a time from one cursor: a unit's cost follows the plug
/// behind its cells, which no count taken before pricing shows, so the finest claim balances
/// best, at one atomic increment a unit (`seam_units` counts a step's). The results come back in
/// the units' order, whichever worker took which. A worker holds its scratch around its claims,
/// which dispatch nothing.
fn claimed<U: Sync, R: Send + 'static>(
    pool: &TaskPool,
    units: &[U],
    scratch: &Parallel<Scratch>,
    work: impl Fn(&U, &mut Scratch) -> R + Sync,
) -> Vec<R> {
    let workers = pool.thread_num().min(units.len());
    if units.len() < PARALLEL_UNITS || workers < 2 {
        return scratch.scope(|scratch| units.iter().map(|unit| work(unit, scratch)).collect());
    }
    let next = AtomicUsize::new(0);
    let (next, work) = (&next, &work);
    let claims = pool.scope(|scope| {
        for _ in 0..workers {
            scope.spawn(async move {
                scratch.scope(|scratch| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= units.len() {
                            return done;
                        }
                        done.push((i, work(&units[i], scratch)));
                    }
                })
            });
        }
    });
    let mut results: Vec<Option<R>> = std::iter::repeat_with(|| None).take(units.len()).collect();
    for (i, result) in claims.into_iter().flatten() {
        assert!(
            results[i].replace(result).is_none(),
            "the cursor hands each index to one worker"
        );
    }
    (results.into_iter())
        .map(|result| result.expect("each worker claims until the cursor passes the end"))
        .collect()
}

/// Each owner's touches, by the body pressing them.
type Touched = BTreeMap<Entity, BTreeMap<Entity, Vec<Touch>>>;

impl BoundContacts<'_, '_> {
    /// Adds `pair`'s points on standing cells to `touches`, in its manifolds' order.
    fn meet(&self, pair: &ContactPair, touches: &mut Touched) {
        let sides = [
            (pair.collider1, pair.body2, -1.0),
            (pair.collider2, pair.body1, 1.0),
        ];
        for (collider, body, sign) in sides {
            let Some(body) = body else {
                continue; // A collider with no body presses nothing.
            };
            let Ok((of, element, chunk)) = self.owned.get(collider) else {
                continue; // Not construction matter.
            };
            let Ok((root, position, rotation, owner)) = self.owners.get(of.body) else {
                continue; // A piece or any other body: ordinary contact.
            };
            if !self.bodies.get(body).is_ok_and(RigidBody::is_dynamic) {
                continue; // Only a dynamic body pushes.
            }
            assert!(
                self.movers.contains(body),
                "a dynamic body in an active contact holds the solver's row: {body:?}"
            );
            let pose = owner.physics_frame((position, rotation));
            for (m, manifold) in pair.manifolds.iter().enumerate() {
                let into = (pose.rotation.inverse() * (sign * manifold.normal)).as_dvec3();
                for (n, point) in manifold.points.iter().enumerate() {
                    // Matter the law does not move answers rigidly.
                    if let Some(cell) = cell(owner, &pose, element, chunk, point.point) {
                        (touches.entry(root).or_default().entry(body).or_default()).push(Touch {
                            point: At {
                                contact: pair.contact_id,
                                manifold: m,
                                point: n,
                            },
                            cell,
                            at: point.point,
                            into,
                        });
                    }
                }
            }
        }
    }

    /// Every touching active pair's points on standing cells, in the pairs' order. A pair that
    /// does not touch holds no manifold: Avian's narrow phase sets `TOUCHING` from a non-empty
    /// manifold list and clears the list when a hook refuses the pair
    /// (`collision/narrow_phase/system_param.rs`), and the game's contact reduction rewrites only
    /// touching pairs (`avian_ext::contact_reduction`). Serial: one walk of a few lookups a pair,
    /// over about 1,486 pairs a tick in the hosted junction rubble (6,850 active less 5,364 that
    /// do not touch, MEASURED, `.agents/scratch/hosted-profile-32hz-2026-12-01.md`); whether it
    /// pays a region is not measured (#416).
    fn gather(&self) -> Touched {
        let mut touches = Touched::new();
        for pair in self.contacts.iter_active_touching() {
            self.meet(pair, &mut touches);
        }
        touches
    }
}

/// One owner's prefix: its bodies' touches go in, and its structure as the law reads it and the
/// bodies' blocks come out. Filling the preload takes the owner `&mut` ([`standing`]), so the
/// prefix takes the owner and leaves the `Standing` every unit of it reads.
struct Prefix<'a> {
    root: Entity,
    pressed: Option<(&'a mut Breakage, Quat, Vec<(Entity, Vec<Touch>)>)>,
    ready: Option<(Standing<'a>, Vec<Pressing>)>,
}

impl Prefix<'_> {
    /// The owner's bodies' blocks are found here, serially: a body's units are its blocks'
    /// pushes, so they exist only once its blocks do. Finding them walks the pressed cells and
    /// their members' runs ([`Standing::blocks`]): at most one element's chunks for each pressed
    /// cell, and none past the cell in an ungrained element, where a unit walks a plug; whether
    /// the prefix of an owner holding most of a tick's units needs splitting is not measured
    /// (#416).
    fn run(&mut self, movers: &Movers, gravity: Vec3, stages: Option<&Stages>) {
        let (owner, to_owner, bodies) = self.pressed.take().expect("an owner's prefix runs once");
        // The hosted pricing instrument: the preload's kernel dispatch reads the recorder.
        let standing =
            crate::construction::fracture::parts::record_factors(stages, move || standing(owner));
        let bodies = (bodies.iter())
            .map(|(body, touches)| pressing(standing, to_owner, movers, gravity, *body, touches))
            .collect();
        self.ready = Some((standing, bodies));
    }
}

/// Inside the physics step, between the narrow phase and the solver's constraints (module doc).
fn bound_contacts(mut p: BoundContacts) {
    bound(&mut p, ComputeTaskPool::get());
}

/// [`bound_contacts`] on `pool`. How a block gives along one push reads its owner's structure
/// and the step's immutable inputs alone, so the pricing is split into (block, push) units: each
/// owner's prefix first ([`per_owner`]), then every owner's units claimed from one list
/// ([`claimed`]). The bounds are handed over in owner, body, block and push order, the units'
/// own, whichever worker priced which.
fn bound(p: &mut BoundContacts, pool: &TaskPool) {
    let _bound = Stages::start(p.stages.as_deref(), Stage::Bound);
    assert!(
        (p.pressed.0.values()).all(|press| {
            let asked = |point: &Point| matches!(point, Point::Asked { .. });
            press.blocks.is_empty() && press.points.iter().all(asked)
        }),
        "a second physics step before `release` took the first one's points: `Bounds` holds a \
         step's impulses and groups only until the next step starts"
    );
    let dt = f64::from(p.time.delta_secs());
    let touches = p.gather();
    let mut owners: Vec<_> = (p.owners.iter_many_unique_mut(touches.keys()))
        .map(|owner| owner.expect("the owner was read from this query"))
        .collect();
    let mut prefixes: Vec<Prefix> = (owners.iter_mut().zip(touches))
        .map(|((_, position, rotation, owner), (root, bodies))| {
            let owner = owner.bypass_change_detection();
            let to_owner = owner.physics_frame((position, rotation)).rotation.inverse();
            Prefix {
                root,
                pressed: Some((owner, to_owner, bodies.into_iter().collect())),
                ready: None,
            }
        })
        .collect();
    let (movers, gravity) = (&p.movers, p.gravity.0);
    let stages = p.stages.as_deref();
    per_owner(pool, &mut prefixes, |prefix| {
        prefix.run(movers, gravity, stages)
    });
    let ready: Vec<(Entity, Standing, Vec<Pressing>)> = (prefixes.into_iter())
        .map(|prefix| {
            let (standing, bodies) = prefix.ready.expect("`per_owner` ran every owner's prefix");
            (prefix.root, standing, bodies)
        })
        .collect();
    let gives = {
        let units: Vec<(Standing, &Unpriced, Push)> = (ready.iter())
            .flat_map(|(_, standing, bodies)| {
                let blocks = bodies.iter().flat_map(|body| &body.blocks);
                blocks.flat_map(move |block| {
                    (block.pushes.iter()).map(move |&push| (*standing, block, push))
                })
            })
            .collect();
        if let Some(stages) = p.stages.as_deref() {
            stages.add(Work::SeamUnits, units.len() as u64);
        }
        claimed(
            pool,
            &units,
            &p.scratch,
            |&(standing, block, push), scratch| block.give(standing, push, dt, scratch),
        )
    };
    let mut gives = gives.into_iter();
    for (root, _, bodies) in ready {
        let press = p.pressed.0.entry(root).or_default();
        for Pressing {
            body,
            points,
            blocks,
        } in bodies
        {
            for point in &points {
                if let &Point::Solved { at, .. } = point {
                    p.bounds.read(at);
                }
            }
            press.points.extend(points);
            for block in blocks {
                let given: Vec<Give> = (block.pushes.iter())
                    .filter_map(|_| gives.next().expect("each push of a block is one unit"))
                    .collect();
                // Work is one scalar per cell, so the block parts when it reaches the least of
                // its ways': that is the work all its points may do between them
                // (`Bounds::budget`).
                let left = (given.iter())
                    .map(|(given, ..)| given.price.left(block.done))
                    .min_by(f64::total_cmp);
                // A block no way is open for is not bounded: its cells hold whatever presses them.
                if let Some(left) = left {
                    let gives = (given.into_iter())
                        .map(|(given, members, most)| (given, p.bounds.group(members, most)))
                        .collect();
                    let points = block.on.iter().map(|touch| touch.point);
                    p.bounds.budget(body, points, left as f32);
                    press.blocks.push(Block {
                        body,
                        cells: block.cells,
                        gives,
                    });
                }
            }
        }
    }
    assert!(gives.next().is_none(), "every unit is one push of a block");
}

/// `plug` parted from `breakage`'s standing matter: the joints on its boundary separate, and it
/// and whatever it alone held up are fallen. Returns the fragments they leave as. Internal joints
/// stay, so a plug leaves as the pieces its own bonds make.
pub(super) fn cut(
    breakage: &mut Breakage,
    plug: &ChunkGroup,
    tick: u32,
    entries: &mut Vec<Entry>,
) -> Vec<ChunkGroup> {
    let kind = &breakage.kind;
    let live = &mut breakage.live;
    let inside = |c: usize| plug.binary_search(&c).is_ok();
    // A boundary joint has one side inside, so a plug's ordered cells meet it once.
    let boundary: Vec<usize> = (plug.iter())
        .flat_map(|&c| live.state.incident(c))
        .copied()
        .filter(|&j| {
            let joint = &live.structure.joints[j];
            let b = matches!(joint.b, Side::Chunk(b) if inside(b));
            inside(joint.a) != b && !live.state.separated[j]
        })
        .collect();
    for &j in &boundary {
        live.state.cracked[j] = true;
        live.state.separated[j] = true;
        let joint = &live.structure.joints[j];
        live.swapped[usize::from(kind.layout.element_of[joint.a])] = true;
        if let Side::Chunk(b) = joint.b {
            live.swapped[usize::from(kind.layout.element_of[b])] = true;
        }
        entries.push(Entry {
            construction: breakage.construction,
            event: Event::Separate(RecordJoint(live.structure.wire(j))),
            tick,
        });
    }
    let mut fragments = crate::debris::crumble::fragments(&live.structure, &live.state, plug);
    for &c in plug {
        live.state.fate[c] = Fate::Fallen;
    }
    fragments.extend(fracture::loose_groups(&live.structure, &live.state));
    for &c in fragments.iter().flatten() {
        live.state.fate[c] = Fate::Fallen;
        live.swapped[usize::from(kind.layout.element_of[c])] = true;
    }
    fragments
}

/// `fragments` of `breakage` ([`cut`]) leaving at rest from `pose`, each a prepared body.
pub(super) fn depart(
    breakage: &Breakage,
    pose: Transform,
    fragments: Vec<ChunkGroup>,
    tick: u32,
    reusable: &ReusableColliders,
) -> Vec<PreparedDeparture> {
    ComputeTaskPool::get().scope(|scope| {
        let kind = &breakage.kind;
        for group in fragments {
            scope.spawn(async move {
                let launch = launch(kind, &breakage.live, &group, &[]);
                prepare_group(
                    Departure {
                        kind: kind.clone(),
                        construction: breakage.construction,
                        root: pose,
                        live: breakage.live.group(&group),
                        group,
                        launch,
                        tick,
                    },
                    reusable,
                )
            });
        }
    })
}

#[derive(bevy::ecs::system::SystemParam)]
struct Release<'w, 's> {
    pressed: ResMut<'w, Pressed>,
    bounds: Res<'w, Bounds>,
    account: ResMut<'w, BoundAccount>,
    owners: Owners<'w, 's>,
    movers: Query<'w, 's, (&'static LinearVelocity, &'static AngularVelocity)>,
    children: Query<'w, 's, &'static Children>,
    chunk_entities: ChunkChildren<'w, 's>,
    clock: Option<Res<'w, ShotClock>>,
    record: ResMut<'w, Record>,
    queue: ResMut<'w, Queue>,
    commands: Commands<'w, 's>,
    stages: Option<Res<'w, Stages>>,
}

/// One owner's step settled. Each of `press`'s points adds to its cell in `work` (per chunk, J),
/// in their order, the work it did over the step: a solver point's is its share of its block's
/// count, kept inside the solve (`Bounds::work`); a belt's is what the belt kept times the
/// body's speed into the cell there, the mean of the step's start and end, which is the work a
/// force constant over the step does whatever else pushed the body, floored at nothing.
///
/// A block then leaves by the way that takes least work when its cells' work has reached that
/// way's ([`fracture::bound::Price::spent`]), and on nothing else. A belt's block leaves when
/// its work is done, or the belt crossed the give it had left while pressing harder than the
/// cells returned. Returns the contact blocks' rows and the cells that leave.
fn settle(
    work: &mut [f64],
    press: &Press,
    bounds: &Bounds,
    movers: &Query<(&LinearVelocity, &AngularVelocity)>,
) -> (Vec<BlockRow>, BTreeSet<usize>) {
    for point in &press.points {
        let (cell, joules) = match *point {
            Point::Solved { cell, at } => {
                let share = bounds.work(at);
                assert!(
                    share.is_finite() && share >= 0.0,
                    "a share of a count is finite and not negative: {point:?} holds {share} J"
                );
                (cell, f64::from(share))
            }
            Point::Asked {
                body,
                cell,
                arm,
                into,
                entering,
                kept,
            } => {
                let Ok((linear, angular)) = movers.get(body) else {
                    continue; // The body left the world inside the tick: it advanced into nothing.
                };
                let leaving = speed_into(linear.0, angular.0, arm, into);
                let joules = f64::from(kept) * f64::from(0.5 * (entering + leaving));
                assert!(joules.is_finite(), "{point:?} did {joules} J");
                // A belt the cells pushed back did them no work.
                (cell, joules.max(0.0))
            }
        };
        work[cell] += joules;
    }
    let mut leaving = BTreeSet::new();
    let mut rows = Vec::with_capacity(press.blocks.len());
    for block in &press.blocks {
        let taken = taken(work, &block.cells);
        let (given, group) = (block.gives.iter())
            .min_by(|(a, _), (b, _)| a.price.work.total_cmp(&b.price.work))
            .expect("`bound` keeps only a block some way is open for");
        rows.push(BlockRow {
            body: block.body,
            cells: block.cells.len(),
            way: given.way,
            price: [given.price.force, given.price.work],
            closing: given.push.closing,
            taken,
            returned: bounds.returned(*group),
        });
        if given.price.spent(taken) {
            leaving.extend(&given.leaves);
        }
    }
    for (cells, given, crossed) in &press.belts {
        if given.price.spent(taken(work, cells)) || *crossed {
            leaving.extend(&given.leaves);
        }
    }
    (rows, leaving)
}

/// After the step: count the work it did on standing cells and free the blocks whose bonds are
/// spent (module doc). An owner's account and its cut read and write its own state, and read the
/// solve's results and the bodies' velocities, so owners are settled and cut in parallel
/// ([`per_owner`]); their record entries, deposits and departures are committed in owner order.
fn release(mut p: Release) {
    let _release = Stages::start(p.stages.as_deref(), Stage::Release);
    // The net protocol owns the shot clock; an authority composed without it (the offline
    // composition of `headless_test::headless_app_on`) records at tick zero, as its other laws do.
    let tick = p.clock.as_deref().map_or(0, |clock| clock.0.raw());
    p.account.blocks.clear();
    p.account.freed.clear();
    let pressed = std::mem::take(&mut p.pressed.0);
    let found: Vec<_> = p.owners.iter_many_unique_mut(pressed.keys()).collect();
    let mut owners: Vec<_> = (found.into_iter().zip(pressed))
        // An owner that left the world inside the step took its cells with it.
        .filter_map(|(owner, (root, press))| Some((root, owner.ok()?, press)))
        .collect();
    let (bounds, movers) = (&*p.bounds, &p.movers);
    let settled = per_owner(
        ComputeTaskPool::get(),
        &mut owners,
        |(_, (.., owner), press)| {
            // The work is no reader's change: what a view or the wire carries changes when cells
            // leave, in the cut.
            let work = &mut owner.bypass_change_detection().live.work;
            let (rows, leaving) = settle(work, press, bounds, movers);
            // Another law may have freed a cell first. The set walks ascending; no cell left
            // standing is no plug.
            let plug: Vec<usize> = (leaving.into_iter())
                .filter(|&c| owner.live.state.standing(c))
                .collect();
            let plug = (!plug.is_empty()).then(|| ChunkGroup::new(plug));
            let mut entries = Vec::new();
            let fragments =
                (plug.as_ref()).map_or_else(Vec::new, |plug| cut(owner, plug, tick, &mut entries));
            (rows, plug, fragments, entries)
        },
    );
    for ((root, (_, position, rotation, owner), _), (rows, plug, fragments, entries)) in
        owners.into_iter().zip(settled)
    {
        p.account.blocks.extend(rows);
        let Some(plug) = plug else {
            continue; // Nothing parted.
        };
        p.record.entries.extend(entries);
        let pose = owner.physics_frame((position, rotation));
        // A construction without children has no chunk collider to rehome.
        let reusable = reusable_colliders(p.children.get(root).ok(), &p.chunk_entities);
        let departures = depart(&owner, pose, fragments, tick, &reusable);
        (p.account.freed).extend(plug.iter().map(|&c| (owner.construction, c as u16)));
        p.queue.0.push(RawDeposit {
            changed: vec![root],
            ..default()
        });
        for departure in departures {
            spawn_prepared(&mut p.commands, departure);
        }
    }
}

/// Standing matter under the belts, as the contact law reads it ([`FixedMatter`]): each ask is
/// bounded by what its block of cells returns at the belt's speed at the step's start
/// ([`Standing::give_to_belt`]), and its press recorded for [`release`].
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct BeltYield<'w, 's> {
    owned: Owned<'w, 's>,
    owners: Owners<'w, 's>,
    time: Res<'w, Time>,
    pressed: ResMut<'w, Pressed>,
    stages: Option<Res<'w, Stages>>,
    scratch: Local<'s, Parallel<Scratch>>,
}

/// One belt body's asks of one owner: the ask's index, the cell it bears on, where (world), and
/// the force asked of the cell, N.
struct Belt {
    body: Entity,
    motion: HullMotion,
    forces: Vec<(usize, usize, Vec3, Vec3)>,
}

/// A belt's forces on one block of cells against what they return.
struct Borne {
    body: Entity,
    motion: HullMotion,
    /// The cells, ordered, and how they give to the belt; no way when none is open, and the
    /// cells bear whatever the belt presses with.
    cells: Vec<usize>,
    given: Option<Rationed>,
    /// The share of each force the body keeps: all of it up to the cells' bound.
    kept: f64,
    /// The ask, the cell it bears on, where it is applied (world), and the force asked, N.
    forces: Vec<(usize, usize, Vec3, Vec3)>,
}

/// The blocks of `standing` that `belt` presses, `to_owner` the world's rotation into the
/// owner's frame.
fn borne(
    standing: Standing,
    to_owner: Quat,
    belt: &Belt,
    dt: f64,
    scratch: &mut Scratch,
) -> Vec<Borne> {
    let mut cells: Vec<usize> = belt.forces.iter().map(|&(_, cell, ..)| cell).collect();
    cells.sort_unstable();
    cells.dedup();
    (standing.blocks(&cells).into_iter())
        .map(|cells| {
            let forces: Vec<_> = (belt.forces.iter().copied())
                .filter(|(_, cell, ..)| cells.binary_search(cell).is_ok())
                .collect();
            let total: Vec3 = forces.iter().map(|&(.., force)| force).sum();
            let met = forces.iter().map(|&(_, _, at, _)| at).sum::<Vec3>() / forces.len() as f32;
            let velocity = belt.motion.velocity_at(met);
            // No push when the belt's forces on these cells sum to nothing.
            let given = (to_owner * total)
                .as_dvec3()
                .try_normalize()
                .and_then(|along| {
                    let push = Push {
                        along,
                        closing: (to_owner * velocity).as_dvec3().dot(along),
                        lean: 1.0,
                    };
                    standing.give_to_belt(&cells, push, dt, scratch)
                });
            let pressing = f64::from(total.length());
            let kept = (given.as_ref())
                .map(|given| given.impulse / dt)
                .filter(|&most| pressing > most)
                .map_or(1.0, |most| most / pressing);
            Borne {
                body: belt.body,
                motion: belt.motion,
                cells,
                given,
                kept,
                forces,
            }
        })
        .collect()
}

/// Each belt's asks of standing matter against what that matter can return (module doc). Asks
/// are grouped by owner serially; each owner's cells are found and priced in parallel
/// ([`per_owner`]); presses are recorded in owner, body and block order.
impl FixedMatter for BeltYield<'_, '_> {
    fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept> {
        let _bound = Stages::start(self.stages.as_deref(), Stage::Bound);
        let dt = f64::from(self.time.delta_secs());
        let mut kept = vec![1.0; asks.len()];
        let mut asked = BTreeMap::<Entity, Vec<usize>>::new();
        for (index, ask) in asks.iter().enumerate() {
            assert!(
                self.owners.contains(ask.structure),
                "an ask names standing construction, which carries its Breakage from spawn: the \
                 belts and the pin ask only a structure that is no piece \
                 (`track::contact::StandingConstruction`), a frozen one being fixed matter"
            );
            asked.entry(ask.structure).or_default().push(index);
        }
        let mut owners: Vec<_> = (self.owners.iter_many_unique_mut(asked.keys()))
            .map(|owner| owner.expect("the owner was read from this query"))
            .collect();
        let mut pressed: Vec<_> = (owners.iter_mut().zip(asked))
            .map(|((_, position, rotation, owner), (root, indices))| {
                let owner = owner.bypass_change_detection();
                let pose = owner.physics_frame((position, rotation));
                (root, pose, owner, indices)
            })
            .collect();
        let (scratch, owned, stages) = (&*self.scratch, &self.owned, self.stages.as_deref());
        let borne = per_owner(
            ComputeTaskPool::get(),
            &mut pressed,
            |(root, pose, owner, indices)| {
                let mut belts = BTreeMap::<Entity, Belt>::new();
                for &index in indices.iter() {
                    let ask = &asks[index];
                    let (_, element, chunk) = (owned.get(ask.collider))
                        .expect("an ask names a contact collider of its owner");
                    let Some(cell) = cell(owner, pose, element, chunk, ask.point) else {
                        continue; // Matter the law does not move bears the whole force.
                    };
                    (belts.entry(ask.body).or_insert_with(|| Belt {
                        body: ask.body,
                        motion: ask.motion,
                        forces: Vec::new(),
                    }))
                    .forces
                    .push((index, cell, ask.point, ask.force));
                }
                let standing =
                    crate::construction::fracture::parts::record_factors(stages, move || {
                        standing(owner)
                    });
                let to_owner = pose.rotation.inverse();
                let borne: Vec<Borne> = scratch.scope(|scratch| {
                    (belts.values())
                        .flat_map(|belt| borne(standing, to_owner, belt, dt, scratch))
                        .collect()
                });
                (*root, borne)
            },
        );
        for (root, borne) in borne {
            let press = self.pressed.0.entry(root).or_default();
            for block in borne {
                for (ask, cell, at, force) in block.forces {
                    kept[ask] = block.kept;
                    let Ok(onto) = Dir3::new(force) else {
                        continue; // The belt bears nothing here.
                    };
                    let arm = at - block.motion.centre;
                    press.points.push(Point::Asked {
                        body: block.body,
                        cell,
                        arm,
                        into: *onto,
                        entering: speed_into(block.motion.linear, block.motion.angular, arm, *onto),
                        kept: (f64::from(force.length()) * block.kept * dt) as f32,
                    });
                }
                if let Some(rationed) = block.given {
                    let crossed = rationed.crossing && block.kept < 1.0;
                    press.belts.push((block.cells, rationed.given, crossed));
                }
            }
        }
        kept.into_iter()
            .map(|share| Kept::new(share as f32))
            .collect()
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Pressed>()
        .init_resource::<BoundAccount>()
        .add_systems(
            FixedPostUpdate,
            release
                .in_set(LawSet)
                .before(apply_deposits)
                .run_if(not(resource_exists::<ClientReplica>)),
        )
        .add_systems(
            PhysicsSchedule,
            // After the belts' Settle: their presses come first in each owner's `Press`, and
            // `pressing` reads the belts' forces on a body from its `VelocityIntegrationData` and
            // `AccumulatedLocalAcceleration`. After the run faces' clamps, so a step names its
            // groups in one order.
            bound_contacts
                .in_set(PhysicsStepSystems::Solver)
                .after(SolverSystems::PrepareSolverBodies)
                .after(crate::track::contact::BeltStep)
                .after(crate::track::contact::run_face::bound)
                .before(SolverSystems::PrepareContactConstraints)
                .run_if(not(resource_exists::<ClientReplica>)),
        );
}

#[cfg(test)]
mod tests;
