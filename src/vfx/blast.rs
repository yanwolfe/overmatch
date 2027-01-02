//! The game's visual effects: what a blast throws, and its flash. View only (ADR-0014).
//!
//! A blast is thrown once, by a strike on the ground ([`Blaster::throw`]), by a [`ShellBurst`], by what
//! leaves a wall at its back ([`ThrownOut`]) or by a shot ([`gun`]), and all that is drawn of it follows
//! from its age ([`draw`]). Only the smoke of a belt is written again, by the rounds that follow it.
//! `assets/vfx/blast.ron` states one of size 1; a blast's size is the cube root of its energy over the
//! reference, and that of what leaves a wall the cube root of its volume. A length grows with the size, a
//! time and a speed with its root ([`Clock`]), light with its square, and nothing with the viewer's
//! distance (ADR-0023). Only the splinters of a flash and the life of a glow are the same at every size.
//! How many show at once is bounded in [`limit`].
//!
//! What pushes the earth: the filler along the ground's normal, the round's own energy along the normal
//! and, by the cosine of its angle to the ground, onward. So a flat solid shot throws its earth forward.
//!
//! A burst on hard matter throws the shell's own soot, and in it the dust and chips the substance states
//! ([`crate::substances::SurfaceFeedback::thrown`]), which may be none. How the matter breaks is not drawn here.
//!
//! Lumps are as large as makes all of them together what the blast digs out: a crater's volume goes with
//! the energy, so a lump's width goes with the size like every other length.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use crate::ballistics::{BurstFace, ShellBurst};
use crate::fill::{ShownFill, ShownGround};
use crate::render_policy::LightProfile;
use crate::sky::Sky;
use crate::substances::SurfaceFeedback;
use crate::terrain_grid::HeightGrid;
use crate::warm_up;

use super::ViewRng;
use film::Pour;
use look::{ClodLook, LightLook, look};

mod draw;
mod film;
mod gun;
mod limit;
mod look;

/// Resolution: how far toward the sun a hill is looked for that hides it, m: a farther one would have to
/// stand 260 m over the blast to hide a sun 5° up.
const HILLS_M: f32 = 3000.0;
/// Resolution: two films stand for every slope. A face within this of level, degrees, takes the one poured
/// on the ground, laid into it; a steeper one the wall's, upright. From behind, the wall's shows its flat
/// back at 0 and 8° and no longer at 20° (seen on the design's page).
const LEVEL_DEG: f32 = 20.0;
/// Resolution: a jet of dust is drawn in this many pieces, each half as long again as its share of the way,
/// so that they run into one another.
const JET_PIECES: u32 = 9;
/// Resolution: how long a clod's flight is followed for its landing, s.
const LONGEST_FLIGHT_S: f32 = 9.0;

/// Every blast that still shows, the oldest first, and the light they stand in.
#[derive(Resource)]
pub(super) struct Blasts {
    live: Vec<Blast>,
    thrown: u64,
    light: Light,
}

impl FromWorld for Blasts {
    fn from_world(world: &mut World) -> Self {
        Self::under(*world.get_resource_or_init::<Sky>())
    }
}

struct Blast {
    /// No two have the same.
    name: u64,
    /// When it was thrown, on the view's clock.
    since_s: f64,
    at: Vec3,
    size: f32,
    /// What it throws one by one, the largest first.
    bits: Vec<Bit>,
    kind: Kind,
}

enum Kind {
    Cloud(Filmed),
    /// Threads of dust driven out in the first instant, and how much of the sun reaches them.
    Jets {
        sunlit: f32,
    },
    Flash(Flash),
}

/// A cloud, shown from the film of a pour.
struct Filmed {
    pour: Pour,
    /// Its box's axes, as [`Pour`] says what each is. One way or the other round.
    axes: Mat3,
    /// The way its body goes, unit, by which its shade stands, and how high over the ground it starts, m.
    rises: Vec3,
    above: f32,
    /// The colours of what the film calls smoke and soil, linear, and how much of the film's there is of both.
    smoke: Vec3,
    soil: Vec3,
    thick: f32,
    /// How much of the film's fire there is of its own, and how bright that is, cd/m².
    fire: f32,
    fire_cd_m2: f32,
    /// What lights it from within.
    flash: Flash,
    /// How much of the sun reaches it past the hills.
    sunlit: f32,
    /// For a shot's: the mount whose smoke it is, and when, s after it was thrown, each later round came
    /// that thickens it.
    belt: Option<Belt>,
}

struct Belt {
    mount: gun::Mount,
    later_s: Vec<f32>,
}

impl Filmed {
    /// How much of the film's smoke and soil there is of it `age` seconds in.
    fn thick(&self, age: f32) -> f32 {
        let later = (self.belt.iter()).flat_map(|belt| &belt.later_s);
        let later: f32 = later.map(|at| ramp(0.0, gun::JOINS_S, age - at)).sum();
        self.thick * (1.0 + later)
    }
}

/// How a blast's time goes with its size.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Clock {
    /// What is thrown and what heat lifts: by the size's root.
    Thrown,
    /// A shot's gas. While it drives itself it is as fast at every size, so its time goes by the size; then its
    /// heat lifts it.
    Gas,
}

impl Clock {
    fn of(pour: Pour) -> Self {
        match pour {
            Pour::Earth | Pour::Wall | Pour::Ring => Self::Thrown,
            Pour::Brake | Pour::Plain => Self::Gas,
        }
    }

    /// The time at size 1, by which a film and a look go, that one of `size` reaches at `age`.
    fn at_size_1(self, size: f32, age: f32) -> f32 {
        let driven = self.driven_s();
        if age < driven * size {
            age / size
        } else {
            driven + (age - driven * size) / size.sqrt()
        }
    }

    /// The age at which one of `size` reaches `time` at size 1.
    fn at_size(self, size: f32, time: f32) -> f32 {
        let driven = self.driven_s().min(time);
        driven * size + (time - driven) * size.sqrt()
    }

    /// How long it goes by the size itself.
    fn driven_s(self) -> f32 {
        match self {
            Self::Thrown => 0.0,
            Self::Gas => look().gas.drives_itself_s,
        }
    }
}

/// The light of a blast's first instants: one of white, and that of the gas that burns on.
#[derive(Clone, Copy)]
struct Flash {
    clock: Clock,
    look: &'static LightLook,
    size: f32,
    /// Where each stands.
    white_at: Vec3,
    embers_at: Vec3,
    /// How much there is of each beside the look's.
    white: f32,
    embers: f32,
}

impl Flash {
    /// A burst's, of which `burns` is filler.
    fn of_burst(at: Vec3, size: f32, burns: f32) -> Self {
        Self {
            clock: Clock::Thrown,
            look: &look().burst_light,
            size,
            white_at: at,
            embers_at: at,
            white: burns,
            embers: burns,
        }
    }

    /// What it gives `age` seconds in, candela, and where the middle of that is.
    fn gives(&self, age: f32) -> (Vec3, Vec3) {
        let (look, t) = (self.look, self.clock.at_size_1(self.size, age));
        let white = look.peak_cd * (self.white * (-t / look.fades_s).exp());
        let embers = look.embers_cd * (self.embers * (-t / look.embers_fade_s).exp());
        let of_embers =
            embers.element_sum() / (white + embers).element_sum().max(f32::MIN_POSITIVE);
        (
            self.size * self.size * (white + embers),
            self.white_at.lerp(self.embers_at, of_embers),
        )
    }

    /// The same as a light, and where it stands.
    fn shines(&self, age: f32) -> (PointLight, Transform) {
        let (cd, at) = self.gives(age);
        let most = cd.max_element();
        let light = PointLight {
            color: Color::LinearRgba(LinearRgba::from_vec3(cd / most)),
            intensity: most * 4.0 * std::f32::consts::PI,
            ..default()
        };
        (light, Transform::from_translation(at))
    }
}

