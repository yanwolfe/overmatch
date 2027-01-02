//! The x-ray: a tank on the battlefield drawn as its damage model, the latest shot that struck it drawn
//! over it, for as long as the player holds its key ([`Bindings::xray`], X). The game's damage model,
//! game state only. Its own presentation beside the corner slot: no corner and no stage.
//!
//! The tank is the tank viewer's to draw ([`DrawnAsMet`]), each component as it stands at the moment
//! ([`animate`]); in place of its own model, whose shadow stays (`crate::sight`). The record's round and
//! light ([`light`]) hang under the live hull. So the pose and the servos follow for free,
//! and no camera beside the player's draws anything for it.
//!
//! * **The subject.** Which tank, and whose records, the composition that mounts the x-ray chooses
//!   ([`XRaySubject`]): the player's own tank under its victim records (the game's, the default),
//!   or the tank of a combatant the player fires at under the player's shooter records of hits on
//!   it (the armour sandbox's). Everything below holds for either; [`Subject`] and [`Viewing`] alone
//!   read the choice.
//! * **When it draws.** It is asked for (the player's own tank: the key down and the cursor captured,
//!   [`Viewing::held`]; a struck tank: its composition shows it), the subject drawable (the player's
//!   own tank: a life, not knocked out; a struck tank: its current life, knocked out too; either with
//!   its rig bound), the third-person view and no kill cam run ([`drive`]). Whatever fails — the key
//!   let go, a menu or a lost focus, a knockout of the player's tank or the run it starts, the
//!   gunner's optic, a new tank, a disconnect — ends it at once.
//! * **The components end on the live state.** Each settles on its live HP points over its pool, out
//!   of action as live has it ([`LiveState::standings`]); a record's doses and
//!   consequences never reach it. A component the record took HP from starts from its HP points at the
//!   shot, never fewer than its live points, and goes to that end at its turn in the record's pace; any
//!   other — one the record took nothing from or does not name, or every one with no record — holds its
//!   live state from the first frame.
//! * **The latest rule.** Of the subject's records of its current life whose impact is no longer
//!   waiting, strictly the newest by recency ([`latest`], [`latest_shot`]; a clean ricochet
//!   replaces an earlier penetration — a bounce is informative too). With none, the live state
//!   alone.
//! * **The clock.** A record plays once: from the moment it first shows (X pressed with it the latest,
//!   or its arrival while X is down, and then told), as the corner plays it, until its end result stands. Every later
//!   showing of the same record — X let go and held again, the optic and back, an older record back
//!   as the latest — continues that clock ([`XRayState::shown`]), so past its end it is that
//!   end; a record that lands while X is up waits for X, and of several the latest alone plays. A
//!   connection forgets every clock with the store ([`forget_shown`]). The components' end follows the
//!   live state in the same showing.

use std::collections::{BTreeMap, HashMap};

use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::window::{CursorOptions, PrimaryWindow};
use bevy::world_serialization::WorldAssetRoot;

use super::super::Exhibit;
use super::super::light::{Moment, Strokes};
use super::super::plan::Plan;
use super::super::stage::{self, Workshop};
use super::super::timeline::{Pace, clock, ease_standard, progress};
use super::NewMatch;
use super::Recency;
use super::killcam::Victim;
use crate::ballistics::ComponentHealth;
use crate::command::Bindings;
use crate::damage::{Ammo, Dead, TankKnockedOut, TankVolumes};
use crate::damage_cam::delivery::{
    ExplanationKey, ImpactPresence, ShotExplanations, StoredExplanation,
};
use crate::damage_cam::wire::{Audience, TankLife};
use crate::kind::Kind;
use crate::render_policy::VisualScope;
use crate::sight::SightMode;
#[cfg(any(feature = "dev_ui", test))]
use crate::tank::Tank;
use crate::tank::{Controlled, Rig as TankRig, ViewNode, WeaponGate};
use crate::tank_viewer::{DrawnAsMet, Standing};
use crate::view::PlayerView;
use crate::{CombatantId, CombatantLife};

