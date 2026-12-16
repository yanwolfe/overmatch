//! The pin, in the game's tank driving physics on loose pieces (game state only): a piece under the
//! track is part of the ground in a step exactly when reactions at its rests can return every
//! press on it. The narrative, its risks and its alternatives are the design's
//! (`.agents/scratch/pinning-design-2026-12-11.md`).
//!
//! - **Who is judged.** Each loose piece (a dynamic body carrying `Dominance`, which a loose
//!   piece's kind requires: `crate::debris::DebrisPiece`) a station or a stop of a tank read this
//!   step bears on, and each loose piece a pinned piece above it presses. A tank is never judged:
//!   its own suspension carries it. A tank read late (Settle) has its patches on loose pieces set
//!   aside for the step: no verdict covers them.
//! - **Its rests**: each point the narrow phase reports, before reduction, on its pairs with its
//!   supports: fixed matter, standing construction, a dynamic body the pin does not judge, and a
//!   loose piece lower than it (by its centre of mass, against gravity), which is the chain.
//! - **Its presses.** One wrench over the step: the stations' normal forces (the support law,
//!   evaluated here), its weight, its momentum against its supports (`m(v − v_s)/Δt` and its
//!   angular twin) and the reactions the pinned pieces above it pass down. Beside it, each press of
//!   unknown size by its direction ([`Press`]): a stop's along its normal at each point it touches
//!   the piece, and a pinned piece's share of such a press, passed down. The belt's shear is no
//!   press: the shear is capped instead ([`Pins::grip`]).
//! - **The test** ([`judge`]): reactions without tension inside the rests' friction cones return
//!   the wrench, and each press of unknown size at a unit of it, a press's line read to within
//!   [`MARGIN`]. Such reactions form a convex cone, so a press returned at one size is returned at
//!   any, with the wrench. One equal spring at each rest splits a press ([`answer`]); where that
//!   cascade finds no split, the cones' own search does ([`exists`]), which admits a squeeze no
//!   press drives: a piece between upright walls holds.
//! - **The chain**, top-down: a support judged free takes its points from the pieces above, which
//!   are judged again. Verdicts only fall, so it ends.
//! - **Pinned**: still for the step. Every axis is locked (`LockedAxes`), so no row moves it and it
//!   moves at the velocity written alone, its supports' ([`fit`]), the test's result: its rows on
//!   fixed matter and on other pinned pieces carry nothing, both sides' inverse mass being zero
//!   (avian3d 0.8 `solver/contact/normal_part.rs:121`). It stands one solver rank above free
//!   bodies and tanks ([`PINNED`]), so their rows on it take the softness of rows on ground
//!   (`solver/contact/mod.rs:182`). The track meets it as standing construction, through the
//!   support, the stop and the side slices, and the belt's face stands aside
//!   (`super::run_face::assign`). The stations' force on it goes to its chain's ends
//!   ([`Pins::ends`]), its momentum too: nothing on fixed matter, an `Ask` on standing
//!   construction (the force alone), a force on a dynamic body.
//! - **Free**: rank 0, no axis locked, an ordinary Avian body the belt's face meets
//!   (`super::run_face`).
//! - **A step that changes a piece's rank starts all its pairs cold.** What a pair stores is the
//!   impulse its last step took under the other rank. A row that carries nothing keeps it, changed
//!   only by its softness's decay (`ContactNormalPart::solve_impulse` at zero effective mass), and
//!   each substep reports it as moved (`crate::contact_transfer`): a pinned piece's rests would
//!   keep the face's press it took free. A freed piece would take whole the hull's weight its rows
//!   with the hull hold.
//!
//! Instant: `NarrowPhaseSystems::Last`, before `reduce_contacts`, the rank's other reader, and so
//! before `SolverSystems::PrepareSolverBodies` reads rank and velocity. [`Pins`] holds the step's
//! verdicts until the next.

use std::collections::BTreeMap;

use avian3d::collision::contact_types::ContactId;
use avian3d::prelude::{
    AngularVelocity, ColliderOf, ComputedAngularInertia, ComputedCenterOfMass, ComputedMass,
    ContactGraph, Dominance, Gravity, LinearVelocity, LockedAxes, Position, RigidBody,
    RigidBodyColliders, Rotation,
};
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::math::{DVec3, Mat3};
use bevy::prelude::*;

use super::bump_stop::BumpStop;
use super::rubble::Push;
use super::{HullMotion, Pass, Phase};
use crate::contact_transfer::StructureBody;
use crate::cost::stages::{Stage, Stages};

/// The rank of a pinned piece: one above free bodies and tanks, under fixed matter's. An order,
/// not a magnitude.
pub(crate) const PINNED: Dominance = Dominance(1);

/// The rank of a free piece, Avian's default.
const FREE: Dominance = Dominance(0);

/// Resolution: a pivot of the rests' stiffness, scaled to their spread, under this share of its
/// largest diagonal is a motion they do not resist. Rests on a line read as f32 contact points
/// keep a lever about it near 1e-7 of their spread, a stiffness near 1e-14; a base a millimetre
/// wide over a metre keeps 1e-6 (DERIVED). The cut lies between, nearer neither.
const SINGULAR: f64 = 1e-9;

/// Resolution: the edges of the pyramid [`exists`] reads a rest's friction cone as, inscribed in
/// it. Between two edges it under-reads the friction by at most `1 − cos(π/8)`, 7.6 % (DERIVED).
const EDGES: usize = 8;

/// Resolution: in [`exists`], a share of the press under this is rounding, read as returned. Its
/// sums run over a press of unit size and edges of unit normal part, in f64.
const ROUNDING: f64 = 1e-9;

/// Resolution: [`exists`]'s search ends by Bland's rule; one past this many pivots is a bug.
const PIVOTS: usize = 1024;

/// Resolution: how far (m) a press's line may pass from where the rests return it and still be
/// returned, read in [`exists`] as a moment of this times its force. The narrow phase's points
/// are f32 world points a few ulps off the surfaces they join (MEASURED: a stop's point on a
/// piece's top edge read 8 µm outside its base, 9 m from the origin), and at a 1.5 km map's edge
/// an ulp is 61 µm (DERIVED). A press on a base's edge is on it: a stop pressing a piece's top
/// face meets its edges.
const MARGIN: f32 = 1e-3;

/// The step's verdicts, written by [`pin`] and read until the next step's.
#[derive(Resource, Default)]
pub(crate) struct Pins {
    pinned: EntityHashMap<Pin>,
    /// Each pinned piece's momentum, as forces on the dynamic bodies at its chain's ends.
    pushes: Vec<Push>,
}

/// One pinned piece's step.
#[derive(Clone, Debug)]
struct Pin {
    /// The most shear its rests' cones take on top of the load, per newton of the stations'
    /// normal force on it.
    grip: f32,
    ends: Vec<End>,
}

/// A share of a pinned piece's load that a chain's end takes, at the end's rest point (world).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct End {
    pub(crate) at: Vec3,
    pub(crate) share: f32,
    pub(crate) taker: Taker,
}

