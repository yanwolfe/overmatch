//! The game's damage-model view, game state only.
//!
//! The damage camera's specimens for the warm-up ([`crate::warm_up`]): one of every pipeline the
//! corner, the kill cam's lesson and the x-ray draw a record with, and of the tank in the corner; a
//! tank's damage model in the player's view is the tank viewer's (`crate::tank_viewer::damage_model`).
//! Three things choose a mesh's pipeline, and each is the live draw's:
//!
//! - its camera's view key: the player's camera draws its own specimens, and the inset's are drawn
//!   by cameras that the live one's own function builds ([`stage::inset_camera`]), one in each
//!   projection a frame gives it. Both draw all of the inset's: the tank as built in the slice's
//!   projection, a cut face in the other, a few pipelines that no frame uses;
//! - its vertex layout: a mesh of each layout in the tank's view glb, the rounds' meshes, and the
//!   shapes the stage makes itself;
//! - its material's type, blend and key: materials made by the functions that dress the live views.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::fields::{self, FieldsMaterial};
use super::material::GlowMaterial;
use super::potency::Potency;
use super::stage;
use crate::render_policy::VisualScope;
use crate::tank_viewer::DamageSpecimens;
use crate::warm_up::{self, Authored};

/// The cameras the damage camera draws with, each compiling pipelines of its own.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum View {
    /// The player's camera: the kill cam's lesson and the x-ray's record.
    Player,
    /// The corner's inset camera.
    Inset,
}

/// What the damage camera draws that it does not make itself.
struct Sources {
    /// One of the tanks' meshes of each layout, their LOD rungs included.
    tank: Vec<Handle<Mesh>>,
    /// The tanks' scenes, one mesh of each layout and material.
    authored: Vec<Authored>,
    /// The rounds' scenes, likewise.
    rounds: Vec<Authored>,
}

/// The stores the specimens are made in.
#[derive(SystemParam)]
pub(super) struct Stores<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    glows: ResMut<'w, Assets<GlowMaterial>>,
    volumes: ResMut<'w, Assets<FieldsMaterial>>,
}

/// Put the damage camera's specimens under the warm-up's rig, and the cameras that draw those the
/// player's does not.
pub(super) fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    models: DamageSpecimens,
    mut stores: Stores,
    mut commands: Commands,
) {
    let meshes = &stores.meshes;
    let sources = Sources {
        tank: glbs.tank_layouts(meshes),
        authored: glbs.tank(meshes),
        rounds: glbs.near_rounds(meshes),
    };
    draw(&mut commands, add.entity, &sources, &models, &mut stores);
}

