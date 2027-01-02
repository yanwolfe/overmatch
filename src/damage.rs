//! Consequences in the game's damage model: module condition and emptied HP pools. A crew member
//! whose HP pool is emptied is knocked out (latched as `Dead`); a stowed shell whose pool is
//! emptied is lost, and may burst, a cook-off; a module whose pool is emptied is out of action and
//! stops supplying the capabilities that need it; and a tank carries the record of its end.
//! Ballistics owns *how* a dose is deposited; this module owns what an emptied pool means.
//!
//! A tank is knocked out when fewer than two crew members remain in action. Capability
//! effectiveness is per-capability: a capability scores in [0, 1] from its requirement groups
//! against the live world — crew still in action and modules whose pools are not empty supply
//! quality, combined `min` across groups. The
//! requirements are per-tank RON data. [`TankKnockedOut`] is the *record* of a tank's end — it never
//! gates sim capability. A cookoff empties every crew HP pool of its tank at once and launches
//! the turret; that hook triggers off `CookedOff` directly.

use std::num::NonZeroU16;

use avian3d::prelude::{
    AngularVelocity, CenterOfMass, LinearVelocity, Position, RigidBodyColliders, Rotation,
};
use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(crate) mod repair;

use crate::ShotId;
use crate::ballistics::ComponentHealth;
use crate::command::{ConsumeCommandEdges, CrewSwap, TankCommand};
use crate::random::Draws;
use crate::state::GameplaySet;
use crate::tank::{
    Controlled, HullBody, Rig, ServoCommand, ServoIndex, ServoSpec, Tank, Turret, TurretBody,
    WeaponGate, explicit_mass,
};

/// Semantic ownership: a ballistic volume belongs to a tank for gameplay aggregation. This is
/// separate from `ChildOf`, which remains the model/transform hierarchy.
#[derive(Component, Debug)]
#[relationship(relationship_target = TankVolumes)]
pub struct VolumeOf(pub Entity);

impl VolumeOf {
    pub fn tank(&self) -> Entity {
        self.0
    }
}

/// Reverse collection for [`VolumeOf`]. Bevy keeps this synchronized; read it, don't mutate it.
#[derive(Component, Debug)]
#[relationship_target(relationship = VolumeOf)]
pub struct TankVolumes(Vec<Entity>);

/// Why a [`TankVolumes`] entry always resolves in a query whose terms are all optional: the
/// relationship's despawn hook removes a volume from its tank's list as the volume goes, so every
/// listed entity is live.
const LIVE_VOLUME: &str = "a TankVolumes entry is a live entity: the VolumeOf relationship drops it \
                           on despawn";

/// Resolve a spatial-query hit to the nearest ancestor carrying `T`. Colliders (armor trimeshes,
/// collision proxies) are spawned as bare children of their named node, so a raycast hit lands on
/// the mesh-primitive entity while the semantic components (`BallisticVolume`, [`VolumeOf`]) live
/// on an ancestor. This is the ONE hierarchy-resolution rule, shared by the shell march, the spall
/// fragments, and the aim rays — one walk, so a change to the spawned shape cannot make the aim
/// dots silently disagree with the shells they predict. `None` (no such ancestor) ⇒ terrain.
pub fn hit_ancestor<'a, T: Component>(
    hit: Entity,
    components: &'a Query<&T>,
    parents: &Query<&ChildOf>,
) -> Option<(Entity, &'a T)> {
    let mut probe = hit;
    loop {
        if let Ok(found) = components.get(probe) {
            return Some((probe, found));
        }
        probe = parents.get(probe).ok()?.parent();
    }
}

impl TankVolumes {
    pub fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        self.0.iter().copied()
    }
}

/// A crew volume's station identity — which seat this volume is ("Commander", "Gunner", …). Used
/// for diagnostic readouts and backfill ("who is where"). Task requirements name the station
/// through [`Part`]; [`ControlStaffing`] names it directly. `Ord` is by
/// declaration order (Commander < … < BowGunner) — the deterministic seat order the crew bar uses.
#[derive(
    Component,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    Reflect,
)]
pub enum CrewStation {
    Commander,
    Gunner,
    Loader,
    Driver,
    BowGunner,
}

impl CrewStation {
    pub fn label(self) -> &'static str {
        match self {
            CrewStation::Commander => "Commander",
            CrewStation::Gunner => "Gunner",
            CrewStation::Loader => "Loader",
            CrewStation::Driver => "Driver",
            CrewStation::BowGunner => "Bow gunner",
        }
    }
}

/// The occupant currently manning a station-volume (topology B, design §7b). Its HP/[`Dead`] *are*
/// the volume's — body and seat share the entity — but `home` is the occupant's native station
/// (specialty), which after a backfill swap may differ from the seat's [`CrewStation`]. A swap
/// exchanges occupant state (HP, `Dead`, `home`) between two seats, so the *living* hitbox moves with
/// the person. `competence(home, seat)` then degrades whatever foreign seat the occupant serves.
#[derive(Component, Clone, Copy, Debug)]
pub struct Crewman {
    pub home: CrewStation,
}

/// The game's damage model: native competence is full; foreign competence is the shared
/// stand-in until authored training supplies the crew/station relation (design §7b, §9).
pub fn competence(home: CrewStation, seat: CrewStation) -> f32 {
    if home == seat {
        1.0
    } else {
        crew_data().foreign_competence.0
    }
}

/// The game's damage model: crew work facts shared by every tank (`assets/damage/crew.ron`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CrewData {
    /// Work-rate share of a crew member at a station not their own.
    foreign_competence: crate::provenance::Sourced<f32>,
    /// Seconds a backfill swap takes.
    swap_secs: crate::provenance::Sourced<f32>,
}

fn crew_data() -> &'static CrewData {
    static DATA: std::sync::LazyLock<CrewData> = std::sync::LazyLock::new(|| {
        let data: CrewData = crate::provenance::from_shipped_str(
            "assets/damage/crew.ron",
            include_str!("../assets/damage/crew.ron"),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            data.foreign_competence.0 > 0.0 && data.foreign_competence.0 <= 1.0,
            "assets/damage/crew.ron: foreign_competence must be finite and in (0, 1]; author a positive work-rate share"
        );
        assert!(
            data.swap_secs.0.is_finite() && data.swap_secs.0 > 0.0,
            "assets/damage/crew.ron: swap_secs must be finite and positive; author the seconds a swap takes"
        );
        data
    });
    &DATA
}

/// The game's damage model: what becomes of a stowed shell whose HP pool is emptied
/// (`assets/damage/cookoff.ron`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CookoffData {
    /// That it bursts, a share of 1; it is lost either way.
    burst_chance: crate::provenance::Sourced<f32>,
    /// The increment the release adds to the detached turret's carried hull motion, in the
    /// assembly's own frame at detachment, along its up and forward axes (m/s).
    launch_velocity: crate::provenance::Sourced<(f32, f32)>,
    /// About its right and up axes (rad/s).
    launch_spin: crate::provenance::Sourced<(f32, f32)>,
}

fn cookoff_data() -> &'static CookoffData {
    static DATA: std::sync::LazyLock<CookoffData> = std::sync::LazyLock::new(|| {
        let data: CookoffData = crate::provenance::from_shipped_str(
            "assets/damage/cookoff.ron",
            include_str!("../assets/damage/cookoff.ron"),
        )
        .unwrap_or_else(|err| panic!("{err}"));
        assert!(
            (0.0..=1.0).contains(&data.burst_chance.0),
            "assets/damage/cookoff.ron: burst_chance must be from 0 to 1; author a share of the shells"
        );
        let ((lift, throw), (pitch, yaw)) = (data.launch_velocity.0, data.launch_spin.0);
        assert!(
            [lift, throw, pitch, yaw]
                .iter()
                .all(|value| value.is_finite()),
            "assets/damage/cookoff.ron: launch_velocity and launch_spin must be finite; author a representable launch"
        );
        data
    });
    &DATA
}

/// A backfill swap in flight on a tank (design §7b): when `remaining` reaches 0 the occupants of
/// seats `a` and `b` exchange. **Source-live falls out for free** — nothing changes until it fires,
/// so the crewman keeps serving his old seat throughout the transition. Cancellable (remove the
/// component); not pausable.
#[derive(Component)]
pub struct PendingSwap {
    pub a: Entity,
    pub b: Entity,
    pub remaining: f32,
}

/// A repairable module function served by this volume. Function loss is derived from its HP.
/// Identity only — gating keys off [`Capability`] requirements (via [`Part`]), not the function.
///
/// A requirement names a function, and [`part_facts`] max-combines every volume serving one, so
/// a weapon gated on its own barrel needs a barrel function no other weapon's barrel serves: the
/// main gun's ([`Self::GunBarrel`]), the coaxial machine gun's and the bow machine gun's.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[require(repair::ModuleRepair)]
pub enum FunctionRole {
    Engine,
    Transmission,
    Breech,
    GunBarrel,
    CoaxMgBarrel,
    BowMgBarrel,
}

impl FunctionRole {
    /// Whether the module stands behind the closed armour: all but a gun's barrel.
    pub(crate) const fn is_enclosed(self) -> bool {
        match self {
            Self::Engine | Self::Transmission | Self::Breech => true,
            Self::GunBarrel | Self::CoaxMgBarrel | Self::BowMgBarrel => false,
        }
    }
}

/// The game's damage model: what a module's HP pool lets it supply its consumers, declared on the
/// module's own volume (`supply` beside its `function` in the tank sheet) and read by
/// [`module_quality`]. `Held` supplies its held share; `Whole` supplies all of it until the module
/// is knocked out.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ModuleSupply {
    Held,
    Whole,
}

/// A gameplay verb the tank can perform (design §7b). Closed enum — consuming systems (driving,
/// shooting, cameras) reference variants directly. Adding one is a variant, its entry in
/// [`Self::ALL`] and one consuming system. The *requirements* for each capability are per-tank RON data
/// ([`TankCapabilities`]); each consumer reads its requirement through [`evaluate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Capability {
    Drive,
}

impl Capability {
    /// Every capability: a tank's sheet states each one (`TankSpec::validate`).
    pub const ALL: [Self; 1] = [Self::Drive];

    pub fn label(self) -> &'static str {
        match self {
            Capability::Drive => "Drive",
        }
    }
}

/// A reference to any quality-bearing thing on the tank — a crew station or a module function, in
/// one flat vocabulary (design §7b). No `Crew(..)`/`Module(..)` wrapper: crew-vs-module is intrinsic
/// to the resolved volume (it carries a [`CrewStation`] or [`FunctionRole`]), not the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Part {
    Commander,
    Gunner,
    Loader,
    Driver,
    BowGunner,
    Engine,
    Transmission,
    Breech,
    GunBarrel,
    CoaxMgBarrel,
    BowMgBarrel,
}

impl Part {
    /// The crew station it is, if it is one.
    pub(crate) fn station(self) -> Option<CrewStation> {
        match self {
            Self::Commander => Some(CrewStation::Commander),
            Self::Gunner => Some(CrewStation::Gunner),
            Self::Loader => Some(CrewStation::Loader),
            Self::Driver => Some(CrewStation::Driver),
            Self::BowGunner => Some(CrewStation::BowGunner),
            Self::Engine
            | Self::Transmission
            | Self::Breech
            | Self::GunBarrel
            | Self::CoaxMgBarrel
            | Self::BowMgBarrel => None,
        }
    }
}

impl From<CrewStation> for Part {
    fn from(s: CrewStation) -> Self {
        match s {
            CrewStation::Commander => Part::Commander,
            CrewStation::Gunner => Part::Gunner,
            CrewStation::Loader => Part::Loader,
            CrewStation::Driver => Part::Driver,
            CrewStation::BowGunner => Part::BowGunner,
        }
    }
}

