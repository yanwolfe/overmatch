//! The game's damage-model view, game state only.
//!
//! The corner slot in play: the shooter's corner, each explanation of the local player's own hit
//! on another tank, told by its plan's way ([`super::plan::Way`]). One owner, one slot. The
//! player's own tank is never a turn here: the x-ray ([`xray`]) draws the live tank as its damage
//! model on the battlefield, its own presentation beside the slot, and the two show at once.
//!
//! * **What opens the corner.** An explanation in the player's store ([`ShotExplanations`]) whose
//!   audience is [`Audience::Shooter`], fired by the player's combatant (its tank, or the
//!   [`FreeShooter`] it fires as) at another, admitted by the player's corner setting
//!   ([`PenCamCorner::opens`]). A victim projection opens nothing.
//! * **When.** It opens once its world impact is drawn ([`ImpactPresence::Presented`]); one
//!   released undrawn ([`ImpactPresence::TimedOut`]) is skipped, as the slot rides on the impact
//!   the player saw. Each explanation is considered once. It opens a moment later (`hit.clock.after_s`), in which
//!   it is told off the frame ([`super::telling`]), or as soon as it is, by the replacement rule ([`Lineup`]): the
//!   newest event replaces the one on show once that one has had its own moment (`own_s`); one arriving sooner
//!   waits, and only the latest waiting is kept. A replacement keeps the frame open and crossfades
//!   ([`timeline::turn_presence`]); a replaced turn never resumes.
//! * **Which is newer.** The encounter's first contact, then its record's completion, identity
//!   breaking ties ([`Recency`]); never arrival, as the store's channel is unordered. One older
//!   than any the slot has admitted since it last held nothing, or than any admitted one still
//!   waiting on its impact, is dropped; of several presented together only the newest opens.
//! * **What it draws.** The tank the record names, as the record found it; a component the
//!   shooter's projection does not list stands whole.
//! * **Teardown.** The slot's entities exist from an arrival until the slot closes with nothing
//!   queued, a new life of that combatant (a tank's knockout or absence ends one; a free
//!   shooter's never ends), a change of the corner setting, or a [`CloseCorner`] (the network
//!   client's disconnect). Every one goes at once ([`Rig::teardown`]): the camera, lights, stage,
//!   UI and the images they own.
//!
//! In the Garage, where the slot holds nothing, the same stage draws the page of the hits taken ([`page`]).
//!
//! No input reaches the corner. While the player's tank is knocked out the slot holds nothing and
//! its rig is the kill cam's ([`killcam`]); a player firing as a free shooter has no kill cam.

mod killcam;
mod page;
mod xray;

use std::collections::BTreeSet;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

pub(crate) use self::killcam::{GameDeathScreen, KillCamGate, KillCamGateSet};
pub(crate) use self::page::button as hits_button;
pub(crate) use self::xray::XRaySubject;
use super::hud::{self, CornerImages, Glyphs};
use super::plan::{Plan, Way};
use super::stage::{self, Workshop};
use super::timeline::{self, Lineup};
use super::{Corner, CornerRig, Exhibit, Exhibits, Knobs, Showing, Surface};
use crate::damage::TankKnockedOut;
use crate::damage_cam::PenetrationReport;
use crate::damage_cam::delivery::{ExplanationKey, ImpactPresence, ShotExplanations};
use crate::damage_cam::wire::{Audience, ShotExplanation, TankLife};
use crate::kind::{Kind, Kinds};
use crate::settings::{PenCamCorner, Settings};
use crate::tank::Controlled;
use crate::{CombatantId, CombatantLife, FreeShooter};

/// The corner slot on a client composition: the stage's materials and [`wire`].
pub fn plugin(app: &mut App) {
    super::materials(app);
    wire(app);
}

/// Close the slot now and drop everything it holds.
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct CloseCorner;

/// A new connection: the store's shots are not the last match's, and neither is what the x-ray has
/// shown. Triggered by the network client with the store's reset.
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct NewMatch;

/// The pen cam's chained `Update` systems — the slot's, the kill cam's drive and the x-ray's: a
/// system that despawns a tank they may be drawing on runs after them, so nothing they queue in a
/// frame lands on a despawned entity.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PenCamSet;

/// The slot's and the x-ray's state and systems, without the materials (a headless test registers
/// the materials' assets alone).
fn wire(app: &mut App) {
    super::presentation(app);
    app.init_resource::<Slot>()
        .init_resource::<XRaySubject>()
        .init_resource::<xray::XRayState>()
        .add_observer(close)
        .add_observer(page::clear)
        .add_observer(xray::forget_shown)
        .add_systems(
            Update,
            (
                drive,
                killcam::drive.in_set(killcam::KillCamGateSet),
                killcam::give_way
                    .after(crate::state::PlayerInputSet)
                    .after(crate::overlay::OverlaySet::Toggle),
                page::drive(),
                super::present(),
                page::dress(),
                // The x-ray reads this frame's kill cam run, so after its drive.
                xray::drive,
                xray::animate,
                log_presence,
                xray::log_presence,
            )
                .chain()
                .in_set(PenCamSet),
        );
    killcam::wire(app);
}

/// Log each change of what the slot shows, on `Time<Real>` — the frame-cost stream's clock
/// (`src/frame_cost.rs`), so `scripts/perf/pencam_cost.py` can window that stream by these marks.
fn log_presence(
    (corner, exhibits): (Res<Corner>, Res<Exhibits>),
    time: Res<Time<Real>>,
    mut shown: Local<Option<(&'static str, &'static str)>>,
) {
    let now = corner.showing.map(|showing| {
        let way = match exhibits.0[showing.record].plan.way {
            Way::Cut { .. } => "Cut",
            Way::Bounce { .. } => "Bounce",
            Way::Angle { .. } => "Angle",
            Way::Outside { .. } => "Outside",
            Way::Glass { .. } => "Glass",
        };
        let surface = match showing.surface {
            Surface::Corner => "Corner",
            Surface::World(_) => "World",
            Surface::Page(..) => "Page",
        };
        (way, surface)
    });
    if now == *shown {
        return;
    }
    let t = time.elapsed_secs_f64();
    match now {
        Some((way, surface)) => {
            debug!("pen cam: the slot shows {way} on {surface} at t={t:.3} s (Time<Real>)");
        }
        None => debug!("pen cam: the slot shows nothing at t={t:.3} s (Time<Real>)"),
    }
    *shown = now;
}

/// One explanation queued for the slot.
#[derive(Clone)]
struct Queued {
    serial: usize,
    exhibit: Exhibit,
}

/// The turn on show: its serial and length, and when it started on the slot's clock.
#[derive(Clone, Copy)]
struct Turn {
    serial: usize,
    duration: f32,
    start: f32,
    /// Whether it replaced a turn still open when it started.
    replacing: bool,
}

/// An explanation's place in time for replacement: its encounter's first contact, then its
/// record's completion, its identity breaking ties. A shot's later encounter is newer whichever
/// tank it struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Recency {
    contact_tick: u32,
    completion_tick: u32,
    key: ExplanationKey,
}

impl Recency {
    fn of(key: ExplanationKey, explanation: &ShotExplanation) -> Self {
        Self {
            contact_tick: explanation.contact_tick,
            completion_tick: explanation.completion_tick,
            key,
        }
    }
}

/// What the slot holds between frames.
#[derive(Resource, Default)]
pub(crate) struct Slot {
    /// The player's tank life the slot serves.
    life: Option<TankLife>,
    /// The setting it admits by.
    admits: Option<PenCamCorner>,
    /// Every stored explanation already considered.
    seen: BTreeSet<ExplanationKey>,
    lineup: Lineup<Queued>,
    /// The newest explanation admitted to the lineup since the slot last held nothing.
    newest: Option<Recency>,
    serials: usize,
    turn: Option<Turn>,
    /// Virtual seconds at the slot's clock zero, while it holds anything.
    epoch: Option<f64>,
    /// Whether the inset camera, its lights and the corner's UI exist.
    rigged: bool,
}

impl Slot {
    /// Seconds on the slot's clock, starting it at zero if it is stopped.
    fn clock(&mut self, time: &Time) -> f32 {
        let epoch = *self.epoch.get_or_insert(time.elapsed_secs_f64());
        (time.elapsed_secs_f64() - epoch) as f32
    }

    /// Drop every queued and shown turn and the slot's clock.
    fn reset(&mut self) {
        self.lineup.clear();
        self.newest = None;
        self.turn = None;
        self.epoch = None;
    }

