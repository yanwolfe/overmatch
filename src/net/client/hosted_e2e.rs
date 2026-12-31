//! The hosted-match flow end to end, against a LIVE matchmaking Worker: two headless clients join
//! through the real pipeline and must land on the same server.
//!
//! ```text
//! OVERMATCH_API=https://overmatch-backend.vikng.workers.dev \
//!     cargo test --locked --lib hosted_e2e -- --ignored --nocapture
//! ```
//!
//! Each client mounts [`run`](super::run)'s lobby, connection driver, screen flow,
//! replica consumers and sim on the GPU-less plugin floor, including the real tank view loader
//! and scene spawner. The join is the menu's own (`matchmaking::try_join`: the selection set, then the
//! Join button's handler), selecting only [`LOCATION`]. Client B joins [`B_JOIN_DELAY`] after A, so
//! the Worker places B on the server A's join claimed, whether it is still starting or ready. Once
//! both are in the match and each sees both tanks, both disconnect cleanly, which starts the
//! server's empty timer.
//!
//! A run may start a billed Edgegap deployment, which then lives until its empty exit.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use avian3d::prelude::Position;

use super::*;
use crate::battle_mode::Lineup;
use crate::damage::{KnockoutReason, TankKnockedOut};
use crate::flow::Flow;
use crate::kind::Kind;
use crate::kind::livery::TurretNumber;
use crate::net::harness::Script;
use crate::net::input_arrival::FrameInput;
use crate::net::matchmaking::{self, MatchClosed, MatchReady, ReadyMatch, Servers};

/// The only location selected: a Worker location id from `GET /v1/locations`.
const LOCATION: &str = "Singapore";

/// From Join to a ready ticket: an Edgegap deployment start plus its first heartbeat.
const READY_DEADLINE: Duration = Duration::from_secs(240);
/// From a ready ticket to the match: the asset-gated first connect and the own tank's arrival.
const MATCH_DEADLINE: Duration = Duration::from_secs(90);
/// How long after A's join B joins.
const B_JOIN_DELAY: Duration = Duration::from_secs(5);
/// Frames run after `Disconnect` so its packets leave before the app drops.
const DISCONNECT_FRAMES: usize = 20;
/// The frame pacing of the headless runner (`run`'s `ScheduleRunnerPlugin::run_loop`).
const FRAME: Duration = Duration::from_millis(2);

/// What a client saw, in seconds since its Join.
#[derive(Debug)]
struct Outcome {
    label: &'static str,
    matched: ReadyMatch,
    ready_s: f64,
    connected_s: f64,
    in_match_s: f64,
    /// Both clients in the match and this one seeing both tanks.
    both_s: f64,
}

#[derive(Resource, Default)]
struct Probe {
    joined_at: Option<Instant>,
    ready: Option<(ReadyMatch, Instant)>,
    connected_at: Option<Instant>,
    unreachable: Option<String>,
    /// The tank each shot was drawn from.
    drawn_from: Vec<Entity>,
}

fn record_ready(mut ready: MessageReader<MatchReady>, mut probe: ResMut<Probe>) {
    if let Some(MatchReady(matched)) = ready.read().last() {
        probe.ready.get_or_insert((*matched, Instant::now()));
    }
}

fn record_unreachable(mut closed: MessageReader<MatchClosed>, mut probe: ResMut<Probe>) {
    for closed in closed.read() {
        if let MatchClosed::Unreachable(reason) = closed {
            probe.unreachable = Some(reason.clone());
        }
    }
}

fn record_connected(_: On<Add<Connected>>, mut probe: ResMut<Probe>) {
    probe.connected_at.get_or_insert_with(Instant::now);
}

fn record_drawn(shot: On<crate::ballistics::FireShell>, mut probe: ResMut<Probe>) {
    let source = shot.shooter.expect("a streamed fire names its tank");
    probe.drawn_from.push(source.tank);
}

