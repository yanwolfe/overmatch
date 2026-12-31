//! Authoritative dedicated-server composition root.

use core::time::Duration;
use std::net::{Ipv4Addr, SocketAddr};

use avian3d::prelude::{Position, RigidBody, Rotation};
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::{ScheduleSystem, SystemParam};
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;

use super::admission::JoinAdmission;
use super::admission::loadout::{JoinBattle, Loadout, LoadoutRefusal};
use super::battle::{BattleState, Boundary, CycleRules, HoldCommands, in_combat, places_tanks};
use super::disclosure::{CombatDisclosure, RespawnDisclosure, RespawnState, SpawnPickRefusal};
use super::hosting::{Hosted, HostedConfig};
use super::protocol::{
    LaunchedTurretPose, NetCrew, NetTank, ServoAngles, SetSpawnPoint, SpawnChannel, protocol_id,
};
use super::score::{Opening, RespawnGate, RespawnWait};
use super::spawn_placement::SpawnPlacement;
use super::{harness, open_gameplay_gate, physics, spawn_map};
use crate::battle_mode::{BattleMode, Lineup};
use crate::command::{ConsumeCommandEdges, ParsedTankCommand, TankCommand};
use crate::damage::TankKnockedOut;
use crate::hull_marks::HullMarks;
use crate::kind::Kind;
use crate::kind::livery::{TurretNumber, WornPaint};
use crate::provenance::Sourced;
use crate::sim_tick::TickSpan;
use crate::state::{GameplaySet, SimPhase};
// The spawn-height rule lives in `terrain_grid` (`spawn_pos`): ONE rule for every spawn path in
// every composition, so the offline duel, the lanes, the bot and the spawn-map overrides cannot
// drift apart. Spawn points here are HORIZONTAL (XZ) — Y is sampled at the moment of spawn, under
// the tank's own stance.
use crate::terrain_grid::{HeightGrid, spawn_pos};
// The spawn selector reads the world's standing geometry through the SAME encoding the analytic
// track field is built from (`world::TerrainMap` blocks → `TerrainBlock`), so the two cannot drift.
use crate::track::oracle::TerrainBlock;
use crate::world::{SpawnObstacles, TerrainMap};
use crate::{CombatantId, CombatantLife, SimPlugin};

const PORT: u16 = 5888;

/// The client connect token owns link timeout (`src/net/client.rs::netcode_link`),
/// which selects the pinned NetcodeConfig default. Hosting uses the same interval.
pub(super) fn connection_timeout() -> Duration {
    Duration::from_secs(NetcodeConfig::default().client_timeout_secs as u64)
}

pub fn run() {
    bot_policy();
    let hosted = match HostedConfig::from_env() {
        Ok(hosted) => hosted,
        Err(err) => {
            eprintln!("overmatch-server: fatal: {err}");
            std::process::exit(2);
        }
    };
    if let Some(config) = &hosted {
        super::hosting::install_panic_hook(config).unwrap_or_else(|err| {
            eprintln!("overmatch-server: fatal: could not start panic reporter: {err}");
            std::process::exit(2);
        });
    }
    let bind = harness::env_text("OVERMATCH_SERVER_BIND")
        .and_then(|value| bind_ip(value.as_deref()))
        .unwrap_or_else(harness::refuse_start);
    let bot_count = harness::env_text(BOT_LEVER)
        .and_then(|value| BotCount::from_value(value.as_deref()))
        .unwrap_or_else(harness::refuse_start);
    let mut app = App::new();
    app.add_plugins(crate::server_plugin_floor().set(bevy::log::LogPlugin {
        // This target only reports missing RenderApp extraction; the server has no GPU backend.
        filter: format!(
            "{},bevy_render::extract_resource=off",
            bevy::log::DEFAULT_FILTER
        ),
        ..default()
    }));
    super::server_host::log_startup();
    info!(
        "server: {}",
        super::compatibility::Compatibility::build_line()
    );
    // No GPU supplies compression support. Declare the loaders' existing NONE fallback explicitly;
    // the server allowlist carries only PNG textures, and the server opens no scene.
    app.insert_resource(bevy::image::CompressedImageFormatSupport(
        bevy::image::CompressedImageFormats::NONE,
    ));
    app.add_plugins(super::server_runner::plugin);
    app.add_plugins(super::plugin);
    super::disclosure::install_server(&mut app);
    super::construction::install_server(&mut app);
    // A capture plan's wall cue (`OVERMATCH_CAPTURE`, its `wall`): inert without one.
    crate::dev_capture::server_wall_plugin(&mut app);
    if let Err(err) = super::debris_stress::install_server(&mut app) {
        eprintln!("overmatch-server: fatal: {err}");
        std::process::exit(2);
    }
    super::he_stress::install_server(&mut app).unwrap_or_else(harness::refuse_start);
    super::loadtest::install(&mut app).unwrap_or_else(harness::refuse_start);
    app.add_plugins(physics::physics_plugins());
    app.add_plugins(SimPlugin);
    app.add_plugins(crate::trace::server_plugin);
    app.add_plugins(crate::cost::server_plugin);
    super::server_stats::install(&mut app).unwrap_or_else(harness::refuse_start);
    app.add_plugins(crate::shot_trace::server_plugin);
    super::shot_transport::install_server(&mut app);
    super::shot_explanation::install_server(&mut app);
    super::hull_marks::install_server(&mut app);
    // Lightyear visibility hooks require `ReplicationSender` on each remote link.
    app.add_observer(attach_replication_sender);

    let admission = JoinAdmission::default();
    app.insert_resource(admission.clone());
    let server = app
        .world_mut()
        .spawn((
            Name::new("Server"),
            netcode_server(hosted.as_ref(), admission),
            LocalAddr(SocketAddr::new(bind.into(), PORT)),
            ServerUdpIo,
        ))
        .id();
    app.add_systems(
        PostStartup,
        (move |mut commands: Commands| {
            commands.trigger(Start { entity: server });
            info!("server: starting, listening on {bind}:{PORT}");
        })
        .after(super::ram::prepare)
        .after(admit_spawn_levers),
    );
    app.add_systems(PostStartup, admit_spawn_levers);
    install_battle(&mut app, BattleMode::shipped());
    app.insert_resource(bot_count).init_resource::<BotSpawns>();
    install_spawn_picks(&mut app);
    install_client_spawns(&mut app);

    app.add_systems(
        Update,
        (
            // A bot stands clear of the frame's new players, so it is placed once they are.
            (
                spawn_bots.run_if(places_tanks),
                respawn_dead_bots.run_if(in_combat),
                commit_bot_spawns,
            )
                .chain()
                .after(commit_player_spawns),
            open_gameplay_gate,
        ),
    );
    install_fixed_input(&mut app);
    harness::install_server_drive(&mut app, harness::script(), bot_count.0);

    let hosting = hosted
        .as_ref()
        .map(Hosted::start)
        .transpose()
        .unwrap_or_else(|err| {
            eprintln!("overmatch-server: fatal: could not start hosting reporter: {err}");
            std::process::exit(2);
        });
    if let Some(hosting) = &hosting {
        hosting.install(&mut app);
    }

    app.run();
    if let Some(hosting) = hosting {
        hosting.finish();
    }
}

/// The production boundary of a player's stay: queue each link once, with the tank it brings, before
/// placing pending tanks, and settle its tank when it leaves.
pub(super) fn install_client_spawns(app: &mut App) {
    app.add_observer(on_player_left);
    app.init_resource::<PlayerSpawns>().add_systems(
        Update,
        (
            receive_loadouts,
            spawn_pending_tanks.run_if(places_tanks),
            commit_player_spawns,
        )
            .chain(),
    );
}

/// The next life stands, and the old tank is parted, before the drive (`SimPhase::DrivingForces`)
/// reads either's command.
fn player_respawn_system() -> ScheduleConfigs<ScheduleSystem> {
    (respawn_player_tanks.run_if(in_combat), commit_player_spawns)
        .chain()
        .in_set(GameplaySet)
        .before(SimPhase::DrivingForces)
        .before(ConsumeCommandEdges)
}

/// The Battle phase for this tick is committed before scripted inputs and the recorder read it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct BattleCycle;

/// Install the production Battle clock and score. The short-mode headless probe mounts this same
/// composition, with the same netcode gate, rather than reproducing the phase machine in a test.
pub(super) fn install_battle(app: &mut App, mode: BattleMode) {
    app.init_resource::<PendingClients>()
        .init_resource::<SpawnLane>()
        .init_resource::<SpawnOverrides>()
        .init_resource::<CombatantIds>()
        .init_resource::<JoinAdmission>()
        .insert_resource(CycleRules::new(&mode));
    super::score::install_server(
        app,
        RespawnWait::new(mode.respawn_wait),
        BattleState::default(),
    );
    app.insert_resource(SpawnPlacement::new(mode.spawn));
    app.add_systems(
        FixedUpdate,
        cycle_battles
            .in_set(BattleCycle)
            .after(super::protocol::publish_shot_clock)
            .before(HoldCommands)
            .before(GameplaySet),
    );
}

/// Advance before the Battle's hold and gameplay read this tick. No combatant or flying round
/// survives the results boundary; links with a [`Loadout`] persist and are queued together at the
/// next Battle, whose spawn pass places them into its rebuilt world.
#[expect(
    clippy::too_many_arguments,
    reason = "one atomic phase boundary spans clock, score, admission, connected links and combat cleanup"
)]
fn cycle_battles(
    clock: Res<crate::ShotClock>,
    rules: Res<CycleRules>,
    mut battles: Query<(&mut BattleState, &mut super::score::Scoreboard)>,
    admission: Res<JoinAdmission>,
    clients: Query<(Entity, &RemoteId), (With<ClientOf>, With<Connected>, With<Loadout>)>,
    mut pending: ResMut<PendingClients>,
    mut overrides: ResMut<SpawnOverrides>,
    mut lane: ResMut<SpawnLane>,
    combat: Query<Entity, Or<(With<NetTank>, With<crate::ballistics::Projectile>)>>,
    combatants: Query<&CombatantId, With<NetTank>>,
    mut commands: Commands,
) {
    let (mut battle, mut score) = battles
        .single_mut()
        .expect("server startup spawns exactly one Battle with its scoreboard");
    let previous = *battle;
    let mut next = *battle;
    match next.advance(clock.0, !clients.is_empty(), &rules, &score) {
        // Bots can already be placed while the empty server waits for a player.
        Boundary::Combat => {
            for &combatant in &combatants {
                score.enter_combat(combatant);
            }
        }
        Boundary::Results => {
            pending.0.clear();
            for root in &combat {
                commands.entity(root).despawn();
            }
        }
        Boundary::NextBattle => {
            score.0.clear();
            overrides.0.clear();
            *lane = SpawnLane::default();
            let number = next.number;
            commands.queue(move |world: &mut World| super::world_reset::start_next(world, number));
            pending.0 = clients
                .iter()
                .map(|(link, remote)| PendingJoin::new(link, remote.0))
                .collect();
        }
        Boundary::None => {}
    }
    admission.set_open(next.accepts_joins());
    if previous != next {
        *battle = next;
        info!(
            "server: Battle {} {:?} at tick {}",
            battle.number,
            battle.phase,
            clock.0.raw()
        );
    }
}

/// The address the UDP socket binds, from `OVERMATCH_SERVER_BIND`: every interface unless an IPv4
/// address is named. `127.0.0.1` keeps a local run off the network, and so out of the host
/// firewall's way. A value that is not an address is refused at launch rather than widened to
/// every interface.
fn bind_ip(value: Option<&str>) -> Result<Ipv4Addr, harness::LeverError> {
    match value.map(str::trim) {
        None | Some("") => Ok(Ipv4Addr::UNSPECIFIED),
        Some(value) => value.parse().map_err(|_| {
            harness::LeverError::invalid("OVERMATCH_SERVER_BIND", value, "an IPv4 address")
        }),
    }
}

/// The netcode endpoint. Hosted: the Worker's per-match key, and the player cap past which the handshake
/// answers `ServerFull`. Otherwise: the all-zero dev key every direct client's token is sealed with, and
/// [`most_players`].
pub(super) fn netcode_server(
    hosted: Option<&HostedConfig>,
    admission: JoinAdmission,
) -> NetcodeServer {
    let defaults = NetcodeConfig::default();
    NetcodeServer::new(NetcodeConfig {
        // Must match the tag the client's token is sealed under.
        protocol_id: protocol_id(),
        private_key: hosted.map_or([0; 32], HostedConfig::netcode_key),
        max_clients: hosted.map_or(most_players(), HostedConfig::capacity),
        // OFF: a manual token names the address the CLIENT dialled — the host's public IP and
        // mapped port — while this socket binds `0.0.0.0`, and netcode's check matches an
        // unspecified bind only against LOOPBACK token addresses. Left on, every non-loopback
        // client is dropped at the connection request (an `info!`, no error) and retries forever.
        // The server cannot know its own public address to list it in
        // `additional_expected_addresses`.
        server_addr_check: false,
        connection_request_handler: Some(std::sync::Arc::new(admission)),
        foreign_protocol_handler: Some(std::sync::Arc::new(
            super::compatibility::RefuseOtherBuilds,
        )),
        ..defaults
    })
}

/// The most players a server seats: netcode's default, for it seats as many as it is told. A hosted server's
/// operator may say fewer, and [`HostedConfig`] refuses more.
pub(super) fn most_players() -> usize {
    NetcodeConfig::default().max_clients
}

/// Links with a [`Loadout`] waiting for the server's next spawn pass. Every kind is loaded before
/// play, so this queue batches link setup and spawn work rather than waiting on view assets.
#[derive(Resource, Default)]
struct PendingClients(Vec<PendingJoin>);

/// One queued join; `waiting` marks one an earlier pass kept queued because no place was free.
#[derive(Clone, Copy)]
struct PendingJoin {
    link: Entity,
    client_id: PeerId,
    waiting: bool,
}

impl PendingJoin {
    fn new(link: Entity, client_id: PeerId) -> Self {
        Self {
            link,
            client_id,
            waiting: false,
        }
    }
}

/// Match-local combatant identities. `next` is never reused; player links retain their id across
/// respawn, and each bot, keyed by its index, retains its id across its timed respawns. `lives`
/// counts each combatant's spawns, the next [`CombatantLife`] to hand out.
#[derive(Resource, Default)]
struct CombatantIds {
    next: u64,
    players: bevy::platform::collections::HashMap<Entity, CombatantId>,
    bots: bevy::platform::collections::HashMap<u32, CombatantId>,
    lives: bevy::platform::collections::HashMap<CombatantId, u32>,
}

impl CombatantIds {
    fn allocate(&mut self) -> CombatantId {
        self.next = self.next.checked_add(1).expect(
            "combatant-id allocator exhausted u64; match cannot allocate another combatant",
        );
        CombatantId(self.next)
    }

    fn player(&mut self, link: Entity) -> CombatantId {
        if let Some(id) = self.players.get(&link) {
            return *id;
        }
        let id = self.allocate();
        self.players.insert(link, id);
        id
    }

    fn bot(&mut self, index: u32) -> CombatantId {
        if let Some(id) = self.bots.get(&index) {
            return *id;
        }
        let id = self.allocate();
        self.bots.insert(index, id);
        id
    }

    /// The life `combatant`'s next spawn is: 0 for its first, one more each time.
    fn life(&mut self, combatant: CombatantId) -> CombatantLife {
        let next = self.lives.entry(combatant).or_default();
        let life = CombatantLife(*next);
        *next = next
            .checked_add(1)
            .expect("combatant-life counter exhausted u32");
        life
    }
}

/// Insert the marker required by Lightyear's per-client visibility hooks before tank spawning.
pub(super) fn attach_replication_sender(add: On<Add<LinkOf>>, mut commands: Commands) {
    commands.entity(add.entity).insert(ReplicationSender);
}

/// Each link's lane about a fixed spawn point (a ram recipe's or a harness script's), so concurrent
/// tanks do not overlap at spawn. A link keeps its lane for every life of the Battle and a new link
/// takes the next, so the lanes in use are bounded by the Battle's links, never by its respawns.
#[derive(Resource, Default)]
struct SpawnLane {
    next: u32,
    of: bevy::platform::collections::HashMap<Entity, u32>,
}

impl SpawnLane {
    /// `link`'s lane, assigned on its first spawn of the Battle.
    fn of(&mut self, link: Entity) -> u32 {
        let Self { next, of } = self;
        *of.entry(link).or_insert_with(|| {
            let lane = *next;
            *next += 1;
            lane
        })
    }
}

/// Deterministic outward search pattern for an occupied spawn point: per-radius direction
/// tables of fixed unit vectors (exact constants — no trig at runtime, so every peer/replay
/// resolves the identical candidate), tried ring by ring through [`SPAWN_SEARCH_RINGS`]; the
/// first free candidate wins.
///
/// WHY per-radius counts: 8 fixed compass spokes leave 2π·48/8 ≈ 37.7 m arc gaps at the outer
/// ring — free ground the search never samples. Each ring's count is
/// `max(8, ceil(2πr / 8 m))` — DERIVED candidates at most ~8 m of arc apart, the fixed
/// search resolution — pinned by `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_8: [Vec2; 8] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(
        core::f32::consts::FRAC_1_SQRT_2,
        core::f32::consts::FRAC_1_SQRT_2,
    ),
    Vec2::new(0.0, 1.0),
    Vec2::new(
        -core::f32::consts::FRAC_1_SQRT_2,
        core::f32::consts::FRAC_1_SQRT_2,
    ),
    Vec2::new(-1.0, 0.0),
    Vec2::new(
        -core::f32::consts::FRAC_1_SQRT_2,
        -core::f32::consts::FRAC_1_SQRT_2,
    ),
    Vec2::new(0.0, -1.0),
    Vec2::new(
        core::f32::consts::FRAC_1_SQRT_2,
        -core::f32::consts::FRAC_1_SQRT_2,
    ),
];

