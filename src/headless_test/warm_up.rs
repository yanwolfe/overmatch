//! What a match draws against what the warm-up drew before it ([`crate::warm_up`]).

use std::any::type_name;
use std::collections::{BTreeMap, HashSet};
use std::hash::Hash;
use std::sync::{Arc, Mutex};

use avian3d::prelude::Position;
use bevy::asset::LoadContext;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::extensions::{
    ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers,
};
use bevy::gltf::{GltfLoaderSettings, gltf};
use bevy::window::PrimaryWindow;

use super::*;
use crate::ballistics::{FireShell, ShotSource};
use crate::construction_surface::ConstructionMaterial;
use crate::render_policy::{self, CameraProfile, LightProfile};
use crate::tank::{TankRoot, Weapon, WeaponIndex};
use crate::tank_surface::TankSurfaceMaterial;
use crate::terrain_blend::TerrainMaterial;
use crate::track::belt_draw::BeltMaterial;
use crate::vfx::billboard::VfxBillboardMaterial;
use crate::vfx::{MarkMaterial, VfxTrailMaterial};
use crate::view::PlayerView;
use crate::warm_up::{self, Pipeline, Rig, Specimen};
use crate::{CombatantId, ShotId};

/// A material's name, and the pipeline of a mesh if it wears that material.
type Known = (fn() -> &'static str, fn(&World, Entity) -> Option<Pipeline>);

const fn known<M: Material>() -> Known
where
    M::Data: Hash,
{
    (type_name::<M>, Pipeline::of::<M>)
}

/// The materials a battle draws with, each of which this test's battle must show.
const MATERIALS: [Known; 8] = [
    known::<StandardMaterial>(),
    known::<TankSurfaceMaterial>(),
    known::<BeltMaterial>(),
    known::<TerrainMaterial>(),
    known::<ConstructionMaterial>(),
    known::<VfxBillboardMaterial>(),
    known::<VfxTrailMaterial>(),
    known::<MarkMaterial>(),
];

/// What a mesh asks the player's view and the lights for.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Asked {
    pipeline: Pipeline,
    /// It fades between levels of detail, which is a key of its own.
    fades: bool,
    /// The player's view draws it.
    seen: bool,
    /// The lights draw it.
    casts: bool,
}

impl Asked {
    /// `None` for a material that is none of [`MATERIALS`].
    fn of(world: &World, camera: Entity, mesh: Entity) -> Option<Self> {
        let pipeline = MATERIALS.iter().find_map(|(_, of)| of(world, mesh))?;
        let range = world.get::<VisibilityRange>(mesh);
        Some(Self {
            pipeline,
            fades: range.is_some_and(|range| !range.is_abrupt()),
            seen: render_policy::reaches(world, camera, mesh),
            casts: render_policy::casts_shadow(world, mesh),
        })
    }

    /// Whether drawing this one builds everything `other` asks for.
    fn covers(&self, other: &Self) -> bool {
        self.pipeline == other.pipeline
            && self.fades == other.fades
            && (self.seen || !other.seen)
            && (self.casts || !other.casts)
    }
}

/// The material component `mesh` wears, as the log would name it; `None` draws nothing.
fn worn(world: &World, mesh: Entity) -> Option<String> {
    let mesh = world.entity(mesh);
    mesh.archetype()
        .components()
        .iter()
        .filter_map(|id| world.components().get_name(*id))
        .map(|name| name.shortname().to_string())
        .find(|name| name.starts_with("MeshMaterial3d<"))
}

/// `mesh`'s name, or its nearest named ancestor's.
fn name(world: &World, mesh: Entity) -> Option<&str> {
    std::iter::successors(Some(mesh), |&node| {
        world.get::<ChildOf>(node).map(ChildOf::parent)
    })
    .find_map(|node| world.get::<Name>(node))
    .map(Name::as_str)
}

/// How many times bevy has loaded each glb, by path.
#[derive(Resource, Clone, Default)]
struct GlbLoads(Arc<Mutex<BTreeMap<String, u32>>>);

impl GltfExtensionHandler for GlbLoads {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_root(&mut self, load: &mut LoadContext<'_>, _: &gltf::Gltf, _: &GltfLoaderSettings) {
        let mut loads = self.0.lock().expect("no load panics while it counts");
        *loads.entry(load.path().to_string()).or_default() += 1;
    }
}

