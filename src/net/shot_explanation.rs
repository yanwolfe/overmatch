//! The game's damage model: the pen cam's explanations on the wire. The authority builds each
//! [`RecordedShot`] once and sends each projection over [`ShotExplanationChannel`] to its one recipient's link: the shooter's and
//! the struck tank's player's, nobody else's. A client stores what arrives in [`ShotExplanations`]
//! and marks an explanation's impact drawn as its own shells draw the shot's authority outcomes
//! ([`AuthorityOutcomeDrawn`]).
//!
//! Of a hit on the player's own tank the client also keeps what the page after the battle shows, in [`HitsTaken`]: who
//! fired, by the match's own name for them, and the battle's clock at the contact.
//!
//! A recipient is resolved by combatant, not by tank life: the link that controls the combatant's
//! tank now, so a record of a knocked-out tank still reaches its player after the respawn.
//!
//! Under `SPIKE_SHOT_TRACE` both ends log the delivery to the shot-lifecycle trace: the server each
//! projection it sends (`xsend`) and each client link that connects or ends (`link`), a client
//! each explanation it stores (`xrx`, with its presence on arrival), each later presence change
//! (`xpres`) and each authority outcome it draws (`xdraw`). These systems and observers are
//! registered only when the trace resource exists at install, so an unarmed run carries none of
//! them. `scripts/shot/pencam_latency.py` joins the rows.

use std::collections::{BTreeSet, HashMap};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use lightyear::link::prelude::Endpoint;
use lightyear::prelude::server::{ClientOf, Server};
use lightyear::prelude::*;
use serde_json::json;

use super::battle::{BattlePhase, BattleState};
use super::battle_hud;
use super::protocol::{NetTank, ShotExplanationChannel};
use crate::CombatantId;
use crate::ballistics::AuthorityOutcomeDrawn;
use crate::damage::KnockoutHit;
use crate::damage_cam::delivery::{
    ExplanationKey, ImpactPresence, Receipt, ShotExplanations, expire_explanations,
};
use crate::damage_cam::hits::{HitsTaken, TakenHit};
use crate::damage_cam::pen_cam::game::{CloseCorner, NewMatch};
use crate::damage_cam::recorder::RecordedShot;
use crate::damage_cam::wire::{Audience, BuiltExplanation, ShotExplanation, ShotVocabulary};
use crate::shot_trace::ShotTrace;
use crate::sim_tick::SimTick;
use crate::state::GameplaySet;

pub(super) fn install_server(app: &mut App) {
    app.add_message::<RecordedShot>();
    if app.world().contains_resource::<ShotTrace>() {
        app.add_systems(
            FixedUpdate,
            send_traced_shot_explanations.after(GameplaySet),
        )
        .add_observer(trace_link_up)
        .add_observer(trace_link_down);
    } else {
        app.add_systems(FixedUpdate, send_shot_explanations.after(GameplaySet));
    }
}

pub(super) fn install_client(app: &mut App) {
    app.init_resource::<ShotExplanations>()
        .init_resource::<HitsTaken>()
        .add_observer(reset_shot_explanations)
        .add_observer(note_knockout)
        .add_observer(close_corner)
        .add_observer(note_outcome_drawn)
        .add_systems(
            Update,
            (receive_shot_explanations, expire_explanations).chain(),
        );
    if app.world().contains_resource::<ShotTrace>() {
        app.add_observer(trace_outcome_drawn)
            .add_systems(Update, trace_presence.after(expire_explanations));
    }
}

/// What sending explanations reads and writes, shared by the plain and the traced sender.
#[derive(SystemParam)]
struct ExplanationSend<'w, 's> {
    records: MessageReader<'w, 's, RecordedShot>,
    vocabulary: Res<'w, ShotVocabulary>,
    servers: Query<'w, 's, &'static Endpoint, With<Server>>,
    tanks: Query<'w, 's, (&'static CombatantId, &'static ControlledBy), With<NetTank>>,
    sender: ServerMultiMessageSender<'w, 's>,
}