/// 13 unit directions for the 16 m ring: cos/sin(2πk/13), CCW from +X — spacing
/// 2π·16/13 ≈ 7.73 m of arc (≤ the 8 m coverage target). Exact constants,
/// no runtime trig; near-zero components snapped to 0. Pinned by
/// `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_13: [Vec2; 13] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.885456, 0.46472317),
    Vec2::new(0.56806475, 0.82298386),
    Vec2::new(0.12053668, 0.99270886),
    Vec2::new(-0.3546049, 0.9350162),
    Vec2::new(-0.7485108, 0.66312265),
    Vec2::new(-0.97094184, 0.23931566),
    Vec2::new(-0.97094184, -0.23931566),
    Vec2::new(-0.7485108, -0.66312265),
    Vec2::new(-0.3546049, -0.9350162),
    Vec2::new(0.12053668, -0.99270886),
    Vec2::new(0.56806475, -0.82298386),
    Vec2::new(0.885456, -0.46472317),
];
/// 19 unit directions for the 24 m ring: cos/sin(2πk/19), CCW from +X — spacing
/// 2π·24/19 ≈ 7.94 m of arc (≤ the 8 m coverage target). Exact constants,
/// no runtime trig; near-zero components snapped to 0. Pinned by
/// `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_19: [Vec2; 19] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.94581723, 0.32469946),
    Vec2::new(0.7891405, 0.6142127),
    Vec2::new(0.54694813, 0.8371665),
    Vec2::new(0.24548548, 0.9694003),
    Vec2::new(-0.082579345, 0.9965845),
    Vec2::new(-0.40169543, 0.91577333),
    Vec2::new(-0.67728156, 0.7357239),
    Vec2::new(-0.87947375, 0.47594738),
    Vec2::new(-0.9863613, 0.16459459),
    Vec2::new(-0.9863613, -0.16459459),
    Vec2::new(-0.87947375, -0.47594738),
    Vec2::new(-0.67728156, -0.7357239),
    Vec2::new(-0.40169543, -0.91577333),
    Vec2::new(-0.082579345, -0.9965845),
    Vec2::new(0.24548548, -0.9694003),
    Vec2::new(0.54694813, -0.8371665),
    Vec2::new(0.7891405, -0.6142127),
    Vec2::new(0.94581723, -0.32469946),
];
/// 26 unit directions for the 32 m ring: cos/sin(2πk/26), CCW from +X — spacing
/// 2π·32/26 ≈ 7.73 m of arc (≤ the 8 m coverage target). Exact constants,
/// no runtime trig; near-zero components snapped to 0. Pinned by
/// `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_26: [Vec2; 26] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.97094184, 0.23931566),
    Vec2::new(0.885456, 0.46472317),
    Vec2::new(0.7485108, 0.66312265),
    Vec2::new(0.56806475, 0.82298386),
    Vec2::new(0.3546049, 0.9350162),
    Vec2::new(0.12053668, 0.99270886),
    Vec2::new(-0.12053668, 0.99270886),
    Vec2::new(-0.3546049, 0.9350162),
    Vec2::new(-0.56806475, 0.82298386),
    Vec2::new(-0.7485108, 0.66312265),
    Vec2::new(-0.885456, 0.46472317),
    Vec2::new(-0.97094184, 0.23931566),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-0.97094184, -0.23931566),
    Vec2::new(-0.885456, -0.46472317),
    Vec2::new(-0.7485108, -0.66312265),
    Vec2::new(-0.56806475, -0.82298386),
    Vec2::new(-0.3546049, -0.9350162),
    Vec2::new(-0.12053668, -0.99270886),
    Vec2::new(0.12053668, -0.99270886),
    Vec2::new(0.3546049, -0.9350162),
    Vec2::new(0.56806475, -0.82298386),
    Vec2::new(0.7485108, -0.66312265),
    Vec2::new(0.885456, -0.46472317),
    Vec2::new(0.97094184, -0.23931566),
];
/// 32 unit directions for the 40 m ring: cos/sin(2πk/32), CCW from +X — spacing
/// 2π·40/32 ≈ 7.85 m of arc (≤ the 8 m coverage target). Exact constants,
/// no runtime trig; near-zero components snapped to 0. Pinned by
/// `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_32: [Vec2; 32] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.98078525, 0.19509032),
    Vec2::new(0.9238795, 0.38268343),
    Vec2::new(0.8314696, 0.55557024),
    Vec2::new(0.70710677, 0.70710677),
    Vec2::new(0.55557024, 0.8314696),
    Vec2::new(0.38268343, 0.9238795),
    Vec2::new(0.19509032, 0.98078525),
    Vec2::new(0.0, 1.0),
    Vec2::new(-0.19509032, 0.98078525),
    Vec2::new(-0.38268343, 0.9238795),
    Vec2::new(-0.55557024, 0.8314696),
    Vec2::new(-0.70710677, 0.70710677),
    Vec2::new(-0.8314696, 0.55557024),
    Vec2::new(-0.9238795, 0.38268343),
    Vec2::new(-0.98078525, 0.19509032),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-0.98078525, -0.19509032),
    Vec2::new(-0.9238795, -0.38268343),
    Vec2::new(-0.8314696, -0.55557024),
    Vec2::new(-0.70710677, -0.70710677),
    Vec2::new(-0.55557024, -0.8314696),
    Vec2::new(-0.38268343, -0.9238795),
    Vec2::new(-0.19509032, -0.98078525),
    Vec2::new(0.0, -1.0),
    Vec2::new(0.19509032, -0.98078525),
    Vec2::new(0.38268343, -0.9238795),
    Vec2::new(0.55557024, -0.8314696),
    Vec2::new(0.70710677, -0.70710677),
    Vec2::new(0.8314696, -0.55557024),
    Vec2::new(0.9238795, -0.38268343),
    Vec2::new(0.98078525, -0.19509032),
];
/// 38 unit directions for the 48 m ring: cos/sin(2πk/38), CCW from +X — spacing
/// 2π·48/38 ≈ 7.94 m of arc (≤ the 8 m coverage target). Exact constants,
/// no runtime trig; near-zero components snapped to 0. Pinned by
/// `spawn_search_rings_are_unit_uniform_and_dense_enough`.
const SPAWN_DIRS_38: [Vec2; 38] = [
    Vec2::new(1.0, 0.0),
    Vec2::new(0.9863613, 0.16459459),
    Vec2::new(0.94581723, 0.32469946),
    Vec2::new(0.87947375, 0.47594738),
    Vec2::new(0.7891405, 0.6142127),
    Vec2::new(0.67728156, 0.7357239),
    Vec2::new(0.54694813, 0.8371665),
    Vec2::new(0.40169543, 0.91577333),
    Vec2::new(0.24548548, 0.9694003),
    Vec2::new(0.082579345, 0.9965845),
    Vec2::new(-0.082579345, 0.9965845),
    Vec2::new(-0.24548548, 0.9694003),
    Vec2::new(-0.40169543, 0.91577333),
    Vec2::new(-0.54694813, 0.8371665),
    Vec2::new(-0.67728156, 0.7357239),
    Vec2::new(-0.7891405, 0.6142127),
    Vec2::new(-0.87947375, 0.47594738),
    Vec2::new(-0.94581723, 0.32469946),
    Vec2::new(-0.9863613, 0.16459459),
    Vec2::new(-1.0, 0.0),
    Vec2::new(-0.9863613, -0.16459459),
    Vec2::new(-0.94581723, -0.32469946),
    Vec2::new(-0.87947375, -0.47594738),
    Vec2::new(-0.7891405, -0.6142127),
    Vec2::new(-0.67728156, -0.7357239),
    Vec2::new(-0.54694813, -0.8371665),
    Vec2::new(-0.40169543, -0.91577333),
    Vec2::new(-0.24548548, -0.9694003),
    Vec2::new(-0.082579345, -0.9965845),
    Vec2::new(0.082579345, -0.9965845),
    Vec2::new(0.24548548, -0.9694003),
    Vec2::new(0.40169543, -0.91577333),
    Vec2::new(0.54694813, -0.8371665),
    Vec2::new(0.67728156, -0.7357239),
    Vec2::new(0.7891405, -0.6142127),
    Vec2::new(0.87947375, -0.47594738),
    Vec2::new(0.94581723, -0.32469946),
    Vec2::new(0.9863613, -0.16459459),
];

/// The outward spawn search, inside the ~50 m budget: ring radii (m) ascending, each paired
/// with its direction table (see [`SPAWN_DIRS_8`] for the density rationale). Past the last
/// ring the request waits until a candidate is free.
const SPAWN_SEARCH_RINGS: [(f32, &[Vec2]); 6] = [
    (8.0, &SPAWN_DIRS_8),
    (16.0, &SPAWN_DIRS_13),
    (24.0, &SPAWN_DIRS_19),
    (32.0, &SPAWN_DIRS_26),
    (40.0, &SPAWN_DIRS_32),
    (48.0, &SPAWN_DIRS_38),
];

/// Each link's last accepted map pick, retained through respawns until disconnect or the next
/// Battle. Sender-derived link keys prevent choosing for another player. Initial joins use
/// automatic placement.
#[derive(Resource, Default)]
struct SpawnOverrides(bevy::platform::collections::HashMap<Entity, Vec2>);

/// Validate a requested spawn XZ: reject non-finite components outright (a NaN would NaN the solver
/// the moment the body is inserted), otherwise clamp into the placeable square
/// ([`spawn_map::spawn_limit`], inside the terrain edge). Pure, so the bound is unit-testable
/// without a world.
fn validate_spawn_request(half_extent: f32, request: SetSpawnPoint) -> Option<Vec2> {
    if !request.x.is_finite() || !request.z.is_finite() {
        return None;
    }
    Some(spawn_map::clamp_to_spawn_limit(
        half_extent,
        Vec2::new(request.x, request.z),
    ))
}

/// Resolution: metres two neighbouring lanes keep between their tanks' contact radii, so neither
/// rounding nor the little a tank shifts as it settles lets one stand in the next one's lane
/// ([`FreeGround`]).
const LANE_GAP_M: f32 = 1.0;

/// A lane's spawn POINT — horizontal, like every spawn definition. Lane 0 is the base point, so
/// the single-client case is unshifted.
pub(crate) fn lane_spawn_xz(base_xz: Vec2, lane: u32, radius: f32) -> Vec2 {
    base_xz + lane_offset(lane, radius * 2.0 + LANE_GAP_M)
}

/// A fixed spawn's lane whose point lies outside the placeable square: the lane is unavailable.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LaneUnavailable {
    lane: u32,
    xz: Vec2,
    limit: f32,
}

impl std::fmt::Display for LaneUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "lane {} at ({:.1}, {:.1}) lies outside the placeable square (±{:.1} m)",
            self.lane, self.xz.x, self.xz.y, self.limit
        )
    }
}

/// Lane `lane`'s fixed spawn among `poses` (a ram recipe's one, a harness script's list;
/// nonempty): its pose's point, the lane's place about that point, and the pose's turn. Lane `k`
/// takes pose `k`; a lane past the list stands that many lanes further about the last pose, so
/// one pose fans every link about it.
fn lane_pose(poses: &[(Vec2, Quat)], lane: u32) -> (Vec2, u32, Quat) {
    let own = (lane as usize).min(poses.len() - 1);
    let (at, rot) = poses[own];
    (at, lane - own as u32, rot)
}

/// Lane `lane`'s point about the fixed spawn point `at`, for bodies of `radius`, or why it has
/// none. Fixed points come from operator levers, so every derived point is checked here, before
/// the spawn rule, which treats a point outside the world span as a bug.
fn fixed_lane_xz(at: Vec2, lane: u32, radius: f32, limit: f32) -> Result<Vec2, LaneUnavailable> {
    let xz = lane_spawn_xz(at, lane, radius);
    if xz.abs().max_element() > limit {
        return Err(LaneUnavailable { lane, xz, limit });
    }
    Ok(xz)
}

/// The fixed spawns' operator levers, refused before play where a point they name lies outside the
/// placeable square: the harness script's spawn points (the lanes about its last are checked as
/// joins take them) and every circling bot's home; a scripted bot stands at a script point.
fn admit_spawn_levers(
    manifest: Res<crate::map::MapManifest>,
    lineup: Res<Lineup>,
    bots: Res<BotCount>,
    scripted: Option<Res<harness::ScriptedBotPoses>>,
) {
    let limit = spawn_map::spawn_limit(manifest.extent.half_extent());
    let radius = lineup.contact_radius();
    if let Some(unavailable) = harness::spawn_poses()
        .into_iter()
        .find_map(|(at, _)| fixed_lane_xz(at, 0, radius, limit).err())
    {
        harness::refuse_script::<()>(format!(
            "spawn_poses: {unavailable}; choose a point inside it"
        ));
    }
    let home = bot_policy().home;
    if scripted.is_none()
        && let Some(unavailable) =
            (0..bots.0).find_map(|bot| fixed_lane_xz(home, bot, radius, limit).err())
    {
        harness::refuse_start::<()>(format!(
            "{BOT_LEVER}={}: a bot's home {unavailable}; ask for fewer bots",
            bots.0
        ));
    }
}

/// The XZ footprint of a terrain block that stands on the map, or `None` for a block that IS ground
/// rather than something standing on it.
///
/// That distinction is the vertical test, taken against the block's OWN ground — the surface under
/// its centre, where `scatter` projected it — so the margin is the construction's own height. A block
/// whose top does not clear that surface is drivable ground (the flat-slab world's 1500 m ground
/// block, a buried course slab) and denies nothing. Against the CANDIDATE's ground the margin
/// would instead be the roof's clearance over `spawn_pos`'s max-over-footprint sample, which the
/// shipped map cuts to 0.08 m on one house.
///
/// The footprint is the [`TerrainBlock`] encoding the analytic track field is built from
/// (`track::terrain::build_track_field`) — the unit cube posed by the Transform — taken as its
/// world AABB: exact for an axis-aligned block, conservative for a yawed one.
fn block_footprint(block: &Transform, height: Option<&HeightGrid>) -> Option<Rect> {
    let (min, max) = TerrainBlock::new(block.translation, block.rotation, block.scale).world_aabb();
    let ground = height.map_or(0.0, |grid| {
        grid.height_at(block.translation.x, block.translation.z)
    });
    (max.y > ground).then(|| Rect::from_corners(Vec2::new(min.x, min.z), Vec2::new(max.x, max.z)))
}

/// Whether a [`block_footprint`] denies `candidate` to a tank of contact `radius`. The boundary is
/// OPEN, exactly like the tank test (touching at the required clearance is free).
fn footprint_denies(footprint: Rect, candidate: Vec2, radius: f32) -> bool {
    let denied = footprint.inflate(radius);
    candidate.cmpgt(denied.min).all() && candidate.cmplt(denied.max).all()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpawnBlockage {
    Occupied,
    StandingGeometry,
}

/// The ground one spawn pass hands out: what stands on the map, and every body on it. No new tank
/// stands within another's contact radius, whichever way its place was named: authored, a lane's, a
/// bot's home or a player's pick.
struct FreeGround {
    half_extent: f32,
    standing: Vec<Rect>,
    /// Each body's point and contact radius: every tank, in action or out of it, a turret off its
    /// tank, and each place this pass has handed out ([`Self::take`]).
    bodies: Vec<(Vec2, f32)>,
}

impl FreeGround {
    /// The map with no body on it.
    fn bare<'a>(
        half_extent: f32,
        height: Option<&HeightGrid>,
        blocks: impl IntoIterator<Item = &'a Transform>,
    ) -> Self {
        let standing = (blocks.into_iter())
            .filter_map(|block| block_footprint(block, height))
            .collect();
        Self {
            half_extent,
            standing,
            bodies: Vec::new(),
        }
    }

    /// Hand `xz` to a tank of contact `radius`: its commands are deferred, so the rest of the pass
    /// reads it here.
    fn take(&mut self, xz: Vec2, radius: f32) {
        self.bodies.push((xz, radius));
    }

    fn clear_of_bodies(&self, xz: Vec2, radius: f32) -> bool {
        (self.bodies.iter())
            .all(|(body, other)| xz.distance_squared(*body) >= (radius + other).powi(2))
    }

    /// `given` for a tank of contact `radius`, or the nearest free ground when a body stands there.
    /// Whoever named the place answers for the walls about it: an authored point or an operator's
    /// may lie nearer a yawed house than its footprint's box allows.
    fn at_or_near(&self, given: Vec2, radius: f32) -> Result<Vec2, SpawnBlockage> {
        if self.clear_of_bodies(given, radius) {
            Ok(given)
        } else {
            self.nearest(given, radius)
        }
    }

    /// The first free of the finite candidates at and about `desired` for a tank of contact
    /// `radius`. Bodies can move; standing footprints cannot clear through waiting,
    /// so they require a new pick.
    fn nearest(&self, desired: Vec2, radius: f32) -> Result<Vec2, SpawnBlockage> {
        let candidates = std::iter::once(desired).chain(SPAWN_SEARCH_RINGS.into_iter().flat_map(
            |(distance, dirs)| {
                dirs.iter().map(move |dir| {
                    spawn_map::clamp_to_spawn_limit(self.half_extent, desired + *dir * distance)
                })
            },
        ));
        let mut blockage = SpawnBlockage::StandingGeometry;
        for candidate in candidates {
            if (self.standing.iter())
                .any(|footprint| footprint_denies(*footprint, candidate, radius))
            {
                continue;
            }
            if self.clear_of_bodies(candidate, radius) {
                return Ok(candidate);
            }
            blockage = SpawnBlockage::Occupied;
        }
        Err(blockage)
    }
}

/// Parse outside coordinates once at receipt, then admit only picks with a candidate on clear
/// `ground`, which holds no body: occupancy is a retryable placement state.
fn check_spawn_pick(
    ground: &FreeGround,
    request: SetSpawnPoint,
    radius: f32,
) -> Result<Vec2, SpawnPickRefusal> {
    let xz =
        validate_spawn_request(ground.half_extent, request).ok_or(SpawnPickRefusal::NonFinite)?;
    match ground.nearest(xz, radius) {
        Ok(_) => Ok(xz),
        Err(SpawnBlockage::StandingGeometry) => Err(SpawnPickRefusal::NoClearGround),
        Err(SpawnBlockage::Occupied) => {
            unreachable!("ground with no body on it is blocked only by what stands there")
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Picks handed to evaluation, counted on the thread of the system that hands them over.
    static SPAWN_PICK_EVALUATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Drain every frame before Lightyear clears unread messages in `Last`. A pick that arrives with its
/// link's tank is checked for that tank.
fn install_spawn_picks(app: &mut App) {
    spawn_map::validate_spawn_map_data();
    app.add_systems(Update, receive_spawn_points.after(receive_loadouts));
}

/// The world a spawn is placed in: its ground, the terrain blocks and the constructions' bounds that
/// stand on it, and its tanks.
#[derive(SystemParam)]
struct SpawnWorld<'w, 's> {
    height: Option<Res<'w, HeightGrid>>,
    map: Res<'w, TerrainMap>,
    obstacles: Res<'w, SpawnObstacles>,
    tanks: Query<
        'w,
        's,
        (
            &'static Position,
            &'static Kind,
            &'static LaunchedTurretPose,
            Has<TankKnockedOut>,
        ),
        With<NetTank>,
    >,
}

impl SpawnWorld<'_, '_> {
    /// The map with no tank on it, against which a pick is checked.
    fn bare(&self) -> FreeGround {
        let height = self.height.as_deref();
        FreeGround::bare(
            spawn_map::world_half_extent(height),
            height,
            self.map.blocks.iter().chain(&self.obstacles.0),
        )
    }

    /// The map as a new tank finds it.
    fn free_ground(&self) -> FreeGround {
        let mut ground = self.bare();
        for (position, kind, turret, _) in &self.tanks {
            // A turret turns about its own origin inside the tank's contact radius, on it or off it.
            let radius = kind.body().contact_radius();
            ground.take(position.0.xz(), radius);
            if let Some((turret, _)) = turret.0 {
                ground.take(turret.xz(), radius);
            }
        }
        ground
    }

    /// Where the tanks in action are: the mode's distances are kept to these alone.
    fn in_action(&self) -> Vec<Vec2> {
        (self.tanks.iter())
            .filter(|(.., knocked_out)| !knocked_out)
            .map(|(position, ..)| position.0.xz())
            .collect()
    }
}

/// The mode's choice among the map's `points` for a tank of contact `radius`, each read where the
/// tank would stand: at the point, or on the nearest free ground to it. None while the mode's
/// minimum or the bodies about them deny them all.
fn automatic_place(
    placement: &mut SpawnPlacement,
    points: &crate::map::SpawnPoints,
    ground: &FreeGround,
    in_action: &[Vec2],
    radius: f32,
) -> Option<Vec2> {
    let places: Vec<Vec2> = (points.as_slice().iter())
        .filter_map(|&point| ground.at_or_near(point, radius).ok())
        .collect();
    placement.choose(&places, in_action)
}

/// Why a link's pick is refused. Its player reads the ground's reason on their tank; a link that
/// brought none has no tank to read it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickFault {
    NoLoadout,
    Ground(SpawnPickRefusal),
}

/// Evaluate each sending link's newest pick per frame, for the tank it brought. Superseded clicks do
/// not run placement or change its accepted destination. Nothing in a request names another player.
///
/// A pick reads the standing ground and its own tank alone, so the links' picks are evaluated on the
/// compute pool; their outcomes commit after it, in link order.
fn receive_spawn_points(
    mut receivers: Query<
        (
            Entity,
            Option<&Loadout>,
            &mut MessageReceiver<SetSpawnPoint>,
        ),
        With<ClientOf>,
    >,
    mut overrides: ResMut<SpawnOverrides>,
    world: SpawnWorld,
    mut own: Query<(&ControlledBy, &mut RespawnState)>,
    mut refused: Local<bevy::platform::collections::HashMap<Entity, PickFault>>,
) {
    use bevy::tasks::{ComputeTaskPool, ParallelSlice};
    refused.retain(|link, _| receivers.contains(*link));
    overrides.0.retain(|link, _| receivers.contains(*link));
    let mut picks: Vec<(Entity, SetSpawnPoint, Option<f32>)> = receivers
        .iter_mut()
        .filter_map(|(link, loadout, mut receiver)| {
            let request = receiver.receive().last()?;
            let radius = loadout.map(|loadout| loadout.kind().body().contact_radius());
            Some((link, request, radius))
        })
        .collect();
    if picks.is_empty() {
        return;
    }
    picks.sort_unstable_by_key(|&(link, ..)| link);
    #[cfg(test)]
    SPAWN_PICK_EVALUATIONS.set(SPAWN_PICK_EVALUATIONS.get() + picks.len());
    let ground = world.bare();
    let checked = picks.par_splat_map(ComputeTaskPool::get(), None, |_, picks| {
        picks
            .iter()
            .map(|&(link, request, radius)| {
                let checked = radius.ok_or(PickFault::NoLoadout).and_then(|radius| {
                    check_spawn_pick(&ground, request, radius).map_err(PickFault::Ground)
                });
                (link, checked)
            })
            .collect::<Vec<_>>()
    });
    for (link, checked) in checked.into_iter().flatten() {
        let pick_refusal = match checked {
            Err(PickFault::Ground(refusal)) => Some(refusal),
            Ok(_) | Err(PickFault::NoLoadout) => None,
        };
        // A phase boundary can remove the old root before this frame drains its last messages.
        for (controlled, mut state) in &mut own {
            if controlled.owner == link {
                let next = RespawnState {
                    pick_refusal,
                    ..*state
                };
                state.set_if_neq(next);
            }
        }
        match checked {
            Ok(xz) => {
                refused.remove(&link);
                overrides.0.insert(link, xz);
                debug!(
                    "server: link {link} set next spawn to ({:.1}, {:.1})",
                    xz.x, xz.y
                );
            }
            Err(reason) => {
                if refused.insert(link, reason) != Some(reason) {
                    warn!(
                        "server: refused spawn pick from link {link}: {reason:?}; previous spawn choice kept"
                    );
                }
            }
        }
    }
}

/// Symmetric X offsets around the base spawn point. HORIZONTAL, like the spawn points it shifts:
/// a lane fans a joining client sideways, it never decides how high the tank sits.
fn lane_offset(lane: u32, spacing: f32) -> Vec2 {
    let step = lane.div_ceil(2) as f32 * spacing;
    let sign = if lane % 2 == 1 { 1.0 } else { -1.0 };
    Vec2::new(sign * step, 0.0)
}

/// Why a tank a link states is not the one it brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum StatementFault {
    Refused,
    AfterAdmission,
}

/// Rule on the tanks each link states, in their order, until one is admitted: it queues the link for
/// its owned tank ([`spawn_pending_tanks`]), which every client interpolates from the authoritative
/// stream (ADR-0037). Each one this server does not field is answered with why. Until its tank is
/// admitted a link holds a seat and starts no Battle, so its opening has its own line in the log.
fn receive_loadouts(
    opened: Query<(Entity, &RemoteId), (With<ClientOf>, Added<Connected>, Without<Loadout>)>,
    mut links: Query<
        (
            Entity,
            &RemoteId,
            Has<Loadout>,
            &mut MessageReceiver<JoinBattle>,
            &mut MessageSender<LoadoutRefusal>,
        ),
        With<ClientOf>,
    >,
    lineup: Res<Lineup>,
    mut pending: ResMut<PendingClients>,
    // Each fault is logged once per link: a peer can state tanks without end.
    mut logged: Local<bevy::platform::collections::HashSet<(Entity, StatementFault)>>,
    mut commands: Commands,
) {
    logged.retain(|(link, _)| links.contains(*link));
    for (link, remote) in &opened {
        info!("server: link {link} opened by {remote}; it has brought no tank yet");
    }
    for (link, remote, mut admitted, mut receiver, mut answer) in &mut links {
        for join in receiver.receive() {
            if admitted {
                if logged.insert((link, StatementFault::AfterAdmission)) {
                    warn!(
                        "server: ignored a further tank of client {remote} (link {link}), which has brought one"
                    );
                }
                continue;
            }
            match Loadout::admit(join, &lineup) {
                Ok(loadout) => {
                    let tank = loadout.kind().id();
                    info!("server: client connected: {remote} (link {link}), bringing {tank}");
                    commands.entity(link).insert(loadout);
                    pending.0.push(PendingJoin::new(link, remote.0));
                    admitted = true;
                }
                Err(refusal) => {
                    answer.send::<SpawnChannel>(refusal);
                    if logged.insert((link, StatementFault::Refused)) {
                        warn!("server: refused client {remote} (link {link}): {refusal}");
                    }
                }
            }
        }
    }
}

/// Evaluate a grounded spawn for every queued client, for [`commit_player_spawns`], each in the tank
/// it brought.
#[expect(
    clippy::too_many_arguments,
    reason = "first spawn reads the checked map, mode, links, lanes and the world it is placed in"
)]
fn spawn_pending_tanks(
    mut pending: ResMut<PendingClients>,
    lineup: Res<Lineup>,
    mut lane: ResMut<SpawnLane>,
    mut placement: ResMut<SpawnPlacement>,
    mut ram: Option<ResMut<super::ram::Ram>>,
    manifest: Res<crate::map::MapManifest>,
    world: SpawnWorld,
    connected: Query<Option<&Loadout>, With<Connected>>,
    mut spawns: ResMut<PlayerSpawns>,
) {
    if pending.0.is_empty() {
        return;
    }
    let widest = lineup.contact_radius();
    let limit = spawn_map::spawn_limit(manifest.extent.half_extent());
    // A ram recipe names one spawn point and turn and a harness script one per lane
    // (`lane_pose`). Ordinary joins use map points, unturned. Either way Y is resolved from the
    // authority's ground at the moment of spawn.
    let fixed = if let Some(ram) = ram.as_deref_mut() {
        let (planned, rot) = ram.pose();
        vec![(planned.xz(), rot)]
    } else {
        harness::spawn_poses()
    };
    let mut ground = world.free_ground();
    let mut in_action = world.in_action();
    let mut queue = std::mem::take(&mut pending.0);
    // Joins take ground, lanes and identities in a declared priority, never arrival or query
    // order: one already waiting on occupancy first, then the lower client id. A join has no
    // combatant id until it spawns, so its key is the `PeerId` it connected with.
    queue.sort_by_key(|join| (!join.waiting, join.client_id));
    let mut joins: Vec<(Entity, PeerId, Loadout)> = Vec::new();
    let mut points: Vec<(&Kind, Vec2, Quat)> = Vec::new();
    // Serial: each place is chosen among those the earlier joins left.
    for join in queue {
        let PendingJoin {
            link, client_id, ..
        } = join;
        let Ok(loadout) = connected.get(link) else {
            // A queued join may disconnect while it waits for its place.
            continue;
        };
        let loadout = loadout.expect("a link is queued with the tank it brought");
        let kind = loadout.kind();
        let radius = kind.body().contact_radius();
        let (xz, rot) = if fixed.is_empty() {
            let points = &manifest.spawn_points;
            let xz = automatic_place(&mut placement, points, &ground, &in_action, radius);
            (xz, Quat::IDENTITY)
        } else {
            let (at, lane, rot) = lane_pose(&fixed, lane.of(link));
            match fixed_lane_xz(at, lane, widest, limit) {
                Ok(xz) => (ground.at_or_near(xz, radius).ok(), rot),
                Err(unavailable) => {
                    warn!("server: join of client {client_id} refused: its spawn {unavailable}");
                    continue;
                }
            }
        };
        let Some(xz) = xz else {
            // No place is free yet: keep this join queued until one is.
            pending.0.push(PendingJoin {
                waiting: true,
                ..join
            });
            continue;
        };
        ground.take(xz, radius);
        in_action.push(xz);
        joins.push((link, client_id, loadout.share()));
        if let Some(ram) = ram.as_deref_mut() {
            ram.admit_tank(kind);
        }
        points.push((kind, xz, rot));
    }
    let grounded = ground_spawns(world.height.as_deref(), &points);
    // Pushed in pass order, the order identities are allocated in.
    spawns
        .0
        .extend(joins.into_iter().zip(points).zip(grounded).map(
            |(((link, client_id, loadout), (_, _, rot)), pos)| PlayerSpawn {
                link,
                client_id,
                loadout,
                pos,
                rot,
                life: PlayerLife::Join,
            },
        ));
}

