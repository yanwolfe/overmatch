//! The way every sound takes. A piece of a gun's sound goes through its [`Layer`], and an engine's,
//! a running gear's or a turret's through a bus for each of its ports, where the seat takes its
//! share. The guns go on by the gun's bus, the rest of the world by the world's. The ear ([`Ear`])
//! turns both down after a loud shot, the limiter keeps the sum under full scale, and the player's
//! volume comes last. A click and the ringing pass the ear by.
//!
//! The pools stand from `Startup` on. One made by its own first sound would lose that sound's
//! effects.

use std::marker::PhantomData;

use bevy::prelude::*;
use bevy_seedling::SeedlingCorePlugin;
use bevy_seedling::context::AudioContextConfig;
use bevy_seedling::prelude::*;
use firewheel::dsp::distance_attenuation::{DistanceAttenuation, DistanceModel};
use firewheel::nodes::convolution::{ConvolutionNode, ConvolutionNodeConfig};
use firewheel::nodes::svf::{DEFAULT_Q, SvfStereoNode as Filter};

use super::breaking::beds::BedsNode;
use super::clips::Clips;
use super::ear::{Ear, Ringing};
use super::engine::synth::EngineNode;
use super::mix::{BySeat, Seat, mix};
use super::output::RATE;
use super::rounding::RoundingNode;
use super::tracks::synth::TracksNode;
use super::turret::synth::TurretNode;
use crate::checked::{Finite, Positive};
use crate::settings::Settings;
use crate::sight::SightMode;
use crate::state::AppState;
use crate::tank::Controlled;

/// The player's own hand: heard the same in both ears, wherever the camera is.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Hand;

