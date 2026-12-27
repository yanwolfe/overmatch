//! What a shot sounds like. One law makes every gun's sound of pieces, from its bore, its speed and
//! its blast; the numbers are the mix's. The player's own gun is around them, with the hull, the
//! run-out, the breech and the case; another's stands at its muzzle, and is heard once its sound has
//! come the way.
//!
//! An automatic gun is silent: its bursts are not recorded yet.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_seedling::prelude::{
    AudioSample, PlaybackSettings, SamplePlayer, SpatialListener3D, Volume, sample_effects,
};

use super::clips::{Clips, Takes};
use super::ear::{Struck, peak_db};
use super::graph::{Layer, around, dulled, placed};
use super::mix::{GunMix, Piece, mix};
use crate::ballistics::{FireShell, Projectile, STALE_FIRE_TICKS, ShotSource};
use crate::kind::Kind;
use crate::sight::SightMode;
use crate::sim_tick::SIM_STEP;
use crate::spec::{FireMechanism, RecoilSpec};
use crate::tank::{Controlled, Muzzle, TankRoot, Weapon, WeaponIndex, controlled_one};
use crate::vfx::ViewRng;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_shot).add_systems(Update, pass_by);
}

/// One recording to play, `after_s` from now.
struct Voice {
    layer: Layer,
    clip: Handle<AudioSample>,
    /// Amplitude, and playback speed.
    level: f32,
    speed: f32,
    after_s: f32,
}

impl Voice {
    fn player(&self) -> impl Bundle {
        (
            self.layer,
            SamplePlayer::new(self.clip.clone())
                .with_volume(Volume::Decibels(20.0 * self.level.log10())),
            PlaybackSettings::default().with_speed(self.speed.into()),
        )
    }

    /// Around the player, wherever the camera is.
    fn play(&self, commands: &mut Commands) {
        let sound = (self.player(), sample_effects![around()]);
        if self.after_s > 0.0 {
            commands.delayed().secs(self.after_s).spawn(sound);
        } else {
            commands.spawn(sound);
        }
    }
}

/// Where the player hears from, and what they sit in.
#[derive(SystemParam)]
struct Player<'w, 's> {
    ears: Query<'w, 's, &'static GlobalTransform, With<SpatialListener3D>>,
    tank: Query<'w, 's, (Entity, &'static Kind, &'static GlobalTransform), With<Controlled>>,
    view: Res<'w, SightMode>,
}

impl Player<'_, '_> {
    fn ears(&self) -> Vec3 {
        (self.ears.single())
            .expect("the player's camera wears the one pair of ears")
            .translation()
    }

    fn fired(&self, source: Option<&ShotSource>) -> bool {
        source.is_some_and(|source| self.tank.contains(source.tank))
    }

    /// What a peak that arrives at their ears has lost to the steel around them.
    fn hull_db(&self) -> f32 {
        match (*self.view, controlled_one(self.tank.single())) {
            (SightMode::Gunner, Some((_, kind, _))) => kind.sheet().hull_keeps_out_db.0,
            _ => 0.0,
        }
    }
}

/// The takes, and the chance in each.
#[derive(SystemParam)]
struct Hands<'w> {
    clips: ResMut<'w, Clips>,
    rng: ResMut<'w, ViewRng>,
}

impl Hands<'_> {
    fn voice(
        &mut self,
        layer: Layer,
        takes: fn(&mut Clips) -> &mut Takes,
        piece: Piece,
        size: f32,
    ) -> Voice {
        Voice {
            layer,
            clip: takes(&mut self.clips).next(&mut self.rng),
            level: piece.level(size),
            speed: piece.speed(size, self.rng.range(-1.0, 1.0)),
            after_s: 0.0,
        }
    }
}

/// What the law of every gun reads off one shot.
struct Gun {
    /// The cube root of the blast, against the mix's gun of size 1: a blast's pressure and its
    /// length both go by it.
    size: f32,
    bore: f32,
    speed: f32,
    brake: bool,
}

impl Gun {
    fn of(fire: &FireShell, law: &GunMix) -> Self {
        Self {
            size: (fire.blast.energy_j / law.blast_j.0).cbrt(),
            bore: fire.caliber / law.bore_m.0,
            speed: fire.speed / law.speed_mps.0,
            brake: fire.blast.brake,
        }
    }