    /// [`Self::reset`], and consider none of `store`'s explanations again, those still waiting on
    /// their impact included.
    fn forget(&mut self, store: Option<&ShotExplanations>) {
        self.reset();
        self.seen = store
            .map(|store| store.iter().map(|(key, _)| *key).collect())
            .unwrap_or_default();
    }
}

/// The corner's entities and the presentation resources they feed.
#[derive(SystemParam)]
pub(crate) struct Rig<'w, 's> {
    commands: Commands<'w, 's>,
    kinds: Res<'w, Kinds>,
    shop: Workshop<'w>,
    corner: ResMut<'w, Corner>,
    exhibits: ResMut<'w, Exhibits>,
    entities: Query<'w, 's, (Entity, Option<&'static ChildOf>), With<CornerRig>>,
    rigged: Query<'w, 's, (), With<CornerRig>>,
}

impl Rig<'_, '_> {
    /// The tank that a decoded record calls `vehicle`.
    fn kind(&self, vehicle: &str) -> &Kind {
        (self.kinds.named(vehicle))
            .expect("a record decodes against the vocabulary of this build's own kinds")
    }

    /// Begin to tell `report` by `plan`, on the tank that a decoded record calls `vehicle`.
    fn exhibit(&self, vehicle: &str, report: &PenetrationReport, plan: Plan) -> Exhibit {
        Exhibit::begin(self.kind(vehicle), report, plan)
    }

    /// Spawn the inset, its lights, the stage and the corner's UI, where they are not.
    fn ready(&mut self, state: &mut Slot) {
        if !state.rigged {
            stage::spawn(&mut self.commands, &mut self.shop);
            hud::spawn_corner(&mut self.commands, self.shop.images());
            state.rigged = true;
        }
    }

    fn teardown(&mut self, state: &mut Slot) {
        self.clear();
        state.rigged = false;
    }

    /// Despawn every entity of the corner and drop every image and resource it holds. One under
    /// another of the corner's goes with it.
    fn clear(&mut self) {
        for (entity, parent) in &self.entities {
            if parent.is_none_or(|parent| !self.rigged.contains(parent.parent())) {
                self.commands.entity(entity).despawn();
            }
        }
        self.commands.remove_resource::<CornerImages>();
        self.commands.remove_resource::<Glyphs>();
        self.corner.set_if_neq(Corner::default());
        self.exhibits.0.clear();
    }
}

/// The player's tank, who it is this life; and the [`FreeShooter`] the player fires as, where it
/// fires as one.
#[derive(SystemParam)]
struct Player<'w, 's> {
    tank: Query<
        'w,
        's,
        (
            &'static CombatantId,
            &'static CombatantLife,
            Has<TankKnockedOut>,
        ),
        With<Controlled>,
    >,
    free: Query<'w, 's, (&'static CombatantId, &'static CombatantLife), With<FreeShooter>>,
}

impl Player<'_, '_> {
    /// The tank's life, while it has one and is not knocked out.
    fn life(&self) -> Option<TankLife> {
        let (&combatant, &life, knocked_out) = crate::tank::controlled_one(self.tank.single())?;
        (!knocked_out).then_some(TankLife { combatant, life })
    }

