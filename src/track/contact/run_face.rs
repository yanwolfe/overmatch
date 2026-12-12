//! The belt's face against loose pieces, in the game's tank driving physics (game state only).
//!
//! One collider per side, cut at the droop belt's outer face ([`RunShape::build`]) and hung on the
//! hull at spawn with the stop (`bump_stop::spawn_track_colliders`; ADR-0014), on [`run_layers`]:
//! it meets loose pieces and nothing else, as Avian's own contact. The sampled support carries
//! every other solid. Which of the track's faces answers a loose piece follows the step's pin
//! (`super::pin`; [`Answer`]), given once Avian has prepared the step's rows ([`assign`]); the
//! narrative and its alternatives are the design's (`.agents/scratch/run-face-immovable-2026-12-11.md`):
//! - **A free piece** meets the run. Its row starts from the belt's face under its station, the
//!   link's lift (`forces::LinkRise::lift`), and the station's points share one impulse clamp over
//!   the step, the station's law ([`bound`]: one `avian_ext::reaction_bound::Bounds::group` a
//!   station, no work budget). A clamped row still answers. A row gives a piece its overlap speed
//!   and no more. The side slices stand aside: the run's lateral faces are the shoe's edges too.
//! - **A pinned piece, or fixed matter**, meets the track as standing construction does: the
//!   sampled support's spring, the stop and the side slices. The run stands aside: its prism
//!   stands inside such matter by the belt's travel, and its rows there would carry a second time
//!   what the support carries.
//!
//! A face point belongs to the station whose link's rest face lies nearest it
//! (`forces::LinkRise::nearest`). A station's law is the sampled support's own spring and damper
//! (`forces::SupportLaw`) over the link's length, at its deepest point's overlap with the face and
//! closing speed. A row's start moves along the link's outward normal, so a row a piece meets from
//! the side keeps the face itself.
//!
//! **Drivetrain.** A run binds its side's `BeltFace` to the contact coordinate. The owner commits
//! the exchanged momentum; `stop_contacts::by_owner` reports traction to the Driver.

use std::collections::BTreeMap;

use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::{
    AngularVelocity, Collider, ColliderOf, CollisionLayers, ComputedCenterOfMass, ContactGraph,
    LinearVelocity, NarrowPhaseSystems, PhysicsSchedule, Position, RigidBody, Rotation,
    SolverSystems,
};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use super::HullMotion;
use super::bump_stop::SidePlate;
use super::forces::{LinkRise, SupportLaw};
use super::pin::Pins;
use super::stop_contacts::{Bearing, BeltFace};
use crate::Layer;
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::cost::stages::{Stage, Stages};
use crate::track::derive::SuspensionParams;
use crate::track::rig_geom::{Pose, RigGeom};
use crate::track::route::build_route;
use crate::track::side::Side;
use crate::track::sim::TrackRise;

/// One side's run as a tank kind's track shapes cache it (`bump_stop::TrackColliders`): its
/// body-local collider and its moving face.
#[derive(Clone)]
pub(crate) struct RunShape {
    collider: Collider,
    face: BeltFace,
}

impl RunShape {
    pub(crate) fn build(geom: &RigGeom, side: Side, params: &SuspensionParams) -> Self {
        let outline = outline(geom, side, params);
        Self {
            collider: super::bump_stop::across_shoe(geom, side, &outline),
            face: BeltFace::new(side, outline, Bearing::Whole),
        }
    }

    pub(crate) fn collider(&self) -> &Collider {
        &self.collider
    }

    /// What a run's entity carries beside its pose, parent and friction.
    pub(crate) fn bundle(&self) -> impl Bundle {
        (
            RunFace,
            self.face.clone(),
            self.collider.clone(),
            run_layers(),
        )
    }
}

pub(crate) fn run_layers() -> CollisionLayers {
    CollisionLayers::new([Layer::TrackBelt], [Layer::Debris])
}

/// A run collider: one side's belt face against loose pieces (module doc).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct RunFace;