/// What takes a share at a chain's end. Fixed matter takes nothing and is not listed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Taker {
    /// Standing construction, asked what it returns.
    Structure { structure: Entity, collider: Entity },
    /// A dynamic body the pin does not judge.
    Body(Entity),
}

impl Pins {
    /// The most shear per newton of a station's load that pinned `body` returns, `None` where it
    /// is not pinned this step: the belt's face meets it.
    pub(crate) fn grip(&self, body: Entity) -> Option<f32> {
        self.pinned.get(&body).map(|pin| pin.grip)
    }

    pub(crate) fn is_pinned(&self, body: Entity) -> bool {
        self.pinned.contains_key(&body)
    }

    /// Whether pinned `body` is a resting reference as fixed matter is: its chain ends at fixed
    /// matter or standing construction alone, never on a hull that moves.
    pub(crate) fn rests(&self, body: Entity) -> bool {
        (self.pinned.get(&body)).is_some_and(|pin| {
            (pin.ends.iter()).all(|end| matches!(end.taker, Taker::Structure { .. }))
        })
    }

    /// Where the stations' force on pinned `body` goes.
    pub(crate) fn ends(&self, body: Entity) -> &[End] {
        &(self.pinned.get(&body))
            .expect("a pinned piece's ends are read only while it is pinned")
            .ends
    }

    /// The pinned pieces' momentum, as forces over the step on dynamic bodies.
    pub(crate) fn pushes(&self) -> &[Push] {
        &self.pushes
    }
}

#[cfg(test)]
impl Pins {
    /// Fixture: `bodies` pinned on fixed matter, with no grip.
    pub(crate) fn fixture(bodies: impl IntoIterator<Item = Entity>) -> Self {
        let pin = Pin {
            grip: 0.0,
            ends: Vec::new(),
        };
        Self {
            pinned: (bodies.into_iter())
                .map(|body| (body, pin.clone()))
                .collect(),
            ..Self::default()
        }
    }
}

/// What holds one side of a rest point.
#[derive(Clone, Copy, Debug)]
enum Support {
    /// Terrain, a frozen piece, a static or kinematic body (with its motion).
    Fixed(Option<HullMotion>),
    Structure {
        structure: Entity,
        collider: Entity,
    },
    /// A dynamic body the pin does not judge.
    Body {
        body: Entity,
        motion: HullMotion,
    },
    /// A loose piece lower in the chain, by its place in the step's pieces.
    Piece(usize),
}

/// One point a support holds the piece at: world point, the unit normal its force on the piece
/// takes, and the pair's friction.
#[derive(Clone, Copy, Debug)]
struct Rest {
    at: Vec3,
    normal: Vec3,
    mu: f32,
    on: Support,
}

impl Rest {
    /// Its support's velocity at it, a lower piece moving as `below` gives its motion.
    fn carried(&self, below: impl Fn(usize) -> HullMotion) -> Vec3 {
        match self.on {
            Support::Fixed(motion) => motion.map_or(Vec3::ZERO, |m| m.velocity_at(self.at)),
            Support::Structure { .. } => Vec3::ZERO,
            Support::Body { motion, .. } => motion.velocity_at(self.at),
            Support::Piece(at) => below(at).velocity_at(self.at),
        }
    }
}

/// Each tank's pass, pose and motion.
type Tanks<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Pass,
        &'static Position,
        &'static Rotation,
        &'static ComputedCenterOfMass,
        &'static LinearVelocity,
        &'static AngularVelocity,
    ),
>;

/// Every other body's kind, pose, motion, mass, rank and colliders.
type Bodies<'w, 's> = Query<
    'w,
    's,
    (
        &'static RigidBody,
        &'static Position,
        &'static Rotation,
        &'static ComputedCenterOfMass,
        &'static LinearVelocity,
        &'static AngularVelocity,
        &'static ComputedMass,
        &'static ComputedAngularInertia,
        Option<&'static Dominance>,
        Option<&'static RigidBodyColliders>,
    ),
    Without<Pass>,
>;

/// What the pin writes of a judged piece: its rank, locked axes and velocity.
type Writes<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Dominance,
        &'static mut LockedAxes,
        &'static mut LinearVelocity,
        &'static mut AngularVelocity,
    ),
    Without<Pass>,
>;

fn motion(
    position: &Position,
    rotation: &Rotation,
    com: &ComputedCenterOfMass,
    linear: &LinearVelocity,
    angular: &AngularVelocity,
) -> HullMotion {
    HullMotion {
        centre: position.0 + rotation.0 * com.0,
        linear: linear.0,
        angular: angular.0,
    }
}

/// A press of unknown size on a piece, by its direction: forces at points (N per unit of the
/// press, world).
type Press = Vec<(Vec3, Vec3)>;

/// What a read tank bears on one loose piece with: each station's point and force on it (N,
/// world), each point a stop touches it at with the unit direction the stop would press it along,
/// and the tanks these belong to, which hold it from above and support nothing.
#[derive(Clone, Default)]
struct Loads {
    stations: Vec<(Vec3, Vec3)>,
    stops: Vec<(Vec3, Vec3)>,
    loaders: Vec<Entity>,
}

/// A gathered piece.
struct Piece {
    body: Entity,
    motion: HullMotion,
    /// Its centre's height against gravity (m), which orders the chain.
    height: f32,
    mass: f32,
    /// World inertia tensor (kg·m²).
    inertia: Mat3,
    loads: Loads,
    rests: Vec<Rest>,
}

/// A pinned piece's splits, for the rests it was judged on: of its wrench, each rest's force on it
/// (N, world; zero where it opened), and of each press of unknown size, the same per unit of it.
struct Held {
    rests: Vec<usize>,
    forces: Vec<Vec3>,
    presses: Vec<Vec<Vec3>>,
}

/// A pinned piece's step: its splits, the rigid motion its supports carry it at (linear at its
/// centre, angular) and its chain's ends.
struct Pinned {
    held: Held,
    motion: (Vec3, Vec3),
    ends: Vec<End>,
}