    /// What anyone hears of it.
    fn report(&self, law: &GunMix, hands: &mut Hands) -> Vec<Voice> {
        let mut edge = hands.voice(Layer::Edge, |clips| &mut clips.crack, law.edge.0, self.bore);
        edge.level *= self.speed.powf(law.edge_sharpens.0);
        let mut voices = vec![edge];
        if self.brake {
            let slap = law.slap.0;
            voices.push(hands.voice(Layer::Edge, |clips| &mut clips.slap, slap, self.size));
        }
        let (small, middle, big) = law.shot_sizes.0;
        let [of_small, of_middle, of_big] = shares(self.size, [small, middle, big]);
        let bodies: [(f32, f32, fn(&mut Clips) -> &mut Takes); 3] = [
            (of_small, small, |clips| &mut clips.shot_small),
            (of_middle, middle, |clips| &mut clips.shot_middle),
            (of_big, big, |clips| &mut clips.shot_big),
        ];
        for (share, recorded, takes) in bodies {
            // Resolution: a share this small is 17 dB under the other recording, and costs a voice.
            if share <= 0.02 {
                continue;
            }
            let mut body = hands.voice(Layer::Shot, takes, law.shot.0, self.size);
            // Two recordings that share nothing add up as their powers do.
            body.level *= share.sqrt();
            // Each is already as deep as its own size.
            body.speed *= law.shot.0.speed(recorded, 0.0).recip();
            voices.push(body);
        }
        voices.push(hands.voice(Layer::Land, |clips| &mut clips.land, law.land.0, self.size));
        voices
    }

    /// What only its own crew hear, of a gun that is back in battery after `back_s`: its
    /// semi-automatic breech is thrown open there, and the case out of it.
    fn at_the_breech(&self, back_s: f32, law: &GunMix, hands: &mut Hands) -> [Voice; 3] {
        let mut runs = hands.voice(
            Layer::RunOut,
            |clips| &mut clips.run_out,
            law.run_out.0,
            self.size,
        );
        runs.speed *= law.run_out_lasts_s.0 / back_s;
        let mut opens = hands.voice(
            Layer::Breech,
            |clips| &mut clips.breech_open,
            law.breech.0,
            self.size,
        );
        opens.after_s = back_s;
        let mut lands = hands.voice(Layer::Case, |clips| &mut clips.case, law.case.0, self.bore);
        lands.after_s = back_s + law.case_lands_after_s.0;
        [runs, opens, lands]
    }
}

/// How much each recording has in a gun of `size`: the two whose own `sizes` it lies between share
/// it, by the ratio of sizes, and past either end the last one has it whole.
fn shares(size: f32, [small, middle, big]: [f32; 3]) -> [f32; 3] {
    let up = |from: f32, to: f32| ((size / from).ln() / (to / from).ln()).clamp(0.0, 1.0);
    let (over_small, over_middle) = (up(small, middle), up(middle, big));
    [
        1.0 - over_small,
        over_small * (1.0 - over_middle),
        over_middle,
    ]
}

fn on_shot(
    fire: On<FireShell>,
    player: Player,
    weapons: Query<(&Weapon, &WeaponIndex, &TankRoot), With<Muzzle>>,
    mut hands: Hands,
    mut commands: Commands,
) {
    if fire.mechanism == FireMechanism::Automatic {
        return;
    }
    let law = &mix().gun;
    let gun = Gun::of(&fire, law);
    if let Some(source) = fire.shooter.filter(|source| player.fired(Some(source))) {
        for voice in gun.report(law, &mut hands) {
            voice.play(&mut commands);
        }
        (hands.voice(Layer::Hull, |clips| &mut clips.hull, law.hull.0, gun.size))
            .play(&mut commands);
        let (weapon, ..) = (weapons.iter())
            .find(|(_, slot, tank)| slot.0 == source.weapon && tank.0 == source.tank)
            .expect("the player's own tank holds the weapon it fired");
        if let Some(back_s) = (weapon.recoil.as_ref()).and_then(RecoilSpec::back_after_s) {
            for voice in gun.at_the_breech(back_s, law, &mut hands) {
                voice.play(&mut commands);
            }
        }
        let (_, _, hull) = (player.tank.get(source.tank)).expect("it fired this shot");
        // The crew sit about the middle of their tank.
        let distance_m = fire.origin.distance(hull.translation());
        commands.trigger(Struck {
            db: peak_db(gun.size, fire.blast, distance_m, player.hull_db()),
        });
        return;
    }

    // Its sound went past long ago: played now, it would be a second gun.
    if fire.catch_up_ticks > STALE_FIRE_TICKS {
        return;
    }
    let distance_m = fire.origin.distance(player.ears());
    let told_after_s = fire.catch_up_ticks as f32 * SIM_STEP.dt();
    let arrives_s = (distance_m / law.sound_speed_mps.0 - told_after_s).max(0.0);
    let mut later = commands.delayed();
    let mut arriving = later.secs(arrives_s);
    for voice in gun.report(law, &mut hands) {
        arriving.spawn((
            voice.player(),
            Transform::from_translation(fire.origin),
            sample_effects![
                placed(mix().authored_level_within_m.0, law.far_falls.0),
                dulled(law.far_dulls_hz_m.0 / distance_m)
            ],
        ));
    }
    arriving.trigger(Struck {
        db: peak_db(gun.size, fire.blast, distance_m, player.hull_db()),
    });
}

