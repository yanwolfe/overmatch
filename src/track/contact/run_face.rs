//! The belt's face against loose bodies, in the game's tank driving physics (game state only).
//!
//! One collider per side, cut at the droop belt's outer face ([`RunShape::build`]) and hung on the
//! hull at spawn with the stop (`bump_stop::spawn_track_colliders`; ADR-0014), on [`run_layers`]:
//! it meets loose pieces and nothing else, as Avian's own contact. Which of the track's faces
//! answers a body is [`Answer`]'s, given once Avian has prepared the step's rows ([`assign`]); the
//! narrative and its alternatives are the design's
//! (`.agents/docs/design/track-model/track-contact.md`):
//! - **A loose body** ([`Loose`], dynamic) meets the run, and the sampled support sets its patches
//!   aside (`forces::SideReading::set_aside`). INVARIANT: the impulse clamps on a body's rows
//!   sum to the support law's whole load on it over the step, as Settle reads it
//!   ([`super::LooseLoads`]), so its rows can return exactly that load, whichever links bear on it
//!   and wherever its contact points lie ([`clamps`]). Each side of each tank holds its own load on
//!   the body. A clamp is one `avian_ext::reaction_bound::Bounds::group`, no work budget, in which
//!   a row counts by its normal's share along its link's outward normal (its lean).
//!
//!   A row starts from the belt's face under its station, the link's lift
//!   (`forces::LinkRise::lift`). A clamped row still answers; a row gives a body its overlap speed
//!   and no more. A row across the link takes the shoe edge's law and a row at a hull-fixed face
//!   the face's: both are rigid steel, rows in no clamp, and a body they alone meet has none. The
//!   side slices stand aside: the run's lateral faces are the shoe's edges too.
//! - **Fixed matter**, a frozen piece among it, meets the sampled support's spring, the stop and
//!   the side slices. The run stands aside: its prism stands inside such matter by the belt's
//!   travel, and its rows there would carry a second time what the support carries.
//!
//! A face point belongs to the station whose link's rest face lies nearest it
//! (`forces::LinkRise::nearest`). A row's start moves along the link's outward normal, so a row a
//! body meets from the side keeps the face itself. Both follow Settle, so a tank the narrow phase
//! woke, read late there, takes its clamps and its rows' starts from that reading.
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

use super::LooseLoads;
use super::bump_stop::SidePlate;
use super::forces::{LinkRise, LoosePatch};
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

/// A body the run answers while it is dynamic: carried by no suspension of its own, and on the
/// run's layer ([`run_layers`]). A kind that is one requires it: `crate::debris::DebrisPiece`. A
/// launched turret is none: its colliders stay on `Layer::Vehicle`, which the run never meets, so
/// the sampled support carries it as any other dynamic body (`super::rubble`).
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Loose;

/// Resolution: the least turn a run outline's vertex keeps, as the sine of its angle (about 2°).
/// The raw route's near-collinear arc points make sliver faces, and the convex contact against a
/// piece answers them with loaded points 1.5–3 km deep (MEASURED with the raw route).
const OUTLINE_TURN_MIN: f32 = 0.035;

/// One side's run outline in the side plane `(z, y)`: the convex hull of the droop belt's outer
/// face, every vertex turning less than [`OUTLINE_TURN_MIN`] dropped.
fn outline(geom: &RigGeom, side: Side, params: &SuspensionParams) -> Vec<Vec2> {
    let outer = geom
        .circles(side, Pose::Droop, params)
        .grown(geom.model.pin_to_outer);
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

/// One face row's point, as [`bound`] and [`datum`] read it: its pair, manifold and place, the body
/// it is on, its place along the hull (m, the hull frame's z), the station it belongs to, and its
/// lean: its normal from the face to the body along the station's link's outward normal.
struct Row {
    at: At,
    body: Entity,
    z: f32,
    station: usize,
    lean: f32,
}

/// Which of the track's faces answers a collider it meets (module doc): the run answers a collider
/// on its layers whose body is a dynamic [`Loose`] body, a side slice all else.
#[derive(SystemParam)]
pub(crate) struct Answer<'w, 's> {
    layers: Query<'w, 's, &'static CollisionLayers>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    loose: Query<'w, 's, &'static RigidBody, With<Loose>>,
}

impl Answer<'_, '_> {
    /// The body `collider` belongs to (itself when it has none).
    fn body(&self, collider: Entity) -> Entity {
        self.collider_of
            .get(collider)
            .map_or(collider, |of| of.body)
    }

    /// Whether the run, not a side slice, answers `collider`.
    fn run(&self, collider: Entity) -> bool {
        let layers = self
            .layers
            .get(collider)
            .expect("avian requires CollisionLayers on every Collider");
        run_layers().interacts_with(*layers)
            && (self.loose.get(self.body(collider))).is_ok_and(RigidBody::is_dynamic)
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
            answer.run(other).then(|| (pair, sign, answer.body(other)))
        })
        .flat_map(move |(pair, sign, body)| {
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
                        body,
                        z: local.z,
                        station,
                        lean: (m.normal * sign).dot(rotation * links[station].out()),
                    }
                })
            })
        })
}

