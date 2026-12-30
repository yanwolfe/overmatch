//! The x-ray: a tank on the battlefield drawn as its damage model, the latest shot that struck it drawn
//! over it, its key ([`XRay`], X) a preference kept across lives. The game's damage model, game
//! state only. Its own presentation beside the corner slot: no corner, no stage copy, no exhibit.
//!
//! The tank is the tank viewer's to draw ([`DrawnAsMet`]), each component as it stands at the moment
//! ([`animate`]); in place of its own model, whose shadow stays (`crate::sight`). The record's
//! elements hang under the live hull ([`spawn_record`]), and its fields end at what the player's
//! camera has drawn, the world and the components alike. So the pose and the servos follow for free,
//! and no camera beside the player's draws anything for it.
//!
//! * **The subject.** Which tank, and whose records, the composition that mounts the x-ray chooses
//!   ([`XRaySubject`]): the player's own tank under its victim records (the game's, the default),
//!   or the tank of a combatant the player fires at under the player's shooter records of hits on
//!   it (the armour sandbox's). Everything below holds for either; [`Subject`] is the only reader
//!   of the choice.
//! * **When it draws.** The preference on, the subject drawable (the player's own tank: a life,
//!   not knocked out; a struck tank: its current life, knocked out too; either with its rig
//!   bound), the third-person view and no kill cam run ([`drive`]). Every deactivation — the key,
//!   a knockout of the player's tank or the run it starts, the gunner's optic, a new tank, a
//!   disconnect — ends it at once; the preference stays, so the x-ray returns on the next tank.
//! * **The components end on the live state.** Each settles on its live HP points over its pool, out
//!   of action as live has it ([`LiveState::boxes`]); a record's doses and
//!   consequences never reach it. A component the record reaches starts from its HP points at the
//!   shot, never fewer than its live points, and goes to that end at the record's reach time; any
//!   other — one the record does not reach or does not name, or every one with no record — holds its
//!   live state from the first frame.
//! * **The latest rule.** Of the subject's records of its current life whose impact is no longer
//!   waiting, strictly the newest by recency ([`latest`], [`latest_shot`]; a clean ricochet
//!   replaces an earlier penetration — a bounce is informative too). With none, the live state
//!   alone.
//! * **The clock.** A record plays once: from the moment it first shows (X on with it the latest,
//!   or its arrival while on), as the glass frame plays it, to its hold beat. Every later showing
//!   of the same record — X off and on, the optic and back, an older record back as the
//!   latest — continues that clock ([`XRayState::shown`]), so past the hold beat it is the held end; a
//!   record that lands while the x-ray is off waits for X. A connection forgets every clock with
//!   the store ([`forget_shown`]). The components' end follows the live state in the same showing.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};

use super::super::Knobs;
use super::super::fields::FieldsMaterial;
use super::super::material::GlowMaterial;
use super::super::picture::{PictureDetail, PictureJobs, ViewPictures};
use super::super::plan::{BoxPlan, Plan};
use super::super::stage::{self, FieldVolume, LineSeg, MarkItem, Piece, Playing, spawn_record};
use super::super::timeline::CornerKind;
use super::NewMatch;
use super::killcam::Victim;
use super::{Recency, RecordPictures};
use crate::ballistics::ComponentHealth;
use crate::command::Bindings;
use crate::damage::{Ammo, CrewStation, Dead, FunctionRole, TankKnockedOut, TankVolumes};
use crate::damage_cam::delivery::{
    ExplanationKey, ImpactPresence, ShotExplanations, StoredExplanation,
};
use crate::damage_cam::shapes::TankShapes;
use crate::damage_cam::wire::{Audience, TankLife};
use crate::damage_cam::{PenetrationReport, Role};
use crate::kind::Kind;
use crate::render_policy::VisualScope;
use crate::sight::SightMode;
#[cfg(any(feature = "dev_ui", test))]
use crate::tank::Tank;
use crate::tank::{Controlled, Rig as TankRig, ViewNode, WeaponGate};
use crate::tank_viewer::DrawnAsMet;
use crate::{CombatantId, CombatantLife};

