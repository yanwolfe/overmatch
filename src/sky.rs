//! The match's sky: its sun, the analytic environment light, and what the weather left on the ground.
//! A map lists several ([`listed`], both sides); how each looks is the client's, and the world is drawn
//! under one, [`Sky`]. A network client's follows its Battle (`world::relight`).
//!
//! The environment is filtered once a sky and shared by battlefield views, and those that paint their own
//! background draw the sky ([`draw_sky`]) at the fill's one luminance. All of them are drawn at the sky
//! file's exposure and contrast ([`expose_battlefield_views`]), through its haze
//! ([`haze_battlefield_views`]). Each [`Bake`] holds the sky in world orientation ([`world_direction`]), so
//! its glow lies on the side the key light comes from. See `.agents/docs/design/map-surroundings.md` for
//! the design.

use std::{
    f32::consts::{PI, TAU},
    num::NonZeroU8,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
};

use bevy::camera::{ClearColorConfig, Exposure};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::Skybox;
use bevy::pbr::generate::{
    GeneratorBindGroups, GeneratorPipelines, RenderEnvironmentMap, filtering_system,
};
use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::ColorGrading;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::ShaderCacheError;
use serde::Deserialize;

use crate::assets::require_text;
use crate::checked::{Amount, Finite, Positive, Share, Tint};
use crate::curve::{self, CURVE};
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::{CameraProfile, LightProfile};
use crate::terrain_blend::mean;
use crate::vfx::billboard::smoothstep;
use crate::vfx::noise::{fbm, value_noise};

pub(crate) mod listed;
use listed::SkyTurn;

/// Every sky the map lists, in its order. All are read when the first is asked for, so a bad one is
/// refused before play whichever a match picks.
static SKIES: LazyLock<Vec<Admitted>> = LazyLock::new(|| load(&crate::assets::asset_root()));

fn load(root: &Path) -> Vec<Admitted> {
    let folder = crate::map::map_dir(root).join("view/sky");
    let sky = |name| {
        let look = Lighting::load(&folder.join(name).with_extension("ron"));
        let ground = mean::albedo(root, look.ground_weather());
        look.admitted(name, ground)
    };
    (listed::names().iter())
        .map(|name| sky(name.as_str()))
        .collect()
}

/// A sky with what follows from it alone.
struct Admitted {
    name: &'static str,
    look: Lighting,
    toward_sun: Vec3,
    land: LandLight,
    /// What level land sends up, LINEAR radiance as a share of `Lighting::sky_intensity_cd_m2`.
    sent_up: Vec3,
    /// [`Sky::on_faces`].
    on_faces: [Vec3; 6],
}

