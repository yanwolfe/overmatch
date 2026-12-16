//! The pin, in the game's tank driving physics on loose pieces (game state only): a [`Loose`] body
//! a track station bears on is part of the ground in a step when one test finds its rests return
//! its load. The narrative, its risks and its alternatives are the design's
//! (`.agents/scratch/pinning-design-2026-12-11.md`).
//!
//! - **Who is judged.** Each loose body a station of a tank read this step bears on, and each loose
//!   body below a pinned one. A tank is never judged: its own suspension carries it.
//! - **The test** ([`answer`]). Its rests are the points the narrow phase reports, before
//!   reduction, on the body's pairs with its supports: fixed matter (a frozen piece among it),
//!   standing construction ([`super::StandingConstruction`]), a dynamic body that is not loose, and
//!   a loose body below it, which is the chain. Of two touching loose bodies, the lower is the one
//!   whose contacts, all their collider pairs' together, push the other against gravity. The load
//!   is one wrench over the step: the stations' normal forces (the support law, evaluated here),
//!   the body's weight, its momentum against its supports (`m(v − v_s)/Δt` and its angular twin)
//!   and the reactions the pinned bodies above it pass down. A point goes stick, slip, open; the
//!   body is pinned when the last solve is regular, free when it is singular along some motion.
//! - **The chain**, top-down from the stations: a support judged free takes its points from the
//!   bodies above, which are judged again. Verdicts only fall, so it ends. The bodies one chain
//!   links are a group, judged apart from the others and in parallel with them.
//! - **Pinned**: still for the step. Every axis is locked (`LockedAxes`), so no row moves it and it
//!   moves at the velocity written alone, its supports' ([`fit`]): its rows on fixed matter and on
//!   other pinned bodies carry nothing, both sides' inverse mass being zero (avian3d 0.8
//!   `solver/contact/normal_part.rs:121`). It stands one solver rank above free bodies and tanks
//!   ([`PINNED`]), so their rows on it take the softness of rows on ground
//!   (`solver/contact/mod.rs:182`). The sampled support, the stop and the side slices meet it; the
//!   belt's face stands aside (`super::run_face`). What its rests return goes to its chain's ends:
//!   nothing to fixed matter, an `Ask` to standing construction ([`Pins::asks`]), a force to a
//!   dynamic body ([`Pins::pushes`]).
//! - **Free**: rank 0, no axis locked, an ordinary Avian body the belt's face meets.
//! - **A step that changes a body's rank starts all its pairs cold.** What a pair stores is the
//!   impulse its last step took under the other rank. A row that carries nothing keeps it, changed
//!   only by its softness's decay (`ContactNormalPart::solve_impulse` at zero effective mass), and
//!   each substep reports it as moved (`crate::contact_transfer`): a pinned body's rests would keep
//!   the face's press it took free. A freed body would take whole the hull's weight its rows with
//!   the hull hold.
//!
//! **StandIns** (the test's), each for a law the game does not have:
//! - one equal spring at each reported point: the rests' own stiffness, from their area and their
//!   material, is unknown;
//! - one monotone pass a point, stick then slip then open: a point never sticks or closes again in
//!   one test, so a load the rests could return only by re-closing a point frees the body;
//! - height breaks a tie, contacts pushing neither way, and a cycle of loose bodies each pushed
//!   against gravity by the next, which has no top;
//! - the belt's shear is no load: it is capped instead ([`Pin::grip`]), where the law would load
//!   the rests with the shear and its moment, and the trapped body's own rests would answer it;
//! - a rest on a body that moves against the body's other supports counts in the motion it is
//!   carried at ([`fit`]) as one that sticks: the slip of that rest at its Coulomb limit is missing
//!   (#446);
//! - the load is the stations', the weight, the momentum and the passed reactions alone. It leaves
//!   out the stop's press, the side slices' push, the hull proxies' presses, the presses and strikes
//!   of free bodies and other tanks, and the stations of a tank read late (Settle), whose patches on
//!   loose bodies are set aside for that step (`super::settle`).
//!
//! Instant: `NarrowPhaseSystems::Last`, before `reduce_contacts`, the rank's other reader, and so
//! before `SolverSystems::PrepareSolverBodies` reads rank and velocity. [`Pins`] holds the step's
//! verdicts until the next.

use std::collections::BTreeMap;

use avian3d::collision::contact_types::ContactId;
use avian3d::prelude::{
    AngularVelocity, ColliderOf, ComputedAngularInertia, ComputedMass, ContactGraph, Dominance,
    Gravity, LinearVelocity, LockedAxes, RigidBody, RigidBodyColliders,
};
use bevy::ecs::entity::EntityHashMap;
use bevy::math::{DVec3, Mat3};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut};
use bevy::utils::Parallel;

use super::rubble::Push;
use super::{Ask, Back, HullMotion, MotionData, Pass, Phase, StandingConstruction};
use crate::cost::stages::{Stage, Stages};

/// A body the pin judges where a station bears on it: dynamic, carried by no suspension of its
/// own, and on the run's layer (`super::run_face::run_layers`), so both the sampled support and
/// the belt's face can carry it. A kind that is one requires it, and with it the rank and locked
/// axes the pin writes, present from spawn (ADR-0014): `crate::debris::DebrisPiece`. A launched
/// turret is none: its colliders stay on `Layer::Vehicle`, which the run never meets, so the
/// sampled support carries it as any other dynamic body (`super::rubble`).
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(Dominance, LockedAxes)]
pub(crate) struct Loose;

/// The rank of a pinned body: one above free bodies and tanks, under fixed matter's. An order,
/// not a magnitude.
pub(crate) const PINNED: Dominance = Dominance(1);

/// The rank of a free body, Avian's default.
const FREE: Dominance = Dominance(0);

/// Resolution: a pivot of the rests' stiffness, scaled to their spread, under this share of its
/// largest diagonal is a motion they do not resist. Rests on a line read as f32 contact points
/// keep a lever about it near 1e-7 of their spread, a stiffness near 1e-14; a base a millimetre
/// wide over a metre keeps 1e-6 (DERIVED). The cut lies between, nearer neither.
const SINGULAR: f64 = 1e-9;