/// The player's x-ray preference, which [`Bindings::xray`] toggles: kept across lives,
/// respawn, the map and a disconnect, so the x-ray returns on the next live tank.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct XRay {
    pub(crate) on: bool,
}

/// Whose tank the x-ray draws and whose records over it, set by the composition that
/// mounts it (module doc).
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum XRaySubject {
    /// The player's tank ([`Controlled`]) under its victim records, while it is not knocked out:
    /// knocked out, the death flow owns the view.
    #[default]
    OwnTank,
    /// The [`Tank`] of this combatant under the player's shooter records of hits on its current
    /// life, knocked out as well as live.
    #[cfg(any(feature = "dev_ui", test))]
    Struck(CombatantId),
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
            XRaySubject::Struck(combatant) => {
                let mut matching = self.tanks.iter().filter(|row| *row.1 == combatant);
                let row = matching.next()?;
                matching.next().is_none().then_some(row)
            }
        }
    }

    /// Whether the key reaches the preference: never while the player's own tank is knocked out
    /// or absent ([`toggle`]); a struck subject leaves the player's device alone.
    fn keyed(&self) -> bool {
        match *self.choice {
            XRaySubject::OwnTank => self.own.iter().any(|row| !row.6),
            #[cfg(any(feature = "dev_ui", test))]
            XRaySubject::Struck(_) => true,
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
            XRaySubject::Struck(_) => latest_shot(store, life),
        }
    }
}

/// Flip [`XRay`] on the key, while the cursor is captured (a menu or a pause takes the key)
/// and the subject takes it ([`Subject::keyed`]): the player's own tank knocked out, the death
/// flow owns the device and a press changes nothing, so a kill cam run never flips it.
pub(super) fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    bindings: Option<Res<Bindings>>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    subject: Subject,
    mut xray: ResMut<XRay>,
) {
    let pressed = bindings.is_some_and(|bindings| bindings.xray.just_pressed(&keys, &mouse));
    if pressed && subject.keyed() && crate::state::cursor_held(cursor) {
        xray.on = !xray.on;
    }
}

/// An element of the record the x-ray draws, under the live hull.
#[derive(Component, Clone, Copy)]
pub(super) struct XRayItem;

/// The x-ray's shell model, the round resting where the record ends.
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
    /// The game's damage-model view: each authored body scene, cached by its identity.
    shells: HashMap<&'static str, Handle<WorldAsset>>,
}

impl XRayState {
    /// The plan the x-ray draws, while built.
    #[cfg(test)]
    pub(super) fn plan(&self) -> Option<&Plan> {
        self.built.as_ref().map(|built| &*built.plan)
    }

    /// App seconds the record on show first showed, while built.
    #[cfg(test)]
    pub(super) fn since(&self) -> Option<f64> {
        self.built.as_ref().map(|built| built.since)
    }

    /// The record on show, while built with one.
    #[cfg(test)]
    pub(super) fn record(&self) -> Option<ExplanationKey> {
        self.built.as_ref().and_then(|built| built.of.record)
    }
}

/// What the x-ray draws from: anything else, and its elements are laid anew.
#[derive(PartialEq)]
struct Drawn {
    tank: Entity,
    /// The live hull's view node: the record's frame.
    hull: Entity,
    record: Option<ExplanationKey>,
    live: LiveState,
}

/// The x-ray as built.
struct Built {
    of: Drawn,
    /// App seconds the record on show first showed: its elements play from there.
    since: f64,
    plan: Arc<Plan>,
    /// The record's depth pictures as the x-ray draws them ([`Plan::show`]), which its volume
    /// reads; held while it shows the record.
    pictures: ViewPictures,
}

/// The x-ray's stores.
#[derive(SystemParam)]
pub(super) struct Stores<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    glows: ResMut<'w, Assets<GlowMaterial>>,
    volumes: ResMut<'w, Assets<FieldsMaterial>>,
    pictures: ResMut<'w, RecordPictures>,
}

/// Whether the x-ray draws this frame: the preference on, the third-person view, no kill cam run.
#[derive(SystemParam)]
pub(super) struct Viewing<'w> {
    xray: Res<'w, XRay>,
    sight: Option<Res<'w, SightMode>>,
    victim: Res<'w, Victim>,
}