/// The layers, each in one line: its name, how many of it sound at once, and its place in a [`Seat`].
macro_rules! layers {
    ($($(#[$doc:meta])* $layer:ident: $voices:literal, $seat:ident;)+) => {
        /// One sound that plays once: a piece of a gun's, of the loader's work, of a gear's, or of
        /// what breaks.
        #[derive(PoolLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(super) enum Layer {
            $($(#[$doc])* $layer,)+
        }

        impl Layer {
            const ALL: &[Self] = &[$(Self::$layer),+];

            /// Resolution: how many of it sound at once, a bound on what a frame of sound costs. Past
            /// it the one that has played longest gives way ([`starting_at`]), by then a tail under
            /// all the others.
            pub(super) const fn voices(self) -> usize {
                match self {
                    $(Self::$layer => $voices,)+
                }
            }

            fn through(self) -> Through {
                match self {
                    $(Self::$layer => |seat| seat.$seat,)+
                }
            }
        }
    };
}

layers! {
    // Every gun of a battle.
    /// The first milliseconds.
    Edge: 16, edge;
    /// A round going past.
    Passing: 16, edge;
    Shot: 32, shot;
    Land: 24, land;
    /// A machine gun's round, whole: at 1.1 s each (MEASURED), a gun of 850 a minute has 16 of them
    /// sounding at once (DERIVED).
    Round: 64, round;
    // The player's own tank, whose shot reaches its crew through the steel it is fired from.
    OwnEdge: 4, own_edge;
    OwnShot: 4, own_shot;
    OwnLand: 4, own_land;
    Hull: 4, hull;
    RunOut: 4, run_out;
    Breech: 4, breech;
    Case: 4, case;
    OwnRound: 32, own_round;
    /// The bolt and the feed of its machine guns.
    Action: 16, action;
    /// Their cases, falling into a bag.
    Cases: 24, cases;
    GearChange: 4, gear_change;
    Loader: 8, loader;
    /// The turret's gearing.
    Knock: 4, knock;
    /// What breaks: a wall coming down has more to it than these, and the quietest gives way.
    Breaking: 16, breaking;
}

/// What a seat lets through of one sound: dB, and the highest note in Hz.
type Through = fn(&Seat) -> (Finite, Positive);

/// Resolution: clicks at once. A finger does not get ahead of eight.
const HAND: usize = 8;
/// Resolution: how far the limiter sees ahead, and so how late every sound is, the player's own
/// click included. The library's own 50 ms is a delay a finger notices.
const LIMITER_ATTACK_S: f32 = 0.005;
/// Resolution: the limiter settles to within 1 % of its ceiling, not onto it (READ in the library);
/// this keeps that rest under full scale.
const LIMITER_HEADROOM: Volume = Volume::Decibels(0.3);
/// Resolution: the longest answer of a room the echo holds, a bound on its memory.
const ROOM_S: f64 = 1.0;
/// Resolution: changes the engine takes in one block, and as many again that name their moment. Past
/// its own bound it asks for memory in the middle of the sound, which can be heard.
const CHANGES: usize = 4_096;
const _: () = {
    let (mut layer, mut voices) = (0, 0);
    while layer < Layer::ALL.len() {
        voices += Layer::ALL[layer].voices();
        layer += 1;
    }
    // 132 voices starting at once needed between 512 and 1,024 changes (MEASURED).
    assert!(
        voices * 1_024 <= CHANGES * 132,
        "every voice of every layer may start in one block: raise CHANGES"
    );
};
/// Past hearing: everything is let through.
pub(super) const OPEN_HZ: f32 = 20_000.0;

/// The nodes that move while the game runs.
#[derive(Resource)]
pub(super) struct Desk {
    /// The volume and the filter of each sound that loses something on its way to the seat.
    seated: Vec<(Through, Entity, Entity)>,
    /// Of every engine: its exhausts, itself from inside, the weight under it.
    pub(super) engines: [Entity; 3],
    /// Of every running gear: its links, the ground, the bumps, the hull shaking.
    pub(super) tracks: [Entity; 4],
    /// Of the player's turret: what drives it with its teeth, and its ring.
    pub(super) turret: [Entity; 2],
    /// Where the beds of what breaks go in.
    pub(super) breaking: Entity,
    room: Entity,
    /// What the ear leaves of the world and of the guns, and the filter over both.
    world: Entity,
    gun: Entity,
    dull: Entity,
    ringing: Entity,
    volume: Entity,
}

const STANDS: &str = "`build` spawns the desk's nodes, and nothing ends one";

/// On a tank: what makes one of its sounds for as long as it lives, an `N`.
#[derive(Component)]
pub(super) struct Stands<N: Component> {
    pub node: Entity,
    of: PhantomData<fn(N)>,
}

pub(super) const GOES_ALONG: &str = "what `stand` puts on a tank goes when it goes";

/// On what places such a sound in the world.
#[derive(Component)]
struct Standing;

/// Puts `node` on `tank`, its first two ports heard from `at` as `place` has it, on their way to the
/// first of `buses`. Each further port has the next bus, and only of the player's own tank a sound.
/// Those have no place even from outside: from where a weight or a shake comes no ear can tell, and
/// the engine as the crew hear it is a murmur there.
pub(super) fn stand<N: Component>(
    node: N,
    tank: Entity,
    (place, at): (SpatialBasicNode, Vec3),
    buses: &[Entity],
    commands: &mut Commands,
) {
    let place = commands
        .spawn((place, Transform::from_translation(at), Standing))
        .id();
    commands.entity(place).connect(buses[0]);
    let node = commands.spawn(node).id();
    let mut ways = (commands.entity(node)).connect_with(place, &[(0, 0), (1, 1)]);
    for (port, &bus) in (2..).zip(&buses[1..]) {
        ways = ways.connect_with(bus, &[(port, 0), (port, 1)]);
    }
    let of = PhantomData;
    commands
        .entity(tank)
        .insert(Stands::<N> { node, of })
        .add_children(&[node, place]);
}

pub(super) fn plugin(app: &mut App) {
    let mut engine = AudioContextConfig::default();
    engine.0.immediate_event_capacity = CHANGES;
    engine.0.scheduled_event_capacity = CHANGES;
    app.insert_resource(engine)
        .add_plugins(SeedlingCorePlugin)
        .insert_resource(AudioGraphTemplate::Empty)
        .register_node::<Filter>()
        .register_node::<ConvolutionNode>()
        .register_node::<EngineNode>()
        .register_node::<TracksNode>()
        .register_node::<TurretNode>()
        .register_node::<BedsNode>()
        .register_simple_node::<RoundingNode>()
        .add_systems(Startup, build)
        .add_systems(
            Update,
            (
                set_volume.run_if(resource_changed::<Settings>),
                take_seat.run_if(resource_changed::<SightMode>),
                furnish_room.run_if(resource_exists::<Unfurnished>),
            ),
        )
        // After every strike of the frame, so that the ear falls under the shot that struck it, and
        // after its last sound was started. The library plays them in `Last`.
        .add_systems(
            PostUpdate,
            (
                hurt.run_if(resource_changed::<Ear>.or_else(state_changed::<AppState>)),
                sit,
                lose,
                place,
            ),
        );
}

fn lowpass(hz: f32) -> Filter {
    Filter::from_lowpass(hz, mix().filters_ring.0.0)
}

fn build(mut commands: Commands) {
    let (mix, ear) = (mix(), &mix().ear);
    let falling = |smooth_seconds| VolumeNode {
        smooth_seconds,
        ..default()
    };

    let volume = commands.spawn(VolumeNode::default()).id();
    commands.entity(volume).connect(AudioGraphOutput);
    let ringing = commands.spawn(VolumeNode::from_linear(0.0)).id();
    commands.entity(ringing).connect(volume);
    commands
        .spawn((SamplerPool(Ringing), PoolSize(1..=1)))
        .connect(ringing);

    let limiter = commands
        .spawn((
            MainBus,
            LimiterNode::new(LIMITER_ATTACK_S, mix.limiter_release_s.0.0),
            LimiterConfig {
                headroom: LIMITER_HEADROOM,
                ..default()
            },
        ))
        .id();
    commands.entity(limiter).connect(volume);
    commands
        .spawn((SamplerPool(Hand), PoolSize(HAND..=HAND)))
        .connect(limiter);
    let last = commands
        .spawn(Filter::from_highpass(
            mix.deepest_hz.0.0,
            mix.filters_ring.0.0,
        ))
        .id();
    commands.entity(last).connect(limiter);

    let dull = commands
        .spawn(Filter {
            smooth_seconds: ear.gun_falls_s.0.0,
            ..Filter::from_lowpass_x2(OPEN_HZ, DEFAULT_Q)
        })
        .id();
    commands.entity(dull).connect(last);
    let world = commands.spawn(falling(ear.world_falls_s.0.0)).id();
    let gun = commands.spawn(falling(ear.gun_falls_s.0.0)).id();
    let speakers = &mix.small_speakers.0;
    let lows = commands.spawn(lowpass(speakers.below_hz.0)).id();
    commands
        .entity(lows)
        .chain_node(RoundingNode {
            drive: speakers.drive.0,
            bias: speakers.bias.0,
            out: speakers.level.0,
        })
        .chain_node(Filter::from_highpass(
            speakers.from_hz.0,
            mix.filters_ring.0.0,
        ))
        .chain_node(lowpass(speakers.to_hz.0))
        .connect(last);
    for bus in [world, gun] {
        commands.entity(bus).connect(dull).connect(lows);
    }

    let room = commands
        .spawn((
            ConvolutionNode::default(),
            ConvolutionNodeConfig {
                max_impulse_length_seconds: ROOM_S,
                ..default()
            },
        ))
        .id();
    commands.entity(room).connect(world);
    commands.insert_resource(Unfurnished);
    let mut seated = Vec::new();
    let mut bus = |through: Through| {
        let volume = commands.spawn(VolumeNode::default()).id();
        let filter = commands.spawn(lowpass(OPEN_HZ)).id();
        commands.entity(volume).connect(filter);
        commands.entity(filter).connect(world);
        seated.push((through, volume, filter));
        volume
    };
    let engines = [
        bus(|seat| seat.exhaust),
        bus(|seat| seat.engine),
        bus(|seat| seat.weight),
    ];
    let bumps = bus(|seat| seat.bumps);
    let tracks = [
        bus(|seat| seat.links),
        bus(|seat| seat.ground),
        bumps,
        bus(|seat| seat.shake),
    ];
    let turret = [bus(|seat| seat.traverse), bus(|seat| seat.ring)];
    // What a wheel strikes, the hull rings with.
    commands.entity(bumps).connect(room);

    let (shelf_db, shelf_hz) = mix.breaking.low_shelf.0;
    let shelf = Filter::from_lowshelf(shelf_hz.0, Volume::Decibels(shelf_db.0), DEFAULT_Q);
    let breaking = commands.spawn(shelf).id();
    commands.entity(breaking).connect(world);

    let mut rounded = |ceiling| {
        let node = commands.spawn(RoundingNode::under(ceiling)).id();
        commands.entity(node).connect(gun);
        node
    };
    let edges = rounded(mix.edge_rounds_at.0.0);
    let bodies = rounded(mix.body_rounds_at.0.0);
    for &layer in Layer::ALL {
        let filter = commands.spawn(lowpass(OPEN_HZ)).id();
        match layer {
            Layer::Edge | Layer::OwnEdge | Layer::Passing => commands.entity(filter).connect(edges),
            Layer::Shot | Layer::OwnShot | Layer::Hull | Layer::Round | Layer::OwnRound => {
                commands.entity(filter).connect(bodies)
            }
            Layer::Land | Layer::OwnLand | Layer::Action | Layer::Cases => {
                commands.entity(filter).connect(gun)
            }
            Layer::GearChange | Layer::Knock => commands.entity(filter).connect(world),
            Layer::Breaking => commands.entity(filter).connect(breaking),
            Layer::Loader => commands.entity(filter).connect(world).connect(room),
            Layer::RunOut | Layer::Breech | Layer::Case => {
                commands.entity(filter).connect(gun).connect(room)
            }
        };
        let voices = layer.voices();
        let pool = commands
            .spawn((
                SamplerPool(layer),
                // The library gives a pool its volume only once it has filled it.
                VolumeNode::default(),
                PoolSize(voices..=voices),
                sample_effects![SpatialBasicNode::default(), dulled(OPEN_HZ)],
            ))
            .id();
        commands.entity(pool).connect(filter);
        seated.push((layer.through(), pool, filter));
    }
    commands.insert_resource(Desk {
        seated,
        engines,
        tracks,
        turret,
        breaking,
        room,
        world,
        gun,
        dull,
        ringing,
        volume,
    });
}

/// Where a sound in the world stands, falling as distance to the power `falls` from `within_m` on.
pub(super) fn placed(within_m: f32, falls: f32) -> SpatialBasicNode {
    SpatialBasicNode {
        panning_threshold: mix().panning.0.0,
        distance_attenuation: DistanceAttenuation {
            distance_model: DistanceModel::Exponential,
            distance_gain_factor: falls,
            reference_distance: within_m,
            // Off: the library's own takes everything above 20 Hz from a sound 200 m away.
            distance_muffle_factor: 0.0,
            ..default()
        },
        ..default()
    }
}

/// A sound of the player's own tank ([`own`]).
#[derive(Component)]
pub(super) struct Own;

/// What places a sound of the player's own tank: as `placed` says from outside, as wide as it was
/// recorded, and around them while they sit in it.
pub(super) fn own(placed: SpatialBasicNode) -> impl Bundle {
    let wide = SpatialBasicNode {
        downmix: false,
        ..placed
    };
    sample_effects![(wide, Own)]
}

/// How far to one side a sound of the player's own tank may lean.
fn own_leans(view: SightMode) -> f32 {
    match view {
        SightMode::ThirdPerson => mix().panning.0.0,
        SightMode::Gunner => 0.0,
    }
}

/// What [`stand`] placed leans and is dulled by whose it is and how far off.
fn place(
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    view: Res<SightMode>,
    tanks: Query<(&GlobalTransform, Has<Controlled>)>,
    mut places: Query<(&mut SpatialBasicNode, &ChildOf), With<Standing>>,
) {
    for (mut place, tank) in &mut places {
        let (at, own) = tanks.get(tank.parent()).expect("a tank has a place");
        let ears = (ears.single()).expect("the player's camera wears the one pair of ears");
        place.panning_threshold = if own {
            own_leans(*view)
        } else {
            mix().panning.0.0
        };
        let distance_m = at.translation().distance(ears.translation());
        // The placing node's own filter: nothing here has an edge that would hiss through it, as a
        // gun's shot does ([`dulled`]).
        place.muffle_cutoff_hz = (mix().air_dulls_hz_m.0.0 / distance_m).min(OPEN_HZ);
    }
}

/// Each sound of the player's own tank leans as their view has it, one that began in another view
/// too.
fn sit(view: Res<SightMode>, mut sounding: Query<&mut SpatialBasicNode, With<Own>>) {
    for mut place in &mut sounding {
        let leans = own_leans(*view);
        if place.panning_threshold != leans {
            place.panning_threshold = leans;
        }
    }
}

/// On the effects of a sound that loses by its own [`BySeat`], besides so many dB and what lies over
/// so many Hz.
#[derive(Component, Clone, Copy)]
struct Loses(BySeat, f32, f32);

impl Loses {
    fn volume(&self, view: SightMode) -> Volume {
        Volume::Decibels(self.0.of(view).0 + self.1)
    }

    fn lets_hz(&self, view: SightMode) -> f32 {
        self.0.of(view).1.min(self.2)
    }
}

/// What places a sound as `placed` says, that loses by its own `seats`, besides `db` and what lies
/// over `hz`.
pub(super) fn seated(
    placed: SpatialBasicNode,
    seats: BySeat,
    (db, hz): (f32, f32),
    view: SightMode,
) -> impl Bundle {
    let loses = Loses(seats, db, hz.min(OPEN_HZ));
    let place = SpatialBasicNode {
        volume: loses.volume(view),
        ..placed
    };
    let filter = Filter {
        smooth_seconds: 0.0, // As in `dulled`.
        ..Filter::from_lowpass_x2(loses.lets_hz(view), DEFAULT_Q)
    };
    sample_effects![(place, loses), (filter, loses)]
}

/// Each such sound loses as the player's view has it, one that began in another view too.
fn lose(
    view: Res<SightMode>,
    mut places: Query<(&mut SpatialBasicNode, &Loses)>,
    mut filters: Query<(&mut Filter, &Loses)>,
) {
    for (mut place, loses) in &mut places {
        let volume = loses.volume(*view);
        if place.volume != volume {
            place.volume = volume;
        }
    }
    for (mut filter, loses) in &mut filters {
        let hz = loses.lets_hz(*view);
        if filter.cutoff_hz != hz {
            filter.cutoff_hz = hz;
        }
    }
}

/// Around the player, wherever the camera is: the recording as it was made, in both its channels.
pub(super) fn around() -> SpatialBasicNode {
    SpatialBasicNode {
        downmix: false,
        ..default()
    }
}

/// What a sound far off keeps of its high notes. The placing node has a filter of its own, half as
/// steep: a far gun through it alone hisses. A gun's takes the hill's share ([`super::hill`]).
pub(super) fn dulled(hz: f32) -> Filter {
    Filter {
        // At once: a voice that glides from its last sound's filter lets the next one's edge through.
        smooth_seconds: 0.0,
        ..lowpass(hz.min(OPEN_HZ))
    }
}

/// A full pool takes its next voice from the least of its sounds, a free voice counting as 0, and
/// of equals from the one that has played the *shortest*: so a later start counts for more.
pub(super) fn starting_at(seconds: f32) -> SamplePriority {
    SamplePriority((1 + (seconds * 1e3) as i32).max(1))
}

/// The library's linear volume is itself a slider's scale: it squares it into amplitude, so half
/// way down sounds about half as loud.
fn set_volume(settings: Res<Settings>, desk: Res<Desk>, mut volumes: Query<&mut VolumeNode>) {
    volumes.get_mut(desk.volume).expect(STANDS).volume = Volume::Linear(settings.volume.factor());
}

fn take_seat(
    view: Res<SightMode>,
    desk: Res<Desk>,
    mut volumes: Query<&mut VolumeNode>,
    mut filters: Query<&mut Filter>,
    mut rooms: Query<&mut ConvolutionNode>,
) {
    let seat = mix().seats.of(*view);
    for &(through, volume, filter) in &desk.seated {
        let (level_db, highest_hz) = through(seat);
        volumes.get_mut(volume).expect(STANDS).volume = Volume::Decibels(level_db.0);
        filters.get_mut(filter).expect(STANDS).cutoff_hz = highest_hz.0;
    }
    rooms.get_mut(desk.room).expect(STANDS).wet_gain = Volume::Decibels(seat.room_db.0);
}

/// The room has no answer yet: its recording is still loading.
#[derive(Resource)]
struct Unfurnished;

/// The echo reads whole channels, which a decoded recording does not hand out: hence the copy.
fn furnish_room(
    clips: Res<Clips>,
    samples: Res<Assets<AudioSample>>,
    desk: Res<Desk>,
    mut rooms: Query<&mut ConvolutionNode>,
    mut commands: Commands,
) {
    let Some(recording) = samples.get(clips.room.first()) else {
        return;
    };
    let recording = recording.get();
    let frames = recording.len_frames() as usize;
    assert!(
        frames as f64 <= ROOM_S * f64::from(RATE.get()),
        "assets/sfx/clips.ron: room: {frames} samples are more than the {ROOM_S} s the echo holds — \
         cut the recording, or raise ROOM_S"
    );
    let mut channels = vec![vec![0.0; frames]; recording.num_channels().get()];
    let mut slices: Vec<&mut [f32]> = channels.iter_mut().map(Vec::as_mut_slice).collect();
    recording.fill_buffers(&mut slices, 0..frames, 0);
    rooms.get_mut(desk.room).expect(STANDS).impulse_response = Some(channels.into());
    commands.remove_resource::<Unfurnished>();
}

/// What the player's ears leave of it all, which is nothing while the game stands still.
fn hurt(
    ear: Res<Ear>,
    state: Res<State<AppState>>,
    settings: Res<Settings>,
    desk: Res<Desk>,
    mut volumes: Query<&mut VolumeNode>,
    mut filters: Query<&mut Filter>,
) {
    let left = ear.left();
    let of_each = [
        (desk.world, Volume::Decibels(left.world_db)),
        (desk.gun, Volume::Decibels(left.gun_db)),
        // The linear volume is squared into amplitude, and the ringing is one already.
        (
            desk.ringing,
            Volume::Linear(settings.ringing.factor() * left.ringing.sqrt()),
        ),
    ];
    for (bus, volume) in of_each {
        volumes.get_mut(bus).expect(STANDS).volume = match state.get() {
            AppState::Paused => Volume::SILENT,
            AppState::Loading | AppState::Playing => volume,
        };
    }
    filters.get_mut(desk.dull).expect(STANDS).cutoff_hz =
        OPEN_HZ.powf(1.0 - left.dulled) * mix().ear.dulls_to_hz.0.0.powf(left.dulled);
}

#[cfg(test)]
mod tests {
    use firewheel::dsp::volume::amp_to_db;

    use super::super::ear::Struck;
    use super::super::studio::{Studio, peak};
    use super::*;
    use crate::settings::VolumePercent;

    /// Seconds a gain needs to settle: past the slowest fall of an ear and the limiter's release.
    const SETTLE: f32 = 1.0;

    /// A sound on the world's bus.
    #[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
    struct OfTheWorld;

    /// A tone in `layer` for `seconds`, `level` loud, around the player.
    fn sound(studio: &mut Studio, layer: Layer, seconds: f32, level: f32) {
        let clip = studio.tone(seconds);
        studio.app.world_mut().spawn((
            layer,
            SamplePlayer::new(clip).with_volume(Volume::Decibels(amp_to_db(level))),
            sample_effects![around()],
        ));
    }

    /// A game that stands still is silent, though its engines and tracks are told nothing new, and
    /// sounds again as it goes on.
    #[test]
    fn a_paused_game_is_silent() {
        let mut studio = Studio::new(100);
        let heard = |studio: &mut Studio, state: AppState| {
            let world = studio.app.world_mut();
            world.resource_mut::<NextState<AppState>>().set(state);
            sound(studio, Layer::GearChange, 3.0, 0.1);
            sound(studio, Layer::Edge, 3.0, 0.1);
            studio.roll(SETTLE);
            peak(&studio.roll(0.5))
        };
        assert!(heard(&mut studio, AppState::Playing) > 1e-3);
        // The ringing takes a way of its own.
        let db = mix().ear.shuts_at_db.0.0;
        studio.app.world_mut().trigger(Struck { db });
        assert!(heard(&mut studio, AppState::Paused) < 1e-4);
        // Until the ear is open again.
        studio.roll(3.0);
        assert!(heard(&mut studio, AppState::Playing) > 1e-3);
    }

    /// A platoon firing at once must not clip: the player's device cuts what is over full scale
    /// into noise. Mutants: no limiter, a limiter without its headroom, bodies that are not rounded.
    #[test]
    fn a_volley_stays_under_full_scale() {
        let mut studio = Studio::new(100);
        for &layer in Layer::ALL {
            for _ in 0..layer.voices() {
                sound(&mut studio, layer, 4.0, 1.0);
            }
        }
        let loudest = peak(&studio.roll(SETTLE));
        assert!(loudest > 0.5, "the volley is heard: {loudest}");
        assert!(loudest <= 1.0, "the volley peaks at {loudest}");
    }

    /// Loud shots are rounded off: at its ceiling a shot is already bent, not cut, and ten times as
    /// loud it is hardly louder, so the boom under a sharp edge stays. Mutants: a shot wired past
    /// its rounding, one that is cut off flat.
    #[test]
    fn a_shot_is_rounded_off_at_its_ceiling() {
        let heard = |level| {
            let mut studio = Studio::new(100);
            sound(&mut studio, Layer::Shot, 4.0, level);
            studio.roll(SETTLE);
            peak(&studio.roll(0.1))
        };
        let ceiling = mix().body_rounds_at.0.0;
        // What the way there makes of a shot too quiet to be rounded.
        let gain = heard(0.01) / 0.01;
        for (straight, rounded) in [(ceiling, 1.0_f32.tanh()), (10.0 * ceiling, 1.0)] {
            // The driven copy of the lows comes on top.
            let against = heard(straight / gain) / (rounded * ceiling);
            assert!(
                (0.9..1.2).contains(&against),
                "{straight} is heard {against} times as loud as the ceiling leaves it"
            );
        }
    }

    /// A battle has more guns than voices: the sound that has played longest gives way, by then a
    /// tail. A mutant that counts them all alike ends the shot just fired and keeps the old tail.
    #[test]
    fn the_oldest_sound_gives_way_to_the_newest() {
        let mut studio = Studio::new(100);
        let tone = studio.tone(10.0);
        let mut samples = (studio.app.world_mut()).resource_mut::<Assets<AudioSample>>();
        let silence = vec![0.0_f32; 10 * RATE.get() as usize];
        let silence = samples.add(AudioSample::new(vec![silence], RATE));
        let start = |studio: &mut Studio, clip: &Handle<AudioSample>| {
            let world = studio.app.world_mut();
            let now = world.resource::<Time>().elapsed_secs();
            world.spawn((
                Layer::Breech,
                SamplePlayer::new(clip.clone()),
                starting_at(now),
                sample_effects![around()],
            ));
            studio.roll(0.05);
        };
        start(&mut studio, &tone);
        for _ in 1..Layer::Breech.voices() {
            start(&mut studio, &silence);
        }
        assert!(peak(&studio.roll(0.1)) > 0.01);
        start(&mut studio, &silence);
        studio.roll(0.1);
        assert!(peak(&studio.roll(0.1)) < 1e-4);
        start(&mut studio, &tone);
        assert!(peak(&studio.roll(0.1)) > 0.01);
    }

    /// The edge of a near shot is whole, whichever far or hidden gun was heard through its voice
    /// before, once that one has ended. The air's filter is ours, and a mutant that glides from one
    /// sound to the next dulls the edge; the placing node's is the library's, which must go on
    /// clearing it after a silence.
    #[test]
    fn a_voice_keeps_nothing_of_its_last_sound() {
        let edge = |after_a_far_one: bool| {
            let mut studio = Studio::new(100);
            let play = |studio: &mut Studio, dull_hz| {
                let clip = studio.note(4_000.0, 0.1);
                (studio.app.world_mut()).spawn((
                    Layer::Breech,
                    SamplePlayer::new(clip),
                    sample_effects![
                        SpatialBasicNode {
                            muffle_cutoff_hz: dull_hz,
                            ..around()
                        },
                        dulled(dull_hz)
                    ],
                ));
            };
            if after_a_far_one {
                for _ in 0..Layer::Breech.voices() {
                    play(&mut studio, 100.0);
                }
            }
            studio.roll(0.5);
            play(&mut studio, OPEN_HZ);
            peak(&studio.roll(0.03))
        };
        let (fresh, reused) = (edge(false), edge(true));
        assert!(
            fresh > 0.01 && (reused / fresh - 1.0).abs() < 0.05,
            "{reused} against {fresh}"
        );
    }

    /// The setting's ends: 0 is silence, not quiet, for a player who shares a room; and it follows
    /// the setting while the game runs.
    #[test]
    fn volume_zero_is_silence() {
        let mut studio = Studio::new(100);
        sound(&mut studio, Layer::Shot, 8.0, 1.0);
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.1)) > 0.1);
        studio.app.world_mut().resource_mut::<Settings>().volume = VolumePercent(0);
        studio.roll(SETTLE);
        assert_eq!(peak(&studio.roll(0.1)), 0.0);
    }

    /// Hatch shut, the run-out comes close; from outside it is a murmur, as the mix has it. A mutant
    /// that leaves the seat where it was at the start fails.
    #[test]
    fn the_seat_follows_the_view() {
        let mut studio = Studio::new(100);
        sound(&mut studio, Layer::RunOut, 8.0, 0.3);
        studio.roll(SETTLE);
        let out = peak(&studio.roll(0.1));
        studio.app.insert_resource(SightMode::Gunner);
        studio.roll(SETTLE);
        let inside = peak(&studio.roll(0.1));
        let seats = &mix().seats;
        let nearer_db =
            seats.of(SightMode::Gunner).run_out.0.0 - seats.of(SightMode::ThirdPerson).run_out.0.0;
        let heard_db = amp_to_db(inside / out);
        assert!(
            (heard_db - nearer_db).abs() < 0.5,
            "{heard_db}, not {nearer_db}"
        );
    }

    /// Inside a hull a knock is answered after it has ended. A mutant whose room never gets its
    /// recording, or is not wired to what is knocked, fails.
    #[test]
    fn the_room_answers_a_knock() {
        let after = |answers: bool| {
            let mut studio = Studio::new(100);
            studio.app.insert_resource(SightMode::Gunner);
            if answers {
                let answer = studio.tone(0.4);
                studio.app.insert_resource(Clips::of(|_| answer.clone()));
                studio.app.insert_resource(Unfurnished);
            }
            studio.roll(SETTLE);
            sound(&mut studio, Layer::Case, 0.2, 1.0);
            studio.roll(0.3);
            peak(&studio.roll(0.1))
        };
        let (bare, answered) = (after(false), after(true));
        assert!(
            answered > 0.01 && answered > 10.0 * bare,
            "{answered} against {bare}"
        );
    }

    /// A loud shot takes the high notes from the player's ears and leaves them the deep ones, far
    /// off, the guns' less far; their own switches stay as they were. Mutants: a bus the ear is not
    /// wired to, the two buses swapped, a filter that never closes.
    #[test]
    fn a_strike_takes_the_level_and_the_high_notes() {
        let lost_db = |hz, play: fn(&mut World, SamplePlayer)| {
            let mut studio = Studio::new(100);
            studio.app.world_mut().resource_mut::<Settings>().ringing = VolumePercent(0);
            let note = studio.note(hz, 8.0);
            // Quiet, so that nothing on the way rounds it off.
            let player = SamplePlayer::new(note).with_volume(Volume::Decibels(-20.0));
            play(studio.app.world_mut(), player);
            studio.roll(SETTLE);
            let before = peak(&studio.roll(0.1));
            let hardest = mix().ear.shuts_at_db.0.0;
            studio.app.world_mut().trigger(Struck { db: hardest });
            studio.roll(0.5);
            amp_to_db(before / peak(&studio.roll(0.1)))
        };
        let world = |world: &mut World, player: SamplePlayer| {
            let bus = world.resource::<Desk>().world;
            let mut commands = world.commands();
            commands.spawn(SamplerPool(OfTheWorld)).connect(bus);
            commands.spawn((OfTheWorld, player));
            world.flush();
        };
        let gun = |world: &mut World, player: SamplePlayer| {
            world.spawn((Layer::Land, player, sample_effects![around()]));
        };
        let hand = |world: &mut World, player: SamplePlayer| {
            world.spawn((Hand, player));
        };
        let ear = &mix().ear;
        let (deep, high) = (30.0, 4_000.0);
        let buses: [(fn(&mut World, SamplePlayer), f32); 2] =
            [(world, ear.world_drops_db.0.0), (gun, ear.gun_drops_db.0.0)];
        for (bus, drops_db) in buses {
            let (of_deep, of_high) = (lost_db(deep, bus), lost_db(high, bus));
            assert!(
                (of_deep - drops_db).abs() < 1.0,
                "{of_deep}, not {drops_db}"
            );
            assert!(of_high > of_deep + 30.0, "{of_high} against {of_deep}");
        }
        for hz in [deep, high] {
            assert!(lost_db(hz, hand).abs() < 0.2, "a click at {hz} Hz");
        }
    }

    /// The ringing comes with the strike, quiet, and its setting silences it.
    #[test]
    fn the_ringing_follows_its_setting() {
        let rings = |percent| {
            let mut studio = Studio::new(100);
            studio.app.world_mut().resource_mut::<Settings>().ringing = VolumePercent(percent);
            studio.roll(SETTLE);
            assert_eq!(peak(&studio.roll(0.1)), 0.0);
            let hardest = mix().ear.shuts_at_db.0.0;
            studio.app.world_mut().trigger(Struck { db: hardest });
            studio.roll(0.5);
            peak(&studio.roll(0.1))
        };
        let heard = rings(100);
        assert!(heard > 0.0 && heard < 0.05, "the ringing peaks at {heard}");
        assert_eq!(rings(0), 0.0);
    }
}
