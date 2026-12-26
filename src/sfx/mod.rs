//! View-layer audio: the trigger's click, each weapon's report, and the per-tank engine loop.
//!
//! Invariant (ADR-0014): these systems subscribe to the input and simulation seams and write no
//! simulation state; the report's variant roll is view-local randomness. Mounted by the windowed
//! client compositions only: the dedicated server is built without the sound engine.
//!
//! The sound library's types stay in this folder. The rest of the game asks for a [`Click`], and the
//! player's camera wears the [`listener`]. [`graph`] is the way a sound takes, [`output`] what pulls
//! it. The design is `.agents/docs/design/sound.md`.
//!
//! No tank fact lives here. Clips, the recording's measured pop rate, cylinder count and the crank
//! band are all authored in `<tank>.tank.ron` and reach this layer on the spec-derived components
//! ([`Weapon::report_clips`], [`EngineSound`]); what stays is law: the four-stroke firing rate, the
//! exponential slew. Levels and tastes are the mix's (`assets/sfx.ron`).

use std::collections::{HashMap, hash_map::Entry};

use bevy::prelude::*;
use bevy_seedling::prelude::{
    AudioSample, PlaybackSettings, SamplePlayer, SpatialListener3D, Volume,
};

use crate::ballistics::{FireShell, STALE_FIRE_TICKS};
use crate::battle_mode::Lineup;
use crate::command::{Bindings, TankDeviceSet};
use crate::kind::Kind;
use crate::state::{GameplaySet, PlayerInputSet};
use crate::tank::{EngineSound, Muzzle, TankRoot, Weapon, WeaponIndex};
use crate::track::sim::EngineRpm;
use crate::vfx::ViewRng;

mod graph;
mod mix;
mod output;
#[cfg(test)]
mod studio;

use graph::{Engines, Hand, Reports};
use mix::mix;

/// The ears: every placed sound is heard from where the wearer stands and faces.
pub(crate) fn listener() -> impl Bundle {
    SpatialListener3D
}

/// The switch under the player's own finger, at `pitch` times its recorded one.
#[derive(Event)]
pub(crate) struct Click {
    pub(crate) pitch: f32,
}

impl Click {
    /// A press as the switch sounds.
    pub(crate) const PRESS: Self = Self { pitch: 1.0 };
}

/// The trigger click, non-spatial (it happens at the player's own hand). The one fixed clip path in
/// this layer: it is player UI feedback for a device edge, not a sound any vehicle makes.
const CLICK_CLIP: &str = "sfx/click/click_1.ogg";

pub fn plugin(app: &mut App) {
    app.add_plugins((sounds, output::plugin));
}

/// Everything up to the output, which [`studio::Studio`] takes the place of.
fn sounds(app: &mut App) {
    app.add_plugins((graph::plugin, clicks))
        .init_resource::<ViewRng>()
        .init_resource::<LastReportVariant>()
        .init_resource::<crate::assets::PresentationLoads>()
        .add_systems(PreStartup, setup_sfx_clips)
        .add_observer(on_weapon_report)
        // Attach before drive so a tank that appears this frame is already carrying an emitter.
        .add_systems(Update, (attach_engine_loops, drive_engine_speed).chain());
}

/// Every clip this layer can play, each loaded before the first frame: the click from its fixed
/// path, and what each kind of the lineup plays, keyed by asset path, so tanks that name one
/// recording share it.
#[derive(Resource)]
struct SfxClips {
    click: Handle<AudioSample>,
    tank: HashMap<String, Handle<AudioSample>>,
}

impl SfxClips {
    /// The clip a tank's data names by `path`.
    fn tank_clip(&self, path: &str) -> Handle<AudioSample> {
        (self.tank.get(path))
            .unwrap_or_else(|| {
                panic!("{path}: a tank plays it, and no kind of the lineup names it")
            })
            .clone()
    }
}