/// `run`'s composition for a player on a GPU-less, window-less floor, bringing the tank a harness
/// script names. Only the first app in the process installs the global log subscriber.
fn client_app(servers: Servers, log: bool, brought: &Kind) -> App {
    let mut app = App::new();
    let plugins = crate::gpu_less_default_plugins(None);
    if log {
        app.add_plugins(plugins);
    } else {
        app.add_plugins(plugins.disable::<bevy::log::LogPlugin>());
    }
    // The GPU-less tank-glb workaround `run`'s headless path carries (see `headless_test`).
    app.insert_resource(crate::GPU_LESS_FORMATS);

    let tick_duration = crate::sim_tick::SIM_STEP.timestep;
    app.add_plugins(ClientPlugins { tick_duration });
    app.add_plugins(crate::net::plugin);
    app.add_plugins(physics::physics_plugins());
    app.add_plugins(SimPlugin);
    app.insert_resource(crate::ClientReplica);
    let script =
        Script::parse(&format!("(tank: {:?})", brought.id().to_string())).expect("a valid script");
    let lineup = app.world().resource::<Lineup>();
    let garage = garage(Some(&script), None, lineup).expect("a tank of the lineup");
    app.insert_resource(garage);
    // The matchmaker's state lives beside the Garage's controls, which needs the fonts and the overlay set.
    app.add_plugins((
        crate::ui_font::plugin,
        crate::flow::plugin,
        crate::overlay::plugin,
    ));

    crate::net::view_clock::install(&mut app);
    crate::net::frontier::install(&mut app);

    install_connection_lifecycle(&mut app);
    install_joined_link(&mut app, servers);
    install_screen_flow(&mut app);
    app.insert_resource(ClientLinkTemplate {
        client_id: std::hash::RandomState::new().build_hasher().finish(),
        conditioner: None,
        seeded: None,
    });
    app.add_plugins(crate::kind::look::plugin);
    // No device writes the input: the own tank's command stays idle unless a test writes it.
    install_replica_consumers(&mut app);

    app.init_resource::<Probe>()
        .add_observer(record_connected)
        .add_observer(record_drawn)
        .add_systems(Update, (record_ready, record_unreachable));
    crate::net::test_harness::finish(&mut app);
    app
}

/// In a match: the screen is the match's and the server's tank for this client has arrived.
fn in_match(app: &mut App) -> bool {
    let world = app.world_mut();
    *world.resource::<State<Flow>>().get() == Flow::InMatch
        && world
            .query_filtered::<(), With<NetControlled>>()
            .iter(world)
            .next()
            .is_some()
}

fn tanks(app: &mut App) -> usize {
    let world = app.world_mut();
    world
        .query_filtered::<(), With<NetTank>>()
        .iter(world)
        .count()
}

/// The shipped server and the players who have joined it, over loopback UDP, stepped together on the
/// test's thread.
struct Match {
    server: App,
    address: SocketAddr,
    clients: Vec<App>,
}