/// The sky the world is drawn under, one of its map's.
#[derive(Resource, Clone, Copy)]
pub(crate) struct Sky(&'static Admitted);

impl PartialEq for Sky {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

/// A client's before it has a Battle, and an offline run's: the one a capture plan names, else the first
/// listed.
impl Default for Sky {
    fn default() -> Self {
        Self::of(SkyTurn::asked().unwrap_or(SkyTurn::FIRST))
    }
}

impl Sky {
    /// The sky of a Battle fought under `turn`.
    pub(crate) fn of(turn: SkyTurn) -> Self {
        Self(&SKIES[turn.place()])
    }

    /// Skies that are none of the map's list and unlike each other, with the look of its first.
    #[cfg(test)]
    pub(crate) fn others<const N: usize>() -> [Self; N] {
        std::array::from_fn(|_| Self(&load(&crate::assets::asset_root()).leak()[0]))
    }

    /// As its map lists it.
    pub(crate) fn name(self) -> &'static str {
        self.0.name
    }

    /// Unit vector pointing FROM the scene TOWARD the sun: the one direction the key light and the sky it
    /// is baked into share.
    pub(crate) fn toward_sun(self) -> Vec3 {
        self.0.toward_sun
    }

    /// What the weather left on the ground.
    pub(crate) fn ground_weather(self) -> GroundWeather {
        self.0.look.ground_weather()
    }

    /// The light on open land.
    pub(crate) fn land_light(self) -> LandLight {
        self.0.land
    }

    /// The light on level ground, which a lit view-only mass shares with the ground it rose from.
    pub(crate) fn level_ground_light(self) -> GroundLight {
        self.0.land.on_level_ground()
    }

    /// The luminance a white matt face shows by the light of the sky and the land alone, cd/m², for faces
    /// that look toward +X, −X, +Y, −Y, +Z and −Z: what a mass lit in its own shader takes in place of the
    /// environment map.
    pub(crate) fn on_faces(self) -> [Vec3; 6] {
        self.0.on_faces
    }

    /// The sun as ONE definition, so the armor sandbox's overlay-layer copy
    /// (`sandbox::spawn_overlay_light`) cannot drift from the light the world actually uses. Shadow
    /// casting is the caller's call — the overlay light must not cast.
    pub(crate) fn sun_light(self) -> DirectionalLight {
        DirectionalLight {
            color: self.0.look.sun_colour(),
            illuminance: self.0.look.sun_illuminance_lux.0.0,
            shadow_normal_bias: SUN_SHADOW_NORMAL_BIAS,
            ..default()
        }
    }

    /// Where the sun sits. Only the ROTATION reaches the shader — bevy fits the shadow cascades around the
    /// camera, not around the light's position — so the authored stand-off is purely so the entity reads
    /// sensibly in debug views.
    pub(crate) fn sun_transform(self) -> Transform {
        Transform::from_translation(self.toward_sun() * self.0.look.sun_debug_distance_m.0.0)
            .looking_at(Vec3::ZERO, Vec3::Y)
    }

    fn bake(self, bake: Bake) -> Image {
        bake_cubemap(&self.0.look.under(self.toward_sun()), bake)
    }

    /// Both of its cube maps.
    pub(crate) fn cube_maps(self) -> CubeMaps {
        CubeMaps {
            light: self.light(),
            drawn: self.bake(Bake::Drawn),
        }
    }

    /// Its [`Bake::Light`].
    fn light(self) -> Image {
        self.bake(Bake::Light {
            sent_up: self.0.sent_up,
        })
    }

    /// What filters the light on the world out of `source`, its [`Bake::Light`].
    fn filter(self, source: Handle<Image>) -> impl Bundle {
        (
            Name::new("Sky light filter"),
            GeneratedEnvironmentMapLight {
                environment_map: source,
                intensity: self.0.look.sky_intensity_cd_m2.0.0,
                ..default()
            },
        )
    }

    /// The sky behind a view, from `picture`, its [`Bake::Drawn`], at the fill's luminance: one number for
    /// the sky's light and its look.
    fn skybox(self, picture: Handle<Image>) -> Skybox {
        Skybox {
            image: Some(picture),
            brightness: self.0.look.sky_intensity_cd_m2.0.0,
            rotation: Quat::IDENTITY,
        }
    }
}

/// A sky's two cube maps, one for each [`Bake`].
pub(crate) struct CubeMaps {
    light: Image,
    drawn: Image,
}

/// Put `sky` over a world that stands under another: its sun, the sky behind the views from `maps`, and the
/// haze and exposure they take from [`Sky`]. A view keeps the old sky's light until the new one's is
/// filtered: with none it would draw with other pipelines.
pub(crate) fn lay(world: &mut World, sky: Sky, maps: CubeMaps) {
    world.insert_resource(sky);
    let mut lights = world.query::<(&LightProfile, &mut DirectionalLight, &mut Transform)>();
    for (profile, mut light, mut pose) in lights.iter_mut(world) {
        if *profile == LightProfile::BattlefieldSun {
            let sun = sky.sun_light();
            (light.color, light.illuminance) = (sun.color, sun.illuminance);
            *pose = sky.sun_transform();
        }
    }
    let mut images = world.resource_mut::<Assets<Image>>();
    let [light, drawn] = [maps.light, maps.drawn].map(|map| images.add(map));
    world.insert_resource(DrawnSky(sky.skybox(drawn)));
    let filter = world.spawn(sky.filter(light)).id();
    let before = world.remove_resource::<SkyLight>();
    if let Some(SkyLight::Filtering(unfinished)) = before {
        world.despawn(unfinished);
    }
    world.insert_resource(SkyLight::Filtering(filter));
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lighting {
    /// Sun elevation above the horizon, degrees. A low one shows relief: at a grazing angle a normal-mapped
    /// bump swings from lit to self-shadowed across centimetres, where a high sun lights every ripple alike.
    /// Its long shadows are also cover and a range cue.
    sun_elevation_deg: Sourced<Positive>,
    /// Sun azimuth, degrees from +X toward +Z.
    sun_azimuth_deg: Sourced<Finite>,
    /// The sun's light on a face turned to it, lux, before its colour takes its share: each channel keeps
    /// that of `sun_srgb`.
    sun_illuminance_lux: Sourced<Positive>,
    /// Sun colour. A strongly orange key would tint the albedo readings the gunner uses to tell surfaces
    /// apart.
    sun_srgb: Sourced<[Share; 3]>,
    /// The sky's luminance where a colour below is 1, cd/m². Its light fills the shadows, and gives metals
    /// something to reflect: a fully metallic surface has no diffuse response.
    sky_intensity_cd_m2: Sourced<Positive>,
    sun_debug_distance_m: Sourced<Positive>,
    zenith_linear: Sourced<Tint>,
    haze_linear: Sourced<Tint>,
    glow_linear: Sourced<Tint>,
    glow_exponent: Sourced<NonZeroU8>,
    glow_strength: Sourced<Share>,
    /// How the sky goes over from the haze's colour at the horizon to the zenith's: by the sine of the height to
    /// this power. A half hugs the haze to the horizon, where a low sun's sky keeps its warmth; 1 is an overcast's
    /// even climb.
    climbs: Sourced<Positive>,
    cloud: Cloud,
    /// How bright the battlefield's light is drawn: an exposure value at ISO 100, one stop darker for
    /// each one more.
    exposure_ev100: Sourced<Finite>,
    /// How many stops of the curve one stop of that light becomes, from middle grey ([`curve::contrast`]).
    contrast: Sourced<Positive>,
    /// How far off haze leaves land a twentieth of its contrast, the least an eye tells apart.
    visibility_m: Sourced<Positive>,
    /// How wet the ground is, 0 dry to 1 soaked: what the weather before the match left in it. Rain in
    /// the match would be a value of its own.
    ground_wetness: Sourced<Share>,
    /// How much of the winter's snow is left, 0..=1.
    snow_left: Sourced<Share>,
}

/// A sky's cloud: a flat sheet of rolls that lie side by side, which crowd toward the horizon.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cloud {
    /// How much brighter than the sky about it the clearest place is, and the darkest darker, as a share of it.
    depth: Sourced<Share>,
    /// How many rolls lie side by side over as much land as the sheet hangs high.
    rolls: Sourced<Positive>,
    /// How many times as long as it is wide a roll is.
    long: Sourced<Positive>,
    /// The way it lies, degrees from +X toward +Z.
    lies_deg: Sourced<Finite>,
    /// How far it bends to its sides, over its width.
    bends: Sourced<Amount>,
    /// How many bends lie over its width: under one it bends whole, and over one it is torn.
    bends_per_width: Sourced<Positive>,
    /// How far off the sheet meets the horizon, in times the height it hangs at: the farther, the more its rolls
    /// crowd there.
    ends: Sourced<Positive>,
}

impl Cloud {
    /// How much of the cloud shows at a height whose sine is `up`, 0..=1.
    fn shows(up: f32) -> f32 {
        // Resolution: where it begins to show and shows whole. Lower, its rolls crowd finer than a texel of the
        // bake, and haze hides them.
        const SHOWS: [f32; 2] = [0.01, 0.18];
        smoothstep(SHOWS[0], SHOWS[1], up)
    }

    /// How clear the cloud is toward world direction `dir`, `up` its sine over the horizon: -1 at its darkest and
    /// 1 at its clearest.
    fn clears(&self, dir: Vec3, up: f32) -> f32 {
        // Resolution: how far an octave of the noise is turned off the last one's lattice, and how many times
        // finer it is: no whole number, so that no two lattices line up.
        const TURN_RAD: f32 = 0.57;
        const FINER: f32 = 2.03;
        // Resolution: the noise all but never comes to its ends. So many times over, it reaches `depth` at one
        // place in forty (DERIVED).
        const REACHES: f32 = 1.86;
        // Resolution: which cloud of its kind this is. Any number serves.
        const SEED: u32 = 2;

        let at = dir.xz() / (up + 1.0 / self.ends.0.0) * self.rolls.0.0;
        let along = Vec2::from_angle(self.lies_deg.0.0.to_radians());
        let p = Vec2::new(along.dot(at) / self.long.0.0, along.perp_dot(at));
        let bent =
            [1, 2].map(|way| 2.0 * value_noise(p * self.bends_per_width.0.0, SEED + way) - 1.0);
        let p = p + self.bends.0.0 * Vec2::from_array(bent);
        let roll = 2.0 * fbm(p, SEED, TURN_RAD, FINER) - 1.0;
        (REACHES * roll).clamp(-1.0, 1.0)
    }
}

/// What a view lays its light on the screen with.
type Exposed = (
    Option<&'static Exposure>,
    Option<&'static ColorGrading>,
    Option<&'static Tonemapping>,
);

impl Lighting {
    fn load(path: &Path) -> Self {
        let text = require_text(path, "restore it, or take its name off the map's skies.ron");
        Self::parse(&path.display().to_string(), &text).unwrap_or_else(|error| {
            panic!("{error}; sky: author every required field with valid values and provenance")
        })
    }

    fn parse(file: &str, text: &str) -> Result<Self, String> {
        let data: Self = from_shipped_str(file, text)?;
        let refuse = |field: &str, fix: &str| Err(format!("{file}: {field}: {fix}"));
        if data.sun_elevation_deg.0.0 >= 90.0 {
            return refuse(
                "sun_elevation_deg",
                "author an elevation under the zenith's 90",
            );
        }
        if data.sun_srgb.0.iter().all(|channel| channel.0 == 0.0) {
            return refuse("sun_srgb", "author a colour; a black sun gives no light");
        }
        // Bevy leaves the grading out of a last pass that has none, which is a pipeline of its own: a match
        // that came to it from another sky would build it in play.
        if data.contrast.0.0 == 1.0 {
            return refuse(
                "contrast",
                "author any other than exactly 1, which draws with another pipeline",
            );
        }
        Ok(data)
    }

    /// A capture plan's `scene.sun_elevation_deg` (`dev_capture::plan`, validated there) stands in for the
    /// file's: it moves the key light, its sky and the baked terrain shadow (`terrain_shadow`) together, so
    /// a capture can judge terrain shadows on a map whose slopes stay under the shipped sun. `ground` is the mean
    /// albedo of the map's ground under this weather.
    fn admitted(self, name: &'static str, ground: Vec3) -> Admitted {
        let elevation_deg = crate::dev_capture::plan()
            .and_then(|plan| plan.scene.sun_elevation_deg)
            .unwrap_or(self.sun_elevation_deg.0.0);
        let toward_sun = toward_light(elevation_deg, self.sun_azimuth_deg.0.0);
        let land = self.land(toward_sun);
        let sent_up = land.seen(ground, Vec3::Y, 0.0) / self.sky_intensity_cd_m2.0.0;
        let on_faces = (self.under(toward_sun).on_faces(sent_up))
            .map(|share| share * self.sky_intensity_cd_m2.0.0);
        Admitted {
            name,
            toward_sun,
            land,
            sent_up,
            on_faces,
            look: self,
        }
    }

    fn sun_colour(&self) -> Color {
        Color::srgb_from_array(self.sun_srgb.0.map(|channel| channel.0))
    }

    fn exposure(&self) -> Exposure {
        Exposure {
            ev100: self.exposure_ev100.0.0,
        }
    }

    fn contrast(&self) -> ColorGrading {
        curve::contrast(self.contrast.0)
    }

    /// Whether a view with these is drawn at this light's exposure and contrast, through the curve.
    fn exposes(
        &self,
        (exposure, contrast, curve): (
            Option<&Exposure>,
            Option<&ColorGrading>,
            Option<&Tonemapping>,
        ),
    ) -> bool {
        exposure.is_some_and(|own| own.ev100 == self.exposure().ev100)
            && contrast == Some(&self.contrast())
            && curve == Some(&CURVE)
    }

    /// What this sky is without its cloud, under a sun toward `toward_sun`: its colour toward world direction
    /// `dir` at a height whose sine is `up`.
    fn cloudless(&self, toward_sun: Vec3, dir: Vec3, up: f32) -> Vec3 {
        let t = up.powf(self.climbs.0.0);
        let base = self.haze_linear.0.0.lerp(self.zenith_linear.0.0, t);
        // The glow follows the KEY LIGHT's azimuth, so the reflection sliding along a track link
        // agrees with the shadow that link is casting.
        let sun_xz = toward_sun.xz().normalize_or_zero();
        let toward = dir.xz().normalize_or_zero().dot(sun_xz).max(0.0);
        let lobe = toward.powi(i32::from(self.glow_exponent.0.get()));
        base.lerp(
            self.glow_linear.0.0,
            lobe * (1.0 - t) * self.glow_strength.0.0,
        )
    }

    /// This sky under a sun toward `toward_sun`.
    fn under(&self, toward_sun: Vec3) -> Dome<'_> {
        let (mut clears, mut whole) = (0.0, 0.0);
        for dir in upper_half() {
            let colour = LinearRgba::from_vec3(self.cloudless(toward_sun, dir, dir.y));
            let share = dir.y * colour.luminance() * Cloud::shows(dir.y);
            clears += share * self.cloud.clears(dir, dir.y);
            whole += share;
        }
        Dome {
            look: self,
            toward_sun,
            // A black sky has no share of light, and no cloud.
            cloud_mean: clears / whole.max(f32::MIN_POSITIVE),
        }
    }

    /// The light on open land under a sun toward `toward_sun`.
    fn land(&self, toward_sun: Vec3) -> LandLight {
        let dome = self.under(toward_sun);
        let sky: Vec3 = upper_half().map(|from| from.y * dome.above(from)).sum();
        let sky = sky * self.sky_intensity_cd_m2.0.0 * TAU / (RINGS * BEARINGS) as f32;
        let sun = self.sun_colour().to_linear().to_vec3();
        LandLight {
            toward_sun,
            sun: sun * self.sun_illuminance_lux.0.0,
            sky,
            haze: self.haze_linear.0.0 * self.sky_intensity_cd_m2.0.0,
            visibility_m: self.visibility_m.0.0,
        }
    }

    /// The air between a view and what it draws. Its colour is the drawn sky's at the horizon away from
    /// the sun, exposure included: Bevy exposes a skybox, and takes a fog's colour as it is. It has no
    /// glow toward the sun, for which Bevy would read the sun's shadow again in every pixel.
    fn haze(&self) -> DistanceFog {
        let drawn = self.sky_intensity_cd_m2.0.0 * self.exposure().exposure();
        let [red, green, blue] = (self.haze_linear.0.0 * drawn).to_array();
        DistanceFog {
            color: Color::linear_rgb(red, green, blue),
            directional_light_color: Color::NONE,
            falloff: FogFalloff::from_visibility(self.visibility_m.0.0),
            ..default()
        }
    }

    fn ground_weather(&self) -> GroundWeather {
        GroundWeather {
            wetness: self.ground_wetness.0.0,
            snow_left: self.snow_left.0.0,
        }
    }
}

