//! The Garage's room: the numbers it is made, lit, laid out and looked at by ([`FILE`], which says what
//! each means), and its lamps. It stands at the world's origin, in `render_policy`'s Garage channel.
//!
//! The files beside it were made from its `baked` block and a few files more ([`Files`]), and are refused
//! when one of those is another now.
//!
//! The file is written in the axes of the room's Blender scene, which its header explains. Places
//! become the game's as they are read ([`Place`]); the tank's place, the hall and the yard are kept in the
//! file's axes and turned by their readers ([`in_game`], `assets/shaders/garage_outside.wesl`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Finite, Part, Positive, Positives, Span, Tint};
use crate::flow::{Flow, FlowScoped};
use crate::geometry_lod::certificate::sha256_file;
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::LightProfile;

pub(super) const FILE: &str = "assets/garage/room.ron";
const FILES: &str = "assets/garage/baked.ron";
/// What makes [`FILES`] and all it names.
const EXPORT: &str = "scripts/garage/export.sh";
/// Resolution: Bevy ends a lamp's light at this distance, metres. Far enough past the room to take
/// at most a fiftieth of it anywhere in the hall.
const LAMP_RANGE: f32 = 45.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Room {
    baked: Baked,
    /// How much of a [`How::Baked`] lamp's own light the tank gets as well, by the lamp's name.
    over_tank: BTreeMap<String, Sourced<Part>>,
    pub(super) exposure_ev100: Sourced<Finite>,
    pub(super) glow: BTreeMap<String, Glow>,
    pub(super) rain: Rain,
    pub(super) puddles: Puddles,
    pub(super) stand: Stand,
    pub(super) eye: Sight,
}