impl Match {
    fn open() -> Self {
        use crate::battle_mode::BattleMode;
        use crate::net::{server, test_harness};
        use lightyear::prelude::server::{ServerPlugins, ServerUdpIo, Start};

        let address = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), test_harness::free_port());
        let mut app = App::new();
        app.add_plugins(crate::server_plugin_floor().disable::<bevy::log::LogPlugin>())
            .add_plugins(ServerPlugins {
                tick_duration: crate::sim_tick::SIM_STEP.timestep,
            })
            .add_plugins((crate::net::plugin, physics::physics_plugins(), SimPlugin))
            .add_observer(server::attach_replication_sender)
            .add_systems(Update, open_gameplay_gate);
        crate::net::disclosure::install_server(&mut app);
        crate::net::shot_transport::install_server(&mut app);
        server::install_battle(&mut app, BattleMode::shipped());
        server::install_client_spawns(&mut app);
        server::install_fixed_input(&mut app);
        let endpoint = app
            .world_mut()
            .spawn((
                server::netcode_server(None, default()),
                LocalAddr(address),
                ServerUdpIo,
            ))
            .id();
        app.world_mut().trigger(Start { entity: endpoint });
        test_harness::finish(&mut app);
        Self {
            server: app,
            address,
            clients: Vec::new(),
        }
    }

    /// A further player presses JOIN, bringing `kind`, and reaches the match.
    fn join(&mut self, kind: &Kind) {
        self.clients
            .push(client_app(Servers::Named(self.address), false, kind));
        let mut pressed = false;
        self.until("a player reaches the match", |game| {
            let client = game.clients.last_mut().expect("the player just joining");
            pressed = pressed || matchmaking::press_join(client.world_mut());
            in_match(client)
        });
    }

    /// The player at `nth` leaves, and their app closes once its goodbye has left.
    fn leave(&mut self, nth: usize) {
        let world = self.clients[nth].world_mut();
        let link = world
            .query_filtered::<Entity, With<NetcodeClient>>()
            .single(world)
            .expect("a client in a match has its one link");
        world.trigger(Disconnect { entity: link });
        for _ in 0..DISCONNECT_FRAMES {
            self.step();
        }
        drop(self.clients.remove(nth));
    }

    fn step(&mut self) {
        self.server.update();
        for client in &mut self.clients {
            client.update();
        }
        thread::sleep(FRAME);
    }

    /// Step until `done`. DERIVED backstop: the boot allowance of the server and of one client, then
    /// the connection retry budget. It bounds a missing gate, not the time anything takes.
    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = crate::headless_test::BOOT_DEADLINE * 2
            + Duration::from_secs_f64(client_policy().reconnect_give_up_s.0);
        let started = Instant::now();
        while !done(self) {
            assert!(
                started.elapsed() < deadline,
                "never happened: {what}; clients: {:?}",
                (self.clients.iter_mut())
                    .map(|client| {
                        let connected = client.world().resource::<ConnectRetry>().connected_once;
                        (in_match(client), connected, tanks(client))
                    })
                    .collect::<Vec<_>>(),
            );
            self.step();
        }
    }

    /// Whether the server and every client have `count` tanks.
    fn everyone_has(&mut self, count: usize) -> bool {
        tanks(&mut self.server) == count
            && self.clients.iter_mut().all(|client| tanks(client) == count)
    }
}

/// JOIN must take its player into the match, in the tank they brought; every join relies on
/// the shipped connection, replica and screen wiring presenting the own tank without a renderer. The
/// two bring one tank in two years: a wire that told the tank and not its year, a server that dealt
/// tanks by turn, or a script whose tank was ignored, would put one of them in another.
#[test]
fn players_who_join_reach_the_match_over_real_udp() {
    let _udp = crate::net::test_harness::lock_real_udp_test();
    let lineup = crate::battle_mode::BattleMode::shipped().lineup(crate::kind::shipped());
    let brought = (lineup.tanks().find(|years| years.len() > 1))
        .expect("the fixture needs a tank of two years in the shipped lineup");
    let mut game = Match::open();
    for kind in &brought[..2] {
        game.join(kind);
    }
    game.until("both players have both tanks", |game| game.everyone_has(2));
    for (client, brought) in game.clients.iter_mut().zip(brought) {
        let world = client.world_mut();
        let own = world
            .query_filtered::<&Kind, With<NetControlled>>()
            .single(world)
            .expect("a player in a match owns one tank");
        assert_eq!(own.id(), brought.id());
    }
}

/// A peer's one tank of `combatant`.
fn tank_of(app: &mut App, combatant: CombatantId) -> Option<Entity> {
    let world = app.world_mut();
    let mut found = (world.query_filtered::<(Entity, &CombatantId), With<NetTank>>())
        .iter(world)
        .filter_map(|(tank, of)| (*of == combatant).then_some(tank))
        .collect::<Vec<_>>();
    assert!(found.len() <= 1, "{combatant:?} has {found:?}");
    found.pop()
}

