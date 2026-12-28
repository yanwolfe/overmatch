//! What the Garage's doorway shows: the yard at night in one mesh, and the rain on the quad that fills
//! the opening. Their light is their own: no lamp of the game reaches them, and none of it reaches the
//! tank. The numbers are the room's ([`room`]), the drawing is their shaders'
//! (`assets/shaders/garage_yard.wesl`, `assets/shaders/garage_rain.wesl`).

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::room;
use crate::assets::PresentationLoads;
use crate::checked::Positive;
use crate::world::{MapEncoding, MapTiling, required_map};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<YardMaterial>::default(),
        MaterialPlugin::<RainMaterial>::default(),
    ));
}

/// The ground before the doors and the painted card it ends at, with the night mirrored in its puddles.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct YardMaterial {
    #[uniform(0)]
    params: YardParams,
    #[texture(1)]
    #[sampler(3)]
    yard: Handle<Image>,
    /// Read through the yard's sampler.
    #[texture(2)]
    night: Handle<Image>,
}

/// What each lane means is said in the shader, whose block has the same lanes in the same order.
#[derive(ShaderType, Clone, Debug)]
struct YardParams {
    card: Vec4,
    doorway: Vec3,
    far: f32,
    smear: Vec2,
    ring_cells: Vec2,
    ring_rates: Vec2,
    yard_white: f32,
    night_white: f32,
    sky: f32,
    houses: f32,
    wind: f32,
    ring: f32,
    ring_wide: f32,
}

impl YardMaterial {
    pub(super) fn ask(server: &AssetServer, loads: &mut PresentationLoads) -> Self {
        let mut picture =
            |path| required_map(server, loads, path, MapEncoding::Srgb, MapTiling::Stretched);
        Self {
            params: YardParams::shipped(),
            yard: picture("garage/yard.ktx2"),
            night: picture("garage/night.ktx2"),
        }
    }
}

impl YardParams {
    fn shipped() -> Self {
        let (yard, puddles) = (room::get().yard(), &room::get().puddles);
        let white = &room::files().white;
        let (across, up) = (yard.card_x.0, yard.card_z.0);
        let (left, right, top) = yard.doorway.0;
        Self {
            card: Vec4::new(
                across.low,
                across.high - across.low,
                up.low,
                up.high - up.low,
            ),
            doorway: Vec3::new(left, right, top.0),
            far: yard.far.0.0,
            smear: puddles.smear.0.0,
            ring_cells: puddles.ring_cells.0.0,
            ring_rates: puddles.ring_rates.0.0,
            yard_white: white.yard.0,
            night_white: white.night.0,
            sky: puddles.sky.0.0,
            houses: puddles.houses.0.0,
            wind: puddles.wind.0.0,
            ring: puddles.ring.0.0,
            ring_wide: puddles.ring_wide.0.0,
        }
    }
}

impl Material for YardMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/garage_yard.wesl".into()
    }

    /// Its shader cuts it by the doorway. Cut-outs are drawn after what is solid too, so the walls and the
    /// tank spare it every pixel they cover.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.0)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The rain past the doorway and the drips off its lintel.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct RainMaterial {
    #[uniform(0)]
    params: RainParams,
    #[texture(1)]
    #[sampler(2)]
    rain: Handle<Image>,
}

/// What each lane means is said in the shader, whose block has the same lanes in the same order.
#[derive(ShaderType, Clone, Debug)]
struct RainParams {
    planes: Vec4,
    widened: Vec4,
    thinned: Vec4,
    lamp: Vec3,
    lamp_near: f32,
    lamp_glow: Vec3,
    speed: f32,
    sky_glow: Vec3,
    lean: f32,
    tile: Vec2,
    drip_shows: Vec2,
    top: f32,
    hides: f32,
}

impl RainMaterial {
    pub(super) fn ask(server: &AssetServer, loads: &mut PresentationLoads) -> Self {
        let path = "garage/rain.ktx2";
        Self {
            params: RainParams::shipped(),
            rain: required_map(server, loads, path, MapEncoding::Linear, MapTiling::Repeat),
        }
    }
}

impl RainParams {
    fn shipped() -> Self {
        let room = room::get();
        let rain = &room.rain;
        let by_plane = |planes: [Positive; 4]| Vec4::from(planes.map(|plane| plane.0));
        let (lamp, lamp_glow) = room.rain_by_lamp();
        let shows = rain.drip_shows.0;
        Self {
            planes: by_plane(rain.planes.0),
            widened: by_plane(rain.widened.0),
            thinned: Vec4::from(rain.thinned.0.map(|share| share.0)),
            lamp: room::in_file(lamp),
            lamp_near: rain.lamp_near.0.0,
            lamp_glow,
            speed: rain.speed.0.0,
            sky_glow: room.rain_by_night(),
            lean: rain.lean.0.0,
            tile: room.rain_tile(),
            drip_shows: Vec2::new(shows.low, shows.high),
            top: room.yard().doorway.0.2.0,
            hides: rain.hides.0.0,
        }
    }
}

impl Material for RainMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/garage_rain.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfx::gpu_layout_tests::{rust_lanes, shader, wgsl_lanes};

    /// The two shaders read the lanes the game writes. Nothing else holds the two declarations
    /// together: a lane added, dropped or moved on one side alone turns every later number into
    /// another. Mutant: two lanes of one type swapped in the shader.
    #[test]
    fn the_shaders_read_the_lanes_the_game_writes() {
        for (written, file, block) in [
            (
                rust_lanes(&YardParams::shipped()),
                "garage_yard.wesl",
                "YardParams",
            ),
            (
                rust_lanes(&RainParams::shipped()),
                "garage_rain.wesl",
                "RainParams",
            ),
        ] {
            let read: Vec<String> = (wgsl_lanes(&shader(file), block).into_iter())
                .map(|(lane, _)| lane)
                .collect();
            assert_eq!(written, read, "{file}");
        }
    }
}