/// One clod or chip, one piece of a jet, or one glowing thing, as `blast_bits.wesl` reads it.
#[derive(Clone, Copy, Debug, Reflect, ShaderType)]
struct Bit {
    start: Vec3,
    /// Half its width, m.
    size: f32,
    velocity: Vec3,
    /// What the air takes of its speed, per second.
    drag: f32,
    /// A clod's own, linear; what a glowing bit sends the eye, cd/m².
    colour: Vec3,
    /// When a clod lands or a glowing bit has burnt out, s. A jet has no use for it.
    ends_s: f32,
    /// How much farther than its width it reaches from its middle, m: a chip across the way it leaves, a
    /// piece of a jet along that, once it has gone all of it. And how fast it tumbles end over end, rad/s.
    along: Vec3,
    tumbles: f32,
    /// How fast half the width of a jet grows, m/s, and at what half width it hides two thirds of what is
    /// behind it, m.
    widens: f32,
    hides_m: f32,
}

impl Bit {
    /// The radius of a round one that shows as much.
    fn radius(&self) -> f32 {
        (self.size * (self.size + self.along.length())).sqrt()
    }

    /// Where it is, `age` seconds after it was thrown: the air slows it in proportion to its speed. The
    /// shader's `flight` is the same law.
    fn at(&self, age: f32) -> Vec3 {
        let falls = Vec3::Y * (gravity_mps2() / self.drag);
        let gone = (1.0 - (-self.drag * age).exp()) / self.drag;
        self.start + (self.velocity + falls) * gone - falls * age
    }

    /// How fast it goes then.
    fn velocity_at(&self, age: f32) -> Vec3 {
        let falls = Vec3::Y * (gravity_mps2() / self.drag);
        (self.velocity + falls) * (-self.drag * age).exp() - falls
    }

    /// When it comes down on `ground`.
    fn lands(&self, ground: &impl Fn(Vec2) -> f32) -> f32 {
        let under = |age: f32| {
            let at = self.at(age);
            at.y <= ground(at.xz())
        };
        // Resolution: steps that grow with the flight find the first crossing of ground that is smooth
        // over the few metres between them; nine halvings then leave a millisecond.
        let (mut above, mut below) = (0.0, 0.03);
        while !under(below) {
            above = below;
            below += 0.03 + 0.05 * below;
            if below >= LONGEST_FLIGHT_S {
                return LONGEST_FLIGHT_S;
            }
        }
        for _ in 0..9 {
            let middle = 0.5 * (above + below);
            if under(middle) {
                below = middle;
            } else {
                above = middle;
            }
        }
        below
    }
}

/// What a shell's burst tore off a face, as it is drawn coming down: for the sound of it.
#[cfg_attr(
    not(feature = "audio"),
    expect(dead_code, reason = "only the sound reads it")
)]
#[derive(Event)]
pub(crate) struct Scattered {
    /// The struck matter's; `None` is the ground's earth.
    pub(crate) off: Option<SurfaceFeedback>,
    pub(crate) lumps: Vec<Lump>,
}

/// One lump of it.
#[cfg_attr(
    not(feature = "audio"),
    expect(dead_code, reason = "only the sound reads it")
)]
pub(crate) struct Lump {
    /// When it lands, where, and how fast.
    pub(crate) after_s: f32,
    pub(crate) at: Vec3,
    pub(crate) mps: f32,
    pub(crate) m3: f32,
}

impl Scattered {
    fn of(off: Option<SurfaceFeedback>, bits: &[Bit]) -> Self {
        let lumps = (bits.iter())
            .map(|bit| Lump {
                after_s: bit.ends_s,
                at: bit.at(bit.ends_s),
                mps: bit.velocity_at(bit.ends_s).length(),
                m3: 4.0 / 3.0
                    * std::f32::consts::PI
                    * bit.size.powi(2)
                    * (bit.size + bit.along.length()),
            })
            .collect();
        Self { off, lumps }
    }
}

/// What pulls all that is thrown down.
fn gravity_mps2() -> f32 {
    -super::look::impact().debris_gravity.y
}

/// A contact that throws earth.
pub(super) struct Contact {
    pub(super) at: Vec3,
    pub(super) normal: Vec3,
    /// The round's velocity as it arrives, m/s, never zero, and its energy, J.
    pub(super) arriving: Vec3,
    pub(super) arriving_j: f32,
    /// The blast of the burst it sets off on the spot, J; 0 for none.
    pub(super) blast_j: f32,
    /// The mean albedo of the soil below the surface, linear.
    pub(super) soil: Vec3,
    /// The share of a blast's earth that the ground gives up, 0..1.
    pub(super) lifted: f32,
}

impl Contact {
    /// How much of the push burns, the size of what is thrown, and which way.
    fn push(&self) -> (f32, f32, Vec3) {
        let own = look().earth.own_share * self.arriving_j;
        let push = own + self.blast_j;
        let flies = Dir3::new(self.arriving).expect("only a round that moves meets the ground");
        let onward = flies.reject_from_normalized(self.normal);
        let way = (self.normal + onward * (own / push)).normalize();
        (self.blast_j / push, size_of(push), way)
    }
}

/// What leaves a wall by the back of an opening, in the game's environment destruction (game state only).
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct ThrownOut {
    /// Where it leaves, and how fast in the mean, m/s, never zero.
    pub(crate) at: Vec3,
    pub(crate) velocity: Vec3,
    pub(crate) m3: f32,
    /// Whether it flies as chips: what is laid of units flies as those.
    pub(crate) chips: bool,
    pub(crate) feedback: SurfaceFeedback,
}

impl ThrownOut {
    /// How much of it flies in pieces, m³: the rest is the powder of its cloud.
    pub(crate) fn pieces_m3(&self) -> f32 {
        self.m3 * (1.0 - look().breach.powder)
    }
}

/// What it takes to throw one.
#[derive(SystemParam)]
pub(super) struct Blaster<'w> {
    blasts: ResMut<'w, Blasts>,
    /// Absent in a world that is one flat slab.
    ground: Option<Res<'w, HeightGrid>>,
    rubble: Res<'w, ShownFill>,
    /// The view's own: in a tick of the simulation `Time` alone is the tick's, a part of a frame behind.
    time: Res<'w, Time<Virtual>>,
}