/// The client's own tank, by the network and by the game, once both name it.
fn own_tank(client: &mut App) -> Option<Entity> {
    let world = client.world_mut();
    let own = (world
        .query_filtered::<Entity, With<NetControlled>>()
        .iter(world))
    .collect::<Vec<_>>();
    let game = (world
        .query_filtered::<Entity, With<GameControlled>>()
        .iter(world))
    .collect::<Vec<_>>();
    assert!(own.len() <= 1 && game.len() <= 1, "{own:?}, {game:?}");
    own.first().copied().filter(|own| game == [*own])
}

/// What a peer has of each tank out of action: the record of its end, its number and where it is.
fn out_of_action(app: &mut App) -> Vec<(TankKnockedOut, TurretNumber, Vec3)> {
    let world = app.world_mut();
    (world.query_filtered::<(&TankKnockedOut, &TurretNumber, &Position), With<NetTank>>())
        .iter(world)
        .map(|(record, number, position)| (*record, *number, position.0))
        .collect()
}

fn place(server: &App, tank: Entity) -> Vec3 {
    (server.world().get::<Position>(tank))
        .expect("a tank stands on the server")
        .0
}

/// FIXTURE: the authority's own transition of `tank`, its record given.
fn end(server: &mut App, tank: Entity, record: TankKnockedOut) {
    server.world_mut().entity_mut(tank).insert(record);
    server.world_mut().trigger(crate::damage::TankKnockout {
        tank,
        cause: crate::damage::KnockoutCause::NoKeyedRound,
    });
}

/// In the game's damage model a tank out of action stays when its player gets another, or leaves; one
/// in action goes with them. Every client has the same one, the player who comes later too: its
/// number, the record of its end and its place. It answers its player no more, and is nobody's. A
/// round is drawn from the one tank of its combatant, so a mark left on the old tank would cost every
/// client that player's shots.
#[test]
fn a_tank_out_of_action_outlasts_its_players_part_in_it() {
    let _udp = crate::net::test_harness::lock_real_udp_test();
    let kind = crate::kind::fixture();
    let mut game = Match::open();
    // FIXTURE: a wait the test does not sit out.
    let wait = crate::net::score::RespawnWait::new(Duration::from_millis(1));
    game.server.insert_resource(wait);
    game.join(kind);
    game.join(kind);
    game.until("both players have both tanks", |game| {
        game.everyone_has(2)
            && game
                .clients
                .iter_mut()
                .all(|client| own_tank(client).is_some())
    });
    let own = own_tank(&mut game.clients[0]).expect("just seen");
    let combatant = *(game.clients[0].world().get::<CombatantId>(own)).expect("a player's tank");
    let old = tank_of(&mut game.server, combatant).expect("the server's tank of the player");

    // FIXTURE: a record no default gives.
    let shells_burst = std::num::NonZeroU16::new(3).expect("not zero");
    let record = TankKnockedOut {
        reason: KnockoutReason::Cookoff { shells_burst },
        shells_left: 11,
    };
    end(&mut game.server, old, record);
    game.until("everyone reads the record", |game| {
        (game.clients.iter_mut()).all(|client| out_of_action(client).len() == 1)
    });
    // The throttle stays down through the parting.
    let mut input = game.clients[0].world_mut().resource_mut::<FrameInput>();
    input.command.throttle = 1.0;
    input.command.respawn = true;
    game.until("the player has another tank", |game| {
        game.everyone_has(3) && own_tank(&mut game.clients[0]).is_some_and(|tank| tank != own)
    });
    let next = tank_of(&mut game.server, combatant).expect("the player's next tank");
    assert_ne!(next, old);

    let from = place(&game.server, next);
    let mut asked = 0_u32;
    game.until(
        "the next tank drives, and everyone draws its shot",
        |game| {
            // FIXTURE: a trigger pressed again until the gun answers it.
            let mut input = game.clients[0].world_mut().resource_mut::<FrameInput>();
            input.command.fire_primary = asked.is_multiple_of(50);
            asked += 1;
            assert_eq!(
                game.server.world().get::<TankCommand>(old),
                Some(&TankCommand::default()),
                "the old tank answers its player"
            );
            let drawn = game.clients.iter_mut().all(|client| {
                let shooter = tank_of(client, combatant);
                let drawn_from = &client.world().resource::<Probe>().drawn_from;
                drawn_from.iter().any(|&tank| Some(tank) == shooter)
            });
            drawn && place(&game.server, next).distance(from) > 1.0
        },
    );

    game.join(kind);
    game.until("everyone has the old tank where it stands", |game| {
        let stands = out_of_action(&mut game.server);
        let [(record, number, place)] = stands[..] else {
            panic!("one tank is out of action: {stands:?}");
        };
        game.everyone_has(4)
            && game.clients.iter_mut().all(|client| {
                matches!(out_of_action(client)[..], [(same, painted, seen)]
                    if (same, painted) == (record, number) && seen.distance(place) < 0.1)
            })
    });
    let kept = *(game.server.world().get::<TankKnockedOut>(old)).expect("the old tank stays");
    assert_eq!(kept, record);

    game.leave(0);
    game.until("their tank in action goes with them", |game| {
        game.everyone_has(3)
    });
    let second = own_tank(&mut game.clients[0]).expect("the second player's tank");
    let second = *(game.clients[0].world().get::<CombatantId>(second)).expect("a player's tank");
    let second = tank_of(&mut game.server, second).expect("the server's tank of the player");
    end(&mut game.server, second, TankKnockedOut::crew_loss());
    game.leave(0);
    game.until("the second player has left", |game| {
        let world = game.server.world_mut();
        world.query::<&ControlledBy>().iter(world).count() == 1
    });
    game.until("both tanks out of action stay", |game| {
        game.everyone_has(3) && out_of_action(&mut game.clients[0]).len() == 2
    });
}

