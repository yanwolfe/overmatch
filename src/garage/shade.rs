//! The soft dark patch under the Garage's tank: what the tank keeps of the room's light from the floor.
//! That light lies in the room's files, made with no tank there ([`super::building`]), and is taken as
//! even from above, so the tank hides of it what it hides of the open sky
//! ([`contact_shade`](crate::contact_shade)). The patch takes the same share of what a live lamp lays on
//! the floor beside the tank, though nothing stands before that lamp; the shadows of those lamps are the
//! game's own.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use bevy::shape::BoundingVolume;
use bevy::world_serialization::WorldInstanceReady;

use super::stand::OnStand;
use crate::contact_shade::{self, ContactShade};
use crate::kind::Kind;
use crate::kind::look::WITH_ITS_SCENE;
use crate::render_policy::VisualScope;
use crate::tank_slot::{self, Frame, Slot};
use crate::warm_up;

/// Resolution: metres from the floor to the patch: over the tops of the rails let into the floor, 6 mm up
/// in room.glb, by enough for depth to tell them apart.
const OFF_THE_FLOOR: f32 = 0.008;

/// The patch under a tank.
#[derive(Component)]
pub(super) struct Shade;

/// What every patch is drawn with.
#[derive(Resource)]
struct Shades {
    /// A square metre, face up.
    square: Handle<Mesh>,
    material: Handle<ShadeMaterial>,
}

/// Black, as strongly as the tank in the slot of the mesh's tag hides the sky from the floor.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct ShadeMaterial {
    #[storage(152, read_only)]
    contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    #[sampler(154)]
    contact_blocks: Handle<Image>,
}

impl Material for ShadeMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/garage_shade.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<ShadeMaterial>::default())
        .add_observer(lay)
        .add_observer(show_specimen)
        .add_systems(Startup, cut);
}

fn cut(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ShadeMaterial>>,
    mut commands: Commands,
) {
    commands.insert_resource(Shades {
        square: meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5))),
        material: materials.add(ShadeMaterial {
            contact_table: contact_shade::TABLE,
            contact_blocks: contact_shade::BLOCKS,
        }),
    });
}

/// As the scene of the tank on the stand lands: lay the patch under it.
fn lay(
    ready: On<WorldInstanceReady>,
    stands: Query<(&Kind, Option<&Slot>), With<OnStand>>,
    shades: Res<Shades>,
    contact: Res<ContactShade>,
    mut commands: Commands,
) {
    let Ok((kind, slot)) = stands.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let slot = slot.expect(WITH_ITS_SCENE);
    let ground = contact.ground(kind);
    let floor = -kind.running_gear().geometry().hull_rest_y;
    let middle = Vec3::from(ground.center()).with_y(floor + OFF_THE_FLOOR);
    let size = (Vec3::from(ground.half_size()) * 2.0).with_y(1.0);
    commands.entity(ready.entity).with_child((
        Name::new("Garage shade"),
        Shade,
        VisualScope::GARAGE_SHADOWLESS,
        // Under the armour too, whose tank is hidden.
        Visibility::Visible,
        Mesh3d(shades.square.clone()),
        MeshMaterial3d(shades.material.clone()),
        tank_slot::tag(slot, Frame::Hull, 0),
        Transform::from_translation(middle).with_scale(size),
    ));
}

/// The patch's specimen for the warm-up, which draws in the player's view: its pipelines are the
/// Garage's (`camera::window_view`).
fn show_specimen(add: On<Add<warm_up::Rig>>, shades: Res<Shades>, mut commands: Commands) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::BAKED_CASTER);
    warm_up::show(&mut commands, group, &shades.square, &shades.material);
}
