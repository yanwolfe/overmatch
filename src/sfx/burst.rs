//! A machine gun, one round at a time: one law makes every gun's sound from its blast and its bore,
//! and a burst goes at the rate the gun fires at. The player's own comes with its bolt, with what
//! feeds it and with the case it throws into a bag, each at its place between this round and the
//! next.
//!
//! Every gun of the game fires from an open bolt, and the law assumes it: the bolt goes home with
//! each round, and none is heard after the last.

use bevy::platform::hash::fixed_hash_one;
use bevy::prelude::*;
use firewheel::dsp::volume::db_to_amp;

use super::clips::Which;
use super::graph::Layer;
use super::gun::{Hands, Voice};
use super::mix::{BurstMix, Piece, mix};
use crate::ballistics::FireShell;
use crate::checked::{Amount, Positive};
use crate::spec::HeldIn;
use crate::vfx::ViewRng;

/// What the law reads off one round.
pub(super) struct Burst {
    /// The cube root of the blast, against the mix's machine gun of size 1.
    size: f32,
    bore: f32,
}

/// What it reads off the player's own gun.
pub(super) struct Action {
    /// From one round to the next.
    pub(super) every_s: f32,
    pub(super) held_in: HeldIn,
    /// The cases in its bag: the rounds gone from the belt on it.
    pub(super) in_bag: u32,
}

impl Burst {
    pub(super) fn of(fire: &FireShell) -> Self {
        let law = law();
        Self {
            size: (fire.blast.energy_j / law.blast_j.0.0).cbrt(),
            bore: fire.caliber / law.bore_m.0.0,
        }
    }

    /// What anyone hears of it, the land's answer included.
    pub(super) fn round(&self, layer: Layer, hands: &mut Hands) -> Voice {
        let round = law().round.0;
        let voice = hands.voice(layer, |clips| &mut clips.burst_shot, round, self.size);
        on_the_beat(voice, law().strays_db.0.round, hands)
    }

    /// What only its own crew hear, from the round on.
    pub(super) fn at_the_action(&self, action: &Action, hands: &mut Hands) -> Vec<Voice> {
        let law = law();
        let when = &law.when.0;
        let (feed, piece, feeds): (Which, Piece, _) = match action.held_in {
            HeldIn::Bag => (|clips| &mut clips.belt_on_by_one, law.belt.0, when.belt.0),
            HeldIn::Drum => (|clips| &mut clips.drum_on_by_one, law.drum.0, when.drum.0),
        };
        let back = when.bolt_back.0;
        let works: [(Which, Piece, f32); 3] = [
            (|clips| &mut clips.bolt_home, law.bolt_home.0, 0.0),
            (|clips| &mut clips.bolt_back, law.bolt_back.0, back),
            (feed, piece, feeds),
        ];
        let mut voices = Vec::new();
        for (takes, piece, share) in works {
            let voice = hands.voice(Layer::Action, takes, piece, self.size);
            let mut voice = on_the_beat(voice, law.strays_db.0.action, hands);
            voice.after_s = share * action.every_s;
            voices.push(voice);
        }

        let full = (action.in_bag as f32 / law.bag_full_by.0.0).min(1.0);
        let lands = law.case_lands_after_s.0;
        let lands_s = back * action.every_s + hands.rng.range(lands.0.0, lands.1.0);
        let falls: [(Which, f32); 2] = [
            (|clips| &mut clips.case_in_bag, 1.0 - full),
            (|clips| &mut clips.case_on_cases, full),
        ];
        for (takes, share) in falls {
            if let Some(voice) = hands.part(share, Layer::Cases, takes, law.case.0, self.bore) {
                let mut voice = on_the_beat(voice, law.strays_db.0.case, hands);
                voice.after_s = lands_s;
                voices.push(voice);
            }
        }
        voices
    }
}

/// How long after its round, which left at `left_s`, a shot is heard. It hangs on the gun and that
/// moment alone, never on the picture. The gun is the one with so many of its `tank`'s machine guns
/// `before` it, and each walks in a part of its own, which keeps them apart (`sound.md`, The machine
/// guns).
pub(super) fn behind_s(tank: Entity, before: usize, left_s: f64) -> f32 {
    let walk = &law().walk.0;
    let layer = |layer: u8, turns_s: Positive| {
        let at = left_s / f64::from(turns_s.0);
        let height = |turn: f64| {
            let which = (tank, before, layer, turn as i64);
            ViewRng::seeded(fixed_hash_one(which)).next_f32()
        };
        let (turn, past) = (at.floor(), (at - at.floor()) as f32);
        height(turn).lerp(height(turn + 1.0), past.smoothstep(0.0, 1.0))
    };
    let share = (layer(0, walk.turns_s.0) + layer(1, walk.turns_s.1)) / 2.0;
    walk.within_s.0 * (before as f32 + share)
}