/// Whose tank the x-ray draws and whose records over it, set by the composition that
/// mounts it (module doc).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum XRaySubject {
    /// The player's tank ([`Controlled`]) under its victim records, while the player holds the key
    /// and it is not knocked out: knocked out, the death flow owns the view.
    #[default]
    OwnTank,
    /// The [`Tank`] of `combatant` under the player's shooter records of hits on its current life,
    /// knocked out as well as live, while `shown`. No key reads it.
    #[cfg(any(feature = "dev_ui", test))]
    Struck { combatant: CombatantId, shown: bool },
}

/// A candidate subject tank: who it is, its components, its kind, its rig, its knockout and its
/// guns' gate, which reaches its owner alone.
type SubjectRow = (
    Entity,
    &'static CombatantId,
    &'static CombatantLife,
    Option<&'static TankVolumes>,
    &'static Kind,
    Option<&'static TankRig>,
    Has<TankKnockedOut>,
    Option<&'static WeaponGate>,
);

/// The x-ray's subject as [`XRaySubject`] chooses it: the tank, its life, its kind, its live state
/// and the record drawn over it.
#[derive(SystemParam)]
pub(super) struct Subject<'w, 's> {
    choice: Res<'w, XRaySubject>,
    own: Query<'w, 's, SubjectRow, With<Controlled>>,
    #[cfg(any(feature = "dev_ui", test))]
    tanks: Query<'w, 's, SubjectRow, With<Tank>>,
    volumes: Query<'w, 's, LiveVolume>,
}

impl Subject<'_, '_> {
    /// The subject tank while the x-ray may draw it: the player's own, exactly one and not knocked
    /// out; the struck combatant's, exactly one, knocked out or not.
    fn tank(
        &self,
    ) -> Option<(
        Entity,
        &CombatantId,
        &CombatantLife,
        Option<&TankVolumes>,
        &Kind,
        Option<&TankRig>,
        bool,
        Option<&WeaponGate>,
    )> {
        match *self.choice {
            XRaySubject::OwnTank => {
                crate::tank::controlled_one(self.own.single()).filter(|row| !row.6)
            }
            #[cfg(any(feature = "dev_ui", test))]
            XRaySubject::Struck { combatant, .. } => {
                let mut matching = self.tanks.iter().filter(|row| *row.1 == combatant);
                let row = matching.next()?;
                matching.next().is_none().then_some(row)
            }
        }
    }

    /// The subject's life.
    fn life(&self) -> Option<TankLife> {
        let (_, &combatant, &life, ..) = self.tank()?;
        Some(TankLife { combatant, life })
    }

    /// The subject's body — its entity and rig — once its rig is bound.
    fn body(&self) -> Option<(Entity, &TankRig)> {
        let (entity, _, _, _, _, rig, ..) = self.tank()?;
        Some((entity, rig?))
    }

    fn kind(&self) -> Option<&Kind> {
        let (_, _, _, _, kind, ..) = self.tank()?;
        Some(kind)
    }

    /// The subject's components as they stand.
    fn live(&self) -> LiveState {
        self.tank()
            .and_then(|(_, _, _, volumes, .., gate)| Some((volumes?, gate)))
            .map(|(volumes, gate)| LiveState::read(volumes, gate, &self.volumes))
            .unwrap_or_default()
    }

    /// The record drawn over the subject's life `life`, by the latest rule: of its victim records
    /// for the player's own tank ([`latest`]), of the player's shooter records for a struck one
    /// ([`latest_shot`]).
    fn record<'a>(
        &self,
        store: &'a ShotExplanations,
        life: TankLife,
    ) -> Option<(ExplanationKey, &'a StoredExplanation)> {
        match *self.choice {
            XRaySubject::OwnTank => latest(store, life),
            #[cfg(any(feature = "dev_ui", test))]
            XRaySubject::Struck { .. } => latest_shot(store, life),
        }
    }
}

/// What the x-ray draws of a record, under the live hull: its light, and its round.
#[derive(Component, Clone, Copy)]
pub(super) struct XRayItem;

#[derive(Component)]
pub(super) struct XRayShell;

