//! What a shot sounds like. One law makes every gun's sound of pieces, from its bore, its speed and
//! its blast; the numbers are the mix's. A gun is heard from its muzzle, another's once its sound has
//! come the way. The player's own comes with the hull, the run-out, the breech and the case.
//!
//! A machine gun's round takes the same way, by a law of its own ([`super::burst`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::time::TimeSystems;
use bevy_seedling::node::DiffTimestamp;
use bevy_seedling::prelude::{
    Audio, AudioContext, AudioEvents, AudioSample, AudioTime, DurationSeconds, PlaybackSettings,
    SamplePlayer, Volume, sample_effects,
};
use firewheel::dsp::volume::{amp_to_db, db_to_amp};
use firewheel::nodes::sampler::PlayFrom;

use super::burst::{Action, Burst, behind_s};
use super::clips::{Clips, Which};
use super::ear::{Struck, peak_db};
use super::graph::{Layer, OPEN_HZ, dulled, starting_at};
use super::hearing::{Ears, PlacedNode, around, placed};
use super::hill::Hill;
use super::mix::{GunMix, Piece, mix};
use super::places::{self, Loader};
use crate::ballistics::{FireShell, FireShellOrigin, Projectile, STALE_FIRE_S, ShotSource};
use crate::flow::{Flow, FlowScoped};
use crate::kind::Kind;
use crate::sight::SightMode;
use crate::sim_tick::SIM_STEP;
use crate::spec::{FireCycle, FireMechanism};
use crate::tank::loading::OF_ITS_CYCLE;
use crate::tank::{
    Controlled, Muzzle, SimParts, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex,
    controlled_one,
};
use crate::terrain_grid::HeightGrid;
use crate::vfx::ViewRng;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<PictureAge>()
        .add_observer(on_shot)
        .add_systems(First, age.after(TimeSystems))
        .add_systems(Update, pass_by);
}

/// How long before the sound's clock was read this picture's moment is: the game stamps it as the
/// renderer ends, the library reads its own as the next picture begins. A beat that left this out
/// would stumble with every picture that takes longer than the last.
#[derive(Resource, Default)]
struct PictureAge(f32);

fn age(
    mut context: ResMut<AudioContext>,
    sound: Res<Time<Audio>>,
    picture: Res<Time<Real>>,
    mut age: ResMut<PictureAge>,
) {
    let clock = context.with(|context| context.audio_clock());
    let computed = (clock.update_instant).expect("the engine runs before the first picture");
    let picture = (picture.last_update()).expect("the game has just read its clock");
    // Either may be the later.
    let since_s = picture.duration_since(computed).as_secs_f64()
        - computed.duration_since(picture).as_secs_f64();
    age.0 = ((sound.now() - clock.seconds).0 - since_s) as f32;
}

/// Resolution: a picture at 60 a second (DERIVED), within which the library's turn comes.
const TURN_S: f32 = 0.0175;

/// How long before its start a voice goes to the library, which then starts it on its very sample:
/// a picture until the round is told of, and one until the library's turn. Under 60 pictures a
/// second a burst may lose some of its edges, and under 75 where the game and not the renderer is
/// what takes the time, for a [`PictureAge`] comes on top (DERIVED).
const AHEAD_S: f32 = 2.0 * TURN_S;

/// Resolution: a recording with this small a share of a sound is 17 dB under the other, and costs a
/// voice.
const HARDLY: f32 = 0.02;

/// One recording to play, `after_s` from now.
pub(super) struct Voice {
    pub(super) layer: Layer,
    pub(super) clip: Handle<AudioSample>,
    /// Amplitude, and playback speed.
    pub(super) level: f32,
    pub(super) speed: f32,
    pub(super) after_s: f32,
    /// For a full pool it counts as started so much later, s, or sooner.
    pub(super) outlasts_s: f32,
    /// Part of a burst, whose beat counts for more than an edge: told of late, it is heard from as
    /// far into it. Any other sound is heard whole, and sooner than its start if the library's turn
    /// might come after that.
    pub(super) on_the_beat: bool,
}

/// Where the player hears from, and what they sit in.
#[derive(SystemParam)]
pub(super) struct Player<'w, 's> {
    ears: Ears<'w, 's>,
    tank: Query<'w, 's, (Entity, &'static Kind, &'static GlobalTransform), With<Controlled>>,
    pub(super) view: Res<'w, SightMode>,
}

impl Player<'_, '_> {
    pub(super) fn ears(&self) -> Vec3 {
        self.ears.at()
    }

    fn fired(&self, source: &ShotSource) -> bool {
        self.tank.contains(source.tank)
    }

    /// They hear from inside `tank`.
    pub(super) fn sits_in(&self, tank: Entity) -> bool {
        *self.view == SightMode::Gunner && self.tank.contains(tank)
    }

    /// They hear from inside the tank whose steel was struck `at` a place. A face does not say whose it is:
    /// what is near enough to be theirs is taken for it.
    pub(super) fn sits_behind(&self, at: Vec3) -> bool {
        let reaches = |(_, kind, stands): (Entity, &Kind, &GlobalTransform)| {
            stands.translation().distance(at) < kind.body().contact_radius()
        };
        *self.view == SightMode::Gunner && self.tank.iter().any(reaches)
    }

