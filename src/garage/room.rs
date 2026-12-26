//! The Garage's room: the numbers it is lit, laid out and walked by ([`FILE`], which says what each
//! means), its floor and its lamps. It stands at the world's origin, in `render_policy`'s Garage
//! channel.
//!
//! The file is written in the axes of the room's Blender scene, which its header explains. A lamp's
//! places become the game's as they are read ([`Place`]); the stand and the walk are kept in the
//! file's plan and turned by their readers ([`in_game`]).

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::assets::PresentationLoads;
use crate::flow::{Flow, FlowScoped};
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::{LightProfile, VisualScope};
use crate::vfx::billboard::smoothstep;
use crate::warm_up;
use crate::world::{MapEncoding, required_map};

pub(super) const FILE: &str = "assets/garage/room.ron";
/// The floor's pack, cut by `scripts/encode-terrain-ktx2.sh`.
const FLOOR: &str = "garage/concrete_floor_damaged_01/concrete_floor_damaged_01";
/// Resolution: half-metre squares, so the fade held by the floor's vertices shows no facet.
const FLOOR_CUTS: u32 = 47;
/// Resolution: Bevy ends a lamp's light at this distance, metres. Far enough past the room to take
/// at most a fiftieth of it anywhere on the walk.
const LAMP_RANGE: f32 = 40.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Room {
    lamps: Vec<Lamp>,
    pub(super) exposure_ev100: Sourced<f32>,
    pub(super) bounce: Bounce,
    floor: Floor,
    pub(super) stand: Stand,
    pub(super) walk: Walk,
    pub(super) drag: Sourced<(f32, f32)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    name: String,
    place: Sourced<Place>,
    aim: Sourced<Place>,
    lumens: Sourced<f32>,
    kelvin: Sourced<f32>,
    /// Degrees across.
    full: Sourced<f32>,
    /// Degrees across.
    cone: Sourced<f32>,
    /// Metres.
    radius: Sourced<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bounce {
    up: Sourced<Tint>,
    level: Sourced<Tint>,
    down: Sourced<Tint>,
    nits: Sourced<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Floor {
    /// Metres.
    repeat: Sourced<f32>,
    tint: Sourced<Tint>,
    /// Metres.
    fade: Sourced<Span>,
}

/// In metres and degrees.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stand {
    place: Sourced<Spot>,
    faces: Sourced<f32>,
    pub(super) half_width: Sourced<f32>,
    pub(super) ahead: Sourced<f32>,
    pub(super) height: Sourced<f32>,
}

/// In metres and degrees.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Walk {
    pub(super) x: Sourced<Span>,
    pub(super) y: Sourced<Span>,
    pub(super) height: Sourced<Span>,
    pub(super) looks_at: Sourced<Place>,
    clear: Sourced<f32>,
    pub(super) lens: Sourced<f32>,
    pub(super) opening: Sourced<(f32, f32, f32)>,
}

/// A spot on the floor, in the file's plan.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "(f32, f32)")]
struct Spot(Vec2);

impl TryFrom<(f32, f32)> for Spot {
    type Error = &'static str;

    fn try_from((x, y): (f32, f32)) -> Result<Self, Self::Error> {
        let spot = Vec2::new(x, y);
        (spot.is_finite().then_some(Self(spot))).ok_or("a spot is two finite metres")
    }
}

/// A place of the file, in the game's axes.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "(f32, f32, f32)")]
pub(super) struct Place(pub(super) Vec3);

impl TryFrom<(f32, f32, f32)> for Place {
    type Error = &'static str;

    fn try_from((x, y, z): (f32, f32, f32)) -> Result<Self, Self::Error> {
        let place = in_game(x, y, z);
        (place.is_finite().then_some(Self(place))).ok_or("a place is three finite metres")
    }
}

/// The file's `(x, y, z)`, X right, Y into the building and Z up, in the game's axes.
pub(super) fn in_game(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, -y)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "(f32, f32)")]
pub(super) struct Span {
    pub(super) low: f32,
    pub(super) high: f32,
}

impl TryFrom<(f32, f32)> for Span {
    type Error = &'static str;

