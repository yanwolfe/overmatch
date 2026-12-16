//! The belt's face against loose bodies, in the game's tank driving physics (game state only).
//!
//! One collider per side, cut at the droop belt's outer face ([`RunShape::build`]) and hung on the
//! hull at spawn with the stop (`bump_stop::spawn_track_colliders`; ADR-0014), on [`run_layers`]:
//! it meets loose pieces and nothing else, as Avian's own contact. The sampled support carries
//! every other solid. Which of the track's faces answers a loose body follows the step's pin
//! (`super::pin`; [`Answer`]), given once Avian has prepared the step's rows ([`assign`]); the
//! narrative and its alternatives are the design's (`.agents/scratch/run-face-immovable-2026-12-11.md`):
//! - **A free body** meets the run. Its row starts from the belt's face under its station, the
//!   link's lift (`forces::LinkRise::lift`). At a sprung station the rows that press along it share
//!   one impulse clamp over the step ([`bound`]: one `avian_ext::reaction_bound::Bounds::group` a
//!   station, no work budget): the support law's load on the free bodies' patches under that link,
//!   as Settle reads it ([`super::FreeLoads`]), so one law answers a station whether the body
//!   under it is pinned or free. Each row counts by its normal's share along the link's
//!   outward normal (its lean). A clamped row still answers; a row gives a body its overlap speed
//!   and no more. A row across the link takes the shoe edge's law and a row at a hull-fixed face
//!   the face's: both are rigid steel, rows in no group. The side slices stand aside: the run's
//!   lateral faces are the shoe's edges too.
//! - **A pinned body, or fixed matter**, meets the sampled support's spring, the stop and the side
//!   slices. The run stands aside: its prism stands inside such matter by the belt's travel, and
//!   its rows there would carry a second time what the support carries.
//!
//! A face point belongs to the station whose link's rest face lies nearest it
//! (`forces::LinkRise::nearest`). A row's start moves along the link's outward normal, so a row a
//! body meets from the side keeps the face itself. Both follow Settle, so a tank the narrow phase
//! woke, read late there, takes its clamp and its rows' starts from that reading.
//!
//! **Drivetrain.** A run binds its side's `BeltFace` to the contact coordinate. The owner commits
//! the exchanged momentum; `stop_contacts::by_owner` reports traction to the Driver.

use std::collections::BTreeMap;

use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::{
    Collider, ColliderOf, CollisionLayers, ContactGraph, PhysicsSchedule, PhysicsStepSystems,
    Position, RigidBody, Rotation, SolverSystems,
};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut};

use super::FreeLoads;
use super::bump_stop::SidePlate;
use super::forces::LinkRise;
use super::pin::{Loose, Pins};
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

/// One face row's point, as [`bound`] and [`datum`] read it: its pair, manifold and place, the
/// station it belongs to, and its lean: its normal from the face to the body along the station's
/// link's outward normal.
struct Row {
    at: At,
    station: usize,
    lean: f32,
}

/// Which of the track's faces answers a collider it meets (module doc): the run answers a collider
/// on its layers whose body is a dynamic [`Loose`] body the pin left free, a side slice all else.
#[derive(SystemParam)]
pub(crate) struct Answer<'w, 's> {
    pins: Res<'w, Pins>,
    layers: Query<'w, 's, &'static CollisionLayers>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    loose: Query<'w, 's, &'static RigidBody, With<Loose>>,
}

impl Answer<'_, '_> {
    /// Whether the run, not a side slice, answers `collider`.
    fn run(&self, collider: Entity) -> bool {
        let body = self
            .collider_of
            .get(collider)
            .map_or(collider, |of| of.body);
        let layers = self
            .layers
            .get(collider)
            .expect("avian requires CollisionLayers on every Collider");
        run_layers().interacts_with(*layers)
            && self.loose.get(body).is_ok_and(RigidBody::is_dynamic)
            && self.pins.get(body).is_none()
    }
}

/// Each touching row of `face`, a run of the tank at `pose` with `links`, on a body the run answers
/// ([`Answer`]).
fn rows<'a>(
    graph: &'a ContactGraph,
    face: Entity,
    (position, rotation): (Vec3, Quat),
    links: &'a [LinkRise],
    answer: &'a Answer,
) -> impl Iterator<Item = Row> + 'a {
    (graph.contact_pairs_with(face))
        .filter(move |pair| pair.is_touching() && pair.generates_constraints())
        .filter_map(move |pair| {
            let (other, sign) = if pair.collider1 == face {
                (pair.collider2, 1.0)
            } else {
                (pair.collider1, -1.0)
            };
            answer.run(other).then_some((pair, sign))
        })
        .flat_map(move |(pair, sign)| {
            (pair.manifolds.iter().enumerate()).flat_map(move |(manifold, m)| {
                m.points.iter().enumerate().map(move |(point, p)| {
                    let local = rotation.inverse() * (p.point - position);
                    let station = LinkRise::nearest(links, Vec2::new(local.z, local.y))
                        .expect("a settled side has links");
                    Row {
                        at: At {
                            contact: pair.contact_id,
                            manifold,
                            point,
                        },
                        station,
                        lean: (m.normal * sign).dot(rotation * links[station].out()),
                    }
                })
            })
        })
}