/// The runs whose tank was settled in this step (module doc), as [`bound`] and [`datum`] read them.
#[derive(SystemParam)]
pub(crate) struct Faces<'w, 's> {
    graph: Res<'w, ContactGraph>,
    faces: Query<'w, 's, (Entity, &'static BeltFace, &'static ColliderOf), With<RunFace>>,
    tanks: Query<'w, 's, (&'static Position, &'static Rotation, &'static TrackRise)>,
    answer: Answer<'w, 's>,
    loads: Res<'w, LooseLoads>,
}

impl Faces<'_, '_> {
    /// `each` of every face in entity order, read on its own on the compute pool, given its side's
    /// patches on loose bodies, the side's links, and its rows.
    fn each<T: Send + 'static>(
        &self,
        each: impl Fn(&[LoosePatch], &[LinkRise], Vec<Row>) -> Vec<T> + Sync,
    ) -> Vec<T> {
        let mut faces: Vec<_> = self.faces.iter().collect();
        faces.sort_unstable_by_key(|(face, ..)| *face);
        let read = faces.par_splat_map(ComputeTaskPool::get(), None, |_, faces| {
            (faces.iter())
                .flat_map(|&(face, belt, of)| {
                    let Some(patches) = self.loads.get(of.body, belt.side) else {
                        return Vec::new(); // Not settled in this step: asleep, or a replica.
                    };
                    let (position, rotation, rise) = self
                        .tanks
                        .get(of.body)
                        .expect("a run hangs on a tank's hull");
                    let links = &rise.0[belt.side.index()];
                    let pose = (position.0, rotation.0);
                    each(
                        patches,
                        links,
                        rows(&self.graph, face, pose, links, &self.answer).collect(),
                    )
                })
                .collect::<Vec<_>>()
        });
        read.into_iter().flatten().collect()
    }
}

/// Name the impulse clamps on the rows of the faces whose tank was settled in this step (module
/// doc), once Settle has read the support's load on the loose bodies; each face's are read on the
/// compute pool and named in face order. A row at a sprung station that presses along its link is
/// clamped.
pub(crate) fn bound(faces: Faces, time: Res<Time>, mut bounds: ResMut<Bounds>) {
    let dt = time.delta_secs();
    let clamps = faces.each(|patches, links, mut rows| {
        rows.retain(|row| links[row.station].sprung && row.lean > 0.0);
        clamps(patches, &rows)
    });
    for (members, most) in clamps {
        bounds.group(members, most * dt);
    }
}

/// The clamps on one face's `rows` that press along a sprung link, under its side's `patches`: each
/// the rows of one body at one station, and the most they return between them (N).
///
/// Each patch's load goes to the stations its own body has rows at either side of it, by the lever
/// rule along the hull, and past the last of them to that end one. So a body's clamps sum to the
/// law's load on it, and press at the law's centre where its rows reach round the patches; where
/// they lie all to one side the force is the law's and its moment is not. A sprung link faces down,
/// so stations stand along the hull in one order.
///
/// Rejected: one clamp over all of a body's rows. It holds the same load, but deals it evenly
/// between rows that each want more (`avian_ext::reaction_bound`), so a hull on one long piece
/// would have no pitch stiffness until an end came off.
fn clamps(patches: &[LoosePatch], rows: &[Row]) -> Vec<(Vec<Member>, f32)> {
    struct Station {
        z: f32,
        load: f32,
        members: Vec<Member>,
    }
    let mut bodies: BTreeMap<Entity, BTreeMap<usize, Vec<&Row>>> = BTreeMap::new();
    for row in rows {
        let stations = bodies.entry(row.body).or_default();
        stations.entry(row.station).or_default().push(row);
    }
    let mut clamps = Vec::new();
    for (body, stations) in bodies {
        let mut stations: Vec<Station> = (stations.into_values())
            .map(|rows| Station {
                z: rows.iter().map(|row| row.z).sum::<f32>() / rows.len() as f32,
                load: 0.0,
                members: (rows.iter())
                    .map(|row| Member {
                        at: row.at,
                        lean: row.lean,
                    })
                    .collect(),
            })
            .collect();
        stations.sort_by(|a, b| a.z.total_cmp(&b.z));
        for patch in patches.iter().filter(|patch| patch.body == body) {
            let after = stations.partition_point(|station| station.z < patch.z);
            if after == 0 {
                stations[0].load += patch.load;
            } else if after == stations.len() {
                stations[after - 1].load += patch.load;
            } else {
                let (from, to) = (stations[after - 1].z, stations[after].z);
                let share = (patch.z - from) / (to - from);
                stations[after - 1].load += patch.load * (1.0 - share);
                stations[after].load += patch.load * share;
            }
        }
        clamps.extend((stations.into_iter()).map(|station| (station.members, station.load)));
    }
    clamps
}

