//! Real-UDP integration tests for shot transport (ADR-0021).
//!
//! Seeded, content-blind inbound loss remains outside the production protocol path. The harness
//! verifies observer exactly-once presentation, sanctioned outcomes, and owner-private damage facts.

use core::time::Duration;
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr};

use avian3d::prelude::{Collider, CollisionLayers, LayerMask, Position, RigidBody, Rotation};
use bevy::prelude::*;
use lightyear::connection::client_of::ClientOf;
use lightyear::link::{LinkReceiveSystems, RecvPayload};
use lightyear::prelude::client::{
    Client, ClientPlugins, Connect, Connected, NetcodeClient, NetcodeConfig,
};
use lightyear::prelude::server::{
    NetcodeConfig as ServerNetcodeConfig, NetcodeServer, ServerPlugins, ServerUdpIo, Start,
};
use lightyear::prelude::*;

use super::client::install_fire_ingress;
use super::disclosure::CombatDisclosure;
use super::hit_feel::LocalHitConfirmed;
use super::protocol::{DamageReceipt, NetCrew, NetTank, VolumeSnapshot, protocol_id};
use super::server::attach_replication_sender;
use super::test_harness::{base_app, finish, free_port, lock_real_udp_test};
use crate::ballistics::{
    BallisticVolume, ComponentHealth, FireShell, FireShellOrigin, Impact, RoundBody, ShellDamage,
    Shot, ShotSource,
};
use crate::damage::{KnockoutReason, TankKnockedOut, VolumeOf};
use crate::sim_tick::StepPart;
use crate::tank::{Muzzle, TankRoot, TankServos, Weapon, WeaponGate, WeaponIndex, WeaponRound};
use crate::{ClientReplica, CombatantId, Layer, ShotId};

/// Configured seeded packet-loss rate on each client's inbound link.
const LOSS: f32 = 0.10;

/// Independent seeds ensure both real inbound links exercise the deterministic loss seam.
const SHOOTER_SEED: u64 = 0xC0FFEE_D15EA5E;
const OBSERVER_SEED: u64 = 0x0B5E_0B5E_5EED;

/// Distinct client identities separate the owner from the unowned observer.
const SHOOTER_CLIENT_ID: u64 = 1;
const OBSERVER_CLIENT_ID: u64 = 2;
/// Fixed, match-local test identity inserted synchronously with the server-side shooter spawn.
const SHOOTER_COMBATANT: CombatantId = CombatantId(1);
/// Non-default owner-private snapshots prove the disclosure filter, rather than mere component setup.
const OWNER_SNAPSHOT_HELD: u32 = 73;

/// Shots fired by the scripted run: both fire mechanisms, alternating.
const SHOTS: u32 = 10;

/// DERIVED from the scale scenario: the public roots the sustained stream fires from.
const VOLLEY_COMBATANTS: u64 = 30;
const VOLLEY_WEAPONS: u8 = 2;

/// Fixture data: the harness's rounds as (muzzle speed m/s, body, wound). Every fixture weapon slot
/// lists them in this order, so a scripted shell names its round by index and each client binds
/// the same round from its own fixture weapons ([`arm_fixture_weapons`]).
const FIXTURE_ROUNDS: [(f32, RoundBody, f32); 2] = [
    (
        800.0,
        RoundBody {
            mass: 10.2,
            caliber: 0.088,
            nose_factor: 0.3,
        },
        30.0,
    ),
    (
        800.0,
        RoundBody {
            mass: 0.0118,
            caliber: 0.0079,
            nose_factor: 0.5,
        },
        10.0,
    ),
];
/// The cannon fixture's index in [`FIXTURE_ROUNDS`].
const CANNON_ROUND: u8 = 0;
/// The MG fixture's index in [`FIXTURE_ROUNDS`].
const MG_ROUND: u8 = 1;

/// Fixture: when in its step a scripted shot leaves, half-way for every other step's.
fn moment_of(shot: ShotId) -> StepPart {
    if shot.fire_tick.is_multiple_of(2) {
        StepPart::HALF
    } else {
        default()
    }
}

/// A scripted authority shell firing `source`'s fixture round from its weapon slot.
fn scripted_shell(
    mechanism: crate::spec::FireMechanism,
    source: ShotSource,
    shot: ShotId,
) -> FireShell {
    let (speed, body, wound) = FIXTURE_ROUNDS[usize::from(source.round)];
    FireShell {
        effects: crate::rounds::FlightEffects::fixture_traced(),
        muzzle: crate::guns::MuzzleEmission::fixture_cannon(),
        blast: crate::guns::MuzzleBlast::fixture(),
        birth: MUZZLE,
        origin: MUZZLE,
        direction: Dir3::NEG_Z,
        speed,
        caliber: body.caliber,
        mass: body.mass,
        drag_k: crate::ballistics::fixture_drag_k(body.caliber, body.mass),
        nose_factor: body.nose_factor,
        penetrator_caliber: body.caliber,
        penetrator_mass: body.mass,
        wound,
        burst: None,
        fuze_mode: 0,
        contact: crate::rounds::ContactPreset::fixture(),
        mechanism,
        tracer: true,
        shot_origin: FireShellOrigin::Local,
        shooter: Some(source),
        into_step: moment_of(shot),
        ago_s: 0.0,
        shot: Some(shot),
    }
}

/// Give each replicated root the fixture weapon slots the scripts fire from, as a production
/// client's rig does at spawn: the receive path binds every fire's round from these lists.
fn arm_fixture_weapons(add: On<Add<NetTank>>, mut commands: Commands) {
    let rounds: Vec<WeaponRound> = FIXTURE_ROUNDS
        .iter()
        .map(|&(speed, body, wound)| {
            let mut fixture = WeaponRound::resolve("88mm_AP").expect("a shipped round");
            fixture.round.muzzle_speed = speed;
            fixture.round.body = body;
            fixture.round.flying = body;
            fixture.round.penetrator = body;
            fixture.round.drag_k = crate::ballistics::fixture_drag_k(body.caliber, body.mass);
            fixture.round.wound = wound;
            fixture
        })
        .collect();
    for slot in 0..usize::from(VOLLEY_WEAPONS) {
        commands.spawn((
            Muzzle,
            WeaponIndex(slot),
            TankRoot(add.entity),
            Weapon {
                bore_length: 0.4,
                name: format!("fixture {slot}"),
                rounds: rounds.clone(),
                fire_cycle: crate::spec::FireCycle::Single(crate::tank::loading::Racks::one_group(
                    crate::sim_tick::TickSpan::from_secs(1.0).expect("fixture reload"),
                )),
                recoil: None,
                barrel: None,
                fire: Vec::new(),
                load: Vec::new(),
                trigger: crate::spec::Trigger::Primary,
            },
        ));
    }
}
/// Fixture: one second of sustained traffic.
const SUSTAINED_STREAM_TICKS: u32 = crate::sim_tick::seconds(1);
/// Fixture: one second for repair and ACK settlement, and for a second copy of a round to show.
const SETTLEMENT_STEPS: u32 = crate::sim_tick::seconds(1);

/// Configured spacing between scripted shots.
const FIRE_INTERVAL: u32 = crate::sim_tick::ticks(Duration::from_millis(125));

/// Fixed plate distance for this harness.
const RANGE: f32 = 125.0;