impl From<FunctionRole> for Part {
    fn from(f: FunctionRole) -> Self {
        match f {
            FunctionRole::Engine => Part::Engine,
            FunctionRole::Transmission => Part::Transmission,
            FunctionRole::Breech => Part::Breech,
            FunctionRole::GunBarrel => Part::GunBarrel,
            FunctionRole::CoaxMgBarrel => Part::CoaxMgBarrel,
            FunctionRole::BowMgBarrel => Part::BowMgBarrel,
        }
    }
}

/// One contributor within a [`GradedGroup`]: `(coefficient, parts)`. `coefficient` is the member's
/// share (`Pool`) or ceiling (`Backup`), in (0, 1] (the sheet's `validate` refuses any other); the
/// qualities of the `parts` it depends on multiply into it. An empty `parts` list = a pure ceiling
/// with no dependency (e.g. a hand-crank backup path).
pub type Member = (f32, Vec<Part>);

/// A requirement group within a [`Capability`] (design §7b). Groups AND together (`min` across
/// groups). `Single` is a mandatory part (sugar for a one-member group at coefficient 1.0).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Group {
    /// A single mandatory part — missing → capability 0.
    Single(Part),
    /// A graded group: cooperative (`Pool`) or substitutive (`Backup`).
    Graded(GradedGroup),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum GradedGroup {
    /// Cooperative redundancy: present members' contributions sum, capped at 1.0 (e.g. two engines
    /// at 0.5 each; two loaders on a heavy gun).
    Pool(Vec<Member>),
    /// Substitutive redundancy: the best available path wins, `max` (powered vs hand traverse;
    /// autoloader vs hand-load). The primary path's own dependencies fold into its member.
    Backup(Vec<Member>),
}

/// A capability's requirement: a list of [`Group`]s combined by AND (`min` across groups).
pub type Requirement = Vec<Group>;

/// The game's damage model: task requirements and control staffing from the validated sheet,
/// built with the tank's root components. Read by `track::sim::drive_target`.
#[derive(Component, Clone, Debug)]
pub struct TankCapabilities {
    pub requirements: std::collections::HashMap<Capability, Requirement>,
    pub drive_controls: ControlStaffing,
}

/// The game's damage model: staffing grants control authority independently of task rate.
/// Each alternative lists all stations that must be in action; no module condition or
/// contribution coefficient can grant or revoke that authority.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum ControlStaffing {
    NotRequired,
    Any(Vec<Vec<CrewStation>>),
}

impl ControlStaffing {
    pub fn permits(&self, staffed: &std::collections::HashSet<CrewStation>) -> bool {
        match self {
            Self::NotRequired => true,
            Self::Any(paths) => paths
                .iter()
                .any(|stations| stations.iter().all(|station| staffed.contains(station))),
        }
    }
}

impl TankCapabilities {
    /// The requirement the sheet states for `capability`.
    pub fn requirement(&self, capability: Capability) -> &Requirement {
        self.requirements.get(&capability).unwrap_or_else(|| {
            panic!(
                "{capability:?}: TankSpec::validate refuses a sheet that does not state every capability"
            )
        })
    }
}

/// The shell in one of the tank's places, by the places' numbers
/// ([`crate::tank::loading::PlaceGroup`]): there while the tank's gate says one lies in it.
#[derive(Component)]
pub struct Ammo(pub(crate) usize);

/// Latched crew state: this crewman is knocked out. Inserted once when HP ≤ 0; never removed in normal
/// play. The staffing query filters `Without<Dead>`. Slice-2 backfill/respawn may clear it.
#[derive(Component)]
pub struct Dead;

/// Latched: the shell that lay in this place burst.
#[derive(Component)]
pub struct CookedOff;

/// Which emptied shells burst, and of what kind the lost one was. Drawn on the authority alone.
#[derive(Resource)]
pub(crate) struct Bursts {
    chance: f32,
    draws: Draws,
}

impl Bursts {
    pub(crate) fn new(chance: f32) -> Self {
        Self {
            chance,
            draws: Draws::unforeseen("stowed shells"),
        }
    }
}

/// The tank is out of action, and the record of what ended it: written once by the one knockout rule
/// ([`mark_dead_tanks`], fewer than two crew members in action), public, and kept for as long as the
/// tank stands: another of its shells that bursts later is not in it.
/// No capability is gated on it: no sim system reads it to stop a drive or a gun. The client's death
/// flow owns the player's device while it stands (`command::DeviceOwner`). Only the sandbox's reset
/// removes it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct TankKnockedOut {
    pub reason: KnockoutReason,
    /// The main gun's shells still in the tank, the one in the gun or in hand among them.
    pub shells_left: u16,
}

/// What emptied the HP pool that decided a knockout, with what that end alone knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnockoutReason {
    /// A round's line or what it threw off the armour, or a burst outside.
    CrewLoss,
    /// The burst of a round that had gone through the tank's main armour.
    BurstInside,
    /// Stowed shells burst and emptied every one of them.
    Cookoff { shells_burst: NonZeroU16 },
}

impl KnockoutReason {
    pub fn label(self) -> &'static str {
        match self {
            KnockoutReason::CrewLoss => "crew loss",
            KnockoutReason::BurstInside => "burst inside",
            KnockoutReason::Cookoff { .. } => "ammo cookoff",
        }
    }
}

#[cfg(test)]
impl KnockoutReason {
    /// Fixture: one shell burst.
    pub(crate) const COOKOFF: Self = Self::Cookoff {
        shells_burst: NonZeroU16::MIN,
    };
}

/// Fixtures: a tank out of action, with no shells left, for a test that asks no more of it.
#[cfg(test)]
impl TankKnockedOut {
    pub(crate) fn by(reason: KnockoutReason) -> Self {
        Self {
            reason,
            shells_left: 0,
        }
    }

    pub(crate) fn crew_loss() -> Self {
        Self::by(KnockoutReason::CrewLoss)
    }
}

/// The recorded round that decided this tank's knockout: its shot, and which of the shot's
/// encounters with the tank. It names the record that shows the hit
/// (`damage_cam::recorder::RecordedShot`). The authority adds it with [`TankKnockedOut`], and the
/// wire shows it to the tank's own player alone (`net::disclosure`). A view fact: no simulation
/// reads it. Absent when the deciding dose fell in no recorded encounter; one the recorder draws no
/// report from is named all the same, and its record never comes.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KnockoutHit {
    pub(crate) shot: ShotId,
    pub(crate) encounter: u32,
}

/// The HP pools emptied this tick, in the order they were emptied, each with what emptied it. The
/// march writes it, the consequence chain reads it once ([`mark_dead_tanks`]) and closes it
/// ([`announce_knockouts`]). Authority only.
#[derive(Resource, Default)]
pub(crate) struct EmptiedPools {
    pools: Vec<(Entity, Emptier)>,
    /// The knockouts they decided, not yet raised.
    knockouts: Vec<TankKnockout>,
}

impl EmptiedPools {
    pub(crate) fn push(&mut self, volume: Entity, by: Emptier) {
        self.pools.push((volume, by));
    }

    /// The reasons it holds, in the pools' order.
    #[cfg(test)]
    pub(crate) fn reasons(&self) -> Vec<KnockoutReason> {
        self.pools.iter().map(|(_, by)| by.reason).collect()
    }

    /// Whether the chain has closed it.
    #[cfg(test)]
    pub(crate) fn is_closed(&self) -> bool {
        self.pools.is_empty() && self.knockouts.is_empty()
    }
}

/// What emptied an HP pool.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Emptier {
    /// The reason of a knockout decided by this pool.
    pub(crate) reason: KnockoutReason,
    /// The round behind it; `None` for one with no network identity (a fixture's).
    pub(crate) shot: Option<ShotId>,
    /// The round's encounter with the pool's tank whose record will show the dose, if one is open.
    pub(crate) encounter: Option<u32>,
}

/// The authority's knockout transition: `tank` gained [`TankKnockedOut`] this tick (once per life)
/// and `cause` is what decided it. Raised on the authority only, for every knocked-out tank; the
/// match score reads it (`net::score`).
#[derive(Event, Debug, Clone, Copy)]
pub(crate) struct TankKnockout {
    pub(crate) tank: Entity,
    pub(crate) cause: KnockoutCause,
}

/// What decided a knockout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KnockoutCause {
    /// The keyed round whose own deposition emptied the box that decided it.
    Round(ShotId),
    /// No keyed round emptied that box this tick: a round with no network identity (a fixture's),
    /// or a knockout no round's deposition decided.
    NoKeyedRound,
}

/// The game's damage-model consequence chain (cookoff → crew knockout → tank label → turret launch →
/// knockouts announced). Labeled so any producer of this tick's `ComponentHealth` can order itself
/// BEFORE it: the authority's local deposition (`ballistics`, same-frame in `GameplaySet`) lands
/// before the consequences read HP. On the net client this whole chain is gated off: `NetCrew` brings
/// its own tank's detail, and every tank's [`TankKnockedOut`] comes as the authority wrote it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DamageConsequences;

pub fn plugin(app: &mut App) {
    // Shipped damage data is refused at start, not at its first swap or cook-off.
    crew_data();
    app.insert_resource(Bursts::new(cookoff_data().burst_chance.0));
    app.init_resource::<EmptiedPools>();
    repair::install(app);
    // A launched turret's colliders change body; the rule keeps their contact pairs naming it.
    app.add_plugins(crate::collider_rehome::plugin);
    // The crew-swap seam: commands start/cancel swaps on the fixed clock (consuming the edge);
    // `tick_swaps` runs the in-flight timer. The whole consequence chain is sim — it decides who
    // lives and what works — so it steps on the fixed clock with the rest of the simulation.
    //
    // **AUTHORITY-ONLY on a net client.** Both this seam and the whole [`DamageConsequences`] chain
    // are the *deciding* systems (start/time/apply a swap; latch crew knockout; cook off; launch the turret)
    // — server-owned under authoritative multiplayer. Running these systems on the net client would
    // re-decide authority outcomes from re-assertable local state. The gate is
    // the `ClientReplica` resource (present only on the net client — single-player, the sandbox, and
    // the dedicated server are all authorities and keep running the chain). Same discriminator
    // `ballistics` and `launch_turrets_on_cookoff` already use.
    app.add_systems(
        FixedUpdate,
        apply_crew_swap_commands
            .before(ConsumeCommandEdges)
            .in_set(GameplaySet)
            .run_if(not(resource_exists::<crate::ClientReplica>)),
    )
    .add_systems(
        FixedPostUpdate,
        (
            tick_swaps,
            process_cookoffs,
            kill_crew,
            mark_dead_tanks,
            launch_turrets_on_cookoff,
            announce_knockouts,
        )
            .chain()
            .in_set(GameplaySet)
            .in_set(DamageConsequences)
            .run_if(not(resource_exists::<crate::ClientReplica>)),
    );
}

/// Start or cancel a [`PendingSwap`] from each tank's command — the sim half of the crew-swap
/// seam (the crew bar's two-tap flow is client-side selection state). Stations resolve against
/// the tank's *own* seats, so the command is meaningful from any writer (local player or a
/// network peer) and the server owns the legality check: a `Start` needs both seats to exist and
/// no swap in flight; `Cancel` aborts an in-flight one.
fn apply_crew_swap_commands(
    tanks: Query<(Entity, &TankCommand, Option<&PendingSwap>), With<Tank>>,
    seats: Query<(Entity, &CrewStation, &VolumeOf)>,
    mut commands: Commands,
) {
    enum Effect {
        Cancel,
        Start(PendingSwap),
        Refused(SwapRefusal),
    }
    let mut effects = bevy::utils::Parallel::<Vec<(Entity, Effect)>>::default();
    tanks.par_iter().for_each(|(tank, command, pending)| {
        // No edge means the player made no swap request this tick.
        let Some(swap) = command.crew_swap else {
            return;
        };
        let effect = match swap {
            CrewSwap::Cancel => pending.map(|_| Effect::Cancel),
            // A start during an existing swap is an allowed no-op; cancellation is explicit.
            CrewSwap::Start(..) if pending.is_some() => None,
            CrewSwap::Start(a, b) => {
                let seat_of = |station: CrewStation| {
                    seats
                        .iter()
                        .find(|(_, s, owner)| **s == station && owner.tank() == tank)
                        .map(|(entity, ..)| entity)
                };
                Some(match swap_seats(a, b, seat_of) {
                    Ok((a, b)) => Effect::Start(PendingSwap {
                        a,
                        b,
                        remaining: crew_data().swap_secs.0,
                    }),
                    Err(refusal) => Effect::Refused(refusal),
                })
            }
        };
        if let Some(effect) = effect {
            effects.scope(|effects| effects.push((tank, effect)));
        }
    });
    let mut effects: Vec<_> = effects.drain().collect();
    effects.sort_unstable_by_key(|(tank, _)| *tank);
    // Structural writes and refusal logs commit in tank-entity order after independent evaluation.
    for (tank, effect) in effects {
        match effect {
            Effect::Cancel => {
                commands.entity(tank).remove::<PendingSwap>();
            }
            Effect::Start(swap) => {
                commands.entity(tank).insert(swap);
            }
            Effect::Refused(refusal) => warn!("refused a crew swap on tank {tank}: {refusal}"),
        }
    }
}