impl Viewing<'_> {
    fn is_on(&self) -> bool {
        let sight = self.sight.as_deref();
        let third_person = sight.is_none_or(|&mode| mode == SightMode::ThirdPerson);
        self.xray.on && third_person && !self.victim.running()
    }
}

/// Lay the record's elements over the subject tank while the x-ray draws it, anew when the record,
/// the live state or the hull's drawn node changes; the moment it does not, or draws another tank,
/// the elements go and the tank is its own model again. After the kill cam's drive, whose run of
/// this frame it reads.
#[expect(
    clippy::too_many_arguments,
    reason = "the x-ray's builder: whether it draws, the clock, the record store, the subject, its own state, the asset server, the stores, the view nodes and its elements"
)]
pub(super) fn drive(
    mut commands: Commands,
    viewing: Viewing,
    time: Res<Time>,
    store: Option<Res<ShotExplanations>>,
    subject: Subject,
    mut state: ResMut<XRayState>,
    asset_server: Res<AssetServer>,
    mut stores: Stores,
    view_nodes: Query<&ViewNode>,
    items: Query<Entity, With<XRayItem>>,
) {
    let state = &mut *state;
    let seen = (subject.body().filter(|_| viewing.is_on()))
        .and_then(|(tank, rig)| Some((tank, rig, subject.life()?, subject.kind()?)));
    let tank = seen.map(|(tank, ..)| tank);
    if let Some(gone) = state.built.take_if(|built| Some(built.of.tank) != tank) {
        commands.entity(gone.of.tank).try_remove::<DrawnAsMet>();
        for item in &items {
            commands.entity(item).despawn();
        }
    }
    let Some((tank, rig, life, kind)) = seen else {
        return; // It draws nothing.
    };
    let latest = store
        .as_deref()
        .and_then(|store| subject.record(store, life));
    let of = Drawn {
        tank,
        hull: ViewNode::resolve(view_nodes.get(rig.hull).ok(), rig.hull),
        record: latest.map(|(key, _)| key),
        live: subject.live(),
    };
    // A record's first showing starts its clock; every later showing continues it. A new match has
    // forgotten it, whatever still stands.
    let is_shown = (of.record).is_none_or(|key| state.shown.contains_key(&key));
    if is_shown && state.built.as_ref().is_some_and(|built| built.of == of) {
        return;
    }
    let now = time.elapsed_secs_f64();
    let since = (of.record).map_or(now, |key| *state.shown.entry(key).or_insert(now));
    // The record it goes on showing, whose pictures it keeps; another's are asked for anew.
    let before = (state.built.take()).filter(|built| is_shown && built.of.record == of.record);
    for item in &items {
        commands.entity(item).despawn();
    }
    let report = latest.map(|(_, stored)| &stored.report);
    let shapes = match report {
        Some(report) => TankShapes::met(kind, report),
        None => TankShapes::of(kind, &Default::default()),
    };
    let mut plan = plan(report, &of.live, &shapes);
    if let Some(key) = of.record {
        stores.pictures.share(key, &mut plan);
    }
    let round_material = if plan
        .burst
        .as_ref()
        .is_some_and(|burst| burst.cone.is_some())
    {
        match plan.body {
            Some(model) => stage::shell_material(&asset_server, model),
            None => Handle::default(), // No authored body means no pieces to wear its material.
        }
    } else {
        Handle::default()
    };
    spawn_record(
        &mut commands,
        &mut stores.meshes,
        &mut stores.glows,
        &mut stores.volumes,
        &plan,
        CornerKind::Glass,
        of.hull,
        None,
        &round_material,
        (XRayItem, VisualScope::WORLD_EFFECT),
    );
    if plan.line.points.len() >= 2
        && let Some(model) = plan.body
    {
        let shell = state
            .shells
            .entry(model.scene)
            .or_insert_with(|| asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.scene)))
            .clone();
        commands.spawn((
            WorldAssetRoot(shell),
            Transform::IDENTITY,
            Visibility::Hidden,
            VisualScope::WORLD_EFFECT,
            XRayShell,
            XRayItem,
            ChildOf(of.hull),
        ));
    }
    state.built = Some(Built {
        of,
        since,
        plan: Arc::new(plan),
        pictures: before.map_or_else(ViewPictures::default, |built| built.pictures),
    });
}