fn setup_sfx_clips(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    lineup: Res<Lineup>,
    mut required: ResMut<crate::assets::PresentationLoads>,
) {
    let root = crate::assets::asset_root();
    crate::assets::require_file(&root, CLICK_CLIP, "sfx::CLICK_CLIP");
    let click = asset_server.load(CLICK_CLIP);
    (required.0).push((CLICK_CLIP.to_owned(), click.clone().untyped()));
    let mut clips = SfxClips {
        click,
        tank: HashMap::new(),
    };
    for (path, field) in lineup.kinds().flat_map(clips_of) {
        if let Entry::Vacant(clip) = clips.tank.entry(path) {
            let path = clip.key().clone();
            crate::assets::require_file(&root, &path, &field);
            let handle: Handle<AudioSample> = asset_server.load(&path);
            required.0.push((path, handle.clone().untyped()));
            clip.insert(handle);
        }
    }
    commands.insert_resource(clips);
}

/// Every clip a tank of `kind` plays, with the field that names it. Gun reports belong to the gun
/// registry; the engine loop belongs to the tank sheet. An empty report list and an absent engine
/// sound are authored silence.
fn clips_of(kind: &Kind) -> Vec<(String, String)> {
    let mut clips = Vec::new();
    let registry = crate::guns::GunRegistry::shipped();
    for weapon in kind.sheet().weapons.values() {
        let gun = registry
            .gun(&weapon.gun)
            .expect("the bake certifies every mounted gun");
        for path in gun.report_clips() {
            clips.push((
                path.clone(),
                format!("assets/guns/{}.gun.ron report_clips", weapon.gun),
            ));
        }
    }
    if let Some(sound) = &kind.sheet().track.powertrain.transmission.engine.sound {
        clips.push((
            sound.clip.clone(),
            format!(
                "{} track.powertrain.transmission.engine.sound.clip",
                kind.file()
            ),
        ));
    }
    clips
}

/// Every click, and [`play_fire_click`] gated exactly as `command::gather_commands` is: a click
/// with the cursor released is menu input, and one while the death flow owns the device is its key,
/// not a trigger pull.
fn clicks(app: &mut App) {
    app.add_observer(on_click).add_systems(
        Update,
        play_fire_click
            .in_set(PlayerInputSet)
            .in_set(TankDeviceSet)
            .in_set(GameplaySet),
    );
}

/// [`clicks`] with a stand-in clip and no engine to play it.
#[cfg(test)]
pub(crate) fn mount_clicks(app: &mut App) {
    app.insert_resource(SfxClips {
        click: Handle::default(),
        tank: HashMap::new(),
    })
    .add_plugins(clicks);
}

/// The clicks in the world of [`mount_clicks`], where nothing ends one.
#[cfg(test)]
pub(crate) fn count_clicks(world: &mut World) -> usize {
    world.query_filtered::<(), With<Hand>>().iter(world).count()
}

/// The trigger's own click, straight off the device edge. `TankCommand::fire_primary` is a latched
/// edge a fixed tick consumes, so reading it here would click again on every frame the latch
/// survives — this reads the binding exactly as `command::gather_commands` does. It plays on every
/// physical press: the click is the switch, and the reload gate belongs to the gun.
/// The game's damage model reuses this switch click for the repair button.
fn play_fire_click(
    bindings: Res<Bindings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut commands: Commands,
) {
    if bindings.fire_primary.just_pressed(&keys, &mouse)
        || bindings.repair.just_pressed(&keys, &mouse)
    {
        commands.trigger(Click::PRESS);
    }
}

fn on_click(click: On<Click>, clips: Res<SfxClips>, mut commands: Commands) {
    commands.spawn((
        Hand,
        SamplePlayer::new(clips.click.clone())
            .with_volume(Volume::Decibels(mix().click_level_db.0)),
        PlaybackSettings::default().with_speed(click.pitch.into()),
    ));
}

/// The variant played by the last report, one deep and shared across every reporting weapon in
/// earshot — [`pick_variant`] rolls against it so no take is ever heard twice running.
#[derive(Resource, Default)]
struct LastReportVariant(Option<usize>);

