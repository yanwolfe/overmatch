//! What stands in the Garage besides its tank: every mesh of `assets/garage/room.glb`, in the material it
//! wears there, drawn while the [`Side`] it belongs to does not stand between the eye and the tank. The
//! yard's ground and the rain in the doorway are two of them ([`yard`]).
//!
//! The file is asked for at startup, whole, and read in the frame it lands, before the warm-up stands
//! its rig (`crate::warm_up`). `scripts/garage/export.sh` writes it.

use std::collections::{BTreeMap, HashMap};

use bevy::asset::AssetTrackingSystems;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh};
use bevy::pbr::Lightmap;
use bevy::pbr::gltf::standard_material_from_gltf_material;
use bevy::prelude::*;

use super::eye::{self, Eye};
use super::room::{self, Hall, Pack, in_file};
use super::yard::{self, RainMaterial, YardMaterial};
use crate::assets::{PresentationLoads, asset_root, required_loaded};
use crate::flow::{Flow, FlowScoped};
use crate::render_policy::VisualScope;
use crate::warm_up;
use crate::world::{MapEncoding, MapTiling, required_map};

const GLB: &str = "garage/room.glb";

/// What the room is made of while its file loads.
#[derive(Resource)]
struct Asked {
    glb: Handle<Gltf>,
    /// The maps of its surface packs, by material.
    packs: BTreeMap<&'static str, Maps>,
    light: Handle<Image>,
    yard: Handle<YardMaterial>,
    rain: Handle<RainMaterial>,
}

struct Maps {
    colour: Handle<Image>,
    normal: Handle<Image>,
    /// Occlusion, roughness and metalness, in red, green and blue.
    arm: Handle<Image>,
    /// What the colour is multiplied by.
    gain: f32,
}

/// Every mesh of the room, once its file has landed. Held through every Battle, some 44 MB of graphics
/// memory (DERIVED), for the specimens: a change of the settings in a match raises a rig there.
#[derive(Resource)]
pub(super) struct Building {
    pieces: Vec<Piece>,
    /// What falls on every surface of the room, as the luminance a white one would have, cd/m²: the
    /// baked lamps' light and the night's whole, of the live lamps' what comes back off the room.
    light: Handle<Image>,
}

struct Piece {
    name: String,
    side: Side,
    mesh: Handle<Mesh>,
    worn: Worn,
}

#[derive(Clone)]
enum Worn {
    Solid(Handle<StandardMaterial>),
    /// It shines, and stands round a lamp it must not shade.
    Glowing(Handle<StandardMaterial>),
    Yard(Handle<YardMaterial>),
    Rain(Handle<RainMaterial>),
}

/// Where a piece of the room hangs or stands.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(super) enum Side {
    Left,
    Right,
    Back,
    /// With the yard that shows through its doorway.
    Front,
    /// The boards over the left of the hall, on their purlins and rafters.
    LeftSlope,
    RightSlope,
    /// The rest of the trusses, with the lamps that hang from them.
    Ties,
    Floor,
}

impl Side {
    /// By the first word of a mesh's name in the room's file, as `scripts/garage/parts.py` lists them.
    fn of(mesh: &str) -> Option<Self> {
        Some(match mesh.split_once(' ')?.0 {
            "left" => Self::Left,
            "right" => Self::Right,
            "back" => Self::Back,
            "front" => Self::Front,
            "left-slope" => Self::LeftSlope,
            "right-slope" => Self::RightSlope,
            "ties" => Self::Ties,
            "floor" => Self::Floor,
            _ => return None,
        })
    }