/// What the two client threads share: how many are in the match, and whether either gave up.
#[derive(Default)]
struct Shared {
    in_match: AtomicUsize,
    failed: AtomicBool,
}

/// One client from launch to a clean disconnect. Joins `delay` after `go` fires, and then fires
/// `joined`; disconnects once both clients are in the match and it sees both tanks.
fn drive(
    label: &'static str,
    api: String,
    log: bool,
    go: mpsc::Receiver<()>,
    delay: Duration,
    joined: Option<mpsc::Sender<()>>,
    shared: Arc<Shared>,
) -> Result<Outcome, String> {
    let result = session(label, &api, log, &go, delay, joined.as_ref(), &shared);
    if result.is_err() {
        shared.failed.store(true, Ordering::SeqCst);
    }
    result
}

fn session(
    label: &'static str,
    api: &str,
    log: bool,
    go: &mpsc::Receiver<()>,
    delay: Duration,
    joined: Option<&mpsc::Sender<()>>,
    shared: &Shared,
) -> Result<Outcome, String> {
    let mut app = client_app(Servers::Worker(api), log, crate::kind::fixture());
    let mut armed_at = None;
    let mut in_match_at = None;
    let fail = |stage: &str, reason: String| Err(format!("{label}: {stage}: {reason}"));
    let boot = Instant::now();
    loop {
        app.update();
        thread::sleep(FRAME);
        if shared.failed.load(Ordering::SeqCst) {
            return fail("abandoned", "the other client failed".into());
        }
        let joined_at = app.world().resource::<Probe>().joined_at;
        let Some(joined_at) = joined_at else {
            if boot.elapsed() > Duration::from_secs(90) {
                return fail("lobby", "no join within 90 s of boot".into());
            }
            if armed_at.is_none() && go.try_recv().is_ok() {
                armed_at = Some(Instant::now() + delay);
            }
            if armed_at.is_some_and(|at| Instant::now() >= at)
                && matchmaking::try_join(app.world_mut(), &[LOCATION])
            {
                app.world_mut().resource_mut::<Probe>().joined_at = Some(Instant::now());
                println!("[{label}] join sent, locations [{LOCATION}]");
                if let Some(joined) = joined {
                    let _ = joined.send(());
                }
            }
            continue;
        };
        if let Some(reason) = matchmaking::join_failure(app.world()) {
            return fail("join", reason);
        }
        if let Some(reason) = app.world().resource::<Probe>().unreachable.clone() {
            return fail("connect", reason);
        }
        let probe = app.world().resource::<Probe>();
        let (connected_at, ready) = (probe.connected_at, probe.ready);
        let seconds = |at: Instant| at.duration_since(joined_at).as_secs_f64();
        let Some((matched, ready_at)) = ready else {
            if joined_at.elapsed() > READY_DEADLINE {
                return fail("ticket", format!("not ready after {READY_DEADLINE:?}"));
            }
            continue;
        };
        if ready_at.elapsed() > MATCH_DEADLINE {
            let stage = if in_match_at.is_some() {
                "both"
            } else {
                "match"
            };
            return fail(
                stage,
                format!(
                    "not done {MATCH_DEADLINE:?} after the ticket (in match: {}, tanks seen: {})",
                    shared.in_match.load(Ordering::SeqCst),
                    tanks(&mut app)
                ),
            );
        }
        if in_match_at.is_none() {
            if !in_match(&mut app) {
                continue;
            }
            in_match_at = Some(Instant::now());
            shared.in_match.fetch_add(1, Ordering::SeqCst);
            println!("[{label}] in the match");
        }
        if shared.in_match.load(Ordering::SeqCst) < 2 || tanks(&mut app) < 2 {
            continue;
        }
        let outcome = Outcome {
            label,
            matched,
            ready_s: seconds(ready_at),
            connected_s: seconds(connected_at.expect("in a match implies connected")),
            in_match_s: seconds(in_match_at.expect("set above")),
            both_s: joined_at.elapsed().as_secs_f64(),
        };
        // The other client's own wait reads the count, so hold the link a moment past it.
        for _ in 0..DISCONNECT_FRAMES {
            app.update();
            thread::sleep(FRAME);
        }
        let link = app
            .world_mut()
            .query_filtered::<Entity, With<NetcodeClient>>()
            .single(app.world())
            .expect("a client in a match has its one link");
        app.world_mut().trigger(Disconnect { entity: link });
        for _ in 0..DISCONNECT_FRAMES {
            app.update();
            thread::sleep(FRAME);
        }
        println!("[{label}] disconnected");
        return Ok(outcome);
    }
}

