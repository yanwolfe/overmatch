//! The game's visual effects: what a blast throws, and the flash of a burst. View only (ADR-0014).
//!
//! A blast is thrown once, by [`Blaster::throw`] or by a [`ShellBurst`], and never written again: all
//! that is drawn of it follows from its age ([`draw`]). `assets/vfx/blast.ron` states one of size 1; its
//! size is the cube root of its energy over the reference. A length grows with the size, a time and a
//! speed with its root, light with its square, and nothing with the viewer's distance (ADR-0023). Only
//! the splinters of a flash and the life of its glow are the same at every size.
//!
//! What pushes the earth: the filler along the ground's normal, the round's own energy along the normal
//! and, by the cosine of its angle to the ground, onward. So a flat solid shot throws its earth forward.

use std::collections::VecDeque;
use std::sync::LazyLock;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use crate::ballistics::ShellBurst;
use crate::fill::{ShownFill, ShownGround};
use crate::terrain_grid::HeightGrid;

use super::ViewRng;
use look::look;

mod draw;
mod film;
mod look;

/// Resolution: this many clouds stand at once, the oldest going first: a bound on what one picture costs.
const MOST_CLOUDS: usize = 16;
/// Resolution: how far toward the sun a hill is looked for that hides it, m: a farther one would have to
/// stand 900 m over the blast at the sun's 17°.
const HILLS_M: f32 = 3000.0;
/// Resolution: how long a clod's flight is followed for its landing, s.
const LONGEST_FLIGHT_S: f32 = 9.0;

/// Every blast that still shows, the oldest first.
#[derive(Resource, Default)]
pub(super) struct Blasts {
    live: VecDeque<Blast>,
    thrown: u64,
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
    Earth(Earth),
    Flash,
}

/// The cloud over a contact with the ground.
struct Earth {
    /// Its box's axes: two in the ground, one way or the other round, and the way it is thrown.
    axes: Mat3,
    /// The share of its push that burns.
    burns: f32,
    /// The colour of the soil it lifts, linear, and how much of that the ground gives up, 0..1.
    soil: Vec3,
    lifted: f32,
    /// How much of the sun reaches it past the hills.
    sunlit: f32,
}

/// One clod of earth or one glowing thing, as `blast_bits.wesl` reads it.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Bit {
    start: Vec3,
    /// Half its width, m.
    size: f32,
    velocity: Vec3,
    /// What the air takes of its speed, per second.
    drag: f32,
    /// A clod's share of the soil's colour; what a glowing bit sends the eye, cd/m².
    colour: Vec3,
    /// When a clod lands or a glowing bit has burnt out, s.
    ends_s: f32,
}