/// The pin (module doc).
#[expect(
    clippy::too_many_arguments,
    reason = "the step's clock and gravity, the contact graph, the read tanks and their stops, \
              the colliders' bodies and kinds, and the bodies read then written"
)]
pub(crate) fn pin(
    mut pins: ResMut<Pins>,
    time: Res<Time>,
    gravity: Res<Gravity>,
    stages: Option<Res<Stages>>,
    mut graph: ResMut<ContactGraph>,
    tanks: Tanks,
    stops: Query<(Entity, &ColliderOf), With<BumpStop>>,
    collider_of: Query<&ColliderOf>,
    structures: Query<(), With<StructureBody>>,
    mut bodies: ParamSet<(Bodies, Writes)>,
) {
    let _stage = Stages::start(stages.as_deref(), Stage::Pin);
    let last: Vec<Entity> = pins.pinned.keys().copied().collect();
    pins.pinned.clear();
    pins.pushes.clear();
    let loads = loads(&tanks, &stops, &graph, &collider_of, &bodies.p0());
    if loads.is_empty() && last.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let up = -gravity.0.normalize_or_zero();
    let pieces = gather(
        &loads,
        up,
        &graph,
        &tanks,
        &collider_of,
        &structures,
        &bodies.p0(),
    );
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        (pieces[b].height, pieces[b].body)
            .partial_cmp(&(pieces[a].height, pieces[a].body))
            .expect("a gathered piece's height is finite")
    });
    let held = verdicts(&pieces, &order, dt, gravity.0);
    let pinned = carry(&pieces, &order, held);
    let changed = commit(&mut pins, &mut bodies.p1(), &pieces, pinned, last, dt);
    let read = bodies.p0();
    let mut cold: Vec<ContactId> = Vec::new();
    for body in changed {
        let colliders = (read.get(body).expect("a ranked piece is a body").9)
            .expect("a piece whose rank changed has the colliders it was judged by");
        for collider in colliders.iter() {
            cold.extend(
                graph
                    .contact_pairs_with(collider)
                    .map(|pair| pair.contact_id),
            );
        }
    }
    cold.sort_unstable_by_key(|id| id.0);
    cold.dedup();
    for id in cold {
        let (_, pair) = graph
            .get_mut_by_id(id)
            .expect("a pair just read is in the graph");
        for point in pair.manifolds.iter_mut().flat_map(|m| &mut m.points) {
            point.warm_start_normal_impulse = 0.0;
            point.warm_start_tangent_impulse = Vec3::ZERO;
        }
    }
}

/// What every tank read this step bears on each loose piece with: its stations' loads, and its
/// stops' points on the piece from their touching pairs.
fn loads(
    tanks: &Tanks,
    stops: &Query<(Entity, &ColliderOf), With<BumpStop>>,
    graph: &ContactGraph,
    collider_of: &Query<&ColliderOf>,
    read: &Bodies,
) -> EntityHashMap<Loads> {
    fn bearing(loads: &mut EntityHashMap<Loads>, body: Entity, tank: Entity) -> &mut Loads {
        let piece = loads.entry(body).or_default();
        if !piece.loaders.contains(&tank) {
            piece.loaders.push(tank);
        }
        piece
    }
    let mut loads: EntityHashMap<Loads> = EntityHashMap::default();
    let mut reading = EntityHashSet::default();
    for (tank, pass, position, rotation, com, linear, angular) in tanks {
        let Phase::Read { sides, solids, .. } = &pass.0 else {
            continue; // Asleep, read late at Settle, or a replica.
        };
        reading.insert(tank);
        let hull = motion(position, rotation, com, linear, angular);
        for side in sides.iter() {
            for (collider, point, force) in side.loads(|p| hull.velocity_at(p)) {
                if let Some(body) = solids.loose_body(collider) {
                    bearing(&mut loads, body, tank)
                        .stations
                        .push((point, force));
                }
            }
        }
    }
    for (stop, of) in stops {
        if !reading.contains(&of.body) {
            continue; // Its tank was not read: as its stations, it bears on nothing judged.
        }
        for pair in graph.contact_pairs_with(stop) {
            if !(pair.is_touching() && pair.generates_constraints()) {
                continue;
            }
            // The stop presses the other collider along the normal from it.
            let (other, sign) = if pair.collider1 == stop {
                (pair.collider2, 1.0)
            } else {
                (pair.collider1, -1.0)
            };
            let body = collider_of.get(other).map_or(other, |of| of.body);
            let loose = read
                .get(body)
                .is_ok_and(|(kind, .., rank, _)| kind.is_dynamic() && rank.is_some());
            if loose {
                let piece = bearing(&mut loads, body, of.body);
                for manifold in &pair.manifolds {
                    for point in &manifold.points {
                        piece.stops.push((point.point, manifold.normal * sign));
                    }
                }
            }
        }
    }
    loads
}

/// Each loose piece a station or a stop bears on, then each loose piece below one, with its rests:
/// its touching pairs' points but those of the tanks loading it and of the pieces above it.
fn gather(
    loads: &EntityHashMap<Loads>,
    up: Vec3,
    graph: &ContactGraph,
    tanks: &Tanks,
    collider_of: &Query<&ColliderOf>,
    structures: &Query<(), With<StructureBody>>,
    read: &Bodies,
) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut index: EntityHashMap<usize> = EntityHashMap::default();
    let mut add = |body: Entity, pieces: &mut Vec<Piece>| {
        if let Some(&at) = index.get(&body) {
            return at;
        }
        let (kind, position, rotation, com, linear, angular, mass, inertia, ..) = read
            .get(body)
            .expect("a loose piece carries Avian's body state");
        assert!(kind.is_dynamic(), "a judged loose piece is dynamic");
        let motion = motion(position, rotation, com, linear, angular);
        pieces.push(Piece {
            body,
            motion,
            height: motion.centre.dot(up),
            mass: mass.value(),
            inertia: inertia.rotated(rotation.0).tensor().to_mat3(),
            // A piece found below the stations bears none of them.
            loads: loads.get(&body).cloned().unwrap_or_default(),
            rests: Vec::new(),
        });
        index.insert(body, pieces.len() - 1);
        pieces.len() - 1
    };
    let mut loaded: Vec<Entity> = loads.keys().copied().collect();
    loaded.sort_unstable();
    for body in loaded {
        add(body, &mut pieces);
    }
    let mut next = 0;
    while next < pieces.len() {
        let (body, height) = (pieces[next].body, pieces[next].height);
        let colliders: Vec<Entity> = (read.get(body).expect("a gathered piece is a body").9)
            .expect("a gathered piece has the collider it was found by")
            .iter()
            .collect();
        let mut rests = Vec::new();
        for collider in colliders {
            for pair in graph.contact_pairs_with(collider) {
                if !(pair.is_touching() && pair.generates_constraints()) {
                    continue;
                }
                let (other, sign) = if pair.collider1 == collider {
                    (pair.collider2, -1.0)
                } else {
                    (pair.collider1, 1.0)
                };
                let other_body = collider_of.get(other).map_or(other, |of| of.body);
                let on = if let Ok((tank, _, position, rotation, com, linear, angular)) =
                    tanks.get(other_body)
                {
                    if pieces[next].loads.loaders.contains(&tank) {
                        continue; // The tank pressing it holds it from above.
                    }
                    let motion = motion(position, rotation, com, linear, angular);
                    Support::Body { body: tank, motion }
                } else if let Ok((kind, position, rotation, com, linear, angular, .., rank, _)) =
                    read.get(other_body)
                {
                    let motion = motion(position, rotation, com, linear, angular);
                    if kind.is_static() && structures.contains(other_body) {
                        Support::Structure {
                            structure: other_body,
                            collider: other,
                        }
                    } else if kind.is_static() {
                        Support::Fixed(None)
                    } else if kind.is_kinematic() {
                        Support::Fixed(Some(motion))
                    } else if rank.is_none() {
                        Support::Body {
                            body: other_body,
                            motion,
                        }
                    } else if (motion.centre.dot(up), other_body) < (height, body) {
                        Support::Piece(add(other_body, &mut pieces))
                    } else {
                        continue; // Above it: a load, passed down if it is pinned.
                    }
                } else {
                    Support::Fixed(None) // A collider with no body is fixed to the solver.
                };
                for manifold in &pair.manifolds {
                    for point in &manifold.points {
                        rests.push(Rest {
                            at: point.point,
                            normal: manifold.normal * sign,
                            mu: manifold.friction,
                            on,
                        });
                    }
                }
            }
        }
        pieces[next].rests = rests;
        next += 1;
    }
    pieces
}