/// Resolution: the least turn a run outline's vertex keeps, as the sine of its angle (about 2°).
/// The raw route's near-collinear arc points make sliver faces, and the convex contact against a
/// piece answers them with loaded points 1.5–3 km deep (MEASURED with the raw route).
const OUTLINE_TURN_MIN: f32 = 0.035;

/// One side's run outline in the side plane `(z, y)`: the convex hull of the droop belt's outer
/// face, every vertex turning less than [`OUTLINE_TURN_MIN`] dropped.
fn outline(geom: &RigGeom, side: Side, params: &SuspensionParams) -> Vec<Vec2> {
    let outer: Vec<(Vec2, f32)> = geom
        .circles(side, Pose::Droop, params)
        .into_iter()
        .map(|(centre, radius)| (centre, radius + geom.model.pin_to_outer))
        .collect();
    let mut points = build_route(&outer, 0.0).pts;
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let straight = |o: Vec2, a: Vec2, b: Vec2| {
        (a - o).perp_dot(b - a) <= OUTLINE_TURN_MIN * (a - o).length() * (b - a).length()
    };
    let chain = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut out: Vec<Vec2> = Vec::new();
        for p in points {
            while out.len() >= 2 && straight(out[out.len() - 2], out[out.len() - 1], p) {
                out.pop();
            }
            out.push(p);
        }
        out.pop(); // The shared endpoint starts the other chain.
        out
    };
    let mut hull = chain(&mut points.iter().copied());
    hull.extend(chain(&mut points.iter().rev().copied()));
    hull
}

/// One face row's point, as both systems read it: its pair, manifold and place, the station it
/// belongs to, its overlap with the face and its normal from the face to the piece.
struct Row {
    at: At,
    station: usize,
    depth: f32,
    point: Vec3,
    normal: Vec3,
}

/// Which of the track's faces answers a collider it meets (module doc): the run answers matter on
/// its layers that Avian moves and the pin left free, a side slice all else.
#[derive(SystemParam)]
pub(super) struct Answer<'w, 's> {
    pins: Res<'w, Pins>,
    layers: Query<'w, 's, &'static CollisionLayers>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    bodies: Query<'w, 's, &'static RigidBody>,
}

impl Answer<'_, '_> {
    /// The body `collider` belongs to: itself where it has none, fixed matter Avian never moves.
    fn body(&self, collider: Entity) -> Entity {
        self.collider_of
            .get(collider)
            .map_or(collider, |of| of.body)
    }

    /// Whether the run, not a side slice, answers `collider`.
    fn run(&self, collider: Entity) -> bool {
        let body = self.body(collider);
        let layers = self
            .layers
            .get(collider)
            .expect("avian requires CollisionLayers on every Collider");
        run_layers().interacts_with(*layers)
            && self.bodies.get(body).is_ok_and(RigidBody::is_dynamic)
            && !self.pins.is_pinned(body)
    }
}

/// Each touching row of `face`, a run of the tank at `pose` with `links`, on a body the run answers
/// ([`Answer`]), with that body. A tank never read has no links: its face has no stations yet, and
/// its rows are left as Avian makes them for the step it wakes in.
fn rows<'a>(
    graph: &'a ContactGraph,
    face: Entity,
    (position, rotation): (Vec3, Quat),
    links: &'a [LinkRise],
    answer: &'a Answer,
) -> impl Iterator<Item = (Entity, Row)> + 'a {
    (graph.contact_pairs_with(face))
        .filter(move |pair| pair.is_touching() && pair.generates_constraints() && !links.is_empty())
        .filter_map(move |pair| {
            let (other, sign) = if pair.collider1 == face {
                (pair.collider2, 1.0)
            } else {
                (pair.collider1, -1.0)
            };
            answer.run(other).then_some((pair, other, sign))
        })
        .flat_map(move |(pair, other, sign)| {
            let body = answer.body(other);
            pair.manifolds
                .iter()
                .enumerate()
                .flat_map(move |(manifold, m)| {
                    m.points.iter().enumerate().map(move |(point, p)| {
                        let local = rotation.inverse() * (p.point - position);
                        let station = LinkRise::nearest(links, Vec2::new(local.z, local.y))
                            .expect("a read side has links");
                        let row = Row {
                            at: At {
                                contact: pair.contact_id,
                                manifold,
                                point,
                            },
                            station,
                            depth: p.penetration,
                            point: p.point,
                            normal: m.normal * sign,
                        };
                        (body, row)
                    })
                })
        })
}