impl Bit {
    /// Where it is, `age` seconds after it was thrown: the air slows it in proportion to its speed. The
    /// shader's `flight` is the same law.
    fn at(&self, age: f32) -> Vec3 {
        let falls = Vec3::Y * (gravity_mps2() / self.drag);
        let gone = (1.0 - (-self.drag * age).exp()) / self.drag;
        self.start + (self.velocity + falls) * gone - falls * age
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
    /// The ground's own colour and the share of a blast's earth that it gives up, 0..1.
    pub(super) soil_srgb: [f32; 3],
    pub(super) damp_albedo: f32,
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
    /// The height of the ground as it is shown at `at`; `flat` in a world that is one slab. A round
    /// passes through crushed rubble and bursts under it (`crate::fill`); what it throws and lights
    /// starts on it.
    fn ground(&self, at: Vec2, flat: f32) -> f32 {
        self.ground.as_ref().map_or(flat, |terrain| {
            let rubble = &self.rubble.0;
            ShownGround { terrain, rubble }.height_at(at)
        })
    }

    pub(super) fn throw(&mut self, contact: &Contact, dice: &mut ViewRng) {
        let (burns, size, way) = contact.push();
        let ground = |xz: Vec2| self.ground(xz, contact.at.y);
        let mut bits = clods(contact, size, way, &ground, dice);
        bits.sort_by(|a, b| b.size.total_cmp(&a.size));
        // One film serves every cloud: turned and mirrored, no two look alike.
        let turned = Quat::from_rotation_arc(Vec3::Y, contact.normal)
            * Quat::from_rotation_y(dice.range(0.0, std::f32::consts::TAU));
        let mirrored = if dice.next_f32() < 0.5 { -1.0 } else { 1.0 };
        // Resolution: three heights of a cloud, against hills that hide the sun from it.
        let lit = |height: f32| {
            let from = contact.at + Vec3::Y * height * size;
            let toward = light().toward_sun;
            (self.ground.as_ref()).is_none_or(|grid| grid.cast_ray(from, toward, HILLS_M).is_none())
        };
        let sunlit = [1.0, 4.0, 8.0]
            .iter()
            .filter(|height| lit(**height))
            .count() as f32
            / 3.0;
        let soil = Color::srgb_from_array(contact.soil_srgb).to_linear();
        let kind = Kind::Earth(Earth {
            axes: Mat3::from_cols(turned * Vec3::X * mirrored, way, turned * Vec3::Z),
            burns,
            soil: soil.to_vec3() * contact.damp_albedo * look().earth.lumps_shade,
            lifted: contact.lifted,
            sunlit,
        });
        self.blasts.add(&self.time, contact.at, size, bits, kind);
    }
}

impl Blasts {
    fn add(
        &mut self,
        time: &Time<Virtual>,
        at: Vec3,
        size: f32,
        bits: Vec<Bit>,
        kind: Kind,
    ) -> u64 {
        if matches!(kind, Kind::Earth(_)) {
            let mut standing = (self.live.iter().enumerate())
                .filter(|(_, blast)| matches!(blast.kind, Kind::Earth(_)));
            if let Some((oldest, _)) = standing.nth_back(MOST_CLOUDS - 1) {
                self.live.remove(oldest);
            }
        }
        self.thrown += 1;
        self.live.push_back(Blast {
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

    /// FIXTURE DATA: a flash that throws nothing.
    #[cfg(test)]
    pub(super) fn with_one() -> Self {
        let mut one = Self::default();
        one.add(&default(), Vec3::ZERO, 1.0, Vec::new(), Kind::Flash);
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

    /// How long it shows, s.
    fn stands_s(&self) -> f32 {
        let stands_s = match self.kind {
            Kind::Earth(_) => look().earth.stands_s,
            Kind::Flash => look().flash.ends_s,
        };
        stands_s * self.size.sqrt()
    }
}

/// The lumps big enough to see one by one: they leave in fingers, each a string of all sizes.
fn clods(
    contact: &Contact,
    size: f32,
    way: Vec3,
    ground: &impl Fn(Vec2) -> f32,
    dice: &mut ViewRng,
) -> Vec<Bit> {
    let look = &look().clods;
    let faster = size.sqrt();
    // What was thrown straight up goes the way the push went.
    let leaning = way / way.dot(contact.normal) - contact.normal;
    let ground_up = Quat::from_rotation_arc(Vec3::Y, contact.normal);
    let mut bits = Vec::new();
    for _ in 0..(look.fingers as f32 * contact.lifted).round() as u32 {
        let round = dice.range(0.0, std::f32::consts::TAU);
        let (flattest, steepest) = look.rises_between_rad;
        let rises = (look.rises_rad.0 + bell(dice) * look.rises_rad.1).clamp(flattest, steepest);
        let speed = dice.range(look.speed_mps.0, look.speed_mps.1) * faster;
        for _ in 0..dice.range(look.in_finger.0, look.in_finger.1) as u32 {
            let round = round + bell(dice) * look.spread_rad.0;
            let rises = (rises + bell(dice) * look.spread_rad.1).min(steepest);
            let speed = speed * dice.range(look.slower.0, look.slower.1);
            let (smallest, largest) = look.radius_m;
            let radius =
                (smallest + (largest - smallest) * dice.next_f32().powf(look.rarer)) * size;
            let leaves = ground_up
                * Vec3::new(
                    rises.cos() * round.cos(),
                    rises.sin(),
                    rises.cos() * round.sin(),
                );
            let pushed = (leaves + leaning * leaves.dot(contact.normal)).normalize();
            let mut start = contact.at
                + Vec3::new(dice.range(-1.0, 1.0), 0.0, dice.range(-1.0, 1.0)) * look.foot_m * size;
            start.y = ground(start.xz());
            let mut bit = Bit {
                start,
                size: radius,
                velocity: pushed * speed,
                drag: look.drag_per_s.0 + look.drag_per_s.1 / radius,
                colour: Vec3::splat(dice.range(look.shade.0, look.shade.1)),
                ends_s: 0.0,
            };
            bit.ends_s = bit.lands(ground);
            bits.push(bit);
        }
    }
    bits
}

/// From -2 to 2, mostly near 0.
fn bell(dice: &mut ViewRng) -> f32 {
    (0..4).map(|_| dice.next_f32()).sum::<f32>() - 2.0
}

/// The light of a burst: its blast energy, never what stands there or the viewer, sets it.
fn flash(
    burst: On<ShellBurst>,
    mut blaster: Blaster,
    mut dice: ResMut<ViewRng>,
    mut commands: Commands,
) {
    let look = &look().flash;
    let size = size_of(burst.blast_j);
    // Its middle stands clear of the ground it burst on; one in the air or on a wall is where it is.
    let ground = blaster.ground(burst.position.xz(), burst.position.y);
    let least = ground + look.height_m * size;
    let at = burst.position.with_y(burst.position.y.max(least));
    let glow = Bit {
        start: at,
        size: look.glow_m * size,
        velocity: Vec3::ZERO,
        drag: 1.0,
        colour: look.glow_cd_m2,
        ends_s: look.glow_s,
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
        }
    });
    let bits = std::iter::once(glow).chain(splinters).collect();
    let name = (blaster.blasts).add(&blaster.time, at, size, bits, Kind::Flash);
    commands.spawn((
        LightOf(name),
        PointLight {
            range: look.range_m * size,
            radius: look.radius_m * size,
            shadow_maps_enabled: true,
            ..shining(size, 0.0)
        },
        crate::render_policy::LightProfile::BattlefieldMuzzleFlash,
        Transform::from_translation(at),
    ));
}

/// The size of what `push_j` throws or lights.
fn size_of(push_j: f32) -> f32 {
    let look = &look().scale;
    look.size * (push_j / look.reference_j).cbrt()
}

/// What a flash of `size` gives `age` seconds in, candela: an instant of white, then the gas that burns.
fn flash_cd(size: f32, age: f32) -> Vec3 {
    let (look, t) = (&look().flash, age / size.sqrt());
    let peak = look.peak_cd * (-t / look.fades_s).exp();
    size * size * (peak + look.embers_cd * (-t / look.embers_fade_s).exp())
}

/// The same as a light.
fn shining(size: f32, age: f32) -> PointLight {
    let cd = flash_cd(size, age);
    let most = cd.max_element();
    PointLight {
        color: Color::LinearRgba(LinearRgba::from_vec3(cd / most)),
        intensity: most * 4.0 * std::f32::consts::PI,
        ..default()
    }
}

/// The light of the flash of this name.
#[derive(Component)]
struct LightOf(u64);

/// Forget what no longer shows, and let each flash's light fade with it.
fn grow_old(
    time: Res<Time<Virtual>>,
    mut blasts: ResMut<Blasts>,
    mut lights: Query<(Entity, &LightOf, &mut PointLight)>,
    mut commands: Commands,
) {
    let now = time.elapsed_secs_f64();
    (blasts.live).retain(|blast| blast.age(now) < blast.stands_s());
    for (entity, of, mut light) in &mut lights {
        match blasts.live.iter().find(|blast| blast.name == of.0) {
            Some(blast) => {
                let PointLight {
                    color, intensity, ..
                } = shining(blast.size, blast.age(now));
                (light.color, light.intensity) = (color, intensity);
            }
            None => commands.entity(entity).despawn(),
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

/// The map's sky does not change, so this is worked out once, while the pictures load.
fn light() -> &'static Light {
    static LIGHT: LazyLock<Light> = LazyLock::new(|| {
        let sun = crate::sky::sun_light();
        Light {
            sky: crate::sky::sky_on_faces(),
            sun: sun.color.to_linear().to_vec3() * sun.illuminance / std::f32::consts::PI,
            toward_sun: crate::sky::toward_sun(),
        }
    });
    &LIGHT
}

impl Light {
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
        .add_plugins(draw::plugin)
        .add_observer(flash)
        // Before the frame's own events throw anew: what is thrown now is first drawn at its brightest.
        .add_systems(First, grow_old.after(bevy::time::TimeSystems))
        .add_systems(Startup, || _ = light());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_grid::FIXTURE_EXTENT;
    use bevy::ecs::system::RunSystemOnce;

    /// FIXTURE DATA: a round's energy on flat ground that gives up all its soil.
    fn contact(arriving: Vec3, arriving_j: f32, blast_j: f32) -> Contact {
        Contact {
            at: Vec3::ZERO,
            normal: Vec3::Y,
            arriving,
            arriving_j,
            blast_j,
            soil_srgb: [0.4, 0.3, 0.2],
            damp_albedo: 0.5,
            lifted: 1.0,
        }
    }

    fn battlefield() -> App {
        let mut app = App::new();
        app.init_resource::<Blasts>()
            .init_resource::<ShownFill>()
            .init_resource::<Time<Virtual>>()
            .insert_resource(ViewRng::seeded(42))
            .add_observer(flash)
            .add_systems(Update, grow_old);
        app
    }

    fn throw(app: &mut App, contact: Contact) {
        app.world_mut()
            .run_system_once(move |mut blaster: Blaster, mut dice: ResMut<ViewRng>| {
                blaster.throw(&contact, &mut dice);
            })
            .unwrap();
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

    /// Every clod comes down on the ground, at the time it is told to: from then on it is drawn lying
    /// there. FIXTURE a slope of one in four. Mutant: a flight in the shader's place that lands on a
    /// level plane leaves clods in the air downhill and under the ground uphill.
    #[test]
    fn every_clod_lands_on_the_ground() {
        let half = 0.5 * FIXTURE_EXTENT.world_size_m;
        let slope = [0.0, 0.5 * half, 0.0, 0.5 * half];
        let grid = HeightGrid::new(slope.into(), 2, FIXTURE_EXTENT);
        let (ground, normal) = (grid.clone(), Vec3::new(-0.25, 1.0, 0.0).normalize());
        let mut app = battlefield();
        app.insert_resource(grid);
        let mut struck = contact(Vec3::NEG_Y, 0.0, 1.5e6);
        struck.normal = normal;
        struck.at.y = ground.height_at(0.0, 0.0);
        throw(&mut app, struck);
        let blasts = app.world().resource::<Blasts>();
        let bits = &blasts.live[0].bits;
        assert!(bits.len() > 100, "{}", bits.len());
        for bit in bits.iter() {
            let at = bit.at(bit.ends_s);
            let off = at.y - ground.height_at(at.x, at.z);
            assert!(off.abs() < 0.1, "{off} m off after {} s", bit.ends_s);
            let before = bit.at(0.5 * bit.ends_s);
            assert!(before.y > ground.height_at(before.x, before.z));
        }
        assert!(
            bits.is_sorted_by(|a, b| a.size >= b.size),
            "a prefix is the large ones"
        );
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
        });
        let flash = &app.world().resource::<Blasts>().live[0];
        let clear = look().flash.height_m * flash.size;
        assert!((flash.at.y - over - clear).abs() < 1e-3, "{}", flash.at.y);
        throw(&mut app, contact(Vec3::NEG_Y, 0.0, 1.0e6));
        let rubble = &app.world().resource::<ShownFill>().0;
        let blasts = app.world().resource::<Blasts>();
        for bit in &blasts.live[1].bits {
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
            app.world().resource::<Blasts>().live[0].bits.len()
        };
        let (few, all) = (count(0.25), count(1.0));
        assert!(few > 0 && 3 * few < all, "{few} of {all}");
    }

    /// What flies out of a ground is as dark as that ground is damp. Mutant: soil as pale as its dust.
    #[test]
    fn a_damp_ground_throws_darker_soil() {
        let soil = |damp_albedo: f32| {
            let mut app = battlefield();
            let struck = contact(Vec3::NEG_Y, 0.0, 1.5e6);
            let damp = Contact {
                damp_albedo,
                ..struck
            };
            throw(&mut app, damp);
            match &app.world().resource::<Blasts>().live[0].kind {
                Kind::Earth(earth) => earth.soil,
                Kind::Flash => panic!("a strike on the ground throws earth"),
            }
        };
        let (damp, dry) = (soil(0.5), soil(1.0));
        assert!(
            (damp / dry - 0.5).abs().max_element() < 1.0e-5,
            "{damp} of {dry}"
        );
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
            });
            app.world_mut().flush();
            seen.push(lights(&mut app).into_iter().fold(0.0, f32::max));
        }
        assert!((seen[1] / seen[0] - 4.0).abs() < 1e-2, "{seen:?}");
        let ends_s = look().flash.ends_s * size_of(8.0e6).sqrt();
        let later = std::time::Duration::from_secs_f32(ends_s * 1.01);
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .advance_by(later);
        app.update();
        assert!(lights(&mut app).is_empty());
        assert_eq!(app.world().resource::<Blasts>().count(), 0);
    }

    /// A storm of shells keeps to the bound: each new cloud takes the place of the oldest, and a flash
    /// takes none. Mutant: a bound over both, by which a shell's own flash clears away a standing cloud.
    #[test]
    fn the_oldest_cloud_makes_room_and_a_flash_takes_none() {
        let mut app = battlefield();
        let all = MOST_CLOUDS + 3;
        for _ in 0..all {
            throw(&mut app, contact(Vec3::NEG_Y, 0.0, 1.5e6));
            app.world_mut().trigger(ShellBurst {
                position: Vec3::ZERO,
                blast_j: 1.5e6,
            });
        }
        let blasts = app.world().resource::<Blasts>();
        let clouds: Vec<_> = (blasts.live.iter())
            .filter(|blast| matches!(blast.kind, Kind::Earth(_)))
            .map(|blast| blast.name)
            .collect();
        // Each shell threw its cloud, then its flash.
        let newest: Vec<_> = (3..all).map(|shell| 2 * shell as u64 + 1).collect();
        assert_eq!(clouds, newest);
        assert_eq!(blasts.count(), MOST_CLOUDS + all);
    }
}