/// Move each face row's start to the belt (module doc), once the faces' rows are given
/// ([`assign`]) and before the bounds find theirs. No two faces share a pair, so their shifts
/// merge in any order. A constraint is found by its pair and manifold: a color's constraints are
/// the manifolds Avian prepared, so a skipped manifold moves the places of those after it. Colors
/// hold disjoint constraints and are shifted in parallel.
fn datum(faces: Faces, mut constraints: ResMut<ConstraintGraph>) {
    let rows = faces.each(|_, links, rows| {
        (rows.into_iter())
            .map(|row| (row.at, links[row.station].lift * row.lean.max(0.0)))
            .collect()
    });
    let mut shifts: HashMap<(u32, usize), Vec<f32>> = HashMap::default();
    for (at, shift) in rows {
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
/// the face that answers its body then: a frozen piece that thaws goes from the slice to the run.
/// Colors hold disjoint constraints and are given in parallel.
pub(super) fn assign(
    answer: Answer,
    stages: Option<Res<Stages>>,
    graph: Res<ContactGraph>,
    faces: Query<(Entity, Has<RunFace>), Or<(With<RunFace>, With<SidePlate>)>>,
    mut constraints: ResMut<ConstraintGraph>,
) {
    let _stage = Stages::start(stages.as_deref(), Stage::BeltFaces);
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

    /// The invariant (module doc): a body's clamps sum to the support law's load on it, on no other
    /// body's patches, and press at the law's centre where its rows reach round them; past its last
    /// row its end station takes the load. How a tank stands on rubble, and how it pitches on a
    /// long piece, follow. Mutants: a patch given whole to its nearest station, given to every body
    /// under its link, or dropped past the end. Fixture: rows and patches in the hull's frame (m,
    /// N).
    #[test]
    fn a_bodys_clamps_hold_the_laws_whole_load_on_it() {
        use avian3d::collision::contact_types::ContactId;
        let mut world = World::new();
        let [long, short, clear] = [(); 3].map(|()| world.spawn_empty().id());
        let rows: Vec<Row> = [
            (long, 4, -1.25),
            (long, 4, -0.75),
            (long, 5, 0.0),
            (long, 7, 2.0),
            (short, 5, 0.25),
        ]
        .into_iter()
        .enumerate()
        .map(|(row, (body, station, z))| Row {
            at: At {
                contact: ContactId(row as u32),
                manifold: 0,
                point: 0,
            },
            body,
            z,
            station,
            lean: 1.0,
        })
        .collect();
        let patches = [
            (long, -0.5, 300.0),
            (long, 0.0, 200.0),
            (long, 1.5, 400.0),
            (short, -0.5, 50.0),
            (short, 1.5, 70.0),
            (clear, 0.0, 600.0),
        ]
        .map(|(body, z, load)| LoosePatch { body, z, load });
        let clamps = clamps(&patches, &rows);
        // The load the clamps on `on` hold (N), and its moment about the hull's x (N m).
        let held = |on: Entity| {
            (clamps.iter()).fold((0.0_f32, 0.0_f32), |(load, moment), (members, most)| {
                let row = |member: &Member| &rows[member.at.contact.0 as usize];
                if row(&members[0]).body != on {
                    return (load, moment);
                }
                assert!(members.iter().all(|member| row(member).body == on));
                let z = members.iter().map(|m| row(m).z).sum::<f32>() / members.len() as f32;
                (load + most, moment + most * z)
            })
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let (load, moment) = held(long);
        assert!(near(load, 900.0), "the long body's clamps hold {load} N");
        assert!(near(moment, 450.0), "they press at {} m", moment / load);
        let (load, _) = held(short);
        assert!(near(load, 120.0), "the short body's clamp holds {load} N");
        assert_eq!(held(clear), (0.0, 0.0), "a body with no row has no clamp");
        let members: usize = clamps.iter().map(|(members, _)| members.len()).sum();
        assert_eq!(members, rows.len(), "every row is in one clamp");
    }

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
