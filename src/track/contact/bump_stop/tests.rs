use std::time::Duration;

use avian3d::collision::collider::contact_query::intersection_test;
use avian3d::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::super::LooseLoads;
use super::super::forces::{LinkRise, LoosePatch};
use super::super::run_face::RunFace;
use super::*;
use crate::contact_transfer::{ContactTransfers, StructureBody};

/// FIXTURE: the game's fixed clock and its physics, shoe-face hook and the faces' systems
/// included (no row is bounded unless a test settles a tank), with no rendering or window plugins.
fn physics(gravity: Vec3) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::transform::TransformPlugin,
        AssetPlugin::default(),
        crate::offline_physics(),
        crate::contact_transfer::sim_plugin,
    ))
    .init_asset::<Mesh>()
    .init_resource::<LooseLoads>()
    .insert_resource(Gravity(gravity))
    .insert_resource(TimeUpdateStrategy::ManualDuration(
        crate::sim_tick::SIM_STEP.timestep,
    ));
    super::super::run_face::plugin(&mut app);
    while app.plugins_state() == bevy::app::PluginsState::Adding {
        std::thread::sleep(Duration::from_millis(1));
    }
    app.finish();
    app.cleanup();
    for _ in 0..3 {
        app.update();
    }
    app
}

fn points(collider: &Collider) -> &[Vec3] {
    collider
        .shape()
        .as_convex_polyhedron()
        .expect("track shapes are convex prisms")
        .points()
}

/// FIXTURE: the shipped rig, its track shapes, and the height (m) of the stops' lowest point over
/// the ground its rest belt kisses: a body wholly below it meets only the runs and the plates.
fn rig() -> (RigGeom, TrackColliders, f32) {
    let geom = crate::track::rig_geom::fixture_rig();
    let spec = crate::track::rig_geom::fixture_sheet();
    let shapes = TrackColliders::new(
        &geom,
        &spec.track.suspension.params(),
        spec.track.friction(),
    );
    let clearance = points(shapes.colliders.get(Side::Right))
        .iter()
        .map(|p| p.y + geom.hull_rest_y)
        .fold(f32::INFINITY, f32::min);
    (geom, shapes, clearance)
}

/// The same constructor game tanks use, with prescribed pivot motion or a free dynamic body.
/// Mass and inertia dimensions are fixture data read from the tank's declaration; the belts stand
/// still, the state the shoe-face hook reads.
fn body(app: &mut App, geom: &RigGeom, shapes: &TrackColliders, role: RigidBody) -> Entity {
    let pose = Isometry3d::from_translation(Vec3::Y * geom.hull_rest_y);
    body_at(app, pose, shapes, role)
}

/// [`body`], its hull at `pose`.
fn body_at(app: &mut App, pose: Isometry3d, shapes: &TrackColliders, role: RigidBody) -> Entity {
    let spec = crate::track::rig_geom::fixture_sheet();
    let (x, y, z) = spec.inertia_extents;
    let body = app
        .world_mut()
        .spawn((
            role,
            Transform::from_isometry(pose),
            Position(pose.translation.into()),
            Rotation(pose.rotation),
            Mass(spec.mass),
            AngularInertia::from_shape(&Cuboid::new(x, y, z), spec.mass),
            NoAutoMass,
            NoAutoAngularInertia,
            NoAutoCenterOfMass,
            CenterOfMass(Vec3::ZERO),
            crate::track::sim::TrackDrive::default(),
        ))
        .id();
    spawn_track_colliders(&mut app.world_mut().commands(), body, shapes);
    app.world_mut().flush();
    body
}