/// Player lives evaluated this update, in their declared priority, awaiting
/// [`commit_player_spawns`].
#[derive(Resource, Default)]
struct PlayerSpawns(Vec<PlayerSpawn>);

/// One player's tank grounded at its spawn, and the life it begins.
struct PlayerSpawn {
    link: Entity,
    client_id: PeerId,
    loadout: Loadout,
    pos: Vec3,
    rot: Quat,
    life: PlayerLife,
}

enum PlayerLife {
    /// A queued join's life, under the link's identity, allocated at commit on its first.
    Join,
    /// The next life of the player whose tank `left`, out of action, they part from: the combatant
    /// they stay, and the respawn state the new tank carries on.
    Next {
        left: Entity,
        combatant: CombatantId,
        previous: RespawnState,
    },
}

/// Commit the evaluated [`PlayerSpawns`] in push order: each life's identity, then its structural
/// changes. The one player step that takes [`CombatantIds`]; evaluation never holds it. Everything
/// the tanks of a kind share was prepared at load ([`Kind`]), so each spawn here only allocates its
/// entities, lays its few shells into the gun's places and inserts the kind's values with its links.
fn commit_player_spawns(
    mut spawns: ResMut<PlayerSpawns>,
    mut combatants: ResMut<CombatantIds>,
    mut commands: Commands,
) {
    if spawns.0.is_empty() {
        return;
    }
    for PlayerSpawn {
        link,
        client_id,
        loadout,
        pos,
        rot,
        life,
    } in spawns.0.drain(..)
    {
        match life {
            PlayerLife::Join => {
                let combatant = combatants.player(link);
                let life = combatants.life(combatant);
                spawn_player_tank(
                    &mut commands,
                    &loadout,
                    link,
                    client_id,
                    pos,
                    rot,
                    combatant,
                    life,
                );
            }
            PlayerLife::Next {
                left,
                combatant,
                previous,
            } => {
                part::<PlayerMarks>(&mut commands, left);
                let life = combatants.life(combatant);
                let fresh = spawn_player_tank(
                    &mut commands,
                    &loadout,
                    link,
                    client_id,
                    pos,
                    rot,
                    combatant,
                    life,
                );
                commands.entity(fresh).insert(RespawnState {
                    waiting: false,
                    ..previous
                });
                info!(
                    "server: player {client_id} respawn requested — parted from {left}, spawned {fresh}"
                );
            }
        }
    }
}

/// What a player's life puts on its tank, and all of it: the spawn inserts it whole and [`part`]
/// removes it whole.
#[derive(Bundle)]
struct PlayerMarks {
    combatant: CombatantId,
    life: CombatantLife,
    /// The owner marker, and the only one the client's game layer keys on: it rides
    /// `ControlledBy`'s owner-scoped visibility, not the prediction target. Its lifetime leaves the
    /// tank to [`on_player_left`].
    controlled: ControlledBy,
    /// What that marker replicates as. `ControlledBy` requires it, and a removal takes no required
    /// component along: left behind without the filter, it would tell every client the tank is
    /// theirs.
    marker: ControlledSend,
    respawn: RespawnState,
    respawn_shown: RespawnDisclosure,
}

impl PlayerMarks {
    fn of(link: Entity, combatant: CombatantId, life: CombatantLife) -> Self {
        Self {
            combatant,
            life,
            controlled: ControlledBy {
                owner: link,
                lifetime: Lifetime::Persistent,
            },
            marker: ControlledSend,
            respawn: RespawnState::default(),
            respawn_shown: RespawnDisclosure::to(link),
        }
    }
}

/// The parting. In the game's damage model a tank out of action stays on the map to the Battle's end;
/// its player or bot goes on in another, or leaves the match. Everything their life put on it, `M`,
/// goes in one removal, its command falls to neutral, and nobody is shown its inside any more. The
/// tank itself, with its marks, its number and the record of its end, stays as it is.
fn part<M: Bundle>(commands: &mut Commands, tank: Entity) {
    commands.entity(tank).remove::<M>().insert((
        CombatDisclosure::hidden(),
        TankCommand::default(),
        ParsedTankCommand::default(),
    ));
}

/// A player leaves the match: a tank in action goes with them, one out of action parts from them and
/// stays. Netcode marks the link before it despawns it, while its tank still names it.
fn on_player_left(
    left: On<Add<Disconnected>>,
    tanks: Query<(Entity, &ControlledBy, Has<TankKnockedOut>)>,
    mut commands: Commands,
) {
    for (tank, controlled, knocked_out) in &tanks {
        if controlled.owner != left.entity {
            continue;
        }
        if knocked_out {
            part::<PlayerMarks>(&mut commands, tank);
        } else {
            commands.entity(tank).despawn();
        }
    }
}

/// Construct an authoritative player tank. Initial join and respawn share this exact ownership
/// bundle so reacquisition cannot drift from first spawn.
#[expect(
    clippy::too_many_arguments,
    reason = "the authoritative tank's construction inputs: loadout, link, peer, pose and combatant identity"
)]
fn spawn_player_tank(
    commands: &mut Commands,
    loadout: &Loadout,
    link: Entity,
    client_id: PeerId,
    spawn_pos: Vec3,
    spawn_rot: Quat,
    combatant: CombatantId,
    life: CombatantLife,
) -> Entity {
    let kind = loadout.kind();
    let root = kind.spawn_with(
        commands,
        loadout.shells(),
        (
            (
                Name::new("Tank"),
                NetTank,
                PlayerMarks::of(link, combatant, life),
                (loadout.paint(), TurretNumber::of(combatant)),
                Transform::default(),
                // Authority body role and colliders enter the same command flush.
                RigidBody::Dynamic,
                Position(spawn_pos),
                // Explicit wire pose prevents Avian's required-component placeholder entering history.
                Rotation(spawn_rot),
                ServoAngles(kind.body().initial_servo_angles()),
                NetCrew::default(),
                LaunchedTurretPose::default(),
                CombatDisclosure::owner(link),
                Replicate::to_clients(NetworkTarget::All),
            ),
            (
                // Born empty in the spawn bundle, public.
                HullMarks::default(),
                // Clients build their own local skeleton; replicate only root state.
                DisableReplicateHierarchy,
                // ONE TIMELINE: every client interpolates every hull, the owner's included — the
                // own hull renders and drives from the server stream exactly like an opponent's.
                InterpolationTarget::to_clients(NetworkTarget::All),
            ),
        ),
    );
    info!("server: spawned tank {root} for client {client_id} — owner interpolates");
    root
}

/// Server command producers, ordered before parsing and the Battle's hold.
pub(crate) fn install_fixed_input(app: &mut App) {
    app.init_resource::<PlayerSpawns>().add_systems(
        FixedUpdate,
        (
            // A bot authors its command as a device does, before the parse and the Battle's hold.
            drive_bot
                .in_set(crate::cost::phases::FixedWork::BotBrain)
                .after(super::protocol::publish_shot_clock)
                .before(crate::command::ParseCommands),
            player_respawn_system(),
        ),
    );
}

/// An ownerless tank. Its home, turn and brain survive respawn; all are derived before the
/// initial complete tank spawn.
#[derive(Component, Clone, Copy)]
struct Bot {
    home: Vec2,
    turn: Quat,
    brain: BotBrain,
}

/// What a bot's life puts on its tank, and all of it, as [`PlayerMarks`] is a player's.
#[derive(Bundle)]
struct BotMarks {
    combatant: CombatantId,
    life: CombatantLife,
    bot: Bot,
    /// `Name` is not replicated; this identifies a bot to the client HUD.
    shown: super::protocol::NetBot,
}

/// What commands a [`Bot`].
#[derive(Clone, Copy)]
enum BotBrain {
    /// [`drive_bot`]: the authored cycle of stretches, and a primary click in the bot's identity
    /// slot of the primary cycle.
    Circling {
        /// How far into the drive cycle the bot is when the clock reads zero, in ticks.
        drive_phase: u32,
        fire_period: TickSpan,
        fire_phase: u32,
    },
    /// The server's harness script, as it drives every tank under it
    /// (`harness::Script::server_drives`); it never fires.
    Scripted,
}

impl Bot {
    /// Uniform identity slots over the primary cycle prevent a simultaneous spawn/combat release
    /// from inventing a volley, and over the drive cycle they keep a match's bots from all turning
    /// at once. A zero-duration mechanism still fires at most once per tick.
    fn circling(home: Vec2, index: u32, count: u32, primary_interval: TickSpan) -> Self {
        assert!(index < count, "a bot index belongs to its spawn cohort");
        let fire_period = primary_interval.at_least_one();
        let slot = |period: u32| (u64::from(index) * u64::from(period) / u64::from(count)) as u32;
        Self {
            home,
            turn: BOT_SPAWN_TURN,
            brain: BotBrain::Circling {
                drive_phase: slot(bot_policy().cycle_ticks()),
                fire_period,
                fire_phase: slot(fire_period.raw()),
            },
        }
    }
}

/// The least time between two rounds of `kind`'s primary weapon.
fn primary_interval(kind: &Kind) -> TickSpan {
    let primary = (kind.body().weapons())
        .find(|weapon| weapon.trigger == crate::spec::Trigger::Primary)
        .expect("the tank load gate requires exactly one primary weapon");
    TickSpan::duration(primary.fire_cycle.least_interval())
}

/// `assets/net/bot.ron` as written.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BotPolicyFile {
    home_xz: Sourced<[f32; 2]>,
    throttle: Sourced<f32>,
    straight_s: Sourced<f64>,
    turn_s: Sourced<f64>,
    turn_steer: Sourced<f32>,
    facing_home_deg: Sourced<f32>,
}

/// How a circling bot drives, whatever its tank: a straight stretch, then a turning one, over and
/// over. It turns one way, and not while it faces its home, so in each full turn it either drives
/// for its home or goes round it, whatever the turn rate of a hull that stops inside
/// [`Self::facing_home`] as its lever comes back.
struct BotPolicy {
    home: Vec2,
    throttle: f32,
    straight: TickSpan,
    turn: TickSpan,
    turn_steer: f32,
    /// The widest angle between a hull and its home at which it faces it, radians.
    facing_home: f32,
}

impl BotPolicy {
    fn cycle_ticks(&self) -> u32 {
        self.straight.raw() + self.turn.raw()
    }

    /// Whether `tick` ticks into a run of cycles lies in a turning stretch.
    fn turning(&self, tick: u32) -> bool {
        tick % self.cycle_ticks() >= self.straight.raw()
    }

    /// The steering demand, `tick` ticks into a run of cycles, of a hull turned by `hull` with its
    /// home `to_home` away.
    fn steer(&self, tick: u32, hull: Quat, to_home: Vec2) -> f32 {
        let ahead = (hull * Vec3::NEG_Z).xz();
        // 0 on its home, which it then faces.
        let off_home = ahead.perp_dot(to_home).atan2(ahead.dot(to_home)).abs();
        if self.turning(tick) && off_home > self.facing_home {
            self.turn_steer
        } else {
            0.0
        }
    }
}

fn bot_policy() -> &'static BotPolicy {
    static POLICY: std::sync::LazyLock<BotPolicy> = std::sync::LazyLock::new(|| {
        let file: BotPolicyFile = crate::provenance::from_shipped_str(
            "assets/net/bot.ron",
            include_str!("../../assets/net/bot.ron"),
        )
        .expect("assets/net/bot.ron: author every bot policy field with provenance");
        let home = Vec2::from(file.home_xz.0);
        assert!(
            home.is_finite(),
            "assets/net/bot.ron: home_xz must be finite; author a map position"
        );
        for (field, value) in [
            ("throttle", file.throttle.0),
            ("turn_steer", file.turn_steer.0),
        ] {
            assert!(
                value.is_finite() && (-1.0..=1.0).contains(&value),
                "assets/net/bot.ron: {field} must be finite and within -1..=1; author a device demand"
            );
        }
        let facing_home_deg = file.facing_home_deg.0;
        assert!(
            0.0 < facing_home_deg && facing_home_deg < 90.0,
            "assets/net/bot.ron: facing_home_deg must lie between 0 and 90; a hull that points \
             further off its home does not near it"
        );
        let stretch = |field: &str, seconds: f64| match TickSpan::from_secs(seconds) {
            Ok(span) if span.raw() > 0 => span,
            Ok(_) => panic!("assets/net/bot.ron: {field} must last a tick or more"),
            Err(error) => panic!("assets/net/bot.ron: {field}: {error}"),
        };
        BotPolicy {
            home,
            throttle: file.throttle.0,
            straight: stretch("straight_s", file.straight_s.0),
            turn: stretch("turn_s", file.turn_s.0),
            turn_steer: file.turn_steer.0,
            facing_home: facing_home_deg.to_radians(),
        }
    });
    &POLICY
}

/// Fan out by identity using the player lanes' occupancy rule around the authored bot home.
fn bot_home_xz(index: u32, radius: f32) -> Vec2 {
    lane_spawn_xz(bot_policy().home, index, radius)
}

pub(super) const BOT_LEVER: &str = "OVERMATCH_BOT";

/// Operator bot count: unset means none; a u32 requests that many. The tracked load runners
/// `scripts/perf/run-online-cost.sh` and `scripts/perf/run-debris-stress.sh` set numeric counts,
/// and `scripts/aws/drive_price.py` a workload's `bots`, which its server script drives.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
struct BotCount(u32);

impl BotCount {
    fn from_value(value: Option<&str>) -> Result<Self, harness::LeverError> {
        match value.map(str::trim) {
            None => Ok(Self(0)),
            Some(value) => value
                .parse()
                .map(Self)
                .map_err(|_| harness::LeverError::invalid(BOT_LEVER, value, "a u32 count")),
        }
    }
}

/// Bot lives evaluated this tick, in the order their systems pushed them, awaiting
/// [`commit_bot_spawns`].
#[derive(Resource, Default)]
struct BotSpawns(Vec<BotSpawn>);

/// One bot grounded at its home, or on the free ground nearest it, and the life it begins.
struct BotSpawn {
    kind: Kind,
    bot: Bot,
    pos: Vec3,
    life: BotLife,
}

enum BotLife {
    /// The first life of spawn-cohort bot `.0`, whose identity is allocated at commit.
    First(u32),
    /// The next life of the bot whose tank `left`, out of action, it parts from, and the combatant
    /// it stays.
    Next {
        left: Entity,
        combatant: CombatantId,
    },
}

/// Evaluate the [`BotCount`] ownerless bots once, the lineup dealing them by index: each scripted
/// at its harness pose ([`harness::ScriptedBotPoses`]), or else circling from its own
/// [`bot_home_xz`]. The cohort stands together or, with no free ground about one of its homes, waits.
fn spawn_bots(
    bots: Query<(), With<Bot>>,
    count: Res<BotCount>,
    scripted: Option<Res<harness::ScriptedBotPoses>>,
    lineup: Res<Lineup>,
    world: SpawnWorld,
    mut spawns: ResMut<BotSpawns>,
) {
    if !bots.is_empty() || count.0 == 0 {
        return;
    }
    let bots: Vec<Bot> = match scripted {
        Some(scripted) => (scripted.poses().iter())
            .map(|&(home, turn)| Bot {
                home,
                turn,
                brain: BotBrain::Scripted,
            })
            .collect(),
        None => {
            let radius = lineup.contact_radius();
            (0..count.0)
                .map(|index| {
                    let interval = primary_interval(lineup.deal(index as usize));
                    Bot::circling(bot_home_xz(index, radius), index, count.0, interval)
                })
                .collect()
        }
    };
    let mut ground = world.free_ground();
    let homes: Option<Vec<(&Kind, Vec2, Quat)>> = (bots.iter().enumerate())
        .map(|(index, bot)| bot_place(&mut ground, lineup.deal(index), bot))
        .collect();
    let Some(homes) = homes else {
        return;
    };
    let placed = ground_spawns(world.height.as_deref(), &homes);
    // Pushed in bot order, the order identities are allocated in.
    spawns.0.extend((0..).zip(bots).zip(homes).zip(placed).map(
        |(((index, bot), (kind, _, _)), pos)| BotSpawn {
            kind: kind.share(),
            bot,
            pos,
            life: BotLife::First(index),
        },
    ));
}

/// Where a tank of `kind` begins `bot`'s next life: its home, or the free ground nearest it. None
/// while bodies fill the ground about it.
fn bot_place<'a>(
    ground: &mut FreeGround,
    kind: &'a Kind,
    bot: &Bot,
) -> Option<(&'a Kind, Vec2, Quat)> {
    let radius = kind.body().contact_radius();
    let xz = ground.at_or_near(bot.home, radius).ok()?;
    ground.take(xz, radius);
    Some((kind, xz, bot.turn))
}