/// Top-down in `order`: each piece judged on the rests of supports not yet freed, until no verdict
/// falls (module doc). Per piece, its splits where it is pinned.
fn verdicts(pieces: &[Piece], order: &[usize], dt: f32, gravity: Vec3) -> Vec<Option<Held>> {
    let mut free = vec![false; pieces.len()];
    loop {
        let mut passed: Vec<Vec<(Vec3, Vec3)>> = vec![Vec::new(); pieces.len()];
        let mut presses: Vec<Vec<Press>> = vec![Vec::new(); pieces.len()];
        let mut held: Vec<Option<Held>> = (0..pieces.len()).map(|_| None).collect();
        let mut fell = false;
        for &at in order {
            let piece = &pieces[at];
            let pressed = !(piece.loads.stations.is_empty()
                && piece.loads.stops.is_empty()
                && passed[at].is_empty()
                && presses[at].is_empty());
            if free[at] || !pressed {
                continue; // Freed, or nothing above bears on it.
            }
            let rests: Vec<usize> = (0..piece.rests.len())
                .filter(|&k| !matches!(piece.rests[k].on, Support::Piece(j) if free[j]))
                .collect();
            let unknown: Vec<Press> = (piece.loads.stops.iter())
                .map(|&point| vec![point])
                .chain(presses[at].drain(..))
                .collect();
            match judge(piece, &rests, &passed[at], &unknown, pieces, dt, gravity) {
                Some(answer) => {
                    for (&k, &force) in answer.rests.iter().zip(&answer.forces) {
                        if let Support::Piece(below) = piece.rests[k].on {
                            passed[below].push((piece.rests[k].at, -force));
                        }
                    }
                    for split in &answer.presses {
                        let mut shares: BTreeMap<usize, Press> = BTreeMap::new();
                        for (&k, &force) in answer.rests.iter().zip(split) {
                            if let Support::Piece(below) = piece.rests[k].on
                                && force != Vec3::ZERO
                            {
                                shares
                                    .entry(below)
                                    .or_default()
                                    .push((piece.rests[k].at, -force));
                            }
                        }
                        for (below, share) in shares {
                            presses[below].push(share);
                        }
                    }
                    held[at] = Some(answer);
                }
                None => (free[at], fell) = (true, true),
            }
        }
        if !fell {
            return held;
        }
    }
}

/// Bottom-up in `order`: each pinned piece moves with its pressed supports, and its load's
/// shares reach its chain's ends.
fn carry(pieces: &[Piece], order: &[usize], mut held: Vec<Option<Held>>) -> Vec<Option<Pinned>> {
    let mut pinned: Vec<Option<Pinned>> = (0..pieces.len()).map(|_| None).collect();
    for &at in order.iter().rev() {
        let Some(answer) = held[at].take() else {
            continue;
        };
        let piece = &pieces[at];
        let pressed: Vec<(usize, Vec3)> = (answer.rests.iter().zip(&answer.forces))
            .filter(|(_, force)| **force != Vec3::ZERO)
            .map(|(&k, &force)| (k, force))
            .collect();
        let lower = |below: usize| {
            pinned[below]
                .as_ref()
                .expect("a pinned piece's supports below are pinned and carried first")
        };
        let below = |below: usize| {
            let (linear, angular) = lower(below).motion;
            HullMotion {
                centre: pieces[below].motion.centre,
                linear,
                angular,
            }
        };
        let carried =
            (pressed.iter()).map(|&(k, _)| (piece.rests[k].at, piece.rests[k].carried(below)));
        let motion = fit(piece.motion.centre, carried)
            .expect("the rests a wrench's split presses fix one rigid motion ([`judge`])");
        let total: f32 = (pressed.iter())
            .map(|&(k, force)| force.dot(piece.rests[k].normal))
            .sum();
        let mut ends = Vec::new();
        for &(k, force) in &pressed {
            let rest = &piece.rests[k];
            let share = force.dot(rest.normal) / total;
            let taker = match rest.on {
                Support::Fixed(_) => continue,
                Support::Structure {
                    structure,
                    collider,
                } => Taker::Structure {
                    structure,
                    collider,
                },
                Support::Body { body, .. } => Taker::Body(body),
                Support::Piece(below) => {
                    ends.extend(lower(below).ends.iter().map(|end| End {
                        share: end.share * share,
                        ..*end
                    }));
                    continue;
                }
            };
            ends.push(End {
                at: rest.at,
                share,
                taker,
            });
        }
        pinned[at] = Some(Pinned {
            held: answer,
            motion,
            ends,
        });
    }
    pinned
}

/// Commit, in entity order: each pinned piece's rank, locked axes and velocity, its momentum to
/// its chain's dynamic ends and its verdict; rank 0 and no axis locked for each piece pinned last
/// step or gathered that is not pinned now. The rank and the locks change together. Returns the
/// pieces whose rank changed.
fn commit(
    pins: &mut Pins,
    write: &mut Writes,
    pieces: &[Piece],
    pinned: Vec<Option<Pinned>>,
    last: Vec<Entity>,
    dt: f32,
) -> Vec<Entity> {
    let mut writes: Vec<(&Piece, Pinned)> = (pieces.iter().zip(pinned))
        .filter_map(|(piece, pinned)| Some((piece, pinned?)))
        .collect();
    writes.sort_unstable_by_key(|(piece, _)| piece.body);
    let mut changed = Vec::new();
    for (piece, pinned) in writes {
        let (mut rank, mut locks, mut v, mut w) = write
            .get_mut(piece.body)
            .expect("a judged piece carries its rank, locked axes and velocity");
        if rank.set_if_neq(PINNED) {
            *locks = LockedAxes::ALL_LOCKED;
            changed.push(piece.body);
        }
        (v.0, w.0) = pinned.motion;
        let momentum = (piece.motion.linear - pinned.motion.0) * piece.mass / dt;
        for end in &pinned.ends {
            if let Taker::Body(body) = end.taker {
                pins.pushes.push(Push {
                    body,
                    force: momentum * end.share,
                    point: end.at,
                });
            }
        }
        let held = &pinned.held;
        // A slipping or open rest has none left: its shear stands at its cone, or it bears nothing.
        let room: f32 = (held.rests.iter().zip(&held.forces))
            .map(|(&k, &force)| {
                let n = piece.rests[k].normal;
                let along = force.dot(n);
                (piece.rests[k].mu * along - (force - n * along).length()).max(0.0)
            })
            .sum();
        let normal: f32 = (piece.loads.stations.iter())
            .map(|(_, force)| force.length())
            .sum();
        pins.pinned.insert(
            piece.body,
            Pin {
                // A piece no station bears on reads no patch, so its grip is never read.
                grip: if normal > 0.0 { room / normal } else { 0.0 },
                ends: pinned.ends,
            },
        );
    }
    for body in last
        .into_iter()
        .chain(pieces.iter().map(|piece| piece.body))
    {
        // A piece pinned last step and despawned since has no rank to reset.
        if !pins.pinned.contains_key(&body)
            && let Ok((mut rank, mut locks, ..)) = write.get_mut(body)
            && rank.set_if_neq(FREE)
        {
            *locks = LockedAxes::new();
            changed.push(body);
        }
    }
    changed
}