/// What the weather left on the ground, the same all match and on every client. Looks only: no grip
/// reads it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GroundWeather {
    /// `Lighting::ground_wetness`.
    pub(crate) wetness: f32,
    /// `Lighting::snow_left`.
    pub(crate) snow_left: f32,
}

/// Resolution: how far off a surface, along its normal, the sun's shadow map is looked up, so that the
/// surface throws no stripes of shadow on itself. In the map's texels, before the √2 Bevy lays on it.
///
/// One number serves every sun. On a face the sun meets at an angle `h`, a texel `r` away in the map lies
/// up to `r cot h` nearer the sun, and an offset of `b` gains `b / sin h`: so `b` has to be `r cos h`, which
/// no sun takes over `r`. Bevy's filter (`sample_shadow_map_castano_thirteen`) reaches 3 texels along the
/// map's axes, and 2.6 √2 is 3.7. Across them it reaches 4.2, and what the offset leaves there is DERIVED
/// 0.1 % of the filter's weight at 5°, 0.07 % at 14° and none at 38°.
///
/// More would cost contact shadows: what stands lower than the offset throws none on level ground, whatever
/// the sun ([`crate::settings::ShadowDistance`] has it in metres). If shadows look detached at the tracks,
/// lower this before touching `shadow_depth_bias`.
const SUN_SHADOW_NORMAL_BIAS: f32 = 2.6;

/// A match's light on open land, and the air that land is seen through.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LandLight {
    toward_sun: Vec3,
    /// On a face turned to the sun, lux a channel.
    sun: Vec3,
    /// From the whole sky on level ground, lux a channel.
    sky: Vec3,
    /// How bright the air is where it hides all behind it, cd/m² a channel.
    haze: Vec3,
    /// `Lighting::visibility_m`.
    visibility_m: f32,
}

impl LandLight {
    /// On land that faces `normal`, lux a channel, with nothing in its way. A slope has the whole sky, as
    /// level ground does.
    fn on(&self, normal: Vec3) -> Vec3 {
        self.sun * normal.dot(self.toward_sun).max(0.0) + self.sky
    }

    fn on_level_ground(&self) -> GroundLight {
        let light = self.on(Vec3::Y);
        let lux = light.max_element();
        GroundLight {
            lux,
            colour: light / lux,
        }
    }

    /// How bright land of `albedo` that faces `normal` looks through `off_m` of air, cd/m² a channel,
    /// before any exposure: as [`Lighting::haze`] dims what a view draws.
    pub(crate) fn seen(&self, albedo: Vec3, normal: Vec3, off_m: f32) -> Vec3 {
        let left = 0.05_f32.powf(off_m / self.visibility_m);
        self.haze.lerp(albedo * self.on(normal) / PI, left)
    }
}

/// What the sun and the sky together give level ground.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GroundLight {
    /// Of its strongest channel.
    pub(crate) lux: f32,
    /// Each channel's share of that, linear.
    pub(crate) colour: Vec3,
}

/// The sun's universal facts (`assets/world/sun.ron`), which belong to no map, so they live once
/// rather than in each sky's file (`.agents/docs/design/map-surroundings.md`, R1).
const SUN_FILE: &str = "assets/world/sun.ron";
static SUN: LazyLock<Sun> = LazyLock::new(|| {
    shipped_sun()
        .unwrap_or_else(|error| panic!("{error}; sun: author the fact with its provenance"))
});

/// The shipped sun, admitted under the shipped-file policy.
fn shipped_sun() -> Result<Sun, String> {
    crate::provenance::with_shipped_policy(|| {
        Sun::parse(SUN_FILE, include_str!("../assets/world/sun.ron"))
    })
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sun {
    /// The sun's angular radius, rad: the disc that softens the baked terrain shadow's edge
    /// (`terrain_shadow`). The penumbra is that disc seen past the occluder's edge, so it widens
    /// with the occluder's distance: DERIVED ±0.25 m of depth at 50 m under a 17° sun, ±0.04 m at
    /// 8 m.
    sun_angular_radius_rad: Sourced<f32>,
}
impl Sun {
    fn parse(file: &str, text: &str) -> Result<Self, String> {
        let data: Self = ron::de::from_str(text).map_err(|error| format!("{file}: {error}"))?;
        let radius = data.sun_angular_radius_rad.0;
        if !radius.is_finite() || radius <= 0.0 {
            return Err(format!(
                "{file}: sun_angular_radius_rad: author a finite positive angle in radians"
            ));
        }
        Ok(data)
    }
}

/// The sun's angular radius, rad (`Sun::sun_angular_radius_rad`).
pub(crate) fn sun_angular_radius_rad() -> f32 {
    SUN.sun_angular_radius_rad.0
}

/// The unit vector toward a sun or a lamp from its two angles, degrees: elevation above the horizon,
/// azimuth from +X toward +Z.
pub(crate) fn toward_light(elevation_deg: f32, azimuth_deg: f32) -> Vec3 {
    let (sin_elevation, cos_elevation) = elevation_deg.to_radians().sin_cos();
    let (sin_azimuth, cos_azimuth) = azimuth_deg.to_radians().sin_cos();
    Vec3::new(
        cos_elevation * cos_azimuth,
        sin_elevation,
        cos_elevation * sin_azimuth,
    )
}

/// What a cubemap of a [`Dome`] is baked for. Every bake is a cube view of six square
/// layers that stores, at each texel, the radiance of the world direction Bevy samples that texel
/// for ([`world_direction`]), as `Rgba16Float` LINEAR radiance ratios: the generator filters in
/// `Rgba16Float` (its copy pass converts any source), so an 8-bit source would only add banding.
#[derive(Clone, Copy)]
enum Bake {
    /// The source the environment light is filtered from. No sun disk: the `DirectionalLight`
    /// carries the sun's light, and a disk here would add it twice. Below the horizon it holds what level
    /// land sends up, [`Admitted::sent_up`], all of it alike: what stands on the land has it near by on every
    /// side, with no haze before it.
    Light { sent_up: Vec3 },
    /// The sky the battlefield views draw (`Skybox`). Below the horizon it holds the horizon's
    /// value at the same azimuth: infinitely distant ground under haze, the limit the fog
    /// converges to.
    Drawn,
}

impl Bake {
    /// Resolution: face size, pixels; a power of two, or `GeneratedEnvironmentMapLight` panics.
    /// Bevy convolves the light's source (Lambertian for diffuse, GGX per mip for specular) before
    /// anything samples it, so 128² resolves this smooth sky and keeps the startup filter cheap.
    /// The drawn sky's 512² is 0.18° a texel: the optic's 24.6° field over about 1080 px magnifies
    /// a texel about 7.7× (DERIVED), and the smooth gradient holds at that.
    fn face_px(self) -> u32 {
        match self {
            Bake::Light { .. } => 128,
            Bake::Drawn => 512,
        }
    }
}

// Resolution: rings of equal area round the zenith, and bearings on each. DERIVED: a sum over them is within
// 0.03 % of the integral.
const RINGS: u32 = 64;
const BEARINGS: u32 = 64;

/// The way to each of [`RINGS`] × [`BEARINGS`] equal parts of the sky.
fn upper_half() -> impl Iterator<Item = Vec3> {
    (0..RINGS).flat_map(|ring| {
        let up = (ring as f32 + 0.5) / RINGS as f32;
        let out = (1.0 - up * up).sqrt();
        (0..BEARINGS).map(move |bearing| {
            let (sin, cos) = (TAU * bearing as f32 / BEARINGS as f32).sin_cos();
            Vec3::new(out * cos, up, out * sin)
        })
    })
}

/// The analytic sky under one sun ([`Lighting::under`]).
struct Dome<'a> {
    look: &'a Lighting,
    toward_sun: Vec3,
    /// What [`Cloud::clears`] comes to on the mean, each place counted by the light it sends level ground.
    cloud_mean: f32,
}