/// A circling bot's turn at spawn: none; its brain turns it from there.
const BOT_SPAWN_TURN: Quat = Quat::IDENTITY;

/// Each of `points` set on the ground under its kind's stance at its turn, in order. Each reads
/// only the immutable height grid and its kind, so the batch, stances included, is evaluated on
/// the compute pool; the bot count is an operator lever.
fn ground_spawns(grid: Option<&HeightGrid>, points: &[(&Kind, Vec2, Quat)]) -> Vec<Vec3> {
    use bevy::tasks::{ComputeTaskPool, ParallelSlice};
    points
        .par_splat_map(ComputeTaskPool::get(), None, |_, chunk| {
            chunk
                .iter()
                .map(|&(kind, xz, turn)| spawn_pos(grid, xz, kind.body().stance(turn)))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
}

/// Construct an ownerless bot, for both initial spawn and respawn. `spawn_pos` is its [`bot_place`]
/// grounded by [`ground_spawns`] in both evaluating systems, under the tank's stance at
/// `bot.turn` — never a constant.
fn spawn_bot_entity(
    commands: &mut Commands,
    kind: &Kind,
    bot: Bot,
    combatant: CombatantId,
    life: CombatantLife,
    spawn_pos: Vec3,
) -> Entity {
    kind.spawn(
        commands,
        (
            (
                Name::new("Bot"),
                NetTank,
                BotMarks {
                    combatant,
                    life,
                    bot,
                    shown: super::protocol::NetBot,
                },
                (WornPaint::default(), TurretNumber::of(combatant)),
                Transform::default(),
                RigidBody::Dynamic,
                Position(spawn_pos),
                Rotation(bot.turn),
                ServoAngles(kind.body().initial_servo_angles()),
                NetCrew::default(),
            ),
            (
                LaunchedTurretPose::default(),
                HullMarks::default(),
                CombatDisclosure::hidden(),
                Replicate::to_clients(NetworkTarget::All),
            ),
            (
                DisableReplicateHierarchy,
                // No owner or prediction target: every client interpolates this body.
                InterpolationTarget::to_clients(NetworkTarget::All),
            ),
        ),
    )
}

/// The game's damage model: evaluate the next life of a knocked-out bot once the same scored
/// opening used by players is due, in the same kind of tank. Its combatant and life select the
/// mode's wait on the authority clock. A bot whose home has no free ground about it stays the bot of
/// its old tank and is evaluated again the next frame.
fn respawn_dead_bots(
    dead: Query<(Entity, &CombatantLife, &CombatantId, &Bot, &Kind), With<TankKnockedOut>>,
    gate: RespawnGate,
    world: SpawnWorld,
    mut spawns: ResMut<BotSpawns>,
) {
    let mut due: Vec<(Entity, CombatantId, Bot, &Kind)> = dead
        .iter()
        .filter(|(_, life, combatant, ..)| gate.opening(**combatant, **life) == Opening::Open)
        .map(|(root, _, combatant, bot, kind)| (root, *combatant, *bot, kind))
        .collect();
    if due.is_empty() {
        return;
    }
    // Each takes ground from the next, so they take it by identity, never in query order.
    due.sort_unstable_by_key(|(_, combatant, ..)| combatant.0);
    let mut ground = world.free_ground();
    let (due, places): (Vec<_>, Vec<_>) = (due.into_iter())
        .filter_map(|bot| {
            let place = bot_place(&mut ground, bot.3, &bot.2)?;
            Some((bot, place))
        })
        .unzip();
    let placed = ground_spawns(world.height.as_deref(), &places);
    spawns.0.extend(
        due.into_iter()
            .zip(placed)
            .map(|((left, combatant, bot, kind), pos)| BotSpawn {
                kind: kind.share(),
                bot,
                pos,
                life: BotLife::Next { left, combatant },
            }),
    );
}

/// Commit the evaluated [`BotSpawns`] in push order: each life's identity, then its structural
/// changes. The one bot step that takes [`CombatantIds`]; evaluation never holds it. Each spawn
/// instantiates its kind, as in [`commit_player_spawns`].
fn commit_bot_spawns(
    mut spawns: ResMut<BotSpawns>,
    mut combatants: ResMut<CombatantIds>,
    mut commands: Commands,
) {
    if spawns.0.is_empty() {
        return;
    }
    for BotSpawn {
        kind,
        bot,
        pos,
        life,
    } in spawns.0.drain(..)
    {
        match life {
            BotLife::First(index) => {
                let combatant = combatants.bot(index);
                let life = combatants.life(combatant);
                let root = spawn_bot_entity(&mut commands, &kind, bot, combatant, life, pos);
                let brain = match bot.brain {
                    BotBrain::Circling { .. } => "circling",
                    BotBrain::Scripted => "scripted",
                };
                info!(
                    "server: spawned {brain} bot {index} tank {root} ({BOT_LEVER}) at ({:.1}, {:.1}, {:.1})",
                    pos.x, pos.y, pos.z
                );
            }
            BotLife::Next { left, combatant } => {
                part::<BotMarks>(&mut commands, left);
                let life = combatants.life(combatant);
                let fresh = spawn_bot_entity(&mut commands, &kind, bot, combatant, life, pos);
                info!("server: respawned bot as {fresh} (parted from {left})");
            }
        }
    }
}

/// The game's damage model: server-authoritative player respawn gives the player of a knocked-out
/// tank another only after a client request. Body occupancy keeps a request pending; standing geometry cancels it and reports refusal.
/// The authority's `TankKnockedOut` marker validates eligibility; `ControlledBy` excludes bots. A
/// request before the life's respawn opens (`score::RespawnGate`, the mode's wait after the
/// knockout) is refused: it is dropped, and the client, which shows the time left, sends another.
/// Runs after the command bridge; its [`commit_player_spawns`] runs before the driving snapshot.
/// Both initial placement and automatic respawn use `SpawnPlacement`; the player's persistent
/// spawn-map pick still wins. The next life is what the player brought: the same kind, loaded anew.
#[expect(
    clippy::too_many_arguments,
    reason = "a respawn pass spanning dead tanks, remotes, lineup, spawn lane, overrides and the world it places into"
)]
fn respawn_player_tanks(
    mut dead: Query<
        (
            Entity,
            &TankCommand,
            &ControlledBy,
            &CombatantId,
            &CombatantLife,
            &mut RespawnState,
        ),
        With<TankKnockedOut>,
    >,
    gate: RespawnGate,
    links: Query<(&RemoteId, Option<&Loadout>)>,
    lineup: Res<Lineup>,
    mut lane: ResMut<SpawnLane>,
    mut placement: ResMut<SpawnPlacement>,
    manifest: Res<crate::map::MapManifest>,
    overrides: Res<SpawnOverrides>,
    world: SpawnWorld,
    mut spawns: ResMut<PlayerSpawns>,
) {
    // Every player's tank that is out of action and whose player asked for the next. A link in the
    // middle of disconnecting has no `RemoteId` and is passed over: its player is leaving.
    let mut requests: Vec<Request> = dead
        .iter()
        .filter(|(_, command, _, _, _, state)| state.waiting || command.respawn)
        .filter(
            |(root, _, _, combatant, life, ..)| match gate.opening(**combatant, **life) {
                Opening::Open => true,
                Opening::In { ticks } => {
                    info!("server: respawn of {root} refused — it opens in {ticks} ticks");
                    false
                }
            },
        )
        .filter_map(|(root, _, controlled, combatant, _, state)| {
            let (remote, loadout) = links.get(controlled.owner).ok()?;
            let loadout = loadout.expect("a link that has a tank brought it");
            Some(Request {
                root,
                link: controlled.owner,
                client_id: remote.0,
                combatant: *combatant,
                previous: *state,
                loadout: loadout.share(),
            })
        })
        .collect();
    if requests.is_empty() {
        return;
    }
    // Requests commit occupancy in a declared priority, never query order: one already waiting on
    // occupancy first, then the lower combatant id.
    requests.sort_by_key(|request| (!request.previous.waiting, request.combatant.0));
    let widest = lineup.contact_radius();
    let limit = spawn_map::spawn_limit(manifest.extent.half_extent());
    // A harness script's spawn points and turns hold for every life, as on initial join.
    let fixed = harness::spawn_poses();
    // Every tank is a body on it, the asker's own old one among them.
    let mut ground = world.free_ground();
    let mut in_action = world.in_action();
    let mut accepted: Vec<(Request, Vec2, Quat)> = Vec::new();
    let mut hold = |root: Entity, state: RespawnState| {
        *dead
            .get_mut(root)
            .expect("a request names a knocked-out root of this pass")
            .5 = state;
    };
    for request in requests {
        let Request {
            root,
            link,
            client_id,
            previous,
            ..
        } = request;
        let radius = request.loadout.kind().body().contact_radius();
        // The link's own fixed pose; a picked point keeps that pose's turn.
        let pose = (!fixed.is_empty()).then(|| lane_pose(&fixed, lane.of(link)));
        let rot = pose.map_or(Quat::IDENTITY, |(_, _, rot)| rot);
        // The player's own pick stands ahead of a fixed point and of the automatic choice.
        let place = if let Some(&picked) = overrides.0.get(&link) {
            match ground.nearest(picked, radius) {
                Ok(spot) => {
                    if spot != picked {
                        info!(
                            "server: spawn override ({:.1}, {:.1}) occupied — nudged to ({:.1}, {:.1})",
                            picked.x, picked.y, spot.x, spot.y
                        );
                    }
                    Some(spot)
                }
                Err(SpawnBlockage::Occupied) => None,
                Err(SpawnBlockage::StandingGeometry) => {
                    info!(
                        "server: spawn pick ({:.1}, {:.1}) has no clear ground; player may re-pick on the map",
                        picked.x, picked.y
                    );
                    hold(
                        root,
                        RespawnState {
                            waiting: false,
                            pick_refusal: Some(SpawnPickRefusal::NoClearGround),
                        },
                    );
                    continue;
                }
            }
        } else if let Some((at, lane, _)) = pose {
            match fixed_lane_xz(at, lane, widest, limit) {
                Ok(xz) => ground.at_or_near(xz, radius).ok(),
                Err(unavailable) => {
                    warn!("server: respawn of client {client_id} refused: its spawn {unavailable}");
                    continue;
                }
            }
        } else {
            let points = &manifest.spawn_points;
            automatic_place(&mut placement, points, &ground, &in_action, radius)
        };
        let Some(xz) = place else {
            if !previous.waiting {
                info!("server: player {client_id} respawn waiting — no place is free");
                hold(
                    root,
                    RespawnState {
                        waiting: true,
                        ..previous
                    },
                );
            }
            continue;
        };
        ground.take(xz, radius);
        in_action.push(xz);
        accepted.push((request, xz, rot));
    }
    let points: Vec<(&Kind, Vec2, Quat)> = (accepted.iter())
        .map(|(request, xz, rot)| (request.loadout.kind(), *xz, *rot))
        .collect();
    let grounded = ground_spawns(world.height.as_deref(), &points);
    // Pushed in priority order, the order the commit gives lives out in.
    spawns.0.extend(
        accepted
            .into_iter()
            .zip(grounded)
            .map(|((request, _, rot), pos)| PlayerSpawn {
                link: request.link,
                client_id: request.client_id,
                loadout: request.loadout,
                pos,
                rot,
                life: PlayerLife::Next {
                    left: request.root,
                    combatant: request.combatant,
                    previous: request.previous,
                },
            }),
    );
}

/// A player's knocked-out tank asking for its next life.
struct Request {
    root: Entity,
    link: Entity,
    client_id: PeerId,
    combatant: CombatantId,
    previous: RespawnState,
    loadout: Loadout,
}