/// The step's verdicts, written by [`pin`] and read until the next step's.
#[derive(Resource, Default)]
pub(crate) struct Pins {
    pinned: EntityHashMap<Pin>,
    pushes: Vec<Push>,
    asks: Vec<(Ask, Vec<Back>)>,
}

/// One pinned body's step.
#[derive(Clone, Debug)]
pub(crate) struct Pin {
    motion: HullMotion,
    /// The tanks whose stations load it, and its grip ([`Pin::grip`]); `None` where only pinned
    /// bodies above load it, or its stations press with no load.
    loaded: Option<(Vec<Entity>, f32)>,
    rests: bool,
}

impl Pins {
    /// `body`'s step, `None` where it is not pinned: the belt's face meets it.
    pub(crate) fn get(&self, body: Entity) -> Option<&Pin> {
        self.pinned.get(&body)
    }

    /// What the pinned bodies' rests return to dynamic bodies at their chains' ends, as forces over
    /// the step.
    pub(crate) fn pushes(&self) -> &[Push] {
        &self.pushes
    }

    /// What they ask of standing construction at their chains' ends, each ask with the stations
    /// whose load it carries a share of, which take back what the matter does not return.
    pub(crate) fn asks(&self) -> &[(Ask, Vec<Back>)] {
        &self.asks
    }
}

impl Pin {
    /// The most shear per newton of `tank`'s stations' load that its sticking rests return on top
    /// of the test's load (StandIn, module doc); `None` where the test did not read `tank`'s load.
    pub(crate) fn grip(&self, tank: Entity) -> Option<f32> {
        let (tanks, grip) = self.loaded.as_ref()?;
        tanks.contains(&tank).then_some(*grip)
    }

    /// The rigid motion its supports carry it at ([`fit`]).
    pub(crate) fn motion(&self) -> HullMotion {
        self.motion
    }

    /// Whether its chain ends at fixed matter or standing construction alone, never on a body that
    /// moves: a resting reference as fixed matter is.
    pub(crate) fn rests(&self) -> bool {
        self.rests
    }
}

#[cfg(test)]
impl Pins {
    /// Fixture: `bodies` pinned still on fixed matter, no station's load read.
    pub(crate) fn fixture(bodies: impl IntoIterator<Item = Entity>) -> Self {
        let pin = Pin {
            motion: HullMotion::still(Vec3::ZERO),
            loaded: None,
            rests: true,
        };
        Self {
            pinned: (bodies.into_iter())
                .map(|body| (body, pin.clone()))
                .collect(),
            ..Self::default()
        }
    }