/// Each weapon's report, on the same `FireShell` seam the flash rides. The firing weapon is
/// resolved from the event's own `shooter` (tank root + weapon slot) — the same lookup
/// `net::client` uses — and its authored clip list is the whole gate: a weapon with an
/// empty list is silent, and a shell with no shooter (a sandbox or test round) belongs to no
/// weapon at all.
fn on_weapon_report(
    fire: On<FireShell>,
    roots: Query<(), With<crate::tank::Tank>>,
    weapons: Query<(&Weapon, &WeaponIndex, &TankRoot), With<Muzzle>>,
    clips: Res<SfxClips>,
    mut rng: ResMut<ViewRng>,
    mut last: ResMut<LastReportVariant>,
    mut commands: Commands,
) {
    // Stale remote shot: the report's moment is long past — skip, don't play late.
    if fire.catch_up_ticks > STALE_FIRE_TICKS {
        return;
    }
    let Some(shooter) = fire.shooter else {
        return;
    };
    let mut matching = weapons.iter().filter_map(|(weapon, slot, tank)| {
        (slot.0 == shooter.weapon && tank.0 == shooter.tank).then_some(weapon)
    });
    let Some(weapon) = matching.next() else {
        assert!(
            !roots.contains(shooter.tank),
            "a live shot source has its complete authored weapon slot"
        );
        return; // A deferred presentation can outlive its despawned source; there is no emitter now.
    };
    assert!(
        matching.next().is_none(),
        "one source and slot identify exactly one weapon"
    );
    let Some(variant) = pick_variant(&mut rng, weapon.report_clips.len(), last.0) else {
        return;
    };
    last.0 = Some(variant);
    let clip = clips.tank_clip(&weapon.report_clips[variant]);
    commands.spawn((
        Reports,
        SamplePlayer::new(clip).with_volume(Volume::Decibels(mix().report_level_db.0)),
        Transform::from_translation(fire.origin),
    ));
}

/// One index into a `count`-long clip list, uniform over every take EXCEPT `last`: roll in
/// `0..count-1` and shift the result past `last`, which costs one roll and cannot repeat. `None`
/// for an empty list (a silent weapon); index 0 for a single-take list, which has no other choice
/// to make. A `last` that no longer indexes this list (a different weapon's roll) constrains
/// nothing.
fn pick_variant(rng: &mut ViewRng, count: usize, last: Option<usize>) -> Option<usize> {
    match count {
        0 => None,
        1 => Some(0),
        _ => Some(match last.filter(|&index| index < count) {
            Some(last) => {
                let roll = rng.range(0.0, (count - 1) as f32).floor() as usize;
                roll + usize::from(roll >= last)
            }
            None => rng.range(0.0, count as f32).floor() as usize,
        }),
    }
}

/// Marks a tank whose engine emitter has been attached.
#[derive(Component)]
struct EngineSfx;

/// The looping engine emitter itself — a child of the tank root, so it rides the presented pose and
/// dies with the body. It carries the law its tank's authored engine data resolves to, derived once
/// at attach.
#[derive(Component)]
struct EngineEmitter(EngineSpeedLaw);

/// Give every tank carrying an authored engine recording a looping emitter. Every tank carries the
/// public [`EngineRpm`] — the own, an opponent, a single-player one — so playback follows the
/// crank on this one code path, including a paused loop at rest; a tank whose spec authors no
/// `engine.sound` carries no [`EngineSound`] and stays silent.
fn attach_engine_loops(
    clips: Res<SfxClips>,
    tanks: Query<(Entity, &EngineSound, &EngineRpm), Without<EngineSfx>>,
    mut commands: Commands,
) {
    for (tank, sound, rpm) in &tanks {
        let law = EngineSpeedLaw::for_engine(sound);
        let clip = clips.tank_clip(&sound.clip);
        commands.entity(tank).insert(EngineSfx);
        commands.spawn((
            Engines,
            EngineEmitter(law),
            SamplePlayer::new(clip)
                .with_volume(Volume::Decibels(mix().engine_level_db.0))
                .looping(),
            PlaybackSettings::default()
                .with_playback(rpm.rpm() > 0.0)
                .with_speed(law.speed(rpm.rpm()).max(law.min).into()),
            Transform::default(),
            ChildOf(tank),
        ));
    }
}