/// All that `scripts/garage/export.sh` reads of the file. What the game has no use for is held to
/// notice a change.
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Baked {
    lamps: Vec<Lamp>,
    night: Night,
    place: Sourced<Spot>,
    hall: Hall,
    view: View,
    yard: Yard,
    rain: RainPicture,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Lamp {
    name: String,
    how: How,
    place: Sourced<Place>,
    aim: Sourced<Place>,
    lumens: Sourced<Positive>,
    kelvin: Sourced<f32>,
    /// Degrees across.
    cone: Sourced<Positive>,
    /// Metres.
    radius: Sourced<Positive>,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
enum How {
    /// Lit by the game, shadowed, at full strength inside `full` degrees across.
    Live { full: Sourced<Positive> },
    /// Whole in the room's files. The tank gets what comes back off the room ([`Bounce`]), and the lamp's
    /// own light as far as `over_tank` says.
    Baked,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Night {
    low: Sourced<Tint>,
    high: Sourced<Tint>,
    nits: Sourced<Positive>,
    seen: Sourced<Part>,
    indoors: Sourced<Part>,
}

/// In metres.
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Hall {
    pub(super) x: Sourced<Span>,
    pub(super) y: Sourced<Span>,
    /// The undersides of the roof's two slopes: at the side walls, and where they meet, over the middle of `x`.
    slopes: Sourced<Span>,
    /// The undersides of the tie beams, with the straps round them.
    pub(super) ties: Sourced<Positive>,
}

/// In metres.
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct View {
    pub(super) looks_at: Sourced<Place>,
    pub(super) farthest: Sourced<Positive>,
    pub(super) lowest: Sourced<Positive>,
}

/// In metres.
#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Yard {
    pub(super) doorway: Sourced<(f32, f32, Positive)>,
    near: Sourced<f32>,
    pub(super) far: Sourced<Positive>,
    left: Sourced<(f32, f32)>,
    right: Sourced<(f32, f32)>,
    pub(super) card_x: Sourced<Span>,
    pub(super) card_z: Sourced<Span>,
    skirt: Sourced<Positive>,
    seen_from: Sourced<Place>,
    glint: Sourced<Positive>,
    rim: Sourced<Part>,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct RainPicture {
    /// Metres.
    tile: Sourced<Positives>,
    streaks: Streaks,
    drips: Streaks,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Streaks {
    per_m2: Sourced<Positive>,
    long: Sourced<Span>,
    wide: Sourced<Span>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Glow {
    colour: Sourced<Tint>,
    nits: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rain {
    /// Metres.
    pub(super) planes: Sourced<[Positive; 4]>,
    pub(super) widened: Sourced<[Positive; 4]>,
    pub(super) thinned: Sourced<[Part; 4]>,
    pub(super) speed: Sourced<Positive>,
    pub(super) lean: Sourced<Finite>,
    pub(super) hides: Sourced<Part>,
    pub(super) drip_shows: Sourced<Span>,
    lit_by: String,
    lamp_share: Sourced<Positive>,
    pub(super) lamp_near: Sourced<Positive>,
    sky_share: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Puddles {
    pub(super) sky: Sourced<Positive>,
    pub(super) houses: Sourced<Positive>,
    pub(super) smear: Sourced<Positives>,
    pub(super) wind: Sourced<Positive>,
    pub(super) ring: Sourced<Positive>,
    pub(super) ring_wide: Sourced<Positive>,
    pub(super) ring_cells: Sourced<Positives>,
    pub(super) ring_rates: Sourced<Positives>,
}

/// In metres and degrees.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stand {
    faces: Sourced<Finite>,
    pub(super) half_width: Sourced<Positive>,
    pub(super) ahead: Sourced<Positive>,
    pub(super) height: Sourced<Positive>,
}

/// In metres and degrees.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sight {
    pub(super) opening: Sourced<(f32, f32, f32)>,
    pub(super) lens: Sourced<Positive>,
    pub(super) nearest: Sourced<Positive>,
    pub(super) steepest: Sourced<Positive>,
    /// Round and over.
    pub(super) turn: Sourced<Positives>,
    pub(super) zoom: Sourced<Positive>,
}

/// What `scripts/garage/export.sh` wrote with its files: what they were made from, and what only it
/// could tell the game of them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Files {
    from: Baked,
    /// The sha256 of the files themselves and of the colours they were reckoned with, by their paths
    /// under the asset root.
    shipped: BTreeMap<String, String>,
    /// The same of what the game does not carry, by paths in the repository.
    #[cfg_attr(not(test), expect(dead_code, reason = "a player has no such file"))]
    sources: BTreeMap<String, String>,
    /// The surface packs worn in room.glb, by material.
    pub(super) packs: BTreeMap<String, Pack>,
    pub(super) white: White,
    pub(super) bounce: Bounce,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pack {
    /// Its three maps under the asset root, up to `_diff.ktx2`, `_nor_gl.ktx2` and `_arm.ktx2`.
    pub(super) maps: String,
    /// What its colour is multiplied by.
    pub(super) gain: Positive,
}

/// cd/m² of full white in yard.ktx2 and in night.ktx2.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct White {
    pub(super) yard: Positive,
    pub(super) night: Positive,
}

/// What a face of the tank gets of the lit room, by the way it looks, as the luminance a white one would
/// have, cd/m². The tank is not in it: its shadow is the game's to add.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bounce {
    up: Tint,
    level: Tint,
    down: Tint,
}

/// A spot on the floor, in the file's plan.
#[derive(Clone, Copy, Deserialize, PartialEq)]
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
#[derive(Clone, Copy, Deserialize, PartialEq)]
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

/// The game's `place` in the file's axes, for a shader that reckons in them.
pub(super) fn in_file(place: Vec3) -> Vec3 {
    Vec3::new(place.x, -place.z, place.y)
}

/// `light`, linear Rec.709.
fn color(light: Vec3) -> LinearRgba {
    LinearRgba::rgb(light.x, light.y, light.z)
}

impl Glow {
    /// cd/m².
    pub(super) fn light(&self) -> LinearRgba {
        color(self.colour.0.0 * self.nits.0.0)
    }
}

impl Bounce {
    pub(super) fn light(&self, images: &mut Assets<Image>) -> EnvironmentMapLight {
        let [up, level, down] = [self.up, self.level, self.down].map(|tint| color(tint.0));
        EnvironmentMapLight::hemispherical_gradient(images, up, level, down)
    }
}

/// The room, and the files made from it.
static ROOM: LazyLock<(Room, Files)> = LazyLock::new(|| {
    read(
        include_str!("../../assets/garage/room.ron"),
        include_str!("../../assets/garage/baked.ron"),
    )
    .unwrap_or_else(|error| panic!("{error}"))
});

pub(super) fn get() -> &'static Room {
    &ROOM.0
}

pub(super) fn files() -> &'static Files {
    &ROOM.1
}

fn read(room: &str, files: &str) -> Result<(Room, Files), String> {
    let room: Room = from_shipped_str(FILE, room)?;
    room.check().map_err(|fault| format!("{FILE}: {fault}"))?;
    let files: Files = from_shipped_str(FILES, files)?;
    if let Some(block) = room.baked.changed_since(&files.from) {
        return Err(format!(
            "{FILE}: baked.{block} is another than the room's files were made from; make them \
             anew with {EXPORT}"
        ));
    }
    Ok((room, files))
}

impl Baked {
    /// The first block that is not what it was in `then`.
    fn changed_since(&self, then: &Self) -> Option<&'static str> {
        let Self {
            lamps,
            night,
            place,
            hall,
            view,
            yard,
            rain,
        } = self;
        [
            ("lamps", *lamps == then.lamps),
            ("night", *night == then.night),
            ("place", *place == then.place),
            ("hall", *hall == then.hall),
            ("view", *view == then.view),
            ("yard", *yard == then.yard),
            ("rain", *rain == then.rain),
        ]
        .into_iter()
        .find_map(|(block, same)| (!same).then_some(block))
    }
}