/// Judge `piece` on its rests `rests` (places in its rests) under its wrench (its stations' load,
/// its weight, its momentum against its supports and the `passed` reactions of pinned pieces
/// above) and each press of unknown size in `unknown`: its splits, or `None` where the rests fix
/// no rigid motion to take its momentum against, or do not return one of them ([`split`]). The
/// wrench's split moves the piece ([`carry`]), so the rests it presses must fix one motion; a
/// press of unknown size adds to it and needs none.
fn judge(
    piece: &Piece,
    rests: &[usize],
    passed: &[(Vec3, Vec3)],
    unknown: &[Press],
    pieces: &[Piece],
    dt: f32,
    gravity: Vec3,
) -> Option<Held> {
    let carried = (rests.iter())
        .map(|&k| &piece.rests[k])
        .map(|rest| (rest.at, rest.carried(|below| pieces[below].motion)));
    let support = fit(piece.motion.centre, carried)?;
    let centre = piece.motion.centre;
    let (force, torque) = wrench(centre, piece.loads.stations.iter().chain(passed));
    let load = (
        force + gravity * piece.mass + (piece.motion.linear - support.0) * piece.mass / dt,
        torque + piece.inertia * (piece.motion.angular - support.1) / dt,
    );
    let points: Vec<Rest> = rests.iter().map(|&k| piece.rests[k]).collect();
    let forces = split(centre, &points, load).filter(|forces| fixes(centre, &points, forces))?;
    let presses = (unknown.iter())
        .map(|press| split(centre, &points, wrench(centre, press)))
        .collect::<Option<_>>()?;
    Some(Held {
        rests: rests.to_vec(),
        forces,
        presses,
    })
}

/// The force and the torque about `centre` (N, N·m) of forces at points (N, world).
fn wrench<'a>(centre: Vec3, pushes: impl IntoIterator<Item = &'a (Vec3, Vec3)>) -> (Vec3, Vec3) {
    (pushes.into_iter()).fold((Vec3::ZERO, Vec3::ZERO), |(force, torque), &(at, push)| {
        (force + push, torque + (at - centre).cross(push))
    })
}

/// The rests' forces on the piece (N, world) that return `load`, a force and a torque about
/// `centre` (N, N·m), or `None` where no reactions inside their cones do (module doc): one equal
/// spring at each rest ([`answer`]), or where that cascade finds no split, the cones' own
/// ([`exists`]).
fn split(centre: Vec3, rests: &[Rest], load: (Vec3, Vec3)) -> Option<Vec<Vec3>> {
    answer(centre, rests, load).or_else(|| exists(centre, rests, load))
}

/// A rest's state in [`answer`]: sticking, slipping along a unit slide, or open.
#[derive(Clone, Copy)]
enum Point {
    Stick,
    Slip(DVec3),
    Open,
}

/// The rests' answer to `load`, a force and a torque about `centre` (N, N·m) the rests must
/// return: one equal spring at each rest, which goes stick, slip, open, each rest's force on the
/// piece (N; zero where it opened), or `None` where the last solve leaves a motion unresisted. The
/// springs' stiffness cancels. A rest bears only what the load presses into it: no squeeze.
fn answer(centre: Vec3, rests: &[Rest], load: (Vec3, Vec3)) -> Option<Vec<Vec3>> {
    let arms: Vec<DVec3> = rests
        .iter()
        .map(|rest| (rest.at - centre).as_dvec3())
        .collect();
    let spread = spread(arms.iter());
    if spread == 0.0 {
        return None; // No rest, or every rest at the centre: no turn is resisted.
    }
    // Rotations scaled by the spread, so every entry of the system is a force per metre.
    let arms: Vec<DVec3> = arms.iter().map(|r| *r / spread).collect();
    let normals: Vec<DVec3> = rests.iter().map(|rest| rest.normal.as_dvec3()).collect();
    let load = [load.0.as_dvec3(), load.1.as_dvec3() / spread];
    let mut points = vec![Point::Stick; rests.len()];
    // Each point changes state at most twice (stick, slip, open), so this bounds the passes.
    for _ in 0..=2 * rests.len() {
        let mut stiffness = [[0.0; 6]; 6];
        for column in 0..6 {
            let mut unit = [DVec3::ZERO; 2];
            unit[column / 3][column % 3] = 1.0;
            for (k, arm) in arms.iter().enumerate() {
                let y = respond(
                    points[k],
                    normals[k],
                    rests[k].mu,
                    unit[0] + unit[1].cross(*arm),
                );
                let (f, m) = (y, arm.cross(y));
                for row in 0..3 {
                    stiffness[row][column] += f[row];
                    stiffness[row + 3][column] += m[row];
                }
            }
        }
        let rhs = [
            load[0].x, load[0].y, load[0].z, load[1].x, load[1].y, load[1].z,
        ];
        let x = solve6(stiffness, rhs)?;
        let (t, turn) = (DVec3::new(x[0], x[1], x[2]), DVec3::new(x[3], x[4], x[5]));
        // The states this solve used: its forces return the load exactly.
        let solved = points.clone();
        let mut changed = false;
        for (k, arm) in arms.iter().enumerate() {
            let u = t + turn.cross(*arm);
            let n = normals[k];
            let press = -n.dot(u);
            // The point's slide; a slipping point's friction holds against its direction.
            let slide = u - n * n.dot(u);
            let state = points[k];
            points[k] = match state {
                Point::Open => Point::Open,
                _ if press <= 0.0 => Point::Open,
                Point::Stick if slide.length() > f64::from(rests[k].mu) * press => {
                    Point::Slip(slide.normalize())
                }
                Point::Stick => Point::Stick,
                Point::Slip(was) => Point::Slip(slide.try_normalize().unwrap_or(was)),
            };
            changed |= std::mem::discriminant(&points[k]) != std::mem::discriminant(&state);
        }
        if !changed {
            return Some(
                (arms.iter().enumerate())
                    .map(|(k, arm)| {
                        let u = t + turn.cross(*arm);
                        (-respond(solved[k], normals[k], rests[k].mu, u)).as_vec3()
                    })
                    .collect(),
            );
        }
    }
    unreachable!("a rest changes state at most twice, so the passes end")
}