/// Name each sprung station's impulse clamp on the rows of the faces whose tank was settled in
/// this step (module doc), once the pin has judged the bodies and Settle has read the support's
/// load on the free ones. Each face is read on its own on the compute pool; the groups are named
/// in face order.
pub(crate) fn bound(
    graph: Res<ContactGraph>,
    time: Res<Time>,
    faces: Query<(Entity, &BeltFace, &ColliderOf), With<RunFace>>,
    tanks: Query<(&Position, &Rotation, &TrackRise)>,
    answer: Answer,
    loads: Res<FreeLoads>,
    mut bounds: ResMut<Bounds>,
) {
    let dt = time.delta_secs();
    let mut faces: Vec<_> = faces.iter().collect();
    faces.sort_unstable_by_key(|(face, ..)| *face);
    let groups = faces.par_splat_map(ComputeTaskPool::get(), None, |_, faces| {
        (faces.iter())
            .flat_map(|&(face, belt, of)| {
                let Some(free) = loads.get(of.body, belt.side) else {
                    return Vec::new(); // Not settled in this step: asleep, or a replica.
                };
                let (position, rotation, rise) =
                    tanks.get(of.body).expect("a run hangs on a tank's hull");
                let links = &rise.0[belt.side.index()];
                assert_eq!(
                    free.len(),
                    links.len(),
                    "Settle reads a side's links as it writes them"
                );
                let mut stations: BTreeMap<usize, Vec<Member>> = BTreeMap::new();
                for row in rows(&graph, face, (position.0, rotation.0), links, &answer) {
                    if links[row.station].sprung && row.lean > 0.0 {
                        let member = Member {
                            at: row.at,
                            lean: row.lean,
                        };
                        stations.entry(row.station).or_default().push(member);
                    }
                }
                (stations.into_iter())
                    .map(|(station, members)| (members, free[station] * dt))
                    .collect()
            })
            .collect::<Vec<_>>()
    });
    for (members, most) in groups.into_iter().flatten() {
        bounds.group(members, most);
    }
}

/// Move each face row's start to the belt (module doc), once the faces' rows are given
/// ([`assign`]) and before the bounds find theirs. Each face is read on its own on the compute
/// pool; no two faces share a pair, so their shifts merge in any order. A constraint is found by
/// its pair and manifold: a color's constraints are the manifolds Avian prepared, so a skipped
/// manifold moves the places of those after it. Colors hold disjoint constraints and are shifted in
/// parallel.
fn datum(
    graph: Res<ContactGraph>,
    faces: Query<(Entity, &BeltFace, &ColliderOf), With<RunFace>>,
    tanks: Query<(&Position, &Rotation, &TrackRise)>,
    answer: Answer,
    loads: Res<FreeLoads>,
    mut constraints: ResMut<ConstraintGraph>,
) {
    let faces: Vec<_> = faces.iter().collect();
    let rows = faces.par_splat_map(ComputeTaskPool::get(), None, |_, faces| {
        (faces.iter())
            .flat_map(|&(face, belt, of)| {
                if loads.get(of.body, belt.side).is_none() {
                    return Vec::new(); // Not settled in this step: asleep, or a replica.
                }
                let (position, rotation, rise) =
                    tanks.get(of.body).expect("a run hangs on a tank's hull");
                let links = &rise.0[belt.side.index()];
                (rows(&graph, face, (position.0, rotation.0), links, &answer))
                    .map(|row| (row.at, links[row.station].lift * row.lean.max(0.0)))
                    .collect()
            })
            .collect::<Vec<_>>()
    });
    let mut shifts: HashMap<(u32, usize), Vec<f32>> = HashMap::default();
    for (at, shift) in rows.into_iter().flatten() {
        let points = shifts.entry((at.contact.0, at.manifold)).or_default();
        if points.len() <= at.point {
            points.resize(at.point + 1, 0.0);
        }
        points[at.point] = shift;
    }
    if shifts.is_empty() {
        return;
    }
    (constraints.colors).par_splat_map_mut(ComputeTaskPool::get(), None, |_, colors| {
        for constraint in colors
            .iter_mut()
            .flat_map(|color| &mut color.contact_constraints)
        {
            let key = (constraint.contact_id.0, constraint.manifold_index);
            if let Some(points) = shifts.get(&key) {
                assert_eq!(
                    constraint.points.len(),
                    points.len(),
                    "Avian builds one constraint point per manifold point \
                     (`ContactConstraint::generate`), and a row is read at each"
                );
                for (point, shift) in constraint.points.iter_mut().zip(points) {
                    point.initial_separation += shift;
                }
            }
        }
    });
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

/// The faces' systems at their places in the step: the pass mounts them, and so does a fixture of
/// the track's faces alone.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        PhysicsSchedule,
        (
            bound
                .in_set(PhysicsStepSystems::Solver)
                .after(super::BeltStep)
                .before(SolverSystems::PrepareContactConstraints),
            assign
                .after(SolverSystems::PrepareContactConstraints)
                .before(SolverSystems::PreSubstep)
                .before(crate::avian_ext::reaction_bound::locate),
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
