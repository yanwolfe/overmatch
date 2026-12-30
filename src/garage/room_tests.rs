//! The Garage's plugin in an app with no renderer, beside the player's camera and the plugins that
//! draw a tank.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::MutexGuard;
use std::time::Instant;

use avian3d::collision::collider::contact_query::intersection_test;
use avian3d::prelude::Collider;
use bevy::camera::{Hdr, NormalizedRenderTarget, RenderTarget};
use bevy::core_pipeline::prepass::{
    DeferredPrepass, DepthPrepass, MotionVectorPrepass, NormalPrepass,
};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::RunSystemOnce;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::touch::TouchPhase;
use bevy::light::ShadowFilteringMethod;
use bevy::math::Affine3A;
use bevy::mesh::MeshTag;
use bevy::pbr::{DistanceFog, ScreenSpaceAmbientOcclusion};
use bevy::picking::pointer::{Location, PointerAction, PointerId, PointerInput};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::DefaultUiCamera;
use bevy::window::{ExitSystems, PrimaryWindow, WindowCloseRequested, exit_on_all_closed};

use super::building::{Building, Side};
use super::eye::{Eye, EyeCamera};
use super::room::{self, Room, in_file};
use super::shade::{Shade, ShadeMaterial};
use super::stand::{Belts, OnStand};
use super::yard::{RainMaterial, YardMaterial};
use super::{Choice, Garage, REST, Step};
use crate::bake::MeshGeometry;
use crate::ballistics::box_classes::BoxClasses;
use crate::battle_mode::Lineup;
use crate::checked::Span;
use crate::contact_shade::{self, TurretNode};
use crate::flow::Flow;
use crate::headless_test::warm_up::{name, paints, shown, under, warm};
use crate::headless_test::{BOOT_DEADLINE, BOOT_LEASE, finish_plugins, headless_shell};
use crate::kind::words::Layer;
use crate::kind::{Kind, Look, Looks, folder_file};
use crate::settings::{BloomLevel, MsaaLevel, ScratchDir, Settings};
use crate::spec::VolumeSpec;
use crate::tank_slot::{self, Slot};
use crate::tank_surface::TankSurfaceMaterial;
use crate::tank_viewer::{Carried, Glass, Says, View, is_bare, is_met};
use crate::track::belt_draw::{BeltMaterial, BeltMeshes};
use crate::track::gear_phase::fold;
use crate::track::link_view::{BeltFrames, ShoeBelt};
use crate::view::PlayerView;
use crate::warm_up::{self, Rig};