    fn try_from((low, high): (f32, f32)) -> Result<Self, Self::Error> {
        (low.is_finite() && high.is_finite() && low < high)
            .then_some(Self { low, high })
            .ok_or("a span is two finite numbers, the lower first")
    }
}

/// Linear Rec.709.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "(f32, f32, f32)")]
struct Tint([f32; 3]);

impl TryFrom<(f32, f32, f32)> for Tint {
    type Error = &'static str;

    fn try_from((r, g, b): (f32, f32, f32)) -> Result<Self, Self::Error> {
        ([r, g, b]
            .iter()
            .all(|part| part.is_finite() && *part >= 0.0))
        .then_some(Self([r, g, b]))
        .ok_or("a colour is three finite amounts of light, none below zero")
    }
}

impl Tint {
    fn color(self) -> Color {
        let [r, g, b] = self.0;
        Color::linear_rgb(r, g, b)
    }
}

impl Bounce {
    pub(super) fn light(&self, images: &mut Assets<Image>) -> EnvironmentMapLight {
        let [up, level, down] = [self.up, self.level, self.down].map(|tint| tint.0.color());
        EnvironmentMapLight::hemispherical_gradient(images, up, level, down)
            .with_intensity(self.nits.0)
    }
}

pub(super) fn get() -> &'static Room {
    static ROOM: LazyLock<Room> = LazyLock::new(|| {
        let room: Room = from_shipped_str(FILE, include_str!("../../assets/garage/room.ron"))
            .unwrap_or_else(|error| panic!("{error}"));
        room.check();
        room
    });
    &ROOM
}

impl Stand {
    /// How a tank on the stand is turned, in the game's axes.
    pub(super) fn turned(&self) -> Quat {
        Quat::from_rotation_y(self.faces.0.to_radians())
    }

    /// The point `height` metres over the tank's place, in the game's axes.
    pub(super) fn over(&self, height: f32) -> Vec3 {
        in_game(self.place.0.0.x, self.place.0.0.y, height)
    }
}

impl Room {
    /// The corner of a box round a tank on the stand that crowds the walk, in the file's plan. From the
    /// stand's place the box reaches `ahead` the way the tank faces, `astern` behind it and
    /// `half_width` to each side, metres.
    pub(super) fn crowding_corner(&self, ahead: f32, astern: f32, half_width: f32) -> Option<Vec2> {
        let nose = self.stand.turned() * Vec3::NEG_Z;
        let nose = Vec2::new(nose.x, -nose.z);
        let side = nose.perp() * half_width;
        [nose * ahead, nose * -astern]
            .into_iter()
            .flat_map(|end| [end + side, end - side])
            .map(|corner| self.stand.place.0.0 + corner)
            .find(|&corner| self.crowds_the_walk(corner))
    }

    /// Whether a tank with a point over `at`, in the file's plan, ends nearer the walk than
    /// `walk.clear`.
    pub(super) fn crowds_the_walk(&self, at: Vec2) -> bool {
        self.walk.inside(at) < self.walk.clear.0
    }