impl Dome<'_> {
    /// What `bake` holds toward world direction `dir`: LINEAR radiance as a share of
    /// `Lighting::sky_intensity_cd_m2`, which may pass 1.
    fn radiance(&self, dir: Vec3, bake: Bake) -> Vec3 {
        match bake {
            _ if dir.y >= 0.0 => self.above(dir),
            Bake::Light { sent_up } => sent_up,
            Bake::Drawn => self.look.cloudless(self.toward_sun, dir, 0.0),
        }
    }

    /// The sky toward `dir`, not below the horizon: the zenith's colour overhead, the haze's at the horizon, a
    /// broad glow on the sun's side and the cloud over all of it.
    fn above(&self, dir: Vec3) -> Vec3 {
        let up = dir.y.min(1.0);
        self.look.cloudless(self.toward_sun, dir, up) * self.gain(dir, up)
    }

    /// How bright the sky is toward `dir`, `up` its sine over the horizon, over what it is without its cloud. The
    /// cloud's mean is taken off, so that it gives level ground no light and takes none; what is left is brought
    /// back within `Cloud::depth`, so that no place is darker than black.
    fn gain(&self, dir: Vec3, up: f32) -> f32 {
        let shows = Cloud::shows(up);
        if shows == 0.0 {
            return 1.0;
        }
        let cloud = &self.look.cloud;
        let clears = (cloud.clears(dir, up) - self.cloud_mean) / (1.0 + self.cloud_mean.abs());
        1.0 + cloud.depth.0.0 * shows * clears
    }

    /// The mean of what [`Bake::Light`] holds over the half of the world that each face of [`Sky::on_faces`]
    /// sees, counted by how straight it falls on the face.
    fn on_faces(&self, sent_up: Vec3) -> [Vec3; 6] {
        /// Resolution: directions over a face's half; this smooth sky's mean then holds to a percent.
        const LOOKS: u32 = 256;
        [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ]
        .map(|face| {
            let turned = Quat::from_rotation_arc(Vec3::Z, face);
            let sum: Vec3 = (0..LOOKS)
                .map(|k| {
                    // A spiral whose looks lie as thick as the cosine asks for: their plain mean is the face's.
                    let off = ((k as f32 + 0.5) / LOOKS as f32).sqrt();
                    let round = k as f32 * PI * (3.0 - 5f32.sqrt());
                    let look = Vec3::new(
                        off * round.cos(),
                        off * round.sin(),
                        (1.0 - off * off).sqrt(),
                    );
                    self.radiance(turned * look, Bake::Light { sent_up })
                })
                .sum();
            sum / LOOKS as f32
        })
    }
}

/// The world direction Bevy samples cube direction `cube` for. Bevy treats cubemaps as
/// left-handed: the skybox (`skybox_fragment`) and the environment light
/// (`compute_cubemap_sample_dir`) both read a cubemap at (x, y, −z) of the world direction. The
/// flip is its own inverse.
fn world_direction(cube: Vec3) -> Vec3 {
    Vec3::new(cube.x, cube.y, -cube.z)
}

/// Direction through the centre of texel `(u, v)` of cubemap `face`, in cube coordinates and the
/// layer order wgpu (and glTF, and every cubemap format) uses: +X, −X, +Y, −Y, +Z, −Z.
fn cube_face_direction(face: u32, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Bake `sky` into a cubemap, per [`Bake`].
fn bake_cubemap(sky: &Dome, bake: Bake) -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    };

    let size = bake.face_px();
    let mut image = Image::new_fill(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        &[0; 8],
        TextureFormat::Rgba16Float,
        match bake {
            // Both worlds: the generator reads the asset back from `Assets<Image>` to size its
            // convolution, so the main-world copy has to survive extraction.
            Bake::Light { .. } => RenderAssetUsages::all(),
            // Only the skybox reads it, on the GPU: no 12.6 MB main-world copy (DERIVED, 512²·6·8 B).
            Bake::Drawn => RenderAssetUsages::RENDER_WORLD,
        },
    );
    // Bevy skips a skybox whose image is not a cube view, with only a `warn_once`.
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    let texel = |k: u32| 2.0 * (k as f32 + 0.5) / size as f32 - 1.0;
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let dir = world_direction(cube_face_direction(face, texel(x), texel(y)));
                let [r, g, b] = sky.radiance(dir, bake).to_array();
                image
                    .set_color_at_3d(x, y, face, Color::linear_rgb(r, g, b))
                    .expect("a six-layer Rgba16Float image takes a colour at every texel");
            }
        }
    }
    image
}

/// The sky's environment light: the [`Bake::Light`] cubemap filtered into diffuse and specular maps ONCE a
/// sky ([`lay`] begins the next one's), then carried by every battlefield view as a plain
/// `EnvironmentMapLight`. The first is begun when the first battlefield view appears, so a root with no
/// camera never builds the cubemap.
///
/// Bevy's `GeneratedEnvironmentMapLight` re-runs its compute passes on every frame the component
/// exists (vendored `bevy_pbr` `light_probe/generate.rs`, `downsampling_system` and
/// `filtering_system`), so the filter is despawned as soon as they have been recorded.
///
/// The filtered maps exist only on the GPU: bevy creates both images with placeholder contents and
/// its passes write the textures. Nothing may mutate either `Image` asset: a mutation re-uploads
/// the placeholder, and the views lose the sky's light.
#[derive(Resource)]
enum SkyLight {
    /// The entity carrying `GeneratedEnvironmentMapLight`, until its passes are recorded.
    Filtering(Entity),
    /// The filtered maps, as every battlefield view carries them.
    Filtered(EnvironmentMapLight),
}

/// The sky as the views draw it behind the world. Made when the first such view appears, or with the sky
/// ([`lay`]).
#[derive(Resource)]
struct DrawnSky(Skybox);

/// Main-world ids of the sky filters whose passes the render world has recorded. One `Arc` in both
/// worlds: the render world appends, the main world reads and clears.
#[derive(Resource, Clone, Default)]
struct RecordedSkyFilters(Arc<Mutex<Vec<Entity>>>);

/// Mounted by every root that draws the world, beside `world::plugin`. The dedicated server has no `view/`
/// folder to read a sky from.
///
/// The sky light has two halves: the main world's [`SkyLight`] systems, and the render world's
/// report of when the filter has run. An app without a render world (the headless fixtures) never sees its
/// filter retire, and never needs to.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Sky>();
    let recorded = RecordedSkyFilters::default();
    // Shade is the sky's light alone, and the Garage's its bounce: Bevy would add an even 80 cd/m² to every
    // view that states no `AmbientLight`.
    app.insert_resource(GlobalAmbientLight::NONE);
    app.insert_resource(recorded.clone()).add_systems(
        Update,
        (
            (
                retire_sky_filter.run_if(resource_exists::<SkyLight>),
                light_battlefield_views,
            )
                .chain(),
            draw_sky,
            expose_battlefield_views,
            haze_battlefield_views,
        ),
    );
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app.insert_resource(recorded).add_systems(
        Render,
        report_recorded_sky_filters
            .after(filtering_system)
            .before(RenderSystems::Render),
    );
}

/// Give every 3-D view of the battlefield image-based lighting from the shared sky, starting the
/// filter for the first one and attaching the filtered maps once [`SkyLight`] holds them. A view
/// whose profile draws no battlefield (the pen cam's inset and masks) lights its own stage.
///
/// Attached to VIEWS rather than spawned as a light: an environment map on a camera lights that
/// whole view, which is what "the sky" means here — as opposed to a `LightProbe`, which bounds it
/// to a region. Doing it in `sky` (rather than at each camera's spawn) is what keeps the game and
/// the armor sandbox honestly identical.
///
/// A frame-cost ablation (`SPIKE_ABLATE=env_light`, `render_cost`) leaves every view unlit by it.
fn light_battlefield_views(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    sky: Res<Sky>,
    light: Option<Res<SkyLight>>,
    ablate: Option<Res<crate::render_cost::Ablate>>,
    views: Query<(Entity, Option<&CameraProfile>, Option<&EnvironmentMapLight>), With<Camera3d>>,
) {
    if ablate.is_some_and(|ablate| ablate.env_light) {
        return;
    }
    let mut views = views
        .iter()
        .filter(|(_, profile, _)| draws_battlefield(*profile))
        .peekable();
    if views.peek().is_none() {
        return;
    }
    match light.as_deref() {
        None => {
            let source = images.add(sky.light());
            let filter = commands.spawn(sky.filter(source)).id();
            commands.insert_resource(SkyLight::Filtering(filter));
        }
        Some(SkyLight::Filtering(_)) => {}
        Some(SkyLight::Filtered(light)) => {
            for (view, _, own) in views {
                if own.is_none_or(|own| own.diffuse_map != light.diffuse_map) {
                    commands.entity(view).insert(light.clone());
                }
            }
        }
    }
}