/// Every tank's side contact must start at its measured shoe faces and end at the belt's bottom,
/// rather than a symmetric pin-plane approximation. Driving relies on both edges meeting a
/// structure or another hull at the shoe's true faces; changing the fixture's shoe bias must move
/// both faces. Geometry comparisons allow 1e-5 m (Resolution: f32 round-off).
#[test]
fn side_plates_follow_the_true_shoe_faces_and_belt_bottom() {
    let mut geom = crate::track::rig_geom::fixture_rig();
    let params = crate::track::rig_geom::fixture_sheet()
        .track
        .suspension
        .params();
    // FIXTURE variants: lateral bias and width change independently of the pin plane.
    for (bias, width_scale) in [(0.0, 1.0), (0.13, 1.4)] {
        geom.model.lateral_min += bias;
        geom.model.lateral_max = geom.model.lateral_min + geom.model.width * width_scale;
        geom.model.width = geom.model.lateral_max - geom.model.lateral_min;
        let shapes = TrackColliders::new(
            &geom,
            &params,
            crate::track::rig_geom::fixture_sheet().track.friction(),
        );
        for side in Side::ALL {
            for (edge_index, plate) in shapes.side_plates.get(side).iter().enumerate() {
                let edge = geom.grip_columns(side)[edge_index * 2].0;
                let inward = if edge_index == 0 {
                    side.sign()
                } else {
                    -side.sign()
                };
                let depth = geom.thickness.min(geom.model.width / 2.0);
                let xs: Vec<_> = points(plate)
                    .iter()
                    .map(|p| (p.x - edge) * inward)
                    .collect();
                assert!(xs.iter().all(|&x| x >= -1e-5 && x <= depth + 1e-5));
                assert!(
                    xs.iter().any(|x| x.abs() < 1e-5),
                    "the exposed face is the true edge"
                );
                let low = points(plate)
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    (low + geom.hull_rest_y).abs() < 1e-5,
                    "the plate reaches the outer belt face"
                );
            }
        }
    }
    let layers = side_plate_layers();
    assert!(!layers.interacts_with(CollisionLayers::new([Layer::Terrain], LayerMask::ALL)));
    assert!(layers.interacts_with(crate::construction::element_layers()));
    assert!(
        layers.interacts_with(crate::construction::breakage::piece_layers()),
        "the side plates meet a frozen piece"
    );
    assert!(layers.interacts_with(CollisionLayers::new([Layer::Vehicle], LayerMask::ALL)));
    assert!(layers.interacts_with(layers));
    assert!(!layers.interacts_with(CollisionLayers::new([Layer::Armor], LayerMask::NONE)));
}

