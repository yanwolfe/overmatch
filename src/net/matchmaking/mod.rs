//! The start screen's controls, which take a player into a match: one the matchmaking Worker finds
//! (`OVERMATCH_API`, or the build-time `OVERMATCH_DEFAULT_API`), or the one server they named
//! (`OVERMATCH_SERVER`), which JOIN connects to at once ([`Servers`]). `net::client` mounts it for
//! every player; a scripted client has no JOIN and connects by itself.
//!
//! - **Flow.** Startup fetches `GET /v1/locations?version=`, then every listed same-city beacon is
//!   probed ([`ping`]); the picker ([`picker`]) shows continents and locations with ping and match
//!   counts. Region lists start collapsed. Join posts the selection and the measured pings, then
//!   polls the ticket ([`ticket`])
//!   until `ready` or `failed`. A ready ticket is sent as [`MatchReady`]; `net::client` spawns the
//!   link to that address with that key.
//! - **Exits.** `net::client` owns the link and closes it with a [`MatchClosed`], which returns the
//!   lobby to idle: a link that never connects (shown as a failed join), the player's LEAVE MATCH
//!   ([`leave_ui`], sent as [`LeaveMatch`]), or a match whose server is gone (shown as the match's
//!   end). While the match's link is down the ticket is polled again; its `failed` is sent as
//!   [`ServerGone`].
//! - **Presence.** The lobby is the `Flow::Lobby` screen (no client link), over the Garage's room
//!   ([`crate::garage`]): its controls are spawned on entering it and leave with it, and its view
//!   systems run only there. [`Lobby`] persists, so a return to the lobby keeps the selection and
//!   the pings.
//! - **Threads.** Every HTTP call, DNS lookup and probe runs on its own thread ([`worker`]); the
//!   frame loop only drains finished replies.
//! - **Contract.** `backend/README.md` and `backend/contract/*.json`, held by [`contract`]'s tests.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::net::SocketAddr;

use bevy::prelude::*;
use lightyear::prelude::client::{Connected, NetcodeClient};

use crate::damage_cam::hits::{self, HitsTaken};
use crate::flow::Flow;
use crate::garage::Garage;

mod contract;
mod failure;
mod leave_ui;
mod lobby_ui;
mod picker;
mod ping;
mod ticket;
mod worker;

use contract::LocationsResponse;
#[cfg(test)]
pub(super) use lobby_ui::press_join;
use picker::PingTable;
pub(super) use ticket::ReadyMatch;
use ticket::{JoinFlow, Phase, StatusEvent, StatusOutcome};
use worker::{Reply, WorkerLink};

/// A ticket came back ready: connect to this match.
#[derive(Message, Debug, Clone, Copy)]
pub(super) struct MatchReady(pub(super) ReadyMatch);

/// `net::client` closed the match's link; the lobby is idle again. A cause is in the player's words
/// ([`ServerGone::told`]).
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub(super) enum MatchClosed {
    /// The match never took the player; shown as a failed join.
    Unreachable(String),
    /// The server went away after the player was in the match; shown as the match's end.
    Ended(String),
    /// The player left.
    Left,
}

/// Terminal outside-input and transport causes, retained locally until their presentation: to the
/// log by `Display`, to the player by [`ServerGone::told`].
/// This message is not part of the wire protocol.
#[derive(Message, Debug, Clone)]
pub(super) enum ServerGone {
    Construction(super::construction::ConstructionRefusal),
    Debris(super::debris_stress::PoseRefusal),
    Tank(super::tank_wire::TankRefusal),
    TickStamp(super::tick_stamp::StampRefusal),
    Stream(super::view_clock::StreamRefusal),
    Admission(super::admission::JoinRefusal),
    /// The Worker's reason.
    Matchmaking(String),
    Unreachable,
    StoppedAnswering,
}

impl ServerGone {
    /// What happened and what to do, in the player's words.
    pub(super) fn told(&self) -> Cow<'static, str> {
        match self {
            Self::Construction(_)
            | Self::Debris(_)
            | Self::Tank(_)
            | Self::TickStamp(_)
            | Self::Stream(_) => "The server sent something this version of the game can't use. \
                                  Join another match, and update the game if it happens again."
                .into(),
            Self::Admission(cause) => cause.message(),
            Self::Matchmaking(_) => "The match's server has stopped. Join another match.".into(),
            Self::Unreachable => {
                "The match's server does not answer. Try again, or join another one.".into()
            }
            Self::StoppedAnswering => {
                "The server stopped answering. Check your internet connection, then join again."
                    .into()
            }
        }
    }
}