fn lease() -> MutexGuard<'static, ()> {
    BOOT_LEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn garage_app() -> App {
    let mut app = headless_shell();
    let manifest = crate::map::tests::construction_fixture_manifest();
    let ground = vec![0.0; 81]; // Fixture: 9 by 9 samples.
    let grid = crate::terrain_grid::HeightGrid::new(ground.into(), 9, manifest.extent);
    let lineup = Lineup::of_every_shipped_kind();
    app.insert_resource(manifest)
        .insert_resource(grid)
        .insert_resource(Garage::of(lineup.deal(0).share()))
        .init_resource::<Settings>()
        .add_plugins((
            crate::offline_physics().disable::<avian3d::prelude::PhysicsInterpolationPlugin>(),
            crate::SimPlugin,
            crate::damage_cam::delivery::offline_clock,
            crate::flow::plugin,
            (crate::render_policy::plugin, crate::sky::plugin),
            crate::view::plugin,
            crate::geometry_lod::plugin,
            crate::track::view_plugin,
            crate::vfx::plugin,
            crate::kind::look::plugin,
            warm_up::glbs::plugin,
            crate::ui_font::plugin,
            crate::tank_viewer::damage_model,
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

/// Update until every tank of the lineup has its look and the room's file is read, and ask for the
/// start screen.
fn open_garage(app: &mut App) {
    let started = Instant::now();
    app.update();
    while !(app.world().resource::<Looks>().all_made()
        && app.world().contains_resource::<Building>())
    {
        assert!(
            started.elapsed() < BOOT_DEADLINE,
            "a tank's view glb or the room's has not landed"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
        app.update();
    }
    (app.world_mut().resource_mut::<NextState<Flow>>()).set(Flow::Lobby);
}

/// `app`, once for each kind of the lineup, in the frame its swap lands.
fn for_each_tank(app: &mut App, mut check: impl FnMut(&mut World, Entity, &Kind)) {
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for kind in &kinds {
        app.world_mut().resource_mut::<Garage>().pick(kind);
        app.update();
        let world = app.world_mut();
        let mut standing = world.query_filtered::<(Entity, &Kind), With<OnStand>>();
        let (tank, stood) = (standing.single(world)).expect("one tank stands in the Garage");
        assert_eq!(stood.id(), kind.id(), "the picked tank stands");
        check(world, tank, kind);
    }
}

fn single<F: bevy::ecs::query::QueryFilter>(world: &mut World) -> Entity {
    (world.query_filtered::<Entity, F>().single(world)).expect("the app has exactly one")
}

/// Exactly one camera draws the window on every screen, and the UI is laid out for it: the Garage's
/// eye in the start screen, the player's view on the rest. The player relies on it: with both lit a
/// Battle pays for a room nobody sees, with neither the window is black, and a UI laid out for the
/// dark one is not drawn. The eye lives no longer than the screen: a dark camera keeps the textures of
/// its last frame. Mutants: a hand-over missing on the way in or out, an eye that outlives the Lobby.
#[test]
fn one_camera_draws_each_screen_and_the_ui_is_laid_out_for_it() {
    let _lease = lease();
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
            .query::<(Entity, &Camera, Has<EyeCamera>)>()
            .iter(world)
            .filter(|(_, camera, _)| camera.is_active)
            .map(|(view, _, is_eye)| (view, is_eye))
            .collect();
        let [(view, is_eye)] = lit[..] else {
            panic!("{flow:?}: {} cameras draw", lit.len());
        };
        assert_eq!(is_eye, garage, "{flow:?}: the other camera draws");
        let eyes = world.query::<&EyeCamera>().iter(world).count();
        assert_eq!(eyes, usize::from(garage), "{flow:?}: the Garage's cameras");
        let laid_out = world
            .run_system_once(|camera: DefaultUiCamera| camera.get())
            .expect("the parameter asks for nothing an app may lack");
        assert_eq!(laid_out, Some(view), "{flow:?}: the UI's camera");
    }
}

/// What the player chose is in their file once the hand rests, and when they leave the screen or
/// close the window before that. Kept in memory alone, it would be gone at the next start; written
/// at each step, a held button would hold up every frame it counts in.
#[test]
fn a_choice_is_kept_when_the_hand_rests_and_when_the_player_leaves() {
    let _lease = lease();
    let scratch = ScratchDir::new("garage-kept");
    let file = scratch.dir.join(super::FILE);
    let mut app = garage_app();
    let garage = Garage::kept(Some(file.clone()), app.world().resource::<Lineup>());
    app.insert_resource(garage)
        .insert_resource(TimeUpdateStrategy::ManualDuration(REST))
        .add_systems(Last, exit_on_all_closed.in_set(ExitSystems));
    app.update();
    let enter = |app: &mut App, flow| {
        app.world_mut().resource_mut::<NextState<Flow>>().set(flow);
        app.update();
    };
    let fewer = |app: &mut App| {
        let mut garage = app.world_mut().resource_mut::<Garage>();
        let loaded = garage.shells().counts()[0];
        garage.load_shells(0, loaded - 1);
    };
    let kept = |app: &App| {
        let next_start = Garage::kept(Some(file.clone()), app.world().resource::<Lineup>());
        next_start.shells() == app.world().resource::<Garage>().shells()
    };
    enter(&mut app, Flow::Lobby);
    fewer(&mut app);
    app.update();
    assert!(!kept(&app), "one write for a held button, at its end");
    app.update();
    assert!(kept(&app));

    fewer(&mut app);
    enter(&mut app, Flow::Joining);
    assert!(kept(&app));

    enter(&mut app, Flow::Lobby);
    let window = single::<With<PrimaryWindow>>(app.world_mut());
    (app.world_mut()).write_message(WindowCloseRequested { window });
    app.update();
    fewer(&mut app);
    app.update();
    assert!(
        app.should_exit().is_some(),
        "the window closes in this frame"
    );
    assert!(kept(&app));
}

/// The eye opens with the player's settings, those they changed in the match before it too: they see
/// the picture they chose from its first frame. Mutant: an eye spawned with the shipped rows, which
/// `apply_settings`, waiting for a change, would leave it.
#[test]
fn the_eye_opens_with_the_settings_changed_in_a_match() {
    let _lease = lease();
    let mut app = garage_app();
    app.update();
    for (msaa, bloom) in [
        (MsaaLevel::X2, BloomLevel::Low),
        (MsaaLevel::X4, BloomLevel::Normal),
    ] {
        for flow in [Flow::InMatch, Flow::Lobby] {
            let world = app.world_mut();
            let mut settings = world.resource_mut::<Settings>();
            (settings.msaa, settings.bloom) = (msaa, bloom);
            world.resource_mut::<NextState<Flow>>().set(flow);
            app.update();
        }
        let world = app.world_mut();
        let eye = single::<With<EyeCamera>>(world);
        assert_eq!(world.get::<Msaa>(eye), Some(&msaa.to_msaa()));
        let drawn = world.get::<Bloom>(eye).expect("the eye blooms");
        assert_eq!(drawn.max_mip_dimension, bloom.max_mip_dimension());
    }
}

/// THE GARAGE DRAWS NOTHING THE WARM-UP LACKS: every mesh its eye sees, with each tank of the lineup
/// on the stand, whole, in its plates and cut open, has its pipelines among the specimens, and the
/// eye's own share of a pipeline's key is the player's view's, which the specimens are drawn in. The
/// player relies on it: a pipeline that is not there is a freeze, or a missing floor or tank, as the
/// start screen opens. Mutants: a part of the room or a cut mesh with no specimen, an eye that is no
/// `camera::window_view`, one with no light of a sky, one whose light is made as the screen opens,
/// which its first frame is drawn without, one with a last pass that no camera of the rig has, or a
/// camera of the rig that Bevy skips.
#[test]
fn the_garage_draws_nothing_the_warm_up_lacks() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let loaded: HashSet<_> = app.world().resource::<Assets<Image>>().ids().collect();
    app.world_mut().spawn(Rig::fixture());
    let mut drawn = Vec::new();
    let mut check = |world: &mut World, _: Entity, kind: &Kind| {
        let view = single::<With<PlayerView>>(world);
        let eye = single::<With<EyeCamera>>(world);
        assert_eq!(
            key(world, eye),
            key(world, view),
            "the eye's view, and the player's"
        );
        let mut cameras = world.query_filtered::<(Entity, &ChildOf), With<Camera3d>>();
        let mut rigs =
            (cameras.iter(world)).filter(|(_, of)| world.entity(of.parent()).contains::<Rig>());
        assert!(
            rigs.any(
                |(camera, _)| last_pass(world, camera) == last_pass(world, eye)
                    && !skipped(world, camera)
            ),
            "no camera of the rig ends in the eye's {:?}",
            last_pass(world, eye)
        );
        let light = (world.get::<EnvironmentMapLight>(eye))
            .expect("no rig stands before the player's view has the sky's (`sky::settled`)");
        for map in [&light.diffuse_map, &light.specular_map] {
            assert!(loaded.contains(&map.id()), "made as the screen opens");
        }
        let warm = warm(world, view);
        for (mesh, asked) in shown(world, eye) {
            if !asked.seen {
                continue; // The battlefield's.
            }
            assert!(
                warm.iter().any(|specimen| specimen.covers(&asked)),
                "{}: no specimen has {:?}: {asked:#?}",
                kind.id(),
                name(world, mesh)
            );
            drawn.push(asked.pipeline.material);
        }
    };
    for_each_tank(&mut app, &mut check);
    // Opened, then cut, and with one thing in each of its kinds of mesh at the mouse in turn.
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for (kind, cut) in kinds.iter().flat_map(|kind| [(kind, false), (kind, true)]) {
        if cut {
            crate::tank_viewer::cut_to(app.world_mut(), THIRD);
        } else {
            open_up(&mut app, kind);
        }
        settle_cut(&mut app);
        let world = app.world_mut();
        let (tank, eye) = (
            single::<With<OnStand>>(world),
            single::<With<EyeCamera>>(world),
        );
        let mut kinds_of_mesh = HashSet::new();
        let mut meshes = shown(world, eye);
        meshes.retain(|(_, asked)| asked.seen && kinds_of_mesh.insert(asked.clone()));
        let mut lit = 0;
        for (mesh, _) in meshes {
            if !crate::tank_viewer::point_at(app.world_mut(), mesh) {
                continue;
            }
            app.update();
            let world = app.world_mut();
            // It is lit by a mesh hung on it. How many show in all says nothing: the thing at the mouse as the
            // last year went stays lit in this one until the first is pointed at.
            let now = shown(world, eye);
            let on_it = |one: Entity| {
                world
                    .get::<ChildOf>(one)
                    .is_some_and(|of| of.parent() == mesh)
            };
            assert!(
                now.iter().any(|&(one, _)| on_it(one)),
                "{}: {:?} does not light up",
                kind.id(),
                name(world, mesh)
            );
            check(world, tank, kind);
            lit += 1;
        }
        assert!(lit > 1, "{}: {lit} of its things lit up", kind.id());
    }
    let last = kinds.last().expect("the lineup has tanks");
    for view in [View::Armour, View::Damage] {
        *app.world_mut().resource_mut::<View>() = view;
        crate::tank_viewer::cut_to(app.world_mut(), 0.0);
        for_each_tank(&mut app, &mut check);
        crate::tank_viewer::cut_to(app.world_mut(), THIRD);
        app.update();
        let tank = single::<With<OnStand>>(app.world_mut());
        check(app.world_mut(), tank, last);
    }
    for material in [
        std::any::type_name::<StandardMaterial>(),
        std::any::type_name::<TankSurfaceMaterial>(),
        std::any::type_name::<BeltMaterial>(),
        std::any::type_name::<YardMaterial>(),
        std::any::type_name::<RainMaterial>(),
        std::any::type_name::<ShadeMaterial>(),
        std::any::type_name::<Glass>(),
    ] {
        assert!(drawn.contains(&material), "the Garage drew no {material}");
    }
}

/// What `view` puts into the key of every pipeline it draws with, as Bevy reads it
/// (`bevy_pbr::check_views_need_specialization`), its environment light apart.
fn key(world: &World, view: Entity) -> impl PartialEq + std::fmt::Debug + use<> {
    let view = world.entity(view);
    (
        view.get::<Msaa>().copied(),
        view.get::<ShadowFilteringMethod>().copied(),
        matches!(view.get::<Projection>(), Some(Projection::Perspective(_))),
        [
            view.contains::<Hdr>(),
            view.contains::<DepthPrepass>(),
            view.contains::<NormalPrepass>(),
            view.contains::<MotionVectorPrepass>(),
            view.contains::<DeferredPrepass>(),
            view.contains::<DistanceFog>(),
            view.contains::<ScreenSpaceAmbientOcclusion>(),
        ],
    )
}

/// What `view` puts into the choice of its last pass, as Bevy reads it
/// (`bevy_core_pipeline::tonemapping::prepare_view_tonemapping_pipelines`).
fn last_pass(world: &World, view: Entity) -> impl PartialEq + std::fmt::Debug + use<> {
    let view = world.entity(view);
    (
        view.get::<Tonemapping>().copied(),
        view.get::<ColorGrading>().cloned(),
        view.get::<DebandDither>().copied(),
        view.contains::<Hdr>(),
    )
}

/// Whether Bevy builds no last pass for `view`: it has nowhere to draw, and would clear
/// (`bevy_render::view::prepare_view_targets`).
fn skipped(world: &World, view: Entity) -> bool {
    let view = world.entity(view);
    let camera = view.get::<Camera>().expect("a view is a camera");
    matches!(view.get::<RenderTarget>(), Some(RenderTarget::None { .. }))
        && !matches!(camera.clear_color, ClearColorConfig::None)
}

/// Every tank a player can pick stands on the Garage's floor by the middle of its length, belts and
/// all, its nose the way the room's file says, and what is drawn of it stays in the room there is: the
/// furniture keeps clear of that and no more. A swap puts the next one there within
/// its frame, so no frame shows the stand empty. An aerial's rod alone may pass the height, through
/// nothing of the room. Mutants: a tank set down by its hull's origin, turned from the doorway, or hung
/// with no belts, an aerial that ends in a beam or the lamp.
#[test]
fn every_tank_stands_on_its_belts_in_the_room_the_stand_has() {
    /// A believable error: a shoe this far off the floor, metres, still reads as standing on it.
    const ON_THE_FLOOR: f32 = 0.01;
    /// A believable error: fittings drawn past the plates the middle is taken from move it by less,
    /// metres; a hull's origin lies farther off under any long gun.
    const OFF_THE_MIDDLE: f32 = 0.5;
    /// Fixture: a part no wider than this across the floor, metres, is an aerial's rod; one is
    /// 1 to 3 cm thick, and a hatch or a sight is far wider.
    const A_ROD: f32 = 0.05;

    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    app.update();
    let standing = solids(app.world_mut());
    for_each_tank(&mut app, |world, tank, kind| {
        let id = kind.id();
        let room = room::get();
        let nose = room.stand.turned() * Vec3::NEG_Z;
        let faces = (world.get::<GlobalTransform>(tank)).expect("a drawn tank has its place");
        assert!(
            faces.forward().dot(nose) > 0.999,
            "{id}: its nose points {:?}, not {nose}",
            faces.forward()
        );

        let (mut front, mut stern) = (f32::NEG_INFINITY, f32::INFINITY);
        for node in drawn(world, tank) {
            let on_gun = named(world, node).any(|name| Some(name) == gun(kind));
            let part: Vec<Vec3> = points(world, node).collect();
            let (low, high) = (part.iter())
                .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), &at| {
                    (low.min(at), high.max(at))
                });
            let size = high - low;
            let a_rod = size.xz().max_element() <= A_ROD;
            if a_rod {
                let rod = Collider::cuboid(size.x, size.y, size.z);
                for (name, solid) in &standing {
                    let (at, still) = (low.midpoint(high), Quat::IDENTITY);
                    let through = intersection_test(solid, Vec3::ZERO, still, &rod, at, still)
                        .expect("a box is tested against triangles");
                    assert!(
                        !through,
                        "{id}: a rod at {at}, {size} m, goes through {name}"
                    );
                }
            }
            for point in part {
                if let Some(past) = past(room, point, on_gun, a_rod) {
                    panic!("{id}: {point} lies past {past}");
                }
                let ahead = (point - room.over(0.0)).dot(nose);
                (front, stern) = (front.max(ahead), stern.min(ahead));
            }
        }
        let middle = (front + stern) / 2.0;
        assert!(
            middle.abs() <= OFF_THE_MIDDLE,
            "{id}: the middle of its length, {stern} to {front}, stands {middle} m off its place"
        );

        let soles = soles(world, tank);
        assert_eq!(soles.len(), 2, "{id}: a belt a side");
        for sole in soles {
            assert!(
                sole.abs() <= ON_THE_FLOOR,
                "{id}: a belt's lowest shoe is {sole} m off the floor"
            );
        }
    });
}