    /// Fixture: chains whose rests return `asks` to standing construction, each with the stations
    /// whose load it carries, and `pushes` to dynamic bodies; nothing pinned.
    pub(crate) fn ends_fixture(asks: Vec<(Ask, Vec<Back>)>, pushes: Vec<Push>) -> Self {
        Self {
            pushes,
            asks,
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
    /// A loose body lower in the chain, by its place in the step's bodies.
    Piece(usize),
}

/// One point a support holds the body at: world point, the unit normal its force on the body
/// takes, and the pair's friction.
#[derive(Clone, Copy, Debug)]
struct Rest {
    at: Vec3,
    normal: Vec3,
    mu: f32,
    on: Support,
}

impl Rest {
    /// Its support's velocity at it, a lower body moving as `below` gives its motion.
    fn carried(&self, below: impl Fn(usize) -> HullMotion) -> Vec3 {
        match self.on {
            Support::Fixed(motion) => motion.map_or(Vec3::ZERO, |m| m.velocity_at(self.at)),
            Support::Structure { .. } => Vec3::ZERO,
            Support::Body { motion, .. } => motion.velocity_at(self.at),
            Support::Piece(at) => below(at).velocity_at(self.at),
        }
    }
}

/// Each tank's pass and motion.
type Tanks<'w, 's> = Query<'w, 's, (Entity, &'static Pass, MotionData)>;

/// Every other body's kind, motion, mass, admission and colliders.
type Bodies<'w, 's> = Query<
    'w,
    's,
    (
        &'static RigidBody,
        MotionData,
        &'static ComputedMass,
        &'static ComputedAngularInertia,
        Has<Loose>,
        Option<&'static RigidBodyColliders>,
    ),
    Without<Pass>,
>;

/// What the pin writes of a judged body: its rank, locked axes and velocity.
type Writes<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Dominance,
        &'static mut LockedAxes,
        &'static mut LinearVelocity,
        &'static mut AngularVelocity,
    ),
    (With<Loose>, Without<Pass>),
>;

/// A station's patch on a loose body, as Read found it: its tank, its point and the support's force
/// on the body (N, world; `forces::SideReading::loads`).
#[derive(Clone, Copy, Debug)]
struct Station {
    tank: Entity,
    point: Vec3,
    force: Vec3,
}

/// A gathered loose body.
struct Piece {
    body: Entity,
    motion: HullMotion,
    /// Its centre's height against gravity (m), which breaks a support cycle.
    height: f32,
    mass: f32,
    /// World inertia tensor (kg·m²).
    inertia: Mat3,
    stations: Vec<Station>,
    rests: Vec<Rest>,
}

/// One collider pair's points from one body's side: each point (world), the unit normal of the
/// other body's force on this one, and the pair's friction.
type Points = Vec<(Vec3, Vec3, f32)>;

/// Two gathered loose bodies that touch, by place: the upper, the lower that supports it, and all
/// their points from the upper's side.
struct Touch {
    upper: usize,
    lower: usize,
    points: Points,
}

/// A pinned body's answer: each rest's force on it (N, world, open rests zero) and whether it
/// sticks, for the rests it was judged on.
struct Held {
    rests: Vec<usize>,
    forces: Vec<Vec3>,
    stick: Vec<bool>,
}

impl Held {
    /// Each rest that presses, by its place in the body's rests, and its force on the body.
    fn pressed(&self) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        (self.rests.iter().copied().zip(self.forces.iter().copied()))
            .filter(|(_, force)| *force != Vec3::ZERO)
    }
}

/// A pinned body's step, by its place in the step's bodies, and what its rests return to its
/// chain's ends.
struct Pinned {
    place: usize,
    pin: Pin,
    pushes: Vec<Push>,
    asks: Vec<(Ask, Vec<Back>)>,
}

/// The pin (module doc).
#[expect(
    clippy::too_many_arguments,
    reason = "a system's parameters are its world access, and a bundle of them with this one \
              user would hide nothing"
)]
pub(crate) fn pin(
    mut pins: ResMut<Pins>,
    time: Res<Time>,
    gravity: Res<Gravity>,
    stages: Option<Res<Stages>>,
    mut graph: ResMut<ContactGraph>,
    tanks: Tanks,
    collider_of: Query<&ColliderOf>,
    standing: Query<(), StandingConstruction>,
    mut bodies: ParamSet<(Bodies, Writes)>,
) {
    let _stage = Stages::start(stages.as_deref(), Stage::Pin);
    let last: Vec<Entity> = pins.pinned.keys().copied().collect();
    *pins = Pins::default();
    let mut loads: EntityHashMap<Vec<Station>> = EntityHashMap::default();
    for (body, station) in read_stations(&tanks) {
        loads.entry(body).or_default().push(station);
    }
    if loads.is_empty() && last.is_empty() {
        return; // Nothing is loaded, and nothing was pinned.
    }
    let up = Dir3::new(-gravity.0)
        .expect("the pin orders a chain against gravity, under which every loaded body is judged");
    let (pieces, touches) = gather(
        loads,
        up,
        &graph,
        &tanks,
        &collider_of,
        &standing,
        &bodies.p0(),
    );
    let step = (time.delta_secs(), gravity.0);
    let changed = judge_piles(&mut pins, &mut bodies.p1(), pieces, touches, step, last);
    let read = bodies.p0();
    let mut cold: Vec<ContactId> = Vec::new();
    for body in changed {
        let colliders = (read.get(body).expect("a ranked body is a body").5)
            .expect("a body whose rank changed has the colliders it was judged by");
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

/// Each station's patch on a loose body, with the body, of every tank read at Read this step, in
/// tank order, then side and patch order; each tank read on its own on the compute pool.
fn read_stations(tanks: &Tanks) -> Vec<(Entity, Station)> {
    let mut read: Parallel<Vec<(Entity, Vec<(Entity, Station)>)>> = Parallel::default();
    tanks.par_iter().for_each(|(tank, pass, motion)| {
        let Phase::Read { sides, solids, .. } = &pass.0 else {
            return; // Asleep, read late at Settle, or a replica.
        };
        let hull = HullMotion::read(motion);
        let mut stations = Vec::new();
        for reading in sides.iter() {
            stations.extend(
                (reading.loads(|c| solids.loose_body(c), |p| hull.velocity_at(p)))
                    .map(|(body, _, point, force)| (body, Station { tank, point, force })),
            );
        }
        read.scope(|all| all.push((tank, stations)));
    });
    let mut all = Vec::new();
    read.drain_into(&mut all);
    all.sort_unstable_by_key(|(tank, _)| *tank);
    all.into_iter().flat_map(|(_, stations)| stations).collect()
}

/// Each loose body a station bears on, then each loose body below one, with its rests on supports
/// that are not loose (its touching pairs' points but those of the tanks loading it), and every
/// touch between two gathered loose bodies.
fn gather(
    loads: EntityHashMap<Vec<Station>>,
    up: Dir3,
    graph: &ContactGraph,
    tanks: &Tanks,
    collider_of: &Query<&ColliderOf>,
    standing: &Query<(), StandingConstruction>,
    read: &Bodies,
) -> (Vec<Piece>, Vec<Touch>) {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut index: EntityHashMap<usize> = EntityHashMap::default();
    let mut add = |body: Entity, stations: Vec<Station>, pieces: &mut Vec<Piece>| {
        if let Some(&at) = index.get(&body) {
            return at;
        }
        let (kind, motion, mass, inertia, loose, _) = read
            .get(body)
            .expect("a loose body carries Avian's body state");
        assert!(
            kind.is_dynamic() && loose,
            "a judged body is dynamic and loose"
        );
        let rotation = motion.1.0;
        let motion = HullMotion::read(motion);
        pieces.push(Piece {
            body,
            motion,
            height: motion.centre.dot(*up),
            mass: mass.value(),
            inertia: inertia.rotated(rotation).tensor().to_mat3(),
            stations,
            rests: Vec::new(),
        });
        index.insert(body, pieces.len() - 1);
        pieces.len() - 1
    };
    let mut loaded: Vec<(Entity, Vec<Station>)> = loads.into_iter().collect();
    loaded.sort_unstable_by_key(|(body, _)| *body);
    for (body, stations) in loaded {
        add(body, stations, &mut pieces);
    }
    let mut touched: Vec<(usize, Entity, Points)> = Vec::new();
    let mut next = 0;
    while next < pieces.len() {
        let (body, height) = (pieces[next].body, pieces[next].height);
        let colliders: Vec<Entity> = (read.get(body).expect("a gathered body is a body").5)
            .expect("a gathered body has the collider it was found by")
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
                let points = || {
                    (pair.manifolds.iter()).flat_map(move |manifold| {
                        (manifold.points.iter()).map(move |point| {
                            (point.point, manifold.normal * sign, manifold.friction)
                        })
                    })
                };
                let on = if let Ok((tank, _, motion)) = tanks.get(other_body) {
                    if (pieces[next].stations.iter()).any(|station| station.tank == tank) {
                        continue; // The tank pressing it holds it from above.
                    }
                    Support::Body {
                        body: tank,
                        motion: HullMotion::read(motion),
                    }
                } else if let Ok((kind, motion, .., loose, _)) = read.get(other_body) {
                    let motion = HullMotion::read(motion);
                    if kind.is_static() && standing.contains(other_body) {
                        Support::Structure {
                            structure: other_body,
                            collider: other,
                        }
                    } else if kind.is_static() {
                        Support::Fixed(None)
                    } else if kind.is_kinematic() {
                        Support::Fixed(Some(motion))
                    } else if !loose {
                        Support::Body {
                            body: other_body,
                            motion,
                        }
                    } else {
                        // Another loose body: gathered where this pair puts it below, so every
                        // body [`touches`] puts below is.
                        let points: Points = points().collect();
                        let rank = (motion.centre.dot(*up), other_body);
                        if below(&points, up, (height, body), rank) {
                            add(other_body, Vec::new(), &mut pieces);
                        }
                        touched.push((next, other_body, points));
                        continue;
                    }
                } else {
                    Support::Fixed(None) // A collider with no body is fixed to the solver.
                };
                rests.extend(points().map(|(at, normal, mu)| Rest { at, normal, mu, on }));
            }
        }
        pieces[next].rests = rests;
        next += 1;
    }
    let touches = touches(touched, &pieces, &index, up);
    (pieces, touches)
}