impl Blaster<'_> {
    /// What a strike throws off the ground.
    pub(super) fn throw(&mut self, contact: &Contact, dice: &mut ViewRng, commands: &mut Commands) {
        let (burns, size, way) = contact.push();
        let soil = contact.soil * look().burst.lumps_shade;
        let torn = Torn {
            at: contact.at,
            normal: contact.normal,
            way,
            size,
            faster: size.sqrt(),
            share: contact.lifted,
            colour: soil,
        };
        let sunlit = self.sunlit(contact.at, size);
        if contact.blast_j > 0.0 {
            // The filler alone drives jets, straight off the ground, and they leave before all else.
            let (size, way) = (size_of(contact.blast_j), contact.normal);
            let jets = Torn { size, way, ..torn }.jets(dice);
            (self.blasts).add(&self.time, contact.at, size, jets, Kind::Jets { sunlit });
        }
        let bits = self.tear(&torn, &look().clods, 1.0, dice);
        if contact.blast_j > 0.0 {
            commands.trigger(Scattered::of(None, &bits));
        }
        let look = &look().burst;
        let smoke = look.smoke_share * burns;
        let cloud = Filmed {
            rises: way,
            smoke: soil.lerp(look.smoke_linear, burns),
            soil,
            thick: smoke + (1.0 - smoke) * contact.lifted,
            sunlit,
            ..Filmed::of_burst(
                Pour::Earth,
                laid(contact.normal, way, dice),
                contact.at,
                size,
                burns,
            )
        };
        (self.blasts).add(&self.time, contact.at, size, bits, Kind::Cloud(cloud));
    }

    /// What a burst on a face of hard matter throws beside its flash.
    fn throw_off(
        &mut self,
        burst: &ShellBurst,
        face: &BurstFace,
        dice: &mut ViewRng,
        commands: &mut Commands,
    ) {
        let (look, at, size) = (look(), burst.position, size_of(burst.blast_j));
        let normal = *outward(face);
        let powder = shaded(face.feedback.powder_linear());
        let thrown = face.feedback.thrown;
        let (own, dust) = (look.burst.smoke_share, thrown.dust());
        let bits = thrown.chips().map_or_else(Vec::new, |chips| {
            let torn = Torn {
                at,
                normal,
                way: normal,
                size,
                faster: size.sqrt(),
                share: chips.share(),
                colour: shaded(face.feedback.exposed_linear()),
            };
            self.tear(&torn, &look.chips, chips.length(), dice)
        });
        if !bits.is_empty() {
            commands.trigger(Scattered::of(Some(face.feedback), &bits));
        }
        let (pour, axes, rises) = poured(normal, dice);
        // What the film calls soil is the face's dust as far as it gives any, and soot for the rest.
        let of_face = dust / (own + (1.0 - own) * dust);
        let soil = look.burst.smoke_linear.lerp(powder, of_face);
        let cloud = Filmed {
            rises,
            above: (at.y - self.ground(at.xz())).max(0.0),
            smoke: look.burst.smoke_linear,
            soil,
            thick: own + (1.0 - own) * dust,
            sunlit: self.sunlit(at, size),
            ..Filmed::of_burst(pour, axes, at, size, 1.0)
        };
        (self.blasts).add(&self.time, at, size, bits, Kind::Cloud(cloud));
    }

    /// What leaves a wall by its back: a cloud without fire, as large as its powder makes, and the chips of it.
    fn throw_out(&mut self, out: &ThrownOut, dice: &mut ViewRng, commands: &mut Commands) {
        let look = look();
        let way = *Dir3::new(out.velocity).expect("only what moves leaves a wall");
        let thrown = out.feedback.thrown;
        let bits = (thrown.chips().filter(|_| out.chips)).map_or_else(Vec::new, |chips| {
            let middle = |(least, most): (f32, f32)| 0.5 * (least + most);
            let torn = Torn {
                at: out.at,
                normal: way,
                way,
                size: (out.pieces_m3() / look.chips.holds_m3).cbrt(),
                faster: out.velocity.length()
                    / (middle(look.chips.speed_mps) * middle(look.chips.slower)),
                share: 1.0,
                colour: shaded(out.feedback.exposed_linear()),
            };
            self.tear(&torn, &look.chips, chips.length(), dice)
        });
        if !bits.is_empty() {
            commands.trigger(Scattered::of(Some(out.feedback), &bits));
        }
        let (pour, axes, rises) = poured(way, dice);
        let powder_m3 = out.m3 - out.pieces_m3();
        let cloud_m3 = powder_m3 * super::look::rubble_dust().cloud_per_matter;
        let size = (cloud_m3 / pour.film().cloud_m3()).cbrt();
        let powder = shaded(out.feedback.powder_linear());
        let cloud = Filmed {
            rises,
            above: (out.at.y - self.ground(out.at.xz())).max(0.0),
            smoke: powder,
            soil: powder,
            // A cubic metre of it holds as much dust in a small cloud as in a large one, so it is as thick a metre,
            // where the film's is as thick over its whole width at every size.
            thick: thrown.dust() * size,
            sunlit: self.sunlit(out.at, size),
            ..Filmed::of_burst(pour, axes, out.at, size, 0.0)
        };
        (self.blasts).add(&self.time, out.at, size, bits, Kind::Cloud(cloud));
    }

    /// The height at `xz` of the ground as it is shown; the top of the flat slab is at 0. A round passes
    /// through crushed rubble and bursts under it (`crate::fill`): what it throws and lights starts on it.
    fn ground(&self, xz: Vec2) -> f32 {
        let rubble = &self.rubble.0;
        (self.ground.as_ref()).map_or(0.0, |terrain| ShownGround { terrain, rubble }.height_at(xz))
    }

    /// The flash itself: `bits`, all that glows of it, and its light on the world, to which [`limit`] gives its
    /// shadows.
    fn flash(&mut self, at: Vec3, bits: Vec<Bit>, flash: Flash, commands: &mut Commands) {
        let (light, stands) = flash.shines(0.0);
        let name = (self.blasts).add(&self.time, at, flash.size, bits, Kind::Flash(flash));
        commands.spawn((
            LightOf(name),
            PointLight {
                range: flash.look.range_m * flash.size,
                radius: flash.look.radius_m * flash.size,
                ..light
            },
            LightProfile::BattlefieldMuzzleFlash,
            stands,
        ));
    }

    /// How much of the sun reaches a cloud of `size` past the hills. Resolution: at three heights of it.
    fn sunlit(&self, at: Vec3, size: f32) -> f32 {
        let lit = |height: f32| {
            let (from, toward) = (at + Vec3::Y * height * size, self.blasts.light.toward_sun);
            (self.ground.as_ref()).is_none_or(|grid| grid.cast_ray(from, toward, HILLS_M).is_none())
        };
        let heights = [0.5, 2.0, 4.0];
        heights.iter().filter(|height| lit(**height)).count() as f32 / heights.len() as f32
    }

    /// The lumps big enough to see one by one, the largest first. One is `longer` times as long as wide.
    fn tear(&self, torn: &Torn, look: &ClodLook, longer: f32, dice: &mut ViewRng) -> Vec<Bit> {
        let mut bits = torn.lumps(look, longer, &|xz| self.ground(xz), dice);
        bits.sort_by(|a, b| b.radius().total_cmp(&a.radius()));
        bits
    }
}

/// `linear` of a face as lumps that shade each other send it back.
fn shaded(linear: [f32; 3]) -> Vec3 {
    Vec3::from(linear) * look().burst.lumps_shade
}

/// The film of a cloud that leaves a face along `normal`, its axes, and the way its body goes.
fn poured(normal: Vec3, dice: &mut ViewRng) -> (Pour, Mat3, Vec3) {
    if normal.y.abs() > LEVEL_DEG.to_radians().cos() {
        (Pour::Earth, laid(normal, normal, dice), normal)
    } else {
        let axes = upright(normal, dice);
        (Pour::Wall, axes, (axes.y_axis + Vec3::Y).normalize())
    }
}

/// The struck face's normal.
fn outward(face: &BurstFace) -> Dir3 {
    Dir3::new(face.normal).expect("the authority's word on a face is checked as it arrives")
}

/// A film's axes laid into a face that looks along `normal`, its second along `way`. One film serves
/// every cloud: turned and mirrored, no two look alike.
fn laid(normal: Vec3, way: Vec3, dice: &mut ViewRng) -> Mat3 {
    let turned = Quat::from_rotation_arc(Vec3::Y, normal)
        * Quat::from_rotation_y(dice.range(0.0, std::f32::consts::TAU));
    Mat3::from_cols(turned * Vec3::X * mirrored(dice), way, turned * Vec3::Z)
}

/// A film's axes before a face too steep to be laid into: the second level and away from it, the third up,
/// since the film falls and rises along that one. It leans a little, and is mirrored.
fn upright(normal: Vec3, dice: &mut ViewRng) -> Mat3 {
    let out = normal.with_y(0.0).normalize();
    let lean = dice.range(-1.0, 1.0) * look().wall.leans_rad;
    let up = Quat::from_axis_angle(out, lean) * Vec3::Y;
    Mat3::from_cols(up.cross(out) * mirrored(dice), out, up)
}

fn mirrored(dice: &mut ViewRng) -> f32 {
    if dice.next_f32() < 0.5 { -1.0 } else { 1.0 }
}

impl Blasts {
    /// None yet, under `sky`.
    pub(super) fn under(sky: Sky) -> Self {
        Self {
            live: Vec::new(),
            thrown: 0,
            light: Light::of(sky),
        }
    }

    fn add(
        &mut self,
        time: &Time<Virtual>,
        at: Vec3,
        size: f32,
        bits: Vec<Bit>,
        kind: Kind,
    ) -> u64 {
        self.thrown += 1;
        self.live.push(Blast {
            name: self.thrown,
            since_s: time.elapsed_secs_f64(),
            at,
            size,
            bits,
            kind,
        });
        self.thrown
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.live.len()
    }