/// Ride each emitter's playback speed toward its tank's crank speed.
fn drive_engine_speed(
    time: Res<Time>,
    tanks: Query<&EngineRpm>,
    mut emitters: Query<(&ChildOf, &EngineEmitter, &mut PlaybackSettings)>,
) {
    // Frame-rate-independent exponential approach over mix().engine_speed_tau.0.
    let blend = 1.0 - (-time.delta_secs() / mix().engine_speed_tau.0).exp();
    for (parent, emitter, mut playback) in &mut emitters {
        let rpm = tanks
            .get(parent.parent())
            .expect("`attach_engine_loops` hangs an emitter on a tank with a public crank");
        let target = f64::from(emitter.0.speed(rpm.rpm()));
        // The game's damage model: a stopped crank has no running loop. Only on a change, for each
        // `play` starts the loop again.
        if *playback.play != (target > 0.0) {
            *playback.play = target > 0.0;
        }
        if target > 0.0 {
            playback.speed += (target - playback.speed) * f64::from(blend);
        }
    }
}

/// One engine's rpm → playback-speed mapping, resolved from its authored recording and crank band.
///
///   * FOUR-STROKE FIRING RATE — a cylinder fires once every two revolutions, so the crank pops at
///     `rpm × cylinders / 2 / 60` Hz. At the idle rpm that is the rate the recording must be played
///     at, hence `anchor = pop_hz(idle) / clip_pop_hz`.
///   * A NARROWED BAND — playing at the honest rate across the whole band would tape-shift the
///     sample by the full rpm ratio; instead the ratio is raised to `ln span / ln(governed/idle)`,
///     which lands the governed crank the mix's pitch span above the idle anchor.
///   * THE BAND'S EDGES — the speed is clamped to what the law itself yields at
///     the mix's lug fraction of idle and the mix's overshoot fraction of governed, so a stalled
///     turning crank cannot slide into sub-bass and an over-revved one cannot run away.
///     A stopped crank returns zero and its emitter pauses.
#[derive(Clone, Copy)]
struct EngineSpeedLaw {
    idle_rpm: f32,
    anchor: f32,
    exponent: f32,
    min: f32,
    max: f32,
}

impl EngineSpeedLaw {
    fn for_engine(sound: &EngineSound) -> Self {
        let pop_hz = |rpm: f32| rpm * sound.cylinders as f32 / 2.0 / 60.0;
        let law = Self {
            idle_rpm: sound.idle_rpm,
            anchor: pop_hz(sound.idle_rpm) / sound.clip_pop_hz,
            exponent: mix().engine_pitch_span.0.ln() / (sound.governed_rpm / sound.idle_rpm).ln(),
            // Unbounded while the edges are being measured against the law itself.
            min: f32::NEG_INFINITY,
            max: f32::INFINITY,
        };
        Self {
            min: law.speed(mix().engine_lug_fraction.0 * sound.idle_rpm),
            max: law.speed(mix().engine_overshoot_fraction.0 * sound.governed_rpm),
            ..law
        }
    }