/// The negated force a rest in state `point`, of unit normal `n` and friction `mu`, puts on the
/// piece when the piece moves `u` there: its spring of unit stiffness, the shear of a slip held at
/// its cone against the slide.
fn respond(point: Point, n: DVec3, mu: f32, u: DVec3) -> DVec3 {
    match point {
        Point::Stick => u,
        Point::Slip(slide) => (n - slide * f64::from(mu)) * n.dot(u),
        Point::Open => DVec3::ZERO,
    }
}

/// Reactions inside the rests' cones that return `load`, a force and a torque about `centre` (N,
/// N·m), up to a moment of [`MARGIN`] times its force, as each rest's force on the piece (N,
/// world), or `None` where none do. Each cone is read as its inscribed pyramid ([`EDGES`]); the
/// search is the simplex method's first phase under Bland's rule, the press scaled to unit size. A
/// zero load needs no reaction.
fn exists(centre: Vec3, rests: &[Rest], load: (Vec3, Vec3)) -> Option<Vec<Vec3>> {
    let arms: Vec<DVec3> = rests
        .iter()
        .map(|rest| (rest.at - centre).as_dvec3())
        .collect();
    let spread = spread(arms.iter());
    if spread == 0.0 {
        return None; // No rest, or every rest at the centre: no turn is resisted.
    }
    let (force, torque) = (-load.0.as_dvec3(), -load.1.as_dvec3() / spread);
    // Six rows return the press, rotations scaled by the spread as in `answer`; a seventh bounds
    // the moment left unreturned, in the same scale.
    let margin = f64::from(MARGIN) * force.length() / spread;
    let target = [
        force.x, force.y, force.z, torque.x, torque.y, torque.z, margin,
    ];
    let size = target[..6].iter().map(|t| t.abs()).sum::<f64>();
    if size == 0.0 {
        return Some(vec![Vec3::ZERO; rests.len()]);
    }
    // Each edge: its rest, and the force along it per unit.
    let edges: Vec<(usize, DVec3)> = (rests.iter().enumerate())
        .flat_map(|(k, rest)| {
            let n = rest.normal.as_dvec3().normalize();
            let (a, b) = n.any_orthonormal_pair();
            let mu = f64::from(rest.mu);
            (0..EDGES).map(move |j| {
                let (sin, cos) = (std::f64::consts::TAU * j as f64 / EDGES as f64).sin_cos();
                (k, n + (a * cos + b * sin) * mu)
            })
        })
        .collect();
    // Columns: the edges; the moment left, either way about each axis; the margin's unused part;
    // one artificial a row; the right side. Each row is signed so its right side is not
    // negative. `cost` holds each column's reduced cost in the artificials' sum, which the first
    // phase drives to zero, and that sum's negative last.
    const ROWS: usize = 7;
    let (left, unused) = (edges.len(), edges.len() + 6);
    let (columns, width) = (unused + 1, unused + 1 + ROWS + 1);
    let mut rows: Vec<Vec<f64>> = (0..ROWS)
        .map(|i| {
            let sign = if target[i] < 0.0 { -1.0 } else { 1.0 };
            let mut row = vec![0.0; width];
            if i < 6 {
                for (entry, &(k, e)) in row.iter_mut().zip(&edges) {
                    let m = (arms[k] / spread).cross(e);
                    *entry = sign * [e.x, e.y, e.z, m.x, m.y, m.z][i];
                }
            }
            match i {
                3..6 => (row[left + 2 * (i - 3)], row[left + 2 * (i - 3) + 1]) = (sign, -sign),
                6 => row[left..=unused].fill(1.0),
                _ => {}
            }
            row[columns + i] = 1.0;
            row[width - 1] = sign * target[i] / size;
            row
        })
        .collect();
    let mut cost: Vec<f64> = (0..width)
        .map(|j| match j {
            _ if j < columns || j == width - 1 => -rows.iter().map(|row| row[j]).sum::<f64>(),
            _ => 0.0,
        })
        .collect();
    let mut basis: [usize; ROWS] = std::array::from_fn(|i| columns + i);
    let mut pivots = 0;
    // Bland's rule: the first column that lowers the sum enters, an artificial that left never
    // returning; of the rows its ratio ties, the one whose basic column comes first leaves.
    while let Some(enter) = (0..columns).find(|&j| cost[j] < -ROUNDING) {
        pivots += 1;
        assert!(pivots <= PIVOTS, "Bland's rule ends the first phase");
        // Its reduced cost is minus the sum of its entries in the rows an artificial still
        // holds, so one of those passes a seventh of ROUNDING.
        let leave = (0..ROWS)
            .filter(|&i| rows[i][enter] > ROUNDING / ROWS as f64)
            .min_by(|&a, &b| {
                let ratio = |i: usize| rows[i][width - 1] / rows[i][enter];
                ratio(a).total_cmp(&ratio(b)).then(basis[a].cmp(&basis[b]))
            })
            .expect("a column that lowers the artificials' sum has a positive entry in their rows");
        let pivot = rows[leave][enter];
        rows[leave].iter_mut().for_each(|entry| *entry /= pivot);
        let unit = rows[leave].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            let factor = row[enter];
            if i != leave && factor != 0.0 {
                row.iter_mut()
                    .zip(&unit)
                    .for_each(|(entry, u)| *entry -= factor * u);
                // A feasible basis's right side is not negative: below zero is rounding.
                row[width - 1] = row[width - 1].max(0.0);
            }
        }
        let factor = cost[enter];
        cost.iter_mut()
            .zip(&unit)
            .for_each(|(c, u)| *c -= factor * u);
        basis[leave] = enter;
    }
    if -cost[width - 1] > ROUNDING {
        return None; // Some share of the press no edge returns.
    }
    let mut forces = vec![DVec3::ZERO; rests.len()];
    for (row, &j) in rows.iter().zip(&basis) {
        if j < left {
            forces[edges[j].0] += edges[j].1 * row[width - 1] * size;
        }
    }
    Some(forces.iter().map(|f| f.as_vec3()).collect())
}

/// The rigid motion, linear at `centre` and angular, that carries each `(point, velocity)` at its
/// velocity in least squares, or `None` where the points fix none.
fn fit(centre: Vec3, carried: impl Iterator<Item = (Vec3, Vec3)>) -> Option<(Vec3, Vec3)> {
    let carried: Vec<(DVec3, DVec3)> = carried
        .map(|(at, velocity)| ((at - centre).as_dvec3(), velocity.as_dvec3()))
        .collect();
    let first = carried.first()?.1;
    if carried.iter().all(|(_, velocity)| *velocity == first) {
        // One velocity everywhere, as on fixed matter: that translation, whatever the layout.
        return Some((first.as_vec3(), Vec3::ZERO));
    }
    let spread = spread(carried.iter().map(|(r, _)| r));
    if spread == 0.0 {
        return None;
    }
    let mut normal = [[0.0; 6]; 6];
    let mut rhs = [0.0; 6];
    for (arm, velocity) in &carried {
        let arm = *arm / spread;
        carry_point(&mut normal, arm);
        let m = arm.cross(*velocity);
        for row in 0..3 {
            rhs[row] += velocity[row];
            rhs[row + 3] += m[row];
        }
    }
    let x = solve6(normal, rhs)?;
    Some((
        DVec3::new(x[0], x[1], x[2]).as_vec3(),
        (DVec3::new(x[3], x[4], x[5]) / spread).as_vec3(),
    ))
}