/// Name each station's impulse clamp on the face's rows (module doc), once contact reduction has
/// fixed the points' places and the pin has judged the pieces.
#[expect(
    clippy::too_many_arguments,
    reason = "the contact graph, the support law, the step, the faces, the tanks and the pieces \
              they meet, who answers them, and the bounds written"
)]
fn bound(
    graph: Res<ContactGraph>,
    law: Option<Res<SupportLaw>>,
    time: Res<Time>,
    faces: Query<(Entity, &BeltFace, &ColliderOf), With<RunFace>>,
    tanks: Query<(
        &Position,
        &Rotation,
        &ComputedCenterOfMass,
        &LinearVelocity,
        &AngularVelocity,
        &TrackRise,
    )>,
    pieces: Query<(
        &Position,
        &Rotation,
        &ComputedCenterOfMass,
        &LinearVelocity,
        &AngularVelocity,
    )>,
    answer: Answer,
    mut bounds: ResMut<Bounds>,
) {
    let Some(law) = law else {
        assert!(
            faces.is_empty(),
            "a run's tank kind publishes its support law"
        );
        return; // No tank kind is loaded, so no run hangs anywhere.
    };
    let dt = time.delta_secs();
    for (face, belt, of) in &faces {
        let (position, rotation, com, linear, angular, rise) =
            tanks.get(of.body).expect("a run hangs on a tank's hull");
        let hull = HullMotion {
            centre: position.0 + rotation.0 * com.0,
            linear: linear.0,
            angular: angular.0,
        };
        let links = &rise.0[belt.side.index()];
        // Per station: its members, and its deepest point's overlap and closing speed.
        let mut stations: BTreeMap<usize, (Vec<Member>, f32, f32)> = BTreeMap::new();
        for (body, row) in rows(&graph, face, (position.0, rotation.0), links, &answer) {
            let (at, turn, centre, v, w) = pieces
                .get(body)
                .expect("the run answers dynamic bodies alone ([`Answer`])");
            let piece = HullMotion {
                centre: at.0 + turn.0 * centre.0,
                linear: v.0,
                angular: w.0,
            };
            let closing =
                (hull.velocity_at(row.point) - piece.velocity_at(row.point)).dot(row.normal);
            let (members, depth, speed) =
                stations
                    .entry(row.station)
                    .or_insert((Vec::new(), f32::NEG_INFINITY, 0.0));
            members.push(Member {
                at: row.at,
                lean: 1.0,
            });
            if row.depth > *depth {
                (*depth, *speed) = (row.depth, closing);
            }
        }
        for (station, (members, depth, closing)) in stations {
            let [a, b] = links[station].face;
            let length = a.distance(b);
            let force = (law.stiffness_per_m * length * depth
                + law.damping_per_m * length * closing)
                .max(0.0);
            bounds.group(members, force * dt);
        }
    }
}

/// Move each face row's start to the belt (module doc), once the faces' rows are given
/// ([`assign`]) and before the bounds find theirs. A constraint is found by its pair and manifold:
/// a color's constraints are the manifolds Avian prepared, so a skipped manifold moves the places
/// of those after it.
fn datum(
    graph: Res<ContactGraph>,
    faces: Query<(Entity, &BeltFace, &ColliderOf), With<RunFace>>,
    tanks: Query<(&Position, &Rotation, &TrackRise)>,
    answer: Answer,
    mut constraints: ResMut<ConstraintGraph>,
) {
    let mut shifts: HashMap<(u32, usize), Vec<f32>> = HashMap::default();
    for (face, belt, of) in &faces {
        let (position, rotation, rise) = tanks.get(of.body).expect("a run hangs on a tank's hull");
        let links = &rise.0[belt.side.index()];
        for (_, row) in rows(&graph, face, (position.0, rotation.0), links, &answer) {
            let [a, b] = links[row.station].face;
            let along = (b - a).normalize();
            let out = rotation.0 * Vec3::new(0.0, -along.x, along.y);
            let points = shifts
                .entry((row.at.contact.0, row.at.manifold))
                .or_default();
            if points.len() <= row.at.point {
                points.resize(row.at.point + 1, 0.0);
            }
            points[row.at.point] = links[row.station].lift * row.normal.dot(out).max(0.0);
        }
    }
    if shifts.is_empty() {
        return;
    }
    for constraint in
        (constraints.colors.iter_mut()).flat_map(|color| &mut color.contact_constraints)
    {
        let key = (constraint.contact_id.0, constraint.manifold_index);
        if let Some(points) = shifts.get(&key) {
            for (point, shift) in constraint.points.iter_mut().zip(points) {
                point.initial_separation += shift;
            }
        }
    }
}