    /// Playback speed for this engine's loop at `rpm`.
    fn speed(&self, rpm: f32) -> f32 {
        if rpm <= 0.0 {
            return 0.0;
        }
        let ratio = rpm / self.idle_rpm;
        (self.anchor * ratio.powf(self.exponent)).clamp(self.min, self.max)
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::assets::{PresentationLoads, required_loaded};
    use crate::ballistics::ShotSource;
    use crate::settings::ScratchDir;
    use crate::spec::FireMechanism;

    fn loaded(world: &World, server: &AssetServer) -> bool {
        world.resource::<PresentationLoads>().loaded(server)
    }

    /// Every shipped kind's recordings exist, decode, and hold the loading screen until they do. One
    /// it did not wait for would leave a gun silent at the first shot.
    #[test]
    fn the_loading_screen_waits_for_every_kinds_clips() {
        let mut studio = Studio::new(0);
        studio.wait(loaded);
        let world = studio.app.world();
        let clips = 1 + world.resource::<SfxClips>().tank.len();
        assert_eq!(world.resource::<PresentationLoads>().0.len(), clips);
        assert_eq!(world.resource::<Assets<AudioSample>>().len(), clips);
    }

    /// A clip that cannot be read stops the game at its loading screen, by name, before the first
    /// shot needs it.
    #[test]
    #[should_panic(expected = "required asset `broken.ogg` failed to load")]
    fn a_broken_clip_is_refused_while_loading() {
        let root = ScratchDir::new("broken-clip");
        std::fs::create_dir_all(&root.dir).unwrap();
        std::fs::write(root.dir.join("broken.ogg"), b"not audio").unwrap();
        let mut studio = Studio::reading(&root.dir, 0);
        let server = studio.app.world().resource::<AssetServer>();
        let clip: Handle<AudioSample> = server.load("broken.ogg");
        studio.wait(|_, server| required_loaded(server, "broken.ogg", clip.id()));
    }

    /// The first shipped gun that has a report fires at `origin`, `late` ticks ago.
    fn fire(studio: &mut Studio, origin: Vec3, late: u32) {
        let world = studio.app.world_mut();
        let weapon = (world.resource::<Lineup>().kinds())
            .map(|kind| kind.sheet())
            .flat_map(|sheet| (sheet.weapons.iter()).map(move |(name, spec)| (sheet, name, spec)))
            .map(|(sheet, name, spec)| Weapon::of_sheet(sheet, name, spec).unwrap())
            .find(|weapon| !weapon.report_clips.is_empty())
            .expect("a shipped gun has a report");
        let round = weapon.rounds[0].round;
        let tank = world.spawn_empty().id();
        world.spawn((Muzzle, WeaponIndex(0), TankRoot(tank), weapon));
        let shooter = ShotSource {
            tank,
            weapon: 0,
            round: 0,
        };
        world.trigger(FireShell {
            catch_up_ticks: late,
            ..FireShell::of_round(
                &round,
                origin,
                origin,
                Dir3::NEG_Z,
                FireMechanism::Single,
                false,
                Some(shooter),
                None,
            )
        });
    }

    /// A player turns toward the gun they hear: its report comes from its muzzle's side. A shot told
    /// of too late is not played at all, for it would be a second gun. Mutants: a report placed at
    /// the listener, ears swapped, a stale one played.
    #[test]
    fn a_shot_is_heard_from_its_muzzle_or_not_at_all() {
        let heard = |origin, late| {
            let mut studio = Studio::new(100);
            studio.wait(loaded);
            fire(&mut studio, origin, late);
            peaks(&studio.roll(0.5))
        };
        let [near, far] = heard(Vec3::NEG_X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the left: {near}, {far}");
        let [far, near] = heard(Vec3::X * 30.0, 0);
        assert!(near > far && far > 0.0, "at the right: {far}, {near}");
        assert_eq!(heard(Vec3::X * 30.0, STALE_FIRE_TICKS + 1), [0.0; 2]);
    }

    /// The switch under the player's own finger sounds the same wherever the camera is. A mutant
    /// that plays it at a place in the world fails.
    #[test]
    fn a_click_is_heard_alike_in_both_ears() {
        let mut studio = Studio::new(100);
        studio.wait(loaded);
        let world = studio.app.world_mut();
        let mut camera = world.query_filtered::<&mut Transform, With<SpatialListener3D>>();
        camera.single_mut(world).unwrap().translation = Vec3::X * 100.0;
        world.trigger(Click::PRESS);
        let [left, right] = peaks(&studio.roll(0.5));
        assert!(left > 0.0);
        assert_eq!(left, right);
    }

    /// A synthetic engine, so every expectation below is arithmetic on THESE numbers rather than a
    /// constant copied out of a shipped sheet: 8 cylinders over a 500–2000 rpm band, on a recording
    /// that pops 30 times a second.
    fn fixture() -> EngineSound {
        EngineSound {
            clip: "sfx/engine/fixture.ogg".to_string(),
            clip_pop_hz: 30.0,
            cylinders: 8,
            idle_rpm: 500.0,
            governed_rpm: 2000.0,
        }
    }

    /// Idle lands the recording on the four-stroke firing rate, the governed crank the mix's span
    /// above it, and the speed rises with rpm across the band between them.
    #[test]
    fn the_governed_crank_lands_the_pitch_span_above_idle() {
        let sound = fixture();
        let law = EngineSpeedLaw::for_engine(&sound);
        let idle = law.speed(sound.idle_rpm);
        // 500 rpm × 8 cylinders / 2 / 60 = 33.333 Hz of firing over a 30 Hz recording.
        let firing = sound.idle_rpm * sound.cylinders as f32 / 2.0 / 60.0 / sound.clip_pop_hz;
        assert!((idle - firing).abs() < 1e-5, "idle {idle} against {firing}");
        let governed = law.speed(sound.governed_rpm);
        assert!(
            (governed - mix().engine_pitch_span.0 * idle).abs() < 1e-5,
            "governed {governed} is not the span over idle {idle}"
        );
        let steps = 40;
        let mut previous = idle;
        for step in 1..=steps {
            let rpm =
                sound.idle_rpm + (sound.governed_rpm - sound.idle_rpm) * step as f32 / steps as f32;
            let speed = law.speed(rpm);
            assert!(speed > previous, "speed fell at {rpm} rpm: {speed}");
            previous = speed;
        }
    }

    /// A replica of an opponent carries the public `EngineRpm` and no `TankTransmission` (owner-only
    /// on the wire): its engine loop must still be born, at the speed the law gives that rpm. A
    /// mutant that reads the crank off `TankTransmission` again leaves every opponent silent.
    #[test]
    fn a_remote_tank_without_a_transmission_rides_its_public_rpm() {
        let sound = fixture();
        let mut app = App::new();
        app.insert_resource(SfxClips {
            click: Handle::default(),
            tank: HashMap::from([(sound.clip.clone(), Handle::default())]),
        });
        for rpm in [EngineRpm(0), EngineRpm(1_234)] {
            // Fixture stopped and turning cranks.
            app.world_mut().spawn((sound.clone(), rpm));
        }
        app.world_mut()
            .run_system_once(attach_engine_loops)
            .unwrap();
        let world = app.world_mut();
        let mut emitters = world.query::<(&ChildOf, &PlaybackSettings)>();
        let mut count = 0;
        for (parent, playback) in emitters.iter(world) {
            let rpm = world.get::<EngineRpm>(parent.parent()).unwrap().rpm();
            assert_eq!(
                *playback.play,
                rpm > 0.0,
                "a stopped public crank must be born silent"
            );
            if rpm > 0.0 {
                assert_eq!(
                    playback.speed,
                    f64::from(EngineSpeedLaw::for_engine(&sound).speed(rpm)),
                    "a turning emitter is born at the public crank's speed"
                );
            }
            count += 1;
        }
        assert_eq!(count, 2, "each public crank gets one emitter");
    }

    /// A tank with the fixture engine, its recording a tone.
    fn spawn_engine(studio: &mut Studio, rpm: EngineRpm) -> Entity {
        let sound = fixture();
        let clip = studio.tone(1.0);
        let world = studio.app.world_mut();
        let mut clips = world.resource_mut::<SfxClips>();
        clips.tank.insert(sound.clip.clone(), clip);
        world.spawn((sound, rpm, Transform::default())).id()
    }

    /// The game's damage model: an engine that stops falls silent, and one that starts again is
    /// heard again: its loop is held, not ended.
    #[test]
    fn a_loop_follows_its_crank_to_rest_and_back() {
        let mut studio = Studio::new(100);
        let tank = spawn_engine(&mut studio, EngineRpm(0));
        for turning in [false, true, false, true] {
            let rpm = EngineRpm(if turning { 1_000 } else { 0 });
            studio.app.world_mut().entity_mut(tank).insert(rpm);
            studio.roll(1.0);
            let heard = peak(&studio.roll(0.2));
            assert_eq!(heard > 0.0, turning, "{rpm:?} peaks at {heard}");
        }
    }

    /// A crank that speeds up is heard to: the loop's pitch comes to the law's, and the loop runs on
    /// under it. Mutants: a pitch that stays, a loop that starts over with every change.
    #[test]
    fn a_loop_rides_its_cranks_speed() {
        let mut studio = Studio::new(0);
        let tank = spawn_engine(&mut studio, EngineRpm(500));
        let mut emitters = (studio.app.world_mut()).query::<(&EngineEmitter, &PlaybackSettings)>();
        let mut at = |studio: &mut Studio, rpm: u16| {
            let world = studio.app.world_mut();
            world.entity_mut(tank).insert(EngineRpm(rpm));
            studio.roll(10.0 * mix().engine_speed_tau.0);
            let (emitter, playback) = emitters.single(studio.app.world()).unwrap();
            let asked = f64::from(emitter.0.speed(rpm.into()));
            assert!(
                (playback.speed / asked - 1.0).abs() < 0.01,
                "at {rpm} rpm the loop plays at {}, and the law says {asked}",
                playback.speed
            );
            playback.play.id()
        };
        let started = at(&mut studio, 500);
        assert_eq!(at(&mut studio, 1_500), started);
    }

    #[test]
    fn the_band_clamps_at_the_lug_and_overshoot_fractions() {
        let sound = fixture();
        let law = EngineSpeedLaw::for_engine(&sound);
        let floor = law.speed(mix().engine_lug_fraction.0 * sound.idle_rpm);
        let ceiling = law.speed(mix().engine_overshoot_fraction.0 * sound.governed_rpm);
        // The game's damage model: a crank at rest has no running loop; a turning crank
        // stays inside the pitch band.
        assert_eq!(law.speed(0.0), 0.0);
        assert_eq!(law.speed(-100.0), 0.0);
        assert_eq!(
            law.speed(0.5 * mix().engine_lug_fraction.0 * sound.idle_rpm),
            floor
        );
        assert_eq!(
            law.speed(2.0 * mix().engine_overshoot_fraction.0 * sound.governed_rpm),
            ceiling
        );
        // The edges bracket the authored band rather than cutting into it.
        assert!(floor < law.speed(sound.idle_rpm));
        assert!(ceiling > law.speed(sound.governed_rpm));
    }

    /// A variant is never rolled twice running, and with one take excluded every other one still
    /// comes up.
    #[test]
    fn a_variant_is_never_rolled_twice_running() {
        let mut rng = ViewRng::seeded(0x5FD3_2A17);
        let count = 5;
        let mut last = None;
        for _ in 0..2_000 {
            let variant = pick_variant(&mut rng, count, last).expect("a stocked list always picks");
            assert!(variant < count, "rolled {variant} outside 0..{count}");
            assert_ne!(Some(variant), last, "the same take landed twice running");
            last = Some(variant);
        }
        let mut rng = ViewRng::seeded(0x1234_5678);
        let mut seen = [false; 5];
        for _ in 0..2_000 {
            seen[pick_variant(&mut rng, count, Some(2)).expect("a stocked list always picks")] =
                true;
        }
        assert_eq!(seen, [true, true, false, true, true]);
    }

    #[test]
    fn degenerate_lists_are_silence_and_a_single_take() {
        let mut rng = ViewRng::seeded(7);
        assert_eq!(pick_variant(&mut rng, 0, None), None);
        assert_eq!(pick_variant(&mut rng, 1, None), Some(0));
        assert_eq!(pick_variant(&mut rng, 1, Some(0)), Some(0));
        // A stale index from another weapon's longer list constrains nothing.
        assert!(pick_variant(&mut rng, 3, Some(9)).is_some_and(|variant| variant < 3));
    }
}