/// A new match: the store's keys start over, and so do the records shown, the one on show with them
/// ([`drive`]).
pub(super) fn forget_shown(_new: On<NewMatch>, mut state: ResMut<XRayState>) {
    state.shown.clear();
}

/// Play the x-ray from its clock, corner seconds since the record first showed, held at the glass
/// frame's hold beat: the record's elements, and the tank's components as they stand at that
/// moment.
#[expect(
    clippy::too_many_arguments,
    reason = "one query per disjoint x-ray element plus two material stores, the queries kept disjoint by their `Without` filters"
)]
pub(super) fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<XRayState>,
    (detail, mut images, mut jobs): (
        Res<PictureDetail>,
        ResMut<Assets<Image>>,
        ResMut<PictureJobs>,
    ),
    knobs: Res<Knobs>,
    hulls: Query<&GlobalTransform>,
    tanks: Query<&DrawnAsMet>,
    mut glows: ResMut<Assets<GlowMaterial>>,
    mut fields: ResMut<Assets<FieldsMaterial>>,
    mut lines: Query<
        (
            &LineSeg,
            &MeshMaterial3d<GlowMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        (
            With<XRayItem>,
            Without<MarkItem>,
            Without<FieldVolume>,
            Without<XRayShell>,
        ),
    >,
    mut marks: Query<
        (&MarkItem, &MeshMaterial3d<GlowMaterial>, &mut Visibility),
        (With<XRayItem>, Without<LineSeg>, Without<FieldVolume>),
    >,
    mut volumes: Query<
        (&MeshMaterial3d<FieldsMaterial>, &mut Visibility),
        (
            With<XRayItem>,
            With<FieldVolume>,
            Without<LineSeg>,
            Without<MarkItem>,
        ),
    >,
    mut shell: Query<
        (&mut Transform, &mut Visibility),
        (
            With<XRayShell>,
            Without<LineSeg>,
            Without<MarkItem>,
            Without<FieldVolume>,
        ),
    >,
    mut pieces: Query<
        (&Piece, &mut Transform, &mut Visibility),
        (
            With<XRayItem>,
            Without<XRayShell>,
            Without<LineSeg>,
            Without<MarkItem>,
            Without<FieldVolume>,
        ),
    >,
) {
    let Some(built) = state.built.as_mut() else {
        return; // It draws nothing.
    };
    // The fields' pictures at the detail of the player's camera.
    if stage::field_box(&built.plan, CornerKind::Glass).is_some()
        && let Some(detail) = detail.xray
    {
        built
            .plan
            .show(&mut built.pictures, detail, &mut images, &mut jobs);
    }
    let built = &*built;
    let hold_from = stage::pace(&built.plan, CornerKind::Glass).hold_from;
    let c = ((time.elapsed_secs_f64() - built.since) as f32).min(hold_from);
    let playing = Playing::new(&built.plan, c, knobs.reduce_motion).drawing(built.pictures.drawn());
    for (mut pose, mut visibility) in &mut shell {
        match playing.shell() {
            Some(want) => {
                if *pose != want {
                    *pose = want;
                }
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for (piece, mut transform, mut visibility) in &mut pieces {
        playing.piece(piece, &mut transform, &mut visibility);
    }
    for (seg, material, mut transform, mut visibility) in &mut lines {
        playing.line(seg, material, &mut transform, &mut visibility, &mut glows);
    }
    for (mark, material, mut visibility) in &mut marks {
        playing.mark(mark, material, &mut visibility, &mut glows);
    }
    // The fields are drawn once their pictures are written.
    let hull = hulls.get(built.of.hull).ok();
    let prints = hull.and_then(|hull| playing.prints(hull));
    for (volume, mut visibility) in &mut volumes {
        playing.fields(volume, &mut visibility, prints.as_deref(), &mut fields);
    }
    let standings = playing.standings().collect();
    if tanks.get(built.of.tank).ok().map(|met| &met.standings) != Some(&standings) {
        commands.entity(built.of.tank).insert(DrawnAsMet {
            standings,
            scope: VisualScope::WORLD_EFFECT,
            cut: None,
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

/// The scripted preference: on from `from` to `to` app seconds, let go at `to`.
fn scripted(from: f32, to: f32) -> impl FnMut(Res<Time>, ResMut<XRay>, Local<bool>) {
    move |time: Res<Time>, mut xray: ResMut<XRay>, mut inside: Local<bool>| {
        let now = (from..to).contains(&time.elapsed_secs());
        if now != *inside {
            xray.on = now;
            *inside = now;
        }
    }
}

/// Dev-only, offline: `OVERMATCH_XRAY=<from>-<to>` holds the x-ray preference on from
/// `from` to `to` app seconds (`Time` as `Update` sees it) and lets it go at `to`, for captures.
/// Mounted only by the offline composition. User: `scripts/perf/run-pencam-cost.sh` sets it. An
/// operator's malformed, non-UTF-8 or unordered window refuses the start, never runs untimed.
pub(crate) fn scripted_xray_plugin(app: &mut App) {
    let Some(window) = crate::env_value("OVERMATCH_XRAY").unwrap_or_else(crate::refuse_start)
    else {
        return;
    };
    let (from, to) = parse_xray_window(&window)
        .unwrap_or_else(|error| crate::refuse_start(format!("OVERMATCH_XRAY={window:?}: {error}")));
    info!("pen cam: the x-ray is on from {from} s to {to} s (OVERMATCH_XRAY)");
    app.add_systems(Update, scripted(from, to).before(toggle));
}

/// The game's damage-model view: typed refusal of an operator's x-ray window.
#[derive(Debug, PartialEq, Eq)]
enum XrayWindowError {
    Syntax,
    Number,
    Bounds,
}

impl std::fmt::Display for XrayWindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Syntax => "expected <from>-<to> app seconds",
            Self::Number => "both endpoints must parse as app seconds",
            Self::Bounds => "endpoints must be finite with 0 <= from < to",
        })
    }
}

/// The operator's `<from>-<to>` seconds, parsed once at the input edge.
fn parse_xray_window(window: &str) -> Result<(f32, f32), XrayWindowError> {
    let (from, to) = window.split_once('-').ok_or(XrayWindowError::Syntax)?;
    let from = from
        .trim()
        .parse::<f32>()
        .map_err(|_| XrayWindowError::Number)?;
    let to = to
        .trim()
        .parse::<f32>()
        .map_err(|_| XrayWindowError::Number)?;
    if from.is_finite() && to.is_finite() && 0.0 <= from && from < to {
        Ok((from, to))
    } else {
        Err(XrayWindowError::Bounds)
    }
}

/// One health-bearing volume of the subject tank as its replicated state stands: its shown HP
/// points and its pool's size, in whole points.
#[derive(Clone, Debug, PartialEq)]
struct LiveBox {
    name: String,
    role: Role,
    current: u32,
    max: u32,
    dead: bool,
}

/// Every health-bearing volume of the subject tank, of its places for shells those where one lies,
/// in the tank's volume order: the HP points it shows (`ComponentHealth::shown`), its pool's size,
/// and whether its crew member is knocked out (`Dead`). On a network client `NetCrew` writes every
/// pool but a shell's, which is drawn full until it is lost.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LiveState(Vec<LiveBox>);

#[derive(QueryData)]
pub(super) struct LiveVolume {
    name: &'static Name,
    health: &'static ComponentHealth,
    dead: Has<Dead>,
    crew: Has<CrewStation>,
    ammo: Option<&'static Ammo>,
    function: Option<&'static FunctionRole>,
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
                    role: if volume.crew {
                        Role::Crew
                    } else if volume.ammo.is_some() {
                        Role::Ammo
                    } else if volume.function == Some(&FunctionRole::Engine) {
                        Role::Engine
                    } else {
                        Role::Module
                    },
                    current: volume.health.shown(),
                    max: volume.health.points(),
                    dead: volume.dead,
                })
                .collect(),
        )
    }

    /// Each volume as the x-ray draws it, its shape from `shapes`, ending on its live state: its
    /// pool, its live points, lost at none left or with its crew member knocked out. One that the
    /// box of its name in `record` reaches starts from that box's points at the shot, never fewer
    /// than its live points, and rises to the end at that box's reach time; any other starts at
    /// the end. Invariant: `hp - lost_hp` is its live points, so its settled share is live's.
    fn boxes(&self, shapes: &TankShapes, record: &[BoxPlan]) -> Vec<BoxPlan> {
        self.0
            .iter()
            .map(|live| {
                let shape = shapes.get(&live.name);
                let reached = record
                    .iter()
                    .find(|b| b.name == live.name)
                    .and_then(|b| Some((b.hp, b.reached_at?)));
                let hp = reached.map_or(live.current, |(hp, _)| hp.max(live.current));
                BoxPlan {
                    name: live.name.clone(),
                    role: live.role,
                    center: shape.map(|shape| shape.center()),
                    count: live.max,
                    hp,
                    line: 0.0,
                    field: 0.0,
                    lost_hp: hp - live.current,
                    reached_at: reached.map(|(_, reach)| reach),
                    lost: live.dead || (live.max > 0 && live.current == 0),
                }
            })
            .collect()
    }
}