impl ExplanationSend<'_, '_> {
    /// Build each finished record once and send each projection to the link controlling its
    /// combatant's tank, where that link is connected, calling `on_sent` for each one that entered
    /// transport. A bot's combatant has no link and is sent nothing. No life is checked: a record
    /// finished after its tank respawned is sent to the same player as history, and its struck life
    /// keeps it out of the new life's live view ([`ShotExplanations::live`]).
    fn send(&mut self, mut on_sent: impl FnMut(CombatantId, &ShotExplanation)) {
        if self.records.is_empty() {
            return;
        }
        let server = self
            .servers
            .single()
            .expect("explanation transport is installed with exactly one authority server");
        let links: HashMap<CombatantId, Entity> = self
            .tanks
            .iter()
            .map(|(&combatant, controlled)| (combatant, controlled.owner))
            .collect();
        for recorded in self.records.read() {
            let built = BuiltExplanation::build(&self.vocabulary, recorded)
                .expect("an authority record and its vocabulary share the certified blueprint and shot identity");
            for (combatant, explanation) in built.projections() {
                // A bot or a player whose tank/link has left has no recipient in this world.
                let Some(&link) = links.get(&combatant) else {
                    continue;
                };
                // The recipient may disconnect between recording and this delivery tick.
                if !server.collection().contains(&link) {
                    continue;
                }
                self.sender
                    .send_to_entities::<ShotExplanation, ShotExplanationChannel>(&explanation, [link])
                    .expect("registered explanations serialize into their live link's unbounded transport queue");
                on_sent(combatant, &explanation);
            }
        }
    }
}

fn send_shot_explanations(mut send: ExplanationSend) {
    send.send(|_, _| {});
}

fn send_traced_shot_explanations(mut send: ExplanationSend, mut trace: ResMut<ShotTrace>) {
    send.send(|combatant, explanation| {
        let mut row = explanation_fields(explanation);
        row["to"] = combatant.0.into();
        trace.row("xsend", explanation.completion_tick, explanation.shot, row);
    });
}

/// A client link connected (`up`) or ended (`down`). `scripts/shot/pencam_latency.py` reads these
/// rows for the run's precondition: exactly one `up` per client, and no `down` before the last send.
fn trace_link_up(
    add: On<Add<Connected>>,
    links: Query<(), With<ClientOf>>,
    timeline: Res<LocalTimeline>,
    mut trace: ResMut<ShotTrace>,
) {
    if links.contains(add.entity) {
        trace_link(&mut trace, &timeline, add.entity, "up");
    }
}

fn trace_link_down(
    remove: On<Remove<Connected>>,
    links: Query<(), With<ClientOf>>,
    timeline: Res<LocalTimeline>,
    mut trace: ResMut<ShotTrace>,
) {
    if links.contains(remove.entity) {
        trace_link(&mut trace, &timeline, remove.entity, "down");
    }
}

fn trace_link(trace: &mut ShotTrace, timeline: &LocalTimeline, link: Entity, event: &str) {
    trace.global_row(
        "link",
        timeline.tick().0,
        json!({ "ev": event, "link": link.to_bits() }),
    );
}

/// The Battle whose clock a hit is listed by.
#[derive(SystemParam)]
struct Battle<'w, 's> {
    /// None before the first snapshot and between links.
    states: Query<'w, 's, &'static BattleState>,
    /// The last Battle seen in combat, by its number, and when its combat ends: the deadline is gone from its state by the
    /// time a record of its last seconds arrives.
    combat: Local<'s, Option<(u32, SimTick)>>,
    time: Res<'w, Time<Fixed>>,
}

impl Battle<'_, '_> {
    /// The number of the Battle that is on.
    fn follow(&mut self) -> Option<u32> {
        let battle = self.states.iter().next()?;
        if let BattlePhase::Combat { ends_at, .. } = battle.phase {
            *self.combat = Some((battle.number, ends_at));
        }
        Some(battle.number)
    }

    /// What its clock showed at `tick`.
    fn clock_at(&self, number: Option<u32>, tick: u32) -> Option<String> {
        let (_, ends_at) = (*self.combat).filter(|(of, _)| Some(*of) == number)?;
        let seconds = battle_hud::seconds_left(ends_at, tick, self.time.timestep());
        Some(battle_hud::clock(seconds))
    }
}

/// Where an explanation goes that has arrived.
#[derive(SystemParam)]
struct Arrival<'w, 's> {
    vocabulary: Res<'w, ShotVocabulary>,
    time: Res<'w, Time<Virtual>>,
    battle: Battle<'w, 's>,
    store: ResMut<'w, ShotExplanations>,
    hits: ResMut<'w, HitsTaken>,
}

impl Arrival<'_, '_> {
    /// Into the store, and among the hits taken where it is of the player's own tank. `battle` is the one that is on.
    fn take(&mut self, explanation: ShotExplanation, battle: Option<u32>) {
        let (key, audience) = (ExplanationKey::of(&explanation), explanation.audience);
        let (shooter, tick) = (explanation.shot.combatant, explanation.contact_tick);
        let now = self.time.elapsed_secs_f64();
        let receipt = self.store.receive(explanation, &self.vocabulary, now);
        if receipt == Receipt::Stored && audience == Audience::Victim {
            let stored = self.store.get(&key).expect("it has just been stored");
            let hit = TakenHit {
                by: battle_hud::name(shooter),
                left: self.battle.clock_at(battle, tick),
                report: stored.report.clone(),
            };
            self.hits.take(battle, key, hit);
        }
    }
}