/// Every tank in the Garage is drawn as the player would see it stand in a battle, a step from their
/// eye: in its paint, with no stand-in shape over it, its belts of its own track's shoes at full
/// detail, their pins between the sprockets' teeth and a first shoe where the sheet puts one. The
/// levels of detail are chosen for the player's own camera, which may have been left anywhere.
/// Mutants: a stand-in left visible, a dress for tanks of the simulation alone, a belt not pinned to
/// its finest shoes, a sprocket left at its authored turn or a tooth away from the shoe it was cut for.
#[test]
fn every_tank_in_the_garage_is_painted_whole_and_in_full_detail() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let view = single::<With<PlayerView>>(app.world_mut());
    let mut left = (app.world_mut().get_mut::<Transform>(view)).expect("a camera has its place");
    left.translation = Vec3::splat(600.0); // Fixture: past every level's distance.
    let mut coarser = false;

    for_each_tank(&mut app, |world, tank, kind| {
        let id = kind.id();
        let nodes = drawn(world, tank);
        for &node in &nodes {
            let stands_in =
                named(world, node).find(|name| crate::tank::proxy_of(kind, name).is_some());
            assert_eq!(stands_in, None, "{id}: a stand-in is drawn");
        }
        let (paint, worn) = (kind.livery().paints()[0].coat, paints(world, &nodes));
        assert!(
            !worn.is_empty() && worn.iter().all(|&worn| worn == paint),
            "{id}: its painted surfaces wear its own livery's first paint"
        );

        let look = world.get::<Look>(tank).expect("a landed tank has its look");
        let look = look.share();
        let shoes = look.shoes();
        coarser |= shoes.rungs() > 1;
        let mut belts = world.query::<(&ShoeBelt, &BeltFrames, &Mesh3d, &ChildOf)>();
        let world = &*world;
        let meshes = world.resource::<BeltMeshes>();
        for (belt, frames, mesh, _) in
            (belts.iter(world)).filter(|(.., hung)| hung.parent() == tank)
        {
            let side = belt.side();
            let finest = meshes.rung(frames.count(), 0, side, shoes);
            assert_eq!(Some(&mesh.0), finest, "{id}: its {side:?} belt's shoes");

            // As `track::wrap` holds it of a tank that drives. Resolution: a millimetre of rounding;
            // farther off, the belt's straight run has left the teeth.
            let gear = kind.running_gear().geometry();
            let tooth = TAU / gear.teeth as f32;
            let (hub, radius) = gear.rest.get(side).sprocket();
            let riding = radius + 1e-3;
            let first = first_shoe(world, tank, kind, side);
            let mut seated = 0;
            for link in 0..frames.count() {
                let arm = frames.span(link).joints()[0] - hub;
                if arm.length() > riding {
                    continue;
                }
                seated += 1;
                // A tip stands whole teeth from there, and each tooth on lies one link on.
                let teeth = fold(first - arm.to_angle(), TAU) / tooth;
                let off = (teeth - teeth.round()).abs();
                assert!(
                    off > 0.25,
                    "{id}: a pin of its {side:?} belt sits {off} of a tooth from a tip"
                );
                let count = frames.count() as i32;
                let under = (link as i32 + teeth.floor() as i32).rem_euclid(count);
                assert_eq!(
                    shoes.worn_by(under as usize),
                    0,
                    "{id}: link {under} of its {side:?} belt lies where the sheet puts a first shoe"
                );
            }
            assert!(
                seated > 0,
                "{id}: no pin of its {side:?} belt rides the sprocket"
            );
        }
    });
    assert!(
        coarser,
        "every shipped shoe has one level, so no belt was held to its finest"
    );
}

/// The patch under every tank lies flat on the floor, face up, under all of its belts and past them, and
/// asks for that tank's own shade: the player sees the tank stand there, not hover. Mutants: a patch
/// turned face down, one at the hull's origin or as large as another tank's, one tagged with no slot, a
/// turret not found as its scene lands, without which no part of the tank has a shade.
#[test]
fn the_shade_lies_on_the_floor_under_every_tank_s_belts() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    for_each_tank(&mut app, |world, tank, kind| {
        let id = kind.id();
        let shade = single::<With<Shade>>(world);
        let pose = |entity| world.get::<GlobalTransform>(entity).unwrap().affine();
        let gear = kind.running_gear().geometry();
        let belts = Belts::round(gear);
        let half = belts.half_width;
        for (x, z) in [
            (-half, -belts.nose),
            (half, -belts.nose),
            (-half, belts.stern),
            (half, belts.stern),
        ] {
            let foot = pose(tank).transform_point3(Vec3::new(x, -gear.hull_rest_y, z));
            let under = pose(shade).inverse().transform_point3(foot);
            // The mesh is a square metre about its middle, unscaled in height.
            assert!(
                under.xz().abs().max_element() < 0.5,
                "{id}: {foot} is off it"
            );
            let off = -under.y;
            // Above the floor, or depth would hide it, and by less than the nearest eye sees.
            assert!(off > 0.0 && off < 0.01, "{id}: {off} m off the floor");
        }
        assert!(pose(shade).transform_vector3(Vec3::Y).y > 0.99, "{id}");
        let slot = world.get::<Slot>(tank).expect("it is shown").index();
        let tag = world.get::<MeshTag>(shade).expect("it names its tank");
        assert_eq!(tank_slot::slot_of(tag), slot, "{id}");
        let mut turrets = world.query::<(&TurretNode, &Name)>();
        let named: Vec<&str> = (turrets.iter(world))
            .filter(|(turret, _)| turret.tank == tank)
            .map(|(_, name)| name.as_str())
            .collect();
        let turret = kind.sheet().turret.node.as_str();
        assert_eq!(named, [turret], "{id}: the shade's table lists it by this");
    });
}

/// The paint a player steps to is on the tank before them in that frame, on all of it: the arrow has
/// no other answer. Mutant: a pick that only the next tank set down wears.
#[test]
fn the_tank_on_the_stand_is_repainted_as_the_player_steps_through_its_paints() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let lineup = app.world().resource::<Lineup>();
    let kind = (lineup.kinds())
        .find(|kind| kind.livery().paints().len() > 1)
        .expect("the fixture needs a tank of two paints")
        .share();
    app.world_mut().resource_mut::<Garage>().pick(&kind);
    app.update();
    let before = single::<With<OnStand>>(app.world_mut());
    for paint in kind.livery().paints().iter().cycle().skip(1).take(2) {
        app.world_mut()
            .resource_scope(|world, lineup: Mut<Lineup>| {
                let mut garage = world.resource_mut::<Garage>();
                garage.step(Choice::Paint, Step::Next, &lineup);
            });
        app.update();
        let world = app.world_mut();
        let tank = single::<With<OnStand>>(world);
        assert_eq!(tank, before, "it stays where it stands");
        let worn = paints(world, &drawn(world, tank));
        assert!(!worn.is_empty() && worn.iter().all(|&worn| worn == paint.coat));
    }
}