/// Draw every battlefield view at the sky's exposure and contrast and through the curve, whatever it was
/// spawned with: Bevy gives each `Camera3d` a default of all three. A view whose profile draws no
/// battlefield keeps its own.
fn expose_battlefield_views(
    mut commands: Commands,
    sky: Res<Sky>,
    views: Query<(Entity, Option<&CameraProfile>, Exposed), With<Camera3d>>,
) {
    let look = &sky.0.look;
    for (view, profile, exposed) in &views {
        if draws_battlefield(profile) && !look.exposes(exposed) {
            commands
                .entity(view)
                .insert((look.exposure(), look.contrast(), CURVE));
        }
    }
}

/// Put the sky's haze between every battlefield view and what it draws. No setting thins it: haze is
/// contrast, and contrast is how a tank is seen.
fn haze_battlefield_views(
    mut commands: Commands,
    sky: Res<Sky>,
    views: Query<(Entity, Option<&CameraProfile>, Has<DistanceFog>), With<Camera3d>>,
) {
    for (view, profile, hazed) in &views {
        if draws_battlefield(profile) && (!hazed || sky.is_changed()) {
            commands.entity(view).insert(sky.0.look.haze());
        }
    }
}

/// Whether every battlefield view has the sky's light, or goes without it by ablation, and its haze,
/// exposure and contrast; not before there is a view. Light and haze are in the key of every
/// pipeline the view draws with, and contrast and curve choose its last pass's, so the warm-up waits for
/// them.
pub(crate) fn settled(
    sky: Res<Sky>,
    ablate: Option<Res<crate::render_cost::Ablate>>,
    views: Query<
        (
            Option<&CameraProfile>,
            Has<EnvironmentMapLight>,
            Has<DistanceFog>,
            Exposed,
        ),
        With<Camera3d>,
    >,
) -> bool {
    let unlit = ablate.is_some_and(|ablate| ablate.env_light);
    let mut views = views
        .iter()
        .filter(|(profile, ..)| draws_battlefield(*profile))
        .peekable();
    views.peek().is_some()
        && views
            .all(|(_, lit, hazed, exposed)| (lit || unlit) && hazed && sky.0.look.exposes(exposed))
}

/// Whether a 3-D view draws the battlefield: a battlefield profile, or none (the armour
/// sandbox's views). A pen cam view lights and draws its own stage.
fn draws_battlefield(profile: Option<&CameraProfile>) -> bool {
    profile.is_none_or(|profile| profile.draws_battlefield())
}

/// Draw the sky behind every battlefield view that paints its own background ([`DrawnSky`]). A view
/// that does not clear its target (the sandbox's overlay and UI cameras) composites over a lower
/// view's picture, which a skybox would paint over.
fn draw_sky(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    sky: Res<Sky>,
    drawn: Option<Res<DrawnSky>>,
    views: Query<(Entity, &Camera, Option<&CameraProfile>, Option<&Skybox>), With<Camera3d>>,
) {
    let mut views = views
        .iter()
        .filter(|(_, camera, profile, _)| {
            draws_battlefield(*profile) && !matches!(camera.clear_color, ClearColorConfig::None)
        })
        .peekable();
    if views.peek().is_none() {
        return;
    }
    let Some(drawn) = drawn else {
        let picture = images.add(sky.bake(Bake::Drawn));
        commands.insert_resource(DrawnSky(sky.skybox(picture)));
        return;
    };
    for (view, _, _, own) in views {
        if own.is_none_or(|own| own.image != drawn.0.image) {
            commands.entity(view).insert(drawn.0.clone());
        }
    }
}

/// Keep the maps the filter wrote and despawn it, once the render world reports its passes
/// recorded. Bevy's `generate_environment_map_light` gives the filter its `EnvironmentMapLight`
/// before extraction can hand it to the render world, so a recorded filter always carries one.
fn retire_sky_filter(
    mut commands: Commands,
    mut sky: ResMut<SkyLight>,
    recorded: Res<RecordedSkyFilters>,
    maps: Query<&EnvironmentMapLight>,
) {
    let SkyLight::Filtering(filter) = *sky else {
        return;
    };
    let ran = {
        let mut recorded = recorded.0.lock().expect("sky filter report poisoned");
        let ran = recorded.contains(&filter);
        recorded.clear();
        ran
    };
    if !ran {
        return;
    }
    let light = maps
        .get(filter)
        .expect("a recorded sky filter carries the maps Bevy generated before extraction");
    *sky = SkyLight::Filtered(light.clone());
    commands.entity(filter).despawn();
    info!("sky light: filtered once; the filter is retired and the views share its maps");
}

/// Render-world half: report each sky filter whose passes bevy recorded this frame. Bevy's
/// `downsampling_system` and `filtering_system` record them for every entity carrying both
/// `GeneratorBindGroups` and `RenderEnvironmentMap`, once all five generator pipelines have
/// compiled. This runs after both and before `RenderSystems::Render`, whose
/// `process_pipeline_queue_system` is the next system to change pipeline states, so it sees the
/// readiness they saw.
///
/// A generator Bevy disabled (a GPU without compute shaders, a platform outside the targets) or a
/// generator shader that failed to compile would leave the views without the sky's light forever,
/// so both panic, naming the cause.
fn report_recorded_sky_filters(
    filters: Query<&MainEntity, (With<GeneratorBindGroups>, With<RenderEnvironmentMap>)>,
    pipelines: Option<Res<GeneratorPipelines>>,
    cache: Res<PipelineCache>,
    recorded: Res<RecordedSkyFilters>,
) {
    let pipelines = pipelines.expect(
        "sky light: Bevy disabled its environment-map generator, so this GPU lacks the compute \
         shaders the battlefield's sky light is filtered with",
    );
    for (name, id) in [
        ("copy", pipelines.copy),
        ("downsample_first", pipelines.downsample_first),
        ("downsample_second", pipelines.downsample_second),
        ("radiance", pipelines.radiance),
        ("irradiance", pipelines.irradiance),
    ] {
        match cache.get_compute_pipeline_state(id) {
            CachedPipelineState::Ok(_) => {}
            // Still compiling, or waiting on a shader or an import Bevy retries.
            CachedPipelineState::Queued
            | CachedPipelineState::Creating(_)
            | CachedPipelineState::Err(
                ShaderCacheError::ShaderNotLoaded(_)
                | ShaderCacheError::ShaderImportNotYetAvailable,
            ) => return,
            CachedPipelineState::Err(error) => panic!(
                "sky light: the environment-map generator's {name} pipeline failed ({error}); \
                 the battlefield views would never receive the sky's light"
            ),
        }
    }
    let mut recorded = recorded.0.lock().expect("sky filter report poisoned");
    for filter in &filters {
        debug!("sky light: filter passes recorded for {}", filter.id());
        recorded.push(filter.id());
    }
}

