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
/// included (no row is clamped unless a test settles a tank), with no rendering or window plugins.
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
    let geom = crate::track::rig_geom::tiger_rig();
    let spec = crate::track::rig_geom::tiger_spec();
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
    let spec = crate::track::rig_geom::tiger_spec();
    let (x, y, z) = spec.inertia_extents;
    let at = Vec3::Y * geom.hull_rest_y;
    let body = app
        .world_mut()
        .spawn((
            role,
            Transform::from_translation(at),
            Position(at),
            Rotation::default(),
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
    let mut geom = crate::track::rig_geom::tiger_rig();
    let params = crate::track::rig_geom::tiger_spec()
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
            crate::track::rig_geom::tiger_spec().track.friction(),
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
/// shipped pass too, in no clamp (`run_face::bound`), so the fixture mounts no pass. Terrain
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

/// FIXTURE: a loose box under the right run: its centre, its size (m) and its velocity (m/s).
type LooseBox = (Vec3, Vec3, Vec3);

/// FIXTURE: the density of the loose boxes, kg/m^3.
const DENSITY: f32 = 1800.0;

/// FIXTURE: how far a box starts clear of the run, m.
const GAP: f32 = 1e-3;

/// FIXTURE: four steps of a still tank over loose `boxes`. Its right belt is settled on sprung
/// links along the run's flat bottom, each spanning `links` along the hull, with `patches` on the
/// boxes: each a box's place, the patch's place along the hull (m) and its load (N). Returns the
/// step the right run takes most back from the boxes in: each point's place along the hull and its
/// normal impulse (N·s).
fn run_takes_back(
    links: &[[f32; 2]],
    boxes: &[LooseBox],
    patches: &[(usize, f32, f32)],
) -> Vec<(f32, f32)> {
    let (geom, shapes, _) = rig();
    let side = Side::Right;
    let mut app = physics(Vec3::ZERO);
    let tank = body(&mut app, &geom, &shapes, RigidBody::Kinematic);
    let low = run_bottom(&shapes, side);
    let mut rise = crate::track::sim::TrackRise::default();
    rise.0[side.index()] = (links.iter())
        .map(|&[from, to]| LinkRise {
            face: [Vec2::new(from, low), Vec2::new(to, low)],
            rise: [0.0; 2],
            sprung: true,
            lift: 0.0,
        })
        .collect();
    app.world_mut().entity_mut(tank).insert(rise);
    let boxes: Vec<Entity> = (boxes.iter())
        .map(|&(at, size, velocity)| {
            (app.world_mut().spawn((
                crate::debris::DebrisPiece,
                RigidBody::Dynamic,
                Transform::from_translation(at),
                Collider::cuboid(size.x, size.y, size.z),
                ColliderDensity(DENSITY),
                crate::construction::breakage::piece_layers(),
                LinearVelocity(velocity),
            )))
            .id()
        })
        .collect();
    let mut settled = [Vec::new(), Vec::new()];
    settled[side.index()] = (patches.iter())
        .map(|&(at, z, load)| LoosePatch {
            body: boxes[at],
            z,
            load,
        })
        .collect();
    app.insert_resource(LooseLoads::fixture(tank, settled));
    let took = |points: &[(f32, f32)]| points.iter().map(|(_, impulse)| impulse).sum::<f32>();
    let mut most = Vec::new();
    for _ in 0..4 {
        app.update();
        let world = app.world();
        let run = |collider| world.get::<RunFace>(collider).is_some();
        let points: Vec<(f32, f32)> = (world.resource::<ContactTransfers>().solver_groups())
            .flatten()
            .filter(|point| {
                (run(point.reference_collider) && boxes.contains(&point.other))
                    || (run(point.other_collider) && boxes.contains(&point.reference))
            })
            .map(|point| (point.point.z, point.impulse.dot(point.normal).abs()))
            .collect();
        if took(&points) > took(&most) {
            most = points;
        }
    }
    most
}

/// The run's lowest height in the hull's frame (m).
fn run_bottom(shapes: &TrackColliders, side: Side) -> f32 {
    (points(shapes.runs.get(side).collider()).iter())
        .map(|p| p.y)
        .fold(f32::INFINITY, f32::min)
}

/// Loose pieces under one station return its load on them once, whatever they are cut into
/// (`run_face::bound`): driven up into the right run under one sprung link, they take back between
/// them, over a step, the support's load on them and no more, as one piece or as the same piece cut
/// in two across the shoe; a piece driven against the shoe's edge meets the edge's rigid row, in no
/// clamp. Fails if a body's clamp holds more than its own load (the halves take back twice it), if
/// the run's rows go unclamped, or if a row across the link joins the clamp. Fixture: one link
/// along the run's bottom, a load a quarter of what stops the whole piece in a step, the pieces and
/// their speed.
#[test]
fn loose_pieces_under_one_station_return_its_load_once() {
    let (geom, shapes, clearance) = rig();
    let side = Side::Right;
    let [(inner, _), (centre, _), (outer, _)] = geom.grip_columns(side);
    let size = Vec3::new((outer - inner).abs() / 2.0, clearance / 4.0, 0.4);
    let speed = 1.0;
    let held = DENSITY * size.element_product() * speed / 4.0;
    let load = held / crate::sim_tick::SIM_STEP.dt();
    let half = Vec3::new(size.x / 2.0 - GAP, size.y, size.z);
    let bottom = geom.hull_rest_y + run_bottom(&shapes, side);
    let under = |x: f32, size: Vec3| {
        let at = Vec3::new(x, bottom - size.y / 2.0 - GAP, 0.0);
        (at, size, Vec3::Y * speed)
    };
    let beside = Vec3::new(
        outer + side.sign() * (size.x / 2.0 + GAP),
        clearance / 2.0,
        0.0,
    );
    for (layout, boxes, patches, clamped) in [
        (
            "whole",
            vec![under(centre, size)],
            vec![(0, 0.0, load)],
            true,
        ),
        (
            "cut across the shoe",
            vec![
                under(centre - size.x / 4.0, half),
                under(centre + size.x / 4.0, half),
            ],
            vec![(0, 0.0, load / 2.0), (1, 0.0, load / 2.0)],
            true,
        ),
        (
            "against the edge",
            vec![(beside, size, Vec3::X * -side.sign() * speed)],
            vec![(0, 0.0, load)],
            false,
        ),
    ] {
        let took: f32 = (run_takes_back(&[[-10.0, 10.0]], &boxes, &patches).iter())
            .map(|(_, impulse)| impulse)
            .sum();
        println!("MEASURED {layout}: the run takes back {took} N s in a step, load {held} N s");
        if clamped {
            // Resolution: the clamp is dealt among the rows each substep and summed back here in
            // f32, a rounding far under 1e-3 of it; each failure misses by the load or more (a
            // clamp a body takes back twice it, an unclamped run the piece's momentum, four).
            assert!(
                (took - held).abs() <= 1e-3 * held,
                "{layout}: the run takes back {took} N s in a step against a load of {held}"
            );
        } else {
            assert!(
                took > 2.0 * held,
                "{layout}: the edge's row takes back {took} N s, clamped at {held}"
            );
        }
    }
}

/// A body spanning several links returns the support's whole load on it, though it has contact
/// points under only some of them (`run_face::clamps`): a tank stands on loose rubble at its own
/// height because of it. A box's points lie at its corners, so the links between its ends bear on
/// it over no point; driven up into the run it still takes back, in a step, the sum of every link's
/// load. Mutant: a clamp that holds only its own station's load, which returns the end links' two
/// fifths. Fixture: five links along the box, each bearing a fifth of a load that is a quarter of
/// what stops the box in a step.
#[test]
fn a_body_spanning_several_links_returns_the_whole_load_on_it() {
    let (geom, shapes, clearance) = rig();
    let side = Side::Right;
    let [(inner, _), (centre, _), (outer, _)] = geom.grip_columns(side);
    let size = Vec3::new((outer - inner).abs() / 2.0, clearance / 4.0, 1.0);
    let speed = 1.0;
    let held = DENSITY * size.element_product() * speed / 4.0;
    let bottom = geom.hull_rest_y + run_bottom(&shapes, side);
    let at = Vec3::new(centre, bottom - size.y / 2.0 - GAP, 0.0);
    let pitch = size.z / 5.0;
    let links: Vec<[f32; 2]> = (0..5)
        .map(|link| -size.z / 2.0 + link as f32 * pitch)
        .map(|from| [from, from + pitch])
        .collect();
    let load = held / crate::sim_tick::SIM_STEP.dt() / 5.0;
    let patches: Vec<_> = (links.iter())
        .map(|[from, to]| (0, (from + to) / 2.0, load))
        .collect();
    let points = run_takes_back(&links, &[(at, size, Vec3::Y * speed)], &patches);
    let met = (links.iter())
        .filter(|[from, to]| points.iter().any(|(z, _)| (from..to).contains(&z)))
        .count();
    assert!(
        met < links.len(),
        "fixture: some link bears on the box over no point: {points:?}"
    );
    let took: f32 = points.iter().map(|(_, impulse)| impulse).sum();
    println!("MEASURED {met} of 5 links over a point: takes back {took} N s, load {held} N s");
    // Resolution: as `loose_pieces_under_one_station_return_its_load_once`.
    assert!(
        (took - held).abs() <= 1e-3 * held,
        "the run takes back {took} N s in a step against a load of {held}"
    );
}