fn law() -> &'static BurstMix {
    &mix().burst
}

/// `voice` as part of a burst, at random up to `db` louder or softer.
fn on_the_beat(mut voice: Voice, db: Amount, hands: &mut Hands) -> Voice {
    voice.level *= db_to_amp(db.0 * hands.rng.range(-1.0, 1.0));
    voice.on_the_beat = true;
    voice
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy_seedling::prelude::{AudioSample, PlaybackSettings, SamplePlayer};

    use super::super::clips::{Clips, silence};
    use super::super::gun::tests::{AUTOMATIC, gun, shot, stand, tank};
    use super::super::output::{BLOCK, EARS, RATE};
    use super::super::studio::{Studio, peak};
    use super::*;
    use crate::ballistics::{FireShellOrigin, STALE_FIRE_S, ShotSource};
    use crate::battle_mode::Lineup;
    use crate::kind::Kind;
    use crate::sim_tick::{SIM_STEP, SimMoment, SimTick, StepInterval};
    use crate::spec::FireCycle;
    use crate::tank::{Muzzle, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex};

    /// `tank` has a belt on `weapon`, with `gone` of its rounds fired.
    fn belt(studio: &mut Studio, tank: Entity, weapon: &Weapon, gone: u32) {
        let mut gate = WeaponGateState::stowed(&weapon.fire_cycle, &[]);
        let WeaponGateState::Belt(belt) = &mut gate else {
            panic!("a machine gun is fed from belts")
        };
        belt.rounds -= gone;
        (studio.app.world_mut().entity_mut(tank)).insert(WeaponGate {
            weapons: vec![gate],
            spare: 0,
        });
    }

    /// When `tape` sounds, sample by sample. Resolution: at more than a fifth of its loudest, four
    /// times what the mix's filters ring on with (DERIVED).
    fn sounds(tape: &[[f32; EARS]]) -> impl DoubleEndedIterator<Item = f32> {
        let least = peak(tape) / 5.0;
        (0..tape.len())
            .filter(move |&sample| tape[sample][0].abs() > least)
            .map(|sample| sample as f32 / RATE.get() as f32)
    }

    /// When each sound of `tape` starts, after more than `gap_s` of silence.
    fn starts(tape: &[[f32; EARS]], gap_s: f32) -> Vec<f32> {
        let mut last = f32::NEG_INFINITY;
        sounds(tape)
            .filter(|&at| at - std::mem::replace(&mut last, at) > gap_s)
            .collect()
    }

    /// Players tell guns by their beat, which must not hang on when a picture falls or how long it
    /// takes: not for a round told of over the wire, nor for one fired in a step of the same process,
    /// nor for their own. A shot is off it by no more than its gun walks from one to the next, and
    /// nothing adds up. Mutants: a round that starts with its picture, one whose part of the step is
    /// left out, one timed from when the picture begins, one whose first is heard while it waits, a
    /// walk that is never pulled back.
    #[test]
    fn a_burst_keeps_the_beat_of_its_gun() {
        const PACES: [&[usize]; 2] = [&[1], &[2, 0]];
        // Fixture: 850 rounds a minute, which no picture and no step falls in with.
        let every = StepInterval::from_secs(60.0 / 850.0).unwrap();
        let walk = &law().walk.0;
        // From one height to the next a smoothstep is at its steepest 1.5 times as steep as a line.
        let steepest = 1.5 * (walk.turns_s.0.0.recip() + walk.turns_s.1.0.recip()) / 2.0;
        // Resolution: a few samples, for where on its first wave a sound is found.
        let walks_s = walk.within_s.0 * steepest * every.secs() + 3e-4;
        let heard = |own, wired, blocks: &'static [usize]| {
            let mut studio = Studio::hearing(|clips| &mut clips.burst_shot, 0.005);
            studio.blocks = blocks;
            let (tank, weapon) = tank(&mut studio, own, AUTOMATIC);
            belt(&mut studio, tank, &weapon, 0);
            let round = move |origin| FireShell {
                shot_origin: origin,
                ..shot(tank, &weapon, Vec3::NEG_Z * 10.0)
            };
            if wired {
                let mut next_s = 0.0;
                (studio.app).add_systems(
                    Update,
                    move |time: Res<Time<Virtual>>, mut commands: Commands| {
                        let now_s = time.elapsed_secs_f64();
                        while next_s <= now_s {
                            commands.trigger(FireShell {
                                ago_s: (now_s - next_s) as f32,
                                ..round(FireShellOrigin::Reconstructed)
                            });
                            next_s += f64::from(every.secs());
                        }
                    },
                );
            } else {
                (studio.app).insert_resource(Time::<Fixed>::from_duration(SIM_STEP.timestep));
                let (mut step, mut next) = (0, SimMoment::start_of(SimTick::new(0)));
                (studio.app).add_systems(FixedUpdate, move |mut commands: Commands| {
                    if SimTick::new(step).has_reached(next.tick) {
                        commands.trigger(FireShell {
                            into_step: next.into,
                            ..round(FireShellOrigin::Local)
                        });
                        next = next.after(every);
                    }
                    step += 1;
                });
            }
            starts(&studio.roll(1.0), 0.03)
        };
        for (own, wired) in [(false, true), (false, false), (true, false)] {
            for blocks in PACES {
                let starts = heard(own, wired, blocks);
                let of = format!("own {own}, wired {wired}, blocks {blocks:?}: {starts:?}");
                assert!(starts.len() > 10, "{of}");
                for two in starts.windows(2) {
                    let off_s = two[1] - two[0] - every.secs();
                    assert!(off_s.abs() < walks_s, "{off_s} off, {of}");
                }
                let beats = (starts.len() - 1) as f32 * every.secs();
                let off_s = starts[starts.len() - 1] - starts[0] - beats;
                assert!(off_s.abs() <= walk.within_s.0, "{off_s} off, {of}");
            }
        }
    }

    /// A round told of late has missed its edge, and the rest of it is heard in its place: rounds that
    /// were held up together would else go off as one. Mutants: a late one played from its start, one
    /// that never ends, a deep gun's cut by seconds it does not play in.
    #[test]
    fn a_round_told_of_late_keeps_its_place() {
        let ends_s = |size: f32, late_s| {
            let mut studio = Studio::hearing(|clips| &mut clips.burst_shot, 0.5);
            let (tank, weapon) = tank(&mut studio, false, AUTOMATIC);
            let mut late = FireShell {
                shot_origin: FireShellOrigin::Reconstructed,
                ago_s: late_s,
                ..shot(tank, &weapon, Vec3::NEG_Z * 10.0)
            };
            late.blast.energy_j = law().blast_j.0.0 * size.powi(3);
            studio.app.world_mut().trigger(late);
            let tape = studio.roll(1.5);
            let world = studio.app.world_mut();
            assert_eq!(world.query::<&Layer>().iter(world).count(), 0);
            sounds(&tape).next_back().expect("it is heard") + late_s
        };
        let late_s = 0.8 * STALE_FIRE_S;
        for size in [1.0, 2.0] {
            let (told, late) = (ends_s(size, 0.0), ends_s(size, late_s));
            // Either is somewhere on its gun's walk, and a little faster or slower than the other.
            assert!((told - late).abs() < late_s / 4.0, "{told}, {late}");
        }
    }

    /// Two guns on one trigger are heard as two, not as one twice as loud. Mutants: one walk for both,
    /// a tank's guns not told apart.
    #[test]
    fn two_guns_on_one_trigger_are_heard_as_two() {
        let mut studio = Studio::hearing(|clips| &mut clips.burst_shot, 0.003);
        let (tank, weapon) = tank(&mut studio, false, AUTOMATIC);
        let world = studio.app.world_mut();
        world.spawn((Muzzle, WeaponIndex(1), TankRoot(tank), weapon.clone()));
        let (shots, mut heard) = (10, 0);
        for _ in 0..shots {
            for slot in 0..2 {
                let source = ShotSource {
                    tank,
                    weapon: slot,
                    round: 0,
                };
                studio.app.world_mut().trigger(FireShell {
                    shot_origin: FireShellOrigin::Reconstructed,
                    shooter: Some(source),
                    ..shot(tank, &weapon, Vec3::NEG_Z * 10.0)
                });
            }
            heard += starts(&studio.roll(0.2), 0.002).len();
        }
        // Now and then the two come close.
        assert!(heard > shots * 3 / 2, "{heard} of {} shots", 2 * shots);
    }

    /// The bolt, the feed and the cases are inside a tank: nobody hears another's. A mutant that
    /// plays them for every gun.
    #[test]
    fn only_its_own_crew_hears_a_guns_action() {
        let layers = |own| {
            let mut studio = Studio::sounding(0);
            let (tank, weapon) = tank(&mut studio, own, AUTOMATIC);
            belt(&mut studio, tank, &weapon, 1);
            (studio.app.world_mut()).trigger(shot(tank, &weapon, Vec3::NEG_Z * 3.0));
            studio.layers(0.3)
        };
        assert_eq!(layers(false), HashSet::from([Layer::Round]));
        let own = [Layer::OwnRound, Layer::Action, Layer::Cases];
        assert_eq!(layers(true), own.into());
    }

    /// How long after a shot of the player's own `weapon` each of its recordings is handed over to
    /// play, to a picture; with `gone` rounds fired from its belt.
    fn heard_at(
        kind: Kind,
        mut weapon: Weapon,
        every_s: f32,
        gone: u32,
    ) -> HashMap<&'static str, f32> {
        let mut studio = Studio::new(0);
        let world = studio.app.world_mut();
        let mut samples = world.resource_mut::<Assets<AudioSample>>();
        let clips = Clips::of(|_| silence(&mut samples));
        let names = [
            ("round", &clips.burst_shot),
            ("bolt home", &clips.bolt_home),
            ("bolt back", &clips.bolt_back),
            ("belt", &clips.belt_on_by_one),
            ("drum", &clips.drum_on_by_one),
            ("in the bag", &clips.case_in_bag),
            ("on others", &clips.case_on_cases),
        ]
        .map(|(name, takes)| (name, takes.all().to_vec()));
        world.insert_resource(clips);
        let FireCycle::Automatic { cyclic, .. } = &mut weapon.fire_cycle else {
            panic!("a machine gun fires by itself")
        };
        *cyclic = StepInterval::from_secs(every_s.into()).unwrap();
        let tank = stand(&mut studio, true, kind, weapon.clone());
        belt(&mut studio, tank, &weapon, gone);
        (studio.app.world_mut()).trigger(shot(tank, &weapon, Vec3::NEG_Z * 3.0));
        let picture_s = BLOCK as f32 / RATE.get() as f32;
        let (mut heard, mut voices) = (HashMap::new(), HashSet::new());
        for picture in 0..(1.1 * every_s / picture_s) as usize {
            studio.roll(picture_s);
            let world = studio.app.world_mut();
            let mut sounding = world.query_filtered::<(Entity, &SamplePlayer), With<Layer>>();
            for (voice, player) in sounding.iter(world) {
                let (name, _) = (names.iter())
                    .find(|(_, takes)| takes.contains(&player.sample))
                    .expect("a machine gun plays its own recordings");
                if voices.insert(voice) {
                    let twice = heard.insert(*name, picture as f32 * picture_s);
                    assert_eq!(twice, None, "{name}");
                }
            }
        }
        heard
    }

    /// The crew hear how their gun is fed, how full its bag is and how fast it fires; and after the
    /// last round no bolt goes home. Mutants: belt and drum swapped, a bag that never fills or that
    /// holds what is still on the belt, an action at a pace of its own, a bolt that goes home for a
    /// round that never comes.
    #[test]
    fn an_action_is_heard_as_its_gun_is_built() {
        for kind in Lineup::of_every_shipped_kind().kinds() {
            let Some(weapon) = gun(kind, AUTOMATIC) else {
                continue;
            };
            let feed = match kind.sheet().belts_of_its_guns().held_in.0 {
                HeldIn::Bag => "belt",
                HeldIn::Drum => "drum",
            };
            let FireCycle::Automatic { unit, .. } = weapon.fire_cycle else {
                panic!("a machine gun fires by itself")
            };
            for (gone, case) in [(0, "in the bag"), (unit, "on others")] {
                // Fixture: a slow gun and one twice as fast, both so slow that a picture is little.
                let [slow, fast] =
                    [1.6, 0.8].map(|every_s| heard_at(kind.share(), weapon.clone(), every_s, gone));
                for heard in [&slow, &fast] {
                    let names: HashSet<_> = heard.keys().copied().collect();
                    let built = ["round", "bolt home", "bolt back", feed, case];
                    assert_eq!(names, built.into());
                    assert!(heard["bolt back"] < heard[case], "{heard:?}");
                }
                for moves in ["bolt back", feed] {
                    let [slow, fast] =
                        [&slow, &fast].map(|heard| heard[moves] - heard["bolt home"]);
                    // Each is seen to the picture.
                    assert!(
                        fast > 0.1 && (slow - 2.0 * fast).abs() < 0.04,
                        "{moves}: {slow} and {fast}"
                    );
                }
            }
        }
    }

    /// A heavier gun is heard as one from its sheet alone: louder and deeper. Mutant: every gun at
    /// size 1.
    #[test]
    fn a_heavier_gun_is_louder_and_deeper() {
        let round = |size: f32| {
            let mut studio = Studio::sounding(0);
            let (tank, weapon) = tank(&mut studio, false, AUTOMATIC);
            let mut heavy = shot(tank, &weapon, Vec3::NEG_Z * 10.0);
            heavy.blast.energy_j = law().blast_j.0.0 * size.powi(3);
            studio.app.world_mut().trigger(heavy);
            studio.roll(0.1);
            let world = studio.app.world_mut();
            let mut rounds =
                world.query_filtered::<(&SamplePlayer, &PlaybackSettings), With<Layer>>();
            let (player, settings) = rounds.single(world).unwrap();
            (player.volume.decibels(), settings.speed)
        };
        let ((light_db, light), (heavy_db, heavy)) = (round(1.0), round(2.0));
        assert!(heavy_db > light_db && heavy < light);
    }
}