/// Whether the rests a split presses, as the pin's reader sees them in f32 ([`carry`]), fix one
/// rigid motion: they do not lie on one line.
fn fixes(centre: Vec3, rests: &[Rest], forces: &[Vec3]) -> bool {
    let arms: Vec<DVec3> = (rests.iter().zip(forces))
        .filter(|(_, force)| **force != Vec3::ZERO)
        .map(|(rest, _)| (rest.at - centre).as_dvec3())
        .collect();
    let spread = spread(arms.iter());
    if spread == 0.0 {
        return false; // No rest pressed, or every one at the centre.
    }
    let mut normal = [[0.0; 6]; 6];
    for arm in &arms {
        carry_point(&mut normal, *arm / spread);
    }
    solve6(normal, [0.0; 6]).is_some()
}

/// The root mean square of `arms` (m), zero for none: the length [`answer`], [`exists`] and
/// [`fit`] scale rotations by, so every entry of their systems is per metre.
fn spread<'a>(arms: impl Iterator<Item = &'a DVec3>) -> f64 {
    let (count, sum) = arms.fold((0, 0.0), |(n, sum), r| (n + 1, sum + r.length_squared()));
    (sum / f64::from(count.max(1))).sqrt()
}

/// Add to `normal` a point's share of the least-squares system of a rigid motion (linear, and
/// angular scaled by the spread) that carries it, its arm `arm` scaled by the spread: `Jᵀ J`, for
/// `J ξ = v + ω × arm`. The sum is singular exactly where the points lie on one line.
fn carry_point(normal: &mut [[f64; 6]; 6], arm: DVec3) {
    for column in 0..6 {
        let mut unit = [DVec3::ZERO; 2];
        unit[column / 3][column % 3] = 1.0;
        let y = unit[0] + unit[1].cross(arm);
        let m = arm.cross(y);
        for row in 0..3 {
            normal[row][column] += y[row];
            normal[row + 3][column] += m[row];
        }
    }
}