/// Give each pair of a run or a side slice to the face that answers it ([`Answer`]), once Avian has
/// prepared the step's contact constraints from the pairs' manifolds: the rows of the face that
/// stands aside never reach the solver. The contact graph is left as the narrow phase made it, so
/// such a pair still touches, the tank and what it meets stay one island
/// (`avian_ext::island_wake`), and a pair that slept wakes with the points it slept with, given to
/// the face the waking step's verdict names. Timed as the pin's stage. Colors hold disjoint
/// constraints and are given in parallel.
pub(super) fn assign(
    answer: Answer,
    stages: Option<Res<Stages>>,
    graph: Res<ContactGraph>,
    faces: Query<(Entity, Has<RunFace>), Or<(With<RunFace>, With<SidePlate>)>>,
    mut constraints: ResMut<ConstraintGraph>,
) {
    use bevy::tasks::{ComputeTaskPool, ParallelSliceMut};
    let _stage = Stages::start(stages.as_deref(), Stage::Pin);
    let mut aside = HashSet::new();
    for (face, run) in &faces {
        for pair in graph.contact_pairs_with(face) {
            let other = if pair.collider1 == face {
                pair.collider2
            } else {
                pair.collider1
            };
            if answer.run(other) != run {
                aside.insert(pair.contact_id.0);
            }
        }
    }
    if aside.is_empty() {
        return;
    }
    (constraints.colors).par_splat_map_mut(ComputeTaskPool::get(), None, |_, colors| {
        for color in colors {
            (color.contact_constraints).retain(|row| !aside.contains(&row.contact_id.0));
        }
    });
}

/// Mount [`assign`] at its place in the step: the pass mounts it, and so does a fixture of the
/// track's faces alone.
pub(super) fn mount_assign(app: &mut App) {
    app.add_systems(
        PhysicsSchedule,
        assign
            .after(SolverSystems::PrepareContactConstraints)
            .before(SolverSystems::PreSubstep)
            .before(crate::avian_ext::reaction_bound::locate),
    );
}

pub(crate) fn plugin(app: &mut App) {
    mount_assign(app);
    app.add_systems(
        PhysicsSchedule,
        (
            bound
                .in_set(NarrowPhaseSystems::Last)
                .after(crate::avian_ext::island_wake::link_resting_contacts),
            datum
                .after(assign)
                .before(SolverSystems::PreSubstep)
                .before(crate::avian_ext::reaction_bound::locate),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run meets loose pieces and nothing else: the sampled support carries every other solid,
    /// terrain included, so a run meeting one would carry it a second time. Fails if the run's
    /// layers admit terrain, a hull, a standing construction or another run, or stop admitting a
    /// loose piece.
    #[test]
    fn a_run_meets_loose_pieces_and_nothing_else() {
        use avian3d::prelude::LayerMask;
        let run = run_layers();
        assert!(run.interacts_with(crate::construction::breakage::piece_layers()));
        for (other, layers) in [
            (
                "terrain",
                CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
            ),
            (
                "a hull",
                CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
            ),
            (
                "a standing construction",
                crate::construction::element_layers(),
            ),
            ("another run", run),
        ] {
            assert!(!run.interacts_with(layers), "a run meets {other}");
        }
    }
}