/// A piece beside any shoe face starts OUTSIDE every collider it meets and entirely below the stop.
/// A pivot must shove it sideways through the run's own contact, within the run's maximum surface
/// speed plus 0.1 m/s (Resolution: the discrete contact's allowance, well below the solver's 4 m/s
/// default overlap separation speed), by more than its width. Driving relies on this to push pieces
/// aside rather than throw them at first contact. The run's rows across a link are rigid in the
/// shipped pass too, in no group (`run_face::bound`), so the fixture mounts no pass. Terrain
/// deliberately intersects the run geometrically, but must never form a contact pair with it.
#[test]
fn a_pivoting_track_shoves_a_piece_without_throwing_it_or_touching_terrain() {
    let (geom, shapes, clearance) = rig();
    // DERIVED fixture dimensions: the piece fits wholly in the band below the rigid stop.
    let size = clearance * 0.5;
    let top = clearance * 0.1;
    let rest = geom.rest.get(Side::Right);
    let z = (rest.rear().0.x - rest.front().0.x) * 0.25;
    let terrain_shape = Collider::cuboid(20.0, 1.0, 20.0); // FIXTURE ground extent.
    let terrain_at = Vec3::Y * (top - 0.5);
    for side in Side::ALL {
        let run = shapes.runs.get(side).collider();
        for edge_index in 0..2 {
            let mut app = physics(Vec3::NEG_Y * crate::track::derive::G);
            let tank = body(&mut app, &geom, &shapes, RigidBody::Kinematic);
            let out = if edge_index == 0 {
                -side.sign()
            } else {
                side.sign()
            };
            let edge = geom.grip_columns(side)[edge_index * 2].0;
            let initial = Vec3::new(edge + out * size * 0.75, top + size * 0.5, z);
            let piece_shape = Collider::cuboid(size, size, size);
            for collider in shapes.colliders.values().chain(
                shapes
                    .runs
                    .values()
                    .map(super::super::run_face::RunShape::collider),
            ) {
                assert!(
                    !intersection_test(
                        collider,
                        Vec3::Y * geom.hull_rest_y,
                        Quat::IDENTITY,
                        &piece_shape,
                        initial,
                        Quat::IDENTITY
                    )
                    .unwrap(),
                    "the loose piece must start outside the track, never in a deep overlap"
                );
            }
            assert!(
                intersection_test(
                    run,
                    Vec3::Y * geom.hull_rest_y,
                    Quat::IDENTITY,
                    &terrain_shape,
                    terrain_at,
                    Quat::IDENTITY,
                )
                .unwrap(),
                "the terrain filter must exclude an actual geometric overlap"
            );
            let terrain = app
                .world_mut()
                .spawn((
                    RigidBody::Static,
                    Transform::from_translation(terrain_at),
                    terrain_shape.clone(),
                    CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
                ))
                .id();
            let piece = app
                .world_mut()
                .spawn((
                    crate::debris::DebrisPiece,
                    RigidBody::Dynamic,
                    Transform::from_translation(initial),
                    piece_shape,
                    ColliderDensity(1800.0), // FIXTURE material density, kg/m^3.
                    crate::construction::breakage::piece_layers(),
                    Friction::new(0.6), // FIXTURE piece friction.
                    Restitution::ZERO,
                ))
                .id();
            // FIXTURE imposed pivot, rad/s; a motor's surface motion is the only sideways input.
            let omega = Vec3::Y * out * 0.2;
            app.world_mut()
                .entity_mut(tank)
                .insert(AngularVelocity(omega));
            let surface_speed = points(run)
                .iter()
                .map(|p| omega.cross(*p).length())
                .fold(0.0f32, f32::max);
            let mut fastest = 0.0f32;
            let mut touched = false;
            for _ in 0..128 {
                // DERIVED: two seconds at the fixture clock.
                app.update();
                let world = app.world();
                let speed = world.get::<LinearVelocity>(piece).unwrap().length();
                fastest = fastest.max(speed);
                assert!(
                    speed <= surface_speed + 0.1,
                    "{side:?} edge {edge_index}: piece {speed} m/s, run {surface_speed} m/s"
                );
                for pair in world.resource::<ContactGraph>().iter_active_touching() {
                    let is_run = |e| world.get::<super::super::run_face::RunFace>(e).is_some();
                    assert!(
                        !((is_run(pair.collider1) && pair.collider2 == terrain)
                            || (is_run(pair.collider2) && pair.collider1 == terrain)),
                        "a run never carries terrain support"
                    );
                    touched |= (is_run(pair.collider1) && pair.collider2 == piece)
                        || (is_run(pair.collider2) && pair.collider1 == piece);
                }
            }
            let displacement = (app.world().get::<Position>(piece).unwrap().x - initial.x) * out;
            println!(
                "MEASURED {side:?} edge {edge_index}: shove {displacement:.4} m, \
                fastest {fastest:.4} m/s; DERIVED run surface bound {surface_speed:.4} m/s"
            );
            assert!(touched, "the run must be the collider that meets the piece");
            assert!(
                displacement > size,
                "the piece must move sideways by more than its width"
            );
        }
    }
}

/// A side plate meets standing construction in the solver, as a hull proxy does: standing
/// matter is a real stop for it. A low standing element that only the plate reaches must
/// take momentum away from the shoe's exposed face, the one face a plate bears through; a new
/// layer that misses standing structures or a plate bearing through its inner face fails.
#[test]
fn a_side_plate_presses_standing_construction_outward() {
    let (geom, shapes, clearance) = rig();
    let mut app = physics(Vec3::ZERO);
    let tank = body(&mut app, &geom, &shapes, RigidBody::Dynamic);
    let size = clearance * 0.5;
    let edge = geom.grip_columns(Side::Right)[2].0;
    // FIXTURE contact on the front half, wholly below the bump stop, initially separated.
    let at = Vec3::new(edge + size, size * 0.5, 1.0);
    let wall = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Transform::from_translation(at),
            StructureBody,
        ))
        .id();
    app.world_mut().spawn((
        ChildOf(wall),
        Transform::IDENTITY,
        Collider::cuboid(size, size, size),
        crate::construction::element_layers(),
        Friction::new(0.6),
    ));
    app.world_mut()
        .entity_mut(tank)
        .insert(AngularVelocity(Vec3::Y * 0.2));
    let mut transferred = 0.0;
    for _ in 0..crate::sim_tick::seconds(1) {
        // DERIVED: one second at the fixture clock.
        app.update();
        let world = app.world();
        transferred += world
            .resource::<ContactTransfers>()
            .groups()
            .flatten()
            .filter(|point| {
                point.other == tank
                    && point.reference == wall
                    && world.get::<SidePlate>(point.other_collider).is_some()
            })
            // The transfer moves `impulse` into the tank; the wall takes its opposite.
            .map(|point| -point.impulse.x * Side::Right.sign())
            .sum::<f32>();
    }
    println!("MEASURED outward plate momentum on the structure: {transferred:.4} N s");
    assert!(
        transferred > 0.0,
        "the plate must press the standing element outward"
    );
}