    /// Whether it is drawn for an eye at `place`: each for one on the hall's side of its inner face.
    /// `sides_drawn` of `scripts/garage/export_room.py` says the same, for what the file holds.
    pub(super) fn drawn(self, hall: &Hall, place: Vec3) -> bool {
        let at = in_file(place);
        match self {
            Self::Left => at.x > hall.x.0.low,
            Self::Right => at.x < hall.x.0.high,
            Self::Front => at.y > hall.y.0.low,
            Self::Back => at.y < hall.y.0.high,
            Self::LeftSlope => at.z < hall.slope(at.x - hall.x.0.low),
            Self::RightSlope => at.z < hall.slope(hall.x.0.high - at.x),
            Self::Ties => at.z < hall.ties.0.0,
            Self::Floor => true,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_plugins(yard::plugin)
        .add_observer(show_specimens)
        .add_systems(Startup, ask)
        .add_systems(
            PreUpdate,
            read.after(AssetTrackingSystems)
                .run_if(not(resource_exists::<Building>)),
        )
        .add_systems(
            Update,
            build
                .run_if(in_state(Flow::Lobby))
                .run_if(resource_exists::<Building>)
                .run_if(not(any_with_component::<Side>)),
        )
        .add_systems(
            Update,
            open_up
                .after(build)
                .after(eye::look)
                .run_if(in_state(Flow::Lobby)),
        );
}

fn ask(
    server: Res<AssetServer>,
    mut loads: ResMut<PresentationLoads>,
    mut yards: ResMut<Assets<YardMaterial>>,
    mut rains: ResMut<Assets<RainMaterial>>,
    mut commands: Commands,
) {
    let files = room::files();
    files.verify(&asset_root());
    let glb = server.load(GLB);
    loads.0.push((GLB.to_owned(), glb.clone().untyped()));
    let packs = (files.packs.iter())
        .map(|(material, pack)| (material.as_str(), Maps::ask(pack, &server, &mut loads)))
        .collect();
    let light = "garage/light.ktx2";
    commands.insert_resource(Asked {
        glb,
        packs,
        light: required_map(
            &server,
            &mut loads,
            light,
            MapEncoding::Linear,
            MapTiling::Stretched,
        ),
        yard: yards.add(YardMaterial::ask(&server, &mut loads)),
        rain: rains.add(RainMaterial::ask(&server, &mut loads)),
    });
}

impl Maps {
    fn ask(pack: &Pack, server: &AssetServer, loads: &mut PresentationLoads) -> Self {
        let mut map = |kind: &str, encoding| {
            let path = format!("{}_{kind}.ktx2", pack.maps);
            required_map(server, loads, &path, encoding, MapTiling::Repeat)
        };
        Self {
            colour: map("diff", MapEncoding::Srgb),
            normal: map("nor_gl", MapEncoding::Linear),
            arm: map("arm", MapEncoding::Linear),
            gain: pack.gain.0,
        }
    }

    /// Put on `bare`, the material as the room's file has it.
    fn on(&self, bare: StandardMaterial) -> StandardMaterial {
        StandardMaterial {
            base_color: Color::linear_rgb(self.gain, self.gain, self.gain),
            base_color_texture: Some(self.colour.clone()),
            normal_map_texture: Some(self.normal.clone()),
            occlusion_texture: Some(self.arm.clone()),
            metallic_roughness_texture: Some(self.arm.clone()),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            ..bare
        }
    }
}

/// Read the room's file, once it has landed.
fn read(
    asked: Res<Asked>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    gltf_materials: Res<Assets<GltfMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    const LOADED: &str = "a loaded file's assets are in their stores";
    if !required_loaded(&server, GLB, &asked.glb) {
        return;
    }
    let glb = gltfs.get(&asked.glb).expect(LOADED);
    let worn: HashMap<_, _> = (glb.named_materials.iter())
        .map(|(name, material)| {
            let bare = gltf_materials.get(material).expect(LOADED);
            (material, asked.worn(name, bare, &mut materials))
        })
        .collect();
    let pieces = (glb.meshes.iter())
        .map(|mesh| gltf_meshes.get(mesh).expect(LOADED))
        .flat_map(|mesh| {
            mesh.primitives
                .iter()
                .map(move |primitive| (&mesh.name, primitive))
        })
        .map(|(mesh, primitive)| Piece {
            name: format!("Garage {mesh}"),
            side: Side::of(mesh).unwrap_or_else(|| {
                panic!("{GLB}: {mesh}: its first word names no side of the room")
            }),
            mesh: primitive.mesh.clone(),
            worn: (primitive.material.as_ref())
                .and_then(|material| worn.get(material))
                .unwrap_or_else(|| panic!("{GLB}: {mesh}: wears no named material"))
                .clone(),
        });
    commands.insert_resource(Building {
        pieces: pieces.collect(),
        light: asked.light.clone(),
    });
    commands.remove_resource::<Asked>();
}

impl Asked {
    /// The `material` of the room's file as the game draws it: `bare` is all the file says of it.
    fn worn(
        &self,
        material: &str,
        bare: &GltfMaterial,
        materials: &mut Assets<StandardMaterial>,
    ) -> Worn {
        match material {
            "yard" => return Worn::Yard(self.yard.clone()),
            "rain" => return Worn::Rain(self.rain.clone()),
            _ => {}
        }
        let bare = standard_material_from_gltf_material(bare);
        if bare.emissive != LinearRgba::BLACK {
            let glow = room::get().glow.get(material).unwrap_or_else(|| {
                panic!(
                    "{}: glow.{material}: missing, and {GLB} has things that shine in it; say how \
                     bright",
                    room::FILE
                )
            });
            return Worn::Glowing(materials.add(StandardMaterial {
                emissive: glow.light(),
                // As cd/m²: exposed like the light that falls on things.
                emissive_exposure_weight: 1.0,
                ..bare
            }));
        }
        Worn::Solid(materials.add(match self.packs.get(material) {
            Some(maps) => maps.on(bare),
            None => bare,
        }))
    }
}

impl Building {
    /// Give `entity` what draws `piece`: the one that stands and its specimen alike.
    fn draw(&self, piece: &Piece, entity: &mut EntityCommands) {
        entity.insert(Mesh3d(piece.mesh.clone()));
        match &piece.worn {
            Worn::Solid(material) | Worn::Glowing(material) => entity.insert((
                MeshMaterial3d(material.clone()),
                Lightmap {
                    image: self.light.clone(),
                    ..default()
                },
            )),
            Worn::Yard(material) => entity.insert(MeshMaterial3d(material.clone())),
            Worn::Rain(material) => entity.insert(MeshMaterial3d(material.clone())),
        };
    }
}

fn build(building: Res<Building>, mut commands: Commands) {
    for piece in &building.pieces {
        let scope = match piece.worn {
            Worn::Solid(_) => VisualScope::GARAGE_SOLID,
            Worn::Glowing(_) | Worn::Yard(_) | Worn::Rain(_) => VisualScope::GARAGE_SHADOWLESS,
        };
        let mut standing = commands.spawn((
            Name::new(piece.name.clone()),
            piece.side,
            FlowScoped(Flow::Lobby),
            scope,
            Transform::IDENTITY,
        ));
        building.draw(piece, &mut standing);
    }
}

/// Open the room on the side the eye looks from.
fn open_up(eye: Res<Eye>, mut pieces: Query<(&Side, &mut Visibility)>) {
    let (hall, place) = (room::get().hall(), eye.pose().translation);
    for (side, mut visibility) in &mut pieces {
        visibility.set_if_neq(if side.drawn(hall, place) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Every piece's specimen for the warm-up, which draws in the player's view: its pipelines are the
/// Garage's (`camera::window_view`), and a solid's shadow is drawn there for a lamp as here.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    building: Option<Res<Building>>,
    mut commands: Commands,
) {
    let building =
        building.expect("a rig stands once all that loads has landed, and `read` is first");
    let solids = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let shadowless = warm_up::group(&mut commands, add.entity, VisualScope::BAKED_CASTER);
    for piece in &building.pieces {
        let group = match piece.worn {
            Worn::Solid(_) => solids,
            Worn::Glowing(_) | Worn::Yard(_) | Worn::Rain(_) => shadowless,
        };
        let mut specimen = commands.spawn((warm_up::specimen(), ChildOf(group)));
        building.draw(piece, &mut specimen);
    }
}