    /// How much of its film each cloud shows, and the colour of its earth.
    #[cfg(test)]
    pub(super) fn thrown_earth(&self) -> Vec<(f32, Vec3)> {
        (self.live.iter())
            .filter_map(|blast| match &blast.kind {
                Kind::Cloud(cloud) => Some((cloud.thick, cloud.soil)),
                Kind::Jets { .. } | Kind::Flash(_) => None,
            })
            .collect()
    }

    /// What the sun gives a face turned to it, lux.
    #[cfg(test)]
    pub(super) fn sun_lux(&self) -> f32 {
        self.light.sun.max_element() * std::f32::consts::PI
    }

    /// FIXTURE DATA: a flash that throws nothing.
    #[cfg(test)]
    pub(super) fn with_one() -> Self {
        let mut one = Self::under(Sky::default());
        let flash = Flash::of_burst(Vec3::ZERO, 1.0, 1.0);
        one.add(&default(), Vec3::ZERO, 1.0, Vec::new(), Kind::Flash(flash));
        one
    }

    /// A new battlefield has none of the last one's.
    pub(super) fn clear(&mut self) {
        self.live.clear();
    }
}

impl Blast {
    fn age(&self, now_s: f64) -> f32 {
        (now_s - self.since_s) as f32
    }

    fn clock(&self) -> Clock {
        match &self.kind {
            Kind::Cloud(cloud) => Clock::of(cloud.pour),
            Kind::Jets { .. } => Clock::Thrown,
            Kind::Flash(flash) => flash.clock,
        }
    }

    /// How long it shows, s.
    fn stands_s(&self) -> f32 {
        let stands_s = match &self.kind {
            Kind::Cloud(cloud) if cloud.thick == 0.0 => cloud.pour.film().fire_ends_s(),
            Kind::Cloud(cloud) => look().life(cloud.pour).stands_s,
            Kind::Jets { .. } => look().jets.fades_s.1,
            Kind::Flash(flash) => flash.look.ends_s,
        };
        self.clock().at_size(self.size, stands_s)
    }
}

impl Filmed {
    /// A burst's cloud before it is said what it is made of, `burns` of its push being filler.
    fn of_burst(pour: Pour, axes: Mat3, at: Vec3, size: f32, burns: f32) -> Self {
        let stands_off = axes.y_axis * look().flash.height_m * size;
        Self {
            pour,
            axes,
            rises: axes.y_axis,
            above: 0.0,
            smoke: Vec3::ZERO,
            soil: Vec3::ZERO,
            thick: 0.0,
            fire: 1.0,
            fire_cd_m2: look().burst.fire_cd_m2 * burns,
            flash: Flash::of_burst(at + stands_off, size, burns),
            sunlit: 1.0,
            belt: None,
        }
    }
}

/// What a blast tears off a face.
struct Torn {
    at: Vec3,
    normal: Vec3,
    /// The way the push goes.
    way: Vec3,
    size: f32,
    /// How many times as fast as a look states it leaves: a burst's by its size's root.
    faster: f32,
    /// How much of what a look states the face gives, 0..1.
    share: f32,
    /// Linear.
    colour: Vec3,
}

impl Torn {
    /// Turns what stands on level ground onto the face.
    fn face_up(&self) -> Quat {
        Quat::from_rotation_arc(Vec3::Y, self.normal)
    }

    /// The way out of what leaves `round` the face's normal and `rises` over the face. What was thrown
    /// straight up goes the way the push went.
    fn out(&self, round: f32, rises: f32) -> Vec3 {
        let level = rises.cos() * Vec2::from_angle(round);
        let leaves = self.face_up() * Vec3::new(level.x, rises.sin(), level.y);
        let leaning = self.way / self.way.dot(self.normal) - self.normal;
        (leaves + leaning * leaves.dot(self.normal)).normalize()
    }

    /// Clods of earth, or chips. They leave in fingers, each a string of all sizes, and come down on
    /// `ground`.
    fn lumps(
        &self,
        look: &ClodLook,
        longer: f32,
        ground: &impl Fn(Vec2) -> f32,
        dice: &mut ViewRng,
    ) -> Vec<Bit> {
        let largest = look.largest_m() * self.size;
        let mut bits = Vec::new();
        for _ in 0..(look.fingers as f32 * self.share).round() as u32 {
            let round = dice.range(0.0, std::f32::consts::TAU);
            let (flattest, steepest) = look.rises_between_rad;
            let rises = look.rises_rad.0 + bell(dice) * look.rises_rad.1;
            let rises = rises.clamp(flattest, steepest);
            let speed = dice.range(look.speed_mps.0, look.speed_mps.1) * self.faster;
            for _ in 0..dice.range(look.in_finger.0, look.in_finger.1).round() as u32 {
                let round = round + bell(dice) * look.spread_rad.0;
                let rises = (rises + bell(dice) * look.spread_rad.1).min(steepest);
                let speed = speed * dice.range(look.slower.0, look.slower.1);
                let radius = largest * look.sized(dice.next_f32());
                let pushed = self.out(round, rises);
                let foot = Vec3::new(dice.range(-1.0, 1.0), 0.0, dice.range(-1.0, 1.0));
                let mut start = self.at + self.face_up() * foot * look.foot_m * self.size;
                start.y = start.y.max(ground(start.xz()));
                // It holds as much as a round one, whatever its shape.
                let width = radius / longer.cbrt();
                let mut bit = Bit {
                    start,
                    size: width,
                    velocity: pushed * speed,
                    drag: look.drag_per_s.0 + look.drag_per_s.1 / radius,
                    colour: self.colour * dice.range(look.shade.0, look.shade.1),
                    ends_s: 0.0,
                    ..STILL
                };
                bit.ends_s = bit.lands(ground);
                if longer > 1.0 {
                    let turned = dice.range(0.0, std::f32::consts::TAU);
                    let across =
                        Quat::from_axis_angle(pushed, turned) * pushed.any_orthonormal_vector();
                    let tumbles = self::look().bits.tumbles_rad_per_s;
                    bit.along = across * (width * longer - width);
                    bit.tumbles = dice.range(tumbles.0, tumbles.1);
                }
                bits.push(bit);
            }
        }
        bits
    }

    /// Threads of loose earth, thick at the foot: the air stops them within a few metres. The end of one
    /// flies the whole of its reach, and each piece the share of it that it stands at.
    fn jets(&self, dice: &mut ViewRng) -> Vec<Bit> {
        let look = &look().jets;
        let slower = self.size.sqrt();
        let count = (look.count as f32 * self.share).round();
        let mut bits = Vec::new();
        for jet in 0..count as u32 {
            // One in each part of the way round, or they would stand in bunches.
            let round = (jet as f32 + dice.next_f32()) / count * std::f32::consts::TAU;
            let (flattest, steepest) = look.rises_between_rad;
            let rises = look.rises_rad.0 + bell(dice) * look.rises_rad.1;
            let (shortest, longest) = look.reach_m;
            let reaches = shortest + (longest - shortest) * dice.next_f32().powf(look.rarer);
            let whole = self.out(round, rises.clamp(flattest, steepest)) * reaches * self.size;
            let drag = dice.range(look.stops_per_s.0, look.stops_per_s.1) / slower;
            let wider = dice.range(look.wider.0, look.wider.1) * self.size;
            let colour = self.colour * dice.range(look.shade.0, look.shade.1);
            bits.extend((0..JET_PIECES).map(|piece| {
                let on = (piece as f32 + 0.5) / JET_PIECES as f32;
                let (at_foot, at_tip) = look.widens_mps;
                Bit {
                    start: self.at,
                    size: wider * (look.foot_m * (1.0 - on).powi(2) + look.tip_m),
                    velocity: whole * on * drag,
                    drag,
                    colour,
                    along: whole * (0.5 * 1.5 / JET_PIECES as f32),
                    widens: wider * (at_foot + (at_tip - at_foot) * on) / slower,
                    hides_m: look.hides_m * self.size,
                    ..STILL
                }
            }));
        }
        bits
    }
}