/// The game's damage model: why a crew swap a player's command started does not begin.
#[derive(Debug, PartialEq)]
enum SwapRefusal {
    OneStation(CrewStation),
    NoSeat(CrewStation),
}

impl std::fmt::Display for SwapRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OneStation(station) => write!(f, "both ends name the {station:?} station"),
            Self::NoSeat(station) => write!(f, "the tank has no {station:?} seat"),
        }
    }
}

/// The two seats a swap between stations `a` and `b` exchanges, through the tank's `seat_of`.
fn swap_seats(
    a: CrewStation,
    b: CrewStation,
    seat_of: impl Fn(CrewStation) -> Option<Entity>,
) -> Result<(Entity, Entity), SwapRefusal> {
    if a == b {
        return Err(SwapRefusal::OneStation(a));
    }
    let seat = |station| seat_of(station).ok_or(SwapRefusal::NoSeat(station));
    Ok((seat(a)?, seat(b)?))
}

/// Tick pending crew swaps; on completion, exchange occupant state (`home`, HP, `Dead`) between the
/// two seats — so the *living* crewman's hitbox moves with the person (topology B, design §7b).
/// Read-then-`Commands`, so no disjoint mutable access is needed. The tank and its seats are distinct
/// entities, so the `&mut PendingSwap` (tank) and `&` seat reads never alias.
fn tick_swaps(
    time: Res<Time>,
    mut swaps: Query<(Entity, &mut PendingSwap)>,
    seats: Query<(&Crewman, &ComponentHealth, Option<&Dead>)>,
    mut commands: Commands,
) {
    for (tank, mut swap) in &mut swaps {
        swap.remaining -= time.delta_secs();
        if swap.remaining > 0.0 {
            continue;
        }
        // Read both occupants, then overwrite each with the other's state.
        let [(ca, ha, da), (cb, hb, db)] = [swap.a, swap.b].map(|seat| {
            seats.get(seat).expect(
                "a swap's seats are its tank's crew volumes, spawned with occupant and HP pool, \
                 and no system despawns a volume apart from its tank",
            )
        });
        let occ_a = (*ca, *ha, da.is_some());
        let occ_b = (*cb, *hb, db.is_some());
        place_occupant(&mut commands, swap.a, occ_b);
        place_occupant(&mut commands, swap.b, occ_a);
        commands.entity(tank).remove::<PendingSwap>();
    }
}

/// Write an occupant (its `home`, HP, and knocked-out state) onto a seat-volume, overwriting whoever
/// was there. Helper for [`tick_swaps`].
fn place_occupant(
    commands: &mut Commands,
    seat: Entity,
    (crewman, health, dead): (Crewman, ComponentHealth, bool),
) {
    let mut e = commands.entity(seat);
    e.insert((crewman, health));
    if dead {
        e.insert(Dead);
    } else {
        e.remove::<Dead>();
    }
}

/// The per-volume facets the capability system reads off each tank volume — a *named* form of the
/// 5-`Option` query that otherwise repeats verbatim across every control system. A volume carries
/// whatever subset applies: a crew seat has `crew` (+ `crewman`, maybe `dead`, `health`); a module
/// has `function` + `supply` + `health`. Use it as `Query<VolumeFacets>`; `.get(e)` yields a struct with these
/// named fields.
#[derive(QueryData)]
pub struct VolumeFacets {
    pub crew: Option<&'static CrewStation>,
    pub crewman: Option<&'static Crewman>,
    pub dead: Option<&'static Dead>,
    pub function: Option<&'static FunctionRole>,
    pub supply: Option<&'static ModuleSupply>,
    pub health: Option<&'static ComponentHealth>,
    pub repair: Option<&'static repair::ModuleRepair>,
}

/// The game's damage model: independently observed source qualities and station staffing.
pub struct PartFacts {
    pub quality: std::collections::HashMap<Part, f32>,
    pub staffed: std::collections::HashSet<CrewStation>,
}

/// The game's damage model: collect each tank's facts once. A station in action supplies its
/// occupant's competence; a module supplies its [`module_quality`]. Absent sources supply zero.
/// Duplicate functions retain their best provider; staffing records station presence directly.
pub fn part_facts(tank_volumes: &TankVolumes, volumes: &Query<VolumeFacets>) -> PartFacts {
    let mut quality: std::collections::HashMap<Part, f32> = std::collections::HashMap::new();
    let mut staffed = std::collections::HashSet::new();
    for volume in tank_volumes.iter() {
        let facets = volumes.get(volume).expect(LIVE_VOLUME);
        if let (Some(role), None) = (facets.crew, facets.dead) {
            staffed.insert(*role);
            let home = facets
                .crewman
                .expect("a crew station is spawned with its occupant (tank::spawn)")
                .home;
            let q = quality.entry(Part::from(*role)).or_insert(0.0);
            *q = q.max(competence(home, *role));
        }
        if let Some(func) = facets.function {
            let hp = facets
                .health
                .expect("a function volume is spawned with its HP pool (tank::spawn)");
            let supply = facets
                .supply
                .expect("a function volume is spawned with its declared supply (tank::spawn)");
            let q = quality.entry(Part::from(*func)).or_insert(0.0);
            *q = q.max(module_quality(*supply, hp));
        }
    }
    PartFacts { quality, staffed }
}

/// The game's damage model: what a module supplies its consumers under its declared
/// [`ModuleSupply`].
pub fn module_quality(supply: ModuleSupply, health: &ComponentHealth) -> f32 {
    match supply {
        ModuleSupply::Held => module_share(health),
        ModuleSupply::Whole if health.is_empty() => 0.0,
        ModuleSupply::Whole => 1.0,
    }
}

/// The game's damage model: the shared held share for simulation and rate presentation.
/// Computing the ratio before narrowing avoids rounding both integer operands to whole.
/// A reduced pool stays below whole even when its ratio is between adjacent f32 values.
pub fn module_share(health: &ComponentHealth) -> f32 {
    if health.is_empty() {
        0.0
    } else if health.held() == health.capacity() {
        1.0
    } else {
        let ratio = (f64::from(health.held()) / f64::from(health.capacity())) as f32;
        // Resolution: the adjacent representable fraction preserves the reduced/whole boundary.
        ratio.min(f32::from_bits(1.0_f32.to_bits() - 1))
    }
}

/// The game's damage model: complete member contributions combine by capped sum (Pool),
/// best alternative (Backup), then minimum across required groups. An empty requirement is
/// unconditional; an absent part is an unavailable source.
pub fn evaluate(requirement: &Requirement, quality: &std::collections::HashMap<Part, f32>) -> f32 {
    rate(requirement, |part| live_quality(quality, part))
}

fn rate(requirement: &Requirement, quality: impl Fn(Part) -> f32) -> f32 {
    requirement
        .iter()
        .map(|group| match group {
            Group::Single(part) => quality(*part),
            Group::Graded(GradedGroup::Pool(members)) => members
                .iter()
                .map(|member| member_quality(member, &quality))
                .sum::<f32>()
                .min(1.0),
            Group::Graded(GradedGroup::Backup(members)) => {
                member_quality(best(members, &quality), &quality)
            }
        })
        .fold(1.0, f32::min)
}

/// Whether a tank with all its HP pools full does worse at `requirement` once `part` is out of action.
pub(crate) fn is_worse_without(requirement: &Requirement, part: Part) -> bool {
    rate(requirement, |other| f32::from(other != part)) < rate(requirement, |_| 1.0)
}

/// The first of a `Backup`'s members that contributes the most.
fn best(members: &[Member], quality: impl Fn(Part) -> f32) -> &Member {
    // `max_by` keeps the last of equals.
    (members.iter().rev())
        .max_by(|a, b| member_quality(a, &quality).total_cmp(&member_quality(b, &quality)))
        .expect("TankSpec::validate refuses empty Backup member lists in every requirement")
}

/// A tank's crew over one tick of work: each of them serves one job, the first that asks.
pub(crate) struct CrewAtWork<Q> {
    /// What each part supplies, a station its occupant's competence.
    quality: Q,
    busy: Vec<Part>,
}

impl<Q: Fn(Part) -> f32> CrewAtWork<Q> {
    pub(crate) fn new(quality: Q) -> Self {
        Self {
            quality,
            busy: Vec::new(),
        }
    }

    /// The rate the job that asks for `requirement` goes on at, 0 when nobody in action can do it;
    /// `None` when whoever could is at another job.
    pub(crate) fn serve(&mut self, requirement: &Requirement) -> Option<f32> {
        let free = |part| {
            if self.busy.contains(&part) {
                0.0
            } else {
                (self.quality)(part)
            }
        };
        let served = rate(requirement, free);
        if served == 0.0 {
            return (rate(requirement, &self.quality) == 0.0).then_some(0.0);
        }
        let mut serving = Vec::new();
        for group in requirement {
            match group {
                Group::Single(part) => serving.push(*part),
                Group::Graded(GradedGroup::Pool(members)) => serving.extend(
                    (members.iter())
                        .filter(|member| member_quality(member, free) > 0.0)
                        .flat_map(|(_, parts)| parts),
                ),
                Group::Graded(GradedGroup::Backup(members)) => {
                    serving.extend(&best(members, free).1)
                }
            }
        }
        // A module serves everyone who uses it.
        (self.busy).extend(serving.into_iter().filter(|part| part.station().is_some()));
        Some(served)
    }
}

pub(crate) fn live_quality(quality: &std::collections::HashMap<Part, f32>, part: Part) -> f32 {
    // Absent parts are a legitimate unavailable source, including an out-of-action station.
    quality.get(&part).copied().unwrap_or(0.0)
}

fn member_quality(member: &Member, quality: impl Fn(Part) -> f32) -> f32 {
    member.1.iter().fold(member.0, |q, p| q * quality(*p))
}

/// Whether an arbitrary tank supplies a positive task rate — the per-tank analog of
/// [`ControlledTank::meets`], for sim systems that iterate every tank (a weapon's `fire`
/// gate in `shooting`; loading consumes a rate). No volumes yet (spec still binding) → not met.
pub fn requirement_met(
    tank_volumes: Option<&TankVolumes>,
    requirement: &Requirement,
    volumes: &Query<VolumeFacets>,
) -> bool {
    requirement_rate(tank_volumes, requirement, volumes) > 0.0
}

/// The game's damage model: the rate served by a weapon or other local requirement.
/// Before a tank's volumes exist it supplies no work.
pub fn requirement_rate(
    tank_volumes: Option<&TankVolumes>,
    requirement: &Requirement,
    volumes: &Query<VolumeFacets>,
) -> f32 {
    let Some(tank_volumes) = tank_volumes else {
        return 0.0;
    };
    evaluate(requirement, &part_facts(tank_volumes, volumes).quality)
}

