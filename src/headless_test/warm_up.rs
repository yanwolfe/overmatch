//! What a match draws against what the warm-up drew before it ([`crate::warm_up`]).

use std::any::type_name;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Arc, Mutex};

use avian3d::prelude::Position;
use bevy::asset::LoadContext;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::extensions::{
    ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers,
};
use bevy::gltf::{GltfLoaderSettings, gltf};
use bevy::mesh::MeshTag;
use bevy::render::storage::ShaderBuffer;
use bevy::window::PrimaryWindow;

use super::*;
use crate::ballistics::{FireShell, ShotSource};
use crate::construction::view::joinery::GlassMaterial;
use crate::construction::view::wires::WireMaterial;
use crate::construction_surface::ConstructionMaterial;
use crate::damage_cam::Stance;
use crate::garage::{RainMaterial, ShadeMaterial, YardMaterial};
use crate::geometry_lod::GeometryLodLevel;
use crate::geometry_lod::certificate;
use crate::grass::TuftMaterial;
use crate::kind::{Look, Looks};
use crate::ponds::PondMaterial;
use crate::render_policy::{self, CameraProfile, LightProfile, VisualScope};
use crate::scene_depth::MainPassDepth;
use crate::tank::{TankRoot, ViewOf, Weapon, WeaponIndex};
use crate::tank_slot;
use crate::tank_surface::TankSurfaceMaterial;
use crate::tank_surface::coat;
use crate::tank_viewer::{BeltGlass, CutHull, CutPlane, DrawnAsMet, Glass, PartLook, Standing};
use crate::terrain_blend::TerrainMaterial;
use crate::track::belt_draw::BeltMaterial;
use crate::track::link_view::ShoeBelt;
use crate::track::side::Side;
use crate::vfx::VfxTrailMaterial;
use crate::vfx::billboard::VfxBillboardMaterial;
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

/// The materials the game's worlds draw with, each of which this module's battle must show.
const MATERIALS: [Known; 11] = [
    known::<StandardMaterial>(),
    known::<TankSurfaceMaterial>(),
    known::<BeltMaterial>(),
    known::<TerrainMaterial>(),
    known::<ConstructionMaterial>(),
    known::<GlassMaterial>(),
    known::<VfxBillboardMaterial>(),
    known::<VfxTrailMaterial>(),
    // The game's damage model, of a tank in X and on the Garage's stand.
    known::<Glass>(),
    known::<BeltGlass>(),
    known::<PartLook>(),
];

/// What it does not draw, each of which its own test must show: the Garage's (`garage::room_tests`), and the
/// ponds', the straw's and the wires' (`ponds::tests`, `grass::tests`, `construction::view::wires::tests`), which
/// not every map has.
const ELSEWHERE: [Known; 6] = [
    known::<YardMaterial>(),
    known::<RainMaterial>(),
    known::<ShadeMaterial>(),
    known::<PondMaterial>(),
    known::<TuftMaterial>(),
    known::<WireMaterial>(),
];

/// What a mesh asks a view and the lights for.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Asked {
    pub(crate) pipeline: Pipeline,
    /// It fades between levels of detail, which is a key of its own.
    fades: bool,
    /// The view draws it.
    pub(crate) seen: bool,
    /// The lights draw it.
    casts: bool,
}

impl Asked {
    /// `None` for a material that is none of [`MATERIALS`] and [`ELSEWHERE`].
    fn of(world: &World, camera: Entity, mesh: Entity) -> Option<Self> {
        let mut known = MATERIALS.iter().chain(&ELSEWHERE);
        let pipeline = known.find_map(|(_, of)| of(world, mesh))?;
        let range = world.get::<VisibilityRange>(mesh);
        Some(Self {
            pipeline,
            fades: range.is_some_and(|range| !range.is_abrupt()),
            seen: render_policy::reaches(world, camera, mesh),
            casts: render_policy::casts_shadow(world, mesh),
        })
    }

    /// Whether drawing this one builds everything `other` asks for.
    pub(crate) fn covers(&self, other: &Self) -> bool {
        self.pipeline == other.pipeline
            && self.fades == other.fades
            && (self.seen || !other.seen)
            && (self.casts || !other.casts)
    }
}