impl std::fmt::Display for ServerGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Construction(cause) => cause.fmt(f),
            Self::Debris(cause) => cause.fmt(f),
            Self::Tank(cause) => cause.fmt(f),
            Self::TickStamp(cause) => cause.fmt(f),
            Self::Stream(cause) => cause.fmt(f),
            Self::Admission(cause) => f.write_str(&cause.message()),
            Self::Matchmaking(cause) => f.write_str(cause),
            Self::Unreachable => f.write_str("could not reach the match server"),
            Self::StoppedAnswering => f.write_str("it stopped answering"),
        }
    }
}

/// The player asked to leave the match.
#[derive(Message, Debug, Clone, Copy)]
pub(super) struct LeaveMatch;

/// The LEAVE MATCH button, for a windowed root that mounts the match screen.
pub(super) fn leave_ui_plugin(app: &mut App) {
    leave_ui::plugin(app);
}

/// Where a player's JOIN leads.
#[derive(Debug, Clone, Copy)]
pub(super) enum Servers<'a> {
    /// To a match the Worker at this URL finds.
    Worker(&'a str),
    /// To this one, which holds the development key.
    Named(SocketAddr),
}

/// What there is to join in.
#[derive(Debug, Clone, PartialEq)]
enum Locations {
    /// The one server the player named; there is no Worker to ask.
    Named(SocketAddr),
    Loading,
    /// Why there is no list, in the player's words.
    Failed(&'static str),
    Loaded(LocationsResponse),
}

/// The lobby's whole state; [`lobby_ui`] draws it and writes the player's choices back.
#[derive(Resource)]
struct Lobby {
    locations: Locations,
    pings: PingTable,
    selection: BTreeSet<String>,
    /// The selection is the player's own, of now or kept from an earlier run ([`Garage::regions`]); until
    /// then it follows the pings ([`tick_for_the_player`]).
    touched: bool,
    /// Continents whose locations are listed.
    expanded: BTreeSet<String>,
    flow: JoinFlow,
}

impl Default for Lobby {
    fn default() -> Self {
        Self {
            locations: Locations::Loading,
            pings: PingTable::new(),
            selection: BTreeSet::new(),
            touched: false,
            expanded: BTreeSet::new(),
            flow: JoinFlow::default(),
        }
    }
}

impl Lobby {
    fn groups(&self) -> Option<Vec<picker::GroupView>> {
        match &self.locations {
            Locations::Loaded(response) => Some(picker::groups(response, &self.pings)),
            _ => None,
        }
    }

    /// Take the list, ticked as the player `kept` it, where any of that is still listed.
    fn list(&mut self, response: LocationsResponse, kept: &BTreeSet<String>) {
        let listed = response.continents.iter().flat_map(|c| &c.locations);
        self.selection = (listed.map(|location| &location.id))
            .filter(|id| kept.contains(*id))
            .cloned()
            .collect();
        self.touched = !self.selection.is_empty();
        self.locations = Locations::Loaded(response);
    }

    /// What is ticked is the player's choice from now on.
    fn choose(&mut self, garage: &mut Garage) {
        self.touched = true;
        garage.choose_regions(self.selection.clone());
    }

    /// Fetch the location list again, and measure anew what it holds.
    fn reload(&mut self, link: &WorkerLink) {
        self.locations = Locations::Loading;
        self.pings.clear();
        link.fetch_locations(super::CLIENT_VERSION);
    }