/// What the x-ray stands on between frames.
#[derive(Resource, Default)]
pub(super) struct XRayState {
    built: Option<Built>,
    /// App seconds each record first showed, for every record shown since the connection: a
    /// record's clock, kept across the x-ray's deactivations so it plays once, and per record
    /// because the store evicts by fire tick while [`latest`] picks by recency, so an older record
    /// can come back as the latest. A connection clears it ([`forget_shown`]): a new match's keys
    /// start over.
    shown: BTreeMap<ExplanationKey, f64>,
    /// The record last laid over a tank: told once, however often the key is let go, so that its round and light stand
    /// there in the first frame it is held again.
    last: Option<(ExplanationKey, Exhibit)>,
}

impl XRayState {
    /// The record the x-ray draws, while built with one.
    #[cfg(test)]
    pub(super) fn exhibit(&self) -> Option<&Exhibit> {
        Some(&self.built.as_ref()?.shot.as_ref()?.exhibit)
    }

    /// App seconds the record on show first showed, while built.
    #[cfg(test)]
    pub(super) fn since(&self) -> Option<f64> {
        self.shown.get(&self.record()?).copied()
    }

    /// The record on show, while built with one.
    #[cfg(test)]
    pub(super) fn record(&self) -> Option<ExplanationKey> {
        self.built.as_ref().and_then(|built| built.of.record)
    }
}

/// What the x-ray draws: anything else, and it is laid anew.
#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    tank: Entity,
    /// The live hull's view node: the record's frame.
    hull: Entity,
    record: Option<ExplanationKey>,
}

/// The x-ray as built.
struct Built {
    of: Drawn,
    shot: Option<Shot>,
}

/// The record it draws, and the table of its light.
struct Shot {
    exhibit: Exhibit,
    light: Handle<ShaderBuffer>,
}

/// Whether the x-ray draws this frame: asked for, the third-person view, no kill cam run.
#[derive(SystemParam)]
pub(super) struct Viewing<'w, 's> {
    subject: Res<'w, XRaySubject>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    bindings: Res<'w, Bindings>,
    cursor: Query<'w, 's, &'static CursorOptions, With<PrimaryWindow>>,
    sight: Option<Res<'w, SightMode>>,
    victim: Res<'w, Victim>,
}

impl Viewing<'_, '_> {
    fn is_on(&self) -> bool {
        let asked = match *self.subject {
            XRaySubject::OwnTank => self.held(),
            #[cfg(any(feature = "dev_ui", test))]
            XRaySubject::Struck { shown, .. } => shown,
        };
        let sight = self.sight.as_deref();
        let third_person = sight.is_none_or(|&mode| mode == SightMode::ThirdPerson);
        asked && third_person && !self.victim.running()
    }

    /// Whether the player holds the key. A menu, a pause and a lost focus free the cursor
    /// (`crate::state`), so none leaves the view standing under a key still down.
    fn held(&self) -> bool {
        self.bindings.xray.pressed(&self.keys, &self.mouse)
            && crate::state::cursor_held(self.cursor)
    }
}

/// Lay the record over the subject tank while the x-ray draws it, anew when the record or the hull's drawn node
/// changes; the moment it does not, or draws another tank, it goes and the tank is its own model
/// again. After the kill cam's drive, whose run of this frame it reads.
#[expect(
    clippy::too_many_arguments,
    reason = "the x-ray's builder: whether it draws, the record store, the subject, its own state, the asset server, the stores, the view nodes and its elements"
)]
pub(super) fn drive(
    mut commands: Commands,
    viewing: Viewing,
    store: Option<Res<ShotExplanations>>,
    subject: Subject,
    mut state: ResMut<XRayState>,
    asset_server: Res<AssetServer>,
    mut shop: Workshop,
    view_nodes: Query<&ViewNode>,
    items: Query<Entity, With<XRayItem>>,
) {
    let seen = (subject.body().filter(|_| viewing.is_on()))
        .and_then(|(tank, rig)| Some((tank, rig, subject.life()?, subject.kind()?)));
    let latest = seen.and_then(|(_, _, life, _)| subject.record(store.as_deref()?, life));
    let of = seen.map(|(tank, rig, ..)| Drawn {
        tank,
        hull: ViewNode::resolve(view_nodes.get(rig.hull).ok(), rig.hull),
        record: latest.map(|(key, _)| key),
    });
    if state.built.as_ref().map(|built| built.of) == of {
        return;
    }
    for item in &items {
        commands.entity(item).despawn();
    }
    let gone = state.built.take().map(|built| built.of.tank);
    if let Some(gone) = gone.filter(|gone| of.is_none_or(|of| of.tank != *gone)) {
        commands.entity(gone).try_remove::<DrawnAsMet>();
    }
    let (Some(of), Some((.., kind))) = (of, seen) else {
        return; // It draws nothing.
    };
    let shot = latest.map(|(key, stored)| {
        let report = &stored.report;
        let exhibit = match &state.last {
            Some((last, exhibit)) if *last == key => exhibit.clone(),
            _ => Exhibit::begin(kind, report, Plan::through_glass(report)),
        };
        state.last = Some((key, exhibit.clone()));
        let (light, drawn) = shop.light(VisualScope::WORLD_EFFECT);
        commands.spawn((drawn, XRayItem, ChildOf(of.hull)));
        if let Some(model) = exhibit.plan.body {
            let round = asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.near));
            commands.spawn((
                WorldAssetRoot(round),
                Transform::IDENTITY,
                Visibility::Hidden,
                VisualScope::WORLD_EFFECT,
                XRayShell,
                XRayItem,
                ChildOf(of.hull),
            ));
        }
        Shot { exhibit, light }
    });
    state.built = Some(Built { of, shot });
}

