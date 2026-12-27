//! The belt's face against loose bodies, in the game's tank driving physics (game state only).
//!
//! One collider per side, cut from the support's contact envelope ([`outline`]) and hung on the
//! hull at spawn with the stop (`bump_stop::spawn_track_colliders`; ADR-0014), on [`run_layers`]:
//! it meets loose pieces and nothing else, as Avian's own contact. The narrative and its
//! alternatives are the design's (`.agents/docs/design/track-model/track-contact.md`):
//! - **A loose body** ([`loose`]) meets the run, and the sampled support sets its patches aside
//!   (`forces::SideReading::set_aside`). INVARIANT: the rows that carry a body ([`Row`]) hold one
//!   load between them along their links, the support law's whole load on the body over the step,
//!   as Settle reads it ([`super::LooseLoads`]); the part of one clear of the belt is the others'
//!   ([`answer`]). A chunk that yields bounds all its rows at once and returns no more than it
//!   holds (`crate::debris::press`). Each side of each tank holds its own load on the body.
//!
//!   A row starts from the belt's face under its station, the link's lift
//!   (`forces::LinkRise::lift`). A bounded row still answers; a row gives a body its overlap speed
//!   and no more. A row on the shoe's edge or at a hull-fixed face meets rigid steel and carries
//!   without bound: the run's lateral faces are the shoe's edges, so the side slices meet no piece.
//! - **Fixed matter** meets the sampled support's spring, the stop and the side slices, and no run:
//!   a run's prism stands inside such matter by the belt's travel, and its rows there would carry a
//!   second time what the support carries.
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
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};