/// Configured raw receive delay.
const OBSERVER_CATCH_UP_DELAY_TICKS: u32 = crate::sim_tick::ticks(Duration::from_millis(200));

/// Fixture: two seconds of Link-level sampling.
const MEASUREMENT_WINDOW_STEPS: u32 = crate::sim_tick::seconds(2);

// ---------------------------------------------------------------------------------------------
// The seeded loss injector — our conditioning seam (see the module doc).
// ---------------------------------------------------------------------------------------------

/// Seeded packet-drop state for the client's inbound link. A tiny LCG (Numerical Recipes constants)
/// rather than a dependency: the sequence must be identical on every machine and every run, and the
/// only property required of it is a uniform stream.
#[derive(Resource)]
struct SeededLoss {
    state: u64,
    loss: f32,
    /// Payloads dropped so far — asserted non-zero, so a test that silently stopped conditioning the
    /// link (an upstream reorder of `LinkSystems::Receive`, say) fails loudly instead of passing for
    /// the wrong reason.
    dropped: u32,
    /// Payloads let through — the denominator for the observed loss rate the test reports.
    passed: u32,
}

/// Raw payloads admitted to the client link before this harness delays or drops any of them.
///
/// These are transport packets, not shot messages. They deliberately include handshake, replication,
/// acknowledgement, and game payloads, so they explain the denominator beside the impairment result
/// without pretending to be a gameplay-event count.
#[derive(Resource, Default)]
struct RawInboundPayloads {
    packets: u64,
    bytes: u64,
}

#[derive(Clone, Copy)]
struct PayloadSample {
    packets: u64,
    bytes: u64,
}

impl PayloadSample {
    fn delta_since(self, before: Self) -> Self {
        Self {
            packets: self.packets - before.packets,
            bytes: self.bytes - before.bytes,
        }
    }

    fn noisy_estimate_after_baseline(self, baseline: Self) -> (i128, i128) {
        (
            i128::from(self.packets) - i128::from(baseline.packets),
            i128::from(self.bytes) - i128::from(baseline.bytes),
        )
    }
}

fn raw_inbound_sample(app: &App) -> PayloadSample {
    let raw = app.world().resource::<RawInboundPayloads>();
    PayloadSample {
        packets: raw.packets,
        bytes: raw.bytes,
    }
}

impl SeededLoss {
    fn next_f32(&mut self) -> f32 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // Use upper bits, avoiding the LCG's weak low-bit sequence.
        ((self.state >> 40) as f32) / ((1u32 << 24) as f32)
    }
}

/// Drop whole inbound payloads with a seeded probability — the conditioning seam. Registered
/// `.in_set(LinkSystems::Receive).after(LinkReceiveSystems::ApplyConditioner)`: exactly where
/// lightyear's own `LinkConditioner` releases packets into the receive buffer, and BEFORE netcode,
/// the transport channels, or the message layer read a single byte. Content-blind by construction
/// (these are opaque `RecvPayload` byte buffers).
fn drop_packets(mut links: Query<&mut Link, With<Client>>, mut loss: ResMut<SeededLoss>) {
    for mut link in &mut links {
        let payloads: Vec<_> = link.recv.drain().collect();
        for payload in payloads {
            if loss.next_f32() < loss.loss {
                loss.dropped += 1;
            } else {
                loss.passed += 1;
                link.recv.push_raw(payload);
            }
        }
    }
}

/// Count opaque datagrams at the same receive seam as the loss injector, before either impairment
/// stage touches the queue. `LinkReceiver` intentionally exposes a drain/push interface rather than
/// iteration; preserving the FIFO queue this way keeps the production decoder path unchanged.
fn count_raw_inbound_payloads(
    mut links: Query<&mut Link, With<Client>>,
    mut raw: ResMut<RawInboundPayloads>,
) {
    for mut link in &mut links {
        let payloads: Vec<_> = link.recv.drain().collect();
        for payload in payloads {
            raw.packets += 1;
            raw.bytes += payload.len() as u64;
            link.recv.push_raw(payload);
        }
    }
}

/// Observer-only fixed-tick holding of opaque payloads. This is a real-link delay (not a synthetic
/// fire event): data arrives over UDP, waits below Lightyear's decoder, then traverses the normal
/// transport/channel/message pipeline and the seeded loss injector.
#[derive(Resource, Default)]
struct ObserverPayloadDelay {
    tick: u32,
    armed: bool,
    held: VecDeque<(u32, RecvPayload)>,
}

