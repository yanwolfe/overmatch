//! The game's damage-model view, game state only.
//!
//! The damage camera's specimens for the warm-up ([`crate::warm_up`]): one of every pipeline the
//! corner, the kill cam's lesson and the x-ray draw a record with; a
//! tank's damage model in the player's view is the tank viewer's (`crate::tank_viewer::damage_model`).
//! Three things choose a mesh's pipeline, and each is the live draw's:
//!
//! - its camera's view key: the player's camera draws its own specimens, and the inset's are drawn
//!   by one that the live one's own function builds ([`stage::inset_camera`]);
//! - its vertex layout: the rounds' meshes, and a mesh made as the stage's own are;
//! - its material's type, blend and key: every pass of the stage's, and the materials of the rounds' scenes.

use bevy::prelude::*;

use super::material::Pass;
use super::stage::{self, Workshop};
use super::{form, hud};
use crate::render_policy::VisualScope;
use crate::warm_up::{self, Authored};

/// The cameras the damage camera draws with, each compiling pipelines of its own.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum View {
    /// The player's camera: the kill cam's lesson and the x-ray's record.
    Player,
    /// The corner's inset camera.
    Inset,
}

/// Put the damage camera's specimens under the warm-up's rig, and the camera that draws those the
/// player's does not.
pub(super) fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    mut shop: Workshop,
    mut commands: Commands,
) {
    let rounds = glbs.near_rounds(shop.meshes());
    draw(&mut commands, add.entity, &rounds, &mut shop);
}