/// The hand takes hold of the tank by the bare room, the player's only way to see it from another side: drawn
/// right, the eye goes to its own left round the point it looks at, as far as the file says; drawn up it
/// comes down as far as the floor and no farther; the wheel brings it nearer and off again between the
/// file's ends; the right button, and Shift, move the tank along with the hand, no farther than its own ends,
/// which are another tank's once that one is picked; RESET VIEW puts it all back. What begins on a panel is
/// the panel's. Mutants: a flipped sign, a missing clamp, a picture that slides under the hand at another
/// speed, a hand that asks not where it began, a point held to the tank before, a button that does nothing.
#[test]
fn the_hand_turns_the_tank_draws_it_near_and_moves_it_along() {
    /// Resolution: metres of rounding.
    const ROUNDING: f32 = 1e-3;
    /// A believable error, metres: what hangs on a tank past its armour and its belts.
    const HUNG: f32 = 0.4;

    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    app.update();
    let room = room::get();
    let (look, view) = (&room.eye, room.view());
    let world = app.world_mut();
    let fonts = world.resource::<crate::ui_font::UiFonts>().clone();
    (world.commands().spawn(Node::default()))
        .with_children(|screen| crate::tank_viewer::views(screen, &fonts));
    world.flush();
    let bare = world.spawn(super::BareRoom).id();
    let panel = world.spawn(ChildOf(bare)).id();
    let window = single::<With<PrimaryWindow>>(world);
    let height = world.get::<Window>(window).expect("a window").height();
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        },
    );
    let pose = |world: &World| world.resource::<Eye>().pose();
    // By shares of the window's height.
    let draw = |world: &mut World, entity: Entity, button: PointerButton, share: Vec2| {
        let from = pose(world);
        world.trigger(PointerDrag {
            entity,
            pointer: pointer.clone(),
            button,
            distance: share * height,
            delta: share * height,
        });
        (from, pose(world))
    };
    let turn = |world: &mut World, share: Vec2| draw(world, bare, PointerButton::Primary, share);
    let spin = |world: &mut World, entity: Entity, notches: f32| {
        let hit = bevy::picking::backend::HitData::new(bare, 0.0, None, None);
        for _ in 0..notches.abs() as u32 {
            world.trigger(PointerScroll {
                entity,
                pointer: pointer.clone(),
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: notches.signum(),
                hit: hit.clone(),
                phase: TouchPhase::Moved,
            });
        }
        pose(world)
    };
    let point = view.looks_at.0.0;

    let opening = pose(world);
    let share = 0.01; // Fixture: a small part of a turn.
    let (from, to) = turn(world, Vec2::X * share);
    let moved = to.translation - from.translation;
    assert!(
        moved.dot(*from.left()) > 0.0,
        "the tank turns against the hand"
    );
    let level = |eye: Transform| (eye.translation - point).with_y(0.0);
    let asked = (look.turn.0.0.x * share).to_radians();
    let round = level(from).angle_between(level(to));
    assert!((round - asked).abs() < ROUNDING, "{round} for {asked}");
    let off = |eye: Transform| eye.translation.distance(point);
    assert!(
        (off(from) - off(to)).abs() < ROUNDING,
        "it keeps its distance"
    );
    turn(world, Vec2::X * -share);

    for (share, over) in [(100.0, look.steepest.0.0), (-100.0, f32::NEG_INFINITY)] {
        let (_, to) = turn(world, Vec2::Y * share);
        assert!(to.up().y > 0.0, "it stands on its head");
        if over.is_finite() {
            let over = over.to_radians().sin() * off(to);
            assert!((to.translation.y - point.y - over).abs() < ROUNDING);
        } else {
            assert!((to.translation.y - view.lowest.0.0).abs() < ROUNDING);
        }
    }

    for (notches, end) in [(100.0, look.nearest.0.0), (-100.0, view.farthest.0.0)] {
        let to = spin(world, bare, notches);
        assert!((off(to) - end).abs() < ROUNDING, "{} m off", off(to));
        assert!(
            to.translation.y > view.lowest.0.0 - ROUNDING,
            "in the floor"
        );
    }

    let before = pose(world);
    draw(world, panel, PointerButton::Primary, Vec2::splat(share));
    draw(world, panel, PointerButton::Secondary, Vec2::splat(share));
    assert_eq!(spin(world, panel, 1.0), before, "a panel's own hand");

    // What the eye looks at follows the hand over the picture.
    *world.resource_mut::<Eye>() = Eye::opening();
    let shift = |world: &mut World, held: bool| {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        if held {
            keys.press(KeyCode::ShiftLeft);
        } else {
            keys.release(KeyCode::ShiftLeft);
        }
    };
    let share = vec2(0.05, 0.03); // Fixture: it leaves the point in the tank's box.
    for (button, held) in [
        (PointerButton::Secondary, false),
        (PointerButton::Primary, true),
    ] {
        shift(world, held);
        let (from, to) = draw(world, bare, button, share);
        shift(world, false);
        assert_eq!(from.rotation, to.rotation, "it turns");
        // The point that was amid the picture, in shares of the picture's height from its middle.
        let seen = to.compute_affine().inverse().transform_point3(
            from.translation + *from.forward() * off(from), // The first time, the point itself.
        );
        let tall = 2.0 * (look.lens.0.0 / 2.0).to_radians().tan() * -seen.z;
        let slid = vec2(seen.x, -seen.y) / tall;
        assert!(slid.abs_diff_eq(share, 1e-2), "{slid} for {share}");
        *world.resource_mut::<Eye>() = Eye::opening();
    }

    // There and back again, so each smaller tank follows a larger one.
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for kind in kinds.iter().chain(kinds.iter().rev()) {
        app.world_mut().resource_mut::<Garage>().pick(kind);
        app.update();
        let world = app.world_mut();
        let id = kind.id();
        // The tank before was drawn along to its ends: a hand that does not move leaves the eye alone.
        let (from, to) = draw(world, bare, PointerButton::Secondary, Vec2::ZERO);
        let moved = from.translation.distance(to.translation);
        assert!(moved < ROUNDING, "{id}: the eye is on the tank before");

        let (from, eye) = draw(world, bare, PointerButton::Secondary, Vec2::splat(100.0));
        let about = eye.translation + *eye.forward() * off(opening);
        let tank = single::<With<OnStand>>(world);
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for node in drawn(world, tank) {
            for point in points(world, node) {
                (low, high) = (low.min(point), high.max(point));
            }
        }
        let past = (about - high).max(low - about).max_element();
        assert!(past < 0.05, "{id}: {about} is {past} m off the tank");
        let toward = *from.up() - *from.right();
        for (end, about) in [
            (if toward.x > 0.0 { high.x } else { low.x }, about.x),
            (if toward.z > 0.0 { high.z } else { low.z }, about.z),
        ] {
            let short = (end - about).abs();
            assert!(
                short < HUNG,
                "{id}: the hand stops {short} m short of its end"
            );
        }
    }

    let world = app.world_mut();
    let word = |world: &mut World, word: &str| {
        let mut words = world.query::<(Entity, &Text)>();
        let found = words.iter(world).find(|(_, text)| text.0 == word);
        found.expect("the switch has the word").0
    };
    let click = |world: &mut World, entity: Entity, button: PointerButton| {
        world.trigger(PointerClick {
            entity,
            pointer: pointer.clone(),
            button,
            hit: bevy::picking::backend::HitData::new(bare, 0.0, None, None),
            duration: std::time::Duration::ZERO,
            count: 1,
        });
        world.flush();
    };
    let reset = word(world, "RESET VIEW");
    let moved = pose(world);
    click(world, reset, PointerButton::Secondary);
    assert_eq!(pose(world), moved, "the right button presses nothing");
    click(world, reset, PointerButton::Primary);
    assert_eq!(pose(world), opening, "RESET VIEW");
}

