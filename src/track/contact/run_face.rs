//! The belt's face against loose bodies, in the game's tank driving physics (game state only).
//!
//! One collider per side, cut at the droop belt's outer face ([`RunShape::build`]) and hung on the
//! hull at spawn with the stop (`bump_stop::spawn_track_colliders`; ADR-0014), on [`run_layers`]:
//! it meets loose pieces and nothing else, as Avian's own contact. Which of the track's faces
//! answers a body is given once Avian has prepared the step's rows ([`assign`]); the narrative and
//! its alternatives are the design's
//! (`.agents/docs/design/track-model/track-contact.md`):
//! - **A loose body** ([`loose`]) meets the run, and the sampled support sets its patches aside
//!   (`forces::SideReading::set_aside`). INVARIANT: the rows that carry a body ([`Row`]) are one
//!   group, bounded along their links at the support law's whole load on the body over the step, as
//!   Settle reads it ([`super::LooseLoads`]); what one of them does not take, clear of the belt or
//!   on a chunk that yields (`crate::debris::press`), is the others' ([`answer`]). Each side of
//!   each tank holds its own load on the body.
//!
//!   A row starts from the belt's face under its station, the link's lift
//!   (`forces::LinkRise::lift`). A bounded row still answers; a row gives a body its overlap speed
//!   and no more. A row on the shoe's edge or at a hull-fixed face meets rigid steel and carries
//!   without bound. The side slices stand aside: the run's lateral faces are the shoe's edges too.
//! - **Fixed matter**, a frozen piece among it, meets the sampled support's spring, the stop and
//!   the side slices. The run stands aside: its prism stands inside such matter by the belt's
//!   travel, and its rows there would carry a second time what the support carries.
//!
//! A face point belongs to the station whose link's rest face lies nearest it
//! (`forces::LinkRise::nearest`). A row's start moves along the link's outward normal, so a row a
//! body meets from the side keeps the face itself. Both follow Settle, so a tank the narrow phase
//! woke, read late there, takes its bounds and its rows' starts from that reading.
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
use bevy::math::Mat2;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut};

use super::LooseLoads;
use super::bump_stop::SidePlate;
use super::forces::{LinkRise, LoosePatch};
use super::stop_contacts::{Bearing, BeltFace, ShoeFace};
use crate::Layer;
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::cost::stages::{Stage, Stages, Work};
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

/// Whether a body of `kind` is loose by a collider on `layers`: dynamic, and on the run's layer.
/// Both halves of the hand-over ask this, so no body is set aside by the support
/// (`super::rubble`) that the run does not meet, nor carried by both.
pub(crate) fn loose(kind: RigidBody, layers: CollisionLayers) -> bool {
    kind.is_dynamic() && run_layers().interacts_with(layers)
}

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

/// A row that carries its body for the support law: on the belt's outer face ([`ShoeFace`]), at a
/// link with a spring band, pressing along it.
struct Row {
    at: At,
    body: Entity,
    /// Its place under the run in plan: the hull frame's `(x, z)`, m.
    place: Vec2,
    /// Its normal from the face to the body along its link's outward normal, positive.
    lean: f32,
    /// Its link's length along the belt and lift ([`LinkRise::lift`]), m.
    link: f32,
    lift: f32,
}

/// The body a collider belongs to and what it is to the belts: which of the track's faces answers
/// it (module doc), the run a loose body's ([`loose`]), a side slice all else.
#[derive(SystemParam)]
pub(crate) struct Owners<'w, 's> {
    layers: Query<'w, 's, &'static CollisionLayers>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    bodies: Query<'w, 's, &'static RigidBody>,
}

impl Owners<'_, '_> {
    pub(super) fn layers(&self, collider: Entity) -> CollisionLayers {
        *self
            .layers
            .get(collider)
            .expect("avian requires CollisionLayers on every Collider")
    }

    /// The rigid body `collider` belongs to (itself when it has none).
    pub(super) fn body(&self, collider: Entity) -> Entity {
        self.collider_of
            .get(collider)
            .map_or(collider, |of| of.body)
    }

    /// The kind of `body`; a collider with no rigid body is static to the solver.
    pub(super) fn kind(&self, body: Entity) -> RigidBody {
        (self.bodies.get(body))
            .copied()
            .unwrap_or(RigidBody::Static)
    }