/// A new match: the store's keys start over, and so do the records shown, the one on show with them
/// ([`drive`]).
pub(super) fn forget_shown(_new: On<NewMatch>, mut state: ResMut<XRayState>) {
    state.shown.clear();
    state.last = None;
}

/// Play the x-ray from its clock, corner seconds since the record first showed, until its end result stands: the record's
/// round and light, and the tank's components as they stand at that moment.
#[expect(
    clippy::too_many_arguments,
    reason = "what the x-ray plays: the clock, the tank's live state, the hull and the eye, the round, the tables of light and the tank as it is drawn"
)]
pub(super) fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<XRayState>,
    subject: Subject,
    hulls: Query<&GlobalTransform>,
    eye: Query<(&GlobalTransform, &Projection), With<PlayerView>>,
    mut shells: Query<(&mut Transform, &mut Visibility), With<XRayShell>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    tanks: Query<&DrawnAsMet>,
) {
    let XRayState { built, shown, .. } = &mut *state;
    let Some(Built { of, shot }) = built else {
        return; // It draws nothing.
    };
    let played = (shot.as_ref().zip(of.record)).map(|(Shot { exhibit, light }, key)| {
        // A record's first showing starts its clock once it is told; every later showing continues it, whether it is told
        // anew or still has to be.
        let told = exhibit.telling.told();
        let now = time.elapsed_secs_f64();
        let since = match told {
            Some(_) => *shown.entry(key).or_insert(now),
            None => shown.get(&key).copied().unwrap_or(now),
        };
        let c = (now - since) as f32;
        (exhibit, light, told, c.min(exhibit.pace.hold))
    });
    if let Some((Exhibit { plan, pace, .. }, light, Some(told), c)) = played
        && let Ok(hull) = hulls.get(of.hull)
        && let Some(eye) = super::super::pending_viewer(eye.single())
    {
        let moment = Moment {
            plan,
            traces: &told.traces,
            pace,
            c,
            px: stage::px_in_battle(eye, hull.transform_point(plan.impact_point)),
            lit: None,
        };
        let mut strokes = Strokes::new(stage::pixel().1);
        moment.draw(&mut strokes, told.eyes.lift);
        stage::write(&mut buffers, light, &strokes.lanes());
        for (place, visibility) in &mut shells {
            moment.stand_round(place, visibility);
        }
    }
    let told = played.map(|(Exhibit { plan, pace, .. }, _, _, c)| (&**plan, &**pace, c));
    let standings = subject.live().standings(told);
    if tanks.get(of.tank).ok().map(|met| &met.standings) != Some(&standings) {
        commands.entity(of.tank).insert(DrawnAsMet {
            standings,
            scope: VisualScope::WORLD_EFFECT,
        });
    }
}