fn delay_observer_packets(
    mut links: Query<&mut Link, With<Client>>,
    mut delay: ResMut<ObserverPayloadDelay>,
) {
    delay.tick += 1;
    if !delay.armed {
        return;
    }
    let release_tick = delay.tick + OBSERVER_CATCH_UP_DELAY_TICKS;
    for mut link in &mut links {
        for payload in link.recv.drain() {
            delay.held.push_back((release_tick, payload));
        }
        while delay
            .held
            .front()
            .is_some_and(|(release, _)| *release <= delay.tick)
        {
            let (_, payload) = delay.held.pop_front().expect("front was present");
            link.recv.push_raw(payload);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Test-only sim wiring: the shots, and the record of what each end saw.
// ---------------------------------------------------------------------------------------------

/// The server's fire script: one shot every [`FIRE_INTERVAL`] ticks, from a fixed muzzle at the plate,
/// raised into the same `FireShell` seam `shooting::fire` uses. It MUST run inside `FixedUpdate` (not
/// from the test loop): the explicit stable `ShotId` and `shot_transport::queue_fire` both read the
/// authority timeline at trigger time. Firing outside the fixed schedule would split those ticks and
/// break the correlation under test.
fn fire_script(
    armed: Res<FireArmed>,
    shooter: Res<ShooterTank>,
    timeline: Res<LocalTimeline>,
    mut fired: Local<u32>,
    mut tick: Local<u32>,
    mut commands: Commands,
) {
    // The fixture arms after the peer has received its shooter and idle stream.
    if !armed.0 {
        return;
    }
    let Some(shooter) = shooter.0 else {
        return;
    };
    *tick += 1;
    if *fired >= SHOTS || !(*tick).is_multiple_of(FIRE_INTERVAL) {
        return;
    }
    *fired += 1;
    let mechanism = if (*fired).is_multiple_of(2) {
        crate::spec::FireMechanism::Automatic
    } else {
        crate::spec::FireMechanism::Single
    };
    let weapon = u8::from(mechanism == crate::spec::FireMechanism::Automatic);
    let shot = ShotId {
        combatant: SHOOTER_COMBATANT,
        weapon,
        // `shot_transport::queue_fire` reads this same authority timeline in this fixed step.
        fire_tick: timeline.tick().0,
    };
    commands.trigger(scripted_shell(
        mechanism,
        ShotSource {
            tank: shooter,
            weapon: weapon as usize,
            round: CANNON_ROUND,
        },
        shot,
    ));
}

/// The owned, replicated server shooter. It is absent until the real client link connects.
#[derive(Resource, Default)]
struct ShooterTank(Option<Entity>);

/// The public replicated roots the sustained stream fires from. They are deliberately server-side
/// scripted roots rather than socket clients: this isolates public fan-out from client-process
/// scheduling while retaining real server-to-client UDP delivery.
#[derive(Resource, Default)]
struct VolleyRoots(Vec<Entity>);

/// Spawns the public roots, independently from the ordinary mixed-mechanism script.
#[derive(Resource, Default)]
struct VolleyArmed(bool);

/// Enables the sustained automatic stream once its receivers hold every public root.
#[derive(Resource, Default)]
struct SustainedStreamArmed(bool);

/// How far the sustained stream has come, and the cannon's shot in it.
#[derive(Resource, Default)]
struct SustainedStreamShots {
    ticks_emitted: u32,
    cannon: Option<ShotId>,
}

/// The shooter's gate: what its kind spawns with.
fn owner_gate() -> WeaponGate {
    let kind = crate::kind::fixture();
    kind.body()
        .weapon_state(&crate::tank::shell_load::ShellLoad::usual(kind.sheet()))
        .0
}

/// Spawn the shooter with the same ownership bundle as a player tank, after a real client link has a
/// [`ReplicationSender`]. Lightyear then supplies `Controlled` on that client's mapped replica.
fn spawn_owned_shooter(
    clients: Query<(Entity, &RemoteId), (With<ClientOf>, With<Connected>, With<ReplicationSender>)>,
    mut shooter: ResMut<ShooterTank>,
    mut commands: Commands,
) {
    if shooter.0.is_some() {
        return;
    }
    let Some((link, _)) = clients
        .iter()
        .find(|(_, remote)| matches!(remote.0, PeerId::Netcode(SHOOTER_CLIENT_ID)))
    else {
        return;
    };
    shooter.0 = Some(
        commands
            .spawn((
                NetTank,
                crate::kind::fixture().share(),
                SHOOTER_COMBATANT,
                NetCrew {
                    volumes: vec![VolumeSnapshot {
                        repair: None,
                        held: OWNER_SNAPSHOT_HELD,
                        crew: None,
                    }],
                    swap: None,
                },
                owner_gate(),
                TankServos::for_count(2),
                CombatDisclosure::owner(link),
                Replicate::to_clients(NetworkTarget::All),
                DisableReplicateHierarchy,
                InterpolationTarget::to_clients(NetworkTarget::All),
                ControlledBy {
                    owner: link,
                    lifetime: default(),
                },
            ))
            .id(),
    );
}

fn spawn_volley_roots(
    armed: Res<VolleyArmed>,
    shooter: Res<ShooterTank>,
    mut roots: ResMut<VolleyRoots>,
    mut commands: Commands,
) {
    if !armed.0 || !roots.0.is_empty() {
        return;
    }
    let Some(shooter) = shooter.0 else { return };
    roots.0.push(shooter);
    for combatant in 2..=VOLLEY_COMBATANTS {
        roots.0.push(
            commands
                .spawn((
                    NetTank,
                    crate::kind::fixture().share(),
                    CombatantId(combatant),
                    Replicate::to_clients(NetworkTarget::All),
                    DisableReplicateHierarchy,
                    InterpolationTarget::to_clients(NetworkTarget::All),
                ))
                .id(),
        );
    }
}

/// The game's damage model: the fire script arms once the client is connected and holding a
/// replica of the shooter tank (see [`fire_script`] — an unmapped shooter is now dropped at the gate).
#[derive(Resource, Default)]
struct FireArmed(bool);

/// Emit one second of every tank's machine guns at their real rate, with one cannon shot amidst it.
/// The scripts use the production `FireShell` seam; no message is manufactured here.
fn fire_sustained_stream(
    armed: Res<SustainedStreamArmed>,
    roots: Res<VolleyRoots>,
    timeline: Res<LocalTimeline>,
    mut stream: ResMut<SustainedStreamShots>,
    mut commands: Commands,
) {
    if !armed.0
        || stream.ticks_emitted >= SUSTAINED_STREAM_TICKS
        || roots.0.len() != VOLLEY_COMBATANTS as usize
    {
        return;
    }
    let stream_tick = stream.ticks_emitted;
    stream.ticks_emitted += 1;
    let guns = VOLLEY_COMBATANTS as usize * VOLLEY_WEAPONS as usize;
    let interval = crate::guns::GunRegistry::fastest_cyclic().secs();
    let rounds = (guns as f32 * crate::sim_tick::SIM_STEP.dt() / interval).ceil() as usize;
    let slots = |stream_tick| (0..rounds).map(move |k| (stream_tick as usize * rounds + k) % guns);
    for slot in slots(stream_tick) {
        let root_index = slot / VOLLEY_WEAPONS as usize;
        let weapon = (slot % VOLLEY_WEAPONS as usize) as u8;
        commands.trigger(scripted_shell(
            crate::spec::FireMechanism::Automatic,
            ShotSource {
                tank: roots.0[root_index],
                weapon: weapon as usize,
                round: MG_ROUND,
            },
            ShotId {
                combatant: CombatantId(root_index as u64 + 1),
                weapon,
                fire_tick: timeline.tick().0,
            },
        ));
    }

    // A slot fires once a tick: the cannon takes the first tick past the middle that leaves its own free.
    if stream.cannon.is_some()
        || stream_tick < SUSTAINED_STREAM_TICKS / 2
        || slots(stream_tick).any(|slot| slot == 0)
    {
        return;
    }
    let cannon = ShotId {
        combatant: SHOOTER_COMBATANT,
        weapon: 0,
        fire_tick: timeline.tick().0,
    };
    stream.cannon = Some(cannon);
    commands.trigger(scripted_shell(
        crate::spec::FireMechanism::Single,
        ShotSource {
            tank: roots.0[0],
            weapon: 0,
            round: CANNON_ROUND,
        },
        cannon,
    ));
}

/// Every authoritative `ShotId` — the shots the client must each see exactly once. Collected after
/// the fire seam has spawned each complete shell.
#[derive(Resource, Default)]
struct ServerShots(Vec<ShotId>);

fn collect_server_shots(stamped: Query<&Shot, Added<Shot>>, mut shots: ResMut<ServerShots>) {
    for shot in &stamped {
        shots.0.push(shot.0);
    }
}

/// Every ricochet the authority sanctioned (and therefore put on the wire as a public flight outcome).
#[derive(Resource, Default)]
struct ServerBounces(Vec<(ShotId, u32)>);

fn collect_server_bounces(
    ricochet: On<crate::ballistics::ShellRicochet>,
    mut bounces: ResMut<ServerBounces>,
) {
    bounces.0.push((ricochet.shot, ricochet.sequence));
}

/// Every distinct damaging shot the authority confirmed. `DamageReport` latches one per shell, so this
/// is the exact event count the shooter-side marker stream must preserve under loss.
#[derive(Resource, Default)]
struct ServerDamages(Vec<ShotId>);

fn collect_server_damage(damage: On<ShellDamage>, mut confirmed: ResMut<ServerDamages>) {
    confirmed.0.push(damage.shot);
}

/// Every cosmetic shell the CLIENT spawned, in order — the exactly-once ledger. Recorded off the
/// `FireShell` trigger `receive_fire_events` raises, which is the client's shell-spawn seam
/// (`on_fire_shell` spawns exactly one shell per trigger, so this counts shells).
#[derive(Resource, Default)]
struct ClientShells(Vec<ShotId>);

fn collect_client_shells(fire: On<FireShell>, mut shells: ResMut<ClientShells>) {
    if let Some(shot) = fire.shot {
        assert_eq!(fire.into_step, moment_of(shot), "a round keeps its moment");
        shells.0.push(shot);
    }
}

/// Every keyed shell's calibre at spawn, on any role: the server's from its scripted round, a
/// client's from the round its fixture weapon lists at the fire event's index.
#[derive(Resource, Default)]
struct ShellCalibers(Vec<(ShotId, f32)>);

fn collect_shell_calibers(fire: On<FireShell>, mut calibers: ResMut<ShellCalibers>) {
    if let Some(shot) = fire.shot {
        calibers.0.push((shot, fire.caliber));
    }
}

/// The game's damage model: replicas have no hidden contact wait. Every cosmetic shell stays
/// drawable until its server path ends; an unexpected hidden root violates that contract.
#[derive(Resource, Default)]
struct ClientHiddenShells(Vec<ShotId>);

fn collect_hidden_shells(
    shells: Query<(&Shot, &Visibility), Added<Shot>>,
    mut holds: ResMut<ClientHiddenShells>,
) {
    for (shot, visibility) in &shells {
        if *visibility == Visibility::Hidden {
            holds.0.push(shot.0);
        }
    }
}

/// Every carried-through bounce the client RENDERED: an `Impact` carrying a deflection is, by
/// construction, a server-sanctioned ricochet played from its immutable path. The count is the
/// carry-through.
#[derive(Resource, Default)]
struct ClientBounces(u32);

fn collect_client_bounces(impact: On<Impact>, mut bounces: ResMut<ClientBounces>) {
    if impact.outcome.deflection().is_some() {
        bounces.0 += 1;
    }
}

/// Test-only receipts from the real trail consumer. Each receipt proves spacing admission followed
/// by a non-empty main-world ribbon mesh; it does not claim render-world extraction or visibility.
#[derive(Resource, Default)]
struct ClientRenderedBounces(Vec<(ShotId, u32, usize, usize)>);

fn collect_client_rendered_bounces(
    mut receipts: MessageReader<crate::vfx::TrailStationMeshEvidence>,
    mut rendered: ResMut<ClientRenderedBounces>,
) {
    for receipt in receipts.read() {
        assert!(
            receipt.vertices > 0 && receipt.indices > 0,
            "post-bounce trail evidence must come from a non-empty main-world ribbon mesh"
        );
        if !rendered
            .0
            .iter()
            .any(|(shot, sequence, _, _)| *shot == receipt.shot && *sequence == receipt.sequence)
        {
            rendered.0.push((
                receipt.shot,
                receipt.sequence,
                receipt.vertices,
                receipt.indices,
            ));
        }
    }
}

/// The shooter-side marker boundary, counted before UI (the headless harness has no camera/text).
#[derive(Resource, Default)]
struct ClientHitConfirms(Vec<DamageReceipt>);

fn collect_client_hit_confirm(
    hit: On<LocalHitConfirmed>,
    mut confirmed: ResMut<ClientHitConfirms>,
) {
    confirmed.0.push(hit.receipt);
}

#[derive(Resource, Default)]
struct PrivateCombatArrivals {
    crew: u32,
    weapon_gate: u32,
}

fn count_private_crew_arrival(_: On<Add<NetCrew>>, mut arrivals: ResMut<PrivateCombatArrivals>) {
    arrivals.crew += 1;
}

fn count_private_weapon_gate_arrival(
    _: On<Add<WeaponGate>>,
    mut arrivals: ResMut<PrivateCombatArrivals>,
) {
    arrivals.weapon_gate += 1;
}

/// The muzzle, and the plate [`RANGE`] metres downrange — shared by both worlds, so the client's
/// cosmetic shell contacts the same geometry the authority's shell resolved on (see the module doc on
/// what this test deliberately does NOT vary).
const MUZZLE: Vec3 = Vec3::new(0.0, 2.0, 0.0);

/// A fixed armor plate that produces the scripted ricochet path.
fn spawn_plate(app: &mut App) {
    // Steel: reference-mm of armor per metre of material (matches `sandbox::spawn_targets` and the
    // ballistics tests) — the plate's cost is then ≈ its thickness in mm.
    const STEEL: f32 = 1000.0;
    // The plate stands in for a tank's armour, which always names its tank (`VolumeOf`): the
    // authority confirms damage only to a pool a tank owns.
    let owner = app.world_mut().spawn_empty().id();
    app.world_mut().spawn((
        // `Position`/`Rotation`, NOT `Transform`: the netcode physics configuration disables
        // avian's `PhysicsTransformPlugin` (`net::physics::physics_plugins`), so a `Transform`
        // alone would never reach the collider.
        Position(Vec3::new(0.0, 2.0, -RANGE)),
        Rotation(Quat::from_rotation_y(75.0_f32.to_radians())),
        RigidBody::Static,
        Collider::cuboid(20.0, 20.0, 0.1),
        CollisionLayers::new([Layer::Armor], LayerMask::ALL),
        BallisticVolume {
            material: crate::ballistics::VolumeMaterial::fixture(STEEL),
            substance: "RHA".to_string(),
        },
        VolumeOf(owner),
        // High enough that all scripted ricochet shocks lower HP without saturating. This makes every
        // shot generate one real authority-side `ShellDamage` while preserving the same bounce geometry.
        ComponentHealth::full(100_000),
    ));
}

// ---------------------------------------------------------------------------------------------
// The two apps.
// ---------------------------------------------------------------------------------------------

fn build_server(port: u16) -> App {
    let mut app = base_app();
    app.add_plugins(ServerPlugins {
        tick_duration: crate::sim_tick::SIM_STEP.timestep,
    });
    super::protocol::plugin(&mut app);
    app.world_mut().spawn((
        super::tick_stamp::TickStamp::new(0.0, 0.0).unwrap(),
        Replicate::to_clients(NetworkTarget::All),
    ));

    super::disclosure::install_server(&mut app);
    // The authority's composition: the SIM half alone, exactly as `net::server::run` composes it.
    app.add_plugins(crate::ballistics::sim_plugin);
    spawn_plate(&mut app);

    super::shot_transport::install_server(&mut app);
    app.add_observer(attach_replication_sender);

    app.init_resource::<ShooterTank>();
    app.init_resource::<VolleyRoots>();
    app.init_resource::<VolleyArmed>();
    app.init_resource::<SustainedStreamArmed>();
    app.init_resource::<SustainedStreamShots>();
    app.add_systems(Update, spawn_owned_shooter);
    app.add_systems(Update, spawn_volley_roots.after(spawn_owned_shooter));
    app.init_resource::<FireArmed>();
    app.init_resource::<ServerShots>();
    app.init_resource::<ShellCalibers>();
    app.add_observer(collect_shell_calibers);
    app.init_resource::<ServerBounces>();
    app.init_resource::<ServerDamages>();
    app.add_observer(collect_server_bounces);
    app.add_observer(collect_server_damage);
    app.add_systems(FixedUpdate, (fire_script, fire_sustained_stream));
    // FixedLast observes this tick's complete `Shot` spawns.
    app.add_systems(FixedLast, collect_server_shots);

    let server = app
        .world_mut()
        .spawn((
            NetcodeServer::new(ServerNetcodeConfig {
                protocol_id: protocol_id(),
                private_key: [0; 32],
                ..default()
            }),
            LocalAddr(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port)),
            ServerUdpIo,
        ))
        .id();
    app.world_mut().commands().trigger(Start { entity: server });
    app
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HarnessClient {
    Shooter,
    Observer,
    /// A public-only receiver. It deliberately has neither the shooter's input slot nor the
    /// observer's delayed/trail instrumentation.
    FanoutReceiver,
}

fn build_client(port: u16, client_id: u64, seed: u64, role: HarnessClient) -> App {
    let mut app = base_app();
    app.add_plugins(ClientPlugins {
        tick_duration: crate::sim_tick::SIM_STEP.timestep,
    });
    app.insert_resource(crate::battle_mode::Lineup::of(crate::kind::fixture()));
    super::protocol::plugin(&mut app);
    super::view_clock::install(&mut app);
    // A CLIENT's composition: both halves. The view half is what dresses a shell with `ShellVisual`,
    // which is the signature the trail harness below attaches its ribbon on.
    app.add_plugins((
        crate::ballistics::sim_plugin,
        crate::ballistics::view_plugin,
    ));
    if role == HarnessClient::Observer {
        crate::vfx::mount_trail_loss_harness(&mut app);
    }
    // The observer holds the same fixture plate. Replica paths remain authority-owned even when
    // local armour geometry is available.
    spawn_plate(&mut app);

    // The game's damage model: replicas replay public paths and never reduce local HP pools.
    app.insert_resource(ClientReplica);

    app.insert_resource(crate::kind::shipped().share());
    install_fire_ingress(&mut app);
    app.add_observer(arm_fixture_weapons);

    app.init_resource::<ClientShells>();
    app.init_resource::<ShellCalibers>();
    app.add_observer(collect_shell_calibers);
    app.init_resource::<ClientBounces>();
    app.init_resource::<ClientRenderedBounces>();
    app.init_resource::<ClientHiddenShells>();
    app.init_resource::<ClientHitConfirms>();
    app.init_resource::<PrivateCombatArrivals>();
    app.add_observer(collect_client_shells);
    app.add_observer(collect_client_bounces);
    app.add_observer(collect_client_hit_confirm);
    app.add_observer(count_private_crew_arrival);
    app.add_observer(count_private_weapon_gate_arrival);
    app.add_systems(FixedFirst, collect_hidden_shells);
    if role == HarnessClient::Observer {
        app.add_systems(
            PostUpdate,
            collect_client_rendered_bounces.after(crate::vfx::TrailHarnessSet),
        );
    }

    // THE CONDITIONING SEAM (see the module doc): seeded, content-blind packet loss on the inbound
    // link, dropped exactly where lightyear's own conditioner would drop it.
    app.insert_resource(SeededLoss {
        state: seed,
        loss: LOSS,
        dropped: 0,
        passed: 0,
    });
    app.init_resource::<RawInboundPayloads>();
    if role == HarnessClient::Observer {
        app.init_resource::<ObserverPayloadDelay>().add_systems(
            PreUpdate,
            delay_observer_packets
                .in_set(LinkSystems::Receive)
                .after(LinkReceiveSystems::ApplyConditioner),
        );
        app.add_systems(
            PreUpdate,
            count_raw_inbound_payloads
                .in_set(LinkSystems::Receive)
                .after(delay_observer_packets)
                .before(drop_packets),
        );
    } else {
        app.add_systems(
            PreUpdate,
            count_raw_inbound_payloads
                .in_set(LinkSystems::Receive)
                .after(LinkReceiveSystems::ApplyConditioner)
                .before(drop_packets),
        );
    }
    app.add_systems(
        PreUpdate,
        drop_packets
            .in_set(LinkSystems::Receive)
            .after(count_raw_inbound_payloads),
    );

    let server_addr = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port);
    let client = app
        .world_mut()
        .spawn((
            Client,
            Link::default(),
            LocalAddr(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0)),
            PeerAddr(server_addr),
            // As on the shipping client: lightyear's client replication filters on it.
            ReplicationReceiver,
            NetcodeClient::new(
                Authentication::Manual {
                    server_addr,
                    client_id,
                    private_key: [0; 32],
                    protocol_id: protocol_id(),
                },
                NetcodeConfig::default(),
            )
            .expect("manual dev token should always build"),
            UdpIo::default(),
        ))
        .id();
    app.world_mut()
        .commands()
        .trigger(Connect { entity: client });
    app
}

/// One update of each app, plus a breath for the loopback datagrams to land in the peer's socket
/// buffer before its next read (they are sent synchronously inside `update()`; the sleep only covers
/// the kernel's hand-off).
fn step(server: &mut App, shooter: &mut App, observer: &mut App) {
    server.update();
    std::thread::sleep(Duration::from_micros(300));
    shooter.update();
    std::thread::sleep(Duration::from_micros(300));
    observer.update();
    std::thread::sleep(Duration::from_micros(300));
}

/// Advance one server and many real client apps with two bounded kernel hand-offs. It does NOT
/// sleep per client: the hand-off cost stays independent of the client count.
fn step_many(server: &mut App, clients: &mut [App]) {
    server.update();
    std::thread::sleep(Duration::from_micros(500));
    for client in clients {
        client.update();
    }
    std::thread::sleep(Duration::from_micros(500));
}

/// Start the deterministic observer delay only once handshakes and ownership replication settle.
fn arm_observer_catch_up_delay(observer: &mut App) {
    observer
        .world_mut()
        .resource_mut::<ObserverPayloadDelay>()
        .armed = true;
}

fn client_connected(client: &mut App) -> bool {
    client
        .world_mut()
        .query_filtered::<(), (With<Client>, With<Connected>)>()
        .iter(client.world())
        .next()
        .is_some()
}

fn client_root_count(client: &mut App) -> usize {
    client
        .world_mut()
        .query_filtered::<(), With<NetTank>>()
        .iter(client.world())
        .count()
}

/// The machine-gun stream has run its second and `client` has drawn as many rounds as were fired.
fn stream_drawn(server: &App, client: &App) -> bool {
    server
        .world()
        .resource::<SustainedStreamShots>()
        .ticks_emitted
        == SUSTAINED_STREAM_TICKS
        && client.world().resource::<ClientShells>().0.len()
            >= server.world().resource::<ServerShots>().0.len()
}

/// Every round the authority has fired is drawn exactly once on `client`, and no other is.
fn assert_each_round_drawn_once(role: &str, server: &App, client: &App) {
    let fired = &server.world().resource::<ServerShots>().0;
    let mut drawn = std::collections::HashMap::<ShotId, usize>::new();
    for shot in &client.world().resource::<ClientShells>().0 {
        *drawn.entry(*shot).or_default() += 1;
    }
    let never: Vec<_> = (fired.iter())
        .filter(|shot| !drawn.contains_key(*shot))
        .collect();
    let twice: Vec<_> = drawn.iter().filter(|(_, times)| **times > 1).collect();
    let loss = client.world().resource::<SeededLoss>();
    assert!(
        never.is_empty() && twice.is_empty() && drawn.len() == fired.len(),
        "the {role} drew {} rounds of the {} fired, with {} payloads dropped and {} let through: \
         never drawn {never:?}, drawn more than once {twice:?}",
        drawn.len(),
        fired.len(),
        loss.dropped,
        loss.passed,
    );
}

/// Every scripted shot has resolved on the authority and each ledger holds at least its count: a
/// shell per shot on both clients, every sanctioned ricochet carried and rendered on the observer,
/// a hit confirm per damaging shot on the shooter. The exact counts are asserted after settlement.
fn mixed_ledgers_filled(server: &App, shooter: &App, observer: &App) -> bool {
    let fired = server.world().resource::<ServerShots>().0.len();
    let bounced = server.world().resource::<ServerBounces>().0.len();
    let damaged = server.world().resource::<ServerDamages>().0.len();
    fired == SHOTS as usize
        && damaged == fired
        && observer.world().resource::<ClientShells>().0.len() >= fired
        && shooter.world().resource::<ClientShells>().0.len() >= fired
        && observer.world().resource::<ClientBounces>().0 as usize >= bounced
        && observer.world().resource::<ClientRenderedBounces>().0.len() >= bounced
        && shooter.world().resource::<ClientHitConfirms>().0.len() >= damaged
}

/// **THE TRIPWIRE.** Over a real Lightyear link with configured seeded loss, each client draws every
/// round the authority fired exactly once, and no other: a main gun's and a machine gun's, first
/// alone, then through a second of thirty tanks' machine guns at their real rate. Every sanctioned
/// ricochet carries through, and each damaging shot confirms once, to its owner alone. Players rely
/// on it for what they see fired at them. Mutant: a round of either mechanism on a channel that
/// never sends again.
#[expect(
    clippy::too_many_lines,
    reason = "one real-UDP scenario whose phases (scripted shots under seeded loss, a machine-gun \
              stream around one cannon shot, the owner-private receipt) each assert on the live link \
              the previous phase built, so splitting them would rebuild that link per phase"
)]
#[test]
fn every_shot_spawns_exactly_one_shell_under_ten_percent_loss() {
    let _udp = lock_real_udp_test();
    let port = free_port();
    let mut server = build_server(port);
    let mut shooter = build_client(
        port,
        SHOOTER_CLIENT_ID,
        SHOOTER_SEED,
        HarnessClient::Shooter,
    );
    let mut observer = build_client(
        port,
        OBSERVER_CLIENT_ID,
        OBSERVER_SEED,
        HarnessClient::Observer,
    );
    finish(&mut server);
    finish(&mut shooter);
    finish(&mut observer);

    // Connect. The handshake is a few round trips; each `step` is one update of each app, so this is
    // generous by an order of magnitude (and the loss injector is already live, so a dropped
    // handshake packet must be retried — which is itself worth exercising).
    let mut connected = false;
    for _ in 0..900 {
        step(&mut server, &mut shooter, &mut observer);
        let shooter_connected = shooter
            .world_mut()
            .query_filtered::<(), (With<Client>, With<Connected>)>()
            .iter(shooter.world())
            .next()
            .is_some();
        let observer_connected = observer
            .world_mut()
            .query_filtered::<(), (With<Client>, With<Connected>)>()
            .iter(observer.world())
            .next()
            .is_some();
        if shooter_connected && observer_connected {
            connected = true;
            break;
        }
    }
    assert!(
        connected,
        "the client never connected over loopback UDP — the harness is broken, not the netcode"
    );

    // The shooter owns its replica; the observer has only the public interpolated replica.
    let mut ownership_ready = false;
    for _ in 0..600 {
        step(&mut server, &mut shooter, &mut observer);
        let shooter_slot = shooter
            .world_mut()
            .query_filtered::<(), (With<NetTank>, With<Controlled>)>()
            .iter(shooter.world())
            .next()
            .is_some();
        let observer_replica = observer
            .world_mut()
            .query_filtered::<(), (With<NetTank>, Without<lightyear::prelude::Controlled>)>()
            .iter(observer.world())
            .next()
            .is_some();
        if shooter_slot && observer_replica {
            ownership_ready = true;
            break;
        }
    }
    assert!(
        ownership_ready,
        "the server did not produce an owned shooter slot plus an unowned observer replica"
    );
    let shooter_idle_start = raw_inbound_sample(&shooter);
    let observer_idle_start = raw_inbound_sample(&observer);
    for _ in 0..MEASUREMENT_WINDOW_STEPS {
        step(&mut server, &mut shooter, &mut observer);
    }
    let shooter_idle = raw_inbound_sample(&shooter).delta_since(shooter_idle_start);
    let observer_idle = raw_inbound_sample(&observer).delta_since(observer_idle_start);

    let shooter_active_start = raw_inbound_sample(&shooter);
    let observer_active_start = raw_inbound_sample(&observer);
    // Arm the outcome-delay seam immediately before the script. Delaying it through the idle
    // baseline changes Lightyear's synchronization steady state and makes the catch-up assertion
    // measure clock convergence rather than the shot path.
    arm_observer_catch_up_delay(&mut observer);
    server.world_mut().resource_mut::<FireArmed>().0 = true;
    for _ in 0..MEASUREMENT_WINDOW_STEPS {
        step(&mut server, &mut shooter, &mut observer);
    }
    let shooter_active = raw_inbound_sample(&shooter).delta_since(shooter_active_start);
    let observer_active = raw_inbound_sample(&observer).delta_since(observer_active_start);

    // Continue unmeasured until every ledger has its count, then through the settlement window so a
    // late duplicate still lands before the exact counts below. This traffic is deliberately
    // excluded from the bounded Link-level estimate above.
    for _ in 0..1_200 {
        step(&mut server, &mut shooter, &mut observer);
        if mixed_ledgers_filled(&server, &shooter, &observer) {
            break;
        }
    }
    for _ in 0..SETTLEMENT_STEPS {
        step(&mut server, &mut shooter, &mut observer);
    }

    let fired = server.world().resource::<ServerShots>().0.clone();
    let bounced = server.world().resource::<ServerBounces>().0.clone();
    let observer_spawned = observer.world().resource::<ClientShells>().0.clone();
    let observer_carried = observer.world().resource::<ClientBounces>().0;
    let observer_rendered = observer
        .world()
        .resource::<ClientRenderedBounces>()
        .0
        .clone();
    let observer_catch_up_holds = observer.world().resource::<ClientHiddenShells>().0.clone();
    let damaged = server.world().resource::<ServerDamages>().0.clone();
    let shooter_hit_confirms = shooter.world().resource::<ClientHitConfirms>().0.clone();
    let observer_hit_confirms = observer.world().resource::<ClientHitConfirms>().0.clone();
    let shooter_has_exact_private_combat = shooter
        .world_mut()
        .query_filtered::<(&NetCrew, &WeaponGate), (
            With<NetTank>,
            With<NetCrew>,
            With<WeaponGate>,
        )>()
        .iter(shooter.world())
        .any(|(crew, gate)| {
            crew.volumes
                == [VolumeSnapshot {
                    repair: None,
                    held: OWNER_SNAPSHOT_HELD,
                    crew: None,
                }]
                && crew.swap.is_none()
                && *gate == owner_gate()
        });
    let observer_has_public_tank = observer
        .world_mut()
        .query_filtered::<(), (With<NetTank>, With<CombatantId>)>()
        .iter(observer.world())
        .next()
        .is_some();
    let observer_has_private_combat = observer
        .world_mut()
        .query_filtered::<(), (With<NetTank>, Or<(With<NetCrew>, With<WeaponGate>)>)>()
        .iter(observer.world())
        .next()
        .is_some();
    let shooter_loss = shooter.world().resource::<SeededLoss>();
    let observer_loss = observer.world().resource::<SeededLoss>();
    let (shooter_dropped, shooter_passed) = (shooter_loss.dropped, shooter_loss.passed);
    let (observer_dropped, observer_passed) = (observer_loss.dropped, observer_loss.passed);
    let shooter_raw = raw_inbound_sample(&shooter);
    let observer_raw = raw_inbound_sample(&observer);
    let shooter_noisy_estimate = shooter_active.noisy_estimate_after_baseline(shooter_idle);
    let observer_noisy_estimate = observer_active.noisy_estimate_after_baseline(observer_idle);

    // The conditioning actually bit. If an upstream reorder ever moves `LinkSystems::Receive`, this
    // fails loudly rather than passing a no-loss run as a loss run.
    assert!(
        shooter_dropped >= 10 && observer_dropped >= 10,
        "the independent loss injectors did not both bite: shooter {shooter_dropped}/{}; observer \
         {observer_dropped}/{}",
        shooter_dropped + shooter_passed,
        observer_dropped + observer_passed,
    );

    assert_eq!(
        fired.len(),
        SHOTS as usize,
        "the server's fire script did not fire {SHOTS} shots (fired {}) — the harness is broken",
        fired.len()
    );
    // The shooter draws its own rounds from the same announcements as the observer.
    assert_each_round_drawn_once("observer", &server, &observer);
    assert_each_round_drawn_once("shooter", &server, &shooter);

    // The game's damage model: every public ricochet plays on the observer's path and produces
    // its deflecting `Impact`, including under transport loss.
    assert!(
        !bounced.is_empty(),
        "the authority resolved no ricochet at all — the plate geometry no longer produces one, so \
         the carry-through half of this test is vacuous"
    );
    assert_eq!(
        observer_carried as usize,
        bounced.len(),
        "the observer carried through {observer_carried} of the {} ricochets the authority sanctioned at \
         {:.0}% loss ({observer_dropped} payloads dropped) — a keyframe was lost and its shell dissolved \
         (or its public path was never played)",
        bounced.len(),
        LOSS * 100.0,
    );
    let missing_rendered_bounces: Vec<_> = bounced
        .iter()
        .filter(|(shot, sequence)| {
            !observer_rendered
                .iter()
                .any(|(seen, seen_sequence, _, _)| seen == shot && seen_sequence == sequence)
        })
        .map(|(shot, sequence)| (*shot, *sequence))
        .collect();
    assert!(
        missing_rendered_bounces.is_empty(),
        "{} of {} sanctioned ricochets raised an Impact but produced no spacing-filtered post-bounce \
         trail station/ribbon receipt: {missing_rendered_bounces:?}",
        missing_rendered_bounces.len(),
        bounced.len(),
    );

    // The game's damage model: a steady receive delay moves the cursor; facts still release
    // at their fire ticks. Aging on arrival can skip the fixture plate into a hidden cosmetic.
    // Loss repair may still deliver a fact after its cursor crossing.
    let observed_catch_up_holds: Vec<_> = observer_catch_up_holds
        .iter()
        .copied()
        .filter(|held| observer_spawned.contains(held))
        .collect();
    assert!(
        observed_catch_up_holds.is_empty(),
        "hidden keyed armor hold(s) under a steady delay — a presentation site is aging shells \
         on the arrival clock again: {observed_catch_up_holds:?}"
    );

    // DISCRETE DAMAGE CONFIRMATION: every authority-side damaging shot produces exactly one marker
    // boundary on its shooter through its owner-private reliable channel.
    // This cannot be inferred from `NetCrew`: latest-state snapshots preserve HP but coalesce event count.
    assert_eq!(
        damaged.len(),
        fired.len(),
        "the authority confirmed damage for {} of {} scripted shots — the health-bearing plate or \
         ShellDamage latch is not exercising the intended path",
        damaged.len(),
        fired.len(),
    );
    let mut missing_hit_confirms = Vec::new();
    let mut duplicate_hit_confirms = Vec::new();
    for shot in &damaged {
        let n = shooter_hit_confirms
            .iter()
            .filter(|seen| **seen == DamageReceipt::from(*shot))
            .count();
        match n {
            1 => {}
            0 => missing_hit_confirms.push(DamageReceipt::from(*shot)),
            _ => duplicate_hit_confirms.push((DamageReceipt::from(*shot), n)),
        }
    }
    assert!(
        missing_hit_confirms.is_empty(),
        "{} of {} authoritative damaging shots produced NO shooter-side hit confirm at {:.0}% loss: \
         {missing_hit_confirms:?}",
        missing_hit_confirms.len(),
        damaged.len(),
        LOSS * 100.0,
    );
    assert!(
        duplicate_hit_confirms.is_empty(),
        "duplicate reliable DamageConfirm delivery produced duplicate markers: {duplicate_hit_confirms:?}"
    );
    assert_eq!(
        shooter_hit_confirms.len(),
        damaged.len(),
        "the client emitted {} marker boundaries for {} damaging shots",
        shooter_hit_confirms.len(),
        damaged.len(),
    );
    assert!(
        observer_hit_confirms.is_empty(),
        "the unowned observer received {} owner-private damage marker(s)",
        observer_hit_confirms.len(),
    );
    assert!(
        shooter_has_exact_private_combat,
        "the owning shooter did not receive the expected private NetCrew/WeaponGate snapshot"
    );
    assert!(
        observer_has_public_tank && !observer_has_private_combat,
        "combat disclosure leaked NetCrew/WeaponGate to the observer or hid its public tank"
    );

    println!(
        "MEASURED mixed-shot E2E: {} shots, {} ricochets, {} damage confirms; DERIVED over equal \
         {MEASUREMENT_WINDOW_STEPS}-step Link windows: shooter idle {}/{} active {}/{} estimate \
         {:+}/{:+}; observer idle {}/{} active {}/{} estimate {:+}/{:+}. The estimate is active minus \
         idle opaque Link payload traffic, not shot bytes. Lifetime raw shooter {} packets/{} bytes, observer \
         {} packets/{} bytes; impairment shooter {shooter_dropped} dropped/{shooter_passed} passed, observer \
         {observer_dropped} dropped/{observer_passed} passed — observer shells/trails and shooter-only markers",
        fired.len(),
        bounced.len(),
        damaged.len(),
        shooter_idle.packets,
        shooter_idle.bytes,
        shooter_active.packets,
        shooter_active.bytes,
        shooter_noisy_estimate.0,
        shooter_noisy_estimate.1,
        observer_idle.packets,
        observer_idle.bytes,
        observer_active.packets,
        observer_active.bytes,
        observer_noisy_estimate.0,
        observer_noisy_estimate.1,
        shooter_raw.packets,
        shooter_raw.bytes,
        observer_raw.packets,
        observer_raw.bytes,
    );

    let receipts = |client: &App, shot: ShotId| {
        client
            .world()
            .resource::<ClientHitConfirms>()
            .0
            .iter()
            .filter(|receipt| **receipt == DamageReceipt::from(shot))
            .count()
    };
    server.world_mut().resource_mut::<VolleyArmed>().0 = true;
    let mut roots_ready = false;
    for _ in 0..1_200 {
        step(&mut server, &mut shooter, &mut observer);
        if client_root_count(&mut observer) == VOLLEY_COMBATANTS as usize {
            roots_ready = true;
            break;
        }
    }
    assert!(
        roots_ready,
        "the observer did not receive all {VOLLEY_COMBATANTS} public roots before the stream"
    );
    server.world_mut().resource_mut::<SustainedStreamArmed>().0 = true;
    for _ in 0..1_800 {
        step(&mut server, &mut shooter, &mut observer);
        if stream_drawn(&server, &observer) && stream_drawn(&server, &shooter) {
            break;
        }
    }
    for _ in 0..SETTLEMENT_STEPS {
        step(&mut server, &mut shooter, &mut observer);
    }
    assert_each_round_drawn_once("observer", &server, &observer);
    assert_each_round_drawn_once("shooter", &server, &shooter);
    let cannon = server.world().resource::<SustainedStreamShots>().cannon;
    assert_eq!(
        receipts(
            &shooter,
            cannon.expect("the stream fires its cannon before it ends")
        ),
        1,
        "the cannon's owner-private DamageConfirm must present exactly once on its owner"
    );

    // ROUND BINDING over the real wire: every shell a client presented flies the round the
    // authority fired. The stream fires the MG fixture round and the scripts the cannon round, so a
    // fire event that lost its round index binds the wrong calibre here.
    let fired_calibers: std::collections::HashMap<ShotId, f32> = server
        .world()
        .resource::<ShellCalibers>()
        .0
        .iter()
        .copied()
        .collect();
    for (role, client) in [("observer", &observer), ("shooter", &shooter)] {
        let presented = &client.world().resource::<ShellCalibers>().0;
        for round in [CANNON_ROUND, MG_ROUND] {
            let caliber = FIXTURE_ROUNDS[usize::from(round)].1.caliber;
            assert!(
                presented.iter().any(|&(_, presented)| presented == caliber),
                "the {role} presented no shell of fixture round {round}"
            );
        }
        for &(shot, caliber) in presented {
            assert_eq!(
                fired_calibers.get(&shot),
                Some(&caliber),
                "the {role} bound a round for {shot:?} the authority did not fire"
            );
        }
    }
}