/// What the specimens that stand ask `camera`, the player's, and the lights for.
pub(crate) fn warm(world: &mut World, camera: Entity) -> HashSet<Asked> {
    let specimens: Vec<Entity> = world
        .query_filtered::<Entity, With<Specimen>>()
        .iter(world)
        .collect();
    (specimens.into_iter())
        .filter_map(|mesh| Asked::of(world, camera, mesh))
        .collect()
}

/// Every visible mesh that is no specimen, with what it asks `camera` and the lights for.
pub(crate) fn shown(world: &mut World, camera: Entity) -> Vec<(Entity, Asked)> {
    let shown: Vec<Entity> = world
        .query_filtered::<(Entity, &InheritedVisibility), (With<Mesh3d>, Without<Specimen>)>()
        .iter(world)
        .filter(|(_, visibility)| visibility.get())
        .map(|(mesh, _)| mesh)
        .collect();
    (shown.into_iter())
        .filter_map(|mesh| {
            let material = worn(world, mesh)?; // A mesh with no material is not drawn.
            let asked = Asked::of(world, camera, mesh)
                .unwrap_or_else(|| panic!("add {material} to `MATERIALS`"));
            Some((mesh, asked))
        })
        .collect()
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
pub(crate) fn name(world: &World, mesh: Entity) -> Option<&str> {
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

/// The offline game's battle, of two tanks of different kinds, and every plugin that draws in it, on
/// level ground with the construction fixtures, their house one that has windows, before its first frame. No
/// renderer, and the camera stands still.
pub(crate) fn drawn_battle() -> App {
    let mut app = headless_shell();
    let loads = GlbLoads::default();
    app.world_mut()
        .resource_mut::<GltfExtensionHandlers>()
        .0
        .write_blocking()
        .push(Box::new(loads.clone()));
    app.insert_resource(loads);
    let manifest = crate::map::tests::construction_fixture_with("town_house");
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
            crate::sky::plugin,
            crate::view::plugin,
            crate::geometry_lod::plugin,
            crate::ballistics::view_plugin,
            crate::construction::view::plugin,
            crate::construction::view::crumbs::plugin,
            crate::construction::view::wires::plugin,
            crate::ponds::plugin,
            crate::grass::plugin,
            crate::track::view_plugin,
            crate::vfx::plugin,
            crate::damage_cam::pen_cam::materials,
            crate::sight::body_plugin,
            warm_up::glbs::plugin,
        ))
        .insert_resource(Lineup::of_every_shipped_kind());
    let window = Window {
        visible: false,
        ..default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    app.world_mut().spawn((
        PlayerView,
        CameraProfile::Battlefield,
        Transform::from_xyz(30.0, 12.0, 0.0).looking_at(Vec3::new(10.0, 1.0, -4.0), Vec3::Y),
    ));
    finish_plugins(&mut app);
    app
}

/// Run `app` with its clock frozen until the tanks stand with their belts drawn and every kind the
/// lineup fields has its look, by when everything the loading screen waits for has loaded.
pub(crate) fn load(app: &mut App) {
    let started = Instant::now();
    loop {
        app.update();
        let world = app.world_mut();
        let belts = world
            .query_filtered::<(), With<MeshMaterial3d<BeltMaterial>>>()
            .iter(world)
            .count();
        // Two tanks of two belts.
        if belts >= 4 && world.resource::<Looks>().all_made() {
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

/// The game's damage model: every round either tank's weapons load, fired as a tracer from above it,
/// at the other tank and into the sky, where its trail and streak have room to grow. Each is a shot
/// of its own, as a weapon's are: a round with no identity reports no strike, so it marks nothing.
fn fire_every_round(app: &mut App) {
    let world = app.world_mut();
    let tanks: Vec<(Entity, Vec3)> = world
        .query_filtered::<(Entity, &Position), With<Tank>>()
        .iter(world)
        .map(|(tank, position)| (tank, position.0))
        .collect();
    let [first, second] = tanks[..] else {
        panic!("the offline battle stands two tanks, not {}", tanks.len());
    };
    for ((shooter, at), (target, _)) in [(first, second), (second, first)] {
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
}

/// A BATTLE DRAWS NOTHING THE WARM-UP LACKS: every mesh a second of one shows (the ground, the
/// constructions, a tank of every shipped kind at every level of detail, their belts and shadow
/// ribbons, each round with its flash, smoke, trail and streak, and the marks it leaves) has its
/// pipelines among the specimens, and every kind's shoes are baked for the prints. The player relies
/// on it: one that is not there is a freeze, or a missing object, in the middle of a match. Mutant:
/// a module that no longer observes `Add<Rig>`, a specimen made another way than the live mesh, or
/// a warm-up of the lineup's first kind alone.
///
/// AND IT LOADS EACH VIEW GLB ONCE: a second load replaces the scene of every tank that stands, and
/// the player sees its view torn down and built again. Mutant: a module that asks for a label of a
/// glb another asks for whole (`kind::look::ViewGlb`).
///
/// AND EVERY TANK LANDS WHOLE: a surface whose maps have not loaded is not drawn, and the player sees
/// a tank without its plates. Mutant: a map asked for as a tank is dressed.
///
/// Not held here: what a construction draws as it breaks and what a pond, the straw, the damage camera and
/// the Garage draw, which are held against their specimens beside them, and the optic's glass, UI nodes.
#[test]
fn a_battle_draws_nothing_the_warm_up_lacks() {
    use Standing::{Out, Reduced, Whole};
    let mut app = drawn_battle();
    app.update();
    let world = app.world_mut();
    let standing = world.query::<&Tank>().iter(world).count();
    assert_eq!(standing, 0, "the first frame asks, and no tank stands yet");
    let waited_for: Vec<_> = (world.resource::<PresentationLoads>().0.iter())
        .map(|(_, load)| load.clone())
        .collect();
    load(&mut app);
    for (_, look) in app.world().resource::<Looks>().made() {
        assert!(
            crate::track_prints::baked(app.world(), look.shoes()),
            "a kind the lineup fields would bake its shoes in the middle of a match"
        );
    }
    let surfaces = app.world().resource::<Assets<TankSurfaceMaterial>>();
    let maps: Vec<_> = (surfaces.iter())
        .flat_map(|(_, surface)| surface.extension.images())
        .filter(|map| map.path().is_some()) // The stand-in is no file's.
        .collect();
    assert!(!maps.is_empty(), "no look has a surface");
    for map in maps {
        assert!(
            waited_for.contains(&map.clone().untyped()),
            "no tank waits for {:?}, which it wears",
            map.path()
        );
    }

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
    let warm = warm(world, camera);

    start_fixed_clock(&mut app);
    let mut drawn = HashSet::new();
    let mut cold: BTreeMap<String, Option<String>> = BTreeMap::new();
    let settled = crate::sim_tick::ticks(Duration::from_millis(500));
    for tick in 0..settled + crate::sim_tick::seconds(1) {
        if tick == settled {
            fire_every_round(&mut app);
        }
        if tick == settled + crate::sim_tick::seconds(1) / 2 {
            draw_as_met(app.world_mut(), &[Whole, Reduced(0.5), Out]);
        }
        app.update();
        let world = app.world_mut();
        for (mesh, asked) in shown(world, camera) {
            if drawn.insert(asked.clone()) && !warm.iter().any(|specimen| specimen.covers(&asked)) {
                let named = name(world, mesh).map(str::to_owned);
                cold.insert(format!("at tick {tick}: {asked:?}"), named);
            }
        }
    }
    assert!(cold.is_empty(), "no specimen has these: {cold:#?}");
    let loads = app.world().resource::<GlbLoads>().0.lock();
    let loads = loads.expect("no load panics while it counts");
    let rounds = Lineup::of_every_shipped_kind().round_bodies();
    let rounds = (rounds.iter()).flat_map(|body| [body.flight, body.near].map(str::to_owned));
    let tanks = crate::kind::shipped_tanks().map(view_file);
    for glb in rounds.chain(tanks) {
        assert!(loads.contains_key(&glb), "this battle never loaded {glb}");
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

/// The game's damage model: a whole tank of `kind`, its components and shells standing as each of
/// `standings` in turn.
fn as_met(kind: &Kind, standings: &[Standing]) -> DrawnAsMet {
    let volumes = kind.sheet().volumes.iter();
    let components = volumes.filter(|(_, volume)| volume.component().is_some());
    let shells = kind.body().stowed().shells().iter();
    let names = components
        .map(|(name, _)| name)
        .chain(shells.map(|shell| &shell.name))
        .cloned();
    DrawnAsMet {
        standings: names.zip(standings.iter().copied().cycle()).collect(),
        scope: VisualScope::WORLD_EFFECT,
        cut: None,
    }
}

/// The game's damage model: draw each tank as its own ([`as_met`]). The tanks.
fn draw_as_met(world: &mut World, standings: &[Standing]) -> Vec<(Entity, Kind)> {
    let tanks: Vec<(Entity, Kind)> = world
        .query_filtered::<(Entity, &Kind), With<Tank>>()
        .iter(world)
        .map(|(tank, kind)| (tank, kind.share()))
        .collect();
    for (tank, kind) in &tanks {
        world.entity_mut(*tank).insert(as_met(kind, standings));
    }
    tanks
}

/// X DRAWS A TANK AS WHAT A ROUND MEETS OF IT, the game's damage model, and nothing of its own model: every
/// component and shell stands on the tank, one that has none of its shells left shows none, and the
/// shadow is the tank's own. Its tracks are its own belts where they run, on a tank that lands with X
/// down too. The player judges by it what a hit can reach. With X off the tank is as it was. Mutants: a
/// volume that no piece draws; the tank's own plate left over its parts; a piece that casts too; a piece
/// left behind; a track at rest under wheels that turn.
#[test]
fn a_tank_drawn_as_its_damage_model_is_every_part_a_round_meets() {
    let mut app = drawn_battle();
    // Each track's three layers of glass lie on its belt, and the belt's own block of the table places
    // their shoes.
    let tracks_run = |world: &World, tank: Entity| {
        let placed = |node: Entity, table: &Handle<ShaderBuffer>| {
            (world.get::<MeshTag>(node).cloned(), table.clone())
        };
        let (glasses, shoes) = (
            world.resource::<Assets<BeltGlass>>(),
            world.resource::<Assets<BeltMaterial>>(),
        );
        let belts = under(world, tank).into_iter().filter_map(|node| {
            let worn = world.get::<MeshMaterial3d<BeltMaterial>>(node)?;
            Some((node, shoes.get(&worn.0).expect("a belt holds its material")))
        });
        for (belt, worn) in belts {
            let over = world.get::<Children>(belt).into_iter().flatten();
            let over = over.filter_map(|&piece| {
                let glass = world.get::<MeshMaterial3d<BeltGlass>>(piece)?;
                let glass = glasses.get(&glass.0).expect("a piece holds its glass");
                Some(placed(piece, &glass.extension.table))
            });
            let own = placed(belt, &worn.extension.table);
            assert_eq!(over.collect::<Vec<_>>(), vec![own; 3], "{tank}: {belt}");
        }
    };
    let hold = |add: On<Add<Tank>>, kinds: Query<&Kind>, mut commands: Commands| {
        let kind = kinds.get(add.entity).expect("a tank is of a kind");
        (commands.entity(add.entity)).insert(as_met(kind, &[Standing::Whole]));
    };
    app.add_observer(hold);
    load(&mut app);
    app.update();
    let world = app.world_mut();
    let landed: Vec<Entity> = world
        .query_filtered::<Entity, (With<Tank>, With<DrawnAsMet>)>()
        .iter(world)
        .collect();
    assert_eq!(landed.len(), 2, "both landed drawn so");
    for tank in landed {
        tracks_run(app.world(), tank);
        app.world_mut().entity_mut(tank).remove::<DrawnAsMet>();
    }
    app.update();
    // Every mesh of `tank` that the player's view draws, with its material and whether it casts.
    let seen = |app: &mut App, tank: Entity| -> Vec<(Entity, String, bool)> {
        let world = app.world_mut();
        let camera = world
            .query_filtered::<Entity, With<PlayerView>>()
            .single(world)
            .expect("one player's view");
        let nodes: HashSet<Entity> = under(world, tank).into_iter().collect();
        let mut seen: Vec<_> = shown(world, camera)
            .into_iter()
            .filter(|(mesh, asked)| nodes.contains(mesh) && asked.seen)
            .map(|(mesh, _)| {
                let material = worn(world, mesh).expect("a shown mesh wears one");
                (mesh, material, render_policy::casts_shadow(world, mesh))
            })
            .collect();
        seen.sort_unstable();
        seen
    };
    let world = app.world_mut();
    let tanks: Vec<Entity> = world
        .query_filtered::<Entity, With<Tank>>()
        .iter(world)
        .collect();
    let before: HashMap<Entity, _> = (tanks.into_iter())
        .map(|tank| (tank, seen(&mut app, tank)))
        .collect();
    let tanks = draw_as_met(app.world_mut(), &[Standing::Whole]);
    app.update();
    for (tank, kind) in &tanks {
        let (id, shells) = (kind.id(), kind.body().stowed().shells());
        // Each volume by its bodies, a body of armour in its three layers, and each track in as many.
        let geometry = kind.body().geometry();
        let (mut glass, mut parts) = (3 * kind.body().belts().strips().len(), 0);
        for &node in &geometry.ballistic_volumes {
            let node = &geometry.nodes[node];
            let (_, volume) = (kind.sheet().volume_on(&node.name)).expect("a volume");
            match volume.component() {
                Some(_) => parts += node.primitives.len(),
                None => glass += 3 * node.primitives.len(),
            }
        }
        assert!(parts > 0 && glass > 0, "{id}: fixture data");
        for lying in [shells.len(), 0] {
            if lying == 0 {
                let mut tank = app.world_mut().entity_mut(*tank);
                let mut met = tank.get::<DrawnAsMet>().expect("it is on").clone();
                (met.standings).retain(|name, _| shells.iter().all(|shell| shell.name != *name));
                tank.insert(met);
                app.update();
            }
            let drawn = seen(&mut app, *tank);
            let of = |material: &str| {
                let worn = drawn.iter().filter(|(_, worn, _)| worn.contains(material));
                worn.count()
            };
            let counts = (of("PartLook"), of("Glass"), drawn.len());
            let whole = (parts + lying, glass, parts + lying + glass);
            assert_eq!(counts, whole, "{id}, {lying} shells: {drawn:?}");
            assert!(drawn.iter().all(|(_, _, casts)| !casts), "{id}");
            tracks_run(app.world(), *tank);
        }
        app.world_mut().entity_mut(*tank).remove::<DrawnAsMet>();
        app.update();
        assert_eq!(seen(&mut app, *tank), before[tank], "{id}: as it was");
    }
}

/// THE PICTURE OF A HIT DRAWS A CUT TANK AS THE CUT LEFT IT, the game's damage model, and draws nothing of
/// it the warm-up lacks: its armour is none of the whole tank's, every component stands in it, and
/// what the plane goes through shows its cut face. The player sees into the hull by it, and at a
/// match's first hit without a freeze. The camera keeps the depth it has drawn, at which a field ends.
/// Mutants: the whole armour over the cut one; no face; a specimen of the inset's gone.
#[test]
fn a_cut_tank_in_the_picture_of_a_hit_is_what_the_cut_left() {
    let mut app = drawn_battle();
    load(&mut app);
    app.world_mut().spawn(Rig::fixture());
    app.update();
    let world = app.world_mut();
    let (inset, _) = world
        .query::<(Entity, &CameraProfile)>()
        .iter(world)
        .find(|(_, profile)| **profile == CameraProfile::PenCamInset)
        .expect("the warm-up draws as the inset does");
    assert!(world.entity(inset).contains::<MainPassDepth>());
    let warm = warm(world, inset);
    let tanks = draw_as_met(world, &[Standing::Whole]);
    for (tank, kind) in &tanks {
        let mut tank = world.entity_mut(*tank);
        let mut met = tank.get::<DrawnAsMet>().expect("it is on").clone();
        met.scope = VisualScope::PEN_CAM_STAGE;
        let middle = CutPlane {
            out: Vec3::X,
            at: 0.1, // Fixture: through the hull, off its middle.
        };
        met.cut = Some(CutHull::begin(kind.share(), Stance::default(), middle));
        tank.insert(met);
    }
    app.update();
    let world = app.world_mut();
    for (tank, kind) in &tanks {
        let id = kind.id();
        let components = world
            .get::<DrawnAsMet>(*tank)
            .expect("it is on")
            .standings
            .len();
        let nodes: HashSet<Entity> = under(world, *tank).into_iter().collect();
        let (mut glass, mut parts, mut faces) = (0, 0, 0);
        for (mesh, asked) in shown(world, inset) {
            if !asked.seen || !nodes.contains(&mesh) {
                continue;
            }
            let covered = warm.iter().any(|specimen| specimen.covers(&asked));
            assert!(covered, "{id}: no specimen has {asked:?}");
            let worn = worn(world, mesh).expect("a shown mesh wears one");
            if worn.contains("Glass") {
                let of = world.get::<Mesh3d>(mesh).expect("it is a mesh");
                assert_eq!(of.0.path(), None, "{id}: armour of the whole tank");
                glass += 1;
            } else if worn.contains("PartLook") {
                parts += 1;
            } else {
                faces += 1;
            }
        }
        assert!(glass > 0 && faces > 0, "{id}: {glass} glass, {faces} faces");
        assert!(parts >= components, "{id}: {parts} of {components}");
    }
}

/// Everything hanging under `root`, itself included.
pub(crate) fn under(world: &World, root: Entity) -> Vec<Entity> {
    let mut nodes = vec![root];
    let mut next = 0;
    while let Some(&node) = nodes.get(next) {
        nodes.extend(world.get::<Children>(node).into_iter().flatten().copied());
        next += 1;
    }
    nodes
}

/// The paint each surface of `nodes` that wears one is drawn in.
pub(crate) fn paints(world: &World, nodes: &[Entity]) -> Vec<Vec4> {
    let surfaces = world.resource::<Assets<TankSurfaceMaterial>>();
    (nodes.iter())
        .filter_map(|&node| {
            let worn = world.get::<MeshMaterial3d<TankSurfaceMaterial>>(node)?;
            let surface = surfaces.get(&worn.0).expect("a drawn mesh's material");
            let tag = world.get::<MeshTag>(node).expect("a surface has a tag");
            let painted = surface.extension.painted();
            painted.then(|| coat::paint(world, tank_slot::slot_of(tag)))
        })
        .collect()
}

/// The view glb of `tank`, under the asset root.
fn view_file(tank: &str) -> String {
    crate::kind::folder_file(tank, certificate::TrioMember::View.suffix())
}

/// Two shipped kinds that wear different paints.
fn two_paints() -> Lineup {
    let paint = |kind: &Kind| kind.livery().paints()[0].coat;
    let first = (crate::kind::shipped_kinds().next()).expect("a tank folder ships");
    let second = crate::kind::shipped_kinds()
        .find(|kind| paint(kind) != paint(first))
        .expect("the fixture needs two kinds of different paint");
    Lineup::of_each([first, second].map(Kind::share))
}

/// One shipped tank in two of its years.
fn two_years() -> Lineup {
    let every = Lineup::of_every_shipped_kind();
    let years = (every.tanks().find(|years| years.len() > 1))
        .expect("the fixture needs a tank of two years");
    Lineup::of_each(years[..2].iter().map(Kind::share))
}

/// Every road wheel of `tank` is drawn by the two view nodes that one row of its sheet names, the
/// wheel's and its arm's, or a wheel would hang on another's arm. Mutants: an arm looked up by the
/// wheel's place from the front instead of its row, and a node of the sim skeleton, which shares the
/// name, posed in its place.
fn each_wheel_is_drawn_on_its_own_arm(world: &World, tank: Entity, kind: &Kind) {
    let views = crate::track::view::wheel_views(world, tank);
    for side in Side::ALL {
        let stations = kind.running_gear().geometry().stations.get(side);
        assert_eq!(views.get(side).len(), stations.len(), "{side:?}");
        for (station, drawn) in stations.iter().zip(views.get(side)) {
            let declared = &kind.sheet().roadwheels[station.row];
            for (&view, node) in drawn.iter().zip([&declared.node, &declared.arm]) {
                let name = world.get::<Name>(view).map(Name::as_str);
                assert_eq!(name, Some(node.as_str()), "{}: {side:?}", kind.id());
                assert!(
                    world.get::<ViewOf>(view).is_some(),
                    "{}: {node} is posed in the sim skeleton",
                    kind.id()
                );
            }
        }
    }
}

/// EACH TANK IS DRAWN AS ITS OWN KIND, with two kinds in one client's world, of two tanks or of one
/// tank's two years: the parts of its own year and no other's, the meshes of its own file, the shoes
/// its belts repeat, its levels of detail and its paint, and its wheels on the arms its own sheet
/// gives them. The player tells one tank from another by them. Each surface's tag names its own tank,
/// or it would show what another's record says. Mutant: a view resource that holds one tank's, a cache
/// keyed by what two kinds share, a scene handed on with every year's parts, or a dress that drops the
/// tag. What two tanks of one link count or of two track steels would share is held by the tests of
/// `track::belt_draw`: the shipped counts differ, and their steel is one.
#[test]
fn two_kinds_in_one_world_are_each_drawn_as_their_own() {
    for lineup in [two_paints(), two_years()] {
        each_is_drawn_as_its_own(lineup);
    }
}

/// The two tanks a battle of `lineup` stands.
fn each_is_drawn_as_its_own(lineup: Lineup) {
    let mut app = drawn_battle();
    app.insert_resource(lineup);
    load(&mut app);

    let world = app.world_mut();
    let tanks: Vec<(Entity, Kind)> = world
        .query_filtered::<(Entity, &Kind), With<Tank>>()
        .iter(world)
        .map(|(tank, kind)| (tank, kind.share()))
        .collect();
    let ids: HashSet<_> = tanks.iter().map(|(_, kind)| kind.id()).collect();
    assert_eq!(
        (tanks.len(), ids.len()),
        (2, 2),
        "two tanks of two kinds stand"
    );

    let world = app.world();
    let server = world.resource::<AssetServer>();
    // The file an asset was read from; `None` for one made at runtime.
    let file_of = |asset: bevy::asset::UntypedAssetId| {
        let path = server.get_path(asset)?;
        Some(path.path().to_str().expect("an asset path").to_owned())
    };
    for (tank, kind) in &tanks {
        let id = kind.id();
        let own = Some(view_file(&id.tank));
        let nodes = under(world, *tank);
        let named: HashSet<&str> = (nodes.iter())
            .filter_map(|&node| world.get::<Name>(node).map(Name::as_str))
            .collect();
        for (parts, stand) in [(&kind.parts().has, true), (&kind.parts().lacks, false)] {
            for part in parts {
                assert_eq!(named.contains(part.as_str()), stand, "{id}: {part}");
            }
        }
        each_wheel_is_drawn_on_its_own_arm(world, *tank, kind);
        let look = world.get::<Look>(*tank).expect("a shown tank has its look");
        let slot = (world.get::<tank_slot::Slot>(*tank)).expect("a shown tank holds a slot");
        let slot = slot.index();
        let levels = certificate::load(&crate::assets::asset_root(), &id.tank).chains;

        let (mut belts, mut reduced, mut rows) = (0, 0, 0);
        for &node in &nodes {
            if let Some(mesh) = world.get::<Mesh3d>(node)
                && let Some(file) = file_of(mesh.0.id().untyped())
            {
                assert_eq!(Some(file), own, "{id}: a mesh it is drawn with");
            }
            if world
                .get::<MeshMaterial3d<TankSurfaceMaterial>>(node)
                .is_some()
            {
                let tag = (world.get::<MeshTag>(node)).expect("a surface has a tag");
                assert_eq!(tank_slot::slot_of(tag), slot, "{id}: whose part it is");
            }
            if let Some(level) = world.get::<GeometryLodLevel>(node) {
                let chain = level.chain();
                let certified = levels.get(chain.key());
                assert_eq!(
                    certified.map(|certified| certified.radius_m),
                    Some(chain.chain().radius_m),
                    "{id}: `{}`, a level's chain, is its own certificate's",
                    chain.key()
                );
                // Its own row, or it wears its paint off along another shape's edges.
                if level.level() > 0
                    && let Some(tag) = world.get::<MeshTag>(node)
                {
                    let source = world.get::<ChildOf>(node).expect("a far shape has one");
                    let source = (world.get::<MeshTag>(source.parent())).expect("as its far shape");
                    let row = source.value + level.level() as u32;
                    assert_eq!(tag.value, row, "{id}: `{}`", chain.key());
                    rows += 1;
                }
                reduced += 1;
            }
            if let Some(belt) = world.get::<ShoeBelt>(node) {
                let shoes = belt.shoes().id();
                assert_eq!(file_of(shoes.untyped()), own, "{id}: its belts' shoes");
                assert_eq!(
                    shoes,
                    look.shoes().id(),
                    "{id}: one track for look and belts"
                );
                belts += 1;
            }
        }
        assert_eq!(belts, 2, "{id}: a belt a side");
        assert!(reduced > 0, "{id}: no level of detail stands");
        assert!(rows > 0, "{id}: no far shape has a tag");

        let paint = kind.livery().paints()[0].coat;
        let drawn = paints(world, &nodes);
        assert!(
            !drawn.is_empty() && drawn.iter().all(|&drawn| drawn == paint),
            "{id}: its painted surfaces wear its own livery's first paint"
        );
    }
}