    /// The body of `collider`, if it is a loose one.
    fn loose(&self, collider: Entity) -> Option<Entity> {
        let body = self.body(collider);
        loose(self.kind(body), self.layers(collider)).then_some(body)
    }
}

/// Each row of `face`, a run of the tank at `pose` with `links`, that carries a loose body.
fn rows<'a>(
    graph: &'a ContactGraph,
    face: Entity,
    (position, rotation): (Vec3, Quat),
    links: &'a [LinkRise],
    owners: &'a Owners,
) -> impl Iterator<Item = Row> + 'a {
    let to_hull = rotation.inverse();
    (graph.contact_pairs_with(face))
        .filter(move |pair| pair.is_touching() && pair.generates_constraints())
        .filter_map(move |pair| {
            let (other, sign) = if pair.collider1 == face {
                (pair.collider2, 1.0)
            } else {
                (pair.collider1, -1.0)
            };
            owners.loose(other).map(|body| (pair, sign, body))
        })
        .flat_map(move |(pair, sign, body)| {
            (pair.manifolds.iter().enumerate())
                .map(move |(manifold, m)| (manifold, m, to_hull * (m.normal * sign)))
                .filter(|(.., outward)| ShoeFace::of(*outward) == ShoeFace::Outer)
                .flat_map(move |(manifold, m, outward)| {
                    (m.points.iter().enumerate()).filter_map(move |(point, p)| {
                        let local = to_hull * (p.point - position);
                        let station = LinkRise::nearest(links, Vec2::new(local.z, local.y))
                            .expect("a settled side has links");
                        let link = &links[station];
                        let lean = outward.dot(link.out());
                        (link.sprung && lean > 0.0).then(|| Row {
                            at: At {
                                contact: pair.contact_id,
                                manifold,
                                point,
                            },
                            body,
                            place: Vec2::new(local.x, local.z),
                            lean,
                            link: link.face[0].distance(link.face[1]),
                            lift: link.lift,
                        })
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
    owners: Owners<'w, 's>,
    loads: Res<'w, LooseLoads>,
    stages: Option<Res<'w, Stages>>,
}

impl Faces<'_, '_> {
    /// `each` of every face in entity order, read on its own on the compute pool, given its side's
    /// patches on loose bodies and the rows that carry one.
    fn each<T: Send + 'static>(
        &self,
        each: impl Fn(&[LoosePatch], Vec<Row>) -> Vec<T> + Sync,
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
                        rows(&self.graph, face, pose, links, &self.owners).collect(),
                    )
                })
                .collect::<Vec<_>>()
        });
        read.into_iter().flatten().collect()
    }
}

/// How a run answers one loose body under its side.
#[derive(Debug)]
enum Answered {
    /// Its rows, each beside its weight, return between them at most this load, N.
    Group(Vec<(Member, f32)>, f32),
    /// The law loads it and no row carries it: it is met only by rigid steel, which holds without
    /// a bound, or not yet by the solver. The run returns none of its load in this step.
    Unmet,
}

/// Bound the rows of every loose body under a settled run (module doc), once Settle has read the
/// support's load on it. Naming the groups is serial: [`Bounds`] is one store.
pub(crate) fn bound(faces: Faces, time: Res<Time>, mut bounds: ResMut<Bounds>) {
    let stages = faces.stages.as_deref();
    let _stage = Stages::start(stages, Stage::BeltFaces);
    let dt = time.delta_secs();
    let mut unmet = 0;
    for answered in faces.each(|patches, rows| answer(patches, &rows)) {
        match answered {
            Answered::Group(members, most) => {
                bounds.load(members, most * dt);
            }
            Answered::Unmet => unmet += 1,
        }
    }
    if let Some(stages) = stages {
        stages.add(Work::BeltUnmetBodies, unmet);
    }
}

/// How the run answers each body its side's `patches` load or its `rows` meet, in entity order:
/// one group a body, weighted by [`plate`].
fn answer(patches: &[LoosePatch], rows: &[Row]) -> Vec<Answered> {
    let mut bodies: BTreeMap<Entity, (Vec<&LoosePatch>, Vec<&Row>)> = BTreeMap::new();
    for patch in patches {
        bodies.entry(patch.body).or_default().0.push(patch);
    }
    for row in rows {
        bodies.entry(row.body).or_default().1.push(row);
    }
    (bodies.into_values())
        .map(|(patches, rows)| {
            if rows.is_empty() {
                return Answered::Unmet;
            }
            let members = (rows.iter().zip(plate(&patches, &rows)))
                .map(|(row, weight)| {
                    let (at, lean) = (row.at, row.lean);
                    (Member { at, lean }, weight)
                })
                .collect();
            Answered::Group(members, patches.iter().map(|patch| patch.load).sum())
        })
        .collect()
}

