//! The Garage's plugin in an app with no renderer, beside the player's camera and the plugins that
//! draw a tank.

use std::time::Instant;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::ui::DefaultUiCamera;
use bevy::window::PrimaryWindow;

use super::eye::Eye;
use super::room::{self, Stand};
use super::stand::OnStand;
use super::{Garage, Step};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::headless_test::{BOOT_DEADLINE, BOOT_LEASE, finish_plugins, headless_shell};
use crate::kind::{Kind, Look, Looks};
use crate::track::link_view::{BeltFrames, ShoeBelt};

fn garage_app() -> App {
    let mut app = headless_shell();
    let manifest = crate::map::tests::construction_fixture_manifest();
    let ground = vec![0.0; 81]; // Fixture: 9 by 9 samples.
    let grid = crate::terrain_grid::HeightGrid::new(ground.into(), 9, manifest.extent);
    let lineup = Lineup::of_every_shipped_kind();
    app.insert_resource(manifest)
        .insert_resource(grid)
        .insert_resource(Garage::of(lineup.deal(0).share()))
        .add_plugins((
            crate::offline_physics().disable::<avian3d::prelude::PhysicsInterpolationPlugin>(),
            crate::SimPlugin,
            crate::flow::plugin,
            crate::render_policy::plugin,
            crate::view::plugin,
            crate::geometry_lod::plugin,
            crate::tank_surface::plugin,
            crate::track::view_plugin,
            crate::vfx::plugin,
            crate::kind::look::plugin,
            super::plugin,
        ))
        .insert_resource(lineup)
        .add_systems(Startup, crate::camera::spawn_camera);
    let window = Window {
        visible: false,
        ..default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    finish_plugins(&mut app);
    app
}

/// Exactly one camera draws the window on every screen, and the UI is laid out for it: the Garage's
/// eye in the start screen, the player's view on the rest. The player relies on it: with both lit a
/// Battle pays for a room nobody sees, with neither the window is black, and a UI laid out for the
/// dark one is not drawn. Mutant: a hand-over missing on the way in or out.
#[test]
fn one_camera_draws_each_screen_and_the_ui_is_laid_out_for_it() {
    let _lease = BOOT_LEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut app = garage_app();
    app.update();
    for flow in [
        Flow::Boot,
        Flow::Lobby,
        Flow::Joining,
        Flow::InMatch,
        Flow::Lobby,
        Flow::InMatch,
    ] {
        app.world_mut().resource_mut::<NextState<Flow>>().set(flow);
        app.update();
        let garage = match flow {
            Flow::Lobby => true,
            Flow::Boot | Flow::Joining | Flow::InMatch => false,
        };
        let world = app.world_mut();
        let lit: Vec<(Entity, bool)> = world
            .query::<(Entity, &Camera, Has<Eye>)>()
            .iter(world)
            .filter(|(_, camera, _)| camera.is_active)
            .map(|(view, _, is_eye)| (view, is_eye))
            .collect();
        let [(view, is_eye)] = lit[..] else {
            panic!("{flow:?}: {} cameras draw", lit.len());
        };
        assert_eq!(is_eye, garage, "{flow:?}: the other camera draws");
        let laid_out = world
            .run_system_once(|camera: DefaultUiCamera| camera.get())
            .expect("the parameter asks for nothing an app may lack");
        assert_eq!(laid_out, Some(view), "{flow:?}: the UI's camera");
    }
}

/// Every tank a player can pick stands on the Garage's floor, belts and all, and what is drawn of it
/// stays in the room its stand has: the walk's eye and the furniture keep clear of that room and no
/// more. A swap puts the next one there within its frame, so no frame shows the stand empty. Mutant:
/// a tank set down by its hull's origin, turned from the doorway, or hung with no belts.
#[test]
fn every_tank_stands_on_its_belts_in_the_room_the_stand_has() {
    /// A believable error: a shoe this far off the floor, metres, still reads as standing on it.
    const ON_THE_FLOOR: f32 = 0.01;

    let _lease = BOOT_LEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut app = garage_app();
    let started = Instant::now();
    app.update();
    while !app.world().resource::<Looks>().all_made() {
        assert!(
            started.elapsed() < BOOT_DEADLINE,
            "a tank's view glb has not landed"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
        app.update();
    }
    app.world_mut()
        .resource_mut::<NextState<Flow>>()
        .set(Flow::Lobby);

    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for kind in &kinds {
        app.update();
        let world = app.world_mut();
        let mut standing = world.query_filtered::<(Entity, &Kind), With<OnStand>>();
        let (tank, stood) = (standing.single(world)).expect("one tank stands in the Garage");
        assert_eq!(stood.id(), kind.id(), "the picked tank stands");
        let stand = &room::get().stand;
        let parts = drawn(world, tank, kind);
        assert!(!parts.is_empty(), "{}: nothing of it is drawn", kind.id());
        for (point, on_gun) in parts {
            if let Some(past) = past(stand, point, on_gun) {
                panic!("{}: {point} lies past the stand's {past}", kind.id());
            }
        }
        let soles = soles(world, tank);
        assert_eq!(soles.len(), 2, "{}: a belt a side", kind.id());
        for sole in soles {
            assert!(
                sole.abs() <= ON_THE_FLOOR,
                "{}: a belt's lowest shoe is {sole} m off the floor",
                kind.id()
            );
        }
        app.world_mut()
            .resource_scope(|world, mut garage: Mut<Garage>| {
                garage.step(Step::Next, world.resource::<Lineup>());
            });
    }
}

/// `node`, and all it hangs from.
fn lineage(world: &World, node: Entity) -> impl Iterator<Item = Entity> {
    std::iter::successors(Some(node), |&node| {
        world.get::<ChildOf>(node).map(ChildOf::parent)
    })
}

fn points(world: &World, mesh: &Handle<Mesh>) -> Vec<Vec3> {
    let mesh = (world.resource::<Assets<Mesh>>().get(mesh)).expect("a landed mesh");
    let places = (mesh.attribute(Mesh::ATTRIBUTE_POSITION))
        .and_then(|places| places.as_float3())
        .expect("a drawn mesh has positions");
    places.iter().map(|&place| place.into()).collect()
}

/// Every point of `tank` the player can see, its belts aside, in the world, and whether it turns
/// with the gun.
fn drawn(world: &mut World, tank: Entity, kind: &Kind) -> Vec<(Vec3, bool)> {
    let gun = kind.sheet().gunner_aim().map(|(_, pitch)| pitch);
    let mut meshes =
        world.query_filtered::<(Entity, &Mesh3d, &GlobalTransform, &InheritedVisibility), Without<ShoeBelt>>();
    let mut drawn = Vec::new();
    for (node, mesh, at, visible) in meshes.iter(world) {
        if !visible.get() || !lineage(world, node).any(|node| node == tank) {
            continue;
        }
        let on_gun = lineage(world, node)
            .filter_map(|node| world.get::<Name>(node))
            .any(|name| Some(name.as_str()) == gun);
        let points = points(world, &mesh.0).into_iter();
        drawn.extend(points.map(|point| (at.transform_point(point), on_gun)));
    }
    drawn
}

/// The field of `stand` a point of the tank lies past.
fn past(stand: &Stand, point: Vec3, on_gun: bool) -> Option<&'static str> {
    let nose = Quat::from_rotation_y(stand.faces.0.to_radians()) * Vec3::NEG_Z;
    let out = point - stand.centre.0.0;
    let (ahead, reach) = if on_gun {
        ("gun", stand.gun.0)
    } else {
        ("ahead", stand.ahead.0)
    };
    [
        (
            "half_width",
            out.dot(nose.cross(Vec3::Y)).abs(),
            stand.half_width.0,
        ),
        (ahead, out.dot(nose), reach),
        ("astern", -out.dot(nose), stand.astern.0),
        ("height", point.y, stand.height.0),
    ]
    .into_iter()
    .find_map(|(field, reached, room)| (reached > room).then_some(field))
}

/// How high the lowest shoe of each of `tank`'s belts lies, metres.
fn soles(world: &mut World, tank: Entity) -> Vec<f32> {
    let look = world
        .get::<Look>(tank)
        .expect("a landed tank has its look")
        .share();
    let mut belts = world.query::<(&ShoeBelt, &BeltFrames, &GlobalTransform, &ChildOf)>();
    (belts.iter(world))
        .filter(|(.., hung)| hung.parent() == tank)
        .map(|(belt, frames, at, _)| {
            let shoe = points(world, look.shoe().shoe_mesh(belt.side()));
            (0..frames.count())
                .flat_map(|link| {
                    let pose = at.affine() * frames.pose(link);
                    shoe.iter()
                        .map(move |&point| pose.transform_point3(point).y)
                })
                .fold(f32::INFINITY, f32::min)
        })
        .collect()
}