    fn check(&self) {
        for lamp in &self.lamps {
            assert!(
                0.0 < lamp.full.0 && lamp.full.0 < lamp.cone.0 && lamp.cone.0 < 180.0,
                "{FILE}: {}: needs 0 < full < cone < 180 degrees",
                lamp.name
            );
            assert!(
                BLACK_BODIES.contains(&lamp.kelvin.0),
                "{FILE}: {}: kelvin must lie in {BLACK_BODIES:?}, where its colour law holds",
                lamp.name
            );
            assert!(
                lamp.lumens.0.is_finite()
                    && lamp.lumens.0 > 0.0
                    && lamp.radius.0.is_finite()
                    && lamp.radius.0 >= 0.0
                    && lamp.place.0.0 != lamp.aim.0.0,
                "{FILE}: {}: needs positive lumens, a radius, and an aim away from its place",
                lamp.name
            );
        }
        let (stand, walk) = (&self.stand, &self.walk);
        let (along, up) = self.drag.0;
        for (field, size) in [
            ("bounce.nits", self.bounce.nits.0),
            ("floor.repeat", self.floor.repeat.0),
            ("floor.fade", self.floor.fade.0.low),
            ("stand.half_width", stand.half_width.0),
            ("stand.ahead", stand.ahead.0),
            ("stand.height", stand.height.0),
            ("walk.clear", walk.clear.0),
            ("walk.lens", walk.lens.0),
            ("drag", along),
            ("drag", up),
        ] {
            assert!(
                size.is_finite() && size > 0.0,
                "{FILE}: {field} must be finite and positive"
            );
        }
        assert!(
            self.exposure_ev100.0.is_finite() && stand.faces.0.is_finite(),
            "{FILE}: exposure_ev100 and stand.faces must be finite"
        );
        assert!(
            walk.lens.0 < 180.0,
            "{FILE}: walk.lens must be under 180 degrees"
        );
        let looks_at = walk.looks_at.0.0;
        assert!(
            walk.inside(Vec2::new(looks_at.x, -looks_at.z)) > 0.0,
            "{FILE}: walk.looks_at must lie inside the walk"
        );
        assert!(
            super::eye::Eye::on(walk, walk.opening.0).is_some(),
            "{FILE}: walk.opening must lie on the walk: on an edge of its x and y, between its \
             heights"
        );
        if let Some(corner) = self.crowding_corner(stand.ahead.0, 0.0, stand.half_width.0) {
            panic!(
                "{FILE}: stand.ahead and stand.half_width reach {corner:.2} of the plan, nearer the \
                 walk than walk.clear; move the walk or the stand"
            );
        }
    }
}

/// Where the colour law below holds, in kelvin.
const BLACK_BODIES: std::ops::RangeInclusive<f32> = 1667.0..=25_000.0;

/// The colour of a black body at `kelvin`, linear Rec.709 at luminance 1, so a lamp's colour leaves
/// its lumens alone. The chromaticity is the cubic fit of Kim et al. 2002 (US 7024034).
fn black_body(kelvin: f32) -> Color {
    let t = 1000.0 / kelvin;
    let x = if kelvin < 4000.0 {
        ((-0.2661239 * t - 0.2343589) * t + 0.8776956) * t + 0.179910
    } else {
        ((-3.025847 * t + 2.1070379) * t + 0.2226347) * t + 0.240390
    };
    let y = if kelvin < 2222.0 {
        ((-1.1063814 * x - 1.3481102) * x + 2.1855583) * x - 0.20219683
    } else if kelvin < 4000.0 {
        ((-0.9549476 * x - 1.3741859) * x + 2.09137) * x - 0.16748867
    } else {
        ((3.081758 * x - 5.873387) * x + 3.75113) * x - 0.37001483
    };
    let xyz = Vec3::new(x / y, 1.0, (1.0 - x - y) / y);
    // XYZ to linear Rec.709, IEC 61966-2-1.
    Color::linear_rgb(
        Vec3::new(3.2404542, -1.5371385, -0.4985314).dot(xyz),
        Vec3::new(-0.969266, 1.8760108, 0.041556).dot(xyz),
        Vec3::new(0.0556434, -0.2040259, 1.0572252).dot(xyz),
    )
}

/// The floor, made at startup so that its maps are among what the loading screen waits for and the
/// warm-up draws it.
#[derive(Resource)]
struct FloorLook {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_observer(show_specimen)
        .add_systems(Startup, make_floor)
        .add_systems(OnEnter(Flow::Lobby), (lay_floor, light_lamps));
}