#[test]
#[ignore = "live, by .agents/scratch/aws-provider-slice-3.md: needs OVERMATCH_API, may start a billed server"]
fn two_clients_join_the_same_hosted_match() {
    let api = std::env::var("OVERMATCH_API")
        .ok()
        .filter(|api| !api.is_empty())
        .expect("OVERMATCH_API names the live Worker");
    let shared = Arc::new(Shared::default());
    let (go_a, a_go) = mpsc::channel();
    let (a_joined, b_go) = mpsc::channel();
    let a = {
        let (api, shared) = (api.clone(), shared.clone());
        thread::spawn(move || drive("A", api, true, a_go, Duration::ZERO, Some(a_joined), shared))
    };
    let b = thread::spawn(move || drive("B", api, false, b_go, B_JOIN_DELAY, None, shared));
    go_a.send(()).expect("A is waiting to join");
    let a = a.join().expect("client A ran");
    let b = b.join().expect("client B ran");
    let (a, b) = (a.unwrap(), b.unwrap());
    for outcome in [&a, &b] {
        println!(
            "[{}] server {} | join->ready {:.1} s | join->connected {:.1} s (ready->connected \
             {:.1} s) | join->in match {:.1} s | join->both in, both tanks seen {:.1} s",
            outcome.label,
            outcome.matched.addr,
            outcome.ready_s,
            outcome.connected_s,
            outcome.connected_s - outcome.ready_s,
            outcome.in_match_s,
            outcome.both_s,
        );
    }
    assert_eq!(
        a.matched.addr, b.matched.addr,
        "both clients must be sent to the same server"
    );
    assert!(
        a.matched.key == b.matched.key,
        "both clients must hold the same match's key"
    );
}