/// The player's tank, bundled for the control systems (drive input, aiming, sight, shooting). It
/// folds together the three things those systems always reach for as a unit — *which* tank is
/// controlled, *where its parts are* ([`Rig`]), and *what it can still do* (capabilities) — so a
/// system takes one `ControlledTank` param instead of repeating a controlled-tank query, a
/// [`VolumeFacets`] query, and a requirement evaluation. Scoped to the single [`Controlled`]
/// tank; per-tank consumers (`track::sim::open_drivetrains`, the HUD) keep using [`VolumeFacets`]
/// directly since they iterate every tank.
#[derive(SystemParam)]
pub struct ControlledTank<'w, 's> {
    tank: Query<'w, 's, (Entity, &'static Rig, Option<&'static TankVolumes>), With<Controlled>>,
    volumes: Query<'w, 's, VolumeFacets>,
}

impl ControlledTank<'_, '_> {
    /// The controlled tank's entity, or `None` if there isn't exactly one controlled tank.
    pub fn entity(&self) -> Option<Entity> {
        self.tank.single().ok().map(|(entity, ..)| entity)
    }

    /// The controlled tank's resolved rig-node handles (`rig.gun`, `rig.turret`, …), or `None`.
    pub fn rig(&self) -> Option<&Rig> {
        self.tank.single().ok().map(|(_, rig, ..)| rig)
    }

    /// Whether the controlled tank supplies a positive task rate — for the
    /// per-weapon / per-part gates (a weapon's `fire` or sight access) that aren't tank-wide capabilities.
    /// An empty requirement is vacuously met. `None` controlled → not met.
    pub fn meets(&self, requirement: &Requirement) -> bool {
        let Ok((_, _, Some(tank_volumes))) = self.tank.single() else {
            return false;
        };
        evaluate(
            requirement,
            &part_facts(tank_volumes, &self.volumes).quality,
        ) > 0.0
    }
}

/// Every shell whose pool the tick emptied is lost, and bursts or not by one draw each
/// ([`Bursts`]). One that bursts empties every crew pool of its tank. In the tick's log the crew's
/// pools are then the cook-off's, whatever emptied some of them before it in the tick, and stand
/// behind the round that emptied the tank's first shell to burst.
///
/// An emptied pool is a lost shell's only where the tank's gate has one lying. A place without one
/// has an empty pool ([`crate::tank::stowed::lay`]), and a round whose path was decided while one
/// lay there still reaches it.
fn process_cookoffs(
    shells: Query<(Entity, &Ammo, &ComponentHealth, &VolumeOf), Changed<ComponentHealth>>,
    mut gates: Query<&mut WeaponGate>,
    mut bursts: ResMut<Bursts>,
    mut crew: Query<
        (Entity, &VolumeOf, &mut ComponentHealth, Has<Dead>),
        (With<CrewStation>, Without<Ammo>),
    >,
    mut emptied: ResMut<EmptiedPools>,
    mut commands: Commands,
) {
    let mut cooked = std::collections::BTreeMap::<Entity, Vec<Entity>>::new();
    let mut lost: Vec<_> = (shells.iter())
        .filter(|(_, _, hp, _)| hp.is_empty())
        .map(|(volume, ammo, _, owner)| (owner.tank(), ammo.0, volume))
        .collect();
    lost.sort_unstable();
    let Bursts { chance, draws } = &mut *bursts;
    for (tank, place, volume) in lost {
        let mut gate = gates
            .get_mut(tank)
            .expect("a tank with places for shells carries their gate from spawn");
        let Some(without) = gate.lost(place, |kinds| draws.below(kinds)) else {
            continue; // None lies there.
        };
        *gate = without;
        if draws.within((0.0, 1.0)) < *chance {
            commands.entity(volume).insert(CookedOff);
            cooked.entry(tank).or_default().push(volume);
        }
    }
    for (tank, volumes) in cooked {
        let round = (emptied.pools.iter())
            .find(|(volume, _)| volumes.contains(volume))
            .map(|&(_, by)| by);
        let shells_burst = (u16::try_from(volumes.len()).ok())
            .and_then(NonZeroU16::new)
            .expect("a tank is listed by its first shell to burst, and a gun's places fit a u16");
        let by = Emptier {
            reason: KnockoutReason::Cookoff { shells_burst },
            shot: round.and_then(|by| by.shot),
            encounter: round.and_then(|by| by.encounter),
        };
        for (station, owner, mut hp, dead) in &mut crew {
            if owner.tank() != tank {
                continue;
            }
            hp.drain();
            if !dead {
                emptied.pools.retain(|&(volume, _)| volume != station);
                emptied.push(station, by);
            }
        }
    }
}

#[derive(Component)]
pub struct LaunchedTurret;

/// The game's damage model: the assembly has left this root, even if its body later despawns.
#[derive(Component)]
pub(crate) struct TurretDetached;

#[derive(QueryData)]
struct LaunchHull {
    tank: Entity,
    rig: &'static Rig,
    detached: Option<&'static TurretDetached>,
    position: &'static Position,
    rotation: &'static Rotation,
    body: &'static HullBody,
    /// None on a tank without one.
    colliders: Option<&'static RigidBodyColliders>,
    centre: &'static CenterOfMass,
    velocity: &'static LinearVelocity,
    spin: &'static AngularVelocity,
}

/// The game's damage model: each tank computes its split independently; the serial flush commits
/// mass, motion and hierarchy together. ChildOf must go before the RigidBody add hook runs.
/// The authority simulates both bodies; replicas receive poses, never mass properties.
/// The fixed hull body is spawn-built; only the assembly pose enters the release.
fn launch_turrets_on_cookoff(
    cooked_ammo: Query<&VolumeOf, (With<CookedOff>, Added<CookedOff>)>,
    turrets: Query<&TurretBody, With<Turret>>,
    hulls: Query<LaunchHull>,
    parents: Query<&ChildOf>,
    locals: Query<&Transform>,
    mut commands: Commands,
) {
    // Deduplicate simultaneous pools to avoid evaluating the same owner's split twice.
    let owners: std::collections::BTreeSet<_> = cooked_ammo.iter().map(VolumeOf::tank).collect();
    let launch = cookoff_data();
    let ((lift, throw), (pitch, yaw)) = (launch.launch_velocity.0, launch.launch_spin.0);
    let mut effects = bevy::utils::Parallel::<Vec<_>>::default();
    hulls.par_iter_many(&owners).for_each(|hull| {
        let hull = hull
            .expect("a tank root carries its spawn-built rig, explicit mass properties and motion");
        if hull.detached.is_some() {
            // A later pool can cook off after the assembly has left.
            return;
        }
        let mounted = "a mounted assembly has Turret and TurretBody and hangs under its root: Body \
                       spawns it so and detachment records TurretDetached on the root";
        let body = turrets.get(hull.rig.turret).expect(mounted);
        let frame = Transform::from_translation(hull.position.0).with_rotation(hull.rotation.0);
        let (ring, turn) = crate::tank::rig_world_pose(
            hull.rig.turret,
            hull.tank,
            Vec3::ZERO,
            Quat::IDENTITY,
            &parents,
            &locals,
        )
        .expect(mounted);
        let relative = Transform::from_translation(ring).with_rotation(turn);
        let pose = frame * relative;
        // Avian's `ColliderOf` hook places a collider under its new body by both world poses, which
        // the server composes for no frame.
        let carried_colliders: Vec<_> = (hull.colliders.into_iter())
            .flatten()
            .filter_map(|node| {
                let (at, turn) = crate::tank::rig_world_pose(
                    node,
                    hull.rig.turret,
                    pose.translation,
                    pose.rotation,
                    &parents,
                    &locals,
                )?;
                let stands = Transform::from_translation(at).with_rotation(turn);
                Some((node, GlobalTransform::from(stands)))
            })
            .collect();
        let turret_centre = relative.transform_point(body.centre_of_mass);
        let carried = hull.velocity.0
            + hull
                .spin
                .0
                .cross(frame.rotation * (turret_centre - hull.centre.0));
        let (hull_mass, hull_centre, hull_inertia) = hull.body.properties();
        effects.scope(|effects| {
            effects.push((
                hull.tank,
                explicit_mass(hull_mass, hull_centre, hull_inertia),
                // LinearVelocity is the mass-centre velocity, not the body origin's velocity.
                LinearVelocity(
                    hull.velocity.0
                        + hull
                            .spin
                            .0
                            .cross(frame.rotation * (hull_centre - hull.centre.0)),
                ),
                hull.rig.turret,
                pose,
                carried_colliders,
                explicit_mass(body.mass, body.centre_of_mass, body.angular_inertia),
                LinearVelocity(carried + *pose.up() * lift + *pose.forward() * throw),
                AngularVelocity(hull.spin.0 + *pose.right() * pitch + *pose.up() * yaw),
            ))
        });
    });
    let mut effects: Vec<_> = effects.drain().collect();
    effects.sort_unstable_by_key(|(tank, ..)| *tank);
    for (tank, mass, velocity, turret, pose, colliders, turret_mass, carried, spin) in effects {
        commands
            .entity(tank)
            .insert((mass, velocity, TurretDetached));
        commands.insert_batch(colliders);
        commands
            .entity(turret)
            .remove::<(ChildOf, Turret, ServoCommand, ServoIndex, ServoSpec)>()
            .insert((
                // Explicit physics pose prevents the add hook composing the former parent twice.
                Position(pose.translation),
                Rotation(pose.rotation),
                pose,
                crate::eased_dynamic_body(),
                turret_mass,
                carried,
                spin,
                LaunchedTurret,
            ));
    }
}

fn kill_crew(
    crew: Query<(Entity, &ComponentHealth), (With<CrewStation>, Without<Dead>)>,
    mut commands: Commands,
) {
    for (entity, hp) in &crew {
        if hp.is_empty() {
            commands.entity(entity).insert(Dead);
        }
    }
}

/// The authority's one knockout rule (#227): a tank is knocked out when fewer than two of its crew
/// members are in action. A tank whose every module is out of action stays in the Battle while two
/// are. One emptied pool decides it, the one that took the count from two to one, and what emptied
/// that pool gives the knockout its reason, its round and its hit's record. A pool emptied outside the
/// tick's log (a fixture's, a tool's) names no round, and is crew loss.
///
/// It runs after [`process_cookoffs`] and [`kill_crew`], so a cook-off's emptied crew pools are out of
/// action and its lost shells are out of the racks, and before [`launch_turrets_on_cookoff`], so every
/// tank whose turret launches is already out of action: the shot recorder opens encounters only for
/// tanks in action and reads their servo nodes as mounted (`damage_cam::record::servo_angles`).
fn mark_dead_tanks(
    tanks: Query<(Entity, &TankVolumes), Without<TankKnockedOut>>,
    gates: Query<&WeaponGate>,
    volumes: Query<(Has<CrewStation>, Has<Dead>)>,
    mut emptied: ResMut<EmptiedPools>,
    mut commands: Commands,
) {
    for (tank, tank_volumes) in &tanks {
        let crew = || {
            tank_volumes.iter().filter_map(|volume| {
                let (station, dead) = volumes.get(volume).expect(LIVE_VOLUME);
                station.then_some((volume, dead))
            })
        };
        let in_action = crew().filter(|(_, dead)| !dead).count();
        if in_action >= 2 {
            continue;
        }
        let lost: Vec<Emptier> = (emptied.pools.iter())
            .filter(|(volume, _)| crew().any(|(station, _)| station == *volume))
            .map(|&(_, by)| by)
            .collect();
        let decided = (lost.len() + in_action)
            .checked_sub(2)
            .and_then(|at| lost.get(at));
        let shot = decided.and_then(|by| by.shot);
        let gate = (gates.get(tank)).expect("a tank carries its weapons' gate from spawn");
        let mut root = commands.entity(tank);
        root.insert(TankKnockedOut {
            reason: decided.map_or(KnockoutReason::CrewLoss, |by| by.reason),
            shells_left: gate.shells_left(),
        });
        if let Some((shot, encounter)) = shot.zip(decided.and_then(|by| by.encounter)) {
            root.insert(KnockoutHit { shot, encounter });
        }
        emptied.knockouts.push(TankKnockout {
            tank,
            cause: shot.map_or(KnockoutCause::NoKeyedRound, KnockoutCause::Round),
        });
    }
}