/// One face answers each pair of a track and a piece (`run_face::assign`): the run a loose piece,
/// the side plate a frozen one, as it answers standing construction. The face that stands aside
/// keeps the pair and its points, so the pair still touches and the tank and the piece stay one
/// island, and its rows never reach the solver. Fails if a plate answers a loose piece or a run a
/// frozen one (two rigid rows on one contact), if a frozen piece loses its plate rows (it passes
/// the shoe's edge), or if a pair stood aside loses its points (it stops touching, and a sleeping
/// pair wakes with none). Fixture: a cube across the right outboard shoe edge by 5 mm, wholly
/// below the stop.
#[test]
fn a_shoe_edge_answers_a_frozen_piece_and_the_run_a_loose_one() {
    let (geom, shapes, clearance) = rig();
    let size = clearance * 0.5;
    let edge = geom.grip_columns(Side::Right)[2].0;
    let at = Vec3::new(
        edge + Side::Right.sign() * (size / 2.0 - 0.005),
        clearance * 0.1 + size / 2.0,
        1.0,
    );
    for (case, kind, run_answers) in [
        ("loose", RigidBody::Dynamic, true),
        ("frozen", RigidBody::Static, false),
    ] {
        let mut app = physics(Vec3::ZERO);
        body(&mut app, &geom, &shapes, RigidBody::Dynamic);
        let piece = app
            .world_mut()
            .spawn((
                crate::debris::DebrisPiece,
                kind,
                Transform::from_translation(at),
                Collider::cuboid(size, size, size),
                ColliderDensity(1800.0), // FIXTURE material density, kg/m^3.
                crate::construction::breakage::piece_layers(),
            ))
            .id();
        // Per touching face pair: whether its face is the run, its points, and its rows the step
        // prepared for the solver.
        let faces = |world: &World| {
            let constraints =
                world.resource::<avian3d::dynamics::solver::constraint_graph::ConstraintGraph>();
            (world.resource::<ContactGraph>().contact_pairs_with(piece))
                .filter(|pair| pair.is_touching())
                .filter_map(|pair| {
                    let face = if pair.collider1 == piece {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    let run = world.get::<RunFace>(face).is_some();
                    (run || world.get::<SidePlate>(face).is_some()).then(|| {
                        let points = pair.manifolds.iter().map(|m| m.points.len()).sum::<usize>();
                        let rows = (constraints.colors.iter())
                            .flat_map(|color| &color.contact_constraints)
                            .filter(|row| row.contact_id == pair.contact_id)
                            .count();
                        (run, points, rows)
                    })
                })
                .collect::<Vec<_>>()
        };
        // The first step whose narrow phase finds the piece against both faces.
        let mut met = Vec::new();
        for _ in 0..4 {
            app.update();
            met = faces(app.world());
            if met.iter().any(|f| f.0) && met.iter().any(|f| !f.0) {
                break;
            }
        }
        assert!(
            met.iter().any(|f| f.0) && met.iter().any(|f| !f.0),
            "{case}: the piece touches the run and the plate: {met:?}"
        );
        for (run, points, rows) in met {
            assert!(points > 0, "{case}: a pair keeps its points");
            assert_eq!(
                rows > 0,
                run == run_answers,
                "{case}: the {} answers it",
                if run_answers { "run" } else { "plate" }
            );
        }
    }
}

/// FIXTURE: a loose box in the hull's frame: its pose, its size (m), its velocity (m/s) and its
/// spin (rad/s).
#[derive(Clone, Copy)]
struct LooseBox {
    pose: Isometry3d,
    size: Vec3,
    velocity: Vec3,
    spin: Vec3,
}

/// What one solver point of a run returned to a box over a step: its place in the hull's frame (m)
/// and its normal impulse (N·s).
type Returned = (Vec3, f32);

fn total(points: &[Returned]) -> f32 {
    points.iter().map(|(_, impulse)| impulse).sum()
}

/// FIXTURE: the shipped rig's right run, still, over loose boxes. The hull stands off the world's
/// origin and turned, so a place read in the world's frame is nowhere under the run, and a row
/// across a link leans along it by its rounding.
struct OverBoxes {
    shapes: TrackColliders,
    pose: Isometry3d,
    /// Across the hull: the shoe's inboard edge, middle and outboard edge, m.
    shoe: [f32; 3],
    /// The run's lowest height in the hull's frame, m.
    low: f32,
    /// A box's height, well under the stop's clearance, m.
    height: f32,
}

impl OverBoxes {
    const SIDE: Side = Side::Right;
    const DENSITY: f32 = 1800.0;
    /// How fast a box is driven at the run, m/s: it meets the run in the first substep, and closes
    /// millimetres in a step.
    const SPEED: f32 = 0.25;
    /// How far a box starts clear of the run, m.
    const GAP: f32 = 1e-3;

    fn new() -> Self {
        let (geom, shapes, clearance) = rig();
        let low = (points(shapes.runs.get(Self::SIDE).collider()).iter())
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        Self {
            pose: Isometry3d::new(
                Vec3::new(40.0, geom.hull_rest_y, -25.0),
                Quat::from_euler(EulerRot::YXZ, 2.1, 0.3, -0.2),
            ),
            shoe: geom.grip_columns(Self::SIDE).map(|(x, _)| x),
            low,
            height: clearance / 4.0,
            shapes,
        }
    }

    /// A level box of `size` in plan driven up at the run, its middle `x` across the hull.
    fn under(&self, x: f32, size: Vec2) -> LooseBox {
        LooseBox {
            pose: Isometry3d::from_xyz(x, self.low - self.height / 2.0 - Self::GAP, 0.0),
            size: Vec3::new(size.x, self.height, size.y),
            velocity: Vec3::Y * Self::SPEED,
            spin: Vec3::ZERO,
        }
    }

    /// The impulse over a step (N·s) the fixtures load a box of `size` in plan with: a sixteenth of
    /// what stops it, so it asks for all of it for several steps.
    fn held(&self, size: Vec2) -> f32 {
        Self::DENSITY * size.element_product() * self.height * Self::SPEED / 16.0
    }

    /// A sprung link along the run's flat bottom, spanning `[from, to]` along the hull.
    fn link(&self, [from, to]: [f32; 2]) -> LinkRise {
        LinkRise {
            face: [Vec2::new(from, self.low), Vec2::new(to, self.low)],
            rise: [0.0; 2],
            sprung: true,
            lift: 0.0,
        }
    }

    /// Four steps over `boxes`, the belt settled on `links`, with `patches` on the boxes: each a
    /// box's index, the patch's place in plan and the impulse its load gives over a step (N·s).
    /// Returns what the run returned in each step that met a box.
    fn steps(
        &self,
        links: &[LinkRise],
        boxes: &[LooseBox],
        patches: &[(usize, Vec2, f32)],
    ) -> Vec<Vec<Returned>> {
        let mut app = physics(Vec3::ZERO);
        let tank = body_at(&mut app, self.pose, &self.shapes, RigidBody::Kinematic);
        let mut rise = crate::track::sim::TrackRise::default();
        rise.0[Self::SIDE.index()] = links.to_vec();
        app.world_mut().entity_mut(tank).insert(rise);
        let boxes: Vec<Entity> = (boxes.iter())
            .map(|b| {
                (app.world_mut().spawn((
                    crate::debris::DebrisPiece,
                    RigidBody::Dynamic,
                    Transform::from_isometry(self.pose * b.pose),
                    Collider::cuboid(b.size.x, b.size.y, b.size.z),
                    ColliderDensity(Self::DENSITY),
                    // The rows' normal impulses are read: a landing box barely slips, so the
                    // direction of its friction would be rounding, some of it along the normal.
                    Friction::ZERO.with_combine_rule(CoefficientCombine::Multiply),
                    crate::construction::breakage::piece_layers(),
                    LinearVelocity(self.pose.rotation * b.velocity),
                    AngularVelocity(self.pose.rotation * b.spin),
                )))
                .id()
            })
            .collect();
        let mut settled = [Vec::new(), Vec::new()];
        settled[Self::SIDE.index()] = (patches.iter())
            .map(|&(at, place, impulse)| LoosePatch {
                body: boxes[at],
                place,
                load: impulse / crate::sim_tick::SIM_STEP.dt(),
                // The run's answer reads neither.
                point: Vec3::ZERO,
                normal: Vec3::Y,
            })
            .collect();
        app.insert_resource(LooseLoads::fixture(tank, settled));
        let to_hull = self.pose.inverse();
        (0..4)
            .map(|_| {
                app.update();
                let world = app.world();
                (world.resource::<ContactTransfers>())
                    .on(|collider| world.get::<RunFace>(collider).is_some())
                    .filter(|point| boxes.contains(&point.other))
                    .map(|point| {
                        let place = to_hull * point.point;
                        (place, point.impulse.dot(point.normal).abs())
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|points| !points.is_empty())
            .collect()
    }
}

/// Whether an impulse is the load's. Resolution: the bound is dealt among the rows each substep and
/// summed back here in f32, a rounding far under 1e-3 of it.
fn whole(took: f32, held: f32) -> bool {
    (took - held).abs() <= 1e-3 * held
}

/// Loose pieces under one station return its load on them once, whatever they are cut into
/// (`run_face::bound`): driven up into the right run under one sprung link, they take back between
/// them, over a step, the support's load on them and no more, as one piece or as the same piece cut
/// in two across the shoe. A piece driven against either edge of the shoe, which the law loads
/// nowhere, meets rigid steel: driving relies on the edge to push it. Mutants: a body's group that
/// holds the other's load too (the halves take back twice it); rows without a bound; a row across
/// the link in the group (the edge whose normal rounds along the link returns nothing). Fixture:
/// one link along the run's bottom.
#[test]
fn loose_pieces_under_one_station_return_its_load_once() {
    let rig = OverBoxes::new();
    let [inner, middle, outer] = rig.shoe;
    let size = Vec2::new((outer - inner).abs() / 2.0, 0.4);
    let held = rig.held(size);
    let (off, half) = (
        size.x / 4.0,
        Vec2::new(size.x / 2.0 - OverBoxes::GAP, size.y),
    );
    let most = |boxes: &[LooseBox], patches: &[(usize, Vec2, f32)]| {
        (rig.steps(&[rig.link([-10.0, 10.0])], boxes, patches).iter())
            .map(|points| total(points))
            .fold(0.0, f32::max)
    };
    let at = |x: f32| Vec2::new(x, 0.0);
    let one = most(&[rig.under(middle, size)], &[(0, at(middle), held)]);
    let two = most(
        &[rig.under(middle - off, half), rig.under(middle + off, half)],
        &[
            (0, at(middle - off), held / 2.0),
            (1, at(middle + off), held / 2.0),
        ],
    );
    for (layout, took) in [("whole", one), ("cut across the shoe", two)] {
        println!("MEASURED {layout}: the run returns {took} N s in a step, load {held} N s");
        assert!(
            whole(took, held),
            "{layout}: the run returns {took} N s in a step against a load of {held}"
        );
    }
    for (edge, x) in [("inboard", inner), ("outboard", outer)] {
        let away = (x - middle).signum();
        let mut beside = rig.under(x + away * (size.x / 2.0 + OverBoxes::GAP), size);
        beside.pose.translation.y = rig.low + rig.height;
        beside.velocity = Vec3::X * -away * OverBoxes::SPEED;
        let took = most(&[beside], &[]);
        println!("MEASURED {edge} edge: the run returns {took} N s in a step");
        assert!(
            took > held,
            "the {edge} edge is rigid, yet returns {took} N s to a piece driven at it"
        );
    }
}

/// A body spanning several links returns the support's whole load on it, pressing where the law
/// loads it, though it has contact points under only some of them (`run_face::plate`): a tank
/// stands on a flat bed of loose pieces at its own height, and pitches on a long one, because of
/// it. A box's points lie at its corners, so the links between its ends bear on it over no point.
/// Mutants: a bound that holds only its own station's load (the middle links' is lost); rows
/// weighted evenly (the load presses under the box's middle); rows placed in the world's frame (all
/// of it presses at one end). Fixture: five links along the box, the two at one end loaded.
#[test]
fn a_body_spanning_several_links_returns_the_whole_load_on_it_where_it_is_loaded() {
    let rig = OverBoxes::new();
    let [inner, middle, outer] = rig.shoe;
    let size = Vec2::new((outer - inner).abs() / 2.0, 1.0);
    let held = rig.held(size);
    let pitch = size.y / 5.0;
    let spans: Vec<[f32; 2]> = (0..5)
        .map(|link| -size.y / 2.0 + link as f32 * pitch)
        .map(|from| [from, from + pitch])
        .collect();
    let links: Vec<LinkRise> = spans.iter().map(|&span| rig.link(span)).collect();
    let loaded = [pitch, 2.0 * pitch]; // The fourth link's middle and the fifth's.
    let patches = loaded.map(|z| (0, Vec2::new(middle, z), held / 2.0));
    let steps = rig.steps(&links, &[rig.under(middle, size)], &patches);
    let met = (spans.iter())
        .filter(|[from, to]| (steps[0].iter()).any(|(at, _)| (from..to).contains(&&at.z)))
        .count();
    assert!(
        met < spans.len(),
        "fixture: some link bears on the box over no point: {steps:?}"
    );
    for points in &steps {
        let took = total(points);
        assert!(
            whole(took, held),
            "the run returns {took} N s in a step against a load of {held}"
        );
        let centre = points
            .iter()
            .map(|(at, impulse)| at.z * impulse)
            .sum::<f32>()
            / took;
        let law = loaded.iter().sum::<f32>() / 2.0;
        println!("MEASURED the load presses at {centre} m, the law's at {law}");
        // Resolution: the foot a row stands on is a link long, which draws the centre in by a
        // hundredth of it here (DERIVED).
        assert!(
            (centre - law).abs() < pitch / 10.0,
            "the load presses at {centre} m, the law's at {law}"
        );
    }
}

/// A body met at one end returns the support's whole load on it there, though its other end has
/// rows clear of the belt (`avian_ext::reaction_bound`): the hull settles on a tilted piece at the
/// height the law holds it, not lower by the clear end's part. Mutant: each row bounded at its own
/// share before the solve, which loses the clear end's. Fixture: a box tilted along the hull and
/// turning about its clear end, that end within the distance Avian keeps a point at, the load at
/// the box's middle.
#[test]
fn a_tilted_body_with_one_end_clear_returns_the_whole_load_on_it() {
    let rig = OverBoxes::new();
    let [inner, middle, outer] = rig.shoe;
    let size = Vec2::new((outer - inner).abs() / 2.0, 1.0);
    let held = rig.held(size);
    let clear = 0.015;
    let rise = clear - OverBoxes::GAP;
    // A turn about +X lowers the +Z end.
    let tilt = Quat::from_rotation_x(-(rise / size.y).asin());
    let mut tilted = rig.under(middle, size);
    tilted.pose.translation.y -= rise / 2.0;
    tilted.pose.rotation = tilt;
    tilted.velocity = Vec3::Y * OverBoxes::SPEED / 2.0;
    tilted.spin = Vec3::NEG_X * OverBoxes::SPEED / size.y;
    let steps = rig.steps(
        &[rig.link([-10.0, 10.0])],
        &[tilted],
        &[(0, Vec2::new(middle, 0.0), held)],
    );
    let ends: Vec<(Vec<Returned>, Vec<Returned>)> = (steps.iter())
        .map(|points| points.iter().copied().partition(|(at, _)| at.z > 0.0))
        .collect();
    println!("MEASURED returned at the near end and the far, load {held} N s: {ends:?}");
    assert!(
        ends.iter().any(|(near, far)| {
            !far.is_empty() && total(far) == 0.0 && whole(total(near), held)
        }),
        "no step returns {held} N s from the near end over rows clear at the far: {ends:?}"
    );
}

/// The rows of a loose piece at a link that taller matter holds up start clear of it, and the
/// piece's other rows return the whole load on it (`run_face`'s row starts): a hull whose belt
/// stands on a wall's stub beside a loose slab bears on the slab where the belt reaches it.
/// Mutants: the starts left at the run's droop face, or moved into the piece (the lifted link's
/// rows return a part); a lifted row's part lost. Fixture: a box under two links, the forward one
/// lifted well past what the box closes in the steps, the load at the box's middle.
#[test]
fn a_piece_under_a_lifted_link_returns_its_load_at_its_other_rows() {
    let rig = OverBoxes::new();
    let [inner, middle, outer] = rig.shoe;
    let size = Vec2::new((outer - inner).abs() / 2.0, 1.0);
    let held = rig.held(size);
    let lifted = LinkRise {
        lift: 0.05,
        ..rig.link([-10.0, 0.0])
    };
    let steps = rig.steps(
        &[lifted, rig.link([0.0, 10.0])],
        &[rig.under(middle, size)],
        &[(0, Vec2::new(middle, 0.0), held)],
    );
    // In the substep the box lands in, no row has asked for any of the load yet.
    assert!(steps.len() > 1, "fixture: the box stays on the run");
    for points in &steps[1..] {
        let (clear, met): (Vec<Returned>, Vec<Returned>) =
            points.iter().copied().partition(|(at, _)| at.z < 0.0);
        println!("MEASURED under the lifted link {clear:?}, beside it {met:?}, load {held} N s");
        assert!(
            !clear.is_empty() && total(&clear) == 0.0,
            "a row clear of the lifted belt returns {} N s",
            total(&clear)
        );
        assert!(
            whole(total(&met), held),
            "the rows the belt reaches return {} N s against a load of {held}",
            total(&met)
        );
    }
}

/// A loose piece's rows return its load along its link's outward normal, and a hull-fixed face is
/// rigid steel (`run_face`'s carrying rows): a piece on the belt's sloped run up to a wheel holds
/// the hull up by what the support would, and one at the sprocket or the idler is pushed though the
/// law loads it with nothing. Mutants: the lean taken from the hull's down, not the link's normal
/// (the sloped link's rows return only the load); the spring band not asked for (the hull-fixed
/// link's rows return nothing). Fixture: a box under one link, half a right angle off the face the
/// box meets, then flat and hull-fixed.
#[test]
fn a_loose_piece_is_carried_along_its_link_and_met_rigidly_where_no_spring_is() {
    let rig = OverBoxes::new();
    let [inner, middle, outer] = rig.shoe;
    let size = Vec2::new((outer - inner).abs() / 2.0, 0.4);
    let held = rig.held(size);
    let under = [rig.under(middle, size)];
    let sloped = LinkRise {
        face: [
            Vec2::new(-0.5, rig.low - 0.5),
            Vec2::new(0.5, rig.low + 0.5),
        ],
        ..rig.link([0.0, 0.0])
    };
    let steps = rig.steps(&[sloped], &under, &[(0, Vec2::new(middle, 0.0), held)]);
    assert!(!steps.is_empty(), "fixture: the box meets the run");
    for points in &steps {
        let along = total(points) * std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            whole(along, held),
            "the run returns {along} N s along a sloped link against a load of {held}"
        );
    }
    let fixed = LinkRise {
        sprung: false,
        ..rig.link([-10.0, 10.0])
    };
    let took = (rig.steps(&[fixed], &under, &[]).iter())
        .map(|points| total(points))
        .fold(0.0, f32::max);
    assert!(
        took > held,
        "a hull-fixed face is rigid, yet returns {took} N s to a piece driven at it"
    );
}