    /// Start a join with the current selection; no-op unless idle with a selection.
    fn join(&mut self, link: &WorkerLink, now: f64) {
        let Some(groups) = self.groups() else { return };
        if self.selection.is_empty() {
            return;
        }
        let request = picker::join_request(super::CLIENT_VERSION, &groups, &self.selection);
        if let Some(generation) = self.flow.join(now) {
            info!(
                "matchmaking: join {:?} with pings {:?}",
                request.locations, request.pings
            );
            link.join(generation, request);
        }
    }
}

/// Mount the lobby.
pub(super) fn install(app: &mut App, servers: Servers) {
    crate::overlay::look::get();
    let locations = match servers {
        Servers::Worker(api) => {
            info!(
                "matchmaking: Worker {api}, version {}",
                super::CLIENT_VERSION
            );
            app.insert_resource(WorkerLink::new(api))
                .add_systems(Startup, request_locations);
            Locations::Loading
        }
        Servers::Named(addr) => Locations::Named(addr),
    };
    app.insert_resource(Lobby {
        locations,
        ..default()
    })
    .add_message::<MatchReady>()
    .add_message::<MatchClosed>()
    .add_message::<ServerGone>()
    .add_message::<LeaveMatch>()
    .add_observer(lobby_ui::clicked)
    .init_resource::<HitsTaken>()
    .add_systems(OnEnter(Flow::Lobby), lobby_ui::spawn)
    .add_systems(OnEnter(Flow::Joining), hits::forget)
    .add_systems(
        Update,
        (
            (
                receive_replies
                    .run_if(resource_exists::<WorkerLink>)
                    .before(super::client::RefusalHandling),
                take_closed.after(super::client::RefusalHandling),
                poll_ticket.run_if(resource_exists::<WorkerLink>),
            )
                .chain(),
            (
                lobby_ui::refresh_list,
                lobby_ui::refresh_join,
                lobby_ui::light_rows,
            )
                .after(poll_ticket)
                .run_if(in_state(Flow::Lobby)),
        ),
    );
}

fn request_locations(link: Res<WorkerLink>) {
    link.fetch_locations(super::CLIENT_VERSION);
}

fn receive_replies(
    link: Res<WorkerLink>,
    time: Res<Time<Real>>,
    garage: Res<Garage>,
    mut lobby: ResMut<Lobby>,
    mut ready: MessageWriter<MatchReady>,
    mut gone: MessageWriter<ServerGone>,
) {
    let replies = link.drain();
    if replies.is_empty() {
        return;
    }
    let now = time.elapsed_secs_f64();
    for reply in replies {
        match reply {
            Reply::Locations(Ok(response)) => {
                for location in response.continents.iter().flat_map(|c| &c.locations) {
                    link.probe(&location.id, location.beacon.as_ref());
                }
                lobby.list(response, garage.regions());
            }
            Reply::Locations(Err(failure)) => {
                warn!("matchmaking: locations unavailable: {failure}");
                lobby.locations = Locations::Failed(failure.told());
            }
            Reply::Ping { id, estimate } => {
                lobby.pings.insert(id, estimate);
            }
            Reply::Joined { generation, result } => {
                if let Err(failure) = &result {
                    warn!("matchmaking: join failed: {failure}");
                }
                lobby.flow.joined(generation, result, now);
            }
            Reply::Status {
                generation,
                outcome,
            } => {
                if let StatusOutcome::Rejected(failure) | StatusOutcome::Transient(failure) =
                    &outcome
                {
                    warn!("matchmaking: no news of the ticket: {failure}");
                }
                match lobby.flow.status(generation, outcome, now) {
                    StatusEvent::Ready(match_) => {
                        info!("matchmaking: ticket ready — server {}", match_.addr);
                        ready.write(MatchReady(match_));
                    }
                    StatusEvent::Unplaced(reason) => {
                        warn!("matchmaking: ticket failed: {reason}");
                    }
                    // Logged where the link is closed.
                    StatusEvent::ServerGone(reason) => {
                        gone.write(ServerGone::Matchmaking(reason));
                    }
                    StatusEvent::Nothing => {}
                }
            }
        }
    }
    tick_for_the_player(&mut lobby);
}

/// A join under way keeps what it asked for.
fn tick_for_the_player(lobby: &mut Lobby) {
    if lobby.touched || lobby.flow.busy() {
        return;
    }
    if let Some(groups) = lobby.groups() {
        lobby.selection = picker::default_selection(&groups);
    }
}

fn take_closed(mut closed: MessageReader<MatchClosed>, mut lobby: ResMut<Lobby>) {
    for closed in closed.read() {
        match closed {
            MatchClosed::Unreachable(told) => lobby.flow.connection_failed(told),
            MatchClosed::Ended(told) => lobby.flow.match_ended(told),
            MatchClosed::Left => lobby.flow.left(),
        }
    }
}

/// Poll the ticket while a join waits on it, and while the match it found has a link that is down.
fn poll_ticket(
    link: Res<WorkerLink>,
    time: Res<Time<Real>>,
    links: Query<Has<Connected>, With<NetcodeClient>>,
    mut lobby: ResMut<Lobby>,
) {
    let now = time.elapsed_secs_f64();
    let due = match lobby.flow.phase() {
        Phase::Waiting { .. } => lobby.flow.due_poll(now),
        Phase::Connecting { .. } if links.iter().any(|connected| !connected) => {
            lobby.flow.due_lost_poll(now)
        }
        _ => None,
    };
    if let Some((generation, ticket)) = due {
        link.poll(generation, ticket);
    }
}

/// Test seam (`net::client::hosted_e2e`): once the location list is loaded and every probe has
/// finished, select exactly `ids` and join as the Join button does. True once a join is under way.
#[cfg(test)]
pub(super) fn try_join(world: &mut World, ids: &[&str]) -> bool {
    let now = world.resource::<Time<Real>>().elapsed_secs_f64();
    world.resource_scope(|world, mut lobby: Mut<Lobby>| {
        if lobby.flow.busy()
            || !lobby
                .groups()
                .is_some_and(|groups| picker::settled(&groups))
        {
            return false;
        }
        lobby.selection = ids.iter().map(|id| (*id).to_owned()).collect();
        lobby.touched = true;
        lobby.join(world.resource::<WorkerLink>(), now);
        lobby.flow.busy()
    })
}

/// Test seam: what the lobby says of why the last join failed, if it did.
#[cfg(test)]
pub(super) fn join_failure(world: &World) -> Option<String> {
    world.resource::<Lobby>().flow.failure().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::{Continent, Location};
    use picker::Estimate;
    use ping::PingSummary;

    /// Fixture: two regions of one place each, the nearer listed second.
    fn listing() -> LocationsResponse {
        LocationsResponse {
            version: "fixture".into(),
            continents: ["far", "near"]
                .map(|id| Continent {
                    continent: id.into(),
                    matches: 0,
                    locations: vec![Location {
                        id: id.into(),
                        city: id.into(),
                        country: String::new(),
                        beacon: None,
                        matches: 0,
                    }],
                })
                .into(),
        }
    }

    /// What is ticked once the ping of `id` is known.
    fn ticked_after(lobby: &mut Lobby, id: &str, median_ms: f64) -> Vec<String> {
        let summary = PingSummary {
            median_ms,
            spread_ms: 0.0,
            samples: 1,
        };
        (lobby.pings).insert(id.into(), Estimate::Measured(summary));
        tick_for_the_player(lobby);
        lobby.selection.iter().cloned().collect()
    }

    /// JOIN is lit from the first ping on and leads to the nearest region known, until the player ticks for
    /// themselves: one that waited for the slowest probe, or took a tick back, would keep them from their match.
    /// The region lists stay collapsed.
    #[test]
    fn the_nearest_region_known_is_ticked_until_the_player_ticks_for_themselves() {
        let mut lobby = Lobby::default();
        lobby.list(listing(), &BTreeSet::new());
        assert_eq!(ticked_after(&mut lobby, "far", 80.0), ["far"]);
        lobby.flow.join(0.0);
        assert_eq!(ticked_after(&mut lobby, "near", 20.0), ["far"]);
        lobby.flow.cancel();
        assert_eq!(ticked_after(&mut lobby, "near", 20.0), ["near"]);
        lobby.touched = true;
        assert_eq!(ticked_after(&mut lobby, "far", 10.0), ["near"]);
        assert!(lobby.expanded.is_empty());
    }

    /// The regions a player ticked in an earlier run are ticked, however near another is; where none of them is
    /// listed any more, the nearest is: a kept one that still counted would leave JOIN off without a word.
    #[test]
    fn kept_regions_are_ticked_while_they_are_listed() {
        for (kept, ticked) in [("far", "far"), ("gone", "near")] {
            let mut lobby = Lobby::default();
            lobby.list(listing(), &BTreeSet::from([kept.into()]));
            assert_eq!(ticked_after(&mut lobby, "near", 20.0), [ticked]);
        }
    }
}