/// Take every explanation that has arrived. `Update`: lightyear clears an undrained receiver in `Last` every frame.
fn receive_shot_explanations(
    mut receivers: Query<&mut MessageReceiver<ShotExplanation>>,
    mut arrival: Arrival,
) {
    let battle = arrival.battle.follow();
    for mut receiver in &mut receivers {
        for explanation in receiver.receive() {
            arrival.take(explanation, battle);
        }
    }
}

/// The wire shows a [`KnockoutHit`] to the tank's own player alone.
fn note_knockout(
    add: On<Add<KnockoutHit>>,
    knockouts: Query<&KnockoutHit>,
    mut hits: ResMut<HitsTaken>,
) {
    let knockout = (knockouts.get(add.entity)).expect("an observed component is there");
    hits.note_knockout(knockout);
}

fn note_outcome_drawn(drawn: On<AuthorityOutcomeDrawn>, mut store: ResMut<ShotExplanations>) {
    store.drew(drawn.shot, drawn.ordinal);
}

/// The instant an explanation's impact can present: its authority outcome drawn (`xdraw`).
fn trace_outcome_drawn(drawn: On<AuthorityOutcomeDrawn>, mut trace: ResMut<ShotTrace>) {
    trace.row(
        "xdraw",
        None::<u32>,
        drawn.shot,
        json!({ "o": drawn.ordinal }),
    );
}

/// Trace each stored explanation on the frame it is first seen in the store (`xrx`: its arrival,
/// since this runs after the drain) and on the frame it leaves [`ImpactPresence::Pending`]
/// (`xpres`). `seen` and `pending` hold only keys at or above the store's oldest, which retention
/// never readmits below.
fn trace_presence(
    store: Res<ShotExplanations>,
    time: Res<Time<Virtual>>,
    mut trace: ResMut<ShotTrace>,
    mut seen: Local<BTreeSet<ExplanationKey>>,
    mut pending: Local<BTreeSet<ExplanationKey>>,
) {
    let now = time.elapsed_secs_f64();
    for (key, stored) in store.iter() {
        let kind = if seen.insert(*key) {
            if stored.presence == ImpactPresence::Pending {
                pending.insert(*key);
            }
            "xrx"
        } else if stored.presence != ImpactPresence::Pending && pending.remove(key) {
            "xpres"
        } else {
            continue;
        };
        let mut row = explanation_fields(&stored.explanation);
        row["pres"] = presence_name(stored.presence).into();
        row["vs"] = now.into();
        trace.row(kind, None::<u32>, stored.explanation.shot, row);
    }
    match store.iter().next() {
        Some((&oldest, _)) => {
            seen.retain(|key| *key >= oldest);
            pending.retain(|key| *key >= oldest);
        }
        None => {
            seen.clear();
            pending.clear();
        }
    }
}

/// An explanation's identity beyond its shot, for the trace: the struck life, the encounter, the
/// outcome a client draws as its impact, the authority's contact and completion ticks, and the
/// audience.
fn explanation_fields(explanation: &ShotExplanation) -> serde_json::Value {
    json!({
        "sc": explanation.struck.combatant.0,
        "sl": explanation.struck.life.0,
        "en": explanation.encounter,
        "o": explanation.outcome,
        "ct": explanation.contact_tick,
        "cpt": explanation.completion_tick,
        "aud": match explanation.audience {
            Audience::Shooter => "shooter",
            Audience::Victim => "victim",
        },
    })
}

fn presence_name(presence: ImpactPresence) -> &'static str {
    match presence {
        ImpactPresence::Pending => "pending",
        ImpactPresence::Presented => "presented",
        ImpactPresence::TimedOut => "timed_out",
    }
}

/// A new connection is a new match: its shots are not the last one's, and the pen cam is told.
fn reset_shot_explanations(
    _connected: On<Add<Connected>>,
    mut store: ResMut<ShotExplanations>,
    mut commands: Commands,
) {
    *store = default();
    commands.trigger(NewMatch);
}

/// The link ended: a corner explaining one of its shots closes with it.
fn close_corner(_ended: On<Remove<Connected>>, mut commands: Commands) {
    commands.trigger(CloseCorner);
}

#[cfg(test)]
mod tests;