/// All that the server sends for 200 ms inside thirty tanks' bursts is lost: every round of them is
/// still drawn once, and every bounce of their paths still played. A player relies on it to read a
/// burst's direction through a bad moment on their line. Mutant: an unreliable channel, or copies
/// that leave within the gap.
#[test]
fn a_total_loss_of_200_ms_inside_a_burst_leaves_no_hole() {
    const GAP_STEPS: u32 = crate::sim_tick::ticks(Duration::from_millis(200));
    let _udp = lock_real_udp_test();
    let port = free_port();
    let mut server = build_server(port);
    let mut client = build_client(
        port,
        SHOOTER_CLIENT_ID,
        SHOOTER_SEED,
        HarnessClient::Shooter,
    );
    let lose = |client: &mut App, share| {
        client.world_mut().resource_mut::<SeededLoss>().loss = share;
    };
    lose(&mut client, 0.0);
    finish(&mut server);
    finish(&mut client);
    server.world_mut().resource_mut::<VolleyArmed>().0 = true;
    for _ in 0..1_200 {
        step_many(&mut server, std::slice::from_mut(&mut client));
        if client_root_count(&mut client) == VOLLEY_COMBATANTS as usize {
            break;
        }
    }
    assert_eq!(client_root_count(&mut client), VOLLEY_COMBATANTS as usize);

    server.world_mut().resource_mut::<SustainedStreamArmed>().0 = true;
    let mut fire_for = |client: &mut App, ticks: u32| {
        for _ in 0..ticks {
            step_many(&mut server, std::slice::from_mut(client));
        }
    };
    fire_for(&mut client, SUSTAINED_STREAM_TICKS / 2);
    lose(&mut client, 1.0);
    fire_for(&mut client, GAP_STEPS);
    lose(&mut client, 0.0);
    for _ in 0..1_200 {
        step_many(&mut server, std::slice::from_mut(&mut client));
        if stream_drawn(&server, &client) {
            break;
        }
    }
    for _ in 0..SETTLEMENT_STEPS {
        step_many(&mut server, std::slice::from_mut(&mut client));
    }
    assert!(
        client.world().resource::<SeededLoss>().dropped >= GAP_STEPS,
        "the gap swallowed at least a payload a step"
    );
    assert_each_round_drawn_once("client", &server, &client);
    assert_eq!(
        client.world().resource::<ClientBounces>().0 as usize,
        server.world().resource::<ServerBounces>().0.len(),
        "every bounce the authority resolved is played on its round's path"
    );
}