/// Circling bots author device commands before parsing and the Battle's hold, each from its own
/// point of the drive cycle ([`BotPolicy`]). Primary clicks occupy the spawn-derived identity
/// slots in [`Bot::circling`]; the weapon's ordinary readiness gate still applies.
fn drive_bot(
    clock: Res<crate::WeaponClock>,
    mut bots: Query<(&Bot, &Position, &Rotation, &mut TankCommand)>,
) {
    let policy = bot_policy();
    bots.par_iter_mut()
        .for_each(|(bot, position, rotation, mut command)| match bot.brain {
            BotBrain::Circling {
                drive_phase,
                fire_period,
                fire_phase,
            } => {
                let now = clock.0.raw();
                command.throttle = policy.throttle;
                command.steer = policy.steer(
                    now.wrapping_add(drive_phase),
                    rotation.0,
                    bot.home - position.0.xz(),
                );
                command.fire_primary = now % fire_period.raw() == fire_phase;
            }
            // The harness script writes it after the input bridge.
            BotBrain::Scripted => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tank::shell_load::ShellLoad;
    use crate::tank::{WeaponGate, WeaponGateState};

    /// The harness orders its script and recorder after BattleCycle. Mount the shipped install:
    /// moving cycle_battles out of that set must break their ordering contract.
    #[test]
    fn the_shipped_battle_clock_belongs_to_battle_cycle() {
        use bevy::ecs::schedule::{NodeId, SystemSet};
        let mut app = App::new();
        install_battle(&mut app, BattleMode::shipped());
        app.world_mut()
            .schedule_scope(FixedUpdate, |world, schedule| {
                schedule.graph_mut().initialize(world);
                let graph = schedule.graph();
                let set = graph.system_sets.get_key(BattleCycle.intern()).unwrap();
                let (cycle, ..) = graph
                    .systems
                    .iter()
                    .find(|(_, system, _)| system.name().ends_with("::cycle_battles"))
                    .expect("the shipped battle install mounts cycle_battles");
                assert!(
                    graph
                        .hierarchy()
                        .graph()
                        .contains_edge(NodeId::Set(set), NodeId::System(cycle))
                );
            });
    }

    // ASSUMED fixture body radius for pure placement-policy tests, unrelated to any vehicle.
    const FIXTURE_BODY_RADIUS_M: f32 = 3.0;

    /// The game's server instrument must refuse invalid HE input through the production
    /// entry point. Operators rely on refusal before a benchmark starts; omitting its installer
    /// leaves the child running instead. The child has its own environment and no screen.
    #[test]
    fn dedicated_server_refuses_bad_he_before_running() {
        use std::process::{Command, Stdio};
        use std::time::Instant;

        const CHILD: &str = "OVERMATCH_TEST_HE_STARTUP_CHILD";
        if std::env::var_os(CHILD).is_some() {
            run();
            panic!("the dedicated-server entry point returned without refusing invalid HE input");
        }
        let mut command =
            Command::new(std::env::current_exe().expect("the test binary has a path"));
        command.args([
            "--exact",
            "net::server::tests::dedicated_server_refuses_bad_he_before_running",
            "--nocapture",
        ]);
        // Hosting is outside this local startup probe; the contract owns its environment keys.
        let contract: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(include_str!("../../backend/contract/server-env.json"))
                .expect("the shipped hosting contract is a JSON object");
        for key in contract.keys() {
            command.env_remove(key);
        }
        let mut child = command
            .env(CHILD, "1")
            .env("OVERMATCH_HE_STRESS", "invalid")
            .env("OVERMATCH_DEBRIS_STRESS", "off")
            .env(BOT_LEVER, "0")
            .env("OVERMATCH_SERVER_BIND", "127.0.0.1")
            .env("OVERMATCH_UNATTENDED", "1")
            .env("OVERMATCH_WINDOW", "headless")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the current test binary can run the dedicated-server entry point");
        // Resolution: bound a missing startup refusal; no gameplay timing is under test.
        let deadline = Instant::now() + Duration::from_secs(5);
        while child
            .try_wait()
            .expect("the startup child can be polled")
            .is_none()
        {
            if Instant::now() >= deadline {
                child
                    .kill()
                    .expect("the running startup child can be killed");
                let output = child
                    .wait_with_output()
                    .expect("the killed startup child is reaped");
                panic!(
                    "dedicated server did not refuse OVERMATCH_HE_STRESS before startup deadline: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            // Resolution: avoid busy-waiting alongside the startup child.
            std::thread::sleep(Duration::from_millis(10));
        }
        let output = child
            .wait_with_output()
            .expect("the startup child is reaped");
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "startup refusal: {error}");
        assert!(
            error.contains("OVERMATCH_HE_STRESS") && error.contains("expected"),
            "the typed refusal must name the malformed operator input: {error}"
        );
    }

    /// Each spawn of a combatant is its next life, counted per combatant: a respawn is never the
    /// life it replaced, and one combatant's spawns do not advance another's.
    #[test]
    fn each_spawn_of_a_combatant_is_its_next_life() {
        let mut world = World::new();
        let mut ids = CombatantIds::default();
        let player = ids.player(world.spawn_empty().id());
        let bot = ids.bot(0);
        assert_eq!(ids.life(player), CombatantLife(0));
        assert_eq!(ids.life(player), CombatantLife(1));
        assert_eq!(ids.life(bot), CombatantLife(0));
        assert_eq!(ids.life(player), CombatantLife(2));
    }

    #[test]
    fn combatant_ids_are_nonzero_unique_and_retained_for_respawn() {
        let mut world = World::new();
        let player_a = world.spawn_empty().id();
        let player_b = world.spawn_empty().id();
        let mut ids = CombatantIds::default();

        let first_life = ids.player(player_a);
        let respawn = ids.player(player_a);
        let other_player = ids.player(player_b);
        let bot_first_life = ids.bot(0);
        let bot_respawn = ids.bot(0);
        let other_bot = ids.bot(1);

        assert_ne!(first_life, CombatantId(0));
        assert_eq!(
            first_life, respawn,
            "a player keeps its match identity on respawn"
        );
        assert_eq!(
            bot_first_life, bot_respawn,
            "a bot keeps its match identity on respawn"
        );
        assert_ne!(first_life, other_player);
        assert_ne!(first_life, bot_first_life);
        assert_ne!(other_player, bot_first_life);
        assert_ne!(bot_first_life, other_bot, "each bot is its own combatant");
    }

    /// Unset binds every interface, as every host has; a named address binds only it; a typo is
    /// refused, since widening it to every interface would expose the run it was meant to keep
    /// local.
    #[test]
    fn the_bind_lever_names_one_address_or_refuses() {
        assert_eq!(bind_ip(None), Ok(Ipv4Addr::UNSPECIFIED));
        assert_eq!(bind_ip(Some("")), Ok(Ipv4Addr::UNSPECIFIED));
        assert_eq!(bind_ip(Some("127.0.0.1")), Ok(Ipv4Addr::LOCALHOST));
        assert!(bind_ip(Some("localhost")).is_err());
    }

    /// Load runners ask for an explicit count. A malformed value must refuse startup instead
    /// of silently choosing one bot or turning the requested load off.
    #[test]
    fn the_bot_lever_accepts_only_an_explicit_count() {
        assert_eq!(BotCount::from_value(None).unwrap(), BotCount(0));
        assert_eq!(BotCount::from_value(Some("1")).unwrap(), BotCount(1));
        assert_eq!(BotCount::from_value(Some(" 4 ")).unwrap(), BotCount(4));
        assert_eq!(BotCount::from_value(Some("0")).unwrap(), BotCount(0));
        for bad in [
            "",
            "on",
            "ON",
            "true",
            "off",
            "ten",
            "-1",
            "1O",
            "4294967296",
        ] {
            assert!(BotCount::from_value(Some(bad)).is_err(), "{bad}");
        }
    }

    /// A circling bot's primary period and identity slot, in ticks.
    fn cadence(bot: &Bot) -> (u32, u32) {
        match bot.brain {
            BotBrain::Circling {
                fire_period,
                fire_phase,
                ..
            } => (fire_period.raw(), fire_phase),
            BotBrain::Scripted => panic!("a scripted bot has no fire cadence"),
        }
    }

    /// `bot` with a hull that stands off its home and points away from it, so a turning stretch
    /// steers it.
    fn facing_away(bot: Bot) -> (Bot, Position, Rotation) {
        let at = Vec3::new(bot.home.x, 0.0, bot.home.y) + 100.0 * Vec3::NEG_Z;
        (bot, Position(at), Rotation(Quat::IDENTITY))
    }

    fn assert_cyclic_spread(period: u32, slots: &[u32]) {
        let mut slots = slots.to_vec();
        slots.sort_unstable();
        let n = slots.len() as u32;
        for i in 0..slots.len() {
            let next = if i + 1 == slots.len() {
                slots[0] + period
            } else {
                slots[i + 1]
            };
            let gap = next - slots[i];
            assert!(
                (period / n..=period.div_ceil(n)).contains(&gap),
                "cyclic gap {gap} does not spread {n} bots over {period} ticks"
            );
        }
    }

    /// The game's damage-model workload must pass through the actual weapon gate, once per
    /// reload for every full-capability bot. Counting clicks alone cannot detect a bot that
    /// never fires or whose click period has drifted away from the mechanism's reload.
    #[test]
    fn every_bot_fires_once_per_reload_through_the_weapon_gate() {
        use crate::sim_tick::SimTick;
        use crate::tank::TankSim;
        // Fixture: prime reload and a cohort that does not divide it, with a nonzero release phase.
        let (period, count, release) = (31, 7, 13);
        let reload = TickSpan::of(period);
        let cycle = crate::spec::FireCycle::Single(crate::tank::loading::Racks::one_group(reload));
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .insert_resource(crate::WeaponClock(SimTick::new(release)));
        crate::shooting::mount_bot_gate_fixture(&mut app);
        app.add_systems(Update, drive_bot.before(crate::state::SimPhase::WeaponFire));
        let bots: Vec<_> = (0..count)
            .map(|index| {
                let root = crate::shooting::spawn_bot_gate_fixture(app.world_mut(), cycle.clone());
                app.world_mut().entity_mut(root).insert(Bot::circling(
                    Vec2::ZERO,
                    index,
                    count,
                    reload,
                ));
                root
            })
            .collect();
        let mut previous = vec![0; count as usize];
        let mut shots = vec![Vec::new(); count as usize];
        for tick in release..release + 3 * period {
            app.world_mut().resource_mut::<crate::WeaponClock>().0 = SimTick::new(tick);
            app.update();
            for (i, &root) in bots.iter().enumerate() {
                let fired = app.world().get::<TankSim>(root).unwrap().weapons[0].rounds_fired;
                if fired != previous[i] {
                    shots[i].push(tick);
                }
                previous[i] = fired;
            }
        }
        for times in shots {
            assert_eq!(
                times.len(),
                3,
                "every bot must actually fire once in each reload period"
            );
            assert!(times.windows(2).all(|w| w[1] - w[0] == period), "{times:?}");
        }
    }

    /// The game's damage-model workload must not invent a shared volley: at most
    /// ceil(bot count / reload ticks) primary triggers share a tick, for clients observing bots.
    #[test]
    fn bot_primary_triggers_spread_across_the_reload_period() {
        use crate::sim_tick::SimTick;
        // Fixture: short, zero and long mechanisms; populations below and above tick resolution.
        for period in [0_u32, 7, 192, 257] {
            for count in [1_u32, 3, 29, 300] {
                let mut app = App::new();
                app.add_plugins(TaskPoolPlugin::default())
                    .insert_resource(crate::WeaponClock(SimTick::new(0)))
                    .add_systems(Update, drive_bot);
                for index in 0..count {
                    let fire = TickSpan::of(period);
                    app.world_mut().spawn((
                        facing_away(Bot::circling(Vec2::ZERO, index, count, fire)),
                        TankCommand::default(),
                    ));
                }
                let ticks = period.max(1);
                let slots: Vec<_> = app
                    .world_mut()
                    .query::<&Bot>()
                    .iter(app.world())
                    .map(|bot| cadence(bot).1)
                    .collect();
                assert_cyclic_spread(ticks, &slots);
                let mut total = 0;
                for tick in 0..ticks * 3 {
                    app.world_mut().resource_mut::<crate::WeaponClock>().0 = SimTick::new(tick);
                    app.update();
                    let firing = app
                        .world_mut()
                        .query::<&TankCommand>()
                        .iter(app.world())
                        .filter(|command| command.fire_primary)
                        .count();
                    assert!(
                        firing <= count.div_ceil(ticks) as usize,
                        "{firing}/{count} bot triggers on tick {tick}, period {ticks}"
                    );
                    total += firing;
                }
                assert_eq!(total, 3 * count as usize, "each bot clicks once per cycle");
            }
        }
    }

    /// A match's bots do not all turn at once: away from home, at every tick the cohort has as many
    /// turning, to within one, as the turning stretch's share of the cycle. Bots that share a phase
    /// turn together. Fixture cohorts: a few bots, and a match of them.
    #[test]
    fn a_cohorts_turns_spread_over_the_drive_cycle() {
        use crate::sim_tick::SimTick;
        let policy = bot_policy();
        let cycle = policy.cycle_ticks();
        for count in [3_u32, 29] {
            let mut app = App::new();
            app.add_plugins(TaskPoolPlugin::default())
                .insert_resource(crate::WeaponClock(SimTick::new(0)))
                .add_systems(Update, drive_bot);
            for index in 0..count {
                let fire = primary_interval(crate::kind::fixture());
                app.world_mut().spawn((
                    facing_away(Bot::circling(Vec2::ZERO, index, count, fire)),
                    TankCommand::default(),
                ));
            }
            let share = count as f32 * policy.turn.raw() as f32 / cycle as f32;
            for tick in 0..cycle {
                app.world_mut().resource_mut::<crate::WeaponClock>().0 = SimTick::new(tick);
                app.update();
                let turning = app
                    .world_mut()
                    .query::<&TankCommand>()
                    .iter(app.world())
                    .filter(|command| command.steer != 0.0)
                    .count();
                assert!(
                    (turning as f32 - share).abs() <= 1.0,
                    "{turning} of {count} bots turn on tick {tick}, {share} their share"
                );
            }
        }
    }

    /// In its turning stretch a bot is steered exactly while its hull points further off its home
    /// than the policy's angle, and in its straight stretch never, from wherever it stands. So a
    /// hull that stops inside that angle as its lever comes back drives for its home, whatever its
    /// turn rate: a bot that turns for a set time comes past its home's bearing and drives on, and
    /// one whose tank comes all the way round in that time drives off.
    /// Fixture: a hull at a few places and turns, and its home at bearings all round it.
    #[test]
    fn a_bot_that_faces_its_home_is_not_steered() {
        use crate::sim_tick::SimTick;
        let policy = bot_policy();
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default())
            .add_systems(Update, drive_bot);
        let mut bots = Vec::new();
        for (at, hull_deg) in [
            (Vec3::ZERO, 0.0_f32),
            (Vec3::new(-90.0, 5.0, 40.0), 130.0),
            (Vec3::new(300.0, 0.0, -7.0), -75.0),
        ] {
            let hull = Quat::from_rotation_y(hull_deg.to_radians());
            // Off a whole degree, where no author's angle lies.
            for off_deg in (-18..18).map(|tens| tens as f32 * 10.0 + 3.7) {
                let bearing = hull * Quat::from_rotation_y(off_deg.to_radians());
                let home = (at + bearing * Vec3::NEG_Z * 60.0).xz();
                let bot = Bot::circling(home, 0, 1, primary_interval(crate::kind::fixture()));
                let pose = (Position(at), Rotation(hull));
                let bot = app.world_mut().spawn((bot, pose, TankCommand::default()));
                bots.push((bot.id(), off_deg));
            }
        }
        for (clock, turning) in [(0, false), (policy.straight.raw(), true)] {
            app.insert_resource(crate::WeaponClock(SimTick::new(clock)));
            app.update();
            for &(bot, off_deg) in &bots {
                let off_home = off_deg.abs() > policy.facing_home.to_degrees();
                let demand = if turning && off_home {
                    policy.turn_steer
                } else {
                    0.0
                };
                assert_eq!(
                    app.world().get::<TankCommand>(bot).unwrap().steer,
                    demand,
                    "turning stretch: {turning}, home {off_deg} degrees off the hull"
                );
            }
        }
    }

    /// A circling bot of every kind the lineup deals stays by its home, on the shipped tank's own
    /// physics, and each straight stretch ends above first gear. In each full turn a bot drives for
    /// its home or goes round it ([`BotPolicy`]), so it is never further from home than it drives
    /// in one. The run lasts until its straight stretches, laid end to end, are twice as long as
    /// that: a bot that drives off is then well past the bound. A demand that turns only some
    /// mechanisms fails: that tank never comes round. Fixture: level ground with nothing else on
    /// it, and a quarter of an hour, past which a bot is not coming round.
    #[test]
    fn a_circling_bot_of_every_kind_stays_by_its_home() {
        use crate::headless_test::{booted_driving_grid_dealing, driving_plane, start_fixed_clock};
        use crate::tank::{Controlled, Tank};
        use crate::track::sim::TankTransmission;
        use std::f32::consts::TAU;
        let policy = bot_policy();
        for kind in shipped_lineup().kinds() {
            let id = kind.id();
            let mut app = booted_driving_grid_dealing(driving_plane(0.0), Some(Lineup::of(kind)));
            app.add_systems(FixedUpdate, drive_bot.before(crate::command::ParseCommands));
            let world = app.world_mut();
            let bot = world
                .query_filtered::<Entity, (With<Tank>, With<Controlled>)>()
                .single(world)
                .expect("one controlled tank");
            let other = world
                .query_filtered::<Entity, (With<Tank>, Without<Controlled>)>()
                .single(world)
                .expect("the scenario's second tank");
            world.despawn(other);
            let home = world.get::<Position>(bot).expect("a tank is posed").0.xz();
            let brain = Bot::circling(home, 0, 1, primary_interval(kind));
            world.entity_mut(bot).insert(brain);
            start_fixed_clock(&mut app);

            // Where it stands and points on the ground.
            let pose = |app: &App| {
                let world = app.world();
                let ahead = world.get::<Rotation>(bot).unwrap().0 * Vec3::NEG_Z;
                (world.get::<Position>(bot).unwrap().0.xz(), ahead.xz())
            };
            let turning = |app: &App, later: u32| {
                policy.turning(app.world().resource::<crate::WeaponClock>().0.raw() + later)
            };
            let (mut at, mut ahead) = pose(&app);
            // Metres: the most it drove in one full turn, since the last of them, on its straight
            // stretches, and from home at the furthest.
            let (mut lap, mut driven, mut straight, mut strayed) = (0.0_f32, 0.0, 0.0, 0.0_f32);
            let (mut wound, mut ticks, mut has_turned) = (0.0_f32, 0, false);
            let mut regained = Vec::new();
            while lap == 0.0 || straight <= 2.0 * lap {
                assert!(
                    ticks < crate::sim_tick::seconds(900),
                    "{id}: {strayed:.0} m from home and not coming round: full turns of up to \
                     {lap:.0} m, {straight:.0} m on its straight stretches",
                );
                app.update();
                ticks += 1;
                let (now_at, now_ahead) = pose(&app);
                let step = now_at.distance(at);
                // Positive the way the policy steers, which is to the right when positive.
                let turned = ahead.perp_dot(now_ahead).atan2(ahead.dot(now_ahead));
                wound += turned * policy.turn_steer.signum();
                (at, ahead) = (now_at, now_ahead);
                driven += step;
                strayed = strayed.max(at.distance(home));
                if wound >= TAU {
                    wound -= TAU;
                    lap = lap.max(driven);
                    driven = 0.0;
                }
                if turning(&app, 0) {
                    has_turned = true;
                    continue;
                }
                straight += step;
                if has_turned && turning(&app, 1) {
                    regained.push(app.world().get::<TankTransmission>(bot).unwrap().0.gear);
                }
            }
            println!(
                "MEASURED {id}: {:.0} s, at most {strayed:.0} m from home and {lap:.0} m in a full \
                 turn; its straight stretches ended in gears {regained:?}",
                TickSpan::of(ticks).secs()
            );
            assert!(
                strayed <= lap,
                "{id}: went {strayed:.0} m from home, further than the {lap:.0} m it drives in a \
                 full turn"
            );
            assert!(
                !regained.is_empty() && regained.iter().all(|&gear| gear > 1),
                "{id}: a straight stretch left it in the first gear its turn ended in: {regained:?}"
            );
        }
    }

    /// N bots are N complete tanks: one spawn pass builds every one, each its own
    /// combatant at its own home, bot 0 at the one bot's home; a later pass adds none. The server's
    /// load test reads its tank count off this lever, so a mutant that spawns one bot, or stacks
    /// them on one point, measures a different server than the one asked for.
    ///
    /// Fixture data: the lineup deals a kind with twice the fixture kind's reload, then that kind,
    /// so two of the four bots differ in it, then every shipped kind.
    #[test]
    fn n_bots_spawn_n_tanks_each_its_own_combatant_at_its_own_home() {
        let fixture = crate::kind::fixture();
        let (reload, _) = cadence(&Bot::circling(Vec2::ZERO, 0, 1, primary_interval(fixture)));
        let mut sheet = fixture.sheet().clone();
        let gun = (sheet.weapons.values_mut())
            .find(|weapon| weapon.trigger == crate::spec::Trigger::Primary)
            .expect("the tank load gate requires exactly one primary weapon");
        let crate::spec::Feed::Shells { racks, .. } = &mut gun.feed else {
            panic!("fixture: the primary weapon has shells");
        };
        *racks = crate::tank::loading::Racks::one_group(TickSpan::of(2 * reload));
        let slow = crate::kind::on_sheet(sheet);
        let shipped = crate::kind::shipped_kinds().map(Kind::share);
        let kinds = [slow, fixture.share()].into_iter().chain(shipped);
        let mut app = App::new();
        app.insert_resource(Lineup::of_each(kinds))
            .insert_resource(BotCount(4))
            .insert_resource(bare_map())
            .init_resource::<SpawnObstacles>()
            .init_resource::<CombatantIds>()
            .init_resource::<BotSpawns>()
            .add_systems(Update, (spawn_bots, commit_bot_spawns).chain());
        app.update();
        app.update();

        let radius = app.world().resource::<Lineup>().contact_radius();
        let world = app.world_mut();
        // Four bots split their cycles in quarters: each holds its own quarter of its own kind's
        // primary cycle, its phase the quarter's start rounded down to a tick.
        let mut quarters = Vec::new();
        for (bot, kind) in world.query::<(&Bot, &Kind)>().iter(world) {
            let own = Bot::circling(bot.home, 0, 4, primary_interval(kind));
            let (period, phase) = cadence(bot);
            assert_eq!(period, cadence(&own).0, "{}: its own reload", kind.id());
            quarters.push((phase * 4).div_ceil(period));
        }
        quarters.sort_unstable();
        assert_eq!(quarters, [0, 1, 2, 3], "one bot to each quarter");
        let bots: Vec<(Vec2, CombatantId)> = world
            .query_filtered::<(&Bot, &CombatantId), With<crate::tank::Tank>>()
            .iter(world)
            .map(|(bot, combatant)| (bot.home, *combatant))
            .collect();
        assert_eq!(bots.len(), 4, "OVERMATCH_BOT=4 is four bot tanks");
        for (i, (home, combatant)) in bots.iter().enumerate() {
            for (other_home, other_combatant) in &bots[i + 1..] {
                assert!(
                    home.distance(*other_home) >= 2.0 * radius,
                    "two bots spawn within one tank's occupancy: {home} and {other_home}",
                );
                assert_ne!(combatant, other_combatant, "two bots share a combatant");
            }
        }
        // Spawn placement relies on the derived radius enclosing every actual child collider,
        // not just a subset of the authored proxies. Check the complete spawned body tree.
        let colliders: Vec<_> = world
            .query::<(
                Entity,
                &avian3d::prelude::Collider,
                &avian3d::prelude::CollisionLayers,
            )>()
            .iter(world)
            // A filter with no possible contacts is a ray-query surface, not a physical body.
            .filter(|(_, _, layers)| layers.filters != avian3d::prelude::LayerMask::NONE)
            .map(|(entity, collider, _)| (entity, collider.clone()))
            .collect();
        assert!(!colliders.is_empty());
        for (entity, collider) in colliders {
            let hull = collider
                .shape()
                .as_convex_polyhedron()
                .expect("tank construction creates convex proxy and running-gear hulls");
            for mut point in hull.to_trimesh().0 {
                let mut ancestor = entity;
                let mut depth = 0_u32;
                while world.get::<crate::tank::Tank>(ancestor).is_none() {
                    point = world
                        .get::<Transform>(ancestor)
                        .expect("spawned collider ancestors carry their authored local transform")
                        .transform_point(point);
                    ancestor = world
                        .get::<ChildOf>(ancestor)
                        .expect("every tank collider is attached to its tank root")
                        .parent();
                    depth += 1;
                }
                // DERIVED roundoff allowance: a fixed number of f32 operations per ancestor.
                let roundoff = radius * f32::EPSILON * (depth + 1) as f32 * 32.0;
                assert!(
                    point.length() <= radius + roundoff,
                    "the construction radius {radius} must enclose spawned collider {entity} at {point:?}"
                );
            }
        }
        assert!(
            bots.iter().any(|(home, _)| *home == bot_policy().home),
            "bot 0 keeps the one bot's home",
        );
    }

    /// Fixture world: no standing blocks.
    fn bare_map() -> TerrainMap {
        TerrainMap {
            revision: 0,
            blocks: Vec::new(),
        }
    }

    fn shipped_lineup() -> Lineup {
        BattleMode::shipped().lineup(crate::kind::shipped())
    }

    /// A real construction fixture keeps placement tests on the production spawn systems. The
    /// shipped vehicle supplies fixture data only; every assertion is a generic spawn invariant.
    fn placement_app() -> App {
        placement_app_with(None)
    }

    fn placement_app_with(mode: Option<BattleMode>) -> App {
        let mut app = App::new();
        // Lightyear's replicated-component removal hooks read this registry on despawn.
        app.init_resource::<bevy_replicon::server::visibility::registry::FilterRegistry>()
            .insert_resource(shipped_lineup())
            .insert_resource(crate::map::tests::fixture_manifest(750.0, 0.0, 50.0))
            .insert_resource(SpawnPlacement::new(BattleMode::shipped().spawn))
            .insert_resource(crate::ground_field::GroundField::unpainted(
                &crate::ground_types::GroundTypes::load_shipped(),
            ))
            .insert_resource(bare_map())
            .init_resource::<SpawnObstacles>()
            .init_resource::<PendingClients>()
            .init_resource::<SpawnOverrides>()
            .init_resource::<SpawnLane>()
            .init_resource::<CombatantIds>()
            .init_resource::<crate::ShotClock>()
            .add_systems(Update, player_respawn_system().after(spawn_pending_tanks));
        install_client_spawns(&mut app);
        if let Some(mode) = mode {
            install_battle(&mut app, mode);
        } else {
            // Narrow placement/respawn probes hold combat open without advancing the Battle clock.
            super::super::score::mount(&mut app, shipped_wait());
            app.world_mut().spawn((
                super::super::score::Scoreboard::default(),
                BattleState::combat_fixture(),
            ));
        }
        app
    }

    /// Exercise receipt through Lightyear's local typed-message delivery and the shipped installer.
    fn spawn_pick_app() -> App {
        let mut app = placement_app();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.add_plugins(lightyear::prelude::client::ClientPlugins {
            tick_duration: crate::sim_tick::SIM_STEP.timestep,
        });
        app.register_message::<SetSpawnPoint>();
        app.register_message::<JoinBattle>();
        app.register_message::<LoadoutRefusal>();
        app.add_channel::<SpawnChannel>(ChannelSettings::default());
        install_spawn_picks(&mut app);
        app.finish();
        app.cleanup();
        app
    }

    /// A tank of the fixture kind on the map at `at`, as a spawn finds one.
    fn stand(app: &mut App, at: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                NetTank,
                crate::kind::fixture().share(),
                Position(Vec3::new(at.x, 0.0, at.y)),
                LaunchedTurretPose::default(),
            ))
            .id()
    }

    /// A tank of the fixture kind on every place the search tries for one at `desired`.
    fn crowd(app: &mut App, desired: Vec2) -> Vec<Entity> {
        candidates(desired).map(|at| stand(app, at)).collect()
    }

    fn candidates(desired: Vec2) -> impl Iterator<Item = Vec2> {
        let rings = SPAWN_SEARCH_RINGS.into_iter();
        std::iter::once(desired).chain(
            rings.flat_map(move |(radius, dirs)| {
                dirs.iter().map(move |dir| desired + *dir * radius)
            }),
        )
    }

    /// The root `Owned` marks: a player's tank by [`ControlledBy`], a bot's by [`Bot`].
    fn only<Owned: Component>(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<Owned>>()
            .single(app.world())
            .expect("exactly one tank of its owner")
    }

    fn stands_at(app: &App, tank: Entity) -> Vec2 {
        app.world().get::<Position>(tank).expect("a tank").0.xz()
    }

    /// A connected player bringing `kind`, queued to spawn, as [`receive_loadouts`] leaves one.
    fn join(app: &mut App, peer: u64, kind: &Kind) -> Entity {
        let peer = PeerId::Netcode(peer);
        let link = app
            .world_mut()
            .spawn((RemoteId(peer), Connected, ClientOf, Loadout::of(kind)))
            .id();
        app.world_mut()
            .resource_mut::<PendingClients>()
            .0
            .push(PendingJoin::new(link, peer));
        link
    }

    /// A link that delivers its own spawn picks, its player bringing the fixture kind.
    fn pick_link(app: &mut App, peer: u64) -> Entity {
        app.world_mut()
            .spawn((
                ClientOf,
                Connected,
                RemoteId(PeerId::Netcode(peer)),
                Loadout::of(crate::kind::fixture()),
                lightyear::connection::host::HostClient { buffer: Vec::new() },
                MessageSender::<SetSpawnPoint>::default(),
                MessageReceiver::<SetSpawnPoint>::default(),
            ))
            .id()
    }

    fn queue_pick(app: &mut App, link: Entity, point: Vec2) {
        app.world_mut()
            .get_mut::<MessageSender<SetSpawnPoint>>(link)
            .unwrap()
            .send::<SpawnChannel>(SetSpawnPoint {
                x: point.x,
                z: point.y,
            });
    }

    fn send_pick(app: &mut App, link: Entity, point: Vec2) {
        queue_pick(app, link, point);
        app.update(); // Local delivery runs in Last, after the receiver drain.
        app.update();
    }

    /// A refusal reaches only the sender's root and cannot replace its accepted destination.
    /// The owner relies on this state for the map and respawn UI; another owner's state stays put.
    #[test]
    fn spawn_pick_receipt_updates_only_its_owner_and_retains_the_accepted_point() {
        let mut app = spawn_pick_app();
        let link = pick_link(&mut app, 1);
        let other_link = pick_link(&mut app, 2);
        let root = app
            .world_mut()
            .spawn((
                ControlledBy {
                    owner: link,
                    lifetime: Default::default(),
                },
                crate::kind::fixture().share(),
                RespawnState::default(),
            ))
            .id();
        let other = app
            .world_mut()
            .spawn((
                ControlledBy {
                    owner: other_link,
                    lifetime: Default::default(),
                },
                crate::kind::fixture().share(),
                RespawnState {
                    waiting: true,
                    pick_refusal: None,
                },
            ))
            .id();
        let accepted = Vec2::new(100.0, 0.0); // Fixture points, one outside the later footprint.
        let refused = Vec2::new(-100.0, 0.0);
        send_pick(&mut app, link, accepted);
        assert_eq!(
            app.world().resource::<SpawnOverrides>().0.get(&link),
            Some(&accepted)
        );
        app.world_mut()
            .resource_mut::<SpawnObstacles>()
            .0
            .push(Transform::from_xyz(refused.x, 1.0, refused.y).with_scale(Vec3::splat(120.0))); // Fixture footprint covers every nearby candidate, not the accepted point.
        send_pick(&mut app, link, refused);
        assert_eq!(
            app.world().get::<RespawnState>(root),
            Some(&RespawnState {
                waiting: false,
                pick_refusal: Some(SpawnPickRefusal::NoClearGround)
            })
        );
        assert_eq!(
            app.world().get::<RespawnState>(other),
            Some(&RespawnState {
                waiting: true,
                pick_refusal: None
            })
        );
        assert_eq!(
            app.world().resource::<SpawnOverrides>().0.get(&link),
            Some(&accepted)
        );
        assert!(
            !app.world()
                .resource::<SpawnOverrides>()
                .0
                .contains_key(&other_link)
        );
        send_pick(&mut app, link, Vec2::new(f32::NAN, 0.0));
        assert_eq!(
            app.world().get::<RespawnState>(root),
            Some(&RespawnState {
                waiting: false,
                pick_refusal: Some(SpawnPickRefusal::NonFinite)
            })
        );
        send_pick(&mut app, link, accepted);
        assert_eq!(
            app.world().get::<RespawnState>(root),
            Some(&RespawnState::default())
        );
    }

    /// Accepted destinations belong to their sending link. Disconnect churn must remove each
    /// departed player's choice while a connected player's retained destination stays available.
    #[test]
    fn spawn_choices_end_with_the_sending_link() {
        let mut app = spawn_pick_app();
        let staying = pick_link(&mut app, 1);
        let point = Vec2::new(100.0, 0.0); // Fixture clear destination.
        send_pick(&mut app, staying, point);
        for peer in 2..5 {
            let leaving = pick_link(&mut app, peer);
            send_pick(&mut app, leaving, point);
            assert!(
                app.world()
                    .resource::<SpawnOverrides>()
                    .0
                    .contains_key(&leaving)
            );
            app.world_mut().despawn(leaving);
            app.update();
            let choices = &app.world().resource::<SpawnOverrides>().0;
            assert_eq!(choices.len(), 1, "gone links retain no spawn choice");
            assert_eq!(choices.get(&staying), Some(&point));
        }
    }

    /// A pick is checked for the tank its player brought, while they have none on the field too: one
    /// accepted for a narrower kind would show them ground their tank is then refused. A link that
    /// brought none has no tank to check it for, and is refused on ground that is open to any.
    /// Fixture: two blocks around the first point, their lane wide enough for the narrowest shipped
    /// kind and not for the widest, and a point clear of both.
    #[test]
    fn a_pick_is_checked_for_the_tank_its_player_brought() {
        let mut kinds: Vec<&Kind> = crate::kind::shipped_kinds().collect();
        let radius = |kind: &Kind| kind.body().contact_radius();
        kinds.sort_by(|a, b| radius(a).total_cmp(&radius(b)));
        let (narrow, wide) = (kinds[0], kinds[kinds.len() - 1]);
        assert!(
            radius(narrow) < radius(wide),
            "the fixture needs two kinds of different size"
        );
        let mut app = spawn_pick_app();
        let [lane, open] = [100.0, -200.0].map(|x| Vec2::new(x, 0.0));
        // Each block covers every nearby candidate on its side of the lane.
        let size = Vec3::new(120.0, 2.0, 240.0);
        let off_centre = (radius(narrow) + radius(wide)) / 2.0 + size.x / 2.0;
        let blocks = [-off_centre, off_centre]
            .map(|x| Transform::from_xyz(lane.x + x, 1.0, lane.y).with_scale(size));
        (app.world_mut().resource_mut::<SpawnObstacles>().0).extend(blocks);
        for (peer, brought, point, accepted) in [
            (1, Some(narrow), lane, true),
            (2, Some(wide), lane, false),
            (3, Some(wide), open, true),
            (4, None, open, false),
        ] {
            let link = pick_link(&mut app, peer);
            let mut player = app.world_mut().entity_mut(link);
            match brought {
                Some(kind) => player.insert(Loadout::of(kind)),
                None => player.remove::<Loadout>(),
            };
            send_pick(&mut app, link, point);
            assert_eq!(
                app.world().resource::<SpawnOverrides>().0.get(&link),
                accepted.then_some(&point),
                "player {peer}"
            );
        }
    }

    /// A link that delivers its own statements and their answers, and has brought no tank.
    fn stating_link(app: &mut App) -> Entity {
        let link = pick_link(app, 1);
        app.world_mut()
            .entity_mut(link)
            .remove::<Loadout>()
            .insert((
                MessageSender::<JoinBattle>::default(),
                MessageReceiver::<JoinBattle>::default(),
                MessageSender::<LoadoutRefusal>::default(),
                MessageReceiver::<LoadoutRefusal>::default(),
            ));
        link
    }

    /// `link` states all of `stated` in one frame.
    fn state(app: &mut App, link: Entity, stated: impl IntoIterator<Item = JoinBattle>) {
        let mut sender = app
            .world_mut()
            .get_mut::<MessageSender<JoinBattle>>(link)
            .unwrap();
        for join in stated {
            sender.send::<SpawnChannel>(join);
        }
        app.update(); // Local delivery runs in Last, after the receiver drain.
        app.update();
    }

    /// `link` states `kinds` in one frame; the kinds its player then has on the field.
    fn state_tanks(app: &mut App, link: Entity, kinds: &[&Kind]) -> Vec<String> {
        let usual = |kind: &&Kind| {
            let load = ShellLoad::usual(kind.sheet());
            JoinBattle::bringing(kind, &load, WornPaint::default())
        };
        state(app, link, kinds.iter().map(usual));
        app.world_mut()
            .query_filtered::<&Kind, With<ControlledBy>>()
            .iter(app.world())
            .map(|kind| kind.id().to_string())
            .collect()
    }

    /// A link brings one tank for as long as it lasts. A client that states another changes nothing:
    /// taking it would put one player in two tanks.
    #[test]
    fn a_link_brings_one_tank_whatever_it_states_next() {
        let mut app = spawn_pick_app();
        let lineup = Lineup::of_every_shipped_kind();
        let [brought, other] = [1, 0].map(|nth| lineup.deal(nth).share());
        app.insert_resource(lineup);
        let link = stating_link(&mut app);
        for stated in [[&brought, &other], [&other, &other]] {
            assert_eq!(
                state_tanks(&mut app, link, &stated),
                [brought.id().to_string()]
            );
            assert!(app.world().resource::<PendingClients>().0.is_empty());
        }
    }

    /// A refusal ends nothing: the tank a link states after it counts, however close behind it came.
    /// One dropped with the refused one would leave a player connected with no tank and no answer.
    #[test]
    fn a_refused_tank_is_answered_and_the_next_one_counts() {
        let mut app = spawn_pick_app();
        let [brought, unfielded] = [0, 1].map(|nth| shipped_lineup().deal(nth).share());
        assert_ne!(brought.id(), unfielded.id(), "the fixture needs two kinds");
        app.insert_resource(Lineup::of(&brought));
        let link = stating_link(&mut app);
        let fielded = state_tanks(&mut app, link, &[&unfielded, &brought]);
        assert_eq!(fielded, [brought.id().to_string()]);
        let mut answers = app
            .world_mut()
            .get_mut::<MessageReceiver<LoadoutRefusal>>(link)
            .unwrap();
        assert_eq!(answers.receive().count(), 1);
    }

    /// A player fights with the shells and in the paint they chose, and what is not their tank's is
    /// refused whole. A load trimmed to fit, or the usual one in its place, would send them out with
    /// shells they did not choose; a peer's counts taken unread would break the loading law, and its
    /// paint every other client's match, which refuses a tank in a paint its livery lacks.
    #[test]
    fn a_tank_comes_with_the_shells_and_paint_its_player_chose_and_never_with_others() {
        let mut app = spawn_pick_app();
        let brought = shipped_lineup()
            .kinds()
            .find(|kind| kind.livery().paints().len() > 1)
            .expect("the fixture needs a tank with a choice of paint")
            .share();
        app.insert_resource(Lineup::of(&brought));
        let link = stating_link(&mut app);
        let (chosen, paint) = (one_fewer(&brought), WornPaint(1));
        let stated = JoinBattle::bringing(&brought, &chosen, paint);
        let of_other_kinds = [chosen.counts(), &[1]].concat();
        let past = WornPaint(brought.livery().paints().len() as u8);
        let refused = [
            stated.clone().with_shells(of_other_kinds),
            stated.clone().with_paint(past),
        ];
        state(&mut app, link, refused.into_iter().chain([stated]));
        let world = app.world_mut();
        let mut answers = world
            .get_mut::<MessageReceiver<LoadoutRefusal>>(link)
            .unwrap();
        assert_eq!(answers.receive().count(), 2);
        let (gate, worn) = (world
            .query_filtered::<(&WeaponGate, &WornPaint), With<ControlledBy>>())
        .single(world)
        .expect("the last statement brings the tank");
        assert_eq!((shells(gate), *worn), (chosen.counts(), paint));
    }

    /// A load of the player's own: the usual one less a shell of the first kind.
    fn one_fewer(kind: &Kind) -> ShellLoad {
        let usual = ShellLoad::usual(kind.sheet());
        let fewer = usual.counts()[0] - 1;
        (usual.with(0, fewer, kind.sheet())).expect("one shell fewer fits")
    }

    /// How many shells of each kind the tank has.
    fn shells(gate: &WeaponGate) -> &[u16] {
        (gate.weapons.iter())
            .find_map(|weapon| match weapon {
                WeaponGateState::Shells(supply) => Some(supply.left()),
                WeaponGateState::Belt(_) => None,
            })
            .expect("a tank's main gun has shells")
    }

    /// A ram capture measures the tank its plan was derived for. A player who brings another ends
    /// it, and the runner prints both names; one that ran on would report one tank's numbers as the
    /// other's.
    #[test]
    fn a_player_with_another_tank_ends_the_ram_capture_naming_both() {
        use super::super::ram;
        let [planned, other] = [0, 1].map(|nth| shipped_lineup().deal(nth).share());
        let [plan, bring] = [&planned, &other].map(|kind| kind.id().to_string());
        assert_ne!(plan, bring, "the fixture needs two kinds");
        for (brought, done) in [
            (&planned, serde_json::Value::Null),
            (
                &other,
                serde_json::json!({"other_tank": {"planned": plan, "brought": bring}}),
            ),
        ] {
            let mut app = placement_app();
            ram::install_fixture(&mut app);
            join(&mut app, 1, brought);
            app.update();
            let capture = app.world_mut().resource_mut::<ram::Ram>().json();
            assert_eq!(capture["done"], done);
        }
    }

    /// A peer can supersede many choices in one frame; only the newest may spend solver work
    /// or alter the retained destination. Evaluating every earlier valid pick breaks this contract.
    #[test]
    fn a_spawn_pick_flood_supersedes_earlier_choices_before_admission() {
        let mut app = spawn_pick_app();
        // Keep the admission counter on this test's thread.
        app.edit_schedule(Update, |schedule| {
            schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        });
        let link = pick_link(&mut app, 1);
        let root = app
            .world_mut()
            .spawn((
                ControlledBy {
                    owner: link,
                    lifetime: Default::default(),
                },
                crate::kind::fixture().share(),
                RespawnState::default(),
            ))
            .id();
        // Fixture in-map points and a footprint covering the nearby search at the refused point.
        let retained = Vec2::new(200.0, 0.0);
        let superseded = Vec2::new(100.0, 0.0);
        let refused = Vec2::new(-100.0, 0.0);
        send_pick(&mut app, link, retained);
        app.world_mut()
            .resource_mut::<SpawnObstacles>()
            .0
            .push(Transform::from_xyz(refused.x, 1.0, refused.y).with_scale(Vec3::splat(120.0)));
        SPAWN_PICK_EVALUATIONS.set(0);
        for _ in 0..1024 {
            // Fixture flood delivered in one frame's drain.
            queue_pick(&mut app, link, superseded);
            queue_pick(&mut app, link, refused);
        }
        app.update();
        app.update();
        assert_eq!(
            SPAWN_PICK_EVALUATIONS.get(),
            1,
            "only the newest pick spends admission work"
        );
        assert_eq!(
            app.world().resource::<SpawnOverrides>().0.get(&link),
            Some(&retained)
        );
        assert_eq!(
            app.world().get::<RespawnState>(root).unwrap().pick_refusal,
            Some(SpawnPickRefusal::NoClearGround)
        );
        send_pick(&mut app, link, superseded);
        assert_eq!(
            app.world().resource::<SpawnOverrides>().0.get(&link),
            Some(&superseded)
        );
        assert_eq!(
            app.world().get::<RespawnState>(root).unwrap().pick_refusal,
            None
        );
    }

    /// The game's damage model: a refused map pick costs neither a retained destination nor an
    /// outstanding automatic respawn. The owner can press R after a living misclick or keep waiting.
    #[test]
    fn refused_picks_preserve_the_previous_destination_and_pending_respawn() {
        for pending in [false, true] {
            let mut app = spawn_pick_app();
            let link = pick_link(&mut app, 1);
            app.world_mut()
                .resource_mut::<PendingClients>()
                .0
                .push(PendingJoin::new(link, PeerId::Netcode(1)));
            app.update();
            let root = app
                .world_mut()
                .query_filtered::<Entity, With<ControlledBy>>()
                .single(app.world())
                .unwrap();
            let accepted = Vec2::new(100.0, 0.0); // Fixture points separated beyond the search radius.
            let refused = Vec2::new(-100.0, 0.0);
            send_pick(&mut app, link, accepted);
            app.world_mut().resource_mut::<SpawnObstacles>().0.push(
                Transform::from_xyz(refused.x, 1.0, refused.y).with_scale(Vec3::splat(120.0)),
            ); // Fixture standing footprint covers every candidate near the refused pick.
            let mut bodies = Vec::new();
            if pending {
                bodies = crowd(&mut app, accepted);
                knock_out(&mut app, root);
                advance(&mut app, shipped_wait().ticks());
                app.world_mut()
                    .get_mut::<TankCommand>(root)
                    .unwrap()
                    .respawn = true;
                app.update();
                app.world_mut()
                    .get_mut::<TankCommand>(root)
                    .unwrap()
                    .respawn = false;
            }
            send_pick(&mut app, link, refused);
            if pending {
                for body in bodies {
                    app.world_mut().despawn(body);
                }
            } else {
                knock_out(&mut app, root);
                advance(&mut app, shipped_wait().ticks());
                app.world_mut()
                    .get_mut::<TankCommand>(root)
                    .unwrap()
                    .respawn = true;
            }
            app.update();
            assert!(
                app.world().get::<ControlledBy>(root).is_none(),
                "a refused pick must not disable R or cancel an automatic request"
            );
            let position = app
                .world_mut()
                .query_filtered::<&Position, With<ControlledBy>>()
                .single(app.world())
                .unwrap();
            assert_eq!(
                position.0.xz(),
                accepted,
                "the accepted destination remains reachable"
            );
            let state = app
                .world_mut()
                .query_filtered::<&RespawnState, With<ControlledBy>>()
                .single(app.world())
                .unwrap();
            assert_eq!(
                state.pick_refusal,
                Some(SpawnPickRefusal::NoClearGround),
                "the next tank preserves the map's refused-marker feedback"
            );
        }
    }

    /// The game's match flow: the first arrival starts combat with one life per link. Results
    /// sweep those lives; the next Battle resets scores and places every connected player at once, in
    /// the tank they brought.
    /// Unchanged ticks must leave replicated score and phase snapshots clean.
    #[test]
    fn immediate_combat_places_every_player_once_and_keeps_unchanged_snapshots_clean() {
        use super::super::battle::BattlePhase;
        use super::super::score::Scoreboard;
        let mode = BattleMode::parse(include_str!("fixtures/battle-short.ron"));
        let mut app = placement_app_with(Some(mode));
        app.insert_resource(crate::map::tests::shipped_manifest());
        app.update(); // Production Startup owns the scoreboard.
        let board = app
            .world_mut()
            .query_filtered::<Entity, With<Scoreboard>>()
            .single(app.world())
            .expect("one fixture board");
        // Fixture players: they bring the lineup's first two kinds in reverse.
        let brought = [1, 0].map(|nth| shipped_lineup().deal(nth).share());
        let link = join(&mut app, 1, &brought[0]);
        app.world_mut().run_schedule(FixedUpdate);
        app.update();
        assert!(
            app.world().get::<BattleState>(board).unwrap().is_combat(),
            "the first arrival starts combat on this tick"
        );
        let owned = |app: &mut App| -> Vec<(Entity, Entity)> {
            app.world_mut()
                .query_filtered::<(Entity, &ControlledBy), With<NetTank>>()
                .iter(app.world())
                .map(|(root, owner)| (root, owner.owner))
                .collect()
        };
        let first = owned(&mut app);
        assert_eq!(first.len(), 1, "one life for the first arrival");
        assert_eq!(first[0].1, link);
        // Fixture peer joins open combat.
        let other = join(&mut app, 2, &brought[1]);
        advance(&mut app, 1);
        app.world_mut().run_schedule(FixedUpdate);
        app.update();
        let roots: Vec<_> = app
            .world_mut()
            .query_filtered::<(Entity, &ControlledBy, &CombatantId), With<NetTank>>()
            .iter(app.world())
            .map(|(root, owner, id)| (root, owner.owner, *id))
            .collect();
        assert_eq!(roots.len(), 2, "exactly one tank per connected link");
        let kinds = |app: &mut App| -> std::collections::BTreeMap<Entity, String> {
            app.world_mut()
                .query::<(&ControlledBy, &Kind)>()
                .iter(app.world())
                .map(|(controlled, kind)| (controlled.owner, kind.id().to_string()))
                .collect()
        };
        let brought = [link, other].into_iter().zip(&brought);
        let brought = brought.map(|(link, kind)| (link, kind.id().to_string()));
        let brought = brought.collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(kinds(&mut app), brought);
        assert_eq!(
            app.world().get::<Scoreboard>(board).unwrap().0.len(),
            roots.len(),
            "each combat spawn opens its standing once"
        );
        let &(old_root, _, combatant) = roots
            .iter()
            .find(|(_, owner, _)| *owner == link)
            .expect("first player's tank");
        assert_eq!(
            old_root, first[0].0,
            "a late join cannot replace the first player's life"
        );
        app.world_mut().clear_trackers();
        advance(&mut app, 1);
        app.world_mut().run_schedule(FixedUpdate);
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<(), Changed<BattleState>>()
                .iter(app.world())
                .count(),
            0
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<(), Changed<Scoreboard>>()
                .iter(app.world())
                .count(),
            0
        );
        let BattlePhase::Combat {
            ends_at: combat_end,
            ..
        } = app.world().get::<BattleState>(board).expect("Battle").phase
        else {
            panic!("combat started");
        };
        // FIXTURE: a combat score the next Battle must clear.
        for standing in &mut app.world_mut().get_mut::<Scoreboard>(board).unwrap().0 {
            standing.knockouts = 3;
            standing.losses = 1;
        }
        let now = app.world().resource::<crate::ShotClock>().0;
        advance(&mut app, now.remaining_until(combat_end));
        app.world_mut().run_schedule(FixedUpdate);
        app.update();
        assert!(
            app.world().get_entity(old_root).is_err(),
            "results sweeps the combat life"
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<(), With<NetTank>>()
                .iter(app.world())
                .count(),
            0
        );
        let BattlePhase::Results {
            ends_at: results_end,
            ..
        } = app.world().get::<BattleState>(board).expect("Battle").phase
        else {
            panic!("results started");
        };
        advance(&mut app, combat_end.remaining_until(results_end));
        app.world_mut().run_schedule(FixedUpdate);
        app.update();
        assert!(
            app.world()
                .get::<Scoreboard>(board)
                .unwrap()
                .0
                .iter()
                .all(|standing| standing.knockouts == 0 && standing.losses == 0),
            "the new combat clears the frozen scores"
        );
        assert!(
            app.world().get::<BattleState>(board).unwrap().is_combat(),
            "connected players start the next combat on the results boundary"
        );
        assert!(app.world().get::<Connected>(link).is_some());
        let fresh: Vec<_> = app
            .world_mut()
            .query_filtered::<(Entity, &CombatantId, &CombatantLife), With<NetTank>>()
            .iter(app.world())
            .map(|(root, id, life)| (root, *id, *life))
            .collect();
        assert_eq!(fresh.len(), 2);
        let &(root, _, life) = fresh
            .iter()
            .find(|(_, id, _)| *id == combatant)
            .expect("first player returns");
        assert_ne!(root, old_root);
        assert_eq!(life, CombatantLife(1));
        assert_eq!(kinds(&mut app), brought, "each link brings its tank again");
    }

    /// The game's match flow: the production phase clock must release every command on the
    /// first arrival's tick. A hold ordered before the clock would delay combat input by one tick.
    #[test]
    fn first_arrival_releases_every_command_on_that_tick() {
        use crate::command::{AimIntent, ParsedTankCommand};
        // FIXTURE: a live player command, written where the input bridge writes it.
        fn author(mut tanks: Query<(&mut TankCommand, &mut ParsedTankCommand)>) {
            for (mut raw, mut parsed) in &mut tanks {
                *raw = TankCommand {
                    throttle: 1.0,
                    steer: -0.5,
                    fire_primary: true,
                    fire_secondary: true,
                    aim: Some(AimIntent::World(Vec3::new(10.0, 0.0, -40.0))),
                    repair: true,
                    ..default()
                };
                *parsed = ParsedTankCommand::try_from(*raw).expect("a finite fixture command");
            }
        }
        let mut app = App::new();
        let mode = BattleMode::parse(include_str!("fixtures/battle-short.ron"));
        install_battle(&mut app, mode);
        super::super::battle::install_hold(&mut app);
        app.init_resource::<crate::ShotClock>().add_systems(
            FixedUpdate,
            author.in_set(super::super::input_arrival::InputBridge),
        );
        let board = app
            .world_mut()
            .spawn((
                super::super::score::Scoreboard::default(),
                BattleState::default(),
            ))
            .id();
        let tank = app.world_mut().spawn(TankCommand::default()).id();
        app.world_mut().run_schedule(FixedUpdate);
        assert!(
            app.world().get::<ParsedTankCommand>(tank).unwrap().held(),
            "the empty server holds input"
        );
        // A link that has brought no tank is no arrival.
        app.world_mut()
            .spawn((RemoteId(PeerId::Netcode(1)), Connected, ClientOf));
        app.world_mut().run_schedule(FixedUpdate);
        assert!(app.world().get::<ParsedTankCommand>(tank).unwrap().held());
        join(&mut app, 2, crate::kind::fixture());
        app.world_mut().run_schedule(FixedUpdate);
        assert!(app.world().get::<BattleState>(board).unwrap().is_combat());
        let parsed = *app.world().get::<ParsedTankCommand>(tank).unwrap();
        assert!(!parsed.held());
        assert!(parsed.aim().is_some());
        assert_eq!(parsed.throttle, 1.0);
        assert!(parsed.fire_primary && parsed.fire_secondary && parsed.repair);
    }

    /// The shipped mode's respawn wait on the server's tick.
    fn shipped_wait() -> RespawnWait {
        RespawnWait::new(BattleMode::shipped().respawn_wait)
    }

    /// Knock `root` out as the authority's transition does: the label, then its scored fact, at
    /// the current [`crate::ShotClock`] tick.
    fn knock_out(app: &mut App, root: Entity) {
        app.world_mut()
            .entity_mut(root)
            .insert(TankKnockedOut::crew_loss());
        app.world_mut().trigger(crate::damage::TankKnockout {
            tank: root,
            cause: crate::damage::KnockoutCause::NoKeyedRound,
        });
    }

    /// Advance the authority tick by `ticks`.
    fn advance(app: &mut App, ticks: u32) {
        let mut clock = app.world_mut().resource_mut::<crate::ShotClock>();
        clock.0 = clock.0.after(crate::sim_tick::TickSpan::of(ticks));
    }

    /// Player and bot init snapshots must carry every spawn-built servo slot even before the
    /// first fixed publication tick. An empty placeholder would be refused by peer admission.
    #[test]
    fn initial_snapshots_cover_every_servo_before_first_publication() {
        let mut app = placement_app();
        // As shipped, a frame's bots stand after its players: a bot first would keep the player
        // waiting for the fixture's one spawn point. The order names the players' evaluation, since
        // their commit is twice in this schedule and Bevy refuses an order against such a system.
        app.insert_resource(BotCount(1))
            .init_resource::<BotSpawns>()
            .add_systems(
                Update,
                (spawn_bots, commit_bot_spawns)
                    .chain()
                    .after(spawn_pending_tanks),
            );
        join(&mut app, 1, crate::kind::fixture());
        app.update();
        let mut poses = app
            .world_mut()
            .query::<(&crate::tank::TankServos, &ServoAngles)>();
        let mut roots = 0;
        for (state, pose) in poses.iter(app.world()) {
            assert!(
                pose.0
                    .iter()
                    .copied()
                    .eq(state.states.iter().map(|slot| slot.current())),
                "each initial wire slot must equal the spawn-built mechanism's angle"
            );
            roots += 1;
        }
        assert_eq!(
            roots, 2,
            "fixture: one joined player and one bot exercise both spawn paths"
        );
    }

    /// The game's damage model supplies respawn eligibility. The mode's wait opens on the server:
    /// an earlier request is refused; a request at the opening gives the player another tank before
    /// driving reads who has which. The client's countdown and server gate share that opening.
    /// Removing the lifecycle edge leaves the driving reader looking at the parted tank.
    #[test]
    fn a_respawn_request_is_refused_before_the_wait_and_granted_after() {
        #[derive(Resource, Default)]
        struct DrivingSnapshot(Vec<Entity>);
        // Fixture wait: positive, so the probe has a tick before the opening.
        let wait = RespawnWait::new(Duration::from_secs(2));
        let mut app = placement_app();
        app.insert_resource(wait);
        app.init_resource::<DrivingSnapshot>().add_systems(
            Update,
            (|tanks: Query<Entity, With<ControlledBy>>, mut snapshot: ResMut<DrivingSnapshot>| {
                snapshot.0.clear();
                snapshot.0.extend(tanks.iter());
            })
            .in_set(SimPhase::DrivingForces),
        );
        join(&mut app, 1, crate::kind::fixture());
        app.update();
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<ControlledBy>>()
            .single(app.world())
            .expect("the joined player has a tank");
        knock_out(&mut app, root);
        let request = |app: &mut App, root: Entity| {
            app.world_mut()
                .get_mut::<TankCommand>(root)
                .expect("tank command")
                .respawn = true;
            app.update();
        };
        advance(&mut app, wait.ticks() - 1);
        request(&mut app, root);
        assert!(
            app.world().get::<ControlledBy>(root).is_some(),
            "a request one tick before the opening is refused"
        );
        app.world_mut()
            .get_mut::<TankCommand>(root)
            .expect("tank command")
            .respawn = false;
        advance(&mut app, 1);
        request(&mut app, root);
        assert!(
            app.world().get::<ControlledBy>(root).is_none(),
            "a request at the opening parts the player from the knocked-out tank"
        );
        let replacement = app
            .world_mut()
            .query_filtered::<Entity, With<ControlledBy>>()
            .single(app.world())
            .expect("one next tank");
        assert_eq!(
            app.world().resource::<DrivingSnapshot>().0,
            vec![replacement],
            "the first driving reader sees the complete next tank in this same update"
        );
    }

    /// The game's damage model: bots and players are combatants under the same respawn wait.
    /// Each keeps its old tank until the opening, then exactly one next tank keeps its id. Repeated
    /// lives catch a hidden limit; a second wait catches a wait compiled into the bot path.
    #[test]
    fn a_bot_respawns_at_its_scored_opening_and_never_before() {
        // Fixture waits, ms: positive, so each probe has a tick before the opening.
        for wait_ms in [1_500, 4_000] {
            let wait = RespawnWait::new(Duration::from_millis(wait_ms));
            let mut app = placement_app();
            app.insert_resource(wait)
                .insert_resource(BotCount(1))
                .init_resource::<BotSpawns>()
                .add_systems(
                    Update,
                    (spawn_bots, respawn_dead_bots, commit_bot_spawns).chain(),
                );
            app.update();
            let mut root = app
                .world_mut()
                .query_filtered::<Entity, With<Bot>>()
                .single(app.world())
                .expect("one fixture bot");
            let combatant = *app
                .world()
                .get::<CombatantId>(root)
                .expect("spawn identity");
            for replacement in 1..=3 {
                // Fixture repetitions, beyond a two-respawn limit.
                knock_out(&mut app, root);
                advance(&mut app, wait.ticks() - 1);
                app.update();
                assert!(
                    app.world().get::<Bot>(root).is_some(),
                    "no bot respawn before the opening"
                );
                advance(&mut app, 1);
                app.update();
                assert!(
                    app.world().get::<Bot>(root).is_none(),
                    "the bot parts from its old tank at the opening"
                );
                let (fresh, id, life) = app
                    .world_mut()
                    .query_filtered::<(Entity, &CombatantId, &CombatantLife), With<Bot>>()
                    .single(app.world())
                    .expect("exactly one tank of the bot");
                assert_ne!(fresh, root);
                assert_eq!(*id, combatant);
                assert_eq!(*life, CombatantLife(replacement));
                root = fresh;
            }
        }
    }

    /// In the game's damage model, every life of a player is a tank of the kind, with the shells and
    /// in the paint they brought, and every life of a bot one of the kind it was dealt. A spawn or a
    /// respawn that asked the lineup for a player's tank, or its sheet for the shells, would hand
    /// them what they did not pick. Fixture: the players bring the lineup's kinds against its order.
    #[test]
    fn every_life_is_a_tank_of_the_kind_its_owner_brought_or_was_dealt() {
        let mut app = placement_app();
        let lineup = Lineup::of_every_shipped_kind();
        let dealt = [0, 1].map(|nth| lineup.deal(nth).id().to_string());
        assert_ne!(dealt[0], dealt[1], "the fixture needs two kinds");
        let brought = [1, 0].map(|nth| lineup.deal(nth).share());
        app.insert_resource(lineup)
            .insert_resource(BotCount(2))
            .init_resource::<BotSpawns>()
            .add_systems(
                Update,
                (spawn_bots, respawn_dead_bots, commit_bot_spawns).chain(),
            );
        app.update();
        let kinds = |app: &mut App| {
            let mut kinds: Vec<(CombatantId, (String, Vec<u16>, WornPaint), Entity)> = app
                .world_mut()
                .query::<(&CombatantId, &Kind, &WeaponGate, &WornPaint, Entity)>()
                .iter(app.world())
                .map(|(&combatant, kind, gate, &worn, root)| {
                    let brought = (kind.id().to_string(), shells(gate).to_vec(), worn);
                    (combatant, brought, root)
                })
                .collect();
            kinds.sort_by_key(|(combatant, ..)| combatant.0);
            kinds
        };
        let bots = kinds(&mut app);
        assert_eq!([&bots[0].1.0, &bots[1].1.0], [&dealt[0], &dealt[1]]);
        for (_, _, root) in &bots {
            knock_out(&mut app, *root);
        }
        // Each player in turn stands on the one spawn point, or beside the tank out of action there.
        for (nth, brought) in brought.iter().enumerate() {
            let link = join(&mut app, nth as u64 + 1, brought);
            let load = one_fewer(brought);
            let paint = WornPaint(brought.livery().paints().len() as u8 - 1);
            let stated = JoinBattle::bringing(brought, &load, paint);
            let loadout = Loadout::admit(stated, app.world().resource::<Lineup>());
            (app.world_mut().entity_mut(link)).insert(loadout.expect("the lineup holds it"));
            app.update();
            let (_, (kind, shells, worn), root) = kinds(&mut app).pop().expect("the player's tank");
            assert_eq!(
                (&*kind, &*shells, worn),
                (&*brought.id().to_string(), load.counts(), paint),
                "player {nth}"
            );
            knock_out(&mut app, root);
            app.world_mut()
                .get_mut::<TankCommand>(root)
                .expect("a tank takes commands")
                .respawn = true;
            // Fixture picks, clear of each other and of the bots' homes.
            let picked = Vec2::new(-300.0, 300.0 + 50.0 * nth as f32);
            app.world_mut()
                .resource_mut::<SpawnOverrides>()
                .0
                .insert(link, picked);
        }
        let first_lives = kinds(&mut app);
        advance(&mut app, shipped_wait().ticks());
        app.update();
        for ((combatant, was, old), (same, is, new)) in first_lives.iter().zip(kinds(&mut app)) {
            assert_eq!(*combatant, same);
            assert_ne!(*old, new, "each tank began a next life");
            assert_eq!(*was, is, "combatant {}", combatant.0);
        }
    }

    /// The game's damage model: automatic joins and respawns share the minimum, keep it to tanks in
    /// action alone, stand beside one out of action, and retry a blocked request after its input edge
    /// is gone. A player's map pick still wins. Mutants: lane placement bypasses the minimum; keeping
    /// it to the old tank blocks an alone respawn; losing the latch requires a second request;
    /// applying the rule to a pick rejects it.
    #[test]
    fn automatic_spawns_wait_and_retry_but_player_picks_still_win() {
        let mut app = placement_app();
        let link = join(&mut app, 1, crate::kind::fixture());
        // Fixture identity: every server tank that can be knocked out is born with one.
        let blocker = stand(&mut app, Vec2::ZERO);
        app.world_mut()
            .entity_mut(blocker)
            .insert((CombatantId(99), CombatantLife(0)));
        app.update();
        assert_eq!(
            app.world().resource::<PendingClients>().0.len(),
            1,
            "the only authored point is too close to a live tank"
        );
        app.world_mut()
            .entity_mut(blocker)
            .insert(TankKnockedOut::crew_loss());
        app.update();
        assert!(app.world().resource::<PendingClients>().0.is_empty());
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<ControlledBy>>()
            .single(app.world())
            .expect("the queued player now has a tank");
        assert_beside(stands_at(&app, root), Vec2::ZERO);
        app.world_mut()
            .entity_mut(blocker)
            .remove::<TankKnockedOut>();
        knock_out(&mut app, root);
        advance(&mut app, shipped_wait().ticks());
        app.world_mut().entity_mut(root).insert(TankCommand {
            respawn: true,
            ..default()
        });
        app.update();
        assert_eq!(
            app.world().get::<RespawnState>(root),
            Some(&RespawnState {
                waiting: true,
                pick_refusal: None
            })
        );
        app.world_mut()
            .get_mut::<TankCommand>(root)
            .expect("tank command")
            .respawn = false;
        app.world_mut()
            .entity_mut(blocker)
            .insert(TankKnockedOut::crew_loss());
        app.update();
        let fresh = only::<ControlledBy>(&mut app);
        assert_ne!(fresh, root, "the pending request is granted");
        for old in [blocker, root] {
            assert_beside(stands_at(&app, fresh), stands_at(&app, old));
        }
        let picked = Vec2::new(50.0, 0.0); // ASSUMED fixture point, inside the mode minimum.
        app.world_mut()
            .resource_mut::<SpawnOverrides>()
            .0
            .insert(link, picked);
        app.world_mut()
            .entity_mut(blocker)
            .remove::<TankKnockedOut>();
        knock_out(&mut app, fresh);
        advance(&mut app, shipped_wait().ticks());
        app.world_mut().entity_mut(fresh).insert(TankCommand {
            respawn: true,
            ..default()
        });
        app.update();
        let pos = app
            .world_mut()
            .query_filtered::<&Position, With<ControlledBy>>()
            .single(app.world())
            .expect("the override still spawns the next tank")
            .0
            .xz();
        assert_eq!(
            pos, picked,
            "the player's free pick wins over the automatic minimum"
        );
        assert_eq!(
            app.world().resource::<SpawnOverrides>().0[&link],
            picked,
            "the player's choice persists after use"
        );
    }

    /// A tank of the fixture kind at `at` stands clear of one at `other`, near it.
    fn assert_beside(at: Vec2, other: Vec2) {
        let apart = at.distance(other);
        let radius = crate::kind::fixture().body().contact_radius();
        let reach = SPAWN_SEARCH_RINGS[SPAWN_SEARCH_RINGS.len() - 1].0;
        assert!(
            (2.0 * radius..=reach).contains(&apart),
            "{at} is {apart:.2} m from the tank at {other}"
        );
    }

    /// How many tanks there are, each clear of every other and of every turret off its tank.
    fn all_clear(app: &mut App, named: &str) -> usize {
        let world = app.world_mut();
        let mut tanks = world.query::<(&Position, &Kind, &LaunchedTurretPose)>();
        let bodies: Vec<(Vec2, f32)> = (tanks.iter(world))
            .flat_map(|(tank, kind, turret)| {
                let turret = turret.0.map(|(turret, _)| turret);
                let radius = kind.body().contact_radius();
                std::iter::once(tank.0)
                    .chain(turret)
                    .map(move |body| (body.xz(), radius))
            })
            .collect();
        for (nth, (body, radius)) in bodies.iter().enumerate() {
            for (other, other_radius) in &bodies[nth + 1..] {
                assert!(
                    body.distance_squared(*other) >= (radius + other_radius).powi(2),
                    "{named}: a body at {body} stands in one at {other}"
                );
            }
        }
        tanks.iter(world).count()
    }

    /// No tank is built inside another, whichever way its place was named: by the map, by a player's
    /// pick, by a bot's home or by an operator's lane. The game's damage model leaves every tank out
    /// of action where it ended, so each life here finds all the earlier ones about its place, and a
    /// turret off its tank among them. The solver would throw two that overlap apart.
    #[test]
    fn no_new_tank_stands_in_another_whichever_way_its_place_was_named() {
        // Fixture repetitions: past what the search's first ring holds.
        const LIVES: usize = 12;
        for named in ["map", "pick", "home"] {
            let mut app = placement_app();
            app.insert_resource(BotCount(u32::from(named == "home")))
                .init_resource::<BotSpawns>()
                .add_systems(
                    Update,
                    (spawn_bots, respawn_dead_bots, commit_bot_spawns).chain(),
                );
            let own: fn(&mut App) -> Entity = if named == "home" {
                only::<Bot>
            } else {
                let link = join(&mut app, 1, crate::kind::fixture());
                if named == "pick" {
                    let picked = Vec2::new(50.0, 0.0); // Fixture in-map point.
                    app.world_mut()
                        .resource_mut::<SpawnOverrides>()
                        .0
                        .insert(link, picked);
                }
                only::<ControlledBy>
            };
            app.update();
            for life in 1..=LIVES {
                let old = own(&mut app);
                knock_out(&mut app, old);
                if life == 2 {
                    // Fixture: a turret where the search's second ring looks first.
                    let (radius, dirs) = SPAWN_SEARCH_RINGS[1];
                    let turret = stands_at(&app, old) + dirs[0] * radius;
                    let turret = Vec3::new(turret.x, 0.0, turret.y);
                    app.world_mut()
                        .entity_mut(old)
                        .insert(LaunchedTurretPose(Some((turret, Quat::IDENTITY))));
                }
                advance(&mut app, shipped_wait().ticks());
                app.world_mut()
                    .get_mut::<TankCommand>(old)
                    .expect("a tank takes commands")
                    .respawn = true;
                app.update();
                assert_ne!(own(&mut app), old, "{named}: life {life}");
                assert_eq!(all_clear(&mut app, named), life + 1);
            }
        }
        let mut app = placement_app();
        super::super::ram::install_fixture(&mut app);
        app.update(); // The plan is made at startup.
        let mut ram = app.world_mut().resource_mut::<super::super::ram::Ram>();
        let planned = ram.pose().0.xz();
        stand(&mut app, planned);
        join(&mut app, 1, crate::kind::fixture());
        app.update();
        assert_eq!(all_clear(&mut app, "lane"), 2);
    }

    /// The game's damage model: body occupancy keeps the old life pending without another input
    /// edge; standing footprints refuse the pick and never auto-spawn when that refusal clears.
    #[test]
    fn blocked_map_picks_wait_only_for_body_occupancy() {
        for permanent in [false, true] {
            let mut app = spawn_pick_app();
            let client_id = PeerId::Netcode(1);
            let link = pick_link(&mut app, 1);
            app.world_mut()
                .resource_mut::<PendingClients>()
                .0
                .push(PendingJoin::new(link, client_id));
            app.update();
            let root = app
                .world_mut()
                .query_filtered::<Entity, With<ControlledBy>>()
                .single(app.world())
                .unwrap();
            let picked = Vec2::new(50.0, 0.0); // Fixture in-map point.
            let mut bodies = Vec::new();
            if permanent {
                app.world_mut()
                    .resource_mut::<SpawnObstacles>()
                    .0
                    .push(Transform::from_translation(Vec3::Y).with_scale(Vec3::splat(1000.0))); // Fixture footprint covers the finite search.
            } else {
                bodies = crowd(&mut app, picked);
            }
            app.world_mut()
                .resource_mut::<SpawnOverrides>()
                .0
                .insert(link, picked);
            knock_out(&mut app, root);
            advance(&mut app, shipped_wait().ticks());
            app.world_mut()
                .get_mut::<TankCommand>(root)
                .unwrap()
                .respawn = true;
            app.update();
            let expected = if permanent {
                RespawnState {
                    waiting: false,
                    pick_refusal: Some(SpawnPickRefusal::NoClearGround),
                }
            } else {
                RespawnState {
                    waiting: true,
                    pick_refusal: None,
                }
            };
            assert_eq!(app.world().get::<RespawnState>(root), Some(&expected));
            app.world_mut()
                .get_mut::<TankCommand>(root)
                .unwrap()
                .respawn = false;
            app.update();
            assert!(app.world().get::<ControlledBy>(root).is_some());
            app.world_mut().resource_mut::<SpawnObstacles>().0.clear();
            for body in bodies {
                app.world_mut().entity_mut(body).despawn();
            }
            app.update();
            if permanent {
                assert!(
                    app.world().get::<ControlledBy>(root).is_some(),
                    "a refused request cannot become an automatic respawn"
                );
                send_pick(&mut app, link, picked);
                app.world_mut()
                    .get_mut::<TankCommand>(root)
                    .unwrap()
                    .respawn = true;
                app.update();
            }
            assert!(app.world().get::<ControlledBy>(root).is_none());
            let position = app
                .world_mut()
                .query_filtered::<&Position, With<ControlledBy>>()
                .single(app.world())
                .unwrap();
            assert_eq!(position.0.xz(), picked);
        }
    }

    /// Receipt refuses nonfinite coordinates and a search wholly covered by standing footprints.
    #[test]
    fn spawn_pick_admission_refuses_nonfinite_and_fully_blocked_ground() {
        let half = crate::terrain_grid::FIXTURE_EXTENT.half_extent();
        let blocked = [Transform::from_translation(Vec3::Y).with_scale(Vec3::splat(1000.0))]; // Fixture footprint.
        let check = |blocks: &[Transform], x: f32| {
            let ground = FreeGround::bare(half, None, blocks);
            check_spawn_pick(&ground, SetSpawnPoint { x, z: 0.0 }, FIXTURE_BODY_RADIUS_M)
        };
        assert_eq!(check(&blocked, 0.0), Err(SpawnPickRefusal::NoClearGround));
        assert_eq!(check(&[], 0.0), Ok(Vec2::ZERO));
        assert_eq!(check(&[], f32::NAN), Err(SpawnPickRefusal::NonFinite));
    }

    /// Commands are deferred, so two queued joins must include earlier placements in the pass's
    /// live set. A disconnected waiting player must not receive an orphan tank later.
    #[test]
    fn joining_players_see_same_pass_spawns_and_disconnected_waiters_are_removed() {
        let mut app = placement_app();
        for id in 1..=2 {
            join(&mut app, id, crate::kind::fixture());
        }
        app.update();
        assert_eq!(app.world().resource::<PendingClients>().0.len(), 1);
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<ControlledBy>>()
                .iter(app.world())
                .count(),
            1,
            "a second player cannot reuse the sole point"
        );
        let link = app.world().resource::<PendingClients>().0[0].link;
        app.world_mut().entity_mut(link).remove::<Connected>();
        app.update();
        assert!(app.world().resource::<PendingClients>().0.is_empty());
    }

    /// When clear ground is short, the join priority, not arrival or query order, decides who
    /// spawns: a join already waiting goes first, then the lower client id. Mutants: dropping the
    /// sort hands the fixture's sole point to the first queued join; dropping the waiting key hands
    /// the freed point to a newer join with a lower id.
    #[test]
    fn joins_take_scarce_ground_waiting_first_then_by_client_id() {
        let mut app = placement_app();
        let join = |app: &mut App, id| join(app, id, crate::kind::fixture());
        let owner = |app: &mut App| {
            app.world_mut()
                .query::<(Entity, &ControlledBy, Has<TankKnockedOut>)>()
                .iter(app.world())
                .filter(|(_, _, knocked_out)| !knocked_out)
                .map(|(root, controlled, _)| (root, controlled.owner))
                .collect::<Vec<_>>()
        };
        // Fixture ids: queued high before low.
        let high = join(&mut app, 2);
        let low = join(&mut app, 1);
        app.update();
        let [(first, spawned)] = owner(&mut app)[..] else {
            panic!("one join takes the sole point");
        };
        assert_eq!(spawned, low, "the lower client id spawns first");
        let lower = join(&mut app, 0);
        app.world_mut()
            .entity_mut(first)
            .insert(TankKnockedOut::crew_loss());
        app.update();
        let [(_, spawned)] = owner(&mut app)[..] else {
            panic!("one join takes the freed point");
        };
        assert_eq!(
            spawned, high,
            "the join already waiting spawns before a newer, lower id"
        );
        let queued: Vec<Entity> = app
            .world()
            .resource::<PendingClients>()
            .0
            .iter()
            .map(|join| join.link)
            .collect();
        assert_eq!(queued, vec![lower]);
    }

    /// Every map's authored automatic spawn points must clear its construction footprints expanded
    /// by the same occupancy radius as the player's spawn-map path. This catches placement edits
    /// that would put an automatically spawned tank in a construction, regardless of prototype id.
    #[test]
    fn authored_spawn_points_clear_construction_footprints() {
        let radius = shipped_lineup().contact_radius();
        let manifest = crate::map::tests::shipped_manifest();
        for instance in &manifest.instances {
            let pose = instance.pose.at_height(0.0);
            let block = match &manifest.prototypes[&instance.prototype] {
                prototype @ crate::map::Prototype::Block { .. } => prototype
                    .block(pose)
                    .expect("a block prototype supplies its unit-cube transform"),
                crate::map::Prototype::Construction { asset } => crate::construction::footprint(
                    manifest
                        .constructions
                        .get(asset)
                        .expect("map load resolved every structure"),
                    pose,
                ),
            };
            if let Some(footprint) = block_footprint(&block, None) {
                for point in manifest.spawn_points.as_slice() {
                    assert!(
                        !footprint_denies(footprint, *point, radius),
                        "spawn {point:?} overlaps construction {}",
                        instance.id
                    );
                }
            }
        }
    }

    /// An in-bounds request passes through untouched; an out-of-bounds one is CLAMPED into the
    /// playable square rather than refused, so a click near the map edge still places you. A
    /// non-finite request is REFUSED outright: a NaN spawn would NaN the solver the moment the
    /// body enters the world, and no clamp can repair it (NaN survives `clamp`).
    #[test]
    fn spawn_requests_are_clamped_into_the_world() {
        let half = crate::terrain_grid::FIXTURE_EXTENT.half_extent();
        let limit = spawn_map::spawn_limit(half);
        assert_eq!(
            validate_spawn_request(half, SetSpawnPoint { x: 40.0, z: -90.0 }),
            Some(Vec2::new(40.0, -90.0)),
        );
        assert_eq!(
            validate_spawn_request(
                half,
                SetSpawnPoint {
                    x: 99_000.0,
                    z: -99_000.0,
                }
            ),
            Some(Vec2::new(limit, -limit)),
        );
        assert_eq!(
            validate_spawn_request(
                half,
                SetSpawnPoint {
                    x: f32::NAN,
                    z: 0.0
                }
            ),
            None,
        );
        assert_eq!(
            validate_spawn_request(
                half,
                SetSpawnPoint {
                    x: 0.0,
                    z: f32::INFINITY,
                }
            ),
            None,
        );
    }

    /// THE regression guard for "tanks spawn underground", netcode half: every spawn point this
    /// layer owns — the lanes a joining client fans out onto, the interpolation bot, and the
    /// extreme corners a spawn-map click can be clamped to — resolved through the shared rule
    /// against the REAL heightmap.
    ///
    /// The sim half lives in `terrain_grid` and covers the offline duel; it cannot cover these,
    /// because `src/net/tests/net_boundary.rs` forbids sim code from naming `crate::net`. Same
    /// rule, same assertion helper, asserted from the layer that owns the points.
    #[test]
    fn every_netcode_spawn_point_lands_above_the_shipped_terrain() {
        use crate::terrain_grid::tests::{
            FIXTURE_STANCE, assert_spawn_clears_terrain, shipped_grid,
        };
        let grid = shipped_grid();
        let manifest = crate::map::tests::shipped_manifest();
        for (index, &point) in manifest.spawn_points.as_slice().iter().enumerate() {
            assert_spawn_clears_terrain(
                &grid,
                &format!("authored spawn {index}"),
                point,
                FIXTURE_STANCE,
            );
        }
        // Lanes fan out from the origin and the bots' homes from theirs; 8 covers far more clients
        // than a match holds.
        for lane in 0..8 {
            assert_spawn_clears_terrain(
                &grid,
                &format!("server lane {lane}"),
                lane_spawn_xz(Vec2::ZERO, lane, FIXTURE_BODY_RADIUS_M),
                FIXTURE_STANCE,
            );
            assert_spawn_clears_terrain(
                &grid,
                &format!("bot {lane}"),
                bot_home_xz(lane, FIXTURE_BODY_RADIUS_M),
                FIXTURE_STANCE,
            );
        }
        // The extremes a spawn-map click can reach, which the authority clamps to before resolving.
        let limit = spawn_map::spawn_limit(grid.half_extent());
        for (name, xz) in [
            ("spawn-map corner -,-", Vec2::new(-limit, -limit)),
            ("spawn-map corner +,+", Vec2::new(limit, limit)),
            ("spawn-map corner -,+", Vec2::new(-limit, limit)),
            ("spawn-map corner +,-", Vec2::new(limit, -limit)),
        ] {
            assert_spawn_clears_terrain(&grid, name, xz, FIXTURE_STANCE);
        }
    }

    /// The place the search finds a fixture tank at `desired` among `bodies` and `blocks`, on flat
    /// ground.
    fn nearest(
        desired: Vec2,
        bodies: &[(Vec2, f32)],
        blocks: &[Transform],
    ) -> Result<Vec2, SpawnBlockage> {
        let half = crate::terrain_grid::FIXTURE_EXTENT.half_extent();
        let mut ground = FreeGround::bare(half, None, blocks);
        for &(body, radius) in bodies {
            ground.take(body, radius);
        }
        ground.nearest(desired, FIXTURE_BODY_RADIUS_M)
    }

    /// The occupancy policy: a free request passes through untouched; a request on top of a
    /// tank is nudged to the FIRST free candidate of the deterministic ring search; a fully
    /// crowded neighbourhood is [`SpawnBlockage::Occupied`] (the request waits).
    #[test]
    fn occupied_spawn_requests_are_nudged_deterministically() {
        let desired = Vec2::new(100.0, -50.0);
        // Free field: untouched.
        assert_eq!(nearest(desired, &[], &[]), Ok(desired));
        // A tank exactly at the radius is NOT blocking (>= is free)…
        let at_radius = desired + Vec2::new(2.0 * FIXTURE_BODY_RADIUS_M, 0.0);
        assert_eq!(
            nearest(desired, &[(at_radius, FIXTURE_BODY_RADIUS_M)], &[]),
            Ok(desired),
        );
        // The occupant's own radius counts, not the asker's twice: a body twice as wide denies the
        // same point.
        assert_ne!(
            nearest(desired, &[(at_radius, 2.0 * FIXTURE_BODY_RADIUS_M)], &[]),
            Ok(desired),
        );
        // …but one inside it is, and the search takes candidates in fixed ring order: the
        // occupant at +5.9 m X blocks the request, blocks +X@8 (2.1 m away) and NE@8 (5.66 m
        // away), so the first FREE candidate is +Z@8 — deterministically.
        let blocking = desired + Vec2::new((2.0 * FIXTURE_BODY_RADIUS_M) - 0.1, 0.0);
        assert_eq!(
            nearest(desired, &[(blocking, FIXTURE_BODY_RADIUS_M)], &[]),
            Ok(desired + SPAWN_DIRS_8[2] * SPAWN_SEARCH_RINGS[0].0),
            "first free candidate in fixed ring order"
        );
        // A tank ON the point (opponent parked there): first candidate +X@8 is 8 m away — free.
        assert_eq!(
            nearest(desired, &[(desired, FIXTURE_BODY_RADIUS_M)], &[]),
            Ok(desired + Vec2::new(SPAWN_SEARCH_RINGS[0].0, 0.0))
        );
        // Every candidate occupied (a tank parked on each): the request waits.
        let crowd: Vec<_> = candidates(desired)
            .map(|at| (at, FIXTURE_BODY_RADIUS_M))
            .collect();
        assert_eq!(nearest(desired, &crowd, &[]), Err(SpawnBlockage::Occupied));
        // Candidates near the map edge clamp into the placeable square.
        let limit = spawn_map::spawn_limit(crate::terrain_grid::FIXTURE_EXTENT.half_extent());
        let corner = Vec2::new(limit, limit);
        let spot =
            nearest(corner, &[(corner, FIXTURE_BODY_RADIUS_M)], &[]).expect("a ring is free");
        assert_ne!(spot, corner);
        assert!(spot.x.abs() <= limit && spot.y.abs() <= limit);
    }

    /// A construction block in the [`TerrainMap`] encoding (`world::spawn_block` / `scatter`): a
    /// `size`-metre box standing on a surface at y = 0, centred at `center` in XZ, its bottom
    /// `sink` metres under that surface (the house proxy's skirt).
    fn construction(center: Vec2, size: Vec3, sink: f32) -> Transform {
        Transform::from_xyz(center.x, size.y / 2.0 - sink, center.y).with_scale(size)
    }

    /// The construction rule: a spawn inside a house is refused and the ring search lands the tank
    /// outside its walls, while the flat-slab world's GROUND block — a block whose top IS the
    /// surface it defines — denies nothing (it would otherwise swallow the whole placeable square).
    #[test]
    fn spawns_inside_a_construction_are_refused_and_the_ground_block_is_not() {
        let desired = Vec2::new(100.0, -50.0);
        // DERIVED fixture: a hall 16 m × 20 m plus a 3 m body radius has the same footprint
        // covers every ring-8 candidate (max |dx| = 8 < 11, |dz| = 8 < 13), so the first free
        // candidate is ring 16's +X — deterministically, in fixed ring order.
        let hall = construction(desired, Vec3::new(16.0, 6.0, 20.0), 0.5);
        let spot = nearest(desired, &[], &[hall]).expect("a ring is free");
        assert_eq!(spot, desired + SPAWN_DIRS_13[0] * SPAWN_SEARCH_RINGS[1].0);
        let walls = block_footprint(&hall, None).expect("a construction stands on the map");
        assert!(
            !footprint_denies(walls, spot, FIXTURE_BODY_RADIUS_M),
            "the resolved spot must clear the construction's walls"
        );
        // The flat-slab world's ground: a 1500 m block whose top face IS the surface every spawn
        // stands on. Under a footprint-only rule it would occupy the entire world.
        let ground = Transform::from_xyz(0.0, -0.5, 0.0).with_scale(Vec3::new(1500.0, 1.0, 1500.0));
        assert_eq!(
            block_footprint(&ground, None),
            None,
            "the ground is not a wall"
        );
        assert_eq!(nearest(desired, &[], &[ground]), Ok(desired));
        // A house standing ON that ground is still occupancy — the ground term never masks it.
        let house = construction(desired, Vec3::new(4.0, 3.0, 6.0), 0.5);
        let spot = nearest(desired, &[], &[ground, house]).expect("a ring is free");
        assert!(!footprint_denies(
            block_footprint(&house, None).expect("a house stands on the map"),
            spot,
            FIXTURE_BODY_RADIUS_M,
        ));
    }

    /// A HOUSE OF THE DESTRUCTION MODEL STILL REFUSES A SPAWN INSIDE IT: its walls are no terrain
    /// block (playtest fork F9), so its bounds stand in the spawn obstacles, and a request at the
    /// shipped house's centre (yawed, fixture data) is nudged clear of them. A
    /// world that dropped the houses from spawn avoidance with the blocks lands a tank inside one.
    #[test]
    fn a_spawn_inside_a_house_of_the_destruction_model_is_refused() {
        let desired = Vec2::new(-120.0, 64.0);
        let pose = Transform::from_xyz(desired.x, 0.0, desired.y)
            .with_rotation(Quat::from_rotation_y(0.4));
        let house = crate::construction::footprint(
            &crate::construction::tests::shipped_house(),
            pose.to_isometry(),
        );
        let walls = block_footprint(&house, None).expect("a house stands on the map");
        assert!(
            footprint_denies(walls, desired, FIXTURE_BODY_RADIUS_M),
            "the house covers its own centre"
        );
        let spot = nearest(desired, &[], &[house]).expect("a ring is free");
        assert!(!footprint_denies(walls, spot, FIXTURE_BODY_RADIUS_M));
    }

    /// The ring tables are what their doc claims: per-ring count `max(8, ceil(2πr / 8 m))` (so
    /// candidate spacing never exceeds ~8 m of arc — the 8-spoke pattern left 37.7 m gaps at
    /// 48 m), radii ascending, and every entry the exact unit vector `(cos, sin)(2πk/n)` CCW
    /// from +X. Test-side trig only — the tables themselves are constants.
    #[test]
    fn spawn_search_rings_are_unit_uniform_and_dense_enough() {
        let mut previous = 0.0_f32;
        for (radius, dirs) in SPAWN_SEARCH_RINGS {
            assert!(radius > previous, "ring radii must ascend");
            previous = radius;
            let n = dirs.len();
            let want = ((core::f32::consts::TAU * radius / 8.0).ceil() as usize).max(8);
            assert_eq!(n, want, "ring {radius} m needs {want} directions, has {n}");
            for (k, dir) in dirs.iter().enumerate() {
                let angle = core::f32::consts::TAU * k as f32 / n as f32;
                let exact = Vec2::new(angle.cos(), angle.sin());
                assert!(
                    (*dir - exact).length() < 1e-6,
                    "ring {radius} m dir {k} is {dir:?}, wants {exact:?}"
                );
            }
        }
        assert_eq!(
            SPAWN_SEARCH_RINGS[SPAWN_SEARCH_RINGS.len() - 1].0,
            48.0,
            "the ~50 m search budget is unchanged"
        );
    }

    /// Occupied compass points do not imply occupied intervening arcs. Dense outer rings must
    /// find clear ground between them; players rely on the nearby candidate search covering it.
    #[test]
    fn outer_ring_between_spokes_gap_is_searched() {
        let desired = Vec2::new(100.0, -50.0);
        let mut crowd = vec![(desired, FIXTURE_BODY_RADIUS_M)];
        // Every candidate of every ring below 48 m…
        for (radius, dirs) in &SPAWN_SEARCH_RINGS[..SPAWN_SEARCH_RINGS.len() - 1] {
            for &dir in *dirs {
                crowd.push((desired + dir * *radius, FIXTURE_BODY_RADIUS_M));
            }
        }
        // …plus exactly the old 8 compass spokes at 48 m.
        for dir in SPAWN_DIRS_8 {
            crowd.push((desired + dir * 48.0, FIXTURE_BODY_RADIUS_M));
        }
        let spot = nearest(desired, &crowd, &[]).expect("a between-spokes candidate is free");
        // The first free candidate in fixed order: ring 48's direction 1 (9.47° — 7.93 m of arc
        // from the occupied +X spoke, outside the 6 m occupancy radius).
        assert_eq!(spot, desired + SPAWN_DIRS_38[1] * 48.0);
        assert!(
            (spot - desired).length() > 47.9,
            "the free spot sits on the outer ring"
        );
        for (tank, _) in &crowd {
            assert!(
                spot.distance(*tank) >= (2.0 * FIXTURE_BODY_RADIUS_M),
                "the found spot must clear every occupant"
            );
        }
    }

    /// A FIXED SPAWN'S LANES ARE STABLE AND CHECKED. A link keeps its lane for every life of the
    /// Battle, so harness respawns never walk a tank sideways off the map, and each new link takes
    /// the next lane. A lane whose point leaves the placeable square is refused by name before the
    /// spawn rule, which treats a point outside the world span as a bug. Fixture data: the point,
    /// the radius and the square.
    #[test]
    fn a_fixed_spawns_lanes_are_kept_per_link_and_refused_outside_the_square() {
        let mut world = World::new();
        let [a, b] = [(); 2].map(|()| world.spawn_empty().id());
        let mut lanes = SpawnLane::default();
        assert_eq!(
            [
                lanes.of(a),
                lanes.of(b),
                lanes.of(a),
                lanes.of(a),
                lanes.of(b)
            ],
            [0, 1, 0, 0, 1]
        );
        // A script's poses go to the lanes in order, each at its own turn, and the lanes past the
        // list fan about the last: one pose still spawns every link about it.
        let turned = Quat::from_rotation_y(1.0);
        let poses = [(Vec2::ZERO, Quat::IDENTITY), (Vec2::splat(9.0), turned)];
        assert_eq!(
            [0, 1, 2, 3].map(|lane| lane_pose(&poses, lane)),
            [
                (Vec2::ZERO, 0, Quat::IDENTITY),
                (Vec2::splat(9.0), 0, turned),
                (Vec2::splat(9.0), 1, turned),
                (Vec2::splat(9.0), 2, turned)
            ]
        );
        assert_eq!(lane_pose(&poses[..1], 2), (Vec2::ZERO, 2, Quat::IDENTITY));
        const LIMIT_M: f32 = 20.0;
        assert_eq!(
            fixed_lane_xz(Vec2::ZERO, 1, FIXTURE_BODY_RADIUS_M, LIMIT_M),
            Ok(lane_spawn_xz(Vec2::ZERO, 1, FIXTURE_BODY_RADIUS_M))
        );
        // Lane 7 sits four lane spacings (28 m) out.
        let refused = fixed_lane_xz(Vec2::ZERO, 7, FIXTURE_BODY_RADIUS_M, LIMIT_M).unwrap_err();
        assert_eq!(refused.lane, 7);
        assert!(
            refused.to_string().starts_with("lane 7 at (28.0, 0.0)"),
            "{refused}"
        );
    }

    /// Phase attribution relies on the owning installers' actual set membership. A synthetic
    /// producer cannot catch a removed BotBrain/Servos registration in the shipped composition.
    #[test]
    fn owning_installers_register_the_measured_producers() {
        let mut app = App::new();
        install_fixed_input(&mut app);
        crate::tank::sim_plugin(&mut app);
        let schedules = app.world().resource::<bevy::ecs::schedule::Schedules>();
        let graph = schedules.get(FixedUpdate).unwrap().graph();
        for (name, set) in [
            ("::drive_bot", crate::cost::phases::FixedWork::BotBrain),
            ("::drive_servos", crate::cost::phases::FixedWork::Servos),
        ] {
            let producer = graph
                .systems
                .iter()
                .find(|(_, s, _)| s.name().ends_with(name))
                .expect("the owning installer registers the producer")
                .0;
            let set = graph
                .system_sets
                .get_key(set.intern())
                .expect("the producer names its measured phase");
            assert!(
                graph.hierarchy().contains_edge(set.into(), producer.into()),
                "{name} is outside its measured phase"
            );
        }
    }
}