/// Wherever the player looks from, the tank is there to see: nothing that is built of the room is drawn
/// between, no wall with its piers, no lintel, no roof, and all of the room is drawn for an eye between the walls
/// and under the tie beams. Over one slope of the roof the player still sees the other from below, and over the
/// tie beams, under the ridge, both. A lamp may hang before the eye, as it would. Fixture: eyes all round, from the
/// floor to nearly overhead, near and as far as they go, and all along the walls, a centimetre off. Mutants: a wall
/// that stays, one that ends at its face between two piers, tie beams that stay for an eye over them, a room that
/// is always open, a roof that goes whole, a slope that rises to the far wall instead of the ridge.
#[test]
fn the_room_opens_on_the_side_the_player_looks_from() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    app.update();
    let room = room::get();
    let world = app.world_mut();
    let tank = single::<With<OnStand>>(world);
    let mut places = Vec::new();
    for node in drawn(world, tank) {
        places.extend(points(world, node).step_by(4999));
    }
    let hung: Vec<(Entity, Side)> = (world.query::<(Entity, &Side)>().iter(world))
        .map(|(piece, side)| (piece, *side))
        .collect();
    for side in [
        Side::Left,
        Side::Right,
        Side::Back,
        Side::Front,
        Side::LeftSlope,
        Side::RightSlope,
        Side::Ties,
        Side::Floor,
    ] {
        assert!(
            hung.iter().any(|(_, of)| *of == side),
            "nothing is {side:?}"
        );
    }
    // What wears a surface pack is built; the lamps are painted.
    let packs = &room::files().packs;
    let solids: Vec<(Entity, Collider)> = (hung.iter())
        .filter(|(_, side)| *side != Side::Floor)
        .filter(|&&(piece, _)| {
            let name = world.get::<Name>(piece).expect("a piece has its name");
            packs.keys().any(|pack| name.ends_with(pack.as_str()))
        })
        .map(|&(piece, _)| {
            let mesh = &world.get::<Mesh3d>(piece).expect("a drawn piece").0;
            let mesh = world.resource::<Assets<Mesh>>().get(mesh);
            let solid = Collider::trimesh_from_mesh(mesh.expect("a landed mesh"));
            (piece, solid.expect("a drawn mesh has triangles"))
        })
        .collect();
    let drawn = |world: &World, piece: Entity| {
        (world.get::<InheritedVisibility>(piece).expect("a piece")).get()
    };
    let looks_at = in_file(room.view().looks_at.0.0);
    let mut eyes = Vec::new();
    for round in (0..360_u16).step_by(30) {
        for over in [-3.0_f32, 8.0, 30.0, 60.0, 85.0] {
            let (round, over) = (f32::from(round).to_radians(), over.to_radians());
            let out = vec3(
                over.cos() * round.sin(),
                over.cos() * round.cos(),
                over.sin(),
            );
            eyes.extend([3.0, 6.5, 14.9].map(|off| looks_at + out * off));
        }
    }
    let hall = room.hall();
    let ends = |span: Span| [span.low + 0.01, span.high - 0.01];
    // Closer than a pier is wide, 50 cm.
    let along = |span: Span| {
        let steps = ((span.high - span.low) / 0.4) as u16;
        (1..steps).map(move |step| span.low + 0.4 * f32::from(step))
    };
    // Amid the wall, and as high as the lintel.
    for z in [1.4, 3.8] {
        for x in ends(hall.x.0) {
            eyes.extend(along(hall.y.0).map(|y| vec3(x, y, z)));
        }
        for y in ends(hall.y.0) {
            eyes.extend(along(hall.x.0).map(|x| vec3(x, y, z)));
        }
    }
    for place in eyes {
        let eye = Eye::at(place.into()).expect("fixture: a player can look from there");
        *app.world_mut().resource_mut::<Eye>() = eye;
        app.update();
        let world = app.world();
        let from = eye.pose().translation;
        let inside = hall.holds(place.truncate()) && place.z < hall.ties.0.0;
        assert_eq!(
            hung.iter().all(|&(piece, _)| drawn(world, piece)),
            inside,
            "from {place}: the whole room"
        );
        for &point in &places {
            let (way, far) = (point - from).normalize_and_length();
            let way = Dir3::new(way).expect("the eye stands off the tank's points");
            let before = solids.iter().find(|(piece, solid)| {
                drawn(world, *piece)
                    && (solid.cast_ray(Vec3::ZERO, Quat::IDENTITY, from, *way, far, false))
                        .is_some()
            });
            assert!(
                before.is_none(),
                "from {place}: {:?} is before the tank's {point}",
                before.and_then(|&(piece, _)| world.get::<Name>(piece))
            );
        }
    }
    for (off, left, right) in [
        (vec3(-8.0, 0.0, 4.5), false, true),
        (vec3(8.0, 0.0, 4.5), true, false),
        (vec3(0.0, 3.0, 4.5), true, true),
    ] {
        let place = looks_at + off;
        *app.world_mut().resource_mut::<Eye>() =
            Eye::at(place.into()).expect("fixture: a player can look from there");
        app.update();
        for &(piece, side) in &hung {
            let expected = match side {
                Side::LeftSlope => left,
                Side::RightSlope => right,
                Side::Ties => false,
                _ => continue,
            };
            let seen = drawn(app.world(), piece);
            assert_eq!(seen, expected, "from {place}: {side:?}");
        }
    }
}

/// Under ARMOUR the player sees all the picked tank has outside for a round to meet, where it is on the tank as
/// they left its turret, with the shade under it, and nothing else of it; the next tank they pick shows its own;
/// under TANK the tank is back, whole. The label names the plate the mouse is on, and Total beside its figures is no
/// less than they are, and there only where the line comes into the tank. Mutants: a tank left standing in its
/// armour, plates of the tank before, running gear or a track left out, a crew station that shows, a shade hidden
/// with the tank, a line of sight read in the room's frame or past a turret at rest, the two figures of Total for
/// each other, one of the line before.
#[test]
fn the_armour_stands_in_the_tank_s_place_and_the_label_names_the_plate_at_the_mouse() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    spawn_label(&mut app);
    *app.world_mut().resource_mut::<View>() = View::Armour;
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for kind in &kinds {
        bring(&mut app, kind);
        let world = app.world_mut();
        let tank = single::<With<OnStand>>(world);
        let stands = stands(world, tank);
        // Each volume a player has a name for, and each track by its first shoe's.
        let (geometry, sheet) = (kind.body().geometry(), kind.sheet());
        let called = |node: &str| {
            let (spot, _) = kind.words().piece(kind.id().year, node)?;
            Some(&*kind.words().part(&spot.part).name)
        };
        let mut outside: Vec<(GlobalTransform, Collider, &str)> = Vec::new();
        for &node in &geometry.ballistic_volumes {
            let node = &geometry.nodes[node];
            let Some(name) = called(&node.name) else {
                continue;
            };
            let bodies = node.primitives.iter().map(MeshGeometry::trimesh_collider);
            outside.extend(bodies.map(|body| (stands[&node.name], body, name)));
        }
        let track = called(&sheet.track.shoes[0].node).expect("a shoe has its name");
        let at = *world.get::<GlobalTransform>(tank).expect("it stands");
        let belts = kind.body().belts().strips();
        outside.extend(belts.map(|strip| (at, strip.mesh.trimesh_collider(), track)));
        let (plates, shade, rest) = seen(world, tank, is_bare);
        assert_eq!(plates, outside.len(), "{}: its plates", kind.id());
        assert_eq!((shade, rest), (1, 0), "{}: its shade alone", kind.id());

        let eye = single::<With<EyeCamera>>(world);
        let (camera, from) = (world.get::<Camera>(eye), world.get::<GlobalTransform>(eye));
        let (camera, from) = (camera.unwrap().clone(), *from.unwrap());
        let first = |line: Ray3d| {
            (outside.iter())
                .filter_map(|(at, body, name)| Some((meets(*at, body, line)?, *name)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, name)| name)
        };
        // Whether it meets a compartment.
        let comes_in = |line: Ray3d| {
            let mut air = (sheet.compartments.keys())
                .map(|name| &geometry.nodes[geometry.by_name[name]])
                .flat_map(|node| node.primitives.iter().map(move |part| (node, part)));
            air.any(|(node, part)| {
                meets(stands[&node.name], &part.trimesh_collider(), line).is_some()
            })
        };
        // The mouse on a grid over the window.
        let size = camera
            .logical_viewport_size()
            .expect("the eye has its window");
        let (mut read, mut totals) = (HashSet::new(), 0);
        for (row, column) in (1..8_u8).flat_map(|row| (1..12_u8).map(move |column| (row, column))) {
            let mouse = size * vec2(f32::from(column) / 12.0, f32::from(row) / 8.0);
            let sight = camera.viewport_to_world(&from, mouse).unwrap();
            move_mouse(app.world_mut(), mouse);
            app.update();
            let Some(meant) = first(sight) else {
                continue; // Beside the tank.
            };
            let world = app.world_mut();
            let mut texts = world.query::<(&Says, &Text)>();
            let (_, named) = (texts.iter(world))
                .find(|(says, _)| matches!(says, Says::Name))
                .expect("the label has the plate's name");
            assert_eq!(named.0, meant, "{}: at {mouse}", kind.id());
            read.insert(meant);
            let mut cells = world.query::<(&Says, &Text, &ChildOf)>();
            // Straight in, then on the line: of the plate, and in all.
            let mut rows = [[None; 2]; 2];
            for (says, text, cell) in cells.iter(world) {
                let (row, column) = match says {
                    Says::Name => continue,
                    Says::Plain => (0, 0),
                    Says::Seen => (1, 0),
                    Says::TotalPlain => (0, 1),
                    Says::TotalSeen => (1, 1),
                };
                if world.get::<Visibility>(cell.parent()) != Some(&Visibility::Hidden) {
                    let millimetres: f32 = text.0.parse().expect("a number stands there");
                    rows[row][column] = Some(millimetres);
                }
            }
            for [plate, all] in rows {
                let plate = plate.expect("a plate has its thickness");
                assert!(all.is_none() || comes_in(sight), "{}: {mouse}", kind.id());
                // Each is rounded by itself.
                let is_all = |all: f32| all >= plate - 1.0;
                assert!(all.is_none_or(is_all), "{}: {rows:?} at {mouse}", kind.id());
                totals += usize::from(all.is_some());
            }
        }
        assert!(read.len() > 2, "{}: the mouse met {read:?}", kind.id());
        assert!(totals > 2, "{}: no line comes in", kind.id());
    }
    *app.world_mut().resource_mut::<View>() = View::Tank;
    app.update();
    let world = app.world_mut();
    let tank = single::<With<OnStand>>(world);
    let (plates, shade, rest) = seen(world, tank, is_bare);
    assert_eq!((plates, shade), (0, 1), "the armour is put away");
    assert!(rest > 1, "the tank is back");
}