/// Of two touching loose bodies, each by its height and entity, whether `other` lies below `this`
/// (module doc): their `points` from `this` body's side push it against gravity, or push neither
/// way and `other` is the lower (StandIn, module doc).
fn below(
    points: &[(Vec3, Vec3, f32)],
    up: Dir3,
    this: (f32, Entity),
    other: (f32, Entity),
) -> bool {
    let lean: f32 = points.iter().map(|&(_, normal, _)| normal.dot(*up)).sum();
    lean > 0.0 || (lean == 0.0 && other < this)
}

/// One touch per pair of gathered loose bodies, from `touched`: each collider pair as a body
/// recorded it, by its place, with the other body and the pair's points from its side. Both bodies
/// record each pair; the first by place speaks for all of theirs, which [`below`] reads together.
fn touches(
    touched: Vec<(usize, Entity, Points)>,
    pieces: &[Piece],
    index: &EntityHashMap<usize>,
    up: Dir3,
) -> Vec<Touch> {
    let mut pairs: BTreeMap<(usize, usize), Points> = BTreeMap::new();
    for (first, other, points) in touched {
        if let Some(&second) = index.get(&other)
            && first < second
        {
            pairs.entry((first, second)).or_default().extend(points);
        }
    }
    let rank = |at: usize| (pieces[at].height, pieces[at].body);
    (pairs.into_iter())
        .map(|((first, second), points)| {
            if below(&points, up, rank(first), rank(second)) {
                Touch {
                    upper: first,
                    lower: second,
                    points,
                }
            } else {
                Touch {
                    upper: second,
                    lower: first,
                    points: (points.into_iter())
                        .map(|(at, normal, mu)| (at, -normal, mu))
                        .collect(),
                }
            }
        })
        .collect()
}

/// The pin's steps after its gather, for a step of `dt` s under `gravity`: each pile the touches
/// link ordered top-down ([`order`]) and judged ([`chain`]) on its own on the compute pool, then
/// the verdicts committed ([`commit`]). Returns the bodies whose rank changed.
fn judge_piles(
    pins: &mut Pins,
    write: &mut Writes,
    mut pieces: Vec<Piece>,
    touches: Vec<Touch>,
    (dt, gravity): (f32, Vec3),
    last: Vec<Entity>,
) -> Vec<Entity> {
    let pool = ComputeTaskPool::get();
    let mut piles = piles(pieces.len(), touches);
    let ordered = piles.par_splat_map_mut(pool, None, |_, piles| {
        (piles.iter_mut())
            .map(|(pile, touches)| order(&pieces, pile, std::mem::take(touches)))
            .collect::<Vec<_>>()
    });
    // `chain` reads every pile's rests on its lower bodies from `pieces`, so they are written here,
    // between the two passes, in pile order.
    let (mut groups, mut slot) = (Vec::with_capacity(piles.len()), vec![0; pieces.len()]);
    for (group, rests) in ordered.into_iter().flatten() {
        for (at, &place) in group.iter().enumerate() {
            slot[place] = at;
        }
        for (upper, rest) in rests {
            pieces[upper].rests.push(rest);
        }
        groups.push(group);
    }
    let pinned = (groups.par_splat_map(pool, None, |_, groups| {
        (groups.iter())
            .flat_map(|group| chain(&pieces, group, &slot, dt, gravity))
            .collect::<Vec<_>>()
    }))
    .into_iter()
    .flatten()
    .collect();
    commit(pins, write, &pieces, pinned, last)
}

/// The piles the touches link: each its bodies' places, ascending, and its touches, in order.
fn piles(count: usize, touches: Vec<Touch>) -> Vec<(Vec<usize>, Vec<Touch>)> {
    fn find(root: &mut [usize], mut at: usize) -> usize {
        while root[at] != at {
            root[at] = root[root[at]];
            at = root[at];
        }
        at
    }
    let mut root: Vec<usize> = (0..count).collect();
    for touch in &touches {
        let (a, b) = (find(&mut root, touch.upper), find(&mut root, touch.lower));
        root[a.max(b)] = a.min(b);
    }
    let mut pile_of: Vec<Option<usize>> = vec![None; count];
    let mut piles: Vec<(Vec<usize>, Vec<Touch>)> = Vec::new();
    for at in 0..count {
        let first = find(&mut root, at);
        let pile = *pile_of[first].get_or_insert_with(|| {
            piles.push((Vec::new(), Vec::new()));
            piles.len() - 1
        });
        piles[pile].0.push(at);
    }
    for touch in touches {
        let pile = pile_of[find(&mut root, touch.upper)].expect("each body's pile was named");
        piles[pile].1.push(touch);
    }
    piles
}