impl Files {
    /// Refuse a room of which a file under `assets` is another than these numbers were written with.
    pub(super) fn verify(&self, assets: &Path) {
        unchanged(&self.shipped, assets).unwrap_or_else(|fault| panic!("{fault}"));
    }
}

/// Whether each file under `root` still has the sha256 `written` for it.
fn unchanged(written: &BTreeMap<String, String>, root: &Path) -> Result<(), String> {
    for (name, written) in written {
        let file = root.join(name);
        let found = sha256_file(&file)
            .map_err(|error| format!("{}: cannot be read: {error}", file.display()))?;
        if found != *written {
            return Err(format!(
                "{}: not the file {FILES} was written with; hydrate it with git lfs pull, or make \
                 the room's files anew with {EXPORT}",
                file.display()
            ));
        }
    }
    Ok(())
}

impl Stand {
    /// How a tank on the stand is turned, in the game's axes.
    pub(super) fn turned(&self) -> Quat {
        Quat::from_rotation_y(self.faces.0.0.to_radians())
    }
}

impl Hall {
    /// Whether a point over `at`, in the file's plan, is between the walls.
    pub(super) fn holds(&self, at: Vec2) -> bool {
        self.x.0.holds(at.x) && self.y.0.holds(at.y)
    }

    /// How high a slope's underside is, `inward` of the side wall it rises from; past the wall it runs on down.
    pub(super) fn slope(&self, inward: f32) -> f32 {
        let (wide, rise) = (&self.x.0, &self.slopes.0);
        rise.low + (rise.high - rise.low) * inward / ((wide.high - wide.low) / 2.0)
    }
}

impl Room {
    /// The point `height` metres over the tank's place, in the game's axes.
    pub(super) fn over(&self, height: f32) -> Vec3 {
        in_game(self.baked.place.0.0.x, self.baked.place.0.0.y, height)
    }