/// Raise the tick's knockouts and close its log. After the launch: the score's line names the
/// turret's fate (`net::score`).
fn announce_knockouts(mut emptied: ResMut<EmptiedPools>, mut commands: Commands) {
    for knockout in emptied.knockouts.drain(..) {
        commands.trigger(knockout);
    }
    emptied.pools.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::{
        AngularInertia, ComputedAngularInertia, ComputedCenterOfMass, ComputedMass, Mass,
    };
    use std::collections::HashMap;

    /// Build a part→quality map from `(part, quality)` pairs.
    fn q(pairs: &[(Part, f32)]) -> HashMap<Part, f32> {
        pairs.iter().copied().collect()
    }

    /// The game's damage model: rate consumers rely on a module supplying what its declared
    /// [`super::ModuleSupply`] says, whatever its role: a `Held` module its held share, including
    /// zero at knockout, a `Whole` one all of it until its HP pool is emptied. A per-role branch
    /// fails the crossed cases; a binary `Held` fails the half-full one, a scaled `Whole` its own.
    #[test]
    fn module_quality_follows_its_declared_supply_whatever_its_role() {
        use bevy::ecs::system::RunSystemOnce;
        // Fixture: ten-point pools at full, half and empty, each supply on two roles.
        for (role, supply, share, expected) in [
            (FunctionRole::Transmission, ModuleSupply::Held, 1.0, 1.0),
            (FunctionRole::Transmission, ModuleSupply::Held, 0.5, 0.5),
            (FunctionRole::Transmission, ModuleSupply::Held, 0.0, 0.0),
            (FunctionRole::Engine, ModuleSupply::Held, 0.5, 0.5),
            (FunctionRole::Engine, ModuleSupply::Whole, 1.0, 1.0),
            (FunctionRole::Engine, ModuleSupply::Whole, 0.5, 1.0),
            (FunctionRole::Engine, ModuleSupply::Whole, 0.0, 0.0),
            (FunctionRole::Transmission, ModuleSupply::Whole, 0.5, 1.0),
        ] {
            let mut world = World::new();
            let tank = world.spawn_empty().id();
            let mut hp = ComponentHealth::full(10);
            hp.set_held((hp.capacity() as f32 * share) as u32);
            world.spawn((role, supply, hp, VolumeOf(tank)));
            world
                .run_system_once(
                    move |tanks: Query<&TankVolumes>, facets: Query<VolumeFacets>| {
                        let quality = part_facts(tanks.get(tank).unwrap(), &facets).quality;
                        assert_eq!(
                            evaluate(&vec![Group::Single(Part::from(role))], &quality),
                            expected,
                            "{role:?} {supply:?} at {share}"
                        );
                    },
                )
                .unwrap();
        }
    }

    /// The game's damage model: a station supplies competence while in action, independent
    /// of its remaining HP. Task and staffing consumers rely on the same availability boundary.
    #[test]
    fn station_quality_is_competence_until_knocked_out() {
        use bevy::ecs::system::RunSystemOnce;
        // Fixture: a foreign occupant at full, reduced and emptied ten-point pools.
        for held in [10, 5, 1, 0] {
            let mut world = World::new();
            let tank = world.spawn_empty().id();
            let mut health = ComponentHealth::full(10);
            health.set_held(held * crate::ballistics::POOL_UNITS_PER_HP);
            let station = world
                .spawn((
                    CrewStation::Driver,
                    Crewman {
                        home: CrewStation::Loader,
                    },
                    health,
                    VolumeOf(tank),
                ))
                .id();
            if held == 0 {
                world.entity_mut(station).insert(Dead);
            }
            world
                .run_system_once(
                    move |tanks: Query<&TankVolumes>, facets: Query<VolumeFacets>| {
                        let quality = part_facts(tanks.get(tank).unwrap(), &facets).quality;
                        let expected = if held == 0 {
                            0.0
                        } else {
                            competence(CrewStation::Loader, CrewStation::Driver)
                        };
                        assert_eq!(live_quality(&quality, Part::Driver), expected);
                    },
                )
                .unwrap();
        }
    }

    /// The game's damage model: one emptied pool decides a knockout, and the round that emptied it
    /// is named to the score and to the tank's own player. For crew loss it is the pool that took
    /// the count from two to one; for a cook-off the shell's that burst, whatever emptied crew pools
    /// before it in the tick. A mutant that names the tick's first round, or its last, fails a row.
    #[test]
    fn the_deciding_pool_names_its_round() {
        use bevy::ecs::system::RunSystemOnce;
        // Pools emptied in order, the round of each its place from 1: crew 0 to 2, or the shell,
        // which bursts → the round named, and why.
        const SHELL: usize = 3;
        let rows: [(&[usize], u32, KnockoutReason); 4] = [
            (&[0, 1], 2, KnockoutReason::CrewLoss),
            (&[2, 0, 1], 2, KnockoutReason::CrewLoss),
            (&[0, SHELL], 2, KnockoutReason::COOKOFF),
            (&[0, 1, SHELL, 2], 3, KnockoutReason::COOKOFF),
        ];
        for (order, round, reason) in rows {
            let mut world = World::new();
            world.insert_resource(Bursts::new(1.0));
            let tank = world.spawn(WeaponGate::with_shells(1)).id();
            let mut volumes: Vec<Entity> = (0..SHELL)
                .map(|_| {
                    (
                        CrewStation::Gunner,
                        ComponentHealth::full(10),
                        VolumeOf(tank),
                    )
                })
                .map(|crew| world.spawn(crew).id())
                .collect();
            volumes.push(
                world
                    .spawn((Ammo(0), ComponentHealth::full(10), VolumeOf(tank)))
                    .id(),
            );
            let shot = |fire_tick| ShotId {
                combatant: crate::CombatantId(1),
                weapon: 0,
                fire_tick,
            };
            let mut log = EmptiedPools::default();
            for (&at, fire_tick) in order.iter().zip(1..) {
                world
                    .get_mut::<ComponentHealth>(volumes[at])
                    .unwrap()
                    .drain();
                log.push(
                    volumes[at],
                    Emptier {
                        reason: KnockoutReason::CrewLoss,
                        shot: Some(shot(fire_tick)),
                        encounter: Some(0),
                    },
                );
            }
            world.insert_resource(log);
            world.run_system_once(process_cookoffs).unwrap();
            world.run_system_once(kill_crew).unwrap();
            world.run_system_once(mark_dead_tanks).unwrap();
            assert_eq!(
                (
                    world.get::<TankKnockedOut>(tank).unwrap().reason,
                    world.get::<KnockoutHit>(tank)
                ),
                (
                    reason,
                    Some(&KnockoutHit {
                        shot: shot(round),
                        encounter: 0
                    })
                ),
                "{order:?}"
            );
        }
    }

    /// The game's damage model's one knockout rule (#227), run through the consequence chain's
    /// systems in their order: the knockout label (read by scoring and the Battle) latches when
    /// fewer than two crew members are in action, whatever emptied their pools. A cook-off is a
    /// cause the rule decides, since it empties every crew pool of its tank; a shell that is lost
    /// without bursting empties none, and a tank with every module out of action stays in while two
    /// crew are in action. The loader relies on a lost shell being gone from its place and from the
    /// count, burst or not. A mutant that restores a cook-off label of its own, bursts every shell
    /// or none, leaves a lost one in the rack, counts modules, or knocks out at zero crew fails a
    /// row.
    #[test]
    fn the_crew_rule_decides_every_knockout() {
        use super::{
            Ammo, Bursts, CookedOff, CrewStation, EmptiedPools, KnockoutReason, TankKnockedOut,
            VolumeOf, kill_crew, mark_dead_tanks, process_cookoffs,
        };
        use crate::ballistics::ComponentHealth;
        use crate::tank::WeaponGate;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::prelude::*;

        let pool = |emptied: bool| {
            let mut pool = ComponentHealth::full(10);
            if emptied {
                pool.drain();
            }
            pool
        };
        let settle = |world: &mut World| {
            world.run_system_once(process_cookoffs).unwrap();
            world.run_system_once(kill_crew).unwrap();
            world.run_system_once(mark_dead_tanks).unwrap();
        };
        /// What becomes of the first of the tank's two stowed shells.
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Shell {
            Whole,
            Lost,
            Bursts,
        }
        // (crew pools emptied, the shell, module pools emptied) → expected label.
        let rows: [(&[bool], Shell, bool, Option<KnockoutReason>); 7] = [
            (
                &[false, false],
                Shell::Bursts,
                false,
                Some(KnockoutReason::COOKOFF),
            ),
            (&[false, false], Shell::Lost, false, None),
            (
                &[false, true],
                Shell::Lost,
                false,
                Some(KnockoutReason::CrewLoss),
            ),
            (&[false, false], Shell::Whole, true, None),
            (
                &[false, true],
                Shell::Whole,
                false,
                Some(KnockoutReason::CrewLoss),
            ),
            (&[false, false, true], Shell::Whole, true, None),
            (
                &[true, true],
                Shell::Whole,
                false,
                Some(KnockoutReason::CrewLoss),
            ),
        ];
        for (crew, shell, modules, expected) in rows {
            let row = format!("crew {crew:?}, shell {shell:?}, modules {modules}");
            let mut world = World::new();
            world.init_resource::<EmptiedPools>();
            let chance = if shell == Shell::Bursts { 1.0 } else { 0.0 };
            world.insert_resource(Bursts::new(chance));
            let tank = world.spawn(WeaponGate::with_shells(2)).id();
            for &emptied in crew {
                world.spawn((CrewStation::Gunner, pool(emptied), VolumeOf(tank)));
            }
            let emptied = shell != Shell::Whole;
            let hit = world.spawn((Ammo(0), pool(emptied), VolumeOf(tank))).id();
            world.spawn((Ammo(1), pool(false), VolumeOf(tank)));
            world.spawn((pool(modules), VolumeOf(tank)));
            world.spawn((pool(modules), VolumeOf(tank)));
            settle(&mut world);
            let label = world.get::<TankKnockedOut>(tank).map(|label| label.reason);
            assert_eq!(label, expected, "{row}");
            let burst = world.get::<CookedOff>(hit).is_some();
            assert_eq!(burst, shell == Shell::Bursts, "{row}");
            let gate = world.get::<WeaponGate>(tank).unwrap();
            let supply = gate.shells().unwrap();
            assert_eq!(
                (supply.lies_in(0), supply.lies_in(1), supply.left()),
                // One of them is in the gun.
                (!emptied, true, &[3 - u16::from(emptied)][..]),
                "{row}"
            );
        }
    }

    /// The game's damage model: a tank's record counts its shells as they were at the knockout, and
    /// nothing that happens to the tank later is in it. The score reads it that tick, and a player who
    /// joins late is told what the others were. Mutants: one burst counted for a whole tick's, a lost
    /// shell counted as left, a record written again.
    #[test]
    fn the_record_is_of_the_knockout_and_never_written_again() {
        use bevy::ecs::system::RunSystemOnce;
        let burst = |shells| KnockoutReason::Cookoff {
            shells_burst: NonZeroU16::new(shells).unwrap(),
        };
        // The pools emptied in the knockout's tick: 0 is one of two crew members, 1 to 4 are the shells
        // in the racks. A fifth shell is in the gun.
        let rows: [(&[usize], KnockoutReason, u16); 3] = [
            (&[0], KnockoutReason::CrewLoss, 5),
            (&[2], burst(1), 4),
            (&[1, 3], burst(2), 3),
        ];
        for (emptied, reason, shells_left) in rows {
            let mut world = World::new();
            world.init_resource::<EmptiedPools>();
            world.insert_resource(Bursts::new(1.0));
            let tank = world.spawn(WeaponGate::with_shells(4)).id();
            let pool = || (ComponentHealth::full(10), VolumeOf(tank));
            world.spawn((CrewStation::Driver, pool()));
            let mut pools = vec![world.spawn((CrewStation::Gunner, pool())).id()];
            pools.extend([0, 1, 2, 3].map(|place| world.spawn((Ammo(place), pool())).id()));
            let settle = |world: &mut World, emptied: &[usize]| {
                for &at in emptied {
                    (world.get_mut::<ComponentHealth>(pools[at]).unwrap()).drain();
                }
                world.run_system_once(process_cookoffs).unwrap();
                world.run_system_once(kill_crew).unwrap();
                world.run_system_once(mark_dead_tanks).unwrap();
            };
            settle(&mut world, emptied);
            let record = TankKnockedOut {
                reason,
                shells_left,
            };
            assert_eq!(world.get::<TankKnockedOut>(tank), Some(&record));

            settle(&mut world, &[4]);
            assert!(world.get::<CookedOff>(pools[4]).is_some(), "it burst too");
            assert_eq!(world.get::<TankKnockedOut>(tank), Some(&record));
        }
    }

    /// The game's damage model: controls require complete staffing alternatives, independent
    /// of task contributors, coefficients and module condition. Drive relies on this distinction.
    #[test]
    fn control_authority_is_a_staffing_fact() {
        use super::{ControlStaffing, CrewStation};
        // Fixture: two required stations or one alternative operator.
        let staffing = ControlStaffing::Any(vec![
            vec![CrewStation::Driver, CrewStation::Commander],
            vec![CrewStation::Gunner],
        ]);
        assert!(!staffing.permits(&[CrewStation::Driver].into()));
        assert!(staffing.permits(&[CrewStation::Driver, CrewStation::Commander].into()));
        assert!(staffing.permits(&[CrewStation::Gunner].into()));
        assert!(!staffing.permits(&[].into()));
        assert!(ControlStaffing::NotRequired.permits(&[].into()));
    }

    /// The game's damage model: unavailable complete alternatives stay unavailable regardless of
    /// ordering. Task consumers cannot combine the available half of each path into one operator.
    #[test]
    fn unavailable_backup_members_stay_unavailable_under_permutation() {
        // Fixture: complementary unavailable dependencies on complete paths.
        let mut members = vec![
            (1.0, vec![Part::Driver, Part::Engine]),
            (1.0, vec![Part::Commander, Part::Transmission]),
        ];
        let quality = q(&[(Part::Driver, 1.0), (Part::Transmission, 1.0)]);
        for _ in 0..2 {
            let req = vec![Group::Graded(GradedGroup::Backup(members.clone()))];
            assert_eq!(evaluate(&req, &quality), 0.0);
            members.reverse();
        }
    }

    /// The game's damage model: each complete path supplies its coefficient times its parts;
    /// task consumers receive the best alternative or cooperative sum, bounded by other groups.
    #[test]
    fn graded_task_rates_combine_complete_member_work() {
        // Fixture coefficients and independent part qualities.
        let members = vec![
            (0.8, vec![Part::Driver, Part::Engine]),
            (0.5, vec![Part::Commander, Part::Transmission]),
        ];
        let quality = q(&[
            (Part::Driver, 0.6),
            (Part::Engine, 1.0),
            (Part::Commander, 1.0),
            (Part::Transmission, 0.5),
        ]);
        let first = members[0].0 * quality[&Part::Driver] * quality[&Part::Engine];
        let second = members[1].0 * quality[&Part::Commander] * quality[&Part::Transmission];
        let backup = Group::Graded(GradedGroup::Backup(members.clone()));
        let pool = Group::Graded(GradedGroup::Pool(members));
        assert_eq!(evaluate(&vec![backup.clone()], &quality), first.max(second));
        assert_eq!(
            evaluate(&vec![pool.clone()], &quality),
            (first + second).min(1.0)
        );
        assert_eq!(
            evaluate(&vec![backup, pool], &quality),
            first.max(second).min(first + second)
        );
    }

    /// The game's damage model: cooperative contributors cannot borrow one another's
    /// absent parts; task consumers rely on complete paths even when every contribution is zero.
    #[test]
    fn pool_does_not_splice_incomplete_members() {
        // Fixture: complementary unavailable dependencies on two complete paths.
        let req = vec![Group::Graded(GradedGroup::Pool(vec![
            (1.0, vec![Part::Driver, Part::Engine]),
            (1.0, vec![Part::Commander, Part::Transmission]),
        ]))];
        let quality = q(&[(Part::Commander, 1.0), (Part::Engine, 1.0)]);
        assert_eq!(evaluate(&req, &quality), 0.0);
    }

    #[test]
    fn single_groups_are_and_all_or_nothing() {
        // Fixture: three mandatory contributors.
        let req = vec![
            Group::Single(Part::Gunner),
            Group::Single(Part::Breech),
            Group::Single(Part::GunBarrel),
        ];
        let all = q(&[
            (Part::Gunner, 1.0),
            (Part::Breech, 1.0),
            (Part::GunBarrel, 1.0),
        ]);
        assert_eq!(evaluate(&req, &all), 1.0);
        // Drop the breech → capability gone (min across groups).
        let no_breech = q(&[(Part::Gunner, 1.0), (Part::GunBarrel, 1.0)]);
        assert_eq!(evaluate(&req, &no_breech), 0.0);
    }

    #[test]
    fn pool_is_capped_cooperative_sum() {
        // Two engines at 0.5 each: both → 1.0, one → 0.5, neither → 0.
        let req = vec![Group::Graded(GradedGroup::Pool(vec![
            (0.5, vec![Part::Engine]),
            (0.5, vec![Part::Transmission]), // stand-in for a second engine part
        ]))];
        assert_eq!(
            evaluate(&req, &q(&[(Part::Engine, 1.0), (Part::Transmission, 1.0)])),
            1.0
        );
        assert_eq!(evaluate(&req, &q(&[(Part::Engine, 1.0)])), 0.5);
        assert_eq!(evaluate(&req, &q(&[])), 0.0);

        // Two full-share members (firing circuit): any one → 1.0, both → still 1.0 (capped).
        let req = vec![Group::Graded(GradedGroup::Pool(vec![
            (1.0, vec![Part::Breech]),
            (1.0, vec![Part::GunBarrel]),
        ]))];
        assert_eq!(evaluate(&req, &q(&[(Part::Breech, 1.0)])), 1.0);
        assert_eq!(
            evaluate(&req, &q(&[(Part::Breech, 1.0), (Part::GunBarrel, 1.0)])),
            1.0
        );
    }

    #[test]
    fn backup_takes_the_best_path() {
        // Powered (1.0, [TraverseMotor stand-in]) vs hand-crank (0.1, []).
        let req = vec![Group::Graded(GradedGroup::Backup(vec![
            (1.0, vec![Part::Engine]), // stand-in for a powered-drive part
            (0.1, vec![]),             // hand-crank: pure ceiling, no dependency
        ]))];
        // Powered up → 1.0.
        assert_eq!(evaluate(&req, &q(&[(Part::Engine, 1.0)])), 1.0);
        // Powered down → falls back to the 0.1 hand path (max, not sum).
        assert!((evaluate(&req, &q(&[])) - 0.1).abs() < 1e-6);
    }

    /// The player reads what they lose with a component. Fixture: a part of its own, two that share a task, a way
    /// and a worse one, and two ways as good. Mutants: a member of a pool forgotten, a stand-in at half the rate
    /// taken for as good, one as good taken for worse.
    #[test]
    fn a_tank_is_worse_without_what_nothing_replaces_in_full() {
        let backup = |stand_in: f32| {
            Group::Graded(GradedGroup::Backup(vec![
                (1.0, vec![Part::Gunner, Part::Breech]),
                (stand_in, vec![Part::BowGunner, Part::Breech]),
            ]))
        };
        let pool = GradedGroup::Pool(vec![
            (0.5, vec![Part::Loader]),
            (0.5, vec![Part::Commander]),
        ]);
        let task = vec![
            Group::Single(Part::Engine),
            Group::Graded(pool),
            backup(0.5),
        ];
        for part in [
            Part::Engine,
            Part::Loader,
            Part::Commander,
            Part::Breech,
            Part::Gunner,
        ] {
            assert!(is_worse_without(&task, part), "{part:?}");
        }
        for part in [Part::BowGunner, Part::Driver] {
            assert!(!is_worse_without(&task, part), "{part:?}");
        }
        assert!(!is_worse_without(&vec![backup(1.0)], Part::Gunner));
    }

    #[test]
    fn member_quality_multiplies_dependencies() {
        // A degraded part scales its member: coeff 1.0 × quality 0.6 = 0.6 (competence preview).
        let req = vec![Group::Graded(GradedGroup::Backup(vec![(
            1.0,
            vec![Part::Loader],
        )]))];
        assert!((evaluate(&req, &q(&[(Part::Loader, 0.6)])) - 0.6).abs() < 1e-6);
    }

    /// The game's damage model: within a tick each of the crew serves the first job that asks for
    /// them, a stand-in takes the next one at their own rate, and a module serves everyone. The
    /// loading law tells a job whose people are busy, which is dropped, from one whose people are
    /// out of action, which waits. Fixture: a loader the gunner stands in for at half the rate.
    #[test]
    fn each_of_the_crew_serves_one_job_a_tick() {
        let load = vec![
            Group::Graded(GradedGroup::Backup(vec![
                (0.5, vec![Part::Gunner]),
                (1.0, vec![Part::Loader]),
            ])),
            Group::Single(Part::Breech),
        ];
        let crew = q(&[
            (Part::Gunner, 1.0),
            (Part::Loader, 1.0),
            (Part::Breech, 1.0),
        ]);
        let mut at_work = CrewAtWork::new(|part| live_quality(&crew, part));
        let served: Vec<_> = (0..3).map(|_| at_work.serve(&load)).collect();
        assert_eq!(served, [Some(1.0), Some(0.5), None]);
        let bow = vec![Group::Single(Part::BowGunner)];
        assert_eq!(at_work.serve(&bow), Some(0.0), "out of action, not busy");
    }

    /// The game's damage model: a swap start from a player's command is refused by type when its
    /// ends name one station or a station the tank has no seat at, and otherwise names the two
    /// seats it exchanges. Fixture: a tank seating a Driver and a Gunner.
    #[test]
    fn a_swap_start_names_two_seats_or_its_refusal() {
        let mut world = World::new();
        let (driver, gunner) = (world.spawn_empty().id(), world.spawn_empty().id());
        let seat_of = |station| match station {
            CrewStation::Driver => Some(driver),
            CrewStation::Gunner => Some(gunner),
            _ => None,
        };
        use CrewStation::{Driver, Gunner, Loader};
        assert_eq!(swap_seats(Driver, Gunner, seat_of), Ok((driver, gunner)));
        assert_eq!(
            swap_seats(Gunner, Gunner, seat_of),
            Err(SwapRefusal::OneStation(Gunner))
        );
        assert_eq!(
            swap_seats(Driver, Loader, seat_of),
            Err(SwapRefusal::NoSeat(Loader))
        );
        assert_eq!(
            swap_seats(Loader, Driver, seat_of),
            Err(SwapRefusal::NoSeat(Loader))
        );
    }

    /// The game's damage model: commands resolve only the requesting tank's stations. Backfill
    /// relies on starts preserving an in-flight swap and cancellation removing only its owner.
    /// Sharing seats across owners, dropping a cancel, or replacing an in-flight swap fails here.
    #[test]
    fn swap_commands_keep_seats_and_pending_state_with_their_owner() {
        let mut app = App::new();
        app.add_systems(Update, apply_crew_swap_commands);
        let mut owners = Vec::new();
        // Fixture: two complete station pairs and one tank missing its requested second seat.
        for complete in [true, true, false] {
            let tank = app
                .world_mut()
                .spawn((
                    Tank,
                    TankCommand {
                        crew_swap: Some(CrewSwap::Start(CrewStation::Driver, CrewStation::Gunner)),
                        ..default()
                    },
                ))
                .id();
            let driver = app
                .world_mut()
                .spawn((CrewStation::Driver, VolumeOf(tank)))
                .id();
            let gunner = complete.then(|| {
                app.world_mut()
                    .spawn((CrewStation::Gunner, VolumeOf(tank)))
                    .id()
            });
            owners.push((tank, driver, gunner));
        }
        app.update();
        for &(tank, driver, gunner) in &owners {
            match gunner {
                Some(gunner) => {
                    let pending = app.world().get::<PendingSwap>(tank).unwrap();
                    assert_eq!((pending.a, pending.b), (driver, gunner));
                    assert_eq!(pending.remaining, crew_data().swap_secs.0);
                }
                None => assert!(app.world().get::<PendingSwap>(tank).is_none()),
            }
        }
        app.world_mut()
            .get_mut::<TankCommand>(owners[0].0)
            .unwrap()
            .crew_swap = Some(CrewSwap::Cancel);
        app.world_mut()
            .get_mut::<TankCommand>(owners[1].0)
            .unwrap()
            .crew_swap = Some(CrewSwap::Start(CrewStation::Gunner, CrewStation::Driver));
        app.world_mut()
            .get_mut::<TankCommand>(owners[2].0)
            .unwrap()
            .crew_swap = None;
        app.update();
        assert!(app.world().get::<PendingSwap>(owners[0].0).is_none());
        let (tank, driver, gunner) = owners[1];
        let pending = app.world().get::<PendingSwap>(tank).unwrap();
        assert_eq!((pending.a, Some(pending.b)), (driver, gunner));
        assert!(app.world().get::<PendingSwap>(owners[2].0).is_none());
    }

    fn physics_app() -> App {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            AssetPlugin::default(),
            crate::offline_physics(),
        ))
        .init_asset::<Mesh>()
        // Fixture simulation clock; no wall-clock measurement.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        crate::headless_test::finish_plugins(&mut app);
        app
    }

    struct DetachmentCase {
        tank: Entity,
        turret: Entity,
        mass: f32,
        p: Vec3,
        l: Vec3,
        p_scale: f32,
        l_scale: f32,
        at_rest: bool,
        hull: HullBody,
        hull_velocity: Vec3,
        turret_velocity: Vec3,
        spin: Vec3,
        turret_spin: Vec3,
    }

    /// The game's damage model: wreck physics must neither create mass nor lose carried momentum.
    /// Conservation holds at rest, plus the launch impulse about the fixed world origin. At every
    /// pose, each body keeps its material-point velocity and the hull keeps its admitted body.
    /// Keeping the vehicle body, recomputing the hull from live pose, dropping the centre shift,
    /// or mixing propagation and physics poses breaks the bodies the solver steps.
    #[test]
    fn detachment_conserves_mass_and_momentum_plus_the_stated_launch_impulse() {
        use avian3d::prelude::{Collider, ColliderDensity, Physics, PhysicsTime, RigidBody};
        use bevy::ecs::system::RunSystemOnce;

        let mut app = physics_app();
        app.world_mut().resource_mut::<Time<Physics>>().pause();
        // Fixture: distinct mass ratios, non-central assembly, full 3D poses and motion.
        let mut cases = Vec::new();
        let launch = cookoff_data();
        let ((lift, throw), (pitch, yaw)) = (launch.launch_velocity.0, launch.launch_spin.0);
        for (i, scale) in [0.7, 1.3, 2.1].into_iter().enumerate() {
            for angle in [0.0, 0.8, -1.4] {
                let mass = 20_000.0 * scale;
                let inertia = AngularInertia::from_shape(&Cuboid::new(5.0, 3.0, 7.0), mass);
                let old = Transform::from_xyz(i as f32 * 20.0, 2.0, -3.0)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, 0.2, -0.1));
                let current =
                    Transform::from_translation(old.translation + Vec3::new(0.4, -0.1, 0.3))
                        .with_rotation(old.rotation * Quat::from_rotation_z(0.15));
                let rest = Transform::from_xyz(0.5, 1.3, -0.4).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    -0.7,
                    0.1,
                    0.2,
                ));
                let ring = rest.with_rotation(rest.rotation * Quat::from_rotation_y(angle));
                let centre = Vec3::new(-0.1, 0.4, 0.2);
                let (linear, spin) = if i == 0 {
                    (Vec3::ZERO, Vec3::ZERO)
                } else {
                    (Vec3::new(4.0, -0.5, 7.0), Vec3::new(0.2, 0.9, -0.3))
                };
                let body = TurretBody {
                    centre_of_mass: Vec3::new(0.2, 0.1, -0.3),
                    ..cuboid_body(2300.0 * scale * scale, Cuboid::new(1.7, 1.2, 2.3))
                };
                let tank = app
                    .world_mut()
                    .spawn((
                        current,
                        Position(current.translation),
                        Rotation(current.rotation),
                        explicit_mass(mass, centre, inertia),
                        LinearVelocity(linear),
                        AngularVelocity(spin),
                        RigidBody::Dynamic,
                    ))
                    .id();
                // RigidBody's add hook seeds GlobalTransform from Transform. Recreate the
                // post-Writeback window only after that hook, so both propagated frames are old.
                app.world_mut()
                    .entity_mut(tank)
                    .insert(GlobalTransform::from(old));
                let turret = app
                    .world_mut()
                    .spawn((
                        Turret,
                        body,
                        ring,
                        GlobalTransform::from(old) * ring,
                        ChildOf(tank),
                    ))
                    .id();
                // Fixture colliders have their own density; NoAuto* must keep their contributions
                // out of both explicit bodies when collider membership and mass are recomputed.
                for owner in [tank, turret] {
                    app.world_mut().spawn((
                        Collider::cuboid(1.0, 1.0, 1.0),
                        ColliderDensity(900.0),
                        Transform::IDENTITY,
                        ChildOf(owner),
                    ));
                }
                link_rig(app.world_mut(), tank, turret, rest);
                let hull = *app.world().get::<HullBody>(tank).unwrap();
                // Exercise the owner collection with simultaneous emptied pools.
                for _ in 0..2 {
                    app.world_mut().spawn((VolumeOf(tank), CookedOff));
                }
                let pose = current * ring;
                let turret_centre = pose.transform_point(body.centre_of_mass);
                let impulse = body.mass * (*pose.up() * lift + *pose.forward() * throw);
                let spin_impulse = body
                    .angular_inertia
                    .tensor()
                    .rotated(pose.rotation)
                    .to_mat3()
                    * (*pose.right() * pitch + *pose.up() * yaw);
                let orbit_impulse = turret_centre.cross(impulse);
                let p = mass * linear;
                let spin_momentum = inertia.tensor().rotated(current.rotation).to_mat3() * spin;
                let vehicle_centre = current.transform_point(centre);
                let orbit_momentum = vehicle_centre.cross(p);
                cases.push(DetachmentCase {
                    tank,
                    turret,
                    mass,
                    p: p + impulse,
                    l: spin_momentum + orbit_momentum + spin_impulse + orbit_impulse,
                    p_scale: p.length() + impulse.length(),
                    l_scale: spin_momentum.length()
                        + orbit_momentum.length()
                        + spin_impulse.length()
                        + orbit_impulse.length(),
                    at_rest: angle == 0.0,
                    hull,
                    hull_velocity: linear
                        + spin.cross(current.transform_point(hull.properties().1) - vehicle_centre),
                    turret_velocity: linear
                        + spin.cross(turret_centre - vehicle_centre)
                        + impulse / body.mass,
                    spin,
                    turret_spin: spin + *pose.right() * pitch + *pose.up() * yaw,
                });
            }
        }
        app.world_mut()
            .run_system_once(launch_turrets_on_cookoff)
            .unwrap();
        for pass in 0..2 {
            for case in &cases {
                let (tank, turret, total_mass) = (case.tank, case.turret, case.mass);
                let world = app.world();
                let body = world.get::<TurretBody>(turret).unwrap();
                assert_eq!(world.get::<Mass>(turret).unwrap().0, body.mass);
                assert_eq!(
                    world.get::<CenterOfMass>(turret).unwrap().0,
                    body.centre_of_mass
                );
                assert_eq!(
                    *world.get::<AngularInertia>(turret).unwrap(),
                    body.angular_inertia
                );
                assert!(world.get::<LaunchedTurret>(turret).is_some());
                let (hull_mass, hull_centre, hull_inertia) = case.hull.properties();
                assert_eq!(world.get::<Mass>(tank).unwrap().0, hull_mass);
                assert_eq!(world.get::<CenterOfMass>(tank).unwrap().0, hull_centre);
                assert_eq!(*world.get::<AngularInertia>(tank).unwrap(), hull_inertia);
                // Resolution: f32 world-frame composition and GlobalTransform decomposition.
                for (entity, velocity, spin) in [
                    (tank, case.hull_velocity, case.spin),
                    (turret, case.turret_velocity, case.turret_spin),
                ] {
                    assert!(
                        (world.get::<LinearVelocity>(entity).unwrap().0 - velocity).length() < 1e-4
                    );
                    assert!(
                        (world.get::<AngularVelocity>(entity).unwrap().0 - spin).length() < 1e-4
                    );
                }
                let mut mass = 0.0;
                let (mut p, mut l) = (Vec3::ZERO, Vec3::ZERO);
                let (mut p_scale, mut l_scale) = (0.0, 0.0);
                for entity in [tank, turret] {
                    // Read the solver-facing properties: updating only the authored components
                    // would pass a bookkeeping test while Avian still steps the wrong body.
                    let m = world.get::<ComputedMass>(entity).unwrap().value();
                    let c = world.get::<ComputedCenterOfMass>(entity).unwrap().0;
                    let inertia = *world.get::<ComputedAngularInertia>(entity).unwrap();
                    let rotation = world.get::<Rotation>(entity).unwrap().0;
                    let centre = world.get::<Position>(entity).unwrap().0 + rotation * c;
                    let momentum = m * world.get::<LinearVelocity>(entity).unwrap().0;
                    mass += m;
                    p += momentum;
                    let spin_momentum = inertia.rotated(rotation).tensor().to_mat3()
                        * world.get::<AngularVelocity>(entity).unwrap().0;
                    let orbit_momentum = centre.cross(momentum);
                    l += spin_momentum + orbit_momentum;
                    p_scale += momentum.length();
                    l_scale += spin_momentum.length() + orbit_momentum.length();
                }
                // Resolution: absolute floor (kg, kg m/s, kg m²/s respectively) plus relative
                // f32 allowance for subtraction, diagonalization and inverse-tensor storage.
                // Summand magnitudes preserve the allowance through momentum cancellation.
                assert!(
                    (mass - total_mass).abs() <= 1e-5 + (mass.abs() + total_mass.abs()) * 1e-5,
                    "mass pass {pass}"
                );
                if case.at_rest {
                    assert!(
                        (p - case.p).length() <= 1e-5 + (case.p_scale + p_scale) * 1e-5,
                        "linear pass {pass}: {p:?} vs {:?}",
                        case.p
                    );
                    assert!(
                        (l - case.l).length() <= 1e-5 + (case.l_scale + l_scale) * 1e-5,
                        "angular pass {pass}: {l:?} vs {:?}",
                        case.l
                    );
                }
            }
            if pass == 0 {
                // The fork's real Prepare pass recomputes changed mass properties; paused physics
                // leaves poses/motion fixed so this checks that it preserves the same split.
                app.world_mut().run_schedule(FixedPostUpdate);
            }
        }
        // A different pool empties after the assembly left. It cannot subtract that body again.
        let before: Vec<_> = cases
            .iter()
            .map(|case| app.world().get::<Mass>(case.tank).unwrap().0)
            .collect();
        for despawn in [false, true] {
            for case in &cases {
                let (tank, turret) = (case.tank, case.turret);
                if despawn {
                    app.world_mut().despawn(turret);
                }
                app.world_mut().spawn((VolumeOf(tank), CookedOff));
            }
            app.world_mut()
                .run_system_once(launch_turrets_on_cookoff)
                .unwrap();
            for (case, before) in cases.iter().zip(&before) {
                assert_eq!(app.world().get::<Mass>(case.tank).unwrap().0, *before);
            }
        }
    }

    /// The game's damage model: from the launch on, each of the turret's colliders stands in it where
    /// it did. Avian places one under its new body by both world poses, and the server composes none
    /// (`crate::server_plugin_floor`): a collider launched at the pose of its spawn stands back there
    /// until physics next prepares.
    /// FIXTURE: a tank that drove and turned since it spawned, and a box on a tilted mount.
    #[test]
    fn a_launched_turret_takes_its_colliders_along() {
        use avian3d::prelude::{Collider, ColliderTransform, RigidBody};
        use bevy::ecs::system::RunSystemOnce;
        let mut app = physics_app();
        let world = app.world_mut();
        let tank = world
            .spawn((hull(), Transform::IDENTITY, RigidBody::Static))
            .id();
        let turret = turret_on(world, tank);
        let mount = Transform::from_xyz(0.1, 0.3, -1.2).with_rotation(Quat::from_rotation_x(0.2));
        let place = Transform::from_xyz(0.0, 0.2, -0.4);
        let mounted = world.spawn((mount, ChildOf(turret))).id();
        let armour = world
            .spawn((Collider::cuboid(1.0, 0.5, 1.0), place, ChildOf(mounted)))
            .id();
        world.entity_mut(tank).insert((
            Position(Vec3::new(40.0, 1.0, -7.0)),
            Rotation(Quat::from_rotation_y(0.8)),
        ));
        world.spawn((VolumeOf(tank), CookedOff));
        world.run_system_once(launch_turrets_on_cookoff).unwrap();

        let stands = world.get::<ColliderTransform>(armour).unwrap();
        let expected = mount * place;
        // Resolution: f32 poses some 40 m out.
        assert!(
            stands.translation.distance(expected.translation) < 1e-4
                && stands.rotation.dot(expected.rotation).abs() > 1.0 - 1e-6,
            "the box stands at {stands:?} in its turret, not at {expected:?}"
        );
    }

    /// The game's damage model: fixture full-vehicle properties and stationary motion.
    fn hull() -> impl Bundle {
        (
            Position(Vec3::ZERO),
            Rotation::IDENTITY,
            explicit_mass(
                10_000.0,
                Vec3::new(0.0, 0.5, 0.3),
                AngularInertia::new(Vec3::new(40_000.0, 50_000.0, 60_000.0)),
            ),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
        )
    }

    /// The game's damage model: a mounted fixture assembly at the root's origin.
    fn turret_on(world: &mut World, tank: Entity) -> Entity {
        let turret = world
            .spawn((
                Turret,
                TurretBody {
                    mass: 1234.0,
                    angular_inertia: AngularInertia::new(Vec3::new(700.0, 900.0, 1100.0)),
                    centre_of_mass: Vec3::new(0.1, 0.4, -0.2),
                },
                ChildOf(tank),
                Transform::IDENTITY,
            ))
            .id();
        link_rig(world, tank, turret, Transform::IDENTITY);
        turret
    }

    fn link_rig(world: &mut World, tank: Entity, turret: Entity, rest: Transform) {
        let body = HullBody::new(
            "fixture.tank.ron",
            world.get::<Mass>(tank).unwrap().0,
            world.get::<CenterOfMass>(tank).unwrap().0,
            *world.get::<AngularInertia>(tank).unwrap(),
            *world.get::<TurretBody>(turret).unwrap(),
            rest,
        );
        world.entity_mut(tank).insert(body);
        world.entity_mut(tank).insert(Rig {
            hull: tank,
            turret,
            gunner_yaw: turret,
            gun: turret,
            muzzle: turret,
        });
    }

    /// The game's damage model: a mounted assembly cannot lose required construction data.
    /// This is a composition bug, not the named state of an assembly that has already left.
    #[test]
    #[should_panic(expected = "a mounted assembly has Turret and TurretBody")]
    fn a_mounted_assembly_missing_body_data_panics() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = physics_app();
        let world = app.world_mut();
        let tank = world.spawn(hull()).id();
        let turret = turret_on(world, tank);
        world.entity_mut(turret).remove::<TurretBody>();
        world.spawn((VolumeOf(tank), CookedOff));
        world.run_system_once(launch_turrets_on_cookoff).unwrap();
    }

    /// The game's damage model: a uniform cuboid fixture centred on its node.
    fn cuboid_body(mass: f32, shape: Cuboid) -> TurretBody {
        TurretBody {
            mass,
            angular_inertia: AngularInertia::from_shape(&shape, mass),
            centre_of_mass: Vec3::ZERO,
        }
    }

    /// The game's damage model: detachment preserves each collider's contact law. Wreck physics
    /// relies on frictional assemblies resting where a frictionless control keeps sliding.
    /// This is a class fixture, not a check of shipped materials or proxy construction.
    /// Fixture: box bodies, a twenty-degree slope, friction above tan(slope), and a fixed settling
    /// horizon and launch motion. Removing friction at detachment fails the resting body;
    /// disabling motion fails the control. Rest allows one unresolved gravity substep's motion.
    #[test]
    fn a_launched_turret_comes_to_rest_on_a_slope() {
        use avian3d::prelude::{
            Collider, CollisionLayers, Gravity, LayerMask, RigidBody, Substeps,
        };
        let mut app = physics_app();
        app.add_systems(Update, launch_turrets_on_cookoff);

        let slope = Quat::from_rotation_x(20f32.to_radians());
        let ground = crate::substances::contact_friction(0.8);
        let gripping = crate::substances::contact_friction(0.8);
        assert!(gripping.combine(ground).dynamic_coefficient > 20f32.to_radians().tan());
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(2000.0, 1.0, 2000.0),
            Transform::from_rotation(slope).with_translation(slope * Vec3::new(0.0, -0.5, 0.0)),
            ground,
        ));
        let mut turrets = Vec::new();
        let frictionless = crate::substances::contact_friction(0.0);
        let rest = Transform::from_xyz(0.0, 0.5, 0.0);
        let (width, height, depth) = (2.0, 1.0, 2.0); // Fixture box dimensions (m).
        for (i, friction) in [gripping, frictionless].into_iter().enumerate() {
            let tank = app
                .world_mut()
                .spawn((
                    Transform::from_rotation(slope)
                        .with_translation(slope * Vec3::new(100.0 * i as f32, 1.0, 0.0)),
                    RigidBody::Static,
                    explicit_mass(
                        10_000.0,
                        Vec3::ZERO,
                        AngularInertia::new(Vec3::splat(50_000.0)),
                    ),
                ))
                .id();
            let turret = app
                .world_mut()
                .spawn((
                    Turret,
                    cuboid_body(1000.0, Cuboid::new(width, height, depth)),
                    rest,
                    ChildOf(tank),
                ))
                .id();
            app.world_mut().spawn((
                ChildOf(turret),
                Collider::cuboid(width, height, depth),
                CollisionLayers::new([crate::Layer::Vehicle], LayerMask::ALL),
                friction,
            ));
            link_rig(app.world_mut(), tank, turret, rest);
            turrets.push((tank, turret));
        }
        for _ in 0..4 {
            app.update();
        }
        for &(tank, ..) in &turrets {
            app.world_mut().spawn((VolumeOf(tank), CookedOff));
        }
        app.update();
        // Fixture: a gentle release, 2 m/s along the slope normal, with no spin. The contact
        // comparison owns this motion; shipped cook-off increments may change independently.
        for &(_, turret) in &turrets {
            assert!(app.world().get::<LaunchedTurret>(turret).is_some());
            *app.world_mut().get_mut::<LinearVelocity>(turret).unwrap() =
                LinearVelocity(slope * Vec3::Y * 2.0);
            *app.world_mut().get_mut::<AngularVelocity>(turret).unwrap() = AngularVelocity::ZERO;
        }
        for _ in 0..1900 {
            app.update();
        }
        // DERIVED: |v| + radius * |omega| bounds every box point's speed. Resolution: allow
        // one unconstrained gravity kick per solver substep, independent of sleeping policy.
        let radius = Vec3::new(width, height, depth).length() / 2.0;
        let rest_tolerance = app.world().resource::<Gravity>().0.length()
            * app.world().resource::<Time<Substeps>>().delta_secs();
        let motion = |app: &App, turret: Entity| {
            app.world()
                .get::<LinearVelocity>(turret)
                .unwrap()
                .0
                .length()
                + radius
                    * app
                        .world()
                        .get::<AngularVelocity>(turret)
                        .unwrap()
                        .0
                        .length()
        };
        let launched = motion(&app, turrets[0].1);
        let control = motion(&app, turrets[1].1);
        println!(
            "game wreck fixture on slope: gripping {launched} m/s, frictionless {control} m/s"
        );
        assert!(
            launched <= rest_tolerance,
            "the gripping assembly must rest, got {launched} m/s"
        );
        assert!(
            control > rest_tolerance,
            "the frictionless control must keep sliding, got {control} m/s"
        );
    }

    /// The game's damage model: launched armour reaches the world at bit-exact unit scale,
    /// whatever pose the tank and turret were in. The collector refuses armour at any other scale
    /// (`ballistics::collect`), and avian composes each collider's scale from its root's
    /// `Transform` (`ColliderTransform`). Decomposing a rotated world matrix can perturb a unit
    /// scale, so a turret whose scale is read back out of it fails closed every round that meets
    /// it.
    ///
    /// FIXTURE DATA: sixteen poses, at least one of whose world matrix decomposes off 1 (asserted,
    /// so the test cannot pass vacuously).
    #[test]
    fn a_launched_turret_keeps_its_armour_at_unit_scale() {
        use avian3d::prelude::{Collider, RigidBody};
        let mut app = physics_app();
        app.add_systems(Update, launch_turrets_on_cookoff);

        let mut tanks = Vec::new();
        let mut armour = Vec::new();
        let mut decomposes_off_one = false;
        for i in 0..16 {
            let i = i as f32;
            let hull = Transform::from_xyz(20.0 * i, 0.0, 0.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                0.37 * i,
                0.05 * i,
                -0.03 * i,
            ));
            let ring =
                Transform::from_xyz(0.0, 1.5, 0.3).with_rotation(Quat::from_rotation_y(0.2 * i));
            decomposes_off_one |= (GlobalTransform::from(hull) * ring)
                .compute_transform()
                .scale
                .to_array()
                .map(f32::to_bits)
                != [1.0f32.to_bits(); 3];
            let tank = app
                .world_mut()
                .spawn((
                    hull,
                    RigidBody::Static,
                    explicit_mass(
                        10_000.0,
                        Vec3::ZERO,
                        AngularInertia::new(Vec3::splat(50_000.0)),
                    ),
                ))
                .id();
            let turret = app
                .world_mut()
                .spawn((
                    Turret,
                    cuboid_body(1000.0, Cuboid::from_length(1.0)),
                    ring,
                    ChildOf(tank),
                ))
                .id();
            link_rig(app.world_mut(), tank, turret, ring);
            armour.push(
                app.world_mut()
                    .spawn((
                        Collider::cuboid(1.0, 0.5, 1.0),
                        Transform::IDENTITY,
                        ChildOf(turret),
                    ))
                    .id(),
            );
            tanks.push(tank);
        }
        assert!(
            decomposes_off_one,
            "no fixture pose decomposes off a unit scale, so nothing here is tested"
        );
        // The world matrices are propagated before anything cooks off.
        for _ in 0..4 {
            app.update();
        }
        for &tank in &tanks {
            app.world_mut().spawn((VolumeOf(tank), CookedOff));
        }
        for _ in 0..4 {
            app.update();
        }
        for collider in armour {
            let parent = app.world().get::<ChildOf>(collider).unwrap().parent();
            assert!(app.world().get::<LaunchedTurret>(parent).is_some());
            let scale = app.world().get::<Collider>(collider).unwrap().scale();
            assert_eq!(
                scale.to_array().map(f32::to_bits),
                [1.0f32.to_bits(); 3],
                "a launched turret's armour reached the world at scale {scale:?}"
            );
        }
    }
}