    /// What a peak that arrives at their ears has lost to the steel around them.
    pub(super) fn hull_db(&self) -> f32 {
        match *self.view {
            SightMode::ThirdPerson => 0.0,
            // Between two tanks there is no steel around anyone.
            SightMode::Gunner => controlled_one(self.tank.single())
                .map_or(0.0, |(_, kind, _)| kind.sheet().hull_keeps_out_db.0),
        }
    }
}

/// The way of a loud sound from where it was made to the player's ears.
pub(super) struct Way {
    from: Vec3,
    pub(super) distance_m: f32,
    hill: Hill,
}

impl Way {
    pub(super) fn of(ground: &HeightGrid, from: Vec3, ears: Vec3) -> Self {
        Self {
            from,
            distance_m: from.distance(ears),
            hill: Hill::between(ground, from, ears),
        }
    }

    /// How long the sound takes, s.
    pub(super) fn takes_s(&self) -> f32 {
        self.distance_m / mix().gun.sound_speed_mps.0.0
    }

    /// What places a sound of `layer` at its start, that is let through up to `highest_hz`.
    pub(super) fn place(&self, layer: Layer, highest_hz: f32) -> impl Bundle {
        let placed = mix().gun.placed();
        let placed = match layer {
            // The land answers from beyond the hill and from this side of it.
            Layer::Land => placed,
            _ => self.hill.dulls(placed),
        };
        let air_hz = mix().air_dulls_hz_m.0.0 / self.distance_m;
        (
            Transform::from_translation(self.from),
            sample_effects![placed, dulled(air_hz.min(highest_hz))],
        )
    }
}

/// A place on a tank: a part of it, and where in that part's frame, m.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub(super) on: Entity,
    pub(super) at: Vec3,
}

/// What plays the takes, and the chance in each.
#[derive(SystemParam)]
pub(super) struct Hands<'w, 's> {
    clips: ResMut<'w, Clips>,
    pub(super) rng: ResMut<'w, ViewRng>,
    time: Res<'w, Time<Virtual>>,
    /// That of the schedule a shot is told in.
    step: Res<'w, Time>,
    sound: Res<'w, Time<Audio>>,
    age: Res<'w, PictureAge>,
    commands: Commands<'w, 's>,
}

impl Hands<'_, '_> {
    /// A recording as it was made.
    pub(super) fn take(&mut self, layer: Layer, takes: Which) -> Voice {
        Voice {
            layer,
            clip: takes(&mut self.clips).next(&mut self.rng),
            level: 1.0,
            speed: 1.0,
            after_s: 0.0,
            outlasts_s: 0.0,
            on_the_beat: false,
        }
    }

    pub(super) fn voice(&mut self, layer: Layer, takes: Which, piece: Piece, size: f32) -> Voice {
        let mut voice = self.take(layer, takes);
        voice.level = piece.level(size);
        voice.speed = piece.speed(size, self.rng.range(-1.0, 1.0));
        voice
    }

    /// The same as the `share` it has in a sound of several recordings; `None` for next to none.
    pub(super) fn part(
        &mut self,
        share: f32,
        layer: Layer,
        takes: Which,
        piece: Piece,
        size: f32,
    ) -> Option<Voice> {
        (share > HARDLY).then(|| {
            let mut voice = self.voice(layer, takes, piece, size);
            // Two recordings that share nothing add up as their powers do.
            voice.level *= share.sqrt();
            voice
        })
    }

    pub(super) fn play(&mut self, voice: Voice, place: impl Bundle) {
        self.start(voice, (), place);
    }

    /// A sound made at a `spot` of a tank, which goes along with it, and falls with distance as `placed`
    /// says.
    pub(super) fn play_at(&mut self, voice: Voice, spot: Spot, placed: PlacedNode) {
        let at = Transform::from_translation(spot.at);
        self.start(voice, ChildOf(spot.on), (at, sample_effects![placed]));
    }

    /// What rings all about the player in their own `tank`, and ends with it.
    fn play_through(&mut self, voice: Voice, tank: Entity) {
        self.start(voice, ChildOf(tank), sample_effects![around()]);
    }

    /// A sound that waits has its entity from now on, so that the end of the match, or of the tank
    /// it is `of`, takes it along before it was heard. Only for the last [`AHEAD_S`] of the wait does it
    /// hold a voice of its layer, and then nothing takes it back (READ in the library).
    fn start(&mut self, voice: Voice, of: impl Bundle, place: impl Bundle) {
        let ends = (FlowScoped(Flow::InMatch), of);
        let starts = self.sound.now() + DurationSeconds(voice.after_s.into());
        let sound = (
            voice.layer,
            SamplePlayer::new(voice.clip).with_volume(Volume::Decibels(amp_to_db(voice.level))),
            starting_at(starts.0 as f32 + voice.outlasts_s),
            place,
        );
        let settings = PlaybackSettings::default().with_speed(voice.speed.into());
        let hand_over = move |mut waits: EntityWorldMut| {
            let clock = waits.resource::<Time<Audio>>();
            let gone_s = (clock.now() - starts).0;
            // A start that lies behind the clock is never seen to end (READ in the library).
            let at_once_from_s = if voice.on_the_beat {
                (gone_s >= 0.0).then_some(gone_s)
            } else {
                (gone_s >= -f64::from(TURN_S)).then_some(0.0)
            };
            if let Some(from_s) = at_once_from_s {
                let from = PlayFrom::Seconds(from_s * settings.speed);
                waits.insert((sound, settings.with_play_from(from)));
                return;
            }
            // When a picture takes so long that the sound's thread meets the start late, the wait
            // must still come before it: without a moment of its own it comes after, and the voice
            // is never heard (READ in the library).
            let told = DiffTimestamp::new(clock);
            let mut events = AudioEvents::new(clock);
            // Without a place to play from it would be paused, and the library fades a pause out over
            // the first of the recording, which its start then lacks (READ in the library).
            let waiting = (settings.with_playback(false)).with_play_from(PlayFrom::BEGINNING);
            waiting.play_at(None, starts, &mut events);
            waits.insert((sound, waiting, events, told));
        };
        let waits = self.commands.spawn(ends).id();
        if voice.after_s <= AHEAD_S {
            self.commands.entity(waits).queue(hand_over);
        } else {
            self.later(voice.after_s - AHEAD_S, waits, hand_over);
        }
    }