/// What a rigid plate on a foot at each of `rows` presses them with (N) under the load of
/// `patches`, in plan: the lever rule, for any number of rows. The feet share the load evenly and
/// its moment about their middle by their arms, so their pressures' centre is the load's; one that
/// would lift bears nothing. A foot is as long as its link, the finest the support law places a
/// load, so rows in line, or in one place, still share what no arm between them can hold.
fn plate(patches: &[&LoosePatch], rows: &[&Row]) -> Vec<f32> {
    let feet = rows.len() as f32;
    let middle = rows.iter().map(|row| row.place).sum::<Vec2>() / feet;
    let load: f32 = patches.iter().map(|patch| patch.load).sum();
    let moment: Vec2 = (patches.iter())
        .map(|patch| (patch.place - middle) * patch.load)
        .sum();
    let spread = (rows.iter()).fold(Mat2::ZERO, |spread, row| {
        let arm = row.place - middle;
        // The second moment of a load even over the foot.
        let foot = Mat2::from_diagonal(Vec2::splat(row.link * row.link / 12.0));
        spread + Mat2::from_cols(arm * arm.x, arm * arm.y) + foot
    });
    let tilt = spread.inverse() * moment;
    (rows.iter())
        .map(|row| (load / feet + tilt.dot(row.place - middle)).max(0.0))
        .collect()
}

/// Move each carrying row's start to the belt (module doc), once the faces' rows are given
/// ([`assign`]) and before the bounds find theirs. No two faces share a pair, so their shifts
/// merge in any order. A constraint is found by its pair and manifold: a color's constraints are
/// the manifolds Avian prepared, so a skipped manifold moves the places of those after it. Colors
/// hold disjoint constraints and are shifted in parallel.
fn datum(faces: Faces, mut constraints: ResMut<ConstraintGraph>) {
    let _stage = Stages::start(faces.stages.as_deref(), Stage::BeltFaces);
    let rows = faces.each(|_, rows| {
        (rows.iter())
            .map(|row| (row.at, row.lift * row.lean))
            .collect()
    });
    let mut shifts: HashMap<(u32, usize), Vec<(usize, f32)>> = HashMap::default();
    for (at, shift) in rows {
        let points = shifts.entry((at.contact.0, at.manifold)).or_default();
        points.push((at.point, shift));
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
            for &(point, shift) in shifts.get(&key).into_iter().flatten() {
                (constraint.points.get_mut(point))
                    .expect(
                        "Avian builds one constraint point per manifold point \
                         (`ContactConstraint::generate`)",
                    )
                    .initial_separation += shift;
            }
        }
    });
}