/// Spawn under `rig` a specimen of every pipeline the damage camera draws `rounds` and its own meshes with, in each
/// [`View`], and the inset's camera.
fn draw(commands: &mut Commands, rig: Entity, rounds: &[Authored], shop: &mut Workshop) {
    let image = hud::corner_image(shop.images(), UVec2::new(16, 10));
    let camera = stage::inset_camera(image, true);
    commands.spawn((View::Inset, camera, ChildOf(rig)));
    let passes = Pass::ALL.map(|pass| (pass, shop.meshes().add(form::specimen(pass))));
    let (_, material) = shop.bodies();
    let (_, strokes, light) = shop.strokes();
    for (view, scope) in [
        (View::Player, VisualScope::WORLD_EFFECT),
        (View::Inset, VisualScope::PEN_CAM_STAGE),
    ] {
        let group = warm_up::group(commands, rig, scope);
        commands.entity(group).insert(view);
        for Authored { mesh, material } in rounds {
            warm_up::show(commands, group, mesh, material);
        }
        for (pass, mesh) in &passes {
            warm_up::show(commands, group, mesh, &material(*pass));
        }
        warm_up::show(commands, group, &strokes, &light);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::HashSet;

    use bevy::ecs::query::QueryFilter;
    use bevy::ecs::system::RunSystemOnce;

    use super::super::form::Forms;
    use super::super::light::LightMaterial;
    use super::super::material::BodyMaterial;
    use super::super::plan::tests::{Library, Record};
    use super::super::{Behind, Corner, Exhibit, Exhibits, Showing, Surface};
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::render_policy::{self, CameraProfile};
    use crate::tank_viewer::Painting;
    use crate::warm_up::Pipeline;
    use bevy::render::storage::ShaderBuffer;

    /// A pipeline as a camera compiles it: the camera's view and the mesh's share.
    pub type Drawn = (View, Pipeline);

    /// Every mesh `F` admits in a live `world`, as `view` draws it.
    pub fn drawn<F: QueryFilter>(world: &mut World, view: View) -> HashSet<Drawn> {
        let mut meshes = world.query_filtered::<Entity, (With<Mesh3d>, F)>();
        meshes
            .iter(world)
            .map(|mesh| (view, pipeline(world, mesh)))
            .collect()
    }

    /// The pipeline of the drawn mesh `entity`. A material the warm-up does not know fails here.
    fn pipeline(world: &World, entity: Entity) -> Pipeline {
        Pipeline::of::<BodyMaterial>(world, entity)
            .or_else(|| Pipeline::of::<LightMaterial>(world, entity))
            .or_else(|| Pipeline::of::<StandardMaterial>(world, entity))
            .expect("the damage camera draws a material with no specimen: add it to `warm::draw`")
    }

    /// The real [`draw`] over a `round` in a default material, its
    /// scopes and profiles resolved; the player's camera stands beside it.
    fn bench(round: &Mesh) -> App {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            render_policy::plugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<ShaderBuffer>()
        .init_asset::<BodyMaterial>()
        .init_asset::<LightMaterial>()
        .insert_resource(Forms::blank());
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(round.clone());
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let rounds = [Authored { mesh, material }];
        let lay = move |mut commands: Commands, mut shop: Workshop| {
            let rig = commands.spawn(Transform::IDENTITY).id();
            draw(&mut commands, rig, &rounds, &mut shop);
        };
        world.run_system_once(lay).unwrap();
        app.world_mut().spawn((
            View::Player,
            CameraProfile::Battlefield,
            Camera::default(),
            Projection::default(),
        ));
        app.update();
        app
    }

    /// Every specimen, with the view of its group.
    fn specimens(world: &mut World) -> Vec<(View, Entity)> {
        let mut meshes = world.query_filtered::<(Entity, &ChildOf), With<Mesh3d>>();
        meshes
            .iter(world)
            .map(|(mesh, group)| (*world.get::<View>(group.parent()).unwrap(), mesh))
            .collect()
    }

    /// Every camera that draws, with its view.
    fn cameras(world: &mut World) -> Vec<(Entity, View)> {
        let mut cameras = world.query::<(Entity, &View, &Camera)>();
        cameras
            .iter(world)
            .filter(|(.., camera)| camera.is_active)
            .map(|(entity, view, _)| (entity, *view))
            .collect()
    }

    /// Everything [`draw`]'s cameras draw of its specimens when the round's mesh is `round`, in a default material.
    pub fn warmed(round: &Mesh) -> HashSet<Drawn> {
        let mut app = bench(round);
        let world = app.world_mut();
        let specimens = specimens(world);
        let mut warmed = HashSet::new();
        for (camera, view) in cameras(world) {
            for &(_, mesh) in &specimens {
                if render_policy::reaches(world, camera, mesh) {
                    warmed.insert((view, pipeline(world, mesh)));
                }
            }
        }
        warmed
    }

    /// Each specimen is drawn by its own view's cameras and by no other, and each view has one that
    /// draws. The warm-up relies on it: a specimen no camera draws holds the loading screen until the
    /// game stops, and one that another view draws compiles a pipeline no frame uses.
    #[test]
    fn each_specimen_is_drawn_by_its_own_view() {
        let mesh = Mesh::from(Cuboid::default());
        let mut app = bench(&mesh);
        let world = app.world_mut();
        let specimens = specimens(world);
        let cameras = cameras(world);
        for (view, mesh) in specimens {
            assert!(cameras.iter().any(|(_, of)| *of == view), "{view:?}");
            for &(camera, of) in &cameras {
                let drawn = render_policy::reaches(world, camera, mesh);
                assert_eq!(drawn, of == view, "a {view:?} specimen by a {of:?} camera");
            }
        }
    }

    /// Everything the stage draws of a hit, however it is told, is among the specimens. The player relies on it: what is not
    /// freezes the match at its first hit. Mutant: a pass without a specimen; a cut's faces of another layout than the
    /// bodies; a painted inside of another than its specimen.
    #[test]
    fn everything_the_stage_draws_is_in_the_warm_up() {
        let round = Mesh::from(Cuboid::default());
        let warm = warmed(&round);
        let mut app = bench(&round);
        app.add_plugins(bevy::world_serialization::WorldSerializationPlugin)
            .insert_resource(Lineup::of_every_shipped_kind());
        super::super::presentation(&mut app);
        let world = app.world_mut();
        world.run_system_once(form::forge).unwrap();
        let spawn = |mut commands: Commands, mut shop: Workshop| {
            stage::spawn(&mut commands, &mut shop);
        };
        world.run_system_once(spawn).unwrap();
        let begin = |record: Record| {
            let exhibit = Exhibit::begin(record.kind, &record.report, record.plan);
            (record.stem, exhibit)
        };
        let painted = |record: Record| {
            let behind = Behind::Painted(Painting::shipped(record.kind));
            (
                record.stem,
                Exhibit::on_page(record.kind, &record.report, behind),
            )
        };
        let corner = Library::load().records.into_iter().map(begin);
        let page = Library::load().records.into_iter().take(1).map(painted);
        for (turn, (stem, exhibit)) in corner.chain(page).enumerate() {
            let way = exhibit.plan.way;
            while exhibit.telling.told().is_none() {
                std::thread::yield_now();
            }
            world.resource_mut::<Exhibits>().0 = vec![exhibit];
            world.resource_mut::<Corner>().showing = Some(Showing {
                record: 0,
                turn,
                c: 0.0,
                opacity: 1.0,
                scale: 1.0,
                surface: Surface::Corner,
            });
            world.run_system_once(stage::rebuild).unwrap();
            let mut drawers = world.query_filtered::<(Entity, &Visibility), With<stage::Drawer>>();
            let shown: Vec<Entity> = (drawers.iter(world))
                .filter(|(_, visibility)| **visibility != Visibility::Hidden)
                .map(|(drawer, _)| drawer)
                .collect();
            assert!(!shown.is_empty(), "{stem}: no tank");
            for drawer in shown {
                let asked = (View::Inset, pipeline(world, drawer));
                assert!(warm.contains(&asked), "{stem}, {way:?}: {asked:?}");
            }
        }
        let mut light =
            world.query_filtered::<(Entity, &ChildOf), With<MeshMaterial3d<LightMaterial>>>();
        let light: Vec<Entity> = (light.iter(world))
            .filter(|(_, on)| world.entity(on.parent()).contains::<stage::Stage>())
            .map(|(light, _)| light)
            .collect();
        let [light] = light[..] else {
            panic!("the stage has one drawing of light, not {}", light.len());
        };
        assert!(warm.contains(&(View::Inset, pipeline(world, light))));
    }
}