    /// The combatant whose shots the corner shows: the [`FreeShooter`] the player fires as, where
    /// there is one, or the tank's [`Self::life`] when free-shooter possession is absent.
    fn shooter(&self) -> Option<TankLife> {
        if self.free.is_empty() {
            return self.life(); // No free-shooter possession: use the controlled tank's life.
        }
        let (&combatant, &life) = self
            .free
            .single()
            .expect("the game's damage-model player source declares at most one free shooter");
        Some(TankLife { combatant, life })
    }
}

fn close(
    _close: On<CloseCorner>,
    mut state: ResMut<Slot>,
    store: Option<Res<ShotExplanations>>,
    mut rig: Rig,
) {
    rig.teardown(&mut state);
    state.forget(store.as_deref());
}

/// Queue each newly presented explanation the slot admits, run the replacement rule on the slot's
/// clock, keep the rig for what is on show and write the corner.
fn drive(
    time: Res<Time>,
    mut state: ResMut<Slot>,
    store: Option<Res<ShotExplanations>>,
    settings: Option<Res<Settings>>,
    player: Player,
    mut knobs: ResMut<Knobs>,
    mut rig: Rig,
) {
    let settings = settings.as_deref().copied().unwrap_or_default();
    let reduce_motion = settings.reduce_motion.on();
    if knobs.reduce_motion != reduce_motion {
        knobs.reduce_motion = reduce_motion;
    }
    let store = store.as_deref();
    let life = player.shooter();
    let admits = settings.pen_cam_corner;
    if life != state.life || Some(admits) != state.admits {
        if state.rigged {
            rig.teardown(&mut state);
        }
        state.forget(store);
        state.life = life;
        state.admits = Some(admits);
    }
    let Some(me) = state.life else {
        return;
    };

    // Every newly presented explanation the slot admits, and the floor no admission may fall
    // below: the newest admitted since the slot last held nothing, or still waiting on its impact.
    let mut presented = Vec::new();
    let mut floor = state.newest;
    if let Some(store) = store {
        let stored: BTreeSet<ExplanationKey> = store.iter().map(|(key, _)| *key).collect();
        state.seen.retain(|key| stored.contains(key));
        for (key, entry) in store.iter() {
            if state.seen.contains(key) {
                continue;
            }
            let explanation = &entry.explanation;
            let fired = explanation.audience == Audience::Shooter
                && explanation.shot.combatant == me.combatant
                && explanation.struck.combatant != me.combatant;
            let Some(vehicle) = entry.report.vehicle.clone().filter(|_| fired) else {
                state.seen.insert(*key);
                continue;
            };
            let admitted = settings.pen_cam_corner.opens(entry.report.impact.verdict);
            let recency = Recency::of(*key, explanation);
            match entry.presence {
                ImpactPresence::Pending => {
                    if admitted {
                        floor = floor.max(Some(recency));
                    }
                    continue;
                }
                ImpactPresence::TimedOut => {}
                ImpactPresence::Presented if admitted => {
                    presented.push((recency, entry, vehicle));
                }
                ImpactPresence::Presented => {}
            }
            state.seen.insert(*key);
        }
    }
    // Newest first: of explanations presented together only the newest opens.
    presented.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (recency, entry, vehicle) in presented {
        if floor.is_some_and(|floor| recency < floor) {
            continue;
        }
        let exhibit = rig.exhibit(&vehicle, &entry.report, Plan::new(&entry.report));
        let now = state.clock(&time);
        state.serials += 1;
        state.newest = Some(recency);
        floor = Some(recency);
        let serial = state.serials;
        let opens = now + timeline::clock().after_s.0.0;
        state.lineup.arrive(Queued { serial, exhibit }, opens);
    }

    let Some(epoch) = state.epoch else {
        return;
    };
    let now = (time.elapsed_secs_f64() - epoch) as f32;
    state.lineup.advance(now, |_, _| {});
    let current = (state.lineup.current())
        .filter(|(queued, start)| now - start <= queued.exhibit.pace.long)
        .map(|(queued, start)| (queued.clone(), start));
    if current.is_none() && !state.lineup.pending() {
        rig.teardown(&mut state);
        state.reset();
        return;
    }
    rig.ready(&mut state);
    match current {
        // It waits until it is told, and the turn before it plays on.
        Some((queued, _)) if queued.exhibit.telling.told().is_none() => {
            state.lineup.hold_until(now);
        }
        Some((Queued { serial, exhibit }, start))
            if state.turn.is_none_or(|shown| shown.serial != serial) =>
        {
            state.turn = Some(Turn {
                serial,
                duration: exhibit.pace.long,
                start,
                replacing: rig.corner.showing.is_some(),
            });
            rig.exhibits.0 = vec![exhibit];
        }
        Some(_) | None => {}
    }
    let shown = (state.turn).filter(|turn| now - turn.start <= turn.duration);
    let corner = shown.map_or_else(Corner::default, |turn| {
        let c = now - turn.start;
        let (opacity, scale, fading) = timeline::turn_presence(c, turn.duration, turn.replacing);
        Corner {
            showing: Some(Showing {
                record: 0,
                turn: turn.serial,
                c,
                opacity,
                scale,
                surface: Surface::Corner,
            }),
            fading,
        }
    });
    rig.corner.set_if_neq(corner);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use bevy::render::storage::ShaderBuffer;

    use super::*;
    use crate::command::Bindings;
    use crate::damage_cam::ShotVerdict;
    use crate::damage_cam::delivery::tests::{SHOOTER, STRUCK, recorded, report, vocabulary};
    use crate::damage_cam::pen_cam::form::Forms;
    use crate::damage_cam::pen_cam::light::LightMaterial;
    use crate::damage_cam::pen_cam::material::BodyMaterial;
    use crate::damage_cam::pen_cam::stage::StageCamera;
    use crate::damage_cam::pen_cam::timeline::{Pace, clock};
    use crate::damage_cam::wire::{BuiltExplanation, ShotVocabulary};
    use crate::kind::Kind;
    use crate::tank_viewer::{DrawnAsMet, Standing};

    /// The test's frame step (s), a 30 Hz frame: fixture data.
    pub(super) const STEP_S: f32 = 1.0 / 30.0;

    /// The corner's systems over a headless app, the player's tank (the shooter's combatant, of the
    /// fixture kind), tanks drawn as nothing, an empty store, an idle keyboard and mouse, no turret
    /// pivot, empty collider trees and bevy's shared default image ([`default_image_kept`]), one
    /// frame run.
    fn corner_app(settings: Settings) -> (App, Entity) {
        corner_app_with(settings, |_| {}, |_, _| {})
    }

    /// [`corner_app`] with `mount` run among its plugins, before the app finishes, and `world`
    /// given the app and the player's tank before the first frame.
    pub(super) fn corner_app_with(
        settings: Settings,
        mount: impl FnOnce(&mut App),
        world: impl FnOnce(&mut App, Entity),
    ) -> (App, Entity) {
        let mut app = App::new();
        app.set_error_handler(bevy::ecs::error::match_severity);
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            TransformPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
        ));
        mount(&mut app);
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app.insert_resource(crate::kind::shipped().share())
            .insert_resource(Forms::blank())
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<ShaderBuffer>()
            .init_asset::<BodyMaterial>()
            .init_asset::<LightMaterial>()
            .init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .init_resource::<ShotExplanations>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Bindings>()
            .init_resource::<avian3d::collider_tree::ColliderTrees>()
            .insert_resource(settings);
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(&Handle::<Image>::default(), Image::default())
            .unwrap();
        wire(&mut app);
        let player = app
            .world_mut()
            .spawn((
                SHOOTER,
                CombatantLife(0),
                Controlled,
                crate::kind::fixture().share(),
            ))
            .id();
        world(&mut app, player);
        app.update();
        (app, player)
    }

    /// The game's damage-model view fixture must resume a routed system panic; otherwise a
    /// broken invariant in a corner system can leave the fixture's later assertions green.
    #[test]
    #[should_panic(expected = "fixture routed panic")]
    fn the_corner_resumes_routed_panics() {
        drop(corner_app_with(
            Settings::default(),
            |app| {
                app.add_systems(Update, || panic!("fixture routed panic"));
            },
            |_, _| {},
        ));
    }

    /// How long `report`'s corner runs.
    pub(super) fn corner_length(report: &PenetrationReport) -> f32 {
        Pace::of(&Plan::new(report)).long
    }

    /// `name`'s record fired by the shooter at the struck tank's first life on `fire_tick`: the
    /// shooter's projection, the victim's, and the vocabulary they decode against.
    fn explained(
        name: &str,
        fire_tick: u32,
    ) -> (
        ShotExplanation,
        ShotExplanation,
        ShotVocabulary,
        PenetrationReport,
    ) {
        encounter(name, fire_tick, STRUCK, fire_tick + 1, 0)
    }

    /// [`explained`] for an encounter of the shot fired on `fire_tick` with `struck`'s first life,
    /// opened on `contact_tick`, drawn at the shot's outcome `outcome`.
    fn encounter(
        name: &str,
        fire_tick: u32,
        struck: CombatantId,
        contact_tick: u32,
        outcome: u32,
    ) -> (
        ShotExplanation,
        ShotExplanation,
        ShotVocabulary,
        PenetrationReport,
    ) {
        hit(name, SHOOTER, fire_tick, struck, contact_tick, outcome)
    }

    /// `name`'s record of another tank's round fired on `fire_tick` striking the player's first
    /// life (the [`SHOOTER`] combatant) a tick later: the shooter's projection, the player's, and
    /// the vocabulary.
    fn incoming(
        name: &str,
        fire_tick: u32,
    ) -> (
        ShotExplanation,
        ShotExplanation,
        ShotVocabulary,
        PenetrationReport,
    ) {
        hit(name, STRUCK, fire_tick, SHOOTER, fire_tick + 1, 0)
    }

    /// [`encounter`] by `shooter`'s round.
    fn hit(
        name: &str,
        shooter: CombatantId,
        fire_tick: u32,
        struck: CombatantId,
        contact_tick: u32,
        outcome: u32,
    ) -> (
        ShotExplanation,
        ShotExplanation,
        ShotVocabulary,
        PenetrationReport,
    ) {
        let report = report(name);
        let vocabulary = vocabulary(&report);
        let struck = TankLife {
            combatant: struck,
            life: CombatantLife(0),
        };
        let mut recorded = recorded(&report, shooter, fire_tick, struck);
        recorded.contact_tick = contact_tick;
        recorded.completion_tick = contact_tick + 2;
        recorded.outcome = Some(outcome);
        let built = BuiltExplanation::build(&vocabulary, &recorded).unwrap();
        let mut projections = built.projections().into_iter().map(|(_, e)| e);
        let victim = projections.next().unwrap();
        let shooter = projections.next().unwrap();
        assert_eq!(shooter.audience, Audience::Shooter);
        assert_ne!(victim.audience, Audience::Shooter);
        (shooter, victim, vocabulary, report)
    }

    /// Store `explanation` with its impact drawn.
    pub(super) fn receive(
        app: &mut App,
        explanation: ShotExplanation,
        vocabulary: &ShotVocabulary,
    ) {
        let now = app.world().resource::<Time>().elapsed_secs_f64();
        app.world_mut()
            .resource_mut::<ShotExplanations>()
            .receive_drawn(explanation, vocabulary, now);
    }

    /// Whether bevy's shared image, the one `ImagePlugin` keeps at `Handle::default()` for
    /// untextured UI, is still stored.
    pub(super) fn default_image_kept(app: &App) -> bool {
        app.world()
            .resource::<Assets<Image>>()
            .contains(&Handle::<Image>::default())
    }

    /// One fixture frame for presentation and wall-clock device input.
    pub(super) fn step(app: &mut App) {
        step_by(app, STEP_S);
    }

    /// Advance both presentation and input clocks by the same fixture frame duration.
    pub(super) fn step_by(app: &mut App, seconds: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(seconds));
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs_f32(seconds));
        app.update();
        settle(app);
    }

    /// Wait until every record that `app` holds is told: the fixture's clock does not run while one is, as the
    /// game's does, so how fast this machine is decides nothing.
    fn settle(app: &App) {
        let world = app.world();
        let queued = world
            .resource::<Slot>()
            .lineup
            .all()
            .map(|queued| &queued.exhibit);
        let shown = world.resource::<Exhibits>().0.iter();
        let over = world.resource::<xray::XRayState>().exhibit();
        let begun = std::time::Instant::now();
        for exhibit in queued.chain(shown).chain(over) {
            while exhibit.telling.told().is_none() {
                assert!(begun.elapsed() < Duration::from_secs(120), "never told");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// The corner's entities, inset cameras and every entity but the resources', in that order.
    pub(super) fn census(app: &mut App) -> (usize, usize, usize) {
        let world = app.world_mut();
        let rig = world
            .query_filtered::<(), With<CornerRig>>()
            .iter(world)
            .count();
        let insets = world
            .query_filtered::<(), With<StageCamera>>()
            .iter(world)
            .count();
        let all = world
            .query_filtered::<(), Without<bevy::ecs::resource::IsResource>>()
            .iter(world)
            .count();
        (rig, insets, all)
    }

    /// Whether the corner's camera draws.
    pub(super) fn corner_draws(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&Camera, With<StageCamera>>();
        cameras.iter(world).any(|camera| camera.is_active)
    }

    /// Run `seconds` of frames, collecting each shown turn and the verdict it shows; at most one inset at a time.
    fn run(app: &mut App, seconds: f32) -> Vec<(usize, ShotVerdict)> {
        let mut shown = Vec::new();
        for _ in 0..(seconds / STEP_S).ceil() as usize {
            step(app);
            assert!(census(app).1 <= 1, "never two corners");
            assert!(
                app.world().resource::<Exhibits>().0.len() <= 1,
                "never two surfaces"
            );
            let showing = app.world().resource::<Corner>().showing;
            assert_eq!(corner_draws(app), showing.is_some(), "it draws what shows");
            if let Some(showing) = showing {
                assert_eq!(showing.surface, Surface::Corner);
                let plan = &app.world().resource::<Exhibits>().0[showing.record].plan;
                let turn = (showing.turn, plan.verdict);
                if shown.last() != Some(&turn) {
                    shown.push(turn);
                }
            }
        }
        shown
    }

    /// The player's shooter explanation opens exactly one corner, for its
    /// record's corner length, then closes it and leaves nothing of it.
    #[test]
    fn a_shooter_explanation_opens_one_corner_and_closes_it() {
        for name in ["s1_through_crew", "s2_stopped_mantlet", "s3_ricochet"] {
            let (mut app, _) = corner_app(Settings::default());
            let (shooter, _, vocabulary, report) = explained(name, 1200);
            receive(&mut app, shooter, &vocabulary);
            let duration = corner_length(&report);
            let mut frames = 0;
            let mut shown = Vec::new();
            for _ in 0..((duration + 1.0) / STEP_S) as usize {
                step(&mut app);
                if let Some(showing) = app.world().resource::<Corner>().showing {
                    frames += 1;
                    if shown.last() != Some(&showing.turn) {
                        shown.push(showing.turn);
                    }
                    assert_eq!(census(&mut app).1, 1, "{name}: one inset");
                }
            }
            assert_eq!(shown.len(), 1, "{name}: one turn");
            let shown_s = frames as f32 * STEP_S;
            assert!(
                (shown_s - duration).abs() <= 2.0 * STEP_S,
                "{name}: shown {shown_s} s of {duration} s"
            );
            assert!(app.world().resource::<Corner>().showing.is_none());
            assert_eq!(census(&mut app).0, 0, "{name}: nothing of the corner left");
        }
    }

    /// `Off` opens nothing; `Through only` opens the penetration and not the non-penetration.
    #[test]
    fn the_setting_admits_by_verdict() {
        let off = Settings {
            pen_cam_corner: PenCamCorner::Off,
            ..Settings::default()
        };
        let (mut app, _) = corner_app(off);
        let (shooter, _, vocabulary, _) = explained("s1_through_crew", 1200);
        let staged = census(&mut app);
        receive(&mut app, shooter, &vocabulary);
        assert!(run(&mut app, 2.0).is_empty());
        assert_eq!(census(&mut app), staged, "nothing spawned");

        let through = Settings {
            pen_cam_corner: PenCamCorner::ThroughOnly,
            ..Settings::default()
        };
        let (mut app, _) = corner_app(through);
        let (pen, _, pen_vocabulary, _) = explained("s1_through_crew", 1300);
        let (stopped, _, stopped_vocabulary, _) = explained("s2_stopped_mantlet", 1200);
        receive(&mut app, stopped, &stopped_vocabulary);
        receive(&mut app, pen, &pen_vocabulary);
        let shown: Vec<ShotVerdict> = run(&mut app, 6.0).into_iter().map(|(_, v)| v).collect();
        assert_eq!(shown, [ShotVerdict::Penetration]);
    }

    /// A victim's projection never opens the corner: the slot admits no victim turn, whether the
    /// struck tank is the player's own or another's.
    #[test]
    fn the_victims_projection_never_opens_the_corner() {
        for combatant in [STRUCK, SHOOTER] {
            let (mut app, player) = corner_app(Settings::default());
            app.world_mut().entity_mut(player).insert(combatant);
            app.update();
            let (_, victim, vocabulary, _) = explained("s1_through_crew", 1200);
            receive(&mut app, victim, &vocabulary);
            assert!(run(&mut app, 4.0).is_empty(), "{combatant:?}");
        }
    }

    /// A new life of the player's tank, no tank, and a disconnect each tear an open corner down:
    /// no entity, camera or image of it left.
    #[test]
    fn a_respawn_or_disconnect_mid_corner_leaves_nothing() {
        for ending in 0..3 {
            let (mut app, player) = corner_app(Settings::default());
            let (_, _, entities) = census(&mut app);
            let images = app.world().resource::<Assets<Image>>().len();
            let (shooter, _, vocabulary, _) = explained("s1_through_crew", 1200);
            receive(&mut app, shooter, &vocabulary);
            assert!(!run(&mut app, 1.0).is_empty(), "the corner opened");
            assert!(census(&mut app).0 > 0);
            let entities = match ending {
                0 => {
                    app.world_mut().entity_mut(player).insert(CombatantLife(1));
                    entities
                }
                1 => {
                    app.world_mut().despawn(player);
                    entities - 1
                }
                _ => {
                    app.world_mut().trigger(CloseCorner);
                    entities
                }
            };
            for _ in 0..3 {
                step(&mut app);
            }
            assert!(app.world().resource::<Corner>().showing.is_none());
            assert_eq!(census(&mut app), (0, 0, entities), "ending {ending}");
            assert_eq!(app.world().resource::<Assets<Image>>().len(), images);
            assert!(!app.world().contains_resource::<CornerImages>());
            assert!(!app.world().contains_resource::<Glyphs>());
            // The explanation already shown never reopens.
            assert!(run(&mut app, 2.0).is_empty(), "ending {ending}");
        }
    }

    /// An explanation waits for its impact, across a corner closing; one released undrawn never
    /// opens.
    #[test]
    fn the_corner_rides_on_the_drawn_impact() {
        let (mut app, _) = corner_app(Settings::default());
        let (first, _, vocabulary, report) = explained("s1_through_crew", 1200);
        let (waiting, _, _, _) = explained("s1_through_crew", 1100);
        let (released, _, _, _) = explained("s1_through_crew", 1400);
        receive(&mut app, first, &vocabulary);
        let now = app.world().resource::<Time>().elapsed_secs_f64();
        let mut store = app.world_mut().resource_mut::<ShotExplanations>();
        store.receive(released, &vocabulary, now);
        let later = now + crate::damage_cam::delivery::IMPACT_TIMEOUT_S;
        store.expire(later);
        store.receive(waiting.clone(), &vocabulary, later);
        let length = corner_length(&report) + 1.0;
        assert_eq!(
            run(&mut app, length).len(),
            1,
            "only the drawn impact opens"
        );
        assert_eq!(census(&mut app).0, 0, "the corner closed");

        app.world_mut()
            .resource_mut::<ShotExplanations>()
            .drew(waiting.shot, waiting.outcome.unwrap());
        assert_eq!(
            run(&mut app, length).len(),
            1,
            "the waiting one opens once drawn"
        );
    }

    /// Closing the corner of every frame, by its end or by a disconnect, leaves bevy's shared
    /// default image stored: every material without an image of its own reads it.
    #[test]
    fn closing_the_corner_keeps_the_shared_default_image() {
        for name in ["s1_through_crew", "s2_stopped_mantlet", "s3_ricochet"] {
            for disconnect in [false, true] {
                let (mut app, _) = corner_app(Settings::default());
                let (shooter, _, vocabulary, report) = explained(name, 1200);
                receive(&mut app, shooter, &vocabulary);
                assert!(!run(&mut app, 1.0).is_empty(), "{name}: the corner opened");
                if disconnect {
                    app.world_mut().trigger(CloseCorner);
                }
                run(&mut app, corner_length(&report));
                assert_eq!(census(&mut app).0, 0, "{name}: the corner closed");
                assert!(default_image_kept(&app), "{name}, disconnect {disconnect}");
            }
        }
        let (mut app, _) = corner_app(Settings::default());
        app.world_mut().trigger(CloseCorner);
        step(&mut app);
        assert!(default_image_kept(&app), "a disconnect with nothing open");
    }

    /// A newer shot on show is not replaced by an older one whose explanation arrives later:
    /// order is the explanation's identity, never its arrival.
    #[test]
    fn an_older_explanation_arriving_late_never_replaces_a_newer_one() {
        let (mut app, _) = corner_app(Settings::default());
        let (newer, _, vocabulary, _) = explained("s1_through_crew", 1300);
        let (older, _, ricochet_vocabulary, _) = explained("s3_ricochet", 1200);
        receive(&mut app, newer, &vocabulary);
        let mut shown = run(&mut app, clock().after_s.0.0 + clock().own_s.0.0 + 0.2);
        assert_eq!(shown.len(), 1, "the newer shot is on show");
        receive(&mut app, older, &ricochet_vocabulary);
        shown.extend(run(&mut app, 8.0));
        shown.dedup();
        let shown: Vec<ShotVerdict> = shown.into_iter().map(|(_, verdict)| verdict).collect();
        assert_eq!(shown, [ShotVerdict::Penetration]);
    }

    /// A newer explanation still waiting on its impact holds the order across the corner closing:
    /// an older one presented meanwhile never opens, and the newer opens once drawn.
    #[test]
    fn a_pending_newer_explanation_keeps_an_older_one_out_across_a_close() {
        let (mut app, _) = corner_app(Settings::default());
        let (a, _, a_vocabulary, report) = explained("s1_through_crew", 1200);
        let (b, _, b_vocabulary, _) = explained("s2_stopped_mantlet", 1400);
        let (c, _, c_vocabulary, _) = explained("s3_ricochet", 1100);
        receive(&mut app, a, &a_vocabulary);
        let mut shown = run(&mut app, corner_length(&report));
        let now = app.world().resource::<Time>().elapsed_secs_f64();
        app.world_mut()
            .resource_mut::<ShotExplanations>()
            .receive(b.clone(), &b_vocabulary, now);
        shown.extend(run(&mut app, 1.0));
        assert_eq!(census(&mut app).0, 0, "the first corner closed");
        receive(&mut app, c, &c_vocabulary);
        shown.extend(run(&mut app, 1.0));
        app.world_mut()
            .resource_mut::<ShotExplanations>()
            .drew(b.shot, b.outcome.unwrap());
        let drawn = shown.len();
        let after = run(&mut app, clock().after_s.0.0 + 4.0 * STEP_S);
        assert_eq!(
            after.first().map(|(_, verdict)| *verdict),
            Some(ShotVerdict::NonPen),
            "the newer opens once drawn, at once"
        );
        shown.extend(after);
        shown.extend(run(&mut app, 5.0));
        shown.dedup();
        let shown: Vec<ShotVerdict> = shown.iter().map(|(_, verdict)| *verdict).collect();
        assert_eq!(
            shown,
            [ShotVerdict::Penetration, ShotVerdict::NonPen],
            "drawn at {drawn}"
        );
    }

    /// Two encounters of one shot, a ricochet off one tank and the later contact with a tank of a
    /// lower id: the later contact is the one that shows, whichever arrives first.
    #[test]
    fn a_shots_later_encounter_shows_whichever_tank_it_struck() {
        const LOWER: CombatantId = CombatantId(STRUCK.0 - 1);
        assert!(LOWER != SHOOTER);
        for later_first in [true, false] {
            let (mut app, _) = corner_app(Settings::default());
            let (bounce, _, bounce_vocabulary, _) = encounter("s3_ricochet", 1200, STRUCK, 1201, 0);
            let (later, _, later_vocabulary, _) =
                encounter("s1_through_crew", 1200, LOWER, 1204, 1);
            let mut arrivals = [(bounce, bounce_vocabulary), (later, later_vocabulary)];
            if later_first {
                arrivals.reverse();
            }
            let mut shown = Vec::new();
            for (explanation, vocabulary) in arrivals {
                receive(&mut app, explanation, &vocabulary);
                shown.extend(run(&mut app, 1.0));
            }
            shown.extend(run(&mut app, 6.0));
            shown.dedup();
            let shown: Vec<ShotVerdict> = shown.iter().map(|(_, verdict)| *verdict).collect();
            let expected: &[ShotVerdict] = if later_first {
                &[ShotVerdict::Penetration]
            } else {
                &[ShotVerdict::Ricochet, ShotVerdict::Penetration]
            };
            assert_eq!(shown, expected, "later first: {later_first}");
        }
        let (mut app, _) = corner_app(Settings::default());
        let (bounce, _, bounce_vocabulary, _) = encounter("s3_ricochet", 1200, STRUCK, 1201, 0);
        let (later, _, later_vocabulary, _) = encounter("s1_through_crew", 1200, LOWER, 1204, 1);
        receive(&mut app, bounce, &bounce_vocabulary);
        receive(&mut app, later, &later_vocabulary);
        let shown: Vec<ShotVerdict> = run(&mut app, 6.0).into_iter().map(|(_, v)| v).collect();
        assert_eq!(shown, [ShotVerdict::Penetration], "arriving together");
    }

    /// The components of the model in the fixture `s9_breech_and_loader`: its shells are in none.
    fn modelled() -> impl Iterator<Item = crate::damage_cam::ComponentState> {
        let components = report("s9_breech_and_loader").components.into_iter();
        components.filter(|component| component.role != crate::damage_cam::Role::Ammo)
    }

    /// [`corner_app`] with, as volumes of the player's tank, every one of [`modelled`] at its full
    /// pool.
    fn xray_app(settings: Settings) -> (App, Entity) {
        let (mut app, player) = corner_app(settings);
        for component in modelled() {
            app.world_mut().spawn((
                Name::new(component.name),
                crate::ballistics::ComponentHealth::full(component.count),
                crate::damage::VolumeOf(player),
            ));
        }
        app.update();
        (app, player)
    }

    fn me() -> TankLife {
        TankLife {
            combatant: SHOOTER,
            life: CombatantLife(0),
        }
    }

    /// Of the player's records the x-ray draws strictly the newest by recency, whatever it tells:
    /// a later clean ricochet replaces an earlier penetration, whichever arrives first.
    #[test]
    fn a_later_ricochet_replaces_an_earlier_penetration() {
        let (mut app, ..) = world_xray_app();
        let (_, crossing, vocabulary, _) = incoming("s1_through_crew", 1200);
        let (_, ricochet, ricochet_vocabulary, _) = incoming("s3_ricochet", 1300);
        assert!(ricochet.contact_tick > crossing.contact_tick);
        let latest = |app: &App| {
            xray::latest(app.world().resource::<ShotExplanations>(), me()).map(|(key, _)| key)
        };
        hold_x(&mut app);
        receive(&mut app, crossing.clone(), &vocabulary);
        assert_eq!(latest(&app), Some(ExplanationKey::of(&crossing)));
        run(&mut app, 0.2);
        let verdict = |app: &App| {
            let xray = app.world().resource::<xray::XRayState>();
            let plan = &xray.exhibit().expect("the x-ray draws a record").plan;
            assert_eq!(
                plan.way,
                Way::Glass { is_cut: false },
                "over the whole tank"
            );
            plan.verdict
        };
        assert_eq!(verdict(&app), ShotVerdict::Penetration, "the crossing");
        receive(&mut app, ricochet.clone(), &ricochet_vocabulary);
        assert_eq!(latest(&app), Some(ExplanationKey::of(&ricochet)));
        run(&mut app, 0.2);
        assert_eq!(verdict(&app), ShotVerdict::Ricochet, "the bounce");

        let (mut app, ..) = world_xray_app();
        receive(&mut app, ricochet.clone(), &ricochet_vocabulary);
        receive(&mut app, crossing, &vocabulary);
        assert_eq!(
            latest(&app),
            Some(ExplanationKey::of(&ricochet)),
            "arrival never orders"
        );
    }

    // --- The x-ray -------------------------------------------------------------------------

    /// A body of `tank`'s: a rig of bare nodes. Its hull.
    fn give_body(world: &mut World, tank: Entity) -> Entity {
        let mut node = |parent: Entity| {
            let place = (Transform::IDENTITY, Visibility::default());
            world.spawn((place, ChildOf(parent))).id()
        };
        let hull = node(tank);
        let turret = node(hull);
        let gun = node(turret);
        let muzzle = node(gun);
        world.entity_mut(tank).insert((
            crate::tank::Rig {
                hull,
                turret,
                gunner_yaw: gun,
                gun,
                muzzle,
            },
            Transform::IDENTITY,
            Visibility::default(),
        ));
        hull
    }

    /// [`xray_app`] with the player's tank as a live body ([`give_body`]), the player's camera
    /// drawing an image, and the keys. The app, the tank and its hull.
    fn world_xray_app() -> (App, Entity, Entity) {
        use bevy::camera::{ImageRenderTarget, RenderTarget};
        use bevy::render::render_resource::TextureFormat;

        let (mut app, player) = xray_app(Settings::default());
        let world = app.world_mut();
        let hull = give_body(world, player);
        let image = world
            .resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(
                64,
                32,
                TextureFormat::Rgba8UnormSrgb,
                None,
            ));
        world.spawn((
            crate::view::PlayerView,
            crate::render_policy::CameraProfile::Battlefield,
            Projection::default(),
            RenderTarget::Image(ImageRenderTarget {
                handle: image,
                scale_factor: 1.0,
            }),
            Transform::from_xyz(0.0, 3.0, 10.0),
        ));
        app.update();
        (app, player, hull)
    }

    /// Take one HP from a component with more than one to lose, `named` or any: its name.
    fn reduce(app: &mut App, named: Option<&str>) -> String {
        let world = app.world_mut();
        let mut pools = world.query::<(&Name, &mut crate::ballistics::ComponentHealth)>();
        let (name, mut pool) = pools
            .iter_mut(world)
            .find(|(name, pool)| {
                pool.points() > 1 && named.is_none_or(|named| name.as_str() == named)
            })
            .expect("fixture data: a component with a pool to lose points of");
        pool.take(crate::ballistics::POOL_UNITS_PER_HP);
        name.to_string()
    }

    /// Press the x-ray key and hold it down.
    fn hold_x(app: &mut App) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyX);
        step(app);
    }

    /// Let the x-ray key go.
    fn let_go_x(app: &mut App) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyX);
        step(app);
    }

    /// The tanks drawn as their damage model.
    fn drawn_as_met(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        let mut tanks = world.query_filtered::<Entity, With<DrawnAsMet>>();
        tanks.iter(world).collect()
    }

    /// How `component` of `tank` is drawn.
    fn stands(app: &App, tank: Entity, component: &str) -> Option<Standing> {
        let met: &DrawnAsMet = app.world().get(tank).expect("the x-ray draws it");
        met.standings.get(component).copied()
    }

    /// The x-ray's footprint: its elements, the meshes and tables stored, and every entity but the
    /// resources'.
    fn xray_census(app: &mut App) -> (usize, usize, usize, usize) {
        let meshes = app.world().resource::<Assets<Mesh>>().len();
        let tables = app.world().resource::<Assets<ShaderBuffer>>().len();
        let world = app.world_mut();
        let items = world
            .query_filtered::<(), With<xray::XRayItem>>()
            .iter(world)
            .count();
        let all = world
            .query_filtered::<(), Without<bevy::ecs::resource::IsResource>>()
            .iter(world)
            .count();
        (items, meshes, tables, all)
    }

    /// X draws the player's live tank as its damage model and no other tank, the record's elements
    /// under the live hull. The player relies on it: X on another's
    /// tank shows them what they may not see. Mutant: every tank, or one that is nobody's.
    #[test]
    fn x_draws_the_players_own_tank_alone_as_its_damage_model() {
        let (mut app, player, hull) = world_xray_app();
        let world = app.world_mut();
        let kind = crate::kind::fixture().share();
        let other = (STRUCK, CombatantLife(0), crate::tank::Tank, kind);
        let other = world.spawn(other).id();
        give_body(world, other);
        let (_, crossing, vocabulary, _) = incoming("s1_through_crew", 1200);
        receive(&mut app, crossing, &vocabulary);
        assert!(drawn_as_met(&mut app).is_empty(), "off until the key");
        hold_x(&mut app);
        run(&mut app, 0.2);
        assert_eq!(drawn_as_met(&mut app), [player]);
        let world = app.world_mut();
        let mut items = world.query_filtered::<&ChildOf, With<xray::XRayItem>>();
        assert!(items.iter(world).len() > 0, "the record's elements");
        assert!(items.iter(world).all(|on| on.parent() == hull));
    }

    /// Every deactivation — the key let go, a cursor freed under the key still down (a menu, a pause,
    /// a lost focus), a knockout, the gunner's optic, the tank gone — ends the damage model and leaves
    /// nothing of the x-ray: no element, no mesh and no table beyond what stood before. A
    /// view that outlived its key would be left on for the whole match. Mutant: a key that toggles,
    /// or one read without the cursor.
    #[test]
    fn every_deactivation_leaves_nothing_of_the_xray() {
        use bevy::window::{CursorOptions, PrimaryWindow};

        for ending in ["key", "cursor", "knockout", "sight", "gone"] {
            let (mut app, player, _) = world_xray_app();
            let captured = CursorOptions {
                visible: false,
                ..default()
            };
            let window = app.world_mut().spawn((PrimaryWindow, captured)).id();
            let (_, crossing, vocabulary, _) = incoming("s1_through_crew", 1200);
            receive(&mut app, crossing, &vocabulary);
            reduce(&mut app, None);
            let before = xray_census(&mut app);
            hold_x(&mut app);
            run(&mut app, 0.2);
            assert_eq!(drawn_as_met(&mut app), [player], "{ending}");
            let items = xray_census(&mut app).0;
            assert!(items > 0, "{ending}");
            let mut gone = 0;
            match ending {
                "key" => let_go_x(&mut app),
                "cursor" => {
                    let mut window = app.world_mut().entity_mut(window);
                    window.get_mut::<CursorOptions>().unwrap().visible = true;
                }
                "knockout" => {
                    app.world_mut()
                        .entity_mut(player)
                        .insert(TankKnockedOut::crew_loss());
                }
                "sight" => {
                    app.insert_resource(crate::sight::SightMode::Gunner);
                }
                _ => {
                    let stood = xray_census(&mut app).3;
                    app.world_mut().despawn(player);
                    // The x-ray's own went with the tank; the rest is the tank's.
                    gone = stood - xray_census(&mut app).3 - items;
                }
            }
            run(&mut app, 0.2);
            assert!(drawn_as_met(&mut app).is_empty(), "{ending}");
            let mut left = before;
            left.3 -= gone;
            assert_eq!(xray_census(&mut app), left, "{ending}");
        }
    }

    /// [`world_xray_app`] with the x-ray's subject the [`STRUCK`] combatant's tank and the corner
    /// closed, as the armour sandbox mounts it: a second body like the player's — the player's
    /// kind, the fixture's components at their full pools — standing
    /// as `STRUCK`'s first life. The app and the struck tank.
    fn struck_xray_app() -> (App, Entity) {
        let (mut app, player, _) = world_xray_app();
        let subject = XRaySubject::Struck {
            combatant: STRUCK,
            shown: true,
        };
        app.insert_resource(subject).insert_resource(Settings {
            pen_cam_corner: PenCamCorner::Off,
            ..default()
        });
        let kind = app.world().get::<Kind>(player).unwrap().share();
        let world = app.world_mut();
        let target = (STRUCK, CombatantLife(0), crate::tank::Tank, kind);
        let target = world.spawn(target).id();
        give_body(world, target);
        for component in modelled() {
            world.spawn((
                Name::new(component.name),
                crate::ballistics::ComponentHealth::full(component.count),
                crate::damage::VolumeOf(target),
            ));
        }
        app.update();
        (app, target)
    }

    /// With the subject a struck combatant's tank, shown, the x-ray draws that tank as its damage
    /// model and leaves the player's own as it is, no key held; over it the x-ray draws the player's shooter record of the hit on
    /// it, never a victim projection of a hit on it however new; knocked out, the struck tank stays
    /// so, where the player's own would be let go. The armour sandbox explains the free
    /// shooter's shots on its target with exactly this, the target knocked out included.
    #[test]
    fn a_struck_subject_is_drawn_under_the_players_shot() {
        let (mut app, target) = struck_xray_app();
        let (shot, _, vocabulary, _) = explained("s1_through_crew", 1200);
        let (_, newer, newer_vocabulary, _) = explained("s3_ricochet", 1300);
        receive(&mut app, shot.clone(), &vocabulary);
        receive(&mut app, newer, &newer_vocabulary);
        run(&mut app, 0.2);
        assert_eq!(drawn_as_met(&mut app), [target]);
        assert_eq!(
            app.world().resource::<xray::XRayState>().record(),
            Some(ExplanationKey::of(&shot)),
            "the player's shooter record"
        );
        app.world_mut()
            .entity_mut(target)
            .insert(TankKnockedOut::crew_loss());
        run(&mut app, 0.2);
        assert_eq!(drawn_as_met(&mut app), [target], "knocked out");
    }

    /// While a record plays, the tank stands as it did at that moment: a component the shot took HP
    /// from is whole as the record opens and as it is now at its end, and from the first frame on when the key is let go
    /// and held again. The player relies on it to see what the shot did. Mutants: its live state from
    /// the first frame; a record told anew each time it shows.
    #[test]
    fn the_tank_stands_as_the_record_plays() {
        let (mut app, player, _) = world_xray_app();
        let (_, crossing, vocabulary, record) = incoming("s1_through_crew", 1200);
        let struck = reduce(&mut app, Some(&record.doses[0].volume));
        receive(&mut app, crossing, &vocabulary);
        hold_x(&mut app);
        assert_eq!(stands(&app, player, &struck), Some(Standing::Whole));
        let xray = app.world().resource::<xray::XRayState>();
        let plays = xray.exhibit().expect("a record lies over it").pace.hold;
        run(&mut app, plays);
        let end = stands(&app, player, &struck);
        assert!(matches!(end, Some(Standing::Reduced(_))), "{end:?}");
        let telling = |app: &App| {
            let xray = app.world().resource::<xray::XRayState>();
            Arc::clone(&xray.exhibit().expect("a record lies over it").telling)
        };
        let once = telling(&app);
        let_go_x(&mut app);
        hold_x(&mut app);
        assert_eq!(stands(&app, player, &struck), end, "held again");
        assert!(
            Arc::ptr_eq(&once, &telling(&app)),
            "told once, or its light and round are missing until it is told again"
        );
    }

    /// `name`'s record of another tank's round striking the player's first life: the player's
    /// projection and the vocabulary.
    fn killing(name: &str) -> (ShotExplanation, ShotVocabulary) {
        let report = report(name);
        let vocabulary = vocabulary(&report);
        let mut recorded = recorded(&report, STRUCK, 1200, me());
        recorded.contact_tick = 1201;
        recorded.completion_tick = 1203;
        recorded.outcome = Some(0);
        let built = BuiltExplanation::build(&vocabulary, &recorded).unwrap();
        let victim = built
            .projections()
            .into_iter()
            .map(|(_, e)| e)
            .next()
            .unwrap();
        assert_ne!(victim.audience, Audience::Shooter);
        (victim, vocabulary)
    }

    /// Give `tank` its first two places for shells, a shell in the first alone.
    fn rack(app: &mut App, tank: Entity) {
        let world = app.world_mut();
        let gate = crate::tank::WeaponGate::with_shells(1);
        world.entity_mut(tank).insert(gate);
        for place in 0..2 {
            world.spawn((
                Name::new(crate::tank::stowed::shell_name(place)),
                crate::ballistics::ComponentHealth::full(1),
                crate::damage::Ammo(place),
                crate::damage::VolumeOf(tank),
            ));
        }
    }

    /// The x-ray draws a shell in each place where the player's gate has one lying and in no other:
    /// the player reads from it what a hit could set off. A mutant that draws every place, or none,
    /// fails.
    #[test]
    fn the_xray_draws_the_shells_that_lie_there() {
        let (mut app, player, _) = world_xray_app();
        rack(&mut app, player);
        hold_x(&mut app);
        let shell = |place| stands(&app, player, &crate::tank::stowed::shell_name(place));
        assert_eq!([0, 1].map(shell), [Some(Standing::Whole), None]);
    }

    /// With no record of the player's life the x-ray is the tank as it stands: no path, no cone, no
    /// element; and it follows the live state while it is on.
    #[test]
    fn with_no_record_the_xray_is_the_live_state_alone() {
        let (mut app, player, _) = world_xray_app();
        hold_x(&mut app);
        assert_eq!(xray_census(&mut app).0, 0, "no element");
        let met: &DrawnAsMet = app.world().get(player).unwrap();
        assert_eq!(met.standings.len(), modelled().count());
        let mut all = met.standings.values();
        assert!(all.all(|standing| *standing == Standing::Whole));
        let reduced = reduce(&mut app, None);
        step(&mut app);
        let now = stands(&app, player, &reduced);
        assert!(matches!(now, Some(Standing::Reduced(_))), "{now:?}");
    }

    /// Everything of a record that the x-ray draws is among what the startup warm-up's `draw` makes:
    /// the same view and kind of lens, vertex layout, material, blend and key. The player relies on
    /// it ([`super::super::warm`]). The round's model is not loaded. The tank itself is held in
    /// `headless_test::warm_up`.
    #[test]
    fn everything_the_xray_draws_is_in_the_warm_up() {
        use super::super::warm::{self, View};

        let (mut app, ..) = world_xray_app();
        let (_, crossing, vocabulary, _) = incoming("s1_through_crew", 1200);
        receive(&mut app, crossing, &vocabulary);
        hold_x(&mut app);
        run(&mut app, 0.2);

        let world = app.world_mut();
        let drawn = warm::tests::drawn::<With<xray::XRayItem>>(world, View::Player);
        let part = Mesh::from(Cuboid::default());
        let warm = warm::tests::warmed(&part);
        let cold: Vec<_> = drawn.difference(&warm).collect();
        assert!(cold.is_empty(), "cold: {cold:?}");
        assert!(!drawn.is_empty(), "the record's light");
    }

    /// A record plays once, from the moment it first shows: a record that lands while X is up waits
    /// for it; X let go and held again, and the optic and back, continue its clock; a newer record
    /// plays from its own first showing.
    #[test]
    fn a_record_plays_once_from_its_first_showing() {
        let (mut app, ..) = world_xray_app();
        let since = |app: &App| app.world().resource::<xray::XRayState>().since();
        let now = |app: &App| app.world().resource::<Time>().elapsed_secs_f64();
        let (first, first_vocabulary) = incoming_at("s1_through_crew", 1299, 1300, 1302);
        let landed = now(&app);
        receive(&mut app, first, &first_vocabulary);
        run(&mut app, 1.0);
        assert_eq!(since(&app), None, "X up: nothing shows");
        hold_x(&mut app);
        run(&mut app, 0.1);
        let shown = since(&app).expect("built");
        assert!(
            shown >= landed + 0.9,
            "the clock starts at X, not at the landing"
        );
        run(&mut app, 0.5);
        let_go_x(&mut app);
        run(&mut app, 0.2);
        assert_eq!(since(&app), None, "X let go");
        hold_x(&mut app);
        run(&mut app, 0.2);
        assert_eq!(since(&app), Some(shown), "X held again continues the clock");
        app.insert_resource(crate::sight::SightMode::Gunner);
        run(&mut app, 0.2);
        assert_eq!(since(&app), None, "the optic");
        app.insert_resource(crate::sight::SightMode::ThirdPerson);
        run(&mut app, 0.2);
        assert_eq!(since(&app), Some(shown), "and back continues the clock");
        let (second, second_vocabulary) = incoming_at("s3_ricochet", 1310, 1320, 1322);
        receive(&mut app, second, &second_vocabulary);
        run(&mut app, 0.2);
        let again = since(&app).expect("built");
        assert!(
            again > shown,
            "a newer record plays from its own first showing"
        );
    }

    /// The clock is kept per record, not for the last alone: the store evicts by fire tick while
    /// the x-ray picks by recency, so a newer record can leave the store before an older one that
    /// showed earlier; back as the latest, the older continues its clock. A connection forgets
    /// every clock with the store: the same key in the next match plays afresh.
    #[test]
    fn an_older_record_back_as_the_latest_continues_its_clock() {
        let (mut app, player, _) = world_xray_app();
        let struck = reduce(&mut app, Some(&report("s1_through_crew").doses[0].volume));
        let since = |app: &App| app.world().resource::<xray::XRayState>().since();
        let latest = |app: &App| {
            xray::latest(app.world().resource::<ShotExplanations>(), me()).map(|(key, _)| key)
        };
        hold_x(&mut app);
        // A fired later and struck earlier than B: B is the latest by recency and the first the
        // store evicts.
        let (a, a_vocabulary) = incoming_at("s1_through_crew", 1299, 1300, 1302);
        let a_key = ExplanationKey::of(&a);
        receive(&mut app, a, &a_vocabulary);
        step(&mut app);
        let plays = app.world().resource::<xray::XRayState>().exhibit();
        let plays = plays.expect("a record lies over it").pace.hold;
        run(&mut app, plays);
        let a_since = since(&app).expect("built");
        let a_end = stands(&app, player, &struck);
        assert!(matches!(a_end, Some(Standing::Reduced(_))), "{a_end:?}");
        let (b, b_vocabulary) = incoming_at("s3_ricochet", 1290, 1310, 1312);
        receive(&mut app, b, &b_vocabulary);
        run(&mut app, 0.2);
        let b_since = since(&app).expect("built");
        assert!(b_since > a_since, "B shows after A");
        // Another life's records, fired after both, fill the store past its retention: B goes.
        let other = TankLife {
            combatant: SHOOTER,
            life: CombatantLife(1),
        };
        let filler = report("s9_breech_and_loader");
        let filler_vocabulary = vocabulary(&filler);
        for fire_tick in 0..(crate::damage_cam::delivery::RETAINED as u32 - 1) {
            let tick = 1300 + fire_tick;
            let explanation =
                projected(&filler, &filler_vocabulary, tick, tick + 1, tick + 3, other);
            receive(&mut app, explanation, &filler_vocabulary);
        }
        assert_eq!(latest(&app), Some(a_key), "B evicted, A the latest again");
        step(&mut app);
        let first = stands(&app, player, &struck);
        assert_eq!(first, a_end, "its end from the first frame, told or not");
        run(&mut app, 0.2);
        assert_eq!(since(&app), Some(a_since), "A continues its clock");

        // A new match, as the network client raises it with the store's reset, and the same key
        // again before the x-ray has seen a frame of the empty store.
        *app.world_mut().resource_mut::<ShotExplanations>() = default();
        app.world_mut().trigger(NewMatch);
        let (a, a_vocabulary) = incoming_at("s1_through_crew", 1299, 1300, 1302);
        assert_eq!(
            ExplanationKey::of(&a),
            a_key,
            "the same key in the next match"
        );
        receive(&mut app, a, &a_vocabulary);
        run(&mut app, 0.2);
        assert!(since(&app).expect("built") > b_since, "plays afresh");
    }

    /// A knockout ends the x-ray under a key still down, and so it stays through the run it starts;
    /// the key still down on the next life, the x-ray draws that.
    #[test]
    fn the_kill_cam_ends_the_xray_and_the_next_life_has_it_again() {
        let (mut app, player, _) = world_xray_app();
        hold_x(&mut app);
        run(&mut app, 0.2);
        assert_eq!(drawn_as_met(&mut app), [player]);
        let (explanation, vocabulary) = killing("s1_through_crew");
        let hit = crate::damage::KnockoutHit {
            shot: explanation.shot,
            encounter: explanation.encounter,
        };
        receive(&mut app, explanation, &vocabulary);
        app.world_mut()
            .entity_mut(player)
            .insert((TankKnockedOut::crew_loss(), hit));
        step(&mut app);
        assert!(drawn_as_met(&mut app).is_empty(), "ended at the knockout");
        let running = |app: &App| app.world().resource::<killcam::Victim>().running();
        for _ in 0..(1.0 / STEP_S) as usize {
            if running(&app) {
                break;
            }
            step(&mut app);
        }
        assert!(running(&app), "the run plays");
        hold_x(&mut app);
        assert!(drawn_as_met(&mut app).is_empty());
        let mut tank = app.world_mut().entity_mut(player);
        tank.remove::<TankKnockedOut>();
        tank.insert(CombatantLife(1));
        run(&mut app, 0.2);
        assert!(!running(&app));
        assert_eq!(drawn_as_met(&mut app), [player], "back on the new life");
    }
    /// `name`'s record of another tank's round fired on `fire_tick` striking the player's first
    /// life, its encounter opened on `contact_tick` and completed on `completion_tick`: the
    /// player's projection and the vocabulary. The fire tick is the explanation's identity.
    fn incoming_at(
        name: &str,
        fire_tick: u32,
        contact_tick: u32,
        completion_tick: u32,
    ) -> (ShotExplanation, ShotVocabulary) {
        let report = report(name);
        let vocabulary = vocabulary(&report);
        let victim = projected(
            &report,
            &vocabulary,
            fire_tick,
            contact_tick,
            completion_tick,
            me(),
        );
        (victim, vocabulary)
    }

    /// [`incoming_at`] over a loaded `report` and its `vocabulary`, for a round striking `life`,
    /// which may be another tank's: the struck tank's projection.
    fn projected(
        report: &PenetrationReport,
        vocabulary: &ShotVocabulary,
        fire_tick: u32,
        contact_tick: u32,
        completion_tick: u32,
        life: TankLife,
    ) -> ShotExplanation {
        let mut recorded = recorded(report, STRUCK, fire_tick, life);
        recorded.contact_tick = contact_tick;
        recorded.completion_tick = completion_tick;
        recorded.outcome = Some(0);
        let built = BuiltExplanation::build(vocabulary, &recorded).unwrap();
        let victim = built
            .projections()
            .into_iter()
            .map(|(_, e)| e)
            .next()
            .unwrap();
        assert_ne!(victim.audience, Audience::Shooter);
        victim
    }

    /// The latest record is the newest by recency entire: of two encounters opened on the same
    /// tick the later completed is newer whatever their identities' order; of two completed
    /// together the greater identity; one still waiting on its impact is never the latest,
    /// however new.
    #[test]
    fn the_latest_record_is_the_newest_completed_whose_impact_is_drawn() {
        let (mut app, ..) = world_xray_app();
        let latest = |app: &App| {
            xray::latest(app.world().resource::<ShotExplanations>(), me()).map(|(key, _)| key)
        };
        // The earlier completed has the greater identity: completion is read before it.
        let (early, early_vocabulary) = incoming_at("s1_through_crew", 1299, 1300, 1302);
        let (late, late_vocabulary) = incoming_at("s3_ricochet", 1298, 1300, 1305);
        assert!(ExplanationKey::of(&early) > ExplanationKey::of(&late));
        receive(&mut app, late.clone(), &late_vocabulary);
        receive(&mut app, early, &early_vocabulary);
        assert_eq!(
            latest(&app),
            Some(ExplanationKey::of(&late)),
            "the later completed of one contact tick"
        );
        let (tie_low, low_vocabulary) = incoming_at("s1_through_crew", 1310, 1320, 1322);
        let (tie_high, high_vocabulary) = incoming_at("s3_ricochet", 1311, 1320, 1322);
        receive(&mut app, tie_high.clone(), &high_vocabulary);
        receive(&mut app, tie_low, &low_vocabulary);
        assert_eq!(
            latest(&app),
            Some(ExplanationKey::of(&tie_high)),
            "completed together: the greater identity"
        );
        let (pending, pending_vocabulary) = incoming_at("s9_breech_and_loader", 1399, 1400, 1402);
        let now = app.world().resource::<Time>().elapsed_secs_f64();
        app.world_mut().resource_mut::<ShotExplanations>().receive(
            pending.clone(),
            &pending_vocabulary,
            now,
        );
        assert_eq!(
            latest(&app),
            Some(ExplanationKey::of(&tie_high)),
            "a newer record still waiting on its impact is not the latest"
        );
        app.world_mut()
            .resource_mut::<ShotExplanations>()
            .drew(pending.shot, pending.outcome.unwrap());
        assert_eq!(
            latest(&app),
            Some(ExplanationKey::of(&pending)),
            "drawn, it is"
        );
    }

    /// Recency itself, read off the explanations: the encounter's first contact first, then its
    /// completion, then the explanation's identity — each only where the one before ties.
    #[test]
    fn recency_reads_contact_then_completion_then_identity() {
        let recency = |explanation: &ShotExplanation| {
            Recency::of(ExplanationKey::of(explanation), explanation)
        };
        let (base, _) = incoming_at("s1_through_crew", 1299, 1300, 1302);
        let (later_contact, _) = incoming_at("s3_ricochet", 1298, 1301, 1301);
        let (later_completion, _) = incoming_at("s3_ricochet", 1298, 1300, 1303);
        let (greater_identity, _) = incoming_at("s3_ricochet", 1300, 1300, 1302);
        assert!(
            recency(&later_contact) > recency(&base),
            "a later contact is newer, whatever completed first"
        );
        assert!(
            recency(&later_completion) > recency(&base),
            "of one contact tick, the later completed, whatever the identities"
        );
        assert!(ExplanationKey::of(&later_completion) < ExplanationKey::of(&base));
        assert!(
            recency(&greater_identity) > recency(&base),
            "completed together: the greater identity"
        );
        assert_eq!(recency(&base), recency(&base));
    }
}
