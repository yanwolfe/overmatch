//! What a shot sounds like. One law makes every gun's sound of pieces, from its bore, its speed and
//! its blast; the numbers are the mix's. A gun is heard from its muzzle, another's once its sound has
//! come the way. The player's own comes with the hull, the run-out, the breech and the case.
//!
//! An automatic gun is silent: its bursts are not recorded yet.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::time::DelayedCommandQueue;
use bevy_seedling::prelude::{
    AudioSample, PlaybackSettings, SamplePlayer, SpatialBasicNode, SpatialListener3D, Volume,
    sample_effects,
};
use firewheel::dsp::volume::{amp_to_db, db_to_amp};

use super::clips::{Clips, Takes};
use super::ear::{Struck, peak_db};
use super::graph::{Layer, around, dulled, own, placed, starting_at};
use super::mix::{GunMix, Piece, mix};
use crate::ballistics::{FireShell, Projectile, STALE_FIRE_TICKS, ShotSource};
use crate::flow::Flow;
use crate::kind::Kind;
use crate::sight::SightMode;
use crate::sim_tick::SIM_STEP;
use crate::spec::{FireMechanism, RecoilSpec};
use crate::tank::{Controlled, Muzzle, TankRoot, Weapon, WeaponIndex, controlled_one};
use crate::vfx::ViewRng;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_shot)
        .add_systems(Update, pass_by)
        .add_systems(OnExit(Flow::InMatch), fall_silent);
}

/// A match's guns end with it, those whose sound is still on its way included. Nothing else in the
/// game delays a command.
fn fall_silent(
    mut on_their_way: Query<(Entity, &mut DelayedCommandQueue)>,
    sounding: Query<Entity, (With<Layer>, With<SamplePlayer>)>,
    mut commands: Commands,
) {
    for (entity, mut delayed) in &mut on_their_way {
        delayed.queue.silence_drop_warning();
        commands.entity(entity).despawn();
    }
    for entity in &sounding {
        commands.entity(entity).despawn();
    }
}

/// One recording to play, `after_s` from now.
pub(super) struct Voice {
    layer: Layer,
    clip: Handle<AudioSample>,
    /// Amplitude, and playback speed.
    pub(super) level: f32,
    pub(super) speed: f32,
    pub(super) after_s: f32,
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

    fn fired(&self, source: &ShotSource) -> bool {
        self.tank.contains(source.tank)
    }

    /// What a peak that arrives at their ears has lost to the steel around them.
    fn hull_db(&self) -> f32 {
        match *self.view {
            SightMode::ThirdPerson => 0.0,
            // Between two tanks there is no steel around anyone.
            SightMode::Gunner => controlled_one(self.tank.single())
                .map_or(0.0, |(_, kind, _)| kind.sheet().hull_keeps_out_db.0),
        }
    }
}

/// What plays the takes, and the chance in each.
#[derive(SystemParam)]
pub(super) struct Hands<'w, 's> {
    clips: ResMut<'w, Clips>,
    view: Res<'w, SightMode>,
    pub(super) rng: ResMut<'w, ViewRng>,
    time: Res<'w, Time>,
    commands: Commands<'w, 's>,
}