/// Solve `a x = b` for six unknowns by elimination with partial pivoting, or `None` where `a` is
/// singular: a pivot at most [`SINGULAR`] of its largest diagonal entry.
fn solve6(mut a: [[f64; 6]; 6], mut b: [f64; 6]) -> Option<[f64; 6]> {
    let scale = (0..6).map(|i| a[i][i].abs()).fold(0.0, f64::max);
    if scale == 0.0 {
        return None;
    }
    for column in 0..6 {
        let pivot = (column..6)
            .max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))
            .expect("a column has rows at and under its diagonal");
        if a[pivot][column].abs() <= SINGULAR * scale {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        for row in column + 1..6 {
            let factor = a[row][column] / a[column][column];
            let pivot_row = a[column];
            for (entry, above) in a[row][column..].iter_mut().zip(&pivot_row[column..]) {
                *entry -= factor * above;
            }
            b[row] -= factor * b[column];
        }
    }
    let mut x = [0.0; 6];
    for row in (0..6).rev() {
        let known: f64 = (row + 1..6).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - known) / a[row][row];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: a rest at `at` whose support pushes along `normal`, of friction `mu`, on fixed
    /// matter.
    fn rest(at: Vec3, normal: Vec3, mu: f32) -> Rest {
        Rest {
            at,
            normal: normal.normalize(),
            mu,
            on: Support::Fixed(None),
        }
    }

    /// Fixture: a 1 m square base at floor level, its corners pushing up, of friction `mu`.
    fn base(mu: f32) -> Vec<Rest> {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .map(|(x, z)| rest(Vec3::new(x, 0.0, z), Vec3::Y, mu))
            .to_vec()
    }

    /// The rests' forces return the load: they sum to its opposite, about the centre too, each
    /// pushing and inside its cone.
    fn returns(centre: Vec3, rests: &[Rest], forces: &[Vec3], (force, torque): (Vec3, Vec3)) {
        let tolerance = 1e-3 * force.length().max(1.0);
        let sum: Vec3 = forces.iter().sum();
        let moment: Vec3 = (rests.iter().zip(forces))
            .map(|(rest, f)| (rest.at - centre).cross(*f))
            .sum();
        assert!((sum + force).length() < tolerance, "{sum} against {force}");
        assert!(
            (moment + torque).length() < tolerance,
            "{moment} against {torque}"
        );
        for (rest, f) in rests.iter().zip(forces) {
            let along = f.dot(rest.normal);
            assert!(along >= -tolerance, "a rest pulls: {f} at {}", rest.at);
            let shear = (*f - rest.normal * along).length();
            assert!(
                shear <= rest.mu * along + tolerance,
                "a rest leaves its cone at {}",
                rest.at
            );
        }
    }

    /// Fixture: a piece of 10 kg, at rest, centred at `centre`, on `rests`, which a stop touches
    /// at each `(point, direction)` of `stops`.
    fn piece(centre: Vec3, rests: Vec<Rest>, stops: Vec<(Vec3, Vec3)>) -> Piece {
        Piece {
            body: Entity::PLACEHOLDER,
            motion: HullMotion {
                centre,
                linear: Vec3::ZERO,
                angular: Vec3::ZERO,
            },
            height: centre.y,
            mass: 10.0,
            inertia: Mat3::IDENTITY,
            loads: Loads {
                stops,
                ..Loads::default()
            },
            rests,
        }
    }

    /// Fixture: the step and gravity the verdicts run at.
    const STEP: (f32, Vec3) = (1.0 / 32.0, Vec3::new(0.0, -9.81, 0.0));

    /// A PIECE IS HELD WHILE ITS LOAD STANDS INSIDE ITS BASE, AND TIPS PAST IT: the support polygon
    /// the verdict is (module doc). Held, the rests return the whole wrench, pushing only, inside
    /// their cones. Fails if a rest may pull (no open state), or if the verdict reads the load's
    /// size rather than where it stands. Fixture: a 1 m base, its centre 0.25 m up, 100 N of
    /// weight and a 10 kN station press 0.3 m and 0.8 m off centre.
    #[test]
    fn a_piece_is_held_while_its_load_stands_inside_its_base() {
        let centre = Vec3::new(0.0, 0.25, 0.0);
        let rests = base(0.6);
        for (off, held) in [(0.3, true), (0.8, false)] {
            let at = Vec3::new(off, 0.5, 0.0);
            let press = Vec3::NEG_Y * 1.0e4;
            let load = (press + Vec3::NEG_Y * 100.0, (at - centre).cross(press));
            let split = split(centre, &rests, load);
            assert_eq!(split.is_some(), held, "a press {off} m off centre");
            if let Some(forces) = split {
                returns(centre, &rests, &forces, load);
            }
        }
    }

    /// THE SPRING SPLIT PRESSES ONLY WHAT THE LOAD PRESSES, AND THE VERDICT HOLDS WHAT THE CONES
    /// CAN: between upright walls nothing is under the piece, so the cascade finds no split, while
    /// a squeeze inside the cones returns its weight and the verdict holds it; between walls
    /// leaning in under it, the cascade's split does. The chain's ends take their shares from the
    /// cascade's split wherever it has one ([`carry`]). Fails if a rest answers before the load
    /// presses it (a pre-stress in the cascade), or if the verdict reads the cascade alone.
    /// Fixture: rests 0.5 m either side of the centre, upright or with normals 26.6° off the
    /// vertical (under friction 0.6's 31°), 100 N of weight.
    #[test]
    fn the_spring_split_presses_only_what_the_load_does_and_the_cones_hold_a_squeeze() {
        let weight = (Vec3::NEG_Y * 100.0, Vec3::ZERO);
        let walls = |lean: f32| -> Vec<Rest> {
            [-1.0_f32, 1.0]
                .into_iter()
                .flat_map(|side| {
                    [-0.5, 0.5].map(|z| {
                        rest(
                            Vec3::new(0.5 * side, 0.0, z),
                            Vec3::new(-side, lean, 0.0),
                            0.6,
                        )
                    })
                })
                .collect()
        };
        let upright = walls(0.0);
        assert!(answer(Vec3::ZERO, &upright, weight).is_none());
        let forces = split(Vec3::ZERO, &upright, weight).expect("a squeeze holds the piece");
        returns(Vec3::ZERO, &upright, &forces, weight);
        let wedge = walls(2.0);
        let forces = answer(Vec3::ZERO, &wedge, weight).expect("a wedged piece holds");
        returns(Vec3::ZERO, &wedge, &forces, weight);
    }

    /// A PIECE PUSHED PAST ITS CONES SLIDES: the load its rests cannot return in friction frees
    /// it, and inside their cones it holds. Fails if a slipping rest still resists its slide (the
    /// free verdict then never comes), or if friction bounds the normal. Fixture: the base at
    /// friction 0.5 under 1000 N of weight and a sideways load of 400 N, then 600 N.
    #[test]
    fn a_piece_pushed_past_its_cones_slides() {
        let centre = Vec3::new(0.0, 0.25, 0.0);
        let rests = base(0.5);
        for (side, held) in [(400.0, true), (600.0, false)] {
            let force = Vec3::new(side, -1000.0, 0.0);
            let split = split(centre, &rests, (force, Vec3::ZERO));
            assert_eq!(split.is_some(), held, "{side} N sideways");
        }
    }

    /// A STOP'S PRESS IS RETURNED AT EVERY SIZE, OR THE PIECE IS FREE: a stop pressing down inside
    /// the cones, its line through the base, pins the piece to its rests; the same press further
    /// out, its line ending past the base, or a level one, tips or slides it at some size, whatever
    /// the piece's weight. A press on the base's edge, where a stop on the piece's top face meets
    /// it, is on it, though the narrow phase's f32 points may put it micrometres out. The stop
    /// rides a pinned piece as ground (module doc), so a piece its press would move must be free,
    /// and one whose top it presses must not be. Fails if the verdict ignores a stop, reads its
    /// press at one size beside the weight, or reads an edge press as past the edge. Fixture: the
    /// base at friction 0.6, a 10 kg piece centred 0.25 m up, a stop on its top 0.5 m up pressing
    /// 16.7° off the vertical at 0.2 m and 0.45 m off centre, level, or down on its edge 8 µm out
    /// and 0.0009° outward (MEASURED: a stop's point on a piece's edge in the ride test).
    #[test]
    fn a_stop_press_is_returned_at_every_size_or_the_piece_is_free() {
        let (dt, gravity) = STEP;
        let centre = Vec3::new(0.0, 0.25, 0.0);
        let down = Vec3::new(0.3, -1.0, 0.0).normalize();
        for (at, along, held) in [
            (0.2, down, true),
            (0.45, down, false),
            (0.0, Vec3::X, false),
            (0.500008, Vec3::new(1.6e-5, -1.0, 0.0).normalize(), true),
        ] {
            let stop = (Vec3::new(at, 0.5, 0.0), along);
            let pieces = [piece(centre, base(0.6), vec![stop])];
            let verdict = verdicts(&pieces, &[0], dt, gravity);
            assert_eq!(
                verdict[0].is_some(),
                held,
                "a stop {at} m off along {along}"
            );
        }
    }

    /// A STOP'S PRESS ON A PIECE GOES DOWN ITS CHAIN: a piece held on a lower one passes its share
    /// of the press, which the lower piece returns at every size or is free, and the upper with it.
    /// Fails if the press stops at the piece it touches (a stack stands under a press that tips
    /// its foot). Fixture: a stop pressing 16.7° off the vertical on an upper piece's top 1 m up,
    /// 0.2 m off centre; the upper rests 0.5 m up on a lower piece's top 1 m wide, whose base is
    /// 0.2 m wide (its line ends 0.5 m off centre, past it) or 1.2 m wide (inside).
    #[test]
    fn a_stop_press_goes_down_the_chain() {
        let (dt, gravity) = STEP;
        let corners = |half: f32, y: f32, on: Support| -> Vec<Rest> {
            [(-half, -half), (half, -half), (half, half), (-half, half)]
                .map(|(x, z)| Rest {
                    on,
                    ..rest(Vec3::new(x, y, z), Vec3::Y, 0.6)
                })
                .to_vec()
        };
        let stop = (
            Vec3::new(0.2, 1.0, 0.0),
            Vec3::new(0.3, -1.0, 0.0).normalize(),
        );
        for (foot, held) in [(0.1, false), (0.6, true)] {
            let pieces = [
                piece(
                    Vec3::new(0.0, 0.75, 0.0),
                    corners(0.5, 0.5, Support::Piece(1)),
                    vec![stop],
                ),
                piece(
                    Vec3::new(0.0, 0.25, 0.0),
                    corners(foot, 0.0, Support::Fixed(None)),
                    Vec::new(),
                ),
            ];
            let verdict = verdicts(&pieces, &[0, 1], dt, gravity);
            let both = [verdict[0].is_some(), verdict[1].is_some()];
            assert_eq!(both, [held, held], "a foot {foot} m half wide");
        }
    }

    /// A pinned piece moves as its supports do: on one moving body, that body's rigid motion.
    /// Fails if the fit drops the turn or reads it about the wrong centre. Fixture: four points of
    /// a body turning at 0.5 rad/s about y through (1, 0, 0) while moving at 2 m/s along x.
    #[test]
    fn a_pinned_piece_moves_as_its_supports_do() {
        let (pivot, linear, angular) = (Vec3::X, Vec3::X * 2.0, Vec3::Y * 0.5);
        let centre = Vec3::new(0.0, 0.25, 0.0);
        let carried =
            (base(0.5).into_iter()).map(|rest| (rest.at, linear + angular.cross(rest.at - pivot)));
        let (v, w) = fit(centre, carried).expect("four points off a line fix a motion");
        assert!((v - (linear + angular.cross(centre - pivot))).length() < 1e-4);
        assert!((w - angular).length() < 1e-4);
    }
}