    /// Strikes the player's ears in `after_s`. It is on its way like the sounds: the end of the match
    /// takes it along too.
    pub(super) fn strike(&mut self, strike: Struck, after_s: f32) {
        let on_its_way = self.commands.spawn(FlowScoped(Flow::InMatch)).id();
        self.later(after_s, on_its_way, move |mut way: EntityWorldMut| {
            way.world_scope(|world| world.trigger(strike));
            way.despawn();
        });
    }

    /// Does `act` to `entity` in `after_s`, unless it is gone by then.
    fn later(
        &mut self,
        after_s: f32,
        entity: Entity,
        act: impl FnOnce(EntityWorldMut) + Send + 'static,
    ) {
        // The engine counts from the schedule's own clock, and a fixed step's is behind the picture's.
        let behind_s = (self.time.elapsed() - self.step.elapsed()).as_secs_f32();
        let mut later = self.commands.delayed();
        (later.secs(behind_s + after_s).entity(entity)).queue_silenced(act);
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
            size: (fire.blast.energy_j / law.blast_j.0.0).cbrt(),
            bore: fire.caliber / law.bore_m.0.0,
            speed: fire.speed / law.speed_mps.0.0,
            brake: fire.blast.braked(),
        }
    }

    /// What anyone hears of it, in the layers of its edge, its body and the land's answer.
    fn report(
        &self,
        [edges, shot, land]: [Layer; 3],
        law: &GunMix,
        hands: &mut Hands,
    ) -> Vec<Voice> {
        let mut edge = hands.voice(edges, |clips| &mut clips.crack, law.edge.0, self.bore);
        edge.level *= self.speed.powf(law.edge_sharpens.0.0);
        let mut voices = vec![edge];
        if self.brake {
            let slap = law.slap.0;
            voices.push(hands.voice(edges, |clips| &mut clips.slap, slap, self.size));
        }
        let sizes @ [small, middle, big] = law.shot_sizes.0.map(|size| size.0);
        let [of_small, of_middle, of_big] = shares(self.size, sizes);
        let bodies: [(f32, f32, Which); 3] = [
            (of_small, small, |clips| &mut clips.shot_small),
            (of_middle, middle, |clips| &mut clips.shot_middle),
            (of_big, big, |clips| &mut clips.shot_big),
        ];
        for (share, recorded, takes) in bodies {
            if let Some(mut body) = hands.part(share, shot, takes, law.shot.0, self.size) {
                // Each is already as deep as its own size.
                body.speed *= law.shot.0.speed(recorded, 0.0).recip();
                voices.push(body);
            }
        }
        voices.push(hands.voice(land, |clips| &mut clips.land, law.land.0, self.size));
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
        runs.speed *= law.run_out_lasts_s.0.0 / back_s;
        let mut opens = hands.voice(
            Layer::Breech,
            |clips| &mut clips.breech_open,
            law.breech.0,
            self.size,
        );
        opens.after_s = back_s;
        let mut lands = hands.voice(Layer::Case, |clips| &mut clips.case, law.case.0, self.bore);
        lands.after_s = back_s + law.case_lands_after_s.0.0;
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

const BUILT: &str = "a tank is spawned with its parts";

/// Every gun of a battle, and the parts of every tank.
#[derive(SystemParam)]
pub(super) struct Armament<'w, 's> {
    guns: Query<
        'w,
        's,
        (
            Entity,
            &'static Weapon,
            &'static WeaponIndex,
            &'static TankRoot,
        ),
        With<Muzzle>,
    >,
    tanks: Query<'w, 's, (&'static Kind, &'static SimParts)>,
}

impl Armament<'_, '_> {
    /// How many machine guns its tank has before the one that `source` names.
    fn before(&self, source: ShotSource) -> usize {
        (self.guns.iter())
            .filter(|(_, weapon, slot, tank)| {
                tank.0 == source.tank
                    && slot.0 < source.weapon
                    && weapon.fire_cycle.mechanism() == FireMechanism::Automatic
            })
            .count()
    }

    /// The gun at `slot` of a `tank` that has one there, at its muzzle.
    fn gun(&self, tank: Entity, slot: usize) -> (Entity, &Weapon) {
        (self.guns.iter())
            .find(|(.., at, root)| at.0 == slot && root.0 == tank)
            .map(|(muzzle, weapon, ..)| (muzzle, weapon))
            .expect("a tank holds the weapon it fires and serves")
    }

    /// Where the gun at `slot` is opened and fed: at the part that is its breech; a machine gun, whose
    /// action no part names, where its bore begins. It runs back and turns as its gun does, and goes with
    /// a turret that is launched.
    pub(super) fn breech(&self, tank: Entity, slot: usize) -> Spot {
        let (muzzle, weapon) = self.gun(tank, slot);
        match weapon.fire_cycle.mechanism() {
            FireMechanism::Single => {
                let (kind, parts) = (self.tanks.get(tank)).expect(BUILT);
                let (name, at) = places::breech(kind);
                let on = parts.0[name];
                Spot { on, at }
            }
            FireMechanism::Automatic => Spot {
                on: muzzle,
                at: Vec3::Z * weapon.bore_length,
            },
        }
    }

    /// Whoever loads the gun at `slot`, and the floor they stand on, where its cases come to lie. Both are
    /// the breech of one that loads itself.
    pub(super) fn loader(&self, tank: Entity, slot: usize) -> [Spot; 2] {
        let (_, weapon) = self.gun(tank, slot);
        let (kind, parts) = (self.tanks.get(tank)).expect(BUILT);
        Loader::of(kind, &weapon.name).map_or_else(
            || [self.breech(tank, slot); 2],
            |loader| {
                let on = parts.0[loader.part];
                [loader.middle, loader.feet].map(|at| Spot { on, at })
            },
        )
    }
}

fn on_shot(
    fire: On<FireShell>,
    steps: Res<Time<Fixed>>,
    player: Player,
    ground: Res<HeightGrid>,
    armament: Armament,
    gates: Query<&WeaponGate>,
    mut hands: Hands,
) {
    // News this old brings no flash either: its sound would be a second gun.
    if fire.ago_s > STALE_FIRE_S {
        return;
    }
    let before_picture_s = fire.ago_s
        + match fire.shot_origin {
            // The step it leaves in began a while before this picture.
            FireShellOrigin::Local => {
                let into_s = fire.into_step.fraction() * SIM_STEP.dt_f64();
                (steps.overstep().as_secs_f64() - into_s) as f32
            }
            FireShellOrigin::Reconstructed => 0.0,
        };
    let law = &mix().gun;
    let gun = Gun::of(&fire, law);
    let burst = Burst::of(&fire);
    let by_player = (fire.shooter).filter(|source| player.fired(source));
    let is_own = by_player.is_some();
    let report = match fire.mechanism {
        FireMechanism::Single => {
            let layers = if is_own {
                [Layer::OwnEdge, Layer::OwnShot, Layer::OwnLand]
            } else {
                [Layer::Edge, Layer::Shot, Layer::Land]
            };
            gun.report(layers, law, &mut hands)
        }
        FireMechanism::Automatic => {
            let layer = if is_own {
                Layer::OwnRound
            } else {
                Layer::Round
            };
            vec![burst.round(layer, &mut hands)]
        }
    };
    let left_s = hands.time.elapsed_secs_f64() - f64::from(before_picture_s);
    let left_s_ago = before_picture_s + hands.age.0;
    // Seconds until it is heard, if its sound takes `way_s` to arrive.
    let heard_in = |way_s: f32| match fire.mechanism {
        FireMechanism::Single => (way_s - left_s_ago).max(0.0),
        // To keep the beat every round waits `AHEAD_S`, or its sound's way if that is longer, and its
        // gun's walk on top.
        FireMechanism::Automatic => {
            let source = fire.shooter.expect("only a gun on a tank fires bursts");
            let walked_s = behind_s(source.tank, armament.before(source), left_s);
            way_s.max(AHEAD_S) - left_s_ago + walked_s
        }
    };
    let struck = |ears: Vec3| Struck {
        db: peak_db(
            fire.blast,
            fire.direction,
            ears - fire.origin,
            player.hull_db(),
        ),
    };
    let Some(source) = by_player else {
        let way = Way::of(&ground, fire.origin, player.ears());
        let arrives_s = heard_in(way.takes_s());
        for mut voice in report {
            voice.after_s += arrives_s;
            let place = way.place(voice.layer, OPEN_HZ);
            hands.play(voice, place);
        }
        hands.strike(struck(player.ears()), arrives_s.max(0.0));
        return;
    };

    let (_, weapon) = armament.gun(source.tank, source.weapon);
    let (_, kind, _) = (player.tank.get(source.tank)).expect("it fired this shot");
    let aboard: Vec<_> = match &weapon.fire_cycle {
        FireCycle::Single(_) => {
            let hull = hands.voice(Layer::Hull, |clips| &mut clips.hull, law.hull.0, gun.size);
            // A fixed barrel has no run-out to hear, nor the breech that a run-out opens.
            let breech =
                (weapon.recoil).map(|recoil| gun.at_the_breech(recoil.home_s, law, &mut hands));
            [hull]
                .into_iter()
                .chain(breech.into_iter().flatten())
                .collect()
        }
        FireCycle::Automatic { cyclic, unit, .. } => {
            let gate = (gates.get(source.tank)).expect("a player is told their own tank's gate");
            let WeaponGateState::Belt(belt) = &gate.weapons[source.weapon] else {
                panic!("{OF_ITS_CYCLE}");
            };
            let action = Action {
                every_s: cyclic.secs(),
                held_in: kind.sheet().belts_of_its_guns().held_in.0,
                in_bag: unit - belt.rounds,
            };
            burst.at_the_action(&action, &mut hands)
        }
    };
    let starts_s = heard_in(0.0);
    for mut voice in report.into_iter().chain(aboard) {
        voice.after_s += starts_s;
        match voice.layer {
            Layer::OwnEdge | Layer::OwnShot | Layer::OwnRound => {
                let muzzle = Transform::from_translation(fire.origin);
                hands.play(voice, (muzzle, sample_effects![law.placed()]));
            }
            // The land about the player answers from all sides, and a far gun's from over there.
            Layer::OwnLand => hands.play(voice, sample_effects![around()]),
            Layer::Hull => match *player.view {
                SightMode::ThirdPerson => {
                    let hull = Spot {
                        on: source.tank,
                        at: Vec3::ZERO,
                    };
                    hands.play_at(voice, hull, law.placed());
                }
                // Whoever sits in it has all of it about them.
                SightMode::Gunner => hands.play_through(voice, source.tank),
            },
            Layer::Case => {
                let [_, floor] = armament.loader(source.tank, source.weapon);
                hands.play_at(voice, floor, law.placed());
            }
            _ => {
                let breech = armament.breech(source.tank, source.weapon);
                hands.play_at(voice, breech, law.placed());
            }
        }
    }
    // Neither this nor the sound waits for its way to the camera: a finger notices.
    hands.commands.trigger(struck(player.ears()));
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
        let (heading, sound) = (place.forward(), law.sound_speed_mps.0.0);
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
        let falls = (heard.distance_m / law.passing_within_m.0.0).powf(-law.passing_falls.0.0);
        // One that has just glanced off never flew the path that its new heading draws behind it.
        if was.distance(*heading) > GLANCED || falls < db_to_amp(CRACK_LOST_DB) {
            continue;
        }
        let mut crack = hands.voice(
            Layer::Passing,
            |clips| &mut clips.passing,
            law.passing.0,
            round.caliber() / law.bore_m.0.0,
        );
        crack.after_s = (heard.distance_m / sound - heard.left_s_ago).max(0.0);
        let place = (
            Transform::from_translation(heard.from),
            sample_effects![placed(law.passing_within_m.0.0, law.passing_falls.0.0)],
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
pub(super) mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy_seedling::prelude::{EffectOf, SpatialListener3D};

    use super::super::ear::{Ear, peak_db};
    use super::super::hill;
    use super::super::output::{BLOCK, RATE};
    use super::super::studio::{Studio, built, leads, peak, peaks};
    use super::*;
    use crate::ballistics::march_tests::{FIXTURE_88, fixture_round};
    use crate::battle_mode::Lineup;
    use crate::damage::FunctionRole;
    use crate::guns::{MuzzleBlast, MuzzleShape};
    use crate::spec::first_station;
    use crate::tank::Rig;
    use crate::track::sim::TankTransmission;

    pub(in crate::sfx) type Fits = fn(&Weapon) -> bool;
    pub(in crate::sfx) const CANNON: Fits =
        |weapon| weapon.fire_cycle.mechanism() == FireMechanism::Single && weapon.recoil.is_some();
    pub(in crate::sfx) const AUTOMATIC: Fits =
        |weapon| weapon.fire_cycle.mechanism() == FireMechanism::Automatic;

    /// The first gun of a `kind` that `fits`.
    pub(in crate::sfx) fn gun(kind: &Kind, fits: Fits) -> Option<Weapon> {
        let sheet = kind.sheet();
        (sheet.weapons.iter())
            .map(|(name, spec)| Weapon::of_sheet(sheet, name, spec).unwrap())
            .find(fits)
    }

    /// A tank at the origin with that one gun, at its muzzle, the player's own if `own`.
    pub(in crate::sfx) fn stand(
        studio: &mut Studio,
        own: bool,
        kind: Kind,
        weapon: Weapon,
    ) -> Entity {
        let world = studio.app.world_mut();
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let muzzle = kind.sheet().weapons[&weapon.name].muzzle.clone();
        let tank = (world.spawn((kind, gearbox, Transform::IDENTITY))).id();
        built(world, tank);
        let muzzle = world.get::<SimParts>(tank).unwrap().0[&muzzle];
        (world.entity_mut(muzzle)).insert((Muzzle, WeaponIndex(0), TankRoot(tank), weapon));
        if own {
            world.entity_mut(tank).insert(Controlled);
        }
        tank
    }

    /// The same of the first shipped kind that has a gun that `fits`; and that gun.
    pub(in crate::sfx) fn tank(studio: &mut Studio, own: bool, fits: Fits) -> (Entity, Weapon) {
        let (kind, weapon) = (studio.app.world().resource::<Lineup>().kinds())
            .find_map(|kind| Some((kind.share(), gun(kind, fits)?)))
            .expect("a shipped tank has such a gun");
        (stand(studio, own, kind, weapon.clone()), weapon)
    }

    /// A shot of the one gun of `tank`, from `muzzle` along -Z.
    pub(in crate::sfx) fn shot(tank: Entity, weapon: &Weapon, muzzle: Vec3) -> FireShell {
        FireShell::of_round(
            &weapon.rounds[0].round,
            muzzle,
            muzzle,
            Dir3::NEG_Z,
            weapon.fire_cycle.mechanism(),
            false,
            Some(ShotSource {
                tank,
                weapon: 0,
                round: 0,
            }),
            None,
        )
    }

    /// A tank fires a gun that `fits`, with `change` made to the shot.
    fn fire_one(
        studio: &mut Studio,
        own: bool,
        fits: Fits,
        muzzle: Vec3,
        change: impl FnOnce(&mut FireShell),
    ) -> Weapon {
        let (tank, weapon) = tank(studio, own, fits);
        let mut shot = shot(tank, &weapon, muzzle);
        change(&mut shot);
        studio.app.world_mut().trigger(shot);
        weapon
    }

    /// Between the ears of whoever is at the sight of a tank of this `kind` that stands at the origin.
    fn gunners_ears(kind: &Kind) -> Vec3 {
        let (seat, ears) = places::head(kind).expect("a shipped tank has a sight");
        let model = kind.body().geometry();
        let seat = &model.nodes[model.by_name[seat]];
        seat.root_position + seat.root_rotation * ears
    }

    /// The same of a cannon. The seconds until its barrel is home.
    fn fire(
        studio: &mut Studio,
        own: bool,
        muzzle: Vec3,
        change: impl FnOnce(&mut FireShell),
    ) -> f32 {
        let weapon = fire_one(studio, own, CANNON, muzzle, change);
        weapon.recoil.expect("it runs back").home_s
    }

    /// Fixture: a gun ten times the size of the one the ear's law starts from, which harms an ear half a
    /// second of sound away.
    fn huge(shot: &mut FireShell) {
        shot.blast.energy_j = mix().ear.peak_blast_j.0.0 * 1e3;
    }

    /// A player turns toward the gun they hear: it stands where its muzzle is. A shot told of too
    /// late is not played at all, the own one's neither, for it would be a second gun. Mutants: a
    /// report placed at the listener, ears swapped, a stale one played.
    #[test]
    fn a_shot_is_heard_from_its_muzzle_or_not_at_all() {
        let heard = |own, origin, late| {
            let mut studio = Studio::sounding(100);
            fire(&mut studio, own, origin, |shot| shot.ago_s = late);
            peaks(&studio.roll(0.5))
        };
        let [near, far] = heard(false, Vec3::NEG_X * 30.0, 0.0);
        assert!(near > far && far > 0.0, "at the left: {near}, {far}");
        let [far, near] = heard(false, Vec3::X * 30.0, 0.0);
        assert!(near > far && far > 0.0, "at the right: {far}, {near}");
        for own in [false, true] {
            let late = STALE_FIRE_S.next_up();
            assert_eq!(heard(own, Vec3::X * 30.0, late), [0.0; 2]);
        }
    }

    /// Players tell a far gun's distance by its boom, which comes after its flash; the time the
    /// news of the shot took is already gone from that. A mutant that plays it with the flash, or
    /// counts the news twice, fails, for a cannon or for a machine gun.
    #[test]
    fn a_far_gun_is_heard_when_its_sound_arrives() {
        let sound = mix().gun.sound_speed_mps.0.0;
        // Fixture: a second away, told of an eighth of a second late.
        let late = 0.125;
        let left_s = 1.0 - late;
        for fits in [CANNON, AUTOMATIC] {
            let mut studio = Studio::sounding(100);
            fire_one(&mut studio, false, fits, Vec3::NEG_Z * sound, |shot| {
                shot.shot_origin = FireShellOrigin::Reconstructed;
                shot.ago_s = late;
            });
            assert_eq!(peak(&studio.roll(left_s - 0.05)), 0.0);
            assert!(peak(&studio.roll(0.15)) > 0.0);
        }
    }

    /// Now and then a picture takes far longer than the others, and the sound runs on under it. What
    /// was to start meanwhile is heard from as far into it, and what was due within the picture whole.
    /// Mutants: a voice whose wait has no moment of its own, a cannon that waits less than the
    /// library's turn takes.
    #[test]
    fn a_picture_that_hangs_swallows_no_shot() {
        let heard = |away_s: f32, lasts_s| {
            let mut studio = Studio::hearing(|clips| &mut clips.crack, lasts_s);
            let muzzle = Vec3::NEG_Z * away_s * mix().gun.sound_speed_mps.0.0;
            // Fixture: a blast too small to set the ear ringing, which is heard too.
            fire(&mut studio, false, muzzle, |shot| shot.blast.energy_j = 1.0);
            studio.hang(0.06);
            peak(&studio.roll(0.2))
        };
        assert!(heard(0.02, 1.0) > 1e-3);
        assert!(heard(0.01, 0.02) > 1e-3);
    }

    /// The own shot strikes the player's ears at once: from outside at the camera, and through the
    /// hull at the gunner's head while they sit in it. Another's strikes when its sound arrives.
    /// Mutants: the two views swapped, a hull that keeps nothing out, ears struck with a far gun's
    /// flash.
    #[test]
    fn a_shot_strikes_the_ear_as_it_is_heard() {
        let lost = |studio: &Studio| -studio.app.world().resource::<Ear>().left().world_db;
        // Fixture: the gun whose peak the law starts from, its muzzle ahead of the tank's middle and
        // the camera behind it. It harms an ear in the tank too.
        let blast = MuzzleBlast {
            energy_j: mix().ear.peak_blast_j.0.0,
            shape: MuzzleShape::Plain,
        };
        let (muzzle, camera) = (Vec3::NEG_Z * 5.0, Vec3::Z * 8.0);
        let own = |view| {
            let mut studio = Studio::sounding(0);
            studio.app.insert_resource(view);
            let world = studio.app.world_mut();
            let mut listeners = world.query_filtered::<&mut Transform, With<SpatialListener3D>>();
            listeners.single_mut(world).unwrap().translation = camera;
            studio.roll(0.05);
            let (tank, weapon) = tank(&mut studio, true, CANNON);
            studio.roll(0.05);
            let mut shot = shot(tank, &weapon, muzzle);
            shot.blast = blast;
            studio.app.world_mut().trigger(shot);
            studio.roll(0.01);
            let kind = studio.app.world().get::<Kind>(tank).unwrap();
            let (hull_db, ears) = match view {
                SightMode::ThirdPerson => (0.0, camera),
                SightMode::Gunner => (kind.sheet().hull_keeps_out_db.0, gunners_ears(kind)),
            };
            let peak = peak_db(blast, Dir3::NEG_Z, ears - muzzle, hull_db);
            (lost(&studio), peak)
        };
        let (out, out_db) = own(SightMode::ThirdPerson);
        let (inside, inside_db) = own(SightMode::Gunner);
        // Loudness as heard halves with every 10 dB.
        let as_loud = ((inside_db - out_db) / 10.0).exp2();
        assert!(
            out > 0.0 && (inside / out - as_loud).abs() < 0.01,
            "{inside} against {out}, not {as_loud}"
        );

        let sound = mix().gun.sound_speed_mps.0.0;
        let mut studio = Studio::sounding(0);
        fire(&mut studio, false, Vec3::NEG_Z * 0.5 * sound, huge);
        studio.roll(0.4);
        assert_eq!(lost(&studio), 0.0);
        studio.roll(0.15);
        assert!(lost(&studio) > 0.0);
    }

    /// A gun behind a hill is dull; one in sight loses nothing, and the land answers both alike.
    /// Mutants: a hill that nobody asks about, one that takes from every gun, one that takes from the
    /// land's answer too.
    #[test]
    fn a_hill_dulls_the_gun_behind_it_and_not_the_land() {
        let heard = |crests: &[(f32, f32)]| {
            let mut studio = Studio::sounding(0);
            (studio.app).insert_resource(hill::tests::ground(crests));
            fire(&mut studio, false, Vec3::X * 20.0, |_| {});
            studio.roll(0.1);
            let world = studio.app.world_mut();
            (world.query::<(&PlacedNode, &EffectOf)>())
                .iter(world)
                .filter_map(|(placed, of)| {
                    let layer = world.get::<Layer>(of.0)?;
                    Some((*layer, (placed.level_db, placed.highest_hz)))
                })
                .collect::<HashMap<_, _>>()
        };
        let (open, hidden) = (heard(&[]), heard(&[(10.0, 5.0)]));
        for layer in [Layer::Edge, Layer::Shot] {
            assert_eq!(open[&layer], open[&Layer::Land], "{layer:?}");
            let ((open_db, open_hz), (hidden_db, hidden_hz)) = (open[&layer], hidden[&layer]);
            assert!(
                hidden_db < open_db && hidden_hz < open_hz,
                "{layer:?}: {hidden_db} dB, {hidden_hz} Hz"
            );
        }
        assert_eq!(open[&Layer::Land], hidden[&Layer::Land]);
    }

    /// The player's own gun is heard at once, and from its muzzle, in the tank as from outside. Its breech
    /// opens when the barrel they see is home, and its case lands after.
    /// Of another's none of that is heard, and its shot comes the way of the world outside.
    #[test]
    fn the_breech_and_the_case_are_the_own_guns_alone() {
        let lands_s = mix().gun.case_lands_after_s.0.0;
        let layers = |own| {
            let mut studio = Studio::sounding(0);
            let home_s = fire(&mut studio, own, Vec3::NEG_X * 5.0, |_| {});
            studio.layers(home_s + lands_s)
        };
        let world = [Layer::Edge, Layer::Shot, Layer::Land];
        assert_eq!(layers(false), world.into());
        let (own, breech) = (
            layers(true),
            [Layer::RunOut, Layer::Breech, Layer::Case, Layer::Hull],
        );
        assert!(breech.iter().all(|layer| own.contains(layer)), "{own:?}");

        for view in [SightMode::ThirdPerson, SightMode::Gunner] {
            // The shot alone: its breech and its hull are elsewhere.
            let mut studio = Studio::hearing(|clips| &mut clips.crack, 0.1);
            studio.app.insert_resource(view);
            fire(&mut studio, true, Vec3::NEG_X * 5.0, |_| {});
            let leads = leads(&studio.roll(0.2));
            assert!(leads < -1e-2, "{leads}");
        }

        let pieces: [(Which, f32); 2] = [
            (|clips| &mut clips.breech_open, 0.0),
            (|clips| &mut clips.case, lands_s),
        ];
        for (piece, after_home_s) in pieces {
            let mut studio = Studio::hearing(piece, 0.1);
            studio.app.insert_resource(SightMode::Gunner);
            // Fixture: a muzzle too far off to set the ear ringing, which is heard at once.
            let home_s = fire(&mut studio, true, Vec3::NEG_Z * 100.0, |_| {});
            let tape = studio.roll(home_s + after_home_s + 0.1);
            let first = (tape.iter()).position(|ears| ears[0] != 0.0);
            // The tape starts a block after the picture the shot was fired on.
            let heard_s = (first.expect("it is heard") + BLOCK) as f32 / RATE.get() as f32;
            // The limiter looks 5 ms ahead, by which every sound is late.
            let late_s = heard_s - home_s - after_home_s;
            assert!((0.0..0.01).contains(&late_s), "{late_s}");
        }
    }

    /// WHAT IS DONE AT THE GUN IS HEARD FROM THERE: its breech runs out and opens where the breech
    /// then is, its turret turned aside, and the case falls to the floor the loader stands on. From
    /// outside, the hull that rings is over there too. Mutants: the tank's middle, or the muzzle, for
    /// any of the three; a breech that stays as its turret turns; a hull that rings about the camera.
    #[test]
    fn what_is_done_at_a_gun_is_heard_from_there() {
        for kind in Lineup::of_every_shipped_kind().kinds() {
            let Some(weapon) = gun(kind, CANNON) else {
                continue;
            };
            let loader = first_station(&kind.sheet().weapons[&weapon.name].load);
            let seat = places::seat(kind, loader.expect("its crew load it")).to_owned();
            let breech = (kind.sheet().of_function(FunctionRole::Breech)).next();
            let breech = breech.unwrap().to_owned();
            let mut studio = Studio::sounding(0);
            let home_s = weapon.recoil.as_ref().unwrap().home_s;
            let tank = stand(&mut studio, true, kind.share(), weapon.clone());
            let world = studio.app.world_mut();
            let turret = world.get::<Rig>(tank).unwrap().turret;
            let mut turret = world.get_mut::<Transform>(turret).unwrap();
            turret.rotate_y(1.0);
            (studio.app.world_mut()).trigger(shot(tank, &weapon, Vec3::NEG_Z * 5.0));
            studio.roll(0.1);
            let world = studio.app.world_mut();
            let mut heard = world.query::<(&Layer, &GlobalTransform)>();
            let hull = heard.iter(world).find(|(layer, _)| **layer == Layer::Hull);
            let (_, hull) = hull.expect("the hull has a place");
            assert_eq!(hull.translation(), Vec3::ZERO);
            studio.roll(home_s + mix().gun.case_lands_after_s.0.0);

            let world = studio.app.world_mut();
            let middle = |world: &World, part: &str| {
                let model = kind.body().geometry();
                let stands = world.get::<SimParts>(tank).unwrap().0[part];
                let stands = world.get::<GlobalTransform>(stands).unwrap();
                stands.transform_point(model.nodes[model.by_name[part]].middle())
            };
            let (breech, loader) = (middle(world, &breech), middle(world, &seat));
            let heard: HashMap<_, _> = (world.query::<(&Layer, &GlobalTransform)>())
                .iter(world)
                .map(|(layer, at)| (*layer, at.translation()))
                .collect();
            for layer in [Layer::RunOut, Layer::Breech] {
                let off_m = heard[&layer].distance(breech);
                assert!(off_m < 1e-3, "{}: {layer:?}: {off_m}", kind.id());
            }
            let from_loader = heard[&Layer::Case] - loader;
            assert!(
                from_loader.xz().length() < 0.2 && from_loader.y < -0.5,
                "{}: {from_loader}",
                kind.id()
            );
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
    /// its slap, and a machine gun its round alone. Mutants: two recordings swapped, a slap for every
    /// gun.
    #[test]
    fn a_gun_sounds_by_its_size_and_its_brake() {
        let pieces = |fits, change: &dyn Fn(&mut FireShell)| {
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
                ("round", &clips.burst_shot),
            ]
            .map(|(piece, takes)| (files[&takes.first().id()].clone(), piece))
            .into();
            studio.app.insert_resource(clips);
            fire_one(&mut studio, false, fits, Vec3::NEG_Z * 10.0, change);
            studio.roll(0.1);
            let world = studio.app.world_mut();
            let mut sounding = world.query_filtered::<&SamplePlayer, With<Layer>>();
            (sounding.iter(world))
                .map(|player| pieces[&files[&player.sample.id()]])
                .collect::<HashSet<_>>()
        };
        let law = &mix().gun;
        for (size, body) in (law.shot_sizes.0.iter()).zip(["small", "middle", "big"]) {
            let energy_j = law.blast_j.0.0 * size.0.powi(3);
            let of = |shape| {
                let blast = MuzzleBlast { energy_j, shape };
                pieces(CANNON, &move |shot| shot.blast = blast)
            };
            assert_eq!(
                of(MuzzleShape::Plain),
                HashSet::from(["edge", body, "land"])
            );
            assert_eq!(
                of(MuzzleShape::MuzzleBrake),
                HashSet::from(["edge", "slap", body, "land"])
            );
        }
        assert_eq!(pieces(AUTOMATIC, &|_| {}), HashSet::from(["round"]));
    }

    /// Another's round cracks once as it passes the player; their own does not, and neither does one
    /// that a plate turned back before it came by. Mutants: the own round heard, a crack drawn along
    /// the path a round took only after its glance.
    #[test]
    fn a_round_cracks_once_as_it_passes() {
        let cracks = |own, glances: bool| {
            let mut studio = Studio::sounding(0);
            let (tank, _) = tank(&mut studio, own, CANNON);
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
    /// on its way is never heard, nor does it shut the ear. Mutants: a sound of no match, one that
    /// has a match only once it is heard, a strike that lands in the garage.
    #[test]
    fn a_matchs_guns_end_with_it() {
        let mut studio = Studio::sounding(100);
        let sound = mix().gun.sound_speed_mps.0.0;
        fire(&mut studio, false, Vec3::ZERO, |_| {});
        fire(&mut studio, false, Vec3::NEG_Z * 0.5 * sound, huge);
        assert!(peak(&studio.roll(0.2)) > 0.0);
        let mut flow = studio.app.world_mut().resource_mut::<NextState<Flow>>();
        flow.set(Flow::Lobby);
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