    /// The corner of a box round a tank on the stand that is in a wall or past it, in the file's plan. From
    /// the stand's place the box reaches `ahead` the way the tank faces, `astern` behind it and
    /// `half_width` to each side, metres.
    pub(super) fn corner_outside(&self, ahead: f32, astern: f32, half_width: f32) -> Option<Vec2> {
        let nose = self.stand.turned() * Vec3::NEG_Z;
        let nose = Vec2::new(nose.x, -nose.z);
        let side = nose.perp() * half_width;
        [nose * ahead, nose * -astern]
            .into_iter()
            .flat_map(|end| [end + side, end - side])
            .map(|corner| self.baked.place.0.0 + corner)
            .find(|&corner| !self.hall().holds(corner))
    }

    pub(super) fn hall(&self) -> &Hall {
        &self.baked.hall
    }

    pub(super) fn view(&self) -> &View {
        &self.baked.view
    }

    pub(super) fn yard(&self) -> &Yard {
        &self.baked.yard
    }

    /// Metres the rain's picture covers, across and up.
    pub(super) fn rain_tile(&self) -> Vec2 {
        self.baked.rain.tile.0.0
    }

    /// A full streak's luminance by the night, cd/m², linear Rec.709.
    pub(super) fn rain_by_night(&self) -> Vec3 {
        let night = &self.baked.night;
        night.low.0.0 * (night.nits.0.0 * self.rain.sky_share.0.0)
    }

    /// The place of the lamp the rain is lit by, and a full streak's luminance a metre from it.
    pub(super) fn rain_by_lamp(&self) -> (Vec3, Vec3) {
        let lamp = (self.baked.lamps.iter())
            .find(|lamp| lamp.name == self.rain.lit_by)
            .expect("`check` refuses a rain lit by no lamp");
        let candela = lamp.lumens.0.0 / (4.0 * std::f32::consts::PI);
        let glow = black_body(lamp.kelvin.0) * (candela * self.rain.lamp_share.0.0);
        (lamp.place.0.0, glow)
    }

    /// What no number says of itself.
    fn check(&self) -> Result<(), String> {
        for lamp in &self.baked.lamps {
            let Lamp { name, cone, .. } = lamp;
            if cone.0.0 >= 180.0 || matches!(&lamp.how, How::Live { full } if full.0.0 >= cone.0.0)
            {
                return Err(format!("{name}: needs how.full < cone < 180 degrees"));
            }
            if !BLACK_BODIES.contains(&lamp.kelvin.0) {
                return Err(format!(
                    "{name}: kelvin must lie in {BLACK_BODIES:?}, where its colour law holds"
                ));
            }
            if lamp.place == lamp.aim {
                return Err(format!("{name}: aims at its own place"));
            }
        }
        let is_baked = |lamp: &Lamp| matches!(lamp.how, How::Baked);
        for name in self.over_tank.keys() {
            if !(self.baked.lamps.iter()).any(|lamp| lamp.name == *name && is_baked(lamp)) {
                return Err(format!(
                    "over_tank: {name:?} is no Baked lamp of baked.lamps"
                ));
            }
        }
        let lit_by = &self.rain.lit_by;
        let (eye, view) = (&self.eye, self.view());
        let looks_at = in_file(view.looks_at.0.0);
        for (holds, fault) in [
            (
                (self.baked.lamps.iter()).any(|lamp| lamp.name == *lit_by),
                "rain.lit_by must name one of baked.lamps",
            ),
            (
                eye.lens.0.0 < 180.0 && eye.steepest.0.0 < 90.0,
                "eye.lens must be under 180 degrees, eye.steepest under 90",
            ),
            (
                eye.nearest.0.0 < view.farthest.0.0,
                "eye.nearest must be under baked.view.farthest",
            ),
            (
                self.hall().holds(looks_at.truncate()) && looks_at.z > view.lowest.0.0,
                "baked.view.looks_at must lie in the hall, over baked.view.lowest",
            ),
            (
                super::eye::Eye::within(self, eye.opening.0).is_some(),
                "eye.opening must lie from eye.nearest to baked.view.farthest off \
                 baked.view.looks_at, over baked.view.lowest",
            ),
        ] {
            if !holds {
                return Err(fault.to_owned());
            }
        }
        let (ahead, half_width) = (self.stand.ahead.0.0, self.stand.half_width.0.0);
        if let Some(corner) = self.corner_outside(ahead, 0.0, half_width) {
            return Err(format!(
                "stand.ahead and stand.half_width reach {corner:.2} of the plan, outside baked.hall; \
                 move the tank's place"
            ));
        }
        Ok(())
    }
}