/// One pile's bodies in top-down order, by place, each touch's lower body under its upper, height
/// breaking a cycle (StandIn, module doc); and each upper body's rests on its lower, in touch
/// order. Each pick scans the pile, so the cost grows with the square of one pile's count.
fn order(
    pieces: &[Piece],
    pile: &[usize],
    touches: Vec<Touch>,
) -> (Vec<usize>, Vec<(usize, Rest)>) {
    let count = pile.len();
    let local = |place: usize| {
        (pile.binary_search(&place)).expect("a pile's touch links two of its bodies")
    };
    let rank = |at: usize| (pieces[pile[at]].height, pieces[pile[at]].body);
    // Per body: the bodies under it, and how many lie over it and are not yet ordered. One touch
    // per pair of bodies, so one edge.
    let mut under: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut over = vec![0_usize; count];
    for touch in &touches {
        under[local(touch.upper)].push(local(touch.lower));
        over[local(touch.lower)] += 1;
    }
    let highest = |candidates: &mut dyn Iterator<Item = usize>| {
        candidates.max_by(|&a, &b| {
            (rank(a).partial_cmp(&rank(b))).expect("a gathered body's height is finite")
        })
    };
    let mut done = vec![false; count];
    let mut order = Vec::with_capacity(count);
    while order.len() < count {
        let top = match highest(&mut (0..count).filter(|&at| !done[at] && over[at] == 0)) {
            Some(top) => top,
            None => {
                // A cycle: its highest body goes first, and each body over it goes under it.
                let top = highest(&mut (0..count).filter(|&at| !done[at]))
                    .expect("a body is left to order");
                for upper in (0..count).filter(|&at| !done[at]) {
                    if let Some(at) = under[upper].iter().position(|&lower| lower == top) {
                        under[upper].swap_remove(at);
                        under[top].push(upper);
                        over[top] -= 1;
                        over[upper] += 1;
                    }
                }
                top
            }
        };
        done[top] = true;
        order.push(pile[top]);
        for &lower in &under[top] {
            over[lower] -= 1;
        }
    }
    let mut rests = Vec::new();
    for Touch {
        upper,
        lower,
        points,
    } in touches
    {
        // A cycle's break turned it over.
        let (upper, lower, sign) = if under[local(upper)].contains(&local(lower)) {
            (upper, lower, 1.0)
        } else {
            (lower, upper, -1.0)
        };
        rests.extend(points.into_iter().map(|(at, normal, mu)| {
            let on = Support::Piece(lower);
            let normal = normal * sign;
            (upper, Rest { at, normal, mu, on })
        }));
    }
    (order, rests)
}

/// One group's step: its verdicts top-down ([`verdicts`]), its pinned bodies' motion bottom-up,
/// then what each one's rests return to its chain's ends, top-down, with the stations whose load
/// reaches each ask in shares of the pressed rests' normal forces.
fn chain(pieces: &[Piece], group: &[usize], slot: &[usize], dt: f32, gravity: Vec3) -> Vec<Pinned> {
    let held = verdicts(pieces, group, slot, dt, gravity);
    let mut carried: Vec<Option<(HullMotion, bool)>> = vec![None; group.len()];
    // Per body: whether its chain ends on standing construction, the only end that gives back.
    let mut asking = vec![false; group.len()];
    for (at, &place) in group.iter().enumerate().rev() {
        let Some(answer) = &held[at] else {
            continue;
        };
        let piece = &pieces[place];
        let lower = |below: usize| {
            carried[slot[below]]
                .expect("a pinned body's supports below are pinned and carried first")
        };
        let pressed = || answer.pressed().map(|(k, _)| &piece.rests[k]);
        let (linear, angular) = fit(
            piece.motion.centre,
            pressed().map(|rest| (rest.at, rest.carried(|below| lower(below).0))),
        )
        .expect("the rests that hold a body fix one rigid motion (module doc)");
        let rests = pressed().all(|rest| match rest.on {
            Support::Fixed(_) | Support::Structure { .. } => true,
            Support::Body { .. } => false,
            Support::Piece(below) => lower(below).1,
        });
        asking[at] = pressed().any(|rest| match rest.on {
            Support::Structure { .. } => true,
            Support::Piece(below) => asking[slot[below]],
            Support::Fixed(_) | Support::Body { .. } => false,
        });
        let motion = HullMotion {
            centre: piece.motion.centre,
            linear,
            angular,
        };
        carried[at] = Some((motion, rests));
    }
    // Per asking body: each station above it, by its body's place and its own, and the share of
    // that station's load its rests carry.
    let mut reaching: Vec<BTreeMap<(usize, usize), f32>> = vec![BTreeMap::new(); group.len()];
    let mut pinned = Vec::new();
    for (at, &place) in group.iter().enumerate() {
        let (Some(answer), Some((motion, rests))) = (&held[at], carried[at]) else {
            continue;
        };
        let piece = &pieces[place];
        let mut backs = std::mem::take(&mut reaching[at]);
        if asking[at] {
            for station in 0..piece.stations.len() {
                *backs.entry((place, station)).or_default() += 1.0;
            }
        }
        let total: f32 = (answer.pressed())
            .map(|(k, force)| force.dot(piece.rests[k].normal))
            .sum();
        let (mut pushes, mut asks) = (Vec::new(), Vec::new());
        for (k, force) in answer.pressed() {
            let rest = &piece.rests[k];
            let share = force.dot(rest.normal) / total;
            match rest.on {
                Support::Fixed(_) => {}
                Support::Body { body, .. } => pushes.push(Push {
                    body,
                    force: -force,
                    point: rest.at,
                }),
                Support::Structure {
                    structure,
                    collider,
                } => {
                    let ask = Ask {
                        structure,
                        collider,
                        body: piece.body,
                        motion,
                        point: rest.at,
                        force: -force,
                    };
                    let back = (backs.iter()).map(|(&(holder, station), &carried)| {
                        let station = pieces[holder].stations[station];
                        Back {
                            tank: station.tank,
                            point: station.point,
                            force: station.force * (carried * share),
                        }
                    });
                    asks.push((ask, back.collect()));
                }
                Support::Piece(below) if asking[slot[below]] => {
                    let lower = &mut reaching[slot[below]];
                    for (&station, &carried) in &backs {
                        *lower.entry(station).or_default() += carried * share;
                    }
                }
                Support::Piece(_) => {} // Its chain ends in no ask, which alone gives back.
            }
        }
        // StandIn (module doc): the shear the sticking rests take on top of the load, per newton
        // of the stations' normal load.
        let room: f32 = (answer.rests.iter().zip(&answer.forces).zip(&answer.stick))
            .filter(|(_, stick)| **stick)
            .map(|((&k, &force), _)| {
                let rest = &piece.rests[k];
                let along = force.dot(rest.normal);
                rest.mu * along - (force - rest.normal * along).length()
            })
            .sum();
        let normal: f32 = (piece.stations.iter())
            .map(|station| station.force.length())
            .sum();
        let loaded = (normal > 0.0).then(|| {
            let mut tanks: Vec<Entity> =
                piece.stations.iter().map(|station| station.tank).collect();
            tanks.sort_unstable();
            tanks.dedup();
            (tanks, room / normal)
        });
        pinned.push(Pinned {
            place,
            pin: Pin {
                motion,
                loaded,
                rests,
            },
            pushes,
            asks,
        });
    }
    pinned
}