/// The x-ray's plan: `record`'s path and cones, or no round at all without one, over `live`'s
/// components, posed in `shapes`, each rising from its state at `record`'s shot where the record
/// reaches it ([`LiveState::boxes`]).
pub(super) fn plan(
    record: Option<&PenetrationReport>,
    live: &LiveState,
    shapes: &TankShapes,
) -> Plan {
    match record {
        Some(report) => {
            let mut plan = Plan::new(report, shapes);
            plan.kind = CornerKind::Glass;
            plan.boxes = live.boxes(shapes, &plan.boxes);
            plan
        }
        None => Plan::bare(shapes, live.boxes(shapes, &[])),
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
    use crate::tank_viewer::Standing;

    /// The operator's x-ray window parses only as finite, ordered, non-negative seconds: the
    /// pricing script's `65-95` does, and a typo or reversed window is refused, never read as an
    /// untimed run (a mutant accepting any parse would take `95-65`).
    #[test]
    fn the_xray_window_parses_only_an_ordered_finite_span() {
        assert_eq!(parse_xray_window("65-95"), Ok((65.0, 95.0)));
        assert_eq!(parse_xray_window(" 0 - 1.5 "), Ok((0.0, 1.5)));
        for refused in ["95-65", "5-5", "65", "a-95", "65-inf", "NaN-3", ""] {
            assert!(parse_xray_window(refused).is_err(), "{refused:?}");
        }
    }

    /// Seventeen moments of a fill's rise, its start and its end among them.
    fn rises() -> impl Iterator<Item = f32> {
        (0..=16).map(|k| k as f32 / 16.0)
    }

    /// Every recorded scenario, by stem, with its tank's shapes as posed at its shot.
    fn records() -> Vec<(String, PenetrationReport, TankShapes)> {
        crate::damage_cam::pen_cam::plan::tests::records()
            .into_iter()
            .map(|(stem, report)| {
                let shapes = crate::damage_cam::pen_cam::plan::tests::shapes(&report);
                (stem, report, shapes)
            })
            .collect()
    }

    /// The live state of `record`'s components as they stood at its shot, as shown.
    fn standing(record: &PenetrationReport) -> LiveState {
        LiveState(
            record
                .components
                .iter()
                .map(|component| LiveBox {
                    name: component.name.clone(),
                    role: component.role,
                    current: component.shown(),
                    max: component.count,
                    dead: false,
                })
                .collect(),
        )
    }

    /// The live state of `record`'s components as its shot left them: the points each showed at
    /// the shot less the shown points the shot took ([`crate::damage_cam::BoxDose::shown_lost`]).
    fn after_shot(record: &PenetrationReport) -> LiveState {
        let mut live = standing(record);
        for (b, component) in live.0.iter_mut().zip(&record.components) {
            b.current -= record
                .doses
                .iter()
                .find(|dose| dose.volume == b.name)
                .map_or(0, |dose| dose.shown_lost(component));
        }
        live
    }

    /// `live` with every component `points` HP points lower: points lost since the shot that no
    /// record tells (fixture data).
    fn lower(live: &LiveState, points: u32) -> LiveState {
        let mut lower = live.clone();
        for b in &mut lower.0 {
            b.current = b.current.saturating_sub(points);
        }
        lower
    }

    /// How a live component stands once its fill has settled: the share of its pool gone, out
    /// of action with no point left or its crew member knocked out.
    fn settled(live: &LiveBox) -> Standing {
        let share = if live.max == 0 {
            0.0
        } else {
            (1.0 - live.current as f32 / live.max as f32).clamp(0.0, 1.0)
        };
        Standing::of(live.dead || (live.max > 0 && live.current == 0), share)
    }

    /// `plan`'s components beside `live`'s, after checking the plan draws live's components and
    /// no other, in their order.
    fn beside<'a>(
        plan: &'a Plan,
        live: &'a LiveState,
    ) -> impl Iterator<Item = (&'a BoxPlan, &'a LiveBox)> {
        assert_eq!(
            plan.boxes
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>(),
            live.0.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
            "the x-ray draws live's components"
        );
        plan.boxes.iter().zip(&live.0)
    }

    /// Every component's fill settles on its live state whatever the record says — the record
    /// as shot; the same with no HP points at the shot, a point more taken from each component
    /// it doses and no consequences; no record — over live states as they stood at the shot, as
    /// the shot left them, a point lower since, at full, and with every crew member knocked out.
    /// Every viewer of the x-ray relies on it: the end of every rise is the tank as it stands.
    /// A mutant that ends on the record's after-shot share, or takes its out-of-action state
    /// from the record's consequences, breaks it.
    #[test]
    fn the_fill_settles_on_the_live_state() {
        let mut drawn = 0;
        for (stem, record, shapes) in records() {
            let mut rewritten = record.clone();
            for component in &mut rewritten.components {
                component.held = 0;
            }
            for dose in &mut rewritten.doses {
                dose.taken += crate::ballistics::POOL_UNITS_PER_HP;
            }
            rewritten.consequences.clear();
            let shot = after_shot(&record);
            let mut full = standing(&record);
            for b in &mut full.0 {
                b.current = b.max;
            }
            let mut out = shot.clone();
            for b in out.0.iter_mut().filter(|b| b.role == Role::Crew) {
                b.dead = true;
            }
            for live in [standing(&record), lower(&shot, 1), shot, full, out] {
                for told in [Some(&record), Some(&rewritten), None] {
                    let plan = plan(told, &live, &shapes);
                    for (b, l) in beside(&plan, &live) {
                        assert_eq!(stage::standing(b, 1.0), settled(l), "{stem} {}", b.name);
                        drawn += usize::from(settled(l) != Standing::Whole);
                    }
                }
            }
        }
        assert!(drawn > 0, "a component with any of its pool gone");
    }

    /// A component the record reaches, and that had lost half its pool before the shot (fixture
    /// data: every pool doubled), starts where the record's own glass frame starts it — its
    /// state before the shot, at the record's reach time — and rises from there, never falling,
    /// to its live state. The victim relies on it: a fill at its end from the first frame shows a
    /// new shot's work before the picture reaches the component. A mutant that ignores the
    /// record, so nothing rises, breaks it.
    #[test]
    fn a_reached_component_rises_from_its_state_before_the_shot_to_live() {
        let mut rose = 0;
        for (stem, mut record, shapes) in records() {
            for component in &mut record.components {
                component.count *= 2;
            }
            let live = after_shot(&record);
            let shot = Plan::new(&record, &shapes);
            let plan = plan(Some(&record), &live, &shapes);
            for (b, l) in beside(&plan, &live) {
                let Some(r) = shot.boxes.iter().find(|r| r.name == b.name && r.struck()) else {
                    continue;
                };
                let name = format!("{stem} {}", b.name);
                assert!(r.reached_at.is_some(), "{name}: struck and never reached");
                assert_eq!(
                    b.reached_at, r.reached_at,
                    "{name}: the record's reach time"
                );
                let start = stage::standing(b, 0.0);
                assert_eq!(start, stage::standing(r, 0.0), "{name}: the record's start");
                assert_eq!(stage::standing(b, 1.0), settled(l), "{name}: the live end");
                assert_ne!(start, settled(l), "{name}: nothing rises");
                let mut last = 0.0;
                for rise in rises() {
                    let fill = stage::standing(b, rise).fill();
                    assert!(fill >= last, "{name}: falls at {rise}");
                    last = fill;
                }
                rose += 1;
            }
        }
        assert!(rose > 0, "a reached component the shot took HP from");
    }

    /// A record that has a component it reaches at fewer HP points at the shot than live holds
    /// now (fixture data: half the live points at the shot) never draws that component more
    /// damaged than live: its fill is the live state at every moment of the rise. The victim
    /// relies on it: a start more damaged than live would fall toward live, damage undone on
    /// screen. A mutant that drops the clamp of the start to live breaks it.
    #[test]
    fn the_start_is_never_more_damaged_than_live() {
        let mut clamped = 0;
        for (stem, record, shapes) in records() {
            let live = after_shot(&record);
            let mut older = record.clone();
            for component in &mut older.components {
                if let Some(l) = live.0.iter().find(|l| l.name == component.name) {
                    component.held = l.current / 2 * crate::ballistics::POOL_UNITS_PER_HP;
                }
            }
            let plan = plan(Some(&older), &live, &shapes);
            for (b, l) in beside(&plan, &live) {
                for rise in rises() {
                    assert_eq!(
                        stage::standing(b, rise),
                        settled(l),
                        "{stem} {} at {rise}",
                        b.name
                    );
                }
                clamped += usize::from(b.reached_at.is_some() && l.current / 2 < l.current);
            }
        }
        assert!(
            clamped > 0,
            "a reached component lower at the shot than live"
        );
    }

    /// A component the record does not reach holds its live state from the first frame through
    /// every moment of the rise: one the record does not name (fixture data: the record's first
    /// dosed component struck from it), one it names and never reached, and every one with no
    /// record — each a point lower since the shot, so each is drawn. The victim relies on it: a
    /// fill never waits on a reach the record does not have, nor starts from a state the record
    /// never stated. A mutant that rises from an untouched pool, or that takes the start of a
    /// named component the record never reached, breaks it.
    #[test]
    fn a_component_the_record_does_not_reach_holds_live_from_the_first_frame() {
        // Unnamed, named and never reached, no record.
        let mut held = [0; 3];
        for (stem, record, shapes) in records() {
            let Some(struck) = record.doses.first().map(|dose| dose.volume.clone()) else {
                continue;
            };
            let mut unnamed = record.clone();
            unnamed.components.retain(|c| c.name != struck);
            unnamed.doses.retain(|d| d.volume != struck);
            let live = lower(&after_shot(&record), 1);
            let reached = Plan::new(&unnamed, &shapes);
            for told in [Some(&unnamed), None] {
                let plan = plan(told, &live, &shapes);
                for (b, l) in beside(&plan, &live) {
                    let case = match told.and(reached.boxes.iter().find(|r| r.name == b.name)) {
                        Some(r) if r.reached_at.is_some() => continue,
                        Some(_) => 1,
                        None if told.is_some() => 0,
                        None => 2,
                    };
                    let name = format!("{stem} {}", b.name);
                    assert_ne!(
                        settled(l),
                        Standing::Whole,
                        "{name}: fixture data: less than whole"
                    );
                    assert_eq!(b.reached_at, None, "{name}: reached");
                    for rise in rises() {
                        assert_eq!(stage::standing(b, rise), settled(l), "{name} at {rise}");
                    }
                    held[case] += 1;
                }
            }
        }
        assert!(held.iter().all(|n| *n > 0), "{held:?}");
    }
}