/// A round on its way to pass the player's ears.
#[derive(Component)]
struct Nearing;

/// Resolution: past this a crack is 20 dB under a near one, lost in any battle, and costs a voice.
const PASSING_HEARD_WITHIN_M: f32 = 130.0;

/// A round faster than sound drags a cone of pressure behind it, heard as it sweeps over the ear: a
/// crack, ahead of the gun's own boom. What an ear beside the path hears left the round before it
/// came level, at the point from which the cone's own direction leads to the ear; so a round that
/// strikes right beside the player is still heard coming.
fn pass_by(
    rounds: Query<(
        Entity,
        &Projectile,
        &Transform,
        Option<&ShotSource>,
        Has<Nearing>,
    )>,
    player: Player,
    mut hands: Hands,
    mut commands: Commands,
) {
    let law = &mix().gun;
    for (entity, round, place, source, nearing) in &rounds {
        if player.fired(source) {
            continue;
        }
        let Some(heard) = Crack::of(
            place.translation,
            place.forward(),
            round.speed(),
            player.ears(),
            law.sound_speed_mps.0,
        ) else {
            continue;
        };
        match (nearing, heard.left_s_ago < 0.0) {
            (false, true) => {
                commands.entity(entity).insert(Nearing);
            }
            (true, false) => {
                commands.entity(entity).remove::<Nearing>();
                if heard.distance_m > PASSING_HEARD_WITHIN_M {
                    continue;
                }
                let crack = hands.voice(
                    Layer::Passing,
                    |clips| &mut clips.passing,
                    law.passing.0,
                    round.caliber() / law.bore_m.0,
                );
                let after_s = heard.distance_m / law.sound_speed_mps.0 - heard.left_s_ago;
                (commands.delayed().secs(after_s.max(0.0))).spawn((
                    crack.player(),
                    Transform::from_translation(heard.from),
                    sample_effects![placed(law.passing_within_m.0, law.passing_falls.0)],
                ));
            }
            _ => {}
        }
    }
}

/// The pressure wave of a passing round that reaches one ear.
struct Crack {
    /// Where it left the round, how far that is from the ear, and how long ago (negative: not yet).
    from: Vec3,
    distance_m: f32,
    left_s_ago: f32,
}