impl Hands<'_, '_> {
    pub(super) fn voice(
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

    pub(super) fn play(&mut self, voice: Voice, place: impl Bundle) {
        let (after_s, sound) = (voice.after_s, self.sound(voice, place));
        self.when_due(after_s, |world: &mut World| {
            world.spawn(sound);
        });
    }

    /// A sound made inside the player's own `tank`, which goes along with it: heard from outside, it
    /// falls with distance as `placed` says.
    pub(super) fn play_aboard(&mut self, voice: Voice, tank: Entity, placed: SpatialBasicNode) {
        let place = (ChildOf(tank), Transform::IDENTITY, own(placed, *self.view));
        let (after_s, sound) = (voice.after_s, self.sound(voice, place));
        self.when_due(after_s, move |world: &mut World| {
            // A tank that has left the battle took its sounds along.
            if world.get_entity(tank).is_ok() {
                world.spawn(sound);
            }
        });
    }

    fn sound<P: Bundle>(&self, voice: Voice, place: P) -> impl Bundle + use<P> {
        (
            voice.layer,
            SamplePlayer::new(voice.clip).with_volume(Volume::Decibels(amp_to_db(voice.level))),
            PlaybackSettings::default().with_speed(voice.speed.into()),
            starting_at(self.time.elapsed_secs() + voice.after_s),
            place,
        )
    }

    fn when_due(&mut self, after_s: f32, start: impl Command) {
        if after_s > 0.0 {
            self.commands.delayed().secs(after_s).queue(start);
        } else {
            self.commands.queue(start);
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
        let sizes @ [small, middle, big] = law.shot_sizes.0;
        let [of_small, of_middle, of_big] = shares(self.size, sizes);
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

    /// What only its own crew hear, of a gun that is back in battery after `back_s`: its breech is
    /// thrown open there, and the case out of it. Every single-shot gun of the game has the
    /// semi-automatic breech that does it, and a whole brass case.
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
) {
    // News this old brings no flash either: its sound would be a second gun.
    if fire.mechanism == FireMechanism::Automatic || fire.catch_up_ticks > STALE_FIRE_TICKS {
        return;
    }
    let law = &mix().gun;
    let gun = Gun::of(&fire, law);
    let report = gun.report(law, &mut hands);
    let struck = |ears: Vec3| Struck {
        db: peak_db(
            fire.blast,
            fire.direction,
            ears - fire.origin,
            player.hull_db(),
        ),
    };
    let Some(source) = fire.shooter.filter(|source| player.fired(source)) else {
        let distance_m = fire.origin.distance(player.ears());
        let told_after_s = fire.catch_up_ticks as f32 * SIM_STEP.dt();
        let arrives_s = (distance_m / law.sound_speed_mps.0 - told_after_s).max(0.0);
        for mut voice in report {
            voice.after_s += arrives_s;
            let place = (
                Transform::from_translation(fire.origin),
                sample_effects![law.placed(), dulled(mix().air_dulls_hz_m.0 / distance_m)],
            );
            hands.play(voice, place);
        }
        let mut later = hands.commands.delayed();
        later.secs(arrives_s).trigger(struck(player.ears()));
        return;
    };

    let hull = hands.voice(Layer::Hull, |clips| &mut clips.hull, law.hull.0, gun.size);
    let (weapon, ..) = (weapons.iter())
        .find(|(_, slot, tank)| slot.0 == source.weapon && tank.0 == source.tank)
        .expect("the player's own tank holds the weapon it fired");
    // A fixed barrel has no run-out to hear, nor the breech that a run-out opens.
    let back_s = (weapon.recoil.as_ref()).map(|recoil: &RecoilSpec| {
        (recoil.back_after_s())
            .expect("a sheet whose spring never brings the barrel home is refused")
    });
    let breech = back_s.map(|back_s| gun.at_the_breech(back_s, law, &mut hands));
    for voice in (report.into_iter().chain([hull])).chain(breech.into_iter().flatten()) {
        match voice.layer {
            Layer::Edge | Layer::Shot => {
                let muzzle = Transform::from_translation(fire.origin);
                hands.play(voice, (muzzle, own(law.placed(), *player.view)));
            }
            // The land about the player answers from all sides, and a far gun's from over there.
            Layer::Land => hands.play(voice, sample_effects![around()]),
            _ => hands.play_aboard(voice, source.tank, law.placed()),
        }
    }
    // Neither this nor the sound waits for its way to the camera: a finger notices.
    hands.commands.trigger(struck(match *player.view {
        SightMode::ThirdPerson => player.ears(),
        // The crew sit about the middle of their tank.
        SightMode::Gunner => {
            let (.., tank) = (player.tank.get(source.tank)).expect("it fired this shot");
            tank.translation()
        }
    }));
}

/// A round on its way to pass the player's ears, and where it was heading a frame ago.
#[derive(Component)]
struct Nearing(Dir3);

/// Resolution: radians. No round falls or slows into this much of a turn within a frame, and a
/// glance off a plate turns it farther.
const GLANCED: f32 = 0.01;

/// Resolution: this far under a near one a crack is lost in any battle, and costs a voice.
const CRACK_LOST_DB: f32 = -20.0;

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
        Option<&Nearing>,
    )>,
    player: Player,
    mut hands: Hands,
) {
    let law = &mix().gun;
    for (entity, round, place, source, nearing) in &rounds {
        if source.is_some_and(|source| player.fired(source)) {
            continue;
        }
        let (heading, sound) = (place.forward(), law.sound_speed_mps.0);
        let ears = player.ears();
        let Some(heard) = Crack::of(place.translation, heading, round.speed(), ears, sound) else {
            continue;
        };
        if heard.left_s_ago < 0.0 {
            hands.commands.entity(entity).insert(Nearing(heading));
            continue;
        }
        let Some(Nearing(was)) = nearing else {
            continue;
        };
        hands.commands.entity(entity).remove::<Nearing>();
        let falls = (heard.distance_m / law.passing_within_m.0).powf(-law.passing_falls.0);
        // One that has just glanced off never flew the path that its new heading draws behind it.
        if was.distance(*heading) > GLANCED || falls < db_to_amp(CRACK_LOST_DB) {
            continue;
        }
        let mut crack = hands.voice(
            Layer::Passing,
            |clips| &mut clips.passing,
            law.passing.0,
            round.caliber() / law.bore_m.0,
        );
        crack.after_s = (heard.distance_m / sound - heard.left_s_ago).max(0.0);
        let place = (
            Transform::from_translation(heard.from),
            sample_effects![placed(law.passing_within_m.0, law.passing_falls.0)],
        );
        hands.play(crack, place);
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
    use std::collections::{HashMap, HashSet};

    use super::super::ear::Ear;
    use super::super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::ballistics::march_tests::{FIXTURE_88, fixture_round};
    use crate::battle_mode::Lineup;
    use crate::guns::MuzzleBlast;
    use crate::rounds::Round;
    use crate::track::sim::TankTransmission;

    /// A tank of the first shipped kind at the origin, the player's own if `own`; and of its first
    /// gun that runs back, a round and the spring.
    fn tank(studio: &mut Studio, own: bool) -> (Entity, Round, RecoilSpec) {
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
        let (round, spring) = (weapon.rounds[0].round, weapon.recoil.unwrap());
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let tank = (world.spawn((kind, gearbox, GlobalTransform::IDENTITY))).id();
        if own {
            world.entity_mut(tank).insert(Controlled);
        }
        world.spawn((Muzzle, WeaponIndex(0), TankRoot(tank), weapon));
        (tank, round, spring)
    }

    /// That tank fires from `muzzle` along -Z, with `change` made to the shot. The gun's spring.
    fn fire(
        studio: &mut Studio,
        own: bool,
        muzzle: Vec3,
        change: impl FnOnce(&mut FireShell),
    ) -> RecoilSpec {
        let (tank, round, spring) = tank(studio, own);
        let mut shot = FireShell::of_round(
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
        );
        change(&mut shot);
        studio.app.world_mut().trigger(shot);
        spring
    }

    /// A player turns toward the gun they hear: it stands where its muzzle is. A shot told of too
    /// late is not played at all, the own one's neither, for it would be a second gun. Mutants: a
    /// report placed at the listener, ears swapped, a stale one played.
    #[test]
    fn a_shot_is_heard_from_its_muzzle_or_not_at_all() {
        let heard = |own, origin, late| {
            let mut studio = Studio::sounding(100);
            fire(&mut studio, own, origin, |shot| shot.catch_up_ticks = late);
            peaks(&studio.roll(0.5))
        };
        let [near, far] = heard(false, Vec3::NEG_X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the left: {near}, {far}");
        let [far, near] = heard(false, Vec3::X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the right: {far}, {near}");
        for own in [false, true] {
            assert_eq!(heard(own, Vec3::X * 30.0, STALE_FIRE_TICKS + 1), [0.0; 2]);
        }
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
        fire(&mut studio, false, Vec3::NEG_Z * sound, |shot| {
            shot.catch_up_ticks = late;
        });
        assert_eq!(peak(&studio.roll(left_s - 0.05)), 0.0);
        assert!(peak(&studio.roll(0.15)) > 0.0);
    }

    /// The own shot strikes the player's ears at once: from outside at the camera, and through the
    /// hull in the middle of the tank while they sit in it. Another's strikes when its sound arrives.
    /// Mutants: the two views swapped, a hull that keeps nothing out, ears struck with a far gun's
    /// flash.
    #[test]
    fn a_shot_strikes_the_ear_as_it_is_heard() {
        let lost = |studio: &Studio| -studio.app.world().resource::<Ear>().left().world_db;
        // Fixture: the muzzle is ahead of the tank's middle, and the camera behind it.
        let (muzzle, camera) = (Vec3::NEG_Z * 10.0, Vec3::Z * 8.0);
        let own = |view, ears: Vec3| {
            let mut studio = Studio::sounding(0);
            studio.app.insert_resource(view);
            let world = studio.app.world_mut();
            let mut listeners = world.query_filtered::<&mut Transform, With<SpatialListener3D>>();
            listeners.single_mut(world).unwrap().translation = camera;
            studio.roll(0.05);
            let mut blast = None;
            fire(&mut studio, true, muzzle, |shot| blast = Some(shot.blast));
            studio.roll(0.01);
            let mut kinds = (studio.app.world_mut()).query_filtered::<&Kind, With<Controlled>>();
            let kind = kinds.single(studio.app.world()).unwrap();
            let hull_db = match view {
                SightMode::ThirdPerson => 0.0,
                SightMode::Gunner => kind.sheet().hull_keeps_out_db.0,
            };
            let peak = peak_db(blast.unwrap(), Dir3::NEG_Z, ears - muzzle, hull_db);
            (lost(&studio), peak)
        };
        let (out, out_db) = own(SightMode::ThirdPerson, camera);
        let (inside, inside_db) = own(SightMode::Gunner, Vec3::ZERO);
        // Loudness as heard halves with every 10 dB.
        let as_loud = ((inside_db - out_db) / 10.0).exp2();
        assert!(
            out > 0.0 && (inside / out - as_loud).abs() < 0.01,
            "{inside} against {out}, not {as_loud}"
        );

        let sound = mix().gun.sound_speed_mps.0;
        let mut studio = Studio::sounding(0);
        fire(&mut studio, false, Vec3::NEG_Z * 0.5 * sound, |_| {});
        studio.roll(0.4);
        assert_eq!(lost(&studio), 0.0);
        studio.roll(0.15);
        assert!(lost(&studio) > 0.0);
    }

    /// The player's own gun is heard at once: in the tank alike in both ears, and from outside from
    /// its muzzle. Its breech opens when the barrel they see is home, and its case lands after.
    /// Another's is not heard at all.
    #[test]
    fn the_breech_and_the_case_are_the_own_guns_alone() {
        let first_heard = |own, view| {
            let mut studio = Studio::sounding(100);
            studio.app.insert_resource(view);
            let spring = fire(&mut studio, own, Vec3::NEG_X * 5.0, |_| {});
            let elapsed = |studio: &Studio| studio.app.world().resource::<Time>().elapsed_secs();
            let fired = elapsed(&studio);
            let ears = peaks(&studio.roll(0.2));
            let mut first = HashMap::new();
            for _ in 0..40 {
                studio.roll(0.01);
                let after_s = elapsed(&studio) - fired;
                let world = studio.app.world_mut();
                for layer in world.query::<&Layer>().iter(world) {
                    first.entry(*layer).or_insert(after_s);
                }
            }
            (ears, first, spring)
        };
        let ([left, right], ..) = first_heard(true, SightMode::ThirdPerson);
        assert!(left > 1.1 * right, "{left}, {right}");
        let ([left, right], first, spring) = first_heard(true, SightMode::Gunner);
        // The barrel as the simulation steps it, until it is less than a millimetre from battery.
        let (mut back, mut home_s) = ((0.0, spring.kick), 0.0);
        while home_s == 0.0 || back.0 > 1e-3 {
            back = spring.stepped(back.0, back.1, SIM_STEP.dt());
            home_s += SIM_STEP.dt();
        }
        assert!(
            left > 0.0 && (left / right - 1.0).abs() < 1e-3,
            "{left}, {right}"
        );
        assert!(first.contains_key(&Layer::Hull) && first.contains_key(&Layer::RunOut));
        for (layer, due_s) in [
            (Layer::Breech, home_s),
            (Layer::Case, home_s + mix().gun.case_lands_after_s.0),
        ] {
            // Within a frame of the studio's, 21 ms.
            let late_s = first[&layer] - due_s;
            assert!((-1e-3..0.023).contains(&late_s), "{layer:?}: {late_s}");
        }
        let (_, others, _) = first_heard(false, SightMode::ThirdPerson);
        for layer in [Layer::Hull, Layer::RunOut, Layer::Breech, Layer::Case] {
            assert!(!others.contains_key(&layer), "{layer:?}");
        }
    }

    /// A battle that ends takes its tanks, and what was still to sound in them. A mutant that lets it
    /// sound without them, from wherever it finds itself.
    #[test]
    fn a_tank_that_leaves_takes_its_sounds_along() {
        let mut studio = Studio::sounding(0);
        fire(&mut studio, true, Vec3::NEG_Z * 5.0, |_| {});
        studio.roll(0.05);
        let world = studio.app.world_mut();
        let mut own = world.query_filtered::<Entity, With<Controlled>>();
        let tank = own.single(world).unwrap();
        world.entity_mut(tank).despawn();
        // Fixture: longer than any shipped gun's breech and case wait.
        for _ in 0..200 {
            studio.roll(0.01);
            let world = studio.app.world_mut();
            for layer in world.query::<&Layer>().iter(world) {
                assert!(!matches!(layer, Layer::Breech | Layer::Case), "{layer:?}");
            }
        }
    }

    /// Players tell guns apart by ear: each size of gun has its own recording for a body, a brake
    /// its slap, and a machine gun is silent. Mutants: two recordings swapped, a slap for every gun.
    #[test]
    fn a_gun_sounds_by_its_size_and_its_brake() {
        let pieces = |change: &dyn Fn(&mut FireShell)| {
            let mut studio = Studio::new(0);
            let mut files = HashMap::new();
            let clips = Clips::of(|name| {
                let clip = studio.tone(0.5);
                let file = name.trim_end_matches(char::is_numeric).to_owned();
                files.insert(clip.id(), file);
                clip
            });
            let pieces: HashMap<_, _> = [
                ("edge", &clips.crack),
                ("slap", &clips.slap),
                ("small", &clips.shot_small),
                ("middle", &clips.shot_middle),
                ("big", &clips.shot_big),
                ("land", &clips.land),
            ]
            .map(|(piece, takes)| (files[&takes.first().id()].clone(), piece))
            .into();
            studio.app.insert_resource(clips);
            fire(&mut studio, false, Vec3::NEG_Z * 10.0, change);
            studio.roll(0.1);
            let world = studio.app.world_mut();
            let mut sounding = world.query_filtered::<&SamplePlayer, With<Layer>>();
            (sounding.iter(world))
                .map(|player| pieces[&files[&player.sample.id()]])
                .collect::<HashSet<_>>()
        };
        let law = &mix().gun;
        for (size, body) in (law.shot_sizes.0.into_iter()).zip(["small", "middle", "big"]) {
            let energy_j = law.blast_j.0 * size.powi(3);
            let of = |brake| pieces(&move |shot| shot.blast = MuzzleBlast { energy_j, brake });
            assert_eq!(of(false), HashSet::from(["edge", body, "land"]));
            assert_eq!(of(true), HashSet::from(["edge", "slap", body, "land"]));
        }
        assert!(pieces(&|shot| shot.mechanism = FireMechanism::Automatic).is_empty());
    }

    /// Another's round cracks once as it passes the player; their own does not, and neither does one
    /// that a plate turned back before it came by. Mutants: the own round heard, a crack drawn along
    /// the path a round took only after its glance.
    #[test]
    fn a_round_cracks_once_as_it_passes() {
        let cracks = |own, glances: bool| {
            let mut studio = Studio::sounding(0);
            let (tank, ..) = tank(&mut studio, own);
            // Fixture: from 60 m behind the player along -Z, 6 m beside them.
            let velocity = Vec3::NEG_Z * 800.0;
            let round = (studio.app.world_mut())
                .spawn((
                    fixture_round(FIXTURE_88, velocity),
                    Transform::from_xyz(6.0, 0.0, 60.0),
                    ShotSource {
                        tank,
                        weapon: 0,
                        round: 0,
                    },
                ))
                .id();
            let mut heard = HashSet::new();
            for _ in 0..20 {
                studio.roll(0.01);
                let world = studio.app.world_mut();
                for (voice, layer) in world.query::<(Entity, &Layer)>().iter(world) {
                    assert_eq!(*layer, Layer::Passing);
                    heard.insert(voice);
                }
                let dt = world.resource::<Time>().delta_secs();
                let mut place = world.get_mut::<Transform>(round).unwrap();
                if glances && place.translation.z < 30.0 {
                    place.look_to(Vec3::Z, Vec3::Y);
                }
                let step = place.forward() * velocity.length() * dt;
                place.translation += step;
            }
            heard.len()
        };
        assert_eq!(cracks(false, false), 1);
        assert_eq!(cracks(true, false), 0);
        assert_eq!(cracks(false, true), 0);
    }

    /// Back in the garage the battle is over: what sounds of it ends, and a gun whose sound is still
    /// on its way is never heard.
    #[test]
    fn a_matchs_guns_end_with_it() {
        let mut studio = Studio::sounding(100);
        let sound = mix().gun.sound_speed_mps.0;
        for away_s in [0.0, 0.5] {
            fire(&mut studio, false, Vec3::NEG_Z * away_s * sound, |_| {});
        }
        assert!(peak(&studio.roll(0.2)) > 0.0);
        studio.app.world_mut().run_schedule(OnExit(Flow::InMatch));
        studio.roll(0.2);
        // The filters' own tails are far below hearing by then.
        assert!(peak(&studio.roll(1.0)) < 1e-4);
        let ear = studio.app.world().resource::<Ear>();
        assert_eq!(*ear, Ear::default());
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