/// Under DAMAGE MODEL the player sees all a round meets in the picked tank, where it is on the tank as they left its
/// turret: each volume of its sheet, each track and each shell aboard, with the shade under it, and nothing else of
/// it. The mouse goes through its armour, and names the crew station, the module or the shell behind it with its HP.
/// Mutants: a volume or a track left out, a shell drawn where none lies or only once the inside has loaded, the
/// tank's own drawing left standing, a mouse that stops at the armour, one that tells the drawn part.
#[test]
fn the_damage_model_stands_in_the_tank_s_place_and_the_mouse_names_what_is_in_it() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    spawn_label(&mut app);
    *app.world_mut().resource_mut::<View>() = View::Damage;
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    let mut shells = 0; // Not every tank has some a player sees.
    for kind in &kinds {
        bring(&mut app, kind);
        let world = app.world_mut();
        let tank = single::<With<OnStand>>(world);
        let stands = stands(world, tank);
        let supply = &world.get::<Carried>(tank).expect("it has its load").0;

        // The colliders a round is marched against, by the name and the HP a player reads; armour has none.
        let (geometry, sheet) = (kind.body().geometry(), kind.sheet());
        let mut inside: Vec<(GlobalTransform, Collider, Option<&str>, u32)> = Vec::new();
        // Glass is its front, its veil and its backing.
        let mut pieces = 3 * kind.body().belts().strips().len();
        for &node in &geometry.ballistic_volumes {
            let node = &geometry.nodes[node];
            let (whole, volume) = sheet.volume_on(&node.name).expect("a round meets volumes");
            let Some(component) = volume.component() else {
                pieces += 3 * node.primitives.len();
                continue;
            };
            pieces += node.primitives.len();
            let spot = (kind.words().volume(kind.id().year, whole)).expect("it has a name");
            let name = &*kind.words().part(&spot.part).name;
            for part in &node.primitives {
                let body = part.trimesh_collider();
                inside.push((stands[&node.name], body, Some(name), component.hp));
            }
        }
        let stowed = kind.body().stowed();
        for (nth, shell) in stowed.shells().iter().enumerate() {
            if supply.lies_in(nth) {
                pieces += 1;
                let body = stowed.mesh(shell).trimesh_collider();
                let hp = BoxClasses::shipped().shell_hp();
                inside.push((stands[&shell.on] * shell.stands, body, None, hp));
            }
        }
        let (met, shade, rest) = seen(world, tank, is_met);
        assert_eq!(met, pieces, "{}: its volumes, tracks and shells", kind.id());
        assert_eq!((shade, rest), (1, 0), "{}: its shade alone", kind.id());

        let eye = single::<With<EyeCamera>>(world);
        let (camera, from) = (world.get::<Camera>(eye), world.get::<GlobalTransform>(eye));
        let (camera, from) = (camera.unwrap().clone(), *from.unwrap());
        let size = camera
            .logical_viewport_size()
            .expect("the eye has its window");
        let mut read = HashSet::new();
        for (row, column) in (1..12_u8).flat_map(|row| (1..18_u8).map(move |column| (row, column)))
        {
            let mouse = size * vec2(f32::from(column) / 18.0, f32::from(row) / 12.0);
            let sight = camera.viewport_to_world(&from, mouse).unwrap();
            move_mouse(app.world_mut(), mouse);
            app.update();
            let met = (inside.iter())
                .filter_map(|(at, body, name, hp)| Some((meets(*at, body, sight)?, *name, *hp)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let told = crate::tank_viewer::told(app.world_mut());
            let Some((_, name, hp)) = met else {
                assert_eq!(told, None, "{}: nothing at {mouse}", kind.id());
                continue;
            };
            let (said, line) = told.unwrap_or_else(|| panic!("{}: no name at {mouse}", kind.id()));
            let first = line.lines().next();
            assert_eq!(first, Some(&*format!("{hp} HP")), "{}: {mouse}", kind.id());
            if let Some(name) = name {
                assert_eq!(said, name, "{}: at {mouse}", kind.id());
                read.insert(name);
            } else {
                shells += 1;
            }
        }
        assert!(read.len() > 2, "{}: the mouse met {read:?}", kind.id());
    }
    assert!(shells > 0, "the mouse met no shell");
}

/// A start screen of nothing but the bare room and the names at the mouse.
fn spawn_label(app: &mut App) {
    let fonts = app.world().resource::<crate::ui_font::UiFonts>().clone();
    app.update();
    let window_wide = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    (app.world_mut().commands())
        .spawn((super::BareRoom, window_wide))
        .with_children(|screen| crate::tank_viewer::tip(screen, &fonts));
}

/// Set `kind` down with its turret off the hull's own way, and take the mouse out of the window: what it is on has
/// a light over it, one more mesh.
fn bring(app: &mut App, kind: &Kind) {
    app.world_mut().resource_mut::<Garage>().pick(kind);
    app.update();
    let world = app.world_mut();
    crate::tank_viewer::lay(world, 40.0, 0.0); // Fixture.
    let window = single::<With<PrimaryWindow>>(world);
    (world.get_mut::<Window>(window).expect("a window")).set_cursor_position(None);
    app.update();
    app.update();
}

/// How many meshes of `tank` the player sees: those that are `its`, its shade, and all others.
fn seen(world: &mut World, tank: Entity, its: fn(EntityRef) -> bool) -> (usize, usize, usize) {
    let mut seen = (0, 0, 0);
    for node in under(world, tank) {
        let node = world.entity(node);
        if !node.contains::<Mesh3d>() || !node.get::<InheritedVisibility>().unwrap().get() {
            continue;
        }
        if its(node) {
            seen.0 += 1;
        } else if node.contains::<Shade>() {
            seen.1 += 1;
        } else {
            seen.2 += 1;
        }
    }
    seen
}

/// Where each node of `tank` stands now.
fn stands(world: &World, tank: Entity) -> HashMap<String, GlobalTransform> {
    let mut stands = HashMap::new();
    for node in under(world, tank) {
        let node = world.entity(node);
        if let Some(name) = node.get::<Name>()
            && !node.contains::<Mesh3d>()
        {
            stands.insert(name.to_string(), *node.get::<GlobalTransform>().unwrap());
        }
    }
    stands
}

/// How far along `line` it meets `body`, the collider a round is marched against, that stands `at`.
fn meets(at: GlobalTransform, body: &Collider, line: Ray3d) -> Option<f32> {
    let (_, turned, at) = at.to_scale_rotation_translation();
    let hit = body.cast_ray(at, turned, line.origin, *line.direction, 100.0, false);
    hit.map(|(far, _)| far)
}

/// The inside of one tank is held at a time, and none once the player leaves for a battle: a card short of
/// memory has the battlefield to hold then. Mutants: a handle that outlives the tank, a piece hung elsewhere
/// than in it.
#[test]
fn the_inside_shown_last_is_held_no_longer_than_its_tank_stands() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    for kind in &kinds {
        open_up(&mut app, kind);
    }
    let mut flow = app.world_mut().resource_mut::<NextState<Flow>>();
    flow.set(Flow::Joining);
    until_there(&mut app, &HashSet::new());
}

/// A tank stays open as the player steps to another of its years, from the first frame that shows it, so
/// that they can compare the two; and another tank stands whole. So with a section in it. The parts of an
/// open one take no shade of what is not there. Mutants: an inside hung, layers taken away or a plate cut a
/// frame after the tank has landed; a plane laid by where bevy last had the meshes; layers or a section that
/// go on to the next tank; a record that says nothing of either.
#[test]
fn a_tank_stays_open_through_its_years_and_the_next_one_is_whole() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let lineup = app.world().resource::<Lineup>();
    let years = (lineup.tanks().find(|years| years.len() > 1))
        .expect("the fixture needs a tank of two years");
    let other = (lineup
        .kinds()
        .find(|kind| kind.id().tank != years[0].id().tank))
    .expect("and another tank");
    let steps = [(&years[0], true), (&years[1], true), (other, false)];
    let steps = steps.map(|(kind, open)| (kind.share(), open));
    open_up(&mut app, &steps[0].0);
    for (kind, open) in &steps {
        app.world_mut().resource_mut::<Garage>().pick(kind);
        app.update();
        let world = app.world_mut();
        let mut inside = shown_meshes(world);
        inside.retain(|&(_, mesh)| inside_file(world, mesh).is_some());
        let tank = single::<With<OnStand>>(world);
        let unshaded = contact_shade::says_bared(world, tank);
        let (id, plates, inside) = (kind.id(), plates(world, kind).len(), inside.len());
        assert_eq!(
            [plates == 0, inside > 0, unshaded],
            [*open; 3],
            "{id}: {plates} plates, {inside} inside"
        );
    }
    open_up(&mut app, &steps[0].0);
    crate::tank_viewer::cut_to(app.world_mut(), THIRD);
    for (kind, open) in &steps {
        app.world_mut().resource_mut::<Garage>().pick(kind);
        app.update();
        let (id, landed) = (kind.id(), crate::tank_viewer::cuts(app.world_mut()));
        assert_eq!(!landed.is_empty(), *open, "{id}: {landed:?}");
        let tank = single::<With<OnStand>>(app.world_mut());
        let unshaded = contact_shade::says_bared(app.world(), tank);
        assert_eq!(unshaded, *open, "{id}");
        settle_cut(&mut app);
        let next = crate::tank_viewer::cuts(app.world_mut());
        assert_eq!(landed, next, "{id}: the frame it lands in, and the next");
    }
}