/// Give each pair of a run or a side slice to the face that answers it ([`Owners`]), once Avian has
/// prepared the step's contact constraints from the pairs' manifolds: the rows of the face that
/// stands aside never reach the solver. The contact graph is left as the narrow phase made it, so
/// such a pair still touches, the tank and what it meets stay one island
/// (`avian_ext::island_wake`), and a pair that slept wakes with the points it slept with, given to
/// the face that answers its body then: a frozen piece that thaws goes from the slice to the run.
/// Colors hold disjoint constraints and are given in parallel. The faces' pairs are walked on one
/// thread: all of this system took 9 to 41 µs a step in a drive over hall rubble and with two tanks
/// shuttling over it (MEASURED on the two-core host), less than waking a second worker pays for
/// (`avian_ext::reaction_bound`).
pub(super) fn assign(
    owners: Owners,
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
            if owners.loose(other).is_some() != run {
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

    /// The law (module doc): a body's rows are one group that holds the support law's whole load on
    /// it and on no other body, weighted where the law loads it, along the hull and across the
    /// shoe. How a tank stands on rubble, and how it pitches and rolls on a long or turned piece,
    /// follow. Mutants: a load weighted by its place along the hull alone; an even share; a load
    /// past the last row given to the far end, or lost; a body loaded where no row carries it
    /// passed over. Fixture: rows and patches in the hull's frame (m, N), on links of `LINK`.
    #[test]
    fn a_bodys_rows_are_one_group_weighted_where_the_law_loads_it() {
        use avian3d::collision::contact_types::ContactId;
        const LINK: f32 = 0.13;
        let mut world = World::new();
        let [body, other] = [(); 2].map(|()| world.spawn_empty().id());
        let row = |index: usize, body: Entity, (x, z): (f32, f32)| Row {
            at: At {
                contact: ContactId(index as u32),
                manifold: 0,
                point: 0,
            },
            body,
            place: Vec2::new(x, z),
            lean: 1.0,
            link: LINK,
            lift: 0.0,
        };
        let patch = |body: Entity, (x, z, load): (f32, f32, f32)| LoosePatch {
            body,
            place: Vec2::new(x, z),
            load,
        };
        // What one body's rows are weighted with, by row.
        let weights = |rows: &[(f32, f32)], patches: &[(f32, f32, f32)]| -> Vec<f32> {
            let rows: Vec<Row> = (rows.iter().enumerate())
                .map(|(index, &place)| row(index, body, place))
                .collect();
            let patches: Vec<LoosePatch> = patches.iter().map(|&at| patch(body, at)).collect();
            let answered = answer(&patches, &rows);
            let [Answered::Group(members, most)] = &answered[..] else {
                panic!("one body is one group: {answered:?}");
            };
            let load: f32 = patches.iter().map(|patch| patch.load).sum();
            assert!(
                (most - load).abs() < 1e-3,
                "the group holds {most} of {load} N"
            );
            assert_eq!(members.len(), rows.len(), "every row is in the group");
            members.iter().map(|(_, weight)| *weight).collect()
        };

        // A slab turned under the shoe: the two corners at an end stand apart along the hull too.
        let corners = [(-0.36, -0.57), (0.36, -0.44), (-0.36, 0.44), (0.36, 0.57)];
        let patches = [(0.0, 0.1, 300.0), (0.2, 0.3, 100.0)];
        let pressed = weights(&corners, &patches);
        let load: f32 = pressed.iter().sum();
        let centre = (corners.iter().zip(&pressed))
            .map(|(&(x, z), weight)| Vec2::new(x, z) * weight / load)
            .sum::<Vec2>();
        let law = Vec2::new(0.05, 0.15); // DERIVED: the patches' centre.
        // Resolution: a row's foot is a link long, which draws the centre in by under a twentieth.
        assert!(
            centre.distance(law) < law.length() / 20.0,
            "the rows press at {centre}, the law at {law}"
        );

        let ends = [(0.0, -1.0), (0.0, 1.0)];
        for (past, end) in [(-1.5, 0), (1.5, 1)] {
            let pressed = weights(&ends, &[(0.0, past, 100.0)]);
            assert!(
                pressed[end] > 0.0 && pressed[1 - end] == 0.0,
                "a load at {past} m presses the end nearest it: {pressed:?}"
            );
        }
        let beside = weights(&ends, &[(0.1, 0.0, 100.0)]);
        assert!(
            beside[0] > 0.0 && beside[0] == beside[1],
            "rows in line share a load off to one side: {beside:?}"
        );

        // Two bodies under one run.
        let two = answer(
            &[
                patch(body, (0.0, 0.0, 100.0)),
                patch(other, (0.0, 0.0, 70.0)),
            ],
            &[row(0, body, (0.0, 0.0)), row(1, other, (0.0, 0.0))],
        );
        let mut holds: Vec<_> = (two.iter())
            .map(|answered| match answered {
                Answered::Group(members, most) => (members[0].0.at.contact.0, members.len(), *most),
                Answered::Unmet => panic!("both bodies have a row: {two:?}"),
            })
            .collect();
        holds.sort_unstable_by_key(|(row, ..)| *row);
        assert_eq!(
            holds,
            [(0, 1, 100.0), (1, 1, 70.0)],
            "each holds its own load"
        );
        assert!(
            matches!(
                answer(&[patch(body, (0.0, 0.0, 100.0))], &[])[..],
                [Answered::Unmet]
            ),
            "a loaded body no row carries is named"
        );
        assert!(
            matches!(
                answer(&[], &[row(0, body, (0.0, 0.0))])[..],
                [Answered::Group(_, 0.0)]
            ),
            "a body the law does not load is held at nothing"
        );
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