/// Log each edge of the x-ray's drawing, on `Time<Real>` — the frame-cost stream's clock
/// (`src/frame_cost.rs`), so `scripts/perf/pencam_cost.py` can window that stream by the x-ray.
pub(super) fn log_presence(state: Res<XRayState>, time: Res<Time<Real>>, mut on: Local<bool>) {
    let now = state.built.is_some();
    if now == *on {
        return;
    }
    let t = time.elapsed_secs_f64();
    if now {
        debug!("pen cam: the x-ray is on at t={t:.3} s (Time<Real>)");
    } else {
        debug!("pen cam: the x-ray is off at t={t:.3} s (Time<Real>)");
    }
    *on = now;
}

/// One health-bearing volume of the subject tank as its replicated state stands: its shown HP
/// points and its pool's size, in whole points.
#[derive(Clone, Debug, PartialEq)]
struct LiveBox {
    name: String,
    current: u32,
    max: u32,
    dead: bool,
}

/// Every health-bearing volume of the subject tank, of its places for shells those where one lies:
/// the HP points it shows (`ComponentHealth::shown`), its pool's size,
/// and whether its crew member is knocked out (`Dead`). On a network client `NetCrew` writes every
/// pool but a shell's, which is drawn full until it is lost.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LiveState(Vec<LiveBox>);

#[derive(QueryData)]
pub(super) struct LiveVolume {
    name: &'static Name,
    health: &'static ComponentHealth,
    dead: Has<Dead>,
    ammo: Option<&'static Ammo>,
}

impl LiveState {
    pub(super) fn read(
        volumes: &TankVolumes,
        gate: Option<&WeaponGate>,
        query: &Query<LiveVolume>,
    ) -> Self {
        let supply = gate.and_then(WeaponGate::shells);
        let lies = |ammo: &Ammo| supply.is_some_and(|supply| supply.lies_in(ammo.0));
        Self(
            volumes
                .iter()
                .filter_map(|volume| query.get(volume).ok())
                .filter(|volume| volume.ammo.is_none_or(lies))
                .map(|volume| LiveBox {
                    name: volume.name.as_str().to_owned(),
                    current: volume.health.shown(),
                    max: volume.health.points(),
                    dead: volume.dead,
                })
                .collect(),
        )
    }

    /// Each volume as the x-ray draws it, by its name, with a record `c` corner seconds into its picture.
    fn standings(&self, record: Option<(&Plan, &Pace, f32)>) -> HashMap<String, Standing> {
        let standing = |live: &LiveBox| {
            let took = record.and_then(|(plan, pace, c)| {
                let struck = plan.boxes.iter().zip(&pace.turns);
                let (at_shot, turn) = struck.into_iter().find(|(b, _)| b.name == live.name)?;
                let share = progress(c, (*turn)?, clock().fill_s.0.0);
                Some((at_shot.hp, ease_standard(share)))
            });
            live.standing(took)
        };
        (self
            .0
            .iter()
            .map(|live| (live.name.clone(), standing(live))))
        .collect()
    }
}

impl LiveBox {
    /// How it stands: as it does now, out of action with no point left or its crew member knocked out; or, of
    /// one that a record `took` HP from, `rise` of the way there from the points it had at the shot.
    fn standing(&self, took: Option<(u32, f32)>) -> Standing {
        // A volume without a pool loses nothing.
        let gone = |points: u32| match self.max {
            0 => 0.0,
            max => (1.0 - points as f32 / max as f32).clamp(0.0, 1.0),
        };
        let now = gone(self.current);
        match took {
            // Never fewer than now, or it would mend on the screen.
            Some((at_shot, rise)) if rise < 1.0 => {
                let share = gone(at_shot.max(self.current)).lerp(now, rise);
                if share > 0.0 {
                    Standing::Reduced(share)
                } else {
                    Standing::Whole
                }
            }
            _ => Standing::of(self.dead || (self.max > 0 && self.current == 0), now),
        }
    }
}

/// Whether `stored` is a victim projection of a shot on `life`: the struck player's copy, never the
/// shooter's.
pub(super) fn struck(stored: &StoredExplanation, life: TankLife) -> bool {
    stored.explanation.audience != Audience::Shooter && stored.explanation.struck == life
}