/// A frame on, and until no cut is being made any more.
fn settle_cut(app: &mut App) {
    let started = Instant::now();
    app.update();
    while crate::tank_viewer::is_cutting(app.world()) {
        assert!(started.elapsed() < BOOT_DEADLINE, "the cut never ends");
        app.update();
    }
}

/// So deep a section leaves neither half of a tank.
const THIRD: f32 = 1.0 / 3.0;

/// A tank the section is drawn out of is drawn as it was, and what was cut of one is let go with its last cut: a card
/// short of memory has the next tank to hold, or the battlefield. While the player drags the plane the tank is cut at one
/// depth, and the card of a part goes with the last of it. Mutants: a plate left cut or away, meshes held as long as the
/// Garage stands, each body put in place as it is done, a card kept for what the other views would show of its part.
#[test]
fn a_cut_tank_is_put_back_as_it_was() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    let cut_to = |app: &mut App, depth: f32| {
        crate::tank_viewer::cut_to(app.world_mut(), depth);
        settle_cut(app);
    };
    let pieces = |app: &mut App| -> HashSet<AssetId<Mesh>> {
        let cuts = crate::tank_viewer::cuts(app.world_mut());
        cuts.into_values().flatten().collect()
    };
    // What is let go in one frame is gone in the next.
    let are_gone = |app: &mut App, pieces: &HashSet<AssetId<Mesh>>| {
        app.update();
        let mut held = app.world().resource::<Assets<Mesh>>().ids();
        held.all(|mesh| !pieces.contains(&mesh))
    };
    let drawn = |app: &mut App| -> HashMap<Entity, AssetId<Mesh>> {
        shown_meshes(app.world_mut()).into_iter().collect()
    };
    let lineup = app.world().resource::<Lineup>();
    let kinds: Vec<Kind> = lineup.kinds().map(Kind::share).collect();
    let mut last = HashSet::new();
    for kind in &kinds {
        let id = kind.id();
        app.world_mut().resource_mut::<Garage>().pick(kind);
        app.update();
        assert!(are_gone(&mut app, &last), "{id}: the tank before it");
        cut_to(&mut app, 0.0);
        let whole = drawn(&mut app);
        cut_to(&mut app, THIRD);
        let first = pieces(&mut app);
        assert!(!first.is_empty(), "{id}: it is not cut");
        crate::tank_viewer::cut_to(app.world_mut(), THIRD / 2.0);
        let started = Instant::now();
        let second = loop {
            assert!(started.elapsed() < BOOT_DEADLINE, "{id}: no next cut");
            app.update();
            let now = pieces(&mut app);
            if now != first {
                break now;
            }
        };
        assert!(second.is_disjoint(&first), "{id}: two depths at once");
        assert!(are_gone(&mut app, &first), "{id}: the cut before");
        // The card of a part stays while the section leaves something of it.
        let cuts = crate::tank_viewer::cuts(app.world_mut());
        let mut left = cuts.iter().filter(|(_, pieces)| !pieces.is_empty());
        let has_opened =
            left.any(|(&body, _)| crate::tank_viewer::open_card(app.world_mut(), kind, body));
        assert!(has_opened, "{id}: some armour is cut");
        cut_to(&mut app, THIRD / 2.0 - 0.01);
        assert!(
            crate::tank_viewer::has_card(app.world()),
            "{id}: its card stays"
        );
        cut_to(&mut app, 1.0);
        assert!(
            !crate::tank_viewer::has_card(app.world()),
            "{id}: all of it is away"
        );
        cut_to(&mut app, 0.0);
        assert_eq!(drawn(&mut app), whole, "{id}");
        assert!(are_gone(&mut app, &second), "{id}: the last cut");
        cut_to(&mut app, THIRD);
        last = pieces(&mut app);
    }
    let mut flow = app.world_mut().resource_mut::<NextState<Flow>>();
    flow.set(Flow::Joining);
    app.update();
    assert!(are_gone(&mut app, &last), "in a battle");
}

/// The meshes the Garage's eye sees.
fn shown_meshes(world: &mut World) -> Vec<(Entity, AssetId<Mesh>)> {
    let eye = single::<With<EyeCamera>>(world);
    (shown(world, eye).into_iter())
        .filter_map(|(entity, _)| Some((entity, world.get::<Mesh3d>(entity)?.id())))
        .collect()
}

/// The shown meshes of `kind` that are armour and nothing else.
fn plates(world: &mut World, kind: &Kind) -> Vec<Entity> {
    let mut meshes = shown_meshes(world);
    meshes.retain(|&(mesh, _)| {
        // A mesh is a child of the glb's node.
        let node = (world.get::<ChildOf>(mesh)).and_then(|of| world.get::<Name>(of.parent()));
        let mut pieces = kind.words().pieces(kind.id().year);
        let spot = pieces
            .find(|(_, nodes)| node.is_some_and(|node| nodes.iter().any(|of| of == node.as_str())));
        let layers = spot.map(|(spot, _)| &kind.words().part(&spot.part).layers);
        layers.is_some_and(|layers| *layers == [Layer::Armour])
    });
    meshes.into_iter().map(|(mesh, _)| mesh).collect()
}

/// Set `kind` down, take a layer off and wait until its inside hangs in it.
fn open_up(app: &mut App, kind: &Kind) {
    app.world_mut().resource_mut::<Garage>().pick(kind);
    app.update();
    crate::tank_viewer::open(app.world_mut());
    until_there(app, &HashSet::from([folder_file(&kind.id().tank, INSIDE)]));
    app.update();
}

const INSIDE: &str = ".inside.glb";

/// The inside `mesh` is of.
fn inside_file(world: &World, mesh: AssetId<Mesh>) -> Option<String> {
    let path = world.resource::<AssetServer>().get_path(mesh)?;
    let file = path.path().to_str()?;
    file.ends_with(INSIDE).then(|| file.to_owned())
}