pub(crate) fn spawn_sun(commands: &mut Commands, sky: Sky) {
    // Settings owns the cascade ladder; this spawn supplies only the key light and its pose.
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..sky.sun_light()
        },
        sky.sun_transform(),
        // WHAT THE SUN LIGHTS AND CASTS FROM. Not optional and not cosmetic: the vendored bevy_pbr
        // patch gives every shadow view its LIGHT's mask, so a sun with no profile is layer-0-only
        // and silently stops shadowing everything `render_policy` has moved off the world channel —
        // the local tank's whole body, and the track shadow ribbon. Pinned by
        // `render_policy::tests::the_sun_reaches_every_channel`.
        LightProfile::BattlefieldSun,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checked::of;
    const FILE: &str = "fixture/view/sky/fixture.ron";
    /// A sky for the laws: its glow shows. One field a line, because the refusals below edit it by line.
    const SKY: &str = r#"(
    sun_elevation_deg: (17.0, Fixture("a low sun")),
    sun_azimuth_deg: (45.0, Fixture("between two axes")),
    sun_illuminance_lux: (25000.0, Fixture("a clear day")),
    sun_srgb: ((1.0, 0.5, 0.0), Fixture("unlike the sky")),
    sky_intensity_cd_m2: (600.0, Fixture("a clear day")),
    sun_debug_distance_m: (100.0, Fixture("any distance")),
    zenith_linear: ((0.2, 0.3, 0.5), Fixture("blue")),
    haze_linear: ((0.6, 0.5, 0.4), Fixture("darker than the glow")),
    glow_linear: ((1.0, 1.0, 1.0), Fixture("the brightest")),
    glow_exponent: (6, Fixture("a lobe with one peak")),
    glow_strength: (0.6, Fixture("a glow that shows")),
    climbs: (0.5, Fixture("a low sun's")),
    cloud: (depth: (0.0, Fixture("a clear sky")), rolls: (1.0, Fixture("any")), long: (2.0, Fixture("any")), lies_deg: (0.0, Fixture("any")), bends: (0.5, Fixture("any")), bends_per_width: (0.6, Fixture("any")), ends: (10.0, Fixture("any"))),
    exposure_ev100: (12.0, Fixture("not Bevy's default")),
    contrast: (1.5, Fixture("not Bevy's default")),
    visibility_m: (2000.0, Fixture("a hazy day")),
    ground_wetness: (0.5, Fixture("a damp day")),
    snow_left: (0.5, Fixture("a thaw")),
)"#;

    /// [`SKY`], and the way to its sun.
    fn look() -> (Lighting, Vec3) {
        let look: Lighting = ron::from_str(SKY).unwrap();
        let toward = toward_light(look.sun_elevation_deg.0.0, look.sun_azimuth_deg.0.0);
        (look, toward)
    }

    /// Client startup requires readable, admitted sky data; every refusal names its file,
    /// field and repair so a map author can correct it before play.
    #[test]
    fn sky_file_failures_name_the_file_field_and_fix() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tmp/sky-file-admission-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sky.ron");
        for (text, field, fix) in [
            (None, "sky.ron: ", "skies.ron"),
            (Some("()"), "sun_elevation_deg", "author"),
            (Some("("), "sky:", "author"),
        ] {
            if let Some(text) = text {
                std::fs::write(&path, text).unwrap();
            }
            let error = std::panic::catch_unwind(|| Lighting::load(&path)).unwrap_err();
            let message = error
                .downcast_ref::<String>()
                .expect("the load gate formats its refusal");
            assert!(message.contains(&path.display().to_string()), "{message}");
            assert!(
                message.contains(field) && message.contains(fix),
                "{message}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The world refuses malformed authored light before startup, including test-only provenance. What a
    /// number's own type refuses is [`crate::checked`]'s.
    #[test]
    fn lighting_is_required_and_checked_before_play() {
        let admissible = SKY.replace("Fixture(", "Taste(");
        Lighting::parse(FILE, &admissible).unwrap();
        for row in admissible.lines().filter(|line| line.contains("Taste(")) {
            let (field, _) = row.trim_start().split_once(':').expect("a row is a field");
            let error = Lighting::parse(FILE, &admissible.replace(row, "")).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        for (field, value) in [
            ("sun_elevation_deg", "90.0"),
            ("sun_srgb", "(0.0, 0.0, 0.0)"),
            ("contrast", "1.0"),
        ] {
            let text = admissible
                .lines()
                .map(|line| {
                    if line.trim_start().starts_with(&format!("{field}:")) {
                        format!("    {field}: ({value}, Taste(\"lighting: admission fixture\")),")
                    } else {
                        line.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let error = Lighting::parse(FILE, &text).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        let error = Lighting::parse(FILE, SKY).unwrap_err();
        assert!(
            error.contains(FILE) && error.contains("Fixture provenance is test-only"),
            "{error}"
        );
    }

    /// The sun's one fact is required, sourced and a positive angle before play: the shipped file
    /// loads, and a zero radius (a penumbra-free shadow edge) is refused naming the file and field.
    /// FIXTURE DATA: the zero radius.
    #[test]
    fn the_suns_fact_is_checked_before_play() {
        shipped_sun().unwrap();
        let error = Sun::parse(
            "f.ron",
            r#"(sun_angular_radius_rad: (0.0, Fixture("a penumbra-free edge")))"#,
        )
        .unwrap_err();
        assert!(
            error.contains("f.ron") && error.contains("sun_angular_radius_rad"),
            "{error}"
        );
    }
    /// The constraints `GeneratedEnvironmentMapLight` PANICS on — square, power-of-two, and six
    /// faces — held by every bake, so a bad edit fails here rather than at first render.
    #[test]
    fn the_source_cubemap_matches_what_the_filter_requires() {
        let sent_up = Vec3::ZERO;
        for bake in [Bake::Light { sent_up }, Bake::Drawn] {
            let face = bake.face_px();
            assert!(face.is_power_of_two());
            let size = Sky::default().bake(bake).texture_descriptor.size;
            assert_eq!(
                (size.width, size.height, size.depth_or_array_layers),
                (face, face, 6),
                "six square faces",
            );
        }
    }

    /// Bevy draws a skybox only from a cube view, and skips any other with one `warn_once`
    /// (`sanity_check_skybox_image_and_warn`): the battlefield would show the clear colour.
    #[test]
    fn the_drawn_bake_is_a_cube_view() {
        let view = Sky::default().bake(Bake::Drawn).texture_view_descriptor;
        assert_eq!(
            view.and_then(|view| view.dimension),
            Some(bevy::render::render_resource::TextureViewDimension::Cube),
        );
    }

    /// Below the horizon the drawn sky is the horizon itself at the same azimuth, so a sightline
    /// past the terrain's edge meets the haze it fades into, never a darker ground band. FIXTURE DATA: the
    /// sampled azimuths and depressions.
    #[test]
    fn the_drawn_sky_below_the_horizon_is_the_horizon() {
        let (look, toward) = look();
        let sky = look.under(toward);
        for azimuth_deg in [0.0_f32, 45.0, 200.0] {
            let (sin, cos) = azimuth_deg.to_radians().sin_cos();
            let horizon = sky.radiance(Vec3::new(cos, 0.0, sin), Bake::Drawn);
            for depression in [0.05_f32, 0.5, 2.0] {
                let below = Vec3::new(cos, -depression, sin).normalize();
                let drawn = sky.radiance(below, Bake::Drawn);
                // Resolution: the azimuth is renormalized from a shortened vector, a few ulps.
                assert!(drawn.abs_diff_eq(horizon, 1e-6), "{drawn} under {horizon}");
            }
        }
    }

    /// Land far off fades into the sky behind it, or a band of another brightness lies round the whole
    /// map: haze has the colour the sky is drawn in at the horizon away from the sun, as the screen's
    /// curve gets both. At the visibility it leaves a twentieth of the contrast. Mutants: the exposure
    /// forgotten, or laid on twice; a cloud that comes down to the horizon.
    #[test]
    fn haze_ends_in_the_drawn_horizon() {
        let (mut look, toward) = look();
        look.cloud.depth = Sourced(of(1.0));
        let away = Vec3::new(-toward.x, 0.0, -toward.z).normalize();
        // As Bevy draws a skybox: its brightness times the view's exposure.
        let horizon = look.under(toward).radiance(away, Bake::Drawn)
            * look.sky_intensity_cd_m2.0.0
            * look.exposure().exposure();
        let haze = look.haze();
        let colour = haze.color.to_linear();
        let colour = Vec3::new(colour.red, colour.green, colour.blue);
        assert!(colour.abs_diff_eq(horizon, 1e-6), "{colour} on {horizon}");
        let FogFalloff::Exponential { density } = haze.falloff else {
            panic!("haze thins what lies behind it by the same share every metre");
        };
        let kept = (-density * look.visibility_m.0.0).exp();
        assert!((kept - 0.05).abs() < 1e-4, "{kept} of the contrast is left");
    }

    /// Land in a mirror is as bright as the land a view draws, and pales as fast behind the same air, or a
    /// mirrored bank would not meet the real one. Mutants: the exposure laid on the mirrored land; air that
    /// thins it by another share a metre.
    #[test]
    fn land_in_a_mirror_pales_as_drawn_land_does() {
        let (look, toward) = look();
        let haze = look.haze();
        let FogFalloff::Exponential { density } = haze.falloff else {
            panic!("haze thins what lies behind it by the same share every metre");
        };
        let air = haze.color.to_linear().to_vec3() / look.exposure().exposure();
        let albedo = Vec3::new(0.2, 0.15, 0.1);
        let land = look.land(toward);
        let ground = land.on_level_ground();
        let near = albedo * ground.lux * ground.colour / PI;
        for off_m in [0.0, 300.0, 2000.0] {
            let drawn = air.lerp(near, (-density * off_m).exp());
            let seen = land.seen(albedo, Vec3::Y, off_m);
            let off = (seen / drawn - Vec3::ONE).abs().max_element();
            assert!(
                off < 1e-3,
                "{seen} mirrored and {drawn} drawn, {off_m} m off"
            );
        }
    }

    /// The drawn sky's views, which every battlefield picture relies on: each battlefield view that
    /// paints its own background carries one shared `Skybox` at the fill's luminance; a pen cam
    /// view keeps its own clear colour, and a view that composites over another (no clear) draws
    /// none, or it would paint over the picture beneath it.
    #[test]
    fn the_sky_is_drawn_behind_every_battlefield_view_that_clears() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().add_plugins(plugin);
        let world = app.world_mut();
        let commander = world
            .spawn((Camera3d::default(), CameraProfile::Battlefield))
            .id();
        let sandbox = world.spawn(Camera3d::default()).id();
        let inset = world
            .spawn((Camera3d::default(), CameraProfile::PenCamInset))
            .id();
        let overlay = world
            .spawn((
                Camera3d::default(),
                Camera {
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
            ))
            .id();
        app.update();
        let lesson = app
            .world_mut()
            .spawn((Camera3d::default(), CameraProfile::KillCamLesson))
            .id();
        app.update();

        let world = app.world();
        let drawn = world
            .get::<Skybox>(commander)
            .expect("the commander view draws the sky");
        let look = &Sky::default().0.look;
        assert_eq!(drawn.brightness, look.sky_intensity_cd_m2.0.0);
        for view in [sandbox, lesson] {
            let skybox = world
                .get::<Skybox>(view)
                .expect("a battlefield view draws the sky");
            assert_eq!(skybox.image, drawn.image, "one drawn bake, shared");
        }
        for view in [inset, overlay] {
            assert!(world.get::<Skybox>(view).is_none());
        }
    }

    /// Every battlefield view is drawn at the map's exposure and contrast, through the curve and its haze,
    /// which every colour on the map is chosen through, whatever the view was spawned with; one that draws
    /// a stage of its own keeps its own. Mutants: values laid on every 3-D view, or only where one has
    /// none.
    #[test]
    fn a_battlefield_view_is_exposed_as_its_map_says_and_the_garages_keeps_its_own() {
        let (look, _) = look();
        assert_eq!(look.exposure().ev100, look.exposure_ev100.0.0);

        // Fixture: no map's.
        let own = || {
            (
                Exposure { ev100: 3.0 },
                curve::contrast(of(0.5)),
                Tonemapping::Reinhard,
            )
        };
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().add_plugins(plugin);
        let world = app.world_mut();
        let sandbox = world.spawn(Camera3d::default()).id();
        let [player, lesson] = [CameraProfile::Battlefield, CameraProfile::KillCamLesson]
            .map(|profile| world.spawn((Camera3d::default(), profile, own())).id());
        let garage = world
            .spawn((Camera3d::default(), CameraProfile::Garage, own()))
            .id();
        app.update();

        let drawn = |view: Entity| {
            let view = app.world().entity(view);
            (
                view.get::<Exposure>().map(|exposure| exposure.ev100),
                view.get::<ColorGrading>().cloned(),
                view.get::<Tonemapping>().copied(),
                view.contains::<DistanceFog>(),
            )
        };
        let look = &Sky::default().0.look;
        let of_the_map = (look.exposure(), look.contrast(), CURVE);
        for (view, (exposure, contrast, curve), hazed) in [
            (sandbox, of_the_map.clone(), true),
            (player, of_the_map.clone(), true),
            (lesson, of_the_map, true),
            (garage, own(), false),
        ] {
            let expected = (Some(exposure.ev100), Some(contrast), Some(curve), hazed);
            assert_eq!(drawn(view), expected);
        }
    }

    /// LEVEL GROUND IS LIT BY THE FILE'S SUN AND SKY, each in its colour: what lifted soil is drawn by, so a
    /// cloud of dust is as bright as the field it rose from, under a grey sky too. The sky's part is worked out by
    /// hand, as a sky's file does it (`skies.ron`), for a low sun's climb and an overcast's. Mutants: the sky or the
    /// glow left out, the climb left at one power, its light counted without the sine of its height, the sun
    /// counted straight on or white.
    #[test]
    fn level_ground_is_lit_by_the_files_sun_and_sky() {
        // DERIVED: the integral of `Dome::above` over the upper half, by the sine of its height. With t that sine
        // to the power `climbs`, what the sine comes to by 1 - t, by t, by (1 - t)² and by t (1 - t); and the sun's
        // half of a sixth power of the cosine to 5π/16.
        for (climbs, [low, high, low_low, low_high]) in [
            (0.5, [0.1, 0.4, 1.0 / 30.0, 1.0 / 15.0]),
            (1.0, [1.0 / 6.0, 1.0 / 3.0, 1.0 / 12.0, 1.0 / 12.0]),
        ] {
            let (mut look, toward) = look();
            look.climbs = Sourced(of(climbs));
            let light = look.land(toward).on_level_ground();

            let [zenith, haze, glow] = [
                look.zenith_linear.0.0,
                look.haze_linear.0.0,
                look.glow_linear.0.0,
            ];
            let glow = (glow * low - haze * low_low - zenith * low_high) * look.glow_strength.0.0;
            let sky = TAU * (haze * low + zenith * high) + glow * TAU * 5.0 / 32.0;
            // DERIVED: half of sRGB is 0.2140 of the light.
            let sun = Vec3::new(1.0, 0.2140, 0.0) * 17.0_f32.to_radians().sin();
            let expected = sun * look.sun_illuminance_lux.0.0 + sky * look.sky_intensity_cd_m2.0.0;

            let off = (light.colour * light.lux / expected - Vec3::ONE).abs();
            assert!(off.max_element() < 1e-3, "{light:?}, not {expected} lux");
            assert_eq!(light.colour.max_element(), 1.0, "a palette holds it");
        }
    }

    /// A CLOUD GIVES AND TAKES NO LIGHT, whatever its rolls: level ground is as bright as under the same sky
    /// without it. Whoever sets a sky relies on it: its file works its light out from its colours alone. Mutant:
    /// the cloud's mean left in, which lights the ground by up to a seventh more or less here.
    #[test]
    fn a_cloud_leaves_level_ground_its_light() {
        let (mut look, toward) = look();
        let lux = |look: &Lighting| LinearRgba::from_vec3(look.land(toward).sky).luminance();
        let clear = lux(&look);
        look.cloud.depth = Sourced(of(1.0));
        for (rolls, bends) in [(0.5, 0.0), (0.5, 1.0), (1.0, 0.5)] {
            look.cloud.rolls = Sourced(of(rolls));
            look.cloud.bends = Sourced(of(bends));
            let off = lux(&look) / clear - 1.0;
            assert!(
                off.abs() < 1e-3,
                "{rolls} rolls that bend by {bends}: {off}"
            );
        }
    }

    /// WHAT LOOKS DOWN IS LIT BY THE LAND. In a white furnace, a sky even all over and no sun to speak of, an
    /// underside gets the sky's light times the ground's albedo, each channel its own; under a black sky it gets the
    /// sun's, by the sine of its height. What a tank or a wall turns away from the sun relies on it: lit by a sky
    /// below the horizon it shines at dusk. Mutants: the haze left in below the horizon; the light taken over 2 pi or
    /// counted straight on; the land lit by its sky alone; a burst's faces in another order than its shader's.
    #[test]
    fn an_underside_gets_the_light_on_the_land_times_its_albedo() {
        let ground = Vec3::new(0.5, 0.25, 0.1);
        let tint = |light: f32| Sourced(Tint::try_from((light, light, light)).unwrap());
        let sky = |light: f32, sun_lux: f32, elevation_deg: f32| {
            let (mut look, _) = look();
            look.zenith_linear = tint(light);
            look.haze_linear = tint(light);
            look.glow_linear = tint(light);
            look.cloud.depth = Sourced(of(0.0));
            look.sun_illuminance_lux = Sourced(of(sun_lux));
            look.sun_elevation_deg = Sourced(of(elevation_deg));
            look.admitted("fixture", ground)
        };
        // On a face that looks down, lux a channel.
        let under = |sky: &Admitted| {
            let dome = sky.look.under(sky.toward_sun);
            let sent_up = sky.sent_up;
            let sum: Vec3 = upper_half()
                .map(|to| to.y * dome.radiance(-to, Bake::Light { sent_up }))
                .sum();
            sum * sky.look.sky_intensity_cd_m2.0.0 * TAU / (RINGS * BEARINGS) as f32
        };
        let near = |lux: Vec3, expected: Vec3| {
            let off = (lux - expected).abs().max_element();
            assert!(off < 1e-3 * expected.max_element(), "{lux}, not {expected}");
        };

        let furnace = sky(1.0, 1e-3, 17.0);
        let sent = furnace.look.sky_intensity_cd_m2.0.0;
        near(under(&furnace), ground * PI * sent);
        // A face lit in a mass's own shader gets the same: the sky, the land, and half of each on a side.
        let side = (Vec3::ONE + ground) / 2.0;
        let faces = [side, side, Vec3::ONE, ground, side, side];
        for (face, expected) in furnace.on_faces.into_iter().zip(faces) {
            let off = (face / sent - expected).abs().max_element();
            assert!(off < 0.01, "{face}, not {expected}");
        }
        for elevation_deg in [5.0_f32, 40.0] {
            let sunlit = sky(0.0, 20_000.0, elevation_deg);
            let sun = sunlit.look.sun_colour().to_linear().to_vec3() * 20_000.0;
            near(
                under(&sunlit),
                ground * sun * elevation_deg.to_radians().sin(),
            );
        }
    }

    /// Where the light bake's glow lies, which every lit surface relies on: on the side the
    /// directional light comes from. For two sun bearings asymmetric about both world axes, the
    /// bake, read the way Bevy samples a cubemap, is brightest along the horizon at the sun's own
    /// azimuth. A bake evaluated in cube coordinates mirrors the glow across the XY plane; a
    /// face-size test cannot see that. FIXTURE DATA: the bearings.
    #[test]
    fn the_light_bake_glows_on_the_suns_side() {
        let (look, _) = look();
        for bearing_deg in [30.0_f32, 235.0] {
            let toward = toward_light(look.sun_elevation_deg.0.0, bearing_deg);
            let bake = bake_cubemap(
                &look.under(toward),
                Bake::Light {
                    sent_up: Vec3::ZERO,
                },
            );
            let brightest = (0..360)
                .map(|degree| degree as f32)
                .max_by(|a, b| horizon(&bake, *a).total_cmp(&horizon(&bake, *b)))
                .unwrap();
            let sun = toward.z.atan2(toward.x).to_degrees();
            let off = (brightest - sun).rem_euclid(360.0);
            assert!(
                off.min(360.0 - off) <= 5.0,
                "sun at {sun}°, the glow brightest at {brightest}°"
            );
        }
    }

    /// The bake's summed linear RGB just above the horizon at world azimuth `azimuth_deg` (from +X
    /// toward +Z), read as Bevy reads a cubemap: at (x, y, −z) of the world direction
    /// (`compute_cubemap_sample_dir`), on the face and texel `dir_to_cube_uv` picks. Near the
    /// horizon, only the four side faces can dominate.
    fn horizon(bake: &Image, azimuth_deg: f32) -> f32 {
        let (sin, cos) = azimuth_deg.to_radians().sin_cos();
        let cube = Vec3::new(cos, 0.03, -sin);
        let (x, z) = (cube.x.abs(), cube.z.abs());
        let (face, u, v) = match (x >= z, cube.x > 0.0, cube.z > 0.0) {
            (true, true, _) => (0, -cube.z / x, -cube.y / x),
            (true, false, _) => (1, cube.z / x, -cube.y / x),
            (false, _, true) => (4, cube.x / z, -cube.y / z),
            (false, _, false) => (5, -cube.x / z, -cube.y / z),
        };
        let size = bake.width() as f32;
        let texel = |c: f32| (((c * 0.5 + 0.5) * size) as u32).min(bake.width() - 1);
        let colour = bake
            .get_color_at_3d(texel(u), texel(v), face)
            .expect("the bake has six layers")
            .to_linear();
        colour.red + colour.green + colour.blue
    }

    /// Do for the filter that runs what Bevy and the render world do: give it its maps, then report its
    /// passes recorded. The maps.
    fn run_filter(app: &mut App) -> EnvironmentMapLight {
        let SkyLight::Filtering(filter) = *app.world().resource::<SkyLight>() else {
            panic!("a filter runs");
        };
        let maps = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            EnvironmentMapLight {
                diffuse_map: images.add(Image::default()),
                specular_map: images.add(Image::default()),
                ..default()
            }
        };
        app.world_mut().entity_mut(filter).insert(maps.clone());
        app.update();
        assert!(
            app.world()
                .get::<GeneratedEnvironmentMapLight>(filter)
                .is_some(),
            "the filter is retired only once its passes have been recorded",
        );
        let recorded = app.world().resource::<RecordedSkyFilters>().clone();
        recorded.0.lock().unwrap().push(filter);
        app.update();
        maps
    }

    /// The maps `view` is lit by.
    fn lit_by(app: &App, view: Entity) -> (&Handle<Image>, &Handle<Image>) {
        let light = (app.world().get::<EnvironmentMapLight>(view))
            .expect("every battlefield view carries the filtered maps");
        (&light.diffuse_map, &light.specular_map)
    }

    /// The sky light's steady state, which the frame cost depends on: once the render world
    /// reports the filter's passes recorded, no `GeneratedEnvironmentMapLight` is left for bevy to
    /// re-filter every frame, and every battlefield view (present then, or spawned later) carries
    /// the one filtered pair. Until that report the filter must survive: retiring it early leaves
    /// the views with maps nothing ever wrote.
    #[test]
    fn the_sky_is_filtered_once_and_then_shared_by_every_battlefield_view() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().add_plugins(plugin);
        let view = app.world_mut().spawn(Camera3d::default()).id();
        app.update();
        let maps = run_filter(&mut app);
        let later_view = app.world_mut().spawn(Camera3d::default()).id();
        app.update();

        let world = app.world_mut();
        let mut filters = world.query::<&GeneratedEnvironmentMapLight>();
        let left = filters.iter(world).count();
        assert_eq!(left, 0, "nothing is left for bevy to filter again");
        for view in [view, later_view] {
            assert_eq!(lit_by(&app, view), (&maps.diffuse_map, &maps.specular_map));
        }
    }

    /// ANOTHER SKY REPLACES ALL OF THE ONE BEFORE IT, whose light a view keeps until its own is filtered. The
    /// player relies on it: a match under a mixture of two skies has shadows that point away from its sun, and
    /// a view with no sky's light draws with other pipelines, which is a freeze in play. Mutants: a part of
    /// the sky that is laid only on a view that has none; the old light taken away at once.
    #[test]
    fn another_sky_replaces_all_of_the_one_before_it() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>().add_plugins(plugin);
        let world = app.world_mut();
        let view = world.spawn(Camera3d::default()).id();
        spawn_sun(&mut world.commands(), Sky::default());
        world.flush();
        app.update();
        let old = run_filter(&mut app);

        let (look, _) = look();
        let sky = Sky(Box::leak(Box::new(look.admitted("fixture", Vec3::ZERO))));
        lay(app.world_mut(), sky, sky.cube_maps());
        app.update();
        assert_eq!(lit_by(&app, view), (&old.diffuse_map, &old.specular_map));

        let world = app.world_mut();
        let mut suns = world.query::<(&DirectionalLight, &Transform)>();
        let (light, pose) = suns.single(world).expect("one sun shines");
        assert!(pose.back().abs_diff_eq(sky.toward_sun(), 1e-5));
        assert_eq!(light.illuminance, sky.sun_light().illuminance);
        assert_eq!(light.color, sky.sun_light().color);
        assert!(light.shadow_maps_enabled, "the sun still casts");
        let drawn = app.world().entity(view);
        let behind = drawn.get::<Skybox>().expect("the view draws the sky");
        assert_eq!(behind.brightness, sky.0.look.sky_intensity_cd_m2.0.0);
        let haze = drawn.get::<DistanceFog>().expect("the view has the haze");
        assert_eq!(haze.color, sky.0.look.haze().color);
        assert!(sky.0.look.exposes((
            drawn.get::<Exposure>(),
            drawn.get::<ColorGrading>(),
            drawn.get::<Tonemapping>(),
        )));

        let new = run_filter(&mut app);
        assert_eq!(lit_by(&app, view), (&new.diffuse_map, &new.specular_map));
    }

    /// Every sky of the shipped map loads, and every sky it ships can be picked. The player relies on the
    /// first and whoever adds a sky on the second: a file that no list names is never seen. Mutants: a file
    /// left out of the list; a sky with a value outside its domain.
    #[test]
    fn the_map_lists_every_sky_it_ships_and_each_loads() {
        let root = crate::map::tests::shipped_assets();
        assert_eq!(load(&root).len(), listed::names().len());
        let files = std::fs::read_dir(crate::map::map_dir(&root).join("view/sky")).unwrap();
        let mut shipped: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
        shipped.sort();
        let mut listed: Vec<_> = (listed::names().iter())
            .map(|name| std::ffi::OsString::from(format!("{name}.ron")))
            .collect();
        listed.sort();
        assert_eq!(shipped, listed);
    }

    /// The warm-up's rig waits for the light, the haze, the contrast and the curve: one drawn before them
    /// builds pipelines no match draws with, and leaves the match's own to it. A view that lights its own
    /// stage is not waited for, and light that is ablated never comes.
    #[test]
    fn the_sky_is_settled_once_every_battlefield_view_has_what_the_map_gives_it() {
        use crate::render_cost::Ablate;
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        world.init_resource::<Sky>();
        let look = &Sky::default().0.look;
        let settled = |world: &mut World| world.run_system_once(settled).unwrap();
        world.spawn((Camera3d::default(), CameraProfile::PenCamInset));
        assert!(!settled(&mut world), "no battlefield view yet");
        let view = world
            .spawn((
                Camera3d::default(),
                CameraProfile::Battlefield,
                look.exposure(),
                look.contrast(),
                CURVE,
            ))
            .id();
        world.init_resource::<Ablate>();
        world.resource_mut::<Ablate>().env_light = true;
        assert!(!settled(&mut world), "no haze yet");
        world.entity_mut(view).insert(look.haze());
        assert!(settled(&mut world), "no light is coming");
        world.remove_resource::<Ablate>();
        assert!(!settled(&mut world), "no light yet");
        world
            .entity_mut(view)
            .insert(EnvironmentMapLight::default());
        assert!(settled(&mut world));
        world.entity_mut(view).insert(Tonemapping::Reinhard);
        assert!(!settled(&mut world), "another curve");
        let twice = of(2.0 * look.contrast.0.0);
        world
            .entity_mut(view)
            .insert((CURVE, curve::contrast(twice)));
        assert!(!settled(&mut world), "a contrast that is not the map's");
    }
}