/// The game's damage model: a client that joins after a tank is out of action receives the whole
/// record of its end, and never the root's owner-private crew or weapon-gate snapshots. Fixture record.
#[test]
fn a_late_observer_receives_the_record_of_the_end_without_private_combat() {
    let _udp = lock_real_udp_test();
    let port = free_port();
    let mut server = build_server(port);
    let mut shooter = build_client(
        port,
        SHOOTER_CLIENT_ID,
        SHOOTER_SEED,
        HarnessClient::Shooter,
    );
    shooter.world_mut().resource_mut::<SeededLoss>().loss = 0.0;
    finish(&mut server);
    finish(&mut shooter);

    for _ in 0..1_200 {
        step_many(&mut server, std::slice::from_mut(&mut shooter));
        if client_connected(&mut shooter) && server.world().resource::<ShooterTank>().0.is_some() {
            break;
        }
    }
    let tank = (server.world().resource::<ShooterTank>().0).expect("the shooter has its tank");
    let record = TankKnockedOut {
        reason: KnockoutReason::Cookoff {
            shells_burst: std::num::NonZeroU16::new(2).unwrap(),
        },
        shells_left: 7,
    };
    server.world_mut().entity_mut(tank).insert(record);

    let mut observer = build_client(
        port,
        OBSERVER_CLIENT_ID,
        OBSERVER_SEED,
        HarnessClient::FanoutReceiver,
    );
    observer.world_mut().resource_mut::<SeededLoss>().loss = 0.0;
    finish(&mut observer);
    let mut clients = vec![shooter, observer];

    let mut received = Vec::new();
    for _ in 0..1_200 {
        step_many(&mut server, &mut clients);
        let observer = clients[1].world_mut();
        let mut tanks = observer.query_filtered::<&TankKnockedOut, With<NetTank>>();
        received = tanks.iter(observer).copied().collect();
        if client_connected(&mut clients[1]) && !received.is_empty() {
            break;
        }
    }
    assert_eq!(received, [record]);
    let leaked = clients[1]
        .world_mut()
        .query_filtered::<(), (With<NetTank>, Or<(With<NetCrew>, With<WeaponGate>)>)>()
        .iter(clients[1].world())
        .next()
        .is_some();
    let arrivals = clients[1].world().resource::<PrivateCombatArrivals>();
    println!(
        "MEASURED late-join disclosure: crew_arrivals={}, weapon_gate_arrivals={}",
        arrivals.crew, arrivals.weapon_gate,
    );
    assert!(
        !leaked && arrivals.crew == 0 && arrivals.weapon_gate == 0,
        "the late observer received owner-private combat state: present={leaked}, crew arrivals={}, weapon-gate arrivals={}",
        arrivals.crew,
        arrivals.weapon_gate,
    );
}