fn make_floor(
    server: Res<AssetServer>,
    mut loads: ResMut<PresentationLoads>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let room = get();
    let mut map = |kind: &str, encoding| {
        let path = format!("{FLOOR}_{kind}.ktx2");
        Some(required_map(&server, &mut loads, &path, encoding))
    };
    // Occlusion, roughness and metalness, in red, green and blue.
    let arm = map("arm", MapEncoding::Linear);
    let material = materials.add(StandardMaterial {
        base_color: room.floor.tint.0.color(),
        base_color_texture: map("diff", MapEncoding::Srgb),
        normal_map_texture: map("nor_gl", MapEncoding::Linear),
        occlusion_texture: arm.clone(),
        metallic_roughness_texture: arm,
        metallic: 1.0,
        perceptual_roughness: 1.0,
        // Its vertices thin it into the dark: opaque, its sheen would end at an edge.
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let mesh = meshes.add(floor_mesh(&room.floor, room.stand.over(0.0)));
    commands.insert_resource(FloorLook { mesh, material });
}

/// A square of floor about `middle`, its maps laid by place.
fn floor_mesh(floor: &Floor, middle: Vec3) -> Mesh {
    let Span { low, high } = floor.fade.0;
    let mut mesh = Plane3d::default()
        .mesh()
        .size(2.0 * high, 2.0 * high)
        .subdivisions(FLOOR_CUTS)
        .build();
    let places = (mesh.attribute(Mesh::ATTRIBUTE_POSITION))
        .and_then(|places| places.as_float3())
        .expect("a plane is built with positions");
    let laid: Vec<[f32; 2]> = (places.iter())
        .map(|[x, _, z]| {
            [
                (x + middle.x) / floor.repeat.0,
                (z + middle.z) / floor.repeat.0,
            ]
        })
        .collect();
    let thinned: Vec<[f32; 4]> = (places.iter())
        .map(|[x, _, z]| [1.0, 1.0, 1.0, 1.0 - smoothstep(low, high, x.hypot(*z))])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, laid);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, thinned);
    mesh.generate_tangents()
        .expect("a plane is an indexed triangle list with normals and the UVs laid above");
    mesh
}

fn lay_floor(floor: Res<FloorLook>, mut commands: Commands) {
    commands.spawn((
        Name::new("Garage floor"),
        FlowScoped(Flow::Lobby),
        VisualScope::GARAGE_SHADOWLESS,
        Mesh3d(floor.mesh.clone()),
        MeshMaterial3d(floor.material.clone()),
        Transform::from_translation(get().stand.over(0.0)),
    ));
}

fn light_lamps(mut commands: Commands) {
    for lamp in &get().lamps {
        commands.spawn((
            Name::new(lamp.name.clone()),
            FlowScoped(Flow::Lobby),
            LightProfile::GarageLamp,
            SpotLight {
                color: black_body(lamp.kelvin.0),
                intensity: lamp.lumens.0,
                range: LAMP_RANGE,
                radius: lamp.radius.0,
                inner_angle: lamp.full.0.to_radians() / 2.0,
                outer_angle: lamp.cone.0.to_radians() / 2.0,
                // Whatever the player's Shadow distance: it is the sun's alone, OFF included.
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_translation(lamp.place.0.0).looking_at(lamp.aim.0.0, Vec3::Y),
        ));
    }
}

/// The floor's specimen for the warm-up. The warm-up draws in the player's view, whose pipelines are
/// the Garage's (`camera::window_view`).
fn show_specimen(add: On<Add<warm_up::Rig>>, floor: Res<FloorLook>, mut commands: Commands) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::BAKED_CASTER);
    warm_up::show(&mut commands, group, &floor.mesh, &floor.material);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tank turned on the stand is kept off the walk by the corners of its box, which come nearer an
    /// edge than its ends and sides do. The player relies on it: a hull that crowds the walk comes into
    /// the eye. Mutant: a box measured along the tank's two centre lines.
    #[test]
    fn a_turned_tank_is_kept_off_the_walk_by_its_corners() {
        let file = include_str!("../../assets/garage/room.ron");
        let square = "faces: (180.0";
        assert!(file.contains(square), "fixture: {square}");
        // FIXTURE: 4 m before the place, 5 m behind and 2.2 m to each side stand square in the
        // shipped room. Turned by 20 degrees a stern corner lies 5 sin 20 + 2.2 cos 20 = 3.78 m
        // aside of the place, where the walk's edge is 3.2 m off, while the middles of that side
        // and end lie 2.07 m and 1.71 m aside.
        for (faces, crowds) in [(square, false), ("faces: (200.0", true)] {
            let room: Room = from_shipped_str(FILE, &file.replacen(square, faces, 1))
                .unwrap_or_else(|error| panic!("{error}"));
            let corner = room.crowding_corner(4.0, 5.0, 2.2);
            assert_eq!(corner.is_some(), crowds, "{faces}: {corner:?}");
        }
    }
}