/// Commit, in entity order: each pinned body's rank, locked axes and velocity, its verdict and
/// what reaches its chain's ends; rank 0 and no axis locked for each body pinned last step or
/// gathered that is not pinned now. The rank and the locks change together. Returns the bodies
/// whose rank changed.
fn commit(
    pins: &mut Pins,
    write: &mut Writes,
    pieces: &[Piece],
    mut pinned: Vec<Pinned>,
    last: Vec<Entity>,
) -> Vec<Entity> {
    pinned.sort_unstable_by_key(|pinned| pieces[pinned.place].body);
    let mut changed = Vec::new();
    for Pinned {
        place,
        pin,
        pushes,
        asks,
    } in pinned
    {
        let body = pieces[place].body;
        let (mut rank, mut locks, mut v, mut w) = write
            .get_mut(body)
            .expect("a judged body carries its rank, locked axes and velocity (`Loose`)");
        if rank.set_if_neq(PINNED) {
            *locks = LockedAxes::ALL_LOCKED;
            changed.push(body);
        }
        (v.0, w.0) = (pin.motion.linear, pin.motion.angular);
        pins.pushes.extend(pushes);
        pins.asks.extend(asks);
        pins.pinned.insert(body, pin);
    }
    for body in last
        .into_iter()
        .chain(pieces.iter().map(|piece| piece.body))
    {
        // A body pinned last step and despawned since has no rank to reset.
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

/// Top-down in `group`: each body judged on the rests of supports not yet freed, until no verdict
/// falls (module doc). Per slot, its answer where it is pinned.
fn verdicts(
    pieces: &[Piece],
    group: &[usize],
    slot: &[usize],
    dt: f32,
    gravity: Vec3,
) -> Vec<Option<Held>> {
    let mut free = vec![false; group.len()];
    loop {
        let mut passed: Vec<Vec<(Vec3, Vec3)>> = vec![Vec::new(); group.len()];
        let mut held: Vec<Option<Held>> = (0..group.len()).map(|_| None).collect();
        let mut fell = false;
        for (at, &place) in group.iter().enumerate() {
            let piece = &pieces[place];
            if free[at] || (piece.stations.is_empty() && passed[at].is_empty()) {
                continue; // Freed, or nothing above bears on it.
            }
            let rests: Vec<usize> = (0..piece.rests.len())
                .filter(|&k| !matches!(piece.rests[k].on, Support::Piece(j) if free[slot[j]]))
                .collect();
            match judge(piece, &rests, &passed[at], pieces, dt, gravity) {
                Some(answer) => {
                    for (k, force) in answer.pressed() {
                        if let Support::Piece(below) = piece.rests[k].on {
                            passed[slot[below]].push((piece.rests[k].at, -force));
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

/// Judge `piece` on its rests `rests` (places in its rests) under its stations' load, its weight,
/// its momentum against its supports and the `passed` reactions of pinned bodies above:
/// [`answer`]'s verdict, or `None` where the rests fix no rigid motion to take its momentum
/// against.
fn judge(
    piece: &Piece,
    rests: &[usize],
    passed: &[(Vec3, Vec3)],
    pieces: &[Piece],
    dt: f32,
    gravity: Vec3,
) -> Option<Held> {
    let carried = (rests.iter())
        .map(|&k| &piece.rests[k])
        .map(|rest| (rest.at, rest.carried(|below| pieces[below].motion)));
    let support = fit(piece.motion.centre, carried)?;
    let centre = piece.motion.centre;
    let mut force = gravity * piece.mass + (piece.motion.linear - support.0) * piece.mass / dt;
    let mut torque = piece.inertia * (piece.motion.angular - support.1) / dt;
    let stations = (piece.stations.iter()).map(|station| (station.point, station.force));
    for (at, push) in stations.chain(passed.iter().copied()) {
        force += push;
        torque += (at - centre).cross(push);
    }
    let points: Vec<Rest> = rests.iter().map(|&k| piece.rests[k]).collect();
    let (forces, stick) = answer(centre, &points, (force, torque))?;
    Some(Held {
        rests: rests.to_vec(),
        forces,
        stick,
    })
}

/// A rest's state in [`answer`]: sticking, slipping along a unit slide, or open.
#[derive(Clone, Copy, PartialEq)]
enum Point {
    Stick,
    Slip(DVec3),
    Open,
}

/// The rests' answer to `load`, a force and a torque about `centre` (N, N·m) the rests must
/// return: one equal spring at each rest (StandIn, module doc), each rest's force on the body (N;
/// zero where it opened) and whether it sticks, or `None` where the rests leave a motion
/// unresisted. The springs' stiffness cancels.
fn answer(centre: Vec3, rests: &[Rest], load: (Vec3, Vec3)) -> Option<(Vec<Vec3>, Vec<bool>)> {
    let arms: Vec<DVec3> = (rests.iter())
        .map(|rest| (rest.at - centre).as_dvec3())
        .collect();
    let spread = spread(&arms);
    if spread == 0.0 {
        return None; // No rest, or every rest at the centre: no turn is resisted.
    }
    let arms: Vec<DVec3> = arms.iter().map(|r| *r / spread).collect();
    let normals: Vec<DVec3> = rests.iter().map(|rest| rest.normal.as_dvec3()).collect();
    let (force, torque) = (load.0.as_dvec3(), load.1.as_dvec3() / spread);
    let rhs = [force.x, force.y, force.z, torque.x, torque.y, torque.z];
    let mut points = vec![Point::Stick; rests.len()];
    for _ in 0..=2 * rests.len() {
        let stiffness = assemble(&arms, |k, u| respond(points[k], normals[k], rests[k].mu, u));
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
            let forces = (arms.iter().enumerate())
                .map(|(k, arm)| {
                    (-respond(solved[k], normals[k], rests[k].mu, t + turn.cross(*arm))).as_vec3()
                })
                .collect();
            let stick = solved.iter().map(|point| *point == Point::Stick).collect();
            return Some((forces, stick));
        }
    }
    unreachable!(
        "a point changes state at most twice (stick, slip, open), and the passes allow two a point"
    )
}

/// The negated force a rest in state `point`, of unit normal `n` and friction `mu`, puts on the
/// body when the body moves `u` there: its spring of unit stiffness, the shear of a slip held at
/// its cone against the slide.
fn respond(point: Point, n: DVec3, mu: f32, u: DVec3) -> DVec3 {
    match point {
        Point::Stick => u,
        Point::Slip(slide) => (n - slide * f64::from(mu)) * n.dot(u),
        Point::Open => DVec3::ZERO,
    }
}

/// The root mean square length of `arms` (m), the scale that makes a turn about the centre a
/// length, so every entry of [`assemble`]'s system is a force per metre; zero for no arm.
fn spread(arms: &[DVec3]) -> f64 {
    (arms.iter().map(|r| r.length_squared()).sum::<f64>() / arms.len().max(1) as f64).sqrt()
}

/// The 6×6 system of a rigid motion's response over `arms` (scaled by [`spread`]): column `c`
/// holds the summed force and moment about the centre that `respond` gives each arm, by its
/// place, under the unit motion `c`, a translation for the first three and a scaled turn for the
/// last three.
fn assemble(arms: &[DVec3], respond: impl Fn(usize, DVec3) -> DVec3) -> [[f64; 6]; 6] {
    let mut system = [[0.0; 6]; 6];
    for column in 0..6 {
        let mut unit = [DVec3::ZERO; 2];
        unit[column / 3][column % 3] = 1.0;
        for (k, arm) in arms.iter().enumerate() {
            let y = respond(k, unit[0] + unit[1].cross(*arm));
            let m = arm.cross(y);
            for row in 0..3 {
                system[row][column] += y[row];
                system[row + 3][column] += m[row];
            }
        }
    }
    system
}

/// The rigid motion, linear at `centre` and angular, that carries each `(point, velocity)` at its
/// velocity in least squares, or `None` where the points fix none.
fn fit(centre: Vec3, carried: impl Iterator<Item = (Vec3, Vec3)>) -> Option<(Vec3, Vec3)> {
    let (arms, velocities): (Vec<DVec3>, Vec<DVec3>) = carried
        .map(|(at, velocity)| ((at - centre).as_dvec3(), velocity.as_dvec3()))
        .unzip();
    let first = *velocities.first()?;
    if velocities.iter().all(|velocity| *velocity == first) {
        // One velocity everywhere, as on fixed matter: that translation, whatever the layout.
        return Some((first.as_vec3(), Vec3::ZERO));
    }
    let spread = spread(&arms);
    if spread == 0.0 {
        return None;
    }
    let arms: Vec<DVec3> = arms.iter().map(|r| *r / spread).collect();
    let mut rhs = [0.0; 6];
    for (arm, velocity) in arms.iter().zip(&velocities) {
        let m = arm.cross(*velocity);
        for row in 0..3 {
            rhs[row] += velocity[row];
            rhs[row + 3] += m[row];
        }
    }
    let x = solve6(assemble(&arms, |_, u| u), rhs)?;
    Some((
        DVec3::new(x[0], x[1], x[2]).as_vec3(),
        (DVec3::new(x[3], x[4], x[5]) / spread).as_vec3(),
    ))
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
    use bevy::ecs::system::SystemState;

    use super::*;

    /// Fixture: a step of 1/32 s under 9.81 m/s² of gravity along -y.
    const DT: f32 = 1.0 / 32.0;
    const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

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
        // Resolution: the forces come from an f64 solve rounded to f32, near a millionth of the
        // load; a rest that pulls or leaves its cone misses by a share of it. The fixtures' arms
        // are under a metre, so the bound serves the moment in N·m too.
        let tolerance = 1e-3 * force.length();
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
            let answer = answer(centre, &rests, load);
            assert_eq!(answer.is_some(), held, "a press {off} m off centre");
            if let Some((forces, _)) = answer {
                returns(centre, &rests, &forces, load);
            }
        }
    }

    /// TWO OPPOSED RESTS RETURN NOTHING THE LOAD DOES NOT PRESS INTO THEM: no self-stress. A piece
    /// loose between two upright walls has nothing under it and slides; between walls leaning in
    /// under it, their normals inside the friction cone about the load, it holds. Fails if a rest
    /// answers before the load presses it (a pre-stress), which pins any piece in a notch.
    /// Fixture: rests 0.5 m either side of the centre, upright or with normals 26.6° off the
    /// vertical (under friction 0.6's 31°), 100 N of weight.
    #[test]
    fn opposed_rests_return_nothing_the_load_does_not_press_into_them() {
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
        assert!(answer(Vec3::ZERO, &walls(0.0), weight).is_none());
        let wedge = walls(2.0);
        let (forces, _) = answer(Vec3::ZERO, &wedge, weight).expect("a wedged piece holds");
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
            let answer = answer(centre, &rests, (force, Vec3::ZERO));
            assert_eq!(answer.is_some(), held, "{side} N sideways");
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

    /// Fixture: a gathered loose body at rest, centred at `centre`, of `mass` (kg) and 10 kg·m²
    /// about each axis.
    fn piece(
        body: Entity,
        centre: Vec3,
        mass: f32,
        stations: Vec<Station>,
        rests: Vec<Rest>,
    ) -> Piece {
        Piece {
            body,
            motion: HullMotion::still(centre),
            height: centre.y,
            mass,
            inertia: Mat3::from_diagonal(Vec3::splat(10.0)),
            stations,
            rests,
        }
    }

    /// A loose body in `world`, as the pin writes it.
    fn loose(world: &mut World) -> Entity {
        (world.spawn((Loose, LinearVelocity::ZERO, AngularVelocity::ZERO))).id()
    }

    /// The pin's steps after its gather ([`judge_piles`]), on `pieces` and the pairs they
    /// `touched` (each as a body recorded it, by its place, from its side), committed on `world`'s
    /// bodies.
    fn pin_gathered(
        world: &mut World,
        pieces: Vec<Piece>,
        touched: Vec<(usize, Entity, Points)>,
    ) -> Pins {
        ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let index = (pieces.iter().enumerate())
            .map(|(at, piece)| (piece.body, at))
            .collect();
        let touches = touches(touched, &pieces, &index, Dir3::Y);
        let mut pins = Pins::default();
        let mut write = SystemState::<Writes>::new(world);
        let mut write = write
            .get_mut(world)
            .expect("the fixture's bodies are loose");
        judge_piles(
            &mut pins,
            &mut write,
            pieces,
            touches,
            (DT, GRAVITY),
            Vec::new(),
        );
        pins
    }

    /// TWO LOOSE BODIES ARE ONE SUPPORT, WHEREVER THEIR COLLIDERS TOUCH: one is the other's,
    /// read over all their points, so no pinned body rests on one its chain left unjudged, which
    /// `chain` cannot carry. Ordering each collider pair on its own breaks it: here it put the
    /// taller body first, made every touch the slab's rests on it and never judged it, and `chain`
    /// panicked on the server's step. Fixture: a 50 kg slab a station presses with 5 kN, on two
    /// pillars of a 300 kg body whose lid lies on the slab and whose centre stands above the
    /// slab's, that body on the ground; each pillar's pair and the lid's recorded by both bodies.
    #[test]
    fn two_loose_bodies_are_one_support_wherever_their_colliders_touch() {
        let mut world = World::new();
        let (slab, group, tank) = (
            loose(&mut world),
            loose(&mut world),
            world.spawn_empty().id(),
        );
        let press = Station {
            tank,
            point: Vec3::new(0.2, 0.55, 0.0),
            force: Vec3::NEG_Y * 5.0e3,
        };
        let ground = ([-0.6, 0.6].into_iter())
            .flat_map(|x| [-0.3, 0.3].map(|z| rest(Vec3::new(x, 0.0, z), Vec3::Y, 0.6)))
            .collect();
        let pieces = vec![
            piece(
                slab,
                Vec3::new(0.0, 0.5, 0.0),
                50.0,
                vec![press],
                Vec::new(),
            ),
            piece(group, Vec3::new(0.0, 0.8, 0.0), 300.0, Vec::new(), ground),
        ];
        // From the slab's side: each pillar pushes it up at two points, the lid down at one.
        let pillar = |x: f32| -> Points {
            [-0.3, 0.3]
                .map(|z| (Vec3::new(x, 0.45, z), Vec3::Y, 0.6))
                .to_vec()
        };
        let lid: Points = vec![(Vec3::new(0.0, 0.55, 0.0), Vec3::NEG_Y, 0.6)];
        let touched = ([pillar(-0.6), pillar(0.6), lid].into_iter())
            .flat_map(|points| {
                let theirs = (points.iter())
                    .map(|&(at, normal, mu)| (at, -normal, mu))
                    .collect();
                [(0, group, points), (1, slab, theirs)]
            })
            .collect();
        let pins = pin_gathered(&mut world, pieces, touched);
        assert!(pins.get(slab).is_some(), "the slab is held on the pillars");
        assert!(pins.get(group).is_some(), "the body under it is held");
    }

    /// A HELD PIECE'S LOAD REACHES ITS CHAIN'S ENDS: what the pinned bodies' rests return goes on,
    /// as a force to a dynamic body ([`Pins::pushes`]) and an ask of standing construction
    /// ([`Pins::asks`]), and the two make the whole load; each ask carries the stations' load in
    /// its share of the rests' normal force ([`Back`]), for the stations to take back what the
    /// matter does not return. Settle sets both (`super::settle`); a pin that drops either holds the
    /// piece on nothing. Fixture: a 10 kg piece a station presses with 2 kN, on a 40 kg piece
    /// resting half on a dynamic body and half on standing construction.
    #[test]
    fn a_held_pieces_load_reaches_its_chains_ends() {
        let mut world = World::new();
        let (upper, lower) = (loose(&mut world), loose(&mut world));
        let [tank, body, structure, collider] = [(); 4].map(|_| world.spawn_empty().id());
        let press = Station {
            tank,
            point: Vec3::new(0.0, 1.1, 0.0),
            force: Vec3::NEG_Y * 2.0e3,
        };
        let ends = [
            (
                -0.4,
                Support::Body {
                    body,
                    motion: HullMotion::still(Vec3::ZERO),
                },
            ),
            (
                0.4,
                Support::Structure {
                    structure,
                    collider,
                },
            ),
        ];
        let rests = (ends.into_iter())
            .flat_map(|(x, on)| {
                [-0.4, 0.4].map(|z| Rest {
                    at: Vec3::new(x, 0.0, z),
                    normal: Vec3::Y,
                    mu: 0.6,
                    on,
                })
            })
            .collect();
        let pieces = vec![
            piece(
                upper,
                Vec3::new(0.0, 1.0, 0.0),
                10.0,
                vec![press],
                Vec::new(),
            ),
            piece(lower, Vec3::new(0.0, 0.5, 0.0), 40.0, Vec::new(), rests),
        ];
        // From the upper's side: the lower pushes it up at four points.
        let on_lower = ([-0.4, 0.4].into_iter())
            .flat_map(|x| [-0.4, 0.4].map(|z| (Vec3::new(x, 0.9, z), Vec3::Y, 0.6)))
            .collect();
        let pins = pin_gathered(&mut world, pieces, vec![(0, lower, on_lower)]);
        let load = press.force + GRAVITY * 50.0;
        let pushed: Vec3 = pins.pushes().iter().map(|push| push.force).sum();
        let asked: Vec3 = pins.asks().iter().map(|(ask, _)| ask.force).sum();
        // Resolution: the chain's f64 solves rounded to f32 and summed over eight rests, near a
        // millionth of the load; an end dropped misses by its share, about half of it here.
        let tolerance = 1e-3 * load.length();
        assert!(pushed.y < 0.0 && asked.y < 0.0, "both ends carry a share");
        assert!(
            (pushed + asked - load).length() < tolerance,
            "{pushed} pushed and {asked} asked, of {load}"
        );
        for (ask, backs) in pins.asks() {
            assert!(backs.iter().all(|back| back.tank == tank));
            let carried: Vec3 = backs.iter().map(|back| back.force).sum();
            let share = ask.force.y / (pushed.y + asked.y);
            assert!(
                (carried - press.force * share).length() < tolerance,
                "an ask of {} carries {carried} of the station's {}",
                ask.force,
                press.force
            );
        }
    }
}