/// The offline game's battle and every plugin that draws in it, on level ground with the
/// construction fixtures, before its first frame. No renderer, and the camera stands still.
fn drawn_battle() -> App {
    let mut app = headless_shell();
    let loads = GlbLoads::default();
    app.world_mut()
        .resource_mut::<GltfExtensionHandlers>()
        .0
        .write_blocking()
        .push(Box::new(loads.clone()));
    app.insert_resource(loads);
    let manifest = crate::map::tests::construction_fixture_manifest();
    let ground = vec![0.0; 81]; // Fixture: 9 by 9 samples.
    let grid = crate::terrain_grid::HeightGrid::new(ground.into(), 9, manifest.extent);
    app.insert_resource(manifest)
        .insert_resource(grid)
        .add_plugins((
            crate::offline_physics().disable::<avian3d::prelude::PhysicsInterpolationPlugin>(),
            SimPlugin,
            crate::tank::sp_spawn_plugin,
            crate::damage_cam::delivery::offline_clock,
            crate::hull_marks::plugin,
        ))
        .add_plugins((
            render_policy::plugin,
            crate::view::plugin,
            crate::geometry_lod::view_plugin,
            crate::tank_surface::plugin,
            crate::ballistics::view_plugin,
            crate::construction::view::plugin,
            crate::construction::view::crumbs::plugin,
            crate::track::view_plugin,
            crate::vfx::plugin,
            crate::damage_cam::pen_cam::materials,
            warm_up::glbs::plugin,
        ));
    let window = Window {
        visible: false,
        ..default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    app.world_mut().spawn((
        PlayerView,
        CameraProfile::BattlefieldThirdPerson,
        Transform::from_xyz(30.0, 12.0, 0.0).looking_at(Vec3::new(10.0, 1.0, -4.0), Vec3::Y),
    ));
    finish_plugins(&mut app);
    app
}

/// Run `app` with its clock frozen until the tanks stand with their belts drawn, by when everything
/// the loading screen waits for has loaded.
fn load(app: &mut App) {
    let started = Instant::now();
    loop {
        app.update();
        let world = app.world_mut();
        let belts = world
            .query_filtered::<(), With<MeshMaterial3d<BeltMaterial>>>()
            .iter(world)
            .count();
        // Two tanks of two belts.
        if belts >= 4 && world.contains_resource::<crate::geometry_lod::GeometryLodChains>() {
            return;
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < BOOT_DEADLINE,
            "{belts} belts drawn; {}",
            boot_diagnosis(app, elapsed)
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The game's damage model: every round the first tank's weapons load, fired as a tracer from above
/// it, at the second tank and into the sky, where its trail and streak have room to grow. Each is a
/// shot of its own, as a weapon's are: a round with no identity reports no strike, so it marks
/// nothing.
fn fire_every_round(app: &mut App) {
    let world = app.world_mut();
    let tanks: Vec<(Entity, Vec3)> = world
        .query_filtered::<(Entity, &Position), With<Tank>>()
        .iter(world)
        .map(|(tank, position)| (tank, position.0))
        .collect();
    let [(shooter, at), (target, _)] = tanks[..] else {
        panic!("the offline battle stands two tanks, not {}", tanks.len());
    };
    let (low, high) = crate::ballistics::armour_set::live_box(world, target)
        .expect("the target carries its armour set");
    let muzzle = at + Vec3::Y * 4.0; // Fixture: clear of the shooter.
    let combatant = *world
        .get::<CombatantId>(shooter)
        .expect("a tank stands with its identity");
    let mut rounds = Vec::new();
    let mut weapons = world.query::<(&Weapon, &WeaponIndex, &TankRoot)>();
    for (weapon, slot, _) in weapons.iter(world).filter(|(.., root)| root.0 == shooter) {
        for (index, loaded) in weapon.rounds.iter().enumerate() {
            let source = ShotSource {
                tank: shooter,
                weapon: slot.0,
                round: index as u8,
            };
            rounds.push((loaded.round, weapon.fire_cycle.mechanism(), source));
        }
    }
    let aims = [(low + high) * 0.5 - muzzle, Vec3::new(1.0, 1.0, 0.0)];
    let mut fire_tick = 0;
    for (round, mechanism, source) in &rounds {
        for aim in aims {
            fire_tick += 1;
            world.trigger(FireShell::of_round(
                round,
                muzzle,
                muzzle,
                Dir3::new(aim).expect("the tanks stand apart"),
                *mechanism,
                true,
                Some(*source),
                Some(ShotId {
                    combatant,
                    weapon: source.weapon as u8,
                    fire_tick,
                }),
            ));
        }
    }
}

/// A BATTLE DRAWS NOTHING THE WARM-UP LACKS: every mesh a second of one shows (the ground, the
/// constructions, the tanks at every level of detail, their belts and shadow ribbons, each round with
/// its flash, smoke, trail and streak, and the marks it leaves) has its pipelines among the
/// specimens. The player relies on it: one that is not there is a freeze, or a missing object, in the
/// middle of a match. Mutant: a module that no longer observes `Add<Rig>`, or a specimen made another
/// way than the live mesh.
///
/// AND IT LOADS EACH VIEW GLB ONCE: a second load replaces the scene of every tank that stands.
/// The player sees its view torn down and built again, and the game stops when that falls between
/// a tank's binding and the first fit of its shadow ribbons (`bake`'s comparison). Mutant: a module
/// that asks for a label of a glb another asks for whole (`tank::view::ViewGlb`).
///
/// Not held here: what a construction draws as it breaks and what the damage camera draws, which
/// are held against their specimens beside them, and the optic's mask, a UI node.
#[test]
fn a_battle_draws_nothing_the_warm_up_lacks() {
    let _lease = BOOT_LEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut app = drawn_battle();
    load(&mut app);

    app.world_mut().spawn(Rig::fixture());
    app.update();
    let world = app.world_mut();
    let camera = world
        .query_filtered::<Entity, With<PlayerView>>()
        .single(world)
        .expect("one player's view");
    let specimens: Vec<Entity> = world
        .query_filtered::<Entity, With<Specimen>>()
        .iter(world)
        .collect();
    // Nothing here sheds small rubble or opens the damage camera.
    for unseen in ["CrumbTable", "GlowMaterial"] {
        let mut worn = specimens.iter().filter_map(|&mesh| worn(world, mesh));
        assert!(
            worn.any(|material| material.contains(unseen)),
            "no specimen wears a {unseen}"
        );
    }
    let mut lights = world.query::<(&PointLight, &LightProfile)>();
    assert!(
        lights.iter(world).any(|(light, &profile)| {
            light.shadow_maps_enabled && profile == LightProfile::BattlefieldMuzzleFlash
        }),
        "the shadows of a muzzle's light are pipelines of their own, and it has no specimen"
    );
    let warm: HashSet<Asked> = specimens
        .iter()
        .filter_map(|&mesh| Asked::of(world, camera, mesh))
        .collect();

    start_fixed_clock(&mut app);
    let mut drawn = HashSet::new();
    let mut cold: BTreeMap<String, Option<String>> = BTreeMap::new();
    let settled = crate::sim_tick::ticks(Duration::from_millis(500));
    for tick in 0..settled + crate::sim_tick::seconds(1) {
        if tick == settled {
            fire_every_round(&mut app);
        }
        app.update();
        let world = app.world_mut();
        let shown: Vec<Entity> = world
            .query_filtered::<(Entity, &InheritedVisibility), (With<Mesh3d>, Without<Specimen>)>()
            .iter(world)
            .filter(|(_, visibility)| visibility.get())
            .map(|(mesh, _)| mesh)
            .collect();
        for mesh in shown {
            let Some(material) = worn(world, mesh) else {
                continue; // A mesh with no material is not drawn.
            };
            let asked = Asked::of(world, camera, mesh)
                .unwrap_or_else(|| panic!("add {material} to `MATERIALS`"));
            if drawn.insert(asked.clone()) && !warm.iter().any(|specimen| specimen.covers(&asked)) {
                let named = name(world, mesh).map(str::to_owned);
                cold.insert(format!("{material} at tick {tick}: {asked:?}"), named);
            }
        }
    }
    assert!(cold.is_empty(), "no specimen has these: {cold:#?}");
    let loads = app.world().resource::<GlbLoads>().0.lock();
    let loads = loads.expect("no load panics while it counts");
    let rounds = crate::rounds::BodyModel::shipped().iter();
    for glb in rounds.map(|model| model.scene).chain([TANK_GLB_PATH]) {
        assert!(loads.contains_key(glb), "this battle never loaded {glb}");
    }
    assert!(
        loads.values().all(|&count| count == 1),
        "each view glb is loaded once: {loads:?}"
    );
    for (material, _) in MATERIALS {
        let material = material();
        assert!(
            drawn
                .iter()
                .any(|asked| asked.pipeline.material == material),
            "this battle drew no {material}, so it holds nothing about it"
        );
    }
}