/// A bit that neither moves nor shows: what a kind of bit has no use for stays so.
const STILL: Bit = Bit {
    start: Vec3::ZERO,
    size: 0.0,
    velocity: Vec3::ZERO,
    drag: 1.0,
    colour: Vec3::ZERO,
    ends_s: 0.0,
    along: Vec3::ZERO,
    tumbles: 0.0,
    widens: 0.0,
    hides_m: 0.0,
};

/// From -2 to 2, mostly near 0.
fn bell(dice: &mut ViewRng) -> f32 {
    (0..4).map(|_| dice.next_f32()).sum::<f32>() - 2.0
}

/// What a burst throws off the face it met, if it met one, and its light: its blast energy, never what
/// stands there or the viewer, sets that.
fn burst(
    burst: On<ShellBurst>,
    mut blaster: Blaster,
    mut dice: ResMut<ViewRng>,
    mut commands: Commands,
) {
    if let Some(face) = &burst.face {
        blaster.throw_off(&burst, face, &mut dice, &mut commands);
    }
    let look = &look().flash;
    let size = size_of(burst.blast_j);
    let at = middle(&burst, blaster.ground(burst.position.xz()));
    let glow = Bit {
        start: at,
        size: look.glow_m * size,
        colour: look.glow_cd_m2,
        ends_s: look.glow_s,
        ..STILL
    };
    let splinters = (0..look.splinters).map(|_| {
        let round = dice.range(0.0, std::f32::consts::TAU);
        let up = dice.range(-1.0, 1.0);
        let level = (1.0 - up * up).sqrt();
        Bit {
            start: at,
            size: dice.range(look.splinter_m.0, look.splinter_m.1),
            velocity: Vec3::new(level * round.cos(), up, level * round.sin())
                * dice.range(look.splinter_mps.0, look.splinter_mps.1),
            drag: dice.range(look.splinter_drag_per_s.0, look.splinter_drag_per_s.1),
            colour: look.splinter_cd_m2,
            ends_s: dice.range(look.splinter_s.0, look.splinter_s.1),
            ..STILL
        }
    });
    let bits = std::iter::once(glow).chain(splinters).collect();
    blaster.flash(at, bits, Flash::of_burst(at, size, 1.0), &mut commands);
}

fn thrown_out(
    out: On<ThrownOut>,
    mut blaster: Blaster,
    mut dice: ResMut<ViewRng>,
    mut commands: Commands,
) {
    blaster.throw_out(&out, &mut dice, &mut commands);
}

/// The middle of its flash, and where it is heard from: clear of the face it burst on and of the ground,
/// whose shown height there is `ground_m`. One in the air is where it is.
pub(crate) fn middle(burst: &ShellBurst, ground_m: f32) -> Vec3 {
    let clear_m = look().flash.height_m * size_of(burst.blast_j);
    let off = (burst.face.as_ref()).map_or(Vec3::ZERO, |face| *outward(face));
    let at = burst.position + off * clear_m;
    at.with_y(at.y.max(ground_m + clear_m))
}

/// The size of what `push_j` throws or lights.
fn size_of(push_j: f32) -> f32 {
    let look = &look().scale;
    look.size * (push_j / look.reference_j).cbrt()
}

/// The light of the flash of this name.
#[derive(Component)]
struct LightOf(u64);

/// For the warm-up: a light whose shadows, a point light's, are pipelines of their own for every mesh that
/// casts.
fn show_specimen(add: On<Add<warm_up::Rig>>, mut commands: Commands) {
    commands.spawn((
        PointLight {
            shadow_maps_enabled: true,
            ..default()
        },
        LightProfile::BattlefieldMuzzleFlash,
        Transform::IDENTITY,
        NoFrustumCulling,
        ChildOf(add.entity),
    ));
}

/// Forget what no longer shows, and let each flash's light fade with it.
fn grow_old(
    time: Res<Time<Virtual>>,
    mut blasts: ResMut<Blasts>,
    mut lights: Query<(Entity, &LightOf, &mut PointLight, &mut Transform)>,
    mut commands: Commands,
) {
    let now = time.elapsed_secs_f64();
    (blasts.live).retain(|blast| blast.age(now) < blast.stands_s());
    for (entity, of, mut light, mut stands) in &mut lights {
        let blast = blasts.live.iter().find(|blast| blast.name == of.0);
        if let Some((blast, Kind::Flash(flash))) = blast.map(|blast| (blast, &blast.kind)) {
            let (shines, at) = flash.shines(blast.age(now));
            (light.color, light.intensity) = (shines.color, shines.intensity);
            *stands = at;
        } else {
            commands.entity(entity).despawn();
        }
    }
}

/// The world's light on a white face, as the luminance it shows, cd/m²: the sky's by the six ways a face
/// can look, +X −X +Y −Y +Z −Z, and the sun's on a face turned to it.
struct Light {
    sky: [Vec3; 6],
    sun: Vec3,
    toward_sun: Vec3,
}

impl Light {
    fn of(sky: Sky) -> Self {
        let sun = sky.sun_light();
        Self {
            sky: sky.on_faces(),
            sun: sun.color.to_linear().to_vec3() * sun.illuminance / std::f32::consts::PI,
            toward_sun: sky.toward_sun(),
        }
    }

    /// The sky's on a face that looks along unit `way`: the three nearest of the six, by its squares.
    fn sky_on(&self, way: Vec3) -> Vec3 {
        (0..3)
            .map(|axis| self.sky[axis * 2 + usize::from(way[axis] < 0.0)] * way[axis] * way[axis])
            .sum()
    }
}

/// From 0 at `from` to 1 at `to`, smoothly.
fn ramp(from: f32, to: f32, at: f32) -> f32 {
    let on = ((at - from) / (to - from)).clamp(0.0, 1.0);
    on * on * (3.0 - 2.0 * on)
}