/// Where the colour law below holds, in kelvin.
const BLACK_BODIES: std::ops::RangeInclusive<f32> = 1667.0..=25_000.0;

/// The colour of a black body at `kelvin`, linear Rec.709 at luminance 1, so a lamp's colour leaves
/// its lumens alone. The chromaticity is the cubic fit of Kim et al. 2002 (US 7024034).
fn black_body(kelvin: f32) -> Vec3 {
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
    Vec3::new(
        Vec3::new(3.2404542, -1.5371385, -0.4985314).dot(xyz),
        Vec3::new(-0.969266, 1.8760108, 0.041556).dot(xyz),
        Vec3::new(0.0556434, -0.2040259, 1.0572252).dot(xyz),
    )
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Flow::Lobby), light_lamps);
}

/// A lamp of the room's files is there for the tank. The room has its light already and gets only its gleam, which
/// a lightmap cannot hold. It throws no shadow: see `over_tank` in the file.
fn light_lamps(mut commands: Commands) {
    let room = get();
    for lamp in &room.baked.lamps {
        let (live, full, share) = match (&lamp.how, room.over_tank.get(&lamp.name)) {
            (How::Live { full }, _) => (true, full.0.0, 1.0),
            (How::Baked, Some(share)) => (false, 0.0, share.0.0),
            (How::Baked, None) => continue,
        };
        commands.spawn((
            Name::new(lamp.name.clone()),
            FlowScoped(Flow::Lobby),
            LightProfile::GarageLamp,
            SpotLight {
                color: color(black_body(lamp.kelvin.0)).into(),
                intensity: lamp.lumens.0.0 * share,
                range: LAMP_RANGE,
                radius: lamp.radius.0.0,
                inner_angle: full.to_radians() / 2.0,
                outer_angle: lamp.cone.0.0.to_radians() / 2.0,
                // Whatever the player's Shadow distance: it is the sun's alone, OFF included.
                shadow_maps_enabled: live,
                affects_lightmapped_mesh_diffuse: live,
                ..default()
            },
            Transform::from_translation(lamp.place.0.0).looking_at(lamp.aim.0.0, Vec3::Y),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lamp changed in the room's file is refused until its files are made anew, and the message
    /// says how; one of the numbers the game alone reads needs no such thing. Whoever tunes the room
    /// relies on both: a stale picture beside a changed lamp looks like a wrong lamp. Mutant: a block
    /// left out of `Baked::changed_since`.
    #[test]
    fn a_changed_lamp_is_refused_until_the_room_is_exported_again() {
        let room = include_str!("../../assets/garage/room.ron");
        let files = include_str!("../../assets/garage/baked.ron");
        let with = |field: &str| {
            assert!(room.contains(field), "fixture: {field}");
            read(&room.replacen(field, &format!("{field}1"), 1), files).map(|_| ())
        };
        assert_eq!(read(room, files).map(|_| ()), Ok(()));
        assert_eq!(with("exposure_ev100: ("), Ok(()));
        for (field, block) in [
            ("lumens: (", "baked.lamps"),
            ("seen_from: ((", "baked.yard"),
            ("per_m2: (", "baked.rain"),
        ] {
            let refusal = with(field).expect_err(field);
            assert!(
                refusal.contains(block) && refusal.contains(EXPORT),
                "{refusal}"
            );
        }
    }

    /// The tank gets the light of a lamp that is there and is not the game's already: whoever renames a lamp or
    /// makes it `Live` reads it here, and not from a tank gone dark or lit twice. Mutant: `check` without it.
    #[test]
    fn a_lamp_over_the_tank_is_one_the_files_hold() {
        let file = include_str!("../../assets/garage/room.ron");
        let shipped: Room = from_shipped_str(FILE, file).unwrap_or_else(|error| panic!("{error}"));
        let named = |live: bool| {
            let mut lamps = shipped.baked.lamps.iter();
            let lamp = lamps.find(|lamp| matches!(lamp.how, How::Live { .. }) == live);
            lamp.expect("the room has both kinds").name.as_str()
        };
        for (name, stands) in [
            (named(false), true),
            (named(true), false),
            ("No lamp", false),
        ] {
            let mut room: Room = from_shipped_str(FILE, file).expect("read above");
            let share = *(shipped.over_tank.values().next()).expect("the shipped lamp");
            room.over_tank = [(name.to_owned(), share)].into();
            assert_eq!(room.check().is_ok(), stands, "{name}: {:?}", room.check());
        }
    }

    /// The room is lit once by each lamp: one that its files hold whole adds no light to the floor beside the
    /// tank, which would show as a patch, and draws no shadow map, which a weak graphics card would pay for. The
    /// work lamps, of which the files hold only the bounce, do both. Mutants: either flag the same for all.
    #[test]
    fn a_lamp_the_files_hold_lights_the_room_no_second_time() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        world
            .run_system_once(light_lamps)
            .expect("it needs nothing");
        let mut lamps = world.query::<(&Name, &SpotLight)>();
        let mut held = 0;
        for (name, light) in lamps.iter(&world) {
            let live = !get().over_tank.contains_key(name.as_str());
            assert_eq!(light.affects_lightmapped_mesh_diffuse, live, "{name}");
            assert_eq!(light.shadow_maps_enabled, live, "{name}");
            held += usize::from(!live);
        }
        assert_eq!(held, get().over_tank.len(), "a lamp over the tank is dark");
    }

    /// The room's files were made from the exporter's lists as they are. Whoever edits the lists relies on
    /// it: the game carries none of them, so a wall left out or a surface changed without an export would
    /// go unseen. Mutant: a list edited alone.
    #[test]
    fn the_room_was_made_from_the_lists_as_they_are() {
        let sources = &files().sources;
        assert!(!sources.is_empty());
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(unchanged(sources, repository), Ok(()));
    }

    /// A tank turned on the stand is kept off the walls by the corners of its box, which come nearer to one
    /// than its ends and sides do: the player sees no hull in a wall. Mutant: a box measured along the
    /// tank's two centre lines.
    #[test]
    fn a_turned_tank_is_kept_off_the_walls_by_its_corners() {
        let file = include_str!("../../assets/garage/room.ron");
        let square = "faces: (180.0";
        assert!(file.contains(square), "fixture: {square}");
        // FIXTURE: 4 m before the place, 7 m behind and 2.2 m to each side stand square in the
        // shipped room. Turned by 20 degrees a stern corner lies 7 sin 20 + 2.2 cos 20 = 4.46 m
        // aside of the place, where the wall is 4.16 m off, while the middles of that side and end
        // lie 2.07 m and 2.39 m aside.
        for (faces, outside) in [(square, false), ("faces: (200.0", true)] {
            let room: Room = from_shipped_str(FILE, &file.replacen(square, faces, 1))
                .unwrap_or_else(|error| panic!("{error}"));
            let corner = room.corner_outside(4.0, 7.0, 2.2);
            assert_eq!(corner.is_some(), outside, "{faces}: {corner:?}");
        }
    }
}