use super::forces::{LinkRise, LoosePatch, SideInput};
use super::stop_contacts::{Bearing, BeltFace, ShoeFace};
use super::{LooseLoads, Step};
use crate::Layer;
use crate::avian_ext::reaction_bound::{At, Bounds, Member};
use crate::cost::stages::{Stage, Stages};
use crate::track::running_gear::RunningGear;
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
    pub(crate) fn build(gear: &RunningGear, side: Side) -> Self {
        let outline = outline(&gear.side_input(side), gear.face_offset());
        Self {
            collider: super::bump_stop::across_shoe(gear.geometry(), side, &outline),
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

/// A run meets the loose pieces' layer alone. A frozen piece keeps that layer, and no awake track
/// meets one: `debris::freeze` thaws whatever an awake body could touch in a step before that step's
/// broad phase. A tank woken later in the step may meet one for that step, but none it already
/// touched: those share its island, which never freezes.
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
/// Near-collinear points make sliver faces, and the convex contact against a piece answers them with
/// loaded points 1.5–3 km deep (MEASURED with every arc point kept). It stays over the 1.5° within
/// which parry takes two faces of a hull for one (DERIVED from its merge tolerance).
const OUTLINE_TURN_MIN: f32 = 0.035;

/// Resolution: how many belt phases across one force station the outline is cut from. What a link
/// between two of them stands out by stays under what a dropped vertex may cut off
/// ([`OUTLINE_TURN_MIN`]).
const OUTLINE_PHASES: u8 = 8;

/// One side's run outline in the side plane `(z, y)`: the convex hull of the support's contact
/// envelope over the belt's phases ([`SideInput::links`]), every vertex turning less than
/// [`OUTLINE_TURN_MIN`] dropped. INVARIANT: wherever the support can load a piece, the run stands to
/// answer it, or nothing returns the load it sets aside. A dropped vertex may be an end of the flat,
/// so the bottom need not be level.
fn outline(input: &SideInput, face_offset: f32) -> Vec<Vec2> {
    let step = input.station_pitch() / f32::from(OUTLINE_PHASES);
    let mut points: Vec<Vec2> = (0..OUTLINE_PHASES)
        .flat_map(|phase| input.links(f64::from(step * f32::from(phase))).1)
        .flat_map(|link| link.envelope(face_offset))
        .collect();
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

/// The body a collider belongs to and what it is to the belts ([`loose`]).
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
    step: Res<'w, Step>,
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
                    let Some(patches) = self.loads.get(*self.step, of.body, belt.side) else {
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

/// Bound the rows of every loose body under a settled run (module doc), once Settle has read the
/// support's load on it. Naming the groups is serial: [`Bounds`] is one store.
pub(crate) fn bound(faces: Faces, time: Res<Time>, mut bounds: ResMut<Bounds>) {
    let _stage = Stages::start(faces.stages.as_deref(), Stage::BeltFaces);
    let dt = time.delta_secs();
    for Answer { rows, load } in faces.each(|patches, rows| answer(patches, &rows)) {
        bounds.load(rows, load * dt);
    }
}

/// How a run answers one loose body: the rows that carry it, each beside its weight, return the
/// law's load on it between them, N.
#[derive(Debug)]
struct Answer {
    rows: Vec<(Member, f32)>,
    load: f32,
}

/// The run's answer to each body one of its `rows` carries, under its side's `patches`, in entity
/// order: one load a body, weighted by [`plate`]. A body the law loads and no row carries has none:
/// it is met only by rigid steel, which holds without a bound, or not yet by the solver, and the
/// run returns none of its load in this step.
fn answer(patches: &[LoosePatch], rows: &[Row]) -> Vec<Answer> {
    let mut bodies: BTreeMap<Entity, (Vec<&LoosePatch>, Vec<&Row>)> = BTreeMap::new();
    for patch in patches {
        bodies.entry(patch.body).or_default().0.push(patch);
    }
    for row in rows {
        bodies.entry(row.body).or_default().1.push(row);
    }
    (bodies.into_values())
        .filter(|(_, rows)| !rows.is_empty())
        .map(|(patches, rows)| Answer {
            load: patches.iter().map(|patch| patch.load).sum(),
            rows: (rows.iter().zip(plate(&patches, &rows)))
                .map(|(row, weight)| {
                    let (at, lean) = (row.at, row.lean);
                    (Member { at, lean }, weight)
                })
                .collect(),
        })
        .collect()
}

/// What a rigid plate on a foot at each of `rows` presses them with (N) under the load of
/// `patches`, in plan: the lever rule, for any number of rows. The feet share the load evenly and
/// its moment about their middle by their arms, so their pressures' centre is the load's while no
/// foot would lift. One that would bears nothing and the plate is not solved again without it, as
/// it is not for a row the solve finds clear: the design's known differences give the error. A foot
/// is as long as its link, the finest the support law places a load, so rows in line, or in one
/// place, still share what no arm between them can hold.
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

/// Move each carrying row's start to the belt (module doc), once Avian has prepared the rows. No two
/// faces share a pair, so their shifts merge in any order. A constraint is found by its pair and
/// manifold: a color's constraints are the manifolds Avian prepared, so a skipped manifold moves the
/// places of those after it. The step's constraints are walked on one thread, one lookup each; the
/// walk's price on the two-core host is not measured (#416).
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
    for constraint in
        (constraints.colors.iter_mut()).flat_map(|color| &mut color.contact_constraints)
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
            datum
                .after(SolverSystems::PrepareContactConstraints)
                .before(SolverSystems::PreSubstep)
                .before(crate::avian_ext::reaction_bound::locate),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::super::forces::StationLink;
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
            // The run's answer reads neither.
            point: Vec3::ZERO,
            normal: Vec3::Y,
        };
        // What one body's rows are weighted with, by row.
        let weights = |rows: &[(f32, f32)], patches: &[(f32, f32, f32)]| -> Vec<f32> {
            let rows: Vec<Row> = (rows.iter().enumerate())
                .map(|(index, &place)| row(index, body, place))
                .collect();
            let patches: Vec<LoosePatch> = patches.iter().map(|&at| patch(body, at)).collect();
            let answers = answer(&patches, &rows);
            let [held] = &answers[..] else {
                panic!("one body is one load: {answers:?}");
            };
            let load: f32 = patches.iter().map(|patch| patch.load).sum();
            assert!(
                (held.load - load).abs() < 1e-3,
                "the rows hold {} of {load} N",
                held.load
            );
            assert_eq!(held.rows.len(), rows.len(), "every row is in the load");
            held.rows.iter().map(|(_, weight)| *weight).collect()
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
            .map(|held| (held.rows[0].0.at.contact.0, held.rows.len(), held.load))
            .collect();
        holds.sort_unstable_by_key(|(row, ..)| *row);
        assert_eq!(
            holds,
            [(0, 1, 100.0), (1, 1, 70.0)],
            "each holds its own load"
        );
        assert!(
            answer(&[patch(body, (0.0, 0.0, 100.0))], &[]).is_empty(),
            "a body no row carries has no answer"
        );
        assert!(
            matches!(
                answer(&[], &[row(0, body, (0.0, 0.0))])[..],
                [Answer { load: 0.0, .. }]
            ),
            "a body the law does not load is held at nothing"
        );
    }

    /// Wherever the support can load a loose piece, the run stands to answer: the support sets that
    /// load aside for the run's rows, so what it loads outside the run nobody returns, and the hull
    /// sinks until it does. Mutants: an outline of the belt round the drooped wheels, which stands
    /// inside the envelope on the side their arms swing them from; one belt phase's links alone; the
    /// rest face. Resolution: a dropped vertex cuts off at most half a link by the sine of its turn.
    #[test]
    fn a_run_stands_wherever_the_support_can_load_a_piece() {
        let mut swings = [false; 2]; // Forward and aft as the wheels droop.
        for kind in crate::kind::shipped_kinds() {
            let gear = kind.running_gear();
            for side in Side::ALL {
                let travel = gear.ride().travel(side);
                let arm = gear.geometry().rest.get(side).arm(0);
                let swing = arm.moved(travel.at(-travel.droop())).x;
                swings[usize::from(swing > 0.0)] = true;

                let input = gear.side_input(side);
                let outline = outline(&input, gear.face_offset());
                let edges = outline.iter().zip(outline.iter().cycle().skip(1));
                let outside = |p: Vec2| {
                    (edges.clone())
                        .map(|(&a, &b)| (p - a).dot(LinkRise::outward((b - a).normalize())))
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                let cut = OUTLINE_TURN_MIN * input.station_pitch() / 2.0;
                // Midway between the phases the outline is cut from, where a link stands out most.
                for phase in 0..OUTLINE_PHASES {
                    let share = (f32::from(phase) + 0.5) / f32::from(OUTLINE_PHASES);
                    let phase = f64::from(input.station_pitch() * share);
                    for link in input.links(phase).1.filter(StationLink::sprung) {
                        for at in link.envelope(gear.face_offset()) {
                            assert!(
                                outside(at) <= cut,
                                "{} {side:?}: the support reaches {} m past the run at {at}, more \
                                 than the {cut} m a dropped vertex cuts off",
                                kind.id(),
                                outside(at)
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(
            swings, [true; 2],
            "fixture: the shipped tanks' wheels swing forward and aft as they droop"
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