/// The record the x-ray draws for the player's own `life`: of its victim projections whose impact
/// is no longer waiting, strictly the newest ([`newest`]).
pub(super) fn latest(
    store: &ShotExplanations,
    life: TankLife,
) -> Option<(ExplanationKey, &StoredExplanation)> {
    newest(store, life, |stored| struck(stored, life))
}

/// The record the x-ray draws for a struck tank's `life`: of the shooter projections of hits on it
/// whose impact is no longer waiting, strictly the newest ([`newest`]). The store holds the
/// player's records alone, so every shooter projection in it is of a shot the player fired.
#[cfg(any(feature = "dev_ui", test))]
pub(super) fn latest_shot(
    store: &ShotExplanations,
    life: TankLife,
) -> Option<(ExplanationKey, &StoredExplanation)> {
    newest(store, life, |stored| {
        stored.explanation.audience == Audience::Shooter
    })
}

/// Of the stored records of hits on `life` that `admits` and whose impact is no longer waiting,
/// strictly the newest by [`Recency`] (the encounter's first contact, then completion, identity
/// for ties), never by arrival.
fn newest(
    store: &ShotExplanations,
    life: TankLife,
    admits: impl Fn(&StoredExplanation) -> bool,
) -> Option<(ExplanationKey, &StoredExplanation)> {
    store
        .live(life)
        .filter(|stored| admits(stored) && stored.presence != ImpactPresence::Pending)
        .map(|stored| {
            let key = ExplanationKey::of(&stored.explanation);
            (Recency::of(key, &stored.explanation), key, stored)
        })
        .max_by_key(|(recency, _, _)| *recency)
        .map(|(_, key, stored)| (key, stored))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage_cam::PenetrationReport;
    use crate::damage_cam::pen_cam::plan::tests::records;

    /// The live state of `record`'s components as they stood at its shot, as shown.
    fn at_shot(record: &PenetrationReport) -> LiveState {
        let live = record.components.iter().map(|component| LiveBox {
            name: component.name.clone(),
            current: component.shown(),
            max: component.count,
            dead: false,
        });
        LiveState(live.collect())
    }

    /// The live state of `record`'s components as its shot left them: the points each showed at
    /// the shot less the shown points the shot took ([`crate::damage_cam::BoxDose::shown_lost`]).
    fn after_shot(record: &PenetrationReport) -> LiveState {
        let mut live = at_shot(record);
        for (b, component) in live.0.iter_mut().zip(&record.components) {
            let dose = record.doses.iter().find(|dose| dose.volume == b.name);
            b.current -= dose.map_or(0, |dose| dose.shown_lost(component));
        }
        live
    }

    /// Each component of `live` with its `standings`, in `live`'s order.
    fn beside<'a>(
        live: &'a LiveState,
        standings: &HashMap<String, Standing>,
    ) -> Vec<(&'a LiveBox, Standing)> {
        assert_eq!(
            live.0.len(),
            standings.len(),
            "live's components and no other"
        );
        let stands = |b: &'a LiveBox| (b, standings[&b.name]);
        live.0.iter().map(stands).collect()
    }

    /// Moments of a record's picture: before the contact, from each turn through its fill, and the end.
    fn moments(pace: &Pace) -> Vec<f32> {
        let fill = clock().fill_s.0.0;
        let turns = pace.turns.iter().flatten();
        let rises = turns.flat_map(|turn| (0..=8).map(move |k| turn + fill * k as f32 / 8.0));
        let mut moments: Vec<f32> = rises.chain([0.0, pace.hold]).collect();
        moments.sort_by(f32::total_cmp);
        moments
    }

    /// Every component ends on its live state whatever the record says: the record as shot; the same with no HP points at
    /// the shot, a point more taken from each component it doses and no consequences; no record. Over live states as they
    /// stood at the shot, as the shot left them, at full, with no point left, and with every component knocked out. The
    /// player relies on it: the end is the tank as it stands. Mutant: an end read from the record.
    #[test]
    fn the_picture_ends_on_the_live_state() {
        let mut drawn = 0;
        for (stem, record) in records() {
            let mut rewritten = record.clone();
            for component in &mut rewritten.components {
                component.held = 0;
            }
            for dose in &mut rewritten.doses {
                dose.taken += crate::ballistics::POOL_UNITS_PER_HP;
            }
            rewritten.consequences.clear();
            let with = |change: fn(&mut LiveBox)| {
                let mut live = after_shot(&record);
                live.0.iter_mut().for_each(change);
                live
            };
            let lives = [
                at_shot(&record),
                after_shot(&record),
                with(|b| b.current = b.max),
                with(|b| b.current = 0),
                with(|b| b.dead = true),
            ];
            for live in lives {
                let now = live.standings(None);
                for told in [&record, &rewritten] {
                    let plan = Plan::through_glass(told);
                    let pace = Pace::of(&plan);
                    let end = live.standings(Some((&plan, &pace, pace.hold)));
                    assert_eq!(end, now, "{stem}");
                }
                for (b, stands) in beside(&live, &now) {
                    let share = (b.max > 0).then(|| 1.0 - b.current as f32 / b.max as f32);
                    let is_out = b.dead || (b.max > 0 && b.current == 0);
                    let as_live = Standing::of(is_out, share.unwrap_or(0.0));
                    assert_eq!(stands, as_live, "{stem} {}", b.name);
                    drawn += usize::from(stands != Standing::Whole);
                }
            }
        }
        assert!(drawn > 0, "a component with any of its pool gone");
    }

    /// A component the record took HP from stands as it did before the shot until its turn, and goes from there to its live
    /// state, never mending on the way; every other holds its live state from the first frame. Fixture data: every pool
    /// doubled, so that each had lost HP before the shot. The player relies on it: what the shot did is seen to happen, and
    /// nothing else moves. Mutants: a picture at its end from the first frame; a component the record does not name that
    /// starts whole.
    #[test]
    fn only_what_the_shot_struck_changes_and_it_never_mends() {
        let (mut rose, mut held) = (0, 0);
        for (stem, mut record) in records() {
            for component in &mut record.components {
                component.count *= 2;
            }
            let (before, live) = (at_shot(&record).standings(None), after_shot(&record));
            let now = live.standings(None);
            let plan = Plan::through_glass(&record);
            let pace = Pace::of(&plan);
            let at = |c: f32| live.standings(Some((&plan, &pace, c)));
            for (index, b) in plan.boxes.iter().enumerate() {
                let name = format!("{stem} {}", b.name);
                let Some(turn) = pace.turns[index] else {
                    for c in moments(&pace) {
                        assert_eq!(at(c)[&b.name], now[&b.name], "{name} at {c}");
                    }
                    held += 1;
                    continue;
                };
                assert_ne!(before[&b.name], now[&b.name], "{name}: nothing to show");
                assert_eq!(
                    at(turn)[&b.name],
                    before[&b.name],
                    "{name}: before its turn"
                );
                let mut last = 0.0;
                for c in moments(&pace) {
                    let gone = at(c)[&b.name].fill();
                    assert!(gone >= last, "{name}: mends at {c}");
                    last = gone;
                }
                rose += 1;
            }
        }
        assert!(rose > 0 && held > 0, "{rose}, {held}");
    }

    /// A component that holds more HP now than the record has it at the shot stands at its live state throughout. The player
    /// relies on it: one that started lower would mend on the screen. Mutant: a start read from the record alone.
    #[test]
    fn the_start_is_never_more_damaged_than_live() {
        let mut clamped = 0;
        for (stem, record) in records() {
            let live = after_shot(&record);
            let now = live.standings(None);
            let mut older = record.clone();
            for (component, b) in older.components.iter_mut().zip(&live.0) {
                component.held = b.current / 2 * crate::ballistics::POOL_UNITS_PER_HP;
            }
            let plan = Plan::through_glass(&older);
            let pace = Pace::of(&plan);
            for c in moments(&pace) {
                for (name, stands) in live.standings(Some((&plan, &pace, c))) {
                    let off = stands.fill() - now[&name].fill();
                    assert!(off.abs() < 1e-6, "{stem} {name} at {c}: {stands:?}");
                }
            }
            let turned = pace.turns.iter().zip(&live.0);
            clamped += turned
                .filter(|(turn, b)| turn.is_some() && b.current > 0)
                .count();
        }
        assert!(
            clamped > 0,
            "a component struck that is lower at the shot than live"
        );
    }
}