impl Crack {
    /// `None` for a round slower than sound, which drags no such wave.
    fn of(round: Vec3, along: Dir3, speed: f32, ear: Vec3, sound: f32) -> Option<Self> {
        let mach = speed / sound;
        if mach <= 1.0 {
            return None;
        }
        let past_ear = (round - ear).dot(*along);
        let level = round - *along * past_ear;
        let miss = level.distance(ear);
        // The wave goes out square to the cone, at the angle to the path whose cosine is 1/mach.
        let before_level = miss / (mach * mach - 1.0).sqrt();
        Some(Self {
            from: level - *along * before_level,
            distance_m: miss.hypot(before_level),
            left_s_ago: (past_ear + before_level) / speed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::battle_mode::Lineup;

    /// A tank of the first shipped kind stands at the origin, the player's own if `own`, and fires
    /// its first single-shot weapon from `muzzle`, `late` ticks ago.
    fn fire(studio: &mut Studio, own: bool, muzzle: Vec3, late: u32) {
        let world = studio.app.world_mut();
        let kind = (world.resource::<Lineup>().kinds())
            .next()
            .expect("the studio's lineup fields a kind")
            .share();
        let sheet = kind.sheet();
        let weapon = (sheet.weapons.iter())
            .map(|(name, spec)| Weapon::of_sheet(sheet, name, spec).unwrap())
            .find(|weapon| weapon.recoil.is_some())
            .expect("a shipped tank has a gun that runs back");
        let round = weapon.rounds[0].round;
        let tank = world.spawn((kind, GlobalTransform::IDENTITY)).id();
        if own {
            world.entity_mut(tank).insert(Controlled);
        }
        world.spawn((Muzzle, WeaponIndex(0), TankRoot(tank), weapon));
        world.trigger(FireShell {
            catch_up_ticks: late,
            ..FireShell::of_round(
                &round,
                muzzle,
                muzzle,
                Dir3::NEG_Z,
                FireMechanism::Single,
                false,
                Some(ShotSource {
                    tank,
                    weapon: 0,
                    round: 0,
                }),
                None,
            )
        });
    }

    /// A player turns toward the gun they hear: it stands where its muzzle is. A shot told of too
    /// late is not played at all, for it would be a second gun. Mutants: a report placed at the
    /// listener, ears swapped, a stale one played.
    #[test]
    fn a_shot_is_heard_from_its_muzzle_or_not_at_all() {
        let heard = |origin, late| {
            let mut studio = Studio::sounding(100);
            fire(&mut studio, false, origin, late);
            peaks(&studio.roll(0.5))
        };
        let [near, far] = heard(Vec3::NEG_X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the left: {near}, {far}");
        let [far, near] = heard(Vec3::X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the right: {far}, {near}");
        assert_eq!(heard(Vec3::X * 30.0, STALE_FIRE_TICKS + 1), [0.0; 2]);
    }

    /// Players tell a far gun's distance by its boom, which comes after its flash; the time the
    /// news of the shot took is already gone from that. A mutant that plays it with the flash, or
    /// counts the news twice, fails.
    #[test]
    fn a_far_gun_is_heard_when_its_sound_arrives() {
        let sound = mix().gun.sound_speed_mps.0;
        // Fixture: a second away, told of 4 ticks late.
        let late = 4;
        let left_s = 1.0 - f32::from(late as u16) * SIM_STEP.dt();
        let mut studio = Studio::sounding(100);
        fire(&mut studio, false, Vec3::NEG_Z * sound, late);
        assert_eq!(peak(&studio.roll(left_s - 0.05)), 0.0);
        assert!(peak(&studio.roll(0.15)) > 0.0);
    }

    /// The player's own gun: heard at once, alike in both ears wherever the muzzle is, and its
    /// breech and its case after the barrel is back; another's breech is not heard at all.
    #[test]
    fn the_breech_and_the_case_are_the_own_guns_alone() {
        let voices = |own| {
            let mut studio = Studio::sounding(100);
            fire(&mut studio, own, Vec3::NEG_X * 5.0, 0);
            let mut layers = Vec::new();
            for _ in 0..80 {
                studio.roll(0.01);
                let world = studio.app.world_mut();
                layers.extend(world.query::<&Layer>().iter(world).copied());
            }
            [Layer::Hull, Layer::Breech, Layer::Case].map(|layer| layers.contains(&layer))
        };
        assert_eq!(voices(true), [true; 3]);
        assert_eq!(voices(false), [false; 3]);
    }

    /// Each recording is heard alone in a gun of its own size, two share a gun between them, and no
    /// size leaves a gun without a body. A mutant that swaps two recordings fails.
    #[test]
    fn a_guns_body_is_of_the_recordings_nearest_its_size() {
        let sizes = [0.5, 1.0, 1.5];
        assert_eq!(shares(0.2, sizes), [1.0, 0.0, 0.0]);
        assert_eq!(shares(0.5, sizes), [1.0, 0.0, 0.0]);
        assert_eq!(shares(1.0, sizes), [0.0, 1.0, 0.0]);
        assert_eq!(shares(4.0, sizes), [0.0, 0.0, 1.0]);
        for step in 0..40 {
            let size = 0.3 + step as f32 * 0.05;
            let sum: f32 = shares(size, sizes).iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "{sum} at {size}");
        }
    }

    /// The first of a round's sound to reach an ear is the least, over every point of the path, of
    /// the time the round takes there and the sound takes on. That minimum, searched for here, is
    /// the crack's time and place. Mutants: a crack timed from where the round came level, or from
    /// the gun.
    #[test]
    fn a_crack_is_the_first_sound_of_a_round_to_arrive() {
        // Fixture: a round at 800 m/s passes 6 m beside an ear, 400 m from its muzzle.
        let (speed, sound) = (800.0, 340.0);
        let ear = Vec3::new(6.0, 0.0, -400.0);
        let arrival = |along: f32| {
            let from = Vec3::NEG_Z * along;
            along / speed + from.distance(ear) / sound
        };
        let first = (0..100_000)
            .map(|step| step as f32 * 0.005)
            .min_by(|a, b| arrival(*a).total_cmp(&arrival(*b)))
            .unwrap();
        // Asked while the round is 410 m out.
        let now = 410.0 / speed;
        let crack = Crack::of(Vec3::NEG_Z * 410.0, Dir3::NEG_Z, speed, ear, sound).unwrap();
        let heard = now - crack.left_s_ago + crack.distance_m / sound;
        assert!((heard - arrival(first)).abs() < 1e-4, "{heard}");
        assert!((crack.from.z + first).abs() < 0.5, "{}", crack.from);
        assert!(Crack::of(Vec3::ZERO, Dir3::NEG_Z, 300.0, ear, sound).is_none());
    }
}