pub(super) fn plugin(app: &mut App) {
    look();
    app.init_resource::<Blasts>()
        .init_resource::<ShownFill>()
        .add_plugins((draw::plugin, limit::plugin))
        .add_observer(burst)
        .add_observer(thrown_out)
        .add_observer(gun::fired)
        .add_observer(show_specimen)
        // Before the frame's own events throw anew: what is thrown now is first drawn at its brightest.
        .add_systems(First, grow_old.after(bevy::time::TimeSystems));
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::terrain_grid::FIXTURE_EXTENT;
    use crate::view::PlayerView;
    use bevy::ecs::system::RunSystemOnce;

    /// FIXTURE DATA: a round's energy on flat ground that gives up all its soil.
    fn contact(arriving: Vec3, arriving_j: f32, blast_j: f32) -> Contact {
        Contact {
            at: Vec3::ZERO,
            normal: Vec3::Y,
            arriving,
            arriving_j,
            blast_j,
            soil: Vec3::new(0.2, 0.15, 0.1),
            lifted: 1.0,
        }
    }

    fn battlefield() -> App {
        let mut app = App::new();
        app.init_resource::<Blasts>()
            .init_resource::<ShownFill>()
            .init_resource::<Time<Virtual>>()
            .insert_resource(ViewRng::seeded(42))
            .add_observer(burst)
            .add_observer(thrown_out)
            .add_plugins(limit::plugin)
            .add_systems(Update, grow_old);
        app
    }

    /// The player looks from `eye`.
    fn view_from(app: &mut App, eye: Vec3) {
        app.world_mut()
            .spawn((PlayerView, GlobalTransform::from_translation(eye)));
    }

    fn wait(app: &mut App, s: f32) {
        let mut time = app.world_mut().resource_mut::<Time<Virtual>>();
        time.advance_by(std::time::Duration::from_secs_f32(s));
    }

    fn throw(app: &mut App, contact: Contact) {
        app.world_mut()
            .run_system_once(
                move |mut blaster: Blaster, mut dice: ResMut<ViewRng>, mut commands: Commands| {
                    blaster.throw(&contact, &mut dice, &mut commands);
                },
            )
            .unwrap();
    }

    /// The clouds, each with the clods or chips thrown beside it.
    fn clouds(app: &App) -> Vec<(&Filmed, &[Bit])> {
        let live = &app.world().resource::<Blasts>().live;
        live.iter()
            .filter_map(|blast| match &blast.kind {
                Kind::Cloud(cloud) => Some((cloud, &blast.bits[..])),
                Kind::Jets { .. } | Kind::Flash(_) => None,
            })
            .collect()
    }

    /// The pieces of all jets.
    fn jets(app: &App) -> Vec<Bit> {
        let live = &app.world().resource::<Blasts>().live;
        (live.iter())
            .filter(|blast| matches!(blast.kind, Kind::Jets { .. }))
            .flat_map(|blast| blast.bits.clone())
            .collect()
    }

    #[derive(Resource, Default)]
    struct Told(Vec<Scattered>);

    /// Keeps what is told of as torn off.
    fn listen(app: &mut App) {
        app.init_resource::<Told>().add_observer(
            |mut told: On<Scattered>, mut all: ResMut<Told>| {
                let Scattered { off, lumps } = &mut *told;
                let (off, lumps) = (*off, std::mem::take(lumps));
                all.0.push(Scattered { off, lumps });
            },
        );
    }

    /// The earth that a shell throws up as it bursts at `at` on level ground with `blast_j`, as it is told
    /// of.
    #[cfg(feature = "audio")]
    pub(crate) fn thrown_up(at: Vec3, blast_j: f32, seed: u64) -> Scattered {
        let mut app = battlefield();
        listen(&mut app);
        app.insert_resource(ViewRng::seeded(seed));
        throw(&mut app, contact(Vec3::NEG_Y * 800.0, 3.0e6, blast_j));
        let mut told = app.world_mut().resource_mut::<Told>();
        let mut thrown = told.0.pop().expect("level ground gives up its earth");
        (thrown.lumps.iter_mut()).for_each(|lump| lump.at += at);
        thrown
    }

    /// FIXTURE DATA: a shell of 1.5 MJ bursts at `height` on a face of this `feedback`.
    fn burst_on(app: &mut App, height: f32, normal: Vec3, feedback: SurfaceFeedback) {
        app.world_mut().trigger(ShellBurst {
            position: Vec3::Y * height,
            blast_j: 1.5e6,
            face: Some(BurstFace { normal, feedback }),
        });
        app.world_mut().flush();
    }

    /// Whichever way a face looks, its cloud leads away from it in a box that is not bent, and the film
    /// poured before a wall, in which smoke rises along the third axis, stands upright there. Mutants:
    /// axes laid by the sky alone, by which a ceiling's smoke fills the room above; the wall's film on a
    /// face that is nearly level, which has no way out of it to stand by.
    #[test]
    fn a_cloud_stands_off_the_face_it_came_from() {
        let mut app = battlefield();
        for degrees in (-90..=90).step_by(10) {
            let rises = (degrees as f32).to_radians();
            let normal = Vec3::new(0.6 * rises.cos(), rises.sin(), 0.8 * rises.cos());
            app.world_mut().resource_mut::<Blasts>().clear();
            let all_dust = SurfaceFeedback::throwing(255, 255, 16);
            burst_on(&mut app, 5.0, normal, all_dust);
            let all = clouds(&app);
            let [(cloud, _)] = all[..] else {
                panic!("{degrees}: {} clouds", all.len());
            };
            let bent = cloud.axes.transpose() * cloud.axes - Mat3::IDENTITY;
            assert!(
                bent.to_cols_array().iter().all(|off| off.abs() < 1e-5),
                "{degrees}: {bent}"
            );
            let away = cloud.axes.y_axis.dot(normal);
            match cloud.pour {
                Pour::Earth => assert!(away > 0.999, "{degrees}: {away}"),
                Pour::Wall => {
                    assert!(away > 0.3, "{degrees}: {away}");
                    let up = cloud.axes.z_axis.y;
                    assert!(up >= look().wall.leans_rad.cos() - 1e-5, "{degrees}: {up}");
                }
                other => panic!("{degrees}: a burst from the film {other:?}"),
            }
        }
    }

    /// A substance decides what a burst on it throws beside the shell's own soot: one without dust and
    /// chips gives the soot alone, all that is drawn on armour; one that is all dust gives its own colour,
    /// one between the two both by how much of each there is, and chips by its share, in its own
    /// colour and length. Mutants: no cloud where a face gives nothing; dust in the colour of soot; soot
    /// that dust takes the place of by its bare share.
    #[test]
    fn a_burst_on_a_face_throws_what_the_substance_states() {
        let thrown = |struck: SurfaceFeedback| {
            let mut app = battlefield();
            burst_on(&mut app, 5.0, Vec3::X, struck);
            let all = clouds(&app);
            let soil: Vec<_> = all.iter().map(|(cloud, _)| cloud.soil).collect();
            (
                soil,
                all.iter()
                    .flat_map(|(_, chips)| chips.to_vec())
                    .collect::<Vec<_>>(),
            )
        };
        let soot = look().burst.smoke_linear;
        let (own, none) = thrown(SurfaceFeedback::fixture());
        assert_eq!((own, none.len()), (vec![soot], 0));
        let (dust, all) = thrown(SurfaceFeedback::throwing(255, 255, 16));
        let shaded = |linear: [f32; 3]| Vec3::from(linear) * look().burst.lumps_shade;
        let struck = SurfaceFeedback::fixture();
        let powder = shaded(struck.powder_linear());
        assert!(dust[0].abs_diff_eq(powder, 1e-6), "{dust:?} of {powder}");
        let (mixed, few) = thrown(SurfaceFeedback::throwing(51, 85, 48));
        // Dust fills a fifth of the cloud's room, and the shell's smoke its share of what is left.
        let smoke = look().burst.smoke_share * 0.8;
        let between = (powder * 0.2 + soot * smoke) / (0.2 + smoke);
        assert!(mixed[0].abs_diff_eq(between, 1e-6), "{mixed:?}, {between}");
        let (few_are, all_are) = (few.len(), all.len());
        assert!(
            few_are > 0 && 2 * few_are < all_are,
            "{few_are} of {all_are}"
        );
        let (darkest, palest) = look().chips.shade;
        for chip in few {
            // Three times as long as wide: it reaches twice its half width past it.
            let reaches = chip.along.length() / chip.size;
            assert!((reaches - 2.0).abs() < 1e-3, "{reaches}");
            let shade = chip.colour / shaded(struck.exposed_linear());
            assert!(shade.max_element() - shade.min_element() < 1e-4, "{shade}");
            assert!((darkest..=palest).contains(&shade.x), "{shade}");
        }
    }

    /// What is thrown is as large as the cube root of what pushes it, and goes where that pushes: a
    /// burst straight off the ground, a flat inert round onward too, one that falls straight not. The
    /// look and ADR-0023 rely on it. Mutants: a fixed size; one that leaves the round's own energy or
    /// its way out.
    #[test]
    fn what_is_thrown_follows_the_energy_and_its_way() {
        let (falling, flat) = (Vec3::NEG_Y * 800.0, Vec3::new(800.0, -140.0, 0.0));
        let (_, small, _) = contact(falling, 1.0e6, 0.5e6).push();
        let (_, large, _) = contact(falling, 8.0e6, 4.0e6).push();
        assert!((large / small - 2.0).abs() < 1e-3, "{small} to {large}");
        let (burns, _, way) = contact(flat, 0.0, 1.0e6).push();
        assert_eq!((burns, way), (1.0, Vec3::Y));
        let (burns, _, way) = contact(flat, 3.0e6, 0.0).push();
        assert_eq!(burns, 0.0);
        assert!(way.x > 0.5 && way.y > 0.5, "{way}");
        let (_, _, way) = contact(falling, 3.0e6, 0.0).push();
        assert!(way.dot(Vec3::Y) > 0.999, "{way}");
    }

    /// Every clod, and every chip off a wall, comes down on the ground at the time it is told to: from then
    /// on it is drawn lying there. FIXTURE a slope of one in four. Mutants: a flight that lands on a level
    /// plane leaves clods in the air downhill and under the ground uphill; one that ends at the height it
    /// began leaves chips in the air before the wall.
    #[test]
    fn what_is_torn_off_lands_on_the_ground() {
        let half = 0.5 * FIXTURE_EXTENT.world_size_m;
        let slope = [0.0, 0.5 * half, 0.0, 0.5 * half];
        let ground = HeightGrid::new(slope.into(), 2, FIXTURE_EXTENT);
        let under = ground.height_at(0.0, 0.0);
        let mut app = battlefield();
        app.insert_resource(ground.clone());
        let mut struck = contact(Vec3::NEG_Y, 0.0, 1.5e6);
        struck.normal = Vec3::new(-0.25, 1.0, 0.0).normalize();
        struck.at.y = under;
        throw(&mut app, struck);
        let whole = SurfaceFeedback::throwing(255, 255, 16);
        burst_on(&mut app, under + 5.0, Vec3::X, whole);
        for (what, (_, bits)) in ["clods", "chips"].iter().zip(clouds(&app)) {
            assert!(bits.len() > 100, "{what}: {}", bits.len());
            for bit in bits {
                let at = bit.at(bit.ends_s);
                let off = at.y - ground.height_at(at.x, at.z);
                let after = bit.ends_s;
                assert!(off.abs() < 0.1, "{what}: {off} m off after {after} s");
                let before = bit.at(0.5 * after);
                assert!(before.y > ground.height_at(before.x, before.z), "{what}");
            }
            assert!(
                bits.is_sorted_by(|a, b| a.radius() >= b.radius()),
                "{what}: a prefix is the large ones"
            );
        }
    }

    /// What a shell's burst tears off is heard as it is drawn landing (`sfx::shell_burst`): of each lump its
    /// matter, its moment, its place, its speed and its volume. A solid shot's earth is not told of, nor a
    /// face that gives nothing. Mutants: the speed it left with; a chip's volume by its width alone; earth
    /// told of as the matter of a wall.
    #[test]
    fn what_a_burst_tears_off_is_told_as_it_lands() {
        let mut app = battlefield();
        listen(&mut app);
        throw(&mut app, contact(Vec3::NEG_Y * 800.0, 3.0e6, 0.0));
        burst_on(&mut app, 5.0, Vec3::X, SurfaceFeedback::fixture());
        assert!(app.world().resource::<Told>().0.is_empty());
        app.world_mut().resource_mut::<Blasts>().clear();
        throw(&mut app, contact(Vec3::NEG_Y * 800.0, 3.0e6, 1.5e6));
        // Fixture: chips three times as long as wide.
        let splinters = SurfaceFeedback::throwing(0, 255, 48);
        burst_on(&mut app, 5.0, Vec3::X, splinters);
        let told = &app.world().resource::<Told>().0;
        assert_eq!(
            told.iter().map(|all| all.off).collect::<Vec<_>>(),
            [None, Some(splinters)]
        );
        for (all, (_, bits)) in told.iter().zip(clouds(&app)) {
            assert!(!bits.is_empty() && all.lumps.len() == bits.len());
            for (lump, bit) in all.lumps.iter().zip(bits) {
                assert_eq!((lump.after_s, lump.at), (bit.ends_s, bit.at(bit.ends_s)));
                let just_before_s = bit.ends_s - 0.01;
                let mps = (lump.at - bit.at(just_before_s)).length() / (bit.ends_s - just_before_s);
                assert!((lump.mps / mps - 1.0).abs() < 0.05, "{} of {mps}", lump.mps);
                // As much as a round one of the radius it was torn with: its volume over that of a ball.
                let longer = all.off.map_or(1.0, |_| 3.0);
                let ball = 4.0 / 3.0 * std::f32::consts::PI * bit.size.powi(3);
                assert!((lump.m3 / (longer * ball) - 1.0).abs() < 1e-3);
            }
        }
    }

    /// WHAT LEAVES A WALL BY ITS BACK IS WHAT WAS THROWN OUT, AS FAST AND THAT WAY: its chips hold as much and
    /// leave at that speed in the mean, and its cloud goes with its volume, as thick a metre at every size and
    /// without the fire and the light of a burst. What does not fly as chips gives the cloud alone. Mutants: a
    /// burst's own speed for the chips; a cloud as large whatever left; a puff that hides as much as a large
    /// cloud; one that burns.
    #[test]
    fn what_leaves_a_wall_is_what_was_thrown_out() {
        let splinters = SurfaceFeedback::throwing(128, 255, 48);
        let thrown = |m3: f32, chips: bool, m_s: f32| {
            let mut app = battlefield();
            app.world_mut().trigger(ThrownOut {
                at: Vec3::Y * 1.5,
                velocity: Vec3::X * m_s,
                m3,
                chips,
                feedback: splinters,
            });
            app
        };
        for (m3, m_s) in [(0.01, 8.0), (0.05, 25.0)] {
            let app = thrown(m3, true, m_s);
            let (cloud, bits) = clouds(&app)[0];
            let held = |bit: &Bit| {
                let radii = bit.size.powi(2) * (bit.size + bit.along.length());
                4.0 / 3.0 * std::f32::consts::PI * radii
            };
            let all: f32 = bits.iter().map(held).sum();
            assert!(
                (all / m3 - 1.0).abs() < 0.6,
                "{all} of {m3} m3 in one throw"
            );
            let mean = bits.iter().map(|bit| bit.velocity).sum::<Vec3>() / bits.len() as f32;
            let speeds = bits.iter().map(|bit| bit.velocity.length()).sum::<f32>();
            let m_s_here = speeds / bits.len() as f32;
            assert!(
                (m_s_here / m_s - 1.0).abs() < 0.25,
                "{m_s_here} of {m_s} m/s"
            );
            assert!(mean.x > 0.5 * m_s_here, "{mean} leaves along x");
            assert_eq!(
                (cloud.fire_cd_m2, cloud.flash.gives(0.0).0),
                (0.0, Vec3::ZERO)
            );
        }
        let size = |app: &App| app.world().resource::<Blasts>().live[0].size;
        let (one, eight) = (thrown(0.01, false, 8.0), thrown(0.08, false, 8.0));
        assert!(clouds(&one)[0].1.is_empty(), "its bricks fly one by one");
        assert!((size(&eight) / size(&one) - 2.0).abs() < 1e-3);
        let a_metre = |app: &App| clouds(app)[0].0.thick / size(app);
        assert!((a_metre(&eight) / a_metre(&one) - 1.0).abs() < 1e-3);
    }

    /// A shell that lands on crushed rubble bursts on the ground under it, for rounds pass through, and is
    /// seen all the same: its light stands clear of the rubble, whose shadow would else put it out, and
    /// no clod starts inside. Mutant: the terrain's height for the shown ground's.
    #[test]
    fn a_burst_under_rubble_is_seen_over_it() {
        let rubble = crate::fill::Surface::specimen();
        let xz = Vec2::splat(0.02);
        let (over, _) = rubble.facet(xz).expect("the specimen's one cell stands");
        let mut app = battlefield();
        app.insert_resource(HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT))
            .insert_resource(ShownFill(rubble));
        app.world_mut().trigger(ShellBurst {
            position: xz.extend(0.0).xzy(),
            blast_j: 1.0e6,
            face: None,
        });
        let flash = &app.world().resource::<Blasts>().live[0];
        let clear = look().flash.height_m * flash.size;
        assert!((flash.at.y - over - clear).abs() < 1e-3, "{}", flash.at.y);
        throw(&mut app, contact(Vec3::NEG_Y, 0.0, 1.0e6));
        let rubble = &app.world().resource::<ShownFill>().0;
        for bit in clouds(&app)[0].1 {
            let over = rubble.facet(bit.start.xz()).map_or(0.0, |(top, _)| top);
            assert!(bit.start.y >= over, "{} under {over}", bit.start.y);
        }
    }

    /// The ground's own share sets how many clods fly. Mutant: a count that leaves `lifted` out.
    #[test]
    fn a_ground_gives_up_clods_by_its_share() {
        let count = |lifted: f32| {
            let mut app = battlefield();
            let struck = contact(Vec3::NEG_Y, 0.0, 1.5e6);
            throw(&mut app, Contact { lifted, ..struck });
            clouds(&app)[0].1.len()
        };
        let (few, all) = (count(0.25), count(1.0));
        assert!(few > 0 && 3 * few < all, "{few} of {all}");
    }

    /// All lumps of a throw together hold what the blast dug out, which goes with its energy. The data
    /// states that volume, measured, and no width. Mutants: a largest lump by a sum that leaves the smallest
    /// or the count out; one that grows with the energy itself; a long chip as large to look at as a round one.
    #[test]
    fn the_lumps_hold_what_was_dug_out() {
        let mut dice = ViewRng::seeded(42);
        for (name, look, longer) in [("clods", &look().clods, 1.0), ("chips", &look().chips, 3.0)] {
            for size in [1.0, 2.0_f32] {
                let torn = Torn {
                    at: Vec3::ZERO,
                    normal: Vec3::Y,
                    way: Vec3::Y,
                    size,
                    faster: 1.0,
                    share: 1.0,
                    colour: Vec3::ONE,
                };
                // FIXTURE DATA: this many throws bring the mean within a few hundredths.
                let throws = 40;
                let held: f32 = (0..throws)
                    .flat_map(|_| torn.lumps(look, longer, &|_| 0.0, &mut dice))
                    .map(|lump| lump.size.powi(2) * (lump.size + lump.along.length()))
                    .map(|radii| 4.0 / 3.0 * std::f32::consts::PI * radii)
                    .sum();
                let share = held / throws as f32 / (look.holds_m3 * size.powi(3));
                assert!((share - 1.0).abs() < 0.1, "{name} of {size}: {share}");
            }
        }
    }

    /// Jets are what a filler drives out of loose ground, whichever way the round came, and none comes
    /// farther than the air lets it. Mutants: jets off a solid shot, or off a wall; jets that lean with the
    /// round's flight; a piece that flies the whole way of its jet's end.
    #[test]
    fn a_filler_drives_jets_out_of_the_ground_alone() {
        let of_ground = |arriving: Vec3, blast_j: f32| {
            let mut app = battlefield();
            throw(&mut app, contact(arriving, 3.0e6, blast_j));
            jets(&app)
        };
        let mut before_a_wall = battlefield();
        let all_dust = SurfaceFeedback::throwing(255, 255, 16);
        burst_on(&mut before_a_wall, 5.0, Vec3::X, all_dust);
        assert!(of_ground(Vec3::NEG_Y, 0.0).is_empty() && jets(&before_a_wall).is_empty());
        let (steep, flat) = (Vec3::NEG_Y, Vec3::new(1.0, -0.1, 0.0).normalize());
        let ways = |arriving: Vec3| -> Vec<Vec3> {
            let jets = of_ground(arriving, 1.5e6);
            jets.iter().map(|piece| piece.velocity).collect()
        };
        assert_eq!(ways(flat), ways(steep));
        let (look, jets) = (&look().jets, of_ground(flat, 1.5e6));
        assert_eq!(jets.len() as u32, look.count * JET_PIECES);
        let size = size_of(1.5e6);
        for (i, piece) in jets.iter().enumerate() {
            let on = (i as u32 % JET_PIECES) as f32 + 0.5;
            let went = piece.velocity.length() / piece.drag;
            let whole = went * JET_PIECES as f32 / on;
            assert!(whole <= look.reach_m.1 * size * 1.001, "{whole}");
            let ends_s = look.fades_s.1 * size.sqrt();
            let falls = 0.5 * gravity_mps2() * ends_s.powi(2);
            let gone = piece.at(ends_s).length();
            assert!(gone <= went + falls, "{gone} of {went}");
        }
    }

    /// A burst flashes by its own energy, lights once, and leaves nothing: neither the light nor the
    /// blast outlives its time. Mutants: a light of a fixed strength; one that is never put out, which
    /// a battle would pile up.
    #[test]
    fn a_burst_lights_by_its_energy_and_goes_out() {
        let lights = |app: &mut App| -> Vec<f32> {
            let world = app.world_mut();
            (world.query::<&PointLight>().iter(world))
                .map(|light| light.intensity)
                .collect()
        };
        let mut app = battlefield();
        let mut seen = Vec::new();
        for blast_j in [1.0e6, 8.0e6] {
            app.world_mut().trigger(ShellBurst {
                position: Vec3::ZERO,
                blast_j,
                face: None,
            });
            app.world_mut().flush();
            seen.push(lights(&mut app).into_iter().fold(0.0, f32::max));
        }
        assert!((seen[1] / seen[0] - 4.0).abs() < 1e-2, "{seen:?}");
        let ends_s = look().burst_light.ends_s * size_of(8.0e6).sqrt();
        wait(&mut app, ends_s * 1.01);
        app.update();
        assert!(lights(&mut app).is_empty());
        assert_eq!(app.world().resource::<Blasts>().count(), 0);
    }

    /// However many shells burst, only so many clouds stand: those that will fill most of the player's view.
    /// Jets and flashes take none's place. The time of a picture relies on it. Mutants: a bound over all that
    /// is thrown; the oldest or the most faded goes; one far off counts as much as one close by.
    #[test]
    fn the_clouds_that_fill_most_of_the_view_stand() {
        let mut app = battlefield();
        view_from(&mut app, Vec3::Y);
        let far = |nth: usize| 100.0 + 10.0 * nth as f32;
        let bursts = |app: &mut App, away_m: f32| {
            let at = Vec3::X * away_m;
            throw(
                app,
                Contact {
                    at,
                    ..contact(Vec3::NEG_Y, 0.0, 1.5e6)
                },
            );
        };
        let stand = |app: &App| -> Vec<f32> {
            let live = &app.world().resource::<Blasts>().live;
            (live
                .iter()
                .filter(|blast| matches!(blast.kind, Kind::Cloud(_))))
            .map(|blast| blast.at.x)
            .collect()
        };
        for nth in 0..limit::MOST_CLOUDS + 3 {
            bursts(&mut app, far(nth));
        }
        app.update();
        let nearest: Vec<_> = (0..limit::MOST_CLOUDS).map(far).collect();
        assert_eq!(stand(&app), nearest);
        let jets = app.world().resource::<Blasts>().count() - limit::MOST_CLOUDS;
        assert_eq!(jets, limit::MOST_CLOUDS + 3);

        // One close by takes the farthest one's place at once, and keeps its own when it is the oldest.
        let close = 20.0;
        bursts(&mut app, close);
        app.update();
        let last = limit::MOST_CLOUDS - 1;
        assert!(stand(&app).contains(&close) && !stand(&app).contains(&far(last)));
        wait(&mut app, 1.0);
        for nth in 0..limit::MOST_CLOUDS {
            bursts(&mut app, far(nth) + 1.0);
        }
        app.update();
        assert_eq!(stand(&app).len(), limit::MOST_CLOUDS);
        assert!(stand(&app).contains(&close));
    }

    /// However many flashes light the field, only so many cast shadows, those by the player: each costs as
    /// much as a picture of all round it. One too small to light more than its own tank casts none, however
    /// near. Mutants: no bound; the first to come keep them; a small one takes one.
    #[test]
    fn the_nearest_flashes_cast_shadows() {
        let mut app = battlefield();
        view_from(&mut app, Vec3::Y);
        let flash = |app: &mut App, away_m: f32, blast_j: f32| {
            app.world_mut().trigger(ShellBurst {
                position: Vec3::X * away_m,
                blast_j,
                face: None,
            });
        };
        flash(&mut app, 2.0, 1.0e3);
        for away_m in [300.0, 40.0, 200.0, 20.0, 100.0, 60.0] {
            flash(&mut app, away_m, 1.5e6);
        }
        app.update();
        let world = app.world_mut();
        let mut lights = world.query::<(&PointLight, &Transform)>();
        let mut cast: Vec<_> = (lights.iter(world))
            .filter(|(light, _)| light.shadow_maps_enabled)
            .map(|(_, stands)| stands.translation.x.round())
            .collect();
        cast.sort_by(f32::total_cmp);
        assert_eq!(cast, [20.0, 40.0, 60.0, 100.0][..limit::MOST_SHADOWS]);
    }
}