/// Spawn under `rig` a specimen of every pipeline the damage camera draws `sources`, their damage
/// models and its own shapes with, in each [`View`], and the inset's cameras.
fn draw(
    commands: &mut Commands,
    rig: Entity,
    sources: &Sources,
    models: &DamageSpecimens,
    stores: &mut Stores,
) {
    for lens in [
        Projection::Perspective(default()),
        Projection::Orthographic(OrthographicProjection::default_3d()),
    ] {
        let camera = stage::inset_camera(&mut stores.images, true, lens);
        commands.spawn((View::Inset, camera, ChildOf(rig)));
    }
    let [player, inset] = [
        (View::Player, VisualScope::WORLD_EFFECT),
        (View::Inset, VisualScope::PEN_CAM_STAGE),
    ]
    .map(|(view, scope)| {
        let group = warm_up::group(commands, rig, scope);
        commands.entity(group).insert(view);
        group
    });

    for Authored { mesh, material } in &sources.authored {
        warm_up::show(commands, inset, mesh, material);
    }
    models.show(commands, inset, &sources.tank, &mut stores.meshes);

    let piece = stores.meshes.add(Tetrahedron::default());
    let glow = GlowMaterial::additive(LinearRgba::BLACK, 0.0);
    let glow = stores.glows.add(glow);
    let lines = [
        stores.meshes.add(Cylinder::default()),
        stores.meshes.add(Torus::default()),
    ];
    // No field is drawn, so any crew face serves.
    let volume = fields::volume(&Potency::of_crew_face(1.0), None);
    let volume = stores.volumes.add(volume);
    let bounds = stores.meshes.add(Cuboid::default());
    for group in [player, inset] {
        // The round, and the pieces of its burst in its material.
        for Authored { mesh, material } in &sources.rounds {
            for mesh in [mesh, &piece] {
                warm_up::show(commands, group, mesh, material);
            }
        }
        for line in &lines {
            warm_up::show(commands, group, line, &glow);
        }
        warm_up::show(commands, group, &bounds, &volume);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::HashSet;
    use std::mem::{Discriminant, discriminant};

    use bevy::ecs::query::QueryFilter;
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::battle_mode::Lineup;
    use crate::render_policy::{self, CameraProfile};
    use crate::tank_viewer::{Glass, PartLook, damage_model};
    use crate::warm_up::Pipeline;

    /// A pipeline as a camera compiles it: the camera's view, its lens's kind and the mesh's share.
    pub type Drawn = (View, Discriminant<Projection>, Pipeline);

    /// Every mesh `F` admits in a live `world`, as `view` draws it through `lens`.
    pub fn drawn<F: QueryFilter>(
        world: &mut World,
        view: View,
        lens: &Projection,
    ) -> HashSet<Drawn> {
        let mut meshes = world.query_filtered::<Entity, (With<Mesh3d>, F)>();
        meshes
            .iter(world)
            .map(|mesh| (view, discriminant(lens), pipeline(world, mesh)))
            .collect()
    }

    /// The pipeline of the drawn mesh `entity`. A material the warm-up does not know fails here.
    fn pipeline(world: &World, entity: Entity) -> Pipeline {
        Pipeline::of::<GlowMaterial>(world, entity)
            .or_else(|| Pipeline::of::<FieldsMaterial>(world, entity))
            .or_else(|| Pipeline::of::<StandardMaterial>(world, entity))
            .or_else(|| Pipeline::of::<Glass>(world, entity))
            .or_else(|| Pipeline::of::<PartLook>(world, entity))
            .expect("the damage camera draws a material with no specimen: add it to `warm::draw`")
    }

    /// The real [`draw`] over a tank that is `tank` and a `round`, both in a default material, its
    /// scopes and profiles resolved; the player's camera stands beside it.
    fn bench(tank: &Mesh, round: &Mesh) -> App {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            bevy::world_serialization::WorldSerializationPlugin,
            render_policy::plugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<GlowMaterial>()
        .init_asset::<FieldsMaterial>()
        .insert_resource(Lineup::of_every_shipped_kind())
        .add_plugins(damage_model);
        app.update();
        let world = app.world_mut();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let (tank, round) = (meshes.add(tank.clone()), meshes.add(round.clone()));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let authored = |mesh| Authored {
            mesh,
            material: material.clone(),
        };
        let sources = Sources {
            tank: vec![tank.clone()],
            authored: vec![authored(tank)],
            rounds: vec![authored(round)],
        };
        let lay = move |mut commands: Commands, models: DamageSpecimens, mut stores: Stores| {
            let rig = commands.spawn(Transform::IDENTITY).id();
            draw(&mut commands, rig, &sources, &models, &mut stores);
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

    /// Every camera that draws, with its view and its lens's kind.
    fn cameras(world: &mut World) -> Vec<(Entity, View, Discriminant<Projection>)> {
        let mut cameras = world.query::<(Entity, &View, &Camera, &Projection)>();
        cameras
            .iter(world)
            .filter(|(_, _, camera, _)| camera.is_active)
            .map(|(entity, view, _, lens)| (entity, *view, discriminant(lens)))
            .collect()
    }

    /// Everything [`draw`]'s cameras draw of its specimens when every mesh of the tank is `tank` and
    /// the round's is `round`, in a default material.
    pub fn warmed(tank: &Mesh, round: &Mesh) -> HashSet<Drawn> {
        let mut app = bench(tank, round);
        let world = app.world_mut();
        let specimens = specimens(world);
        let mut warmed = HashSet::new();
        for (camera, view, lens) in cameras(world) {
            for &(_, mesh) in &specimens {
                if render_policy::reaches(world, camera, mesh) {
                    warmed.insert((view, lens, pipeline(world, mesh)));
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
        let mut app = bench(&mesh, &mesh);
        let world = app.world_mut();
        let specimens = specimens(world);
        let cameras = cameras(world);
        for (view, mesh) in specimens {
            assert!(cameras.iter().any(|(_, of, _)| *of == view), "{view:?}");
            for &(camera, of, _) in &cameras {
                let drawn = render_policy::reaches(world, camera, mesh);
                assert_eq!(drawn, of == view, "a {view:?} specimen by a {of:?} camera");
            }
        }
    }
}