/// Update until the meshes of `insides`, and of no other, are held and hang somewhere.
fn until_there(app: &mut App, insides: &HashSet<String>) {
    let started = Instant::now();
    loop {
        let world = app.world_mut();
        let mut meshes = world.query::<&Mesh3d>();
        let hung = meshes.iter(world).map(|mesh| mesh.id());
        let hung: HashSet<_> = hung.filter_map(|mesh| inside_file(world, mesh)).collect();
        let held = world.resource::<Assets<Mesh>>().ids();
        let held: HashSet<_> = held.filter_map(|mesh| inside_file(world, mesh)).collect();
        if (&held, &hung) == (insides, insides) {
            return;
        }
        assert!(
            started.elapsed() < BOOT_DEADLINE,
            "{held:?} held and {hung:?} hung, not {insides:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
        app.update();
    }
}

/// The player lays the turret, and under ARMOUR it stands as they left it, its gun held up where the hull is in its
/// way, with what rides on a joint of the inside. The section stays where they put it as the turret turns, and the
/// next tank comes straight. Mutants: plates that stay at rest, a plate put elsewhere on the joint it rides on, a gun
/// in the hull, a plane that goes by the turned turret, a stance that goes on to the next tank.
#[test]
fn the_armour_stands_as_the_turret_was_left() {
    let _lease = lease();
    let mut app = garage_app();
    open_garage(&mut app);
    // What moves in one update stands so everywhere in the next.
    let settle = |app: &mut App| {
        app.update();
        app.update();
    };
    let show = |app: &mut App, what: View| {
        *app.world_mut().resource_mut::<View>() = what;
        settle(app);
    };
    let lay = |app: &mut App, traverse: f32, elevation: f32| {
        crate::tank_viewer::lay(app.world_mut(), traverse, elevation);
        settle(app);
    };
    let plates = |app: &mut App| -> HashMap<Entity, Affine3A> {
        let world = app.world_mut();
        // One that the section goes through has no mesh of its own.
        let mut meshes = world.query::<(EntityRef, &GlobalTransform)>();
        let plates = (meshes.iter(world)).filter(|(mesh, _)| is_bare(*mesh));
        (plates.map(|(plate, stands)| (plate.id(), stands.affine()))).collect()
    };
    let lie_as = |now: &HashMap<Entity, Affine3A>, before: &HashMap<Entity, Affine3A>| {
        let mut plates = now.iter();
        now.len() == before.len() && plates.all(|(plate, now)| now.abs_diff_eq(before[plate], 1e-4))
    };
    let lineup = app.world().resource::<Lineup>();
    let tanks: Vec<Kind> = lineup.tanks().map(|years| years[0].share()).collect();
    for kind in &tanks {
        let id = kind.id();
        app.world_mut().resource_mut::<Garage>().pick(kind);
        show(&mut app, View::Tank);
        let geometry = kind.body().geometry();
        let rest = plates(&mut app);
        assert!(!rest.is_empty(), "{id}: no plates");
        let tank = single::<With<OnStand>>(app.world_mut());
        let world = app.world();
        let stands = world
            .get::<GlobalTransform>(tank)
            .expect("it stands")
            .affine();
        for (&plate, stood) in &rest {
            let on = world
                .get::<ChildOf>(plate)
                .expect("it hangs in the tank")
                .parent();
            let at = if on == tank {
                Affine3A::IDENTITY // A track.
            } else {
                let node = world.get::<Name>(on).expect("a node has its name").as_str();
                if !matches!(kind.sheet().volumes[node], VolumeSpec::MainArmour) {
                    continue; // A sprocket is turned to its belt.
                }
                let node = &geometry.nodes[geometry.by_name[node]];
                Affine3A::from_rotation_translation(node.root_rotation, node.root_position)
            };
            assert!(stood.abs_diff_eq(stands * at, 1e-3), "{id} comes straight");
        }
        open_up(&mut app, kind);
        settle(&mut app);
        assert!(lie_as(&plates(&mut app), &rest), "{id}: a plate moved");

        crate::tank_viewer::cut_to(app.world_mut(), THIRD);
        app.update();
        let laid = crate::tank_viewer::cut_plane(app.world());
        assert!(laid.is_some(), "{id}: it is cut");
        show(&mut app, View::Armour);
        lay(&mut app, 90.0, 5.0);
        let turned = plates(&mut app);
        assert!(!lie_as(&turned, &rest), "{id}: the turret turns");
        show(&mut app, View::Tank);
        let plane = crate::tank_viewer::cut_plane(app.world());
        assert_eq!(plane, laid, "{id}: the plane stays");
        assert!(lie_as(&plates(&mut app), &turned), "{id}: it stays as left");

        let points_up = |app: &mut App| {
            let gun = gun(kind).expect("a tank of the lineup has a gun");
            let world = app.world_mut();
            let mut nodes = world.query::<(&Name, &GlobalTransform)>();
            let (_, stands) = (nodes.iter(world).find(|(name, _)| name.as_str() == gun))
                .expect("it stands in the Garage");
            stands.forward().y.asin()
        };
        let stop = kind.body().geometry().deck_stop.as_ref();
        let stop = stop.expect("a hull is under its gun");
        let held = |heading: &f32| stop.lowest(heading.to_radians());
        let heading = (0..360_u16)
            .map(f32::from)
            .max_by(|one, other| held(one).total_cmp(&held(other)))
            .expect("a circle has headings");
        lay(&mut app, 0.0, 0.0);
        let level = points_up(&mut app);
        lay(&mut app, heading, -90.0);
        let up = points_up(&mut app) - level;
        assert!(
            (up - held(&heading)).abs() < 1e-3,
            "{id}: {up} at {heading}"
        );
        lay(&mut app, 90.0, 5.0); // For the next one to come after.
    }
}

/// The player's mouse goes to `place` in the window.
fn move_mouse(world: &mut World, place: Vec2) {
    let window = single::<With<PrimaryWindow>>(world);
    (world.get_mut::<Window>(window).expect("a window")).set_cursor_position(Some(place));
    let target = RenderTarget::default().normalize(Some(window));
    let location = Location {
        target: target.expect("the window is there"),
        position: place,
    };
    let action = PointerAction::Move { delta: Vec2::ONE };
    world.write_message(PointerInput::new(PointerId::Mouse, location, action));
}

/// The names of `node` and of all it hangs from.
fn named(world: &World, node: Entity) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(node), |&node| {
        world.get::<ChildOf>(node).map(ChildOf::parent)
    })
    .filter_map(|node| world.get::<Name>(node))
    .map(Name::as_str)
}

/// The node that turns with `kind`'s gun.
fn gun(kind: &Kind) -> Option<&str> {
    (kind.sheet().gunner.as_ref()).map(|gunner| gunner.pitch.as_str())
}

/// Every mesh of `tank` the player can see, its belts and the shade under it aside.
fn drawn(world: &World, tank: Entity) -> Vec<Entity> {
    let nodes = under(world, tank)
        .into_iter()
        .map(|node| world.entity(node));
    let nodes: Vec<Entity> = nodes
        .filter(|node| node.contains::<Mesh3d>())
        .filter(|node| !node.contains::<ShoeBelt>() && !node.contains::<Shade>())
        .filter(|node| (node.get::<InheritedVisibility>()).is_some_and(|seen| seen.get()))
        .map(|node| node.id())
        .collect();
    assert!(!nodes.is_empty(), "nothing of the tank is drawn");
    nodes
}

/// Every piece of the room that stands, by name, as its triangles lie in the world: a piece hangs at
/// the world's origin.
fn solids(world: &mut World) -> Vec<(String, Collider)> {
    let mut pieces = world.query_filtered::<(&Name, &Mesh3d), With<Side>>();
    let world = &*world;
    let meshes = world.resource::<Assets<Mesh>>();
    let solids: Vec<_> = (pieces.iter(world))
        .map(|(name, mesh)| {
            let mesh = meshes.get(mesh).expect("a landed mesh");
            let solid = Collider::trimesh_from_mesh(mesh).expect("a drawn mesh has triangles");
            (name.to_string(), solid)
        })
        .collect();
    assert!(!solids.is_empty(), "nothing of the room stands");
    solids
}

fn vertices<'a>(world: &'a World, mesh: &Handle<Mesh>) -> impl Iterator<Item = Vec3> + use<'a> {
    let mesh = (world.resource::<Assets<Mesh>>().get(mesh)).expect("a landed mesh");
    let places = (mesh.attribute(Mesh::ATTRIBUTE_POSITION))
        .and_then(|places| places.as_float3())
        .expect("a drawn mesh has positions");
    places.iter().map(|&place| place.into())
}

/// The points of the mesh `node` in the world.
fn points(world: &World, node: Entity) -> impl Iterator<Item = Vec3> {
    let node = world.entity(node);
    let mesh = node.get::<Mesh3d>().expect("a drawn mesh");
    let at = node
        .get::<GlobalTransform>()
        .expect("a drawn mesh has its place");
    vertices(world, &mesh.0).map(move |point| at.transform_point(point))
}

/// What of `room` a point of the tank lies past.
fn past(room: &Room, point: Vec3, on_gun: bool, a_rod: bool) -> Option<&'static str> {
    if !room.hall().holds(in_file(point).truncate()) {
        return Some("baked.hall");
    }
    let stand = &room.stand;
    let nose = stand.turned() * Vec3::NEG_Z;
    let out = point - room.over(0.0);
    let ahead = if on_gun {
        f32::NEG_INFINITY
    } else {
        out.dot(nose)
    };
    [
        (
            "stand.half_width",
            out.dot(nose.cross(Vec3::Y)).abs(),
            stand.half_width.0.0,
        ),
        ("stand.ahead", ahead, stand.ahead.0.0),
        (
            "stand.height",
            if a_rod { 0.0 } else { point.y },
            stand.height.0.0,
        ),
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
    let world = &*world;
    (belts.iter(world))
        .filter(|(.., hung)| hung.parent() == tank)
        .map(|(belt, frames, at, _)| {
            let shoes: Vec<Vec<Vec3>> = (look.shoes().rung_meshes(0, belt.side()))
                .map(|shoe| vertices(world, shoe).collect())
                .collect();
            (0..frames.count())
                .flat_map(|link| {
                    let pose = at.affine() * frames.pose(link);
                    shoes[look.shoes().worn_by(link)]
                        .iter()
                        .map(move |&point| pose.transform_point3(point).y)
                })
                .fold(f32::INFINITY, f32::min)
        })
        .collect()
}

/// Where in the hull's side plane, as an angle from its stern toward its roof, the drawn sprocket on
/// `side` has the middle of a first shoe: the sheet says where as the sprocket is authored. A tooth of
/// a sprocket whose teeth stand between the pins has its tip there.
fn first_shoe(world: &World, tank: Entity, kind: &Kind, side: crate::track::side::Side) -> f32 {
    let sprocket = &kind.sheet().track.sprocket;
    let place = |node: Entity| {
        let at = world.get::<GlobalTransform>(node);
        at.expect("a drawn node has its place").affine()
    };
    // A mesh leaf may share its node's name.
    let nodes = under(world, tank).into_iter();
    let (node, name) = nodes
        .filter(|&node| world.get::<Mesh3d>(node).is_none())
        .filter_map(|node| Some((node, world.get::<Name>(node)?.as_str())))
        .find(|(_, name)| sprocket.nodes.side_of(name) == Some(side.index()))
        .expect("a drawn tank has its sprockets");
    let geometry = kind.body().geometry();
    let authored = &geometry.nodes[geometry.by_name[name]];
    let authored = Affine3A::from_scale_rotation_translation(
        authored.root_scale,
        authored.root_rotation,
        authored.root_position,
    );
    let turned = place(tank).inverse() * place(node) * authored.inverse();
    let place = sprocket.first_shoe_rad.get(side);
    let place = turned.transform_vector3(Vec3::new(0.0, place.sin(), place.cos()));
    place.y.atan2(place.z)
}
