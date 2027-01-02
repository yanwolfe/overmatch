//! Per-tank spec sheets as RON data assets (ADR-0010). The Blender model owns geometry and
//! spatial anchors; this owns the tuning numbers — mass + inertia, track powertrain/suspension, servo
//! configs — that differ per tank and per year of it. [`versions`] reads a `.tank.ron` file into one
//! [`TankSpec`] a year, in the same values the sim reads (`Mass`, `ForceParams`, `ServoSpec`), so
//! values stay plain-text, git-diffable, and separate from Blender. There are **no code defaults**
//! (ADR-0011): a competitive sim never runs on guessed stats. A sheet is read once, into its tank's
//! [`Kind`](crate::kind::Kind)s, before any schedule runs.

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroU32;

use crate::checked::{Amount, Positive};
use crate::damage::{
    Capability, ControlStaffing, CrewStation, FunctionRole, GradedGroup, Group, Member,
    ModuleSupply, Part, Requirement,
};
use crate::guns::{GunRegistry, Mechanism};
use crate::keyed_map::KeyedMap;
use crate::provenance::Sourced;
use crate::sim_tick::{SIM_STEP, StepInterval, TickSpan};
use crate::tank::ServoSpec;
use crate::tank::loading::{PlaceGroup, Racks, Refill};
use crate::tank::shell_load::LoadFault;
use crate::track::transmission::{DriveMount, SteeringSpec, TransmissionParams, refused};

pub(crate) mod versions;

/// One declared armour node, keyed by model node name in [`TankSpec::volumes`]: main armour, external
/// armour, or a component with its facets.
///
/// **Membership is the declaration, behaviour is RON facets** (design
/// `armor-penetration-and-damage.md` §12). A node marches iff it is a key of that map; the material
/// a node wears never decides membership, it supplies the resistance of a declared one. The map is
/// the one home of the fact, so a node cannot be declared twice or in two roles.
///
/// Authored as one record: `(main: true)` is main armour, `(external: true)` is external armour,
/// `(hp: …, crew: …, function: …, supply: …)` is a component, and `(part_of: "…")` more of the
/// component it names. An entry that is more than one of these, or none, fails to parse
/// ([`VolumeEntry`]); so does a `function` without its `supply`, or a `supply` without a `function`.
#[derive(Deserialize, Clone)]
#[serde(try_from = "VolumeEntry")]
pub enum VolumeSpec {
    /// Main armour: resists a round and carries no facet. The pen cam's shot verdict counts
    /// perforating it.
    MainArmour,
    /// A component: the HP pool that makes the volume damageable, and its consequence facets.
    Component(ComponentSpec),
    /// Armour outside the main armour — skirts, screens, stand-off plates, appliqué, road wheels,
    /// tracks. It resists like any armour; the pen cam's shot verdict does not count perforating
    /// it. Spawned as `ballistics::ExternalArmour`.
    External,
    /// More of a component, on a node that moves apart from it, as a breech block does. What a
    /// round does to it is done to the component named, whose HP pool and facets are the only ones
    /// ([`TankSpec::volume_on`]).
    PartOf(String),
}

impl VolumeSpec {
    /// The component facets, or `None` for main and external armour and for more of a component.
    pub fn component(&self) -> Option<&ComponentSpec> {
        match self {
            Self::Component(component) => Some(component),
            Self::MainArmour | Self::External | Self::PartOf(_) => None,
        }
    }
}

/// The record a [`VolumeSpec`] is authored as.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VolumeEntry {
    #[serde(default)]
    main: bool,
    #[serde(default)]
    external: bool,
    #[serde(default, deserialize_with = "present")]
    hp: Option<u32>,
    #[serde(default)]
    crew: Option<CrewStation>,
    #[serde(default)]
    function: Option<FunctionRole>,
    #[serde(default)]
    supply: Option<ModuleSupply>,
    #[serde(default)]
    part_of: Option<String>,
}

/// A map keyed by node, refusing one declared twice: a node has exactly one role.
fn unique_nodes<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<HashMap<String, T>, D::Error> {
    KeyedMap::<T>::deserialize(deserializer).map(|nodes| nodes.0.into_iter().collect())
}

/// A field authored as a bare value, absent when not authored.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(deserializer).map(Some)
}

const ARMOUR_WITH_FACETS: &str = "a main or external armour volume carries no component facet (hp, \
     crew, function) and is not both: a volume is main armour, external armour or a component";
const COMPONENT_WITHOUT_HP: &str = "a component volume needs an hp pool; main armour is \
     `(main: true)` and external armour is `(external: true)`";
const FUNCTION_WITHOUT_SUPPLY: &str = "a function volume declares what its HP pool supplies: \
     `supply: Held` (its held share) or `supply: Whole` (all of it until knocked out)";
const SUPPLY_WITHOUT_FUNCTION: &str = "a `supply` belongs to a function volume; add its \
     `function` or remove the `supply`";
const PART_WITH_FACETS: &str = "a volume that is `part_of` another states nothing else: its HP pool \
     and its facets are those of the volume it names";
const CREW_WITH_HP: &str = "a crew station authors no hp: every crew station of every tank has \
     the one shared crew pool (`crew_hp` in assets/ballistics/box_classes.ron)";

impl TryFrom<VolumeEntry> for VolumeSpec {
    type Error = String;

    /// A crew station's pool is the shared crew pool, filled in here; every other component's is
    /// the one its entry authors.
    fn try_from(entry: VolumeEntry) -> Result<Self, String> {
        let facets = entry.crew.is_some() || entry.function.is_some() || entry.supply.is_some();
        if let Some(whole) = entry.part_of {
            return if entry.main || entry.external || entry.hp.is_some() || facets {
                Err(PART_WITH_FACETS.into())
            } else {
                Ok(Self::PartOf(whole))
            };
        }
        let hp = match (entry.main, entry.external, entry.hp, entry.crew) {
            (true, false, None, _) if !facets => return Ok(Self::MainArmour),
            (false, true, None, _) if !facets => return Ok(Self::External),
            (true, ..) | (_, true, ..) => return Err(ARMOUR_WITH_FACETS.into()),
            (false, false, Some(_), Some(_)) => return Err(CREW_WITH_HP.into()),
            (false, false, None, Some(_)) => {
                crate::ballistics::box_classes::BoxClasses::shipped().crew_hp()
            }
            (false, false, Some(hp), None) => hp,
            (false, false, None, None) => return Err(COMPONENT_WITHOUT_HP.into()),
        };
        let function = match (entry.function, entry.supply) {
            (Some(role), Some(supply)) => Some(ModuleFunction { role, supply }),
            (None, None) => None,
            (Some(_), None) => return Err(FUNCTION_WITHOUT_SUPPLY.into()),
            (None, Some(_)) => return Err(SUPPLY_WITHOUT_FUNCTION.into()),
        };
        Ok(Self::Component(ComponentSpec {
            hp,
            crew: entry.crew,
            function,
        }))
    }
}

/// One COMPONENT's facets. **Composition over a `kind` enum**: "is it crew?" means "does it have
/// the crew facet?", and a future consequence adds another optional field, never a central enum.
///
/// `material_factor` is GONE (slice 3): the numbers moved from per-node RON to the one substance
/// registry, keyed by the material datablock name the model already carries. "No numbers in the
/// model" survives — a plate's resistance is now a property of what it is made of, stated once.
#[derive(Clone)]
pub struct ComponentSpec {
    /// HP pool, in whole HP points. A hard box's line dose and a bounce's shock convert at the one
    /// energy-to-HP rate, `ballistics::energy_dose::joules_per_hp`; a field's deposit at its
    /// mechanism's unit, `ballistics::spall_cone::FieldUnit`; a crew station's chord dose (chord ×
    /// the round's crew line rate) at `ballistics::HP_PER_REFERENCE_MM`, 0.1 reference-mm a point. A
    /// crew station's pool is the shared crew pool (`ballistics::box_classes::BoxClasses::crew_hp`),
    /// never authored in a tank file; every other component's is authored. The consequences of the
    /// pool emptying come from the facets below.
    pub hp: u32,
    /// Crew station served by this volume.
    pub crew: Option<CrewStation>,
    /// Repairable capability served by this module, and what its HP pool supplies.
    pub function: Option<ModuleFunction>,
}

/// A module's function and how its HP pool sets what it supplies its consumers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModuleFunction {
    pub role: FunctionRole,
    pub supply: ModuleSupply,
}

/// One roadwheel station. The declaration ORDER is load-bearing: it is the `WheelIndex` slot order
/// both wire ends derive.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct RoadwheelSpec {
    /// The wheel's node, its origin on the axle at rest.
    pub node: String,
    /// The node of the arm the wheel swings on, its origin the pivot. Only the pivot's height and
    /// fore-and-aft place count; the arm's length and rest angle follow from the axle's.
    pub arm: String,
    pub side: crate::tank::TrackSide,
    /// The station's physical tread, independent of decorative view vertices.
    pub tread: WheelTread,
    /// Axial moment of the complete rotating station assembly (kg m^2), including every
    /// disc at this axle. DERIVED belt contribution: this moment / tread.radius^2.
    pub(crate) spin_inertia_kgm2: Sourced<f32>,
}

/// The sheet fields that name a road wheel's nodes, by its row in `roadwheels`, as a finding quotes
/// them.
impl RoadwheelSpec {
    pub(crate) fn node_field(row: usize) -> String {
        format!("roadwheels[{row}].node")
    }

    pub(crate) fn arm_field(row: usize) -> String {
        format!("roadwheels[{row}].arm")
    }
}

/// A wheel's contact circle and the lateral spans of its tread, relative to its authored axle.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WheelTread {
    pub radius: f32,
    pub spans: Vec<(f32, f32)>,
}

/// A scalar construction fact for each track side.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SideValues {
    pub left: f32,
    pub right: f32,
}

impl SideValues {
    pub(crate) fn get(self, side: crate::track::side::Side) -> f32 {
        match side {
            crate::track::side::Side::Left => self.left,
            crate::track::side::Side::Right => self.right,
        }
    }
}

/// One collision-proxy node and the substance (`assets/materials/materials.ron`) it is of: the row
/// whose friction its convex hulls carry from spawn, on the hull or on a launched turret alike.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ColliderSpec {
    pub node: String,
    pub substance: String,
}

/// Which fire input a weapon answers to (design: LMB = the main gun, Spacebar = the MGs). Pure fire
/// routing — it has *no* bearing on aiming or traverse (servos are weapon-agnostic). The `Primary`
/// weapon supplies `Rig.muzzle`; [`GunnerSpec`] selects the aim handles.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Primary,
    Secondary,
}

/// A projectile's nose geometry, parameters in calibres. [`Self::factor`] derives `N`, the
/// frictionless nose factor of the cavity-expansion form with the inertia constant taken as 1, in
/// `(0, 1]`. The round registry ([`crate::rounds`]) rejects a parameter outside its variant's range.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub enum NoseShape {
    /// Tangent ogive of `crh` calibre-radius-head, `crh ≥ 0.5` (0.5 is a hemisphere).
    Ogive { crh: f32 },
    /// Cone of `length_calibres` length, `> 0`.
    Cone { length_calibres: f32 },
    /// Spherical cap of `radius_calibres` radius, `≥ 0.5` (0.5 is a hemisphere).
    Cap { radius_calibres: f32 },
    /// Flat face.
    Flat,
}

impl NoseShape {
    /// The nose factor `N`: ogive `(8ψ − 1) / (24ψ²)`, cone `1 / (1 + 4φ²)`, cap `1 − 1 / (8φ²)`,
    /// flat `1`. Evaluated in f64 and cast once: the squares leave f32's range for a parameter
    /// past ~1e19, where the factor itself is still representable. The round registry rejects a factor
    /// the cast leaves subnormal or zero.
    pub fn factor(self) -> f32 {
        self.factor_f64() as f32
    }

    /// [`Self::factor`] before its cast, for a law that combines the factor with other terms in
    /// f64 and casts its own result once (the drag form, `ballistics::DragLaw::form`).
    pub(crate) const fn factor_f64(self) -> f64 {
        match self {
            Self::Ogive { crh } => {
                let crh = crh as f64;
                (8.0 * crh - 1.0) / (24.0 * crh * crh)
            }
            Self::Cone { length_calibres } => {
                let length = length_calibres as f64;
                1.0 / (1.0 + 4.0 * length * length)
            }
            Self::Cap { radius_calibres } => {
                let radius = radius_calibres as f64;
                1.0 - 1.0 / (8.0 * radius * radius)
            }
            Self::Flat => 1.0,
        }
    }

    /// The variant's parameter and whether it lies in the variant's range, or `None` for `Flat`.
    pub(crate) fn parameter(self) -> Option<(&'static str, f32, bool)> {
        match self {
            Self::Ogive { crh } => Some(("Ogive.crh (≥ 0.5)", crh, crh.is_finite() && crh >= 0.5)),
            Self::Cone { length_calibres } => Some((
                "Cone.length_calibres (> 0)",
                length_calibres,
                length_calibres.is_finite() && length_calibres > 0.0,
            )),
            Self::Cap { radius_calibres } => Some((
                "Cap.radius_calibres (≥ 0.5)",
                radius_calibres,
                radius_calibres.is_finite() && radius_calibres >= 0.5,
            )),
            Self::Flat => None,
        }
    }
}

/// A mount's half of its fire *mechanism*: its shells and the places they lie in, or that it is fed
/// from the tank's belts. An enum, not optional fields on `WeaponSpec`, so invalid combos are
/// unrepresentable (ADR-0010/0011): a machine gun cannot author shells of its own, a main gun cannot
/// omit them. Its family is the mount's gun's [`Mechanism`], which carries the cyclic rate;
/// [`WeaponSpecFile::feed`] joins the two.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) enum FireMode {
    /// One round per trigger *edge* (the click), then a load by hand from one of the tank's places
    /// ([`crate::tank::loading`]).
    Single {
        /// The rounds the tank carries for this mount, in the order of their number keys, each fired
        /// from the mount's gun. The first is the default: the one the weapon spawns loaded with.
        /// [`WeaponSpec::checked`] owns what is refused.
        stowage: Vec<StowageEntry>,
        shell: ShellBody,
        /// The groups of places, the fastest to load from first: the first is the ready one.
        places: Vec<PlacesFile>,
        /// Who moves shells from further back into the first group; authored exactly when there
        /// is a further group.
        #[serde(default)]
        refill: Option<RefillFile>,
        /// Left out when the model has the block in one piece with its breech.
        #[serde(default)]
        block: Option<BlockSpec>,
    },
    /// Belt-fed fire on a held trigger *level*, at the gun's cyclic rate, off one of the tank's
    /// belts at a time ([`BeltSpec`]).
    Automatic {
        /// To put another belt on, by the mount's `load` requirement at the full rate.
        change_secs: Sourced<f64>,
    },
}

/// What a unit of a belt-fed gun's rounds comes in, and so what the crew does to put one on.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) enum HeldIn {
    /// Lifted off the gun whole, and the next pushed on.
    Drum,
    /// Hung on the gun, whose cover opens to lay the belt in.
    Bag,
}

/// What a tank's machine guns fire: units of one round, all of them shared, wherever they lie
/// ([`crate::tank::loading::WeaponGate::spare`]).
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BeltSpec {
    /// A key of the round registry (`assets/rounds/`) that every belt-fed mount's gun chambers.
    pub round: String,
    /// The rounds of one unit: what the crew puts on a gun at once.
    pub(crate) unit: Sourced<std::num::NonZeroU16>,
    pub(crate) held_in: Sourced<HeldIn>,
    /// The units carried beside the one on each gun, however many guns.
    pub(crate) spare: Sourced<u16>,
    /// One round in this many traces, `0` = none (`shooting::tracer_round`). NOT a VFX knob: real
    /// belts are loaded e.g. four ball, one tracer.
    pub(crate) tracer_every: Sourced<u32>,
}

impl BeltSpec {
    fn unit(&self) -> u32 {
        u32::from(self.unit.0.get())
    }
}

/// The game's damage model: the body a round meets where a shell of the gun lies, whatever its kind:
/// straight, and as long as its place.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShellBody {
    /// In metres.
    pub(crate) radius: Sourced<Positive>,
    /// A key of `assets/materials/materials.ron` whose row is hard matter.
    pub(crate) substance: String,
}

/// A place for one shell, numbered as [`PlaceGroup`] says.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ShellPlace {
    /// The model's node that carries it.
    pub(crate) on: String,
    /// The shell's base on that node, and its length along X.
    pub(crate) stands: Transform,
    /// In metres.
    pub(crate) long: f32,
}

/// Places on one of the model's nodes.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct RackFile {
    on: String,
    /// Where the shell's base and its nose are in each, in metres on that node.
    places: Vec<(Vec3, Vec3)>,
}

impl RackFile {
    fn places(&self) -> impl Iterator<Item = Result<ShellPlace, String>> {
        self.places.iter().map(|&(base, nose)| {
            let (along, long) = Dir3::new_and_length(nose - base).map_err(|_| {
                format!(
                    "a place on {:?} has its base at {base} and its nose at {nose} — a shell lies \
                     from the one to the other, some way off",
                    self.on
                )
            })?;
            Ok(ShellPlace {
                on: self.on.clone(),
                stands: Transform::from_translation(base)
                    .with_rotation(Quat::from_rotation_arc(Vec3::X, *along)),
                long,
            })
        })
    }
}

/// A group of places that share a load time.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlacesFile {
    /// Its places in the order they fill: the group empties from the end.
    racks: Sourced<Vec<RackFile>>,
    /// From here into the gun, by the mount's `load` requirement at the full rate.
    load_secs: Sourced<f64>,
}

/// The block that shuts a gun's breech while a shell lies in it.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct BlockSpec {
    /// Its node, which the model has where the block stands shut.
    pub node: String,
    /// How far from there it stands open, in metres in the frame of the node's parent.
    pub(crate) opens: Sourced<Vec3>,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct RefillFile {
    /// For one shell.
    secs: Sourced<f64>,
    by: Requirement,
}

/// What the fire system runs: a mount's [`Feed`] joined with the tank's belts
/// ([`TankSpec::fire_cycle`]).
#[derive(Clone, PartialEq, Debug)]
pub enum FireCycle {
    /// [`FireMode::Single`]: one round per trigger edge. Every round traces (its visual is the
    /// shell scene, not a streak).
    Single(Racks),
    /// [`FireMode::Automatic`]: one round every `cyclic`, pure mechanism, NEVER crew-gated (a
    /// knocked-out loader does not slow a working action); `unit` rounds on a whole belt, which the
    /// crew needs `change` to put on.
    Automatic {
        cyclic: StepInterval,
        change: TickSpan,
        unit: u32,
        tracer_every: u32,
    },
}

impl FireCycle {
    pub fn mechanism(&self) -> FireMechanism {
        match self {
            Self::Single(_) => FireMechanism::Single,
            Self::Automatic { .. } => FireMechanism::Automatic,
        }
    }

    /// The least time between two rounds: a load from the ready places, or the cyclic interval.
    pub fn least_interval(&self) -> std::time::Duration {
        match self {
            Self::Single(racks) => SIM_STEP.timestep * racks.groups()[0].load.raw(),
            Self::Automatic { cyclic, .. } => cyclic.duration(),
        }
    }
}

/// One round a mount stows: its key and how many the tank carries for the mount.
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StowageEntry {
    /// A key of the round registry (`assets/rounds/`) that the mount's gun chambers.
    pub round: String,
    /// Rounds carried in the usual load, at least one.
    pub(crate) count: Sourced<u16>,
    /// How many of the tank's places take this round; left out when all of them do.
    #[serde(default)]
    pub(crate) most: Option<Sourced<u16>>,
}

/// The mechanism category a fired round carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireMechanism {
    Single,
    Automatic,
}

impl FireMode {
    fn mechanism(&self) -> FireMechanism {
        match self {
            Self::Single { .. } => FireMechanism::Single,
            Self::Automatic { .. } => FireMechanism::Automatic,
        }
    }
}

/// Where a mount's rounds come from: its fire mode joined with its gun's mechanism, of one family by
/// construction, its delays as spans of ticks parsed once from the authored seconds
/// ([`crate::sim_tick::TickSpan::from_secs`]).
#[derive(Clone, PartialEq, Debug)]
pub enum Feed {
    /// [`FireMode::Single`].
    Shells {
        stowage: Vec<StowageEntry>,
        shell: ShellBody,
        racks: Racks,
        /// Every place of `racks`.
        places: Vec<ShellPlace>,
        block: Option<BlockSpec>,
    },
    /// [`FireMode::Automatic`], at the gun's `cyclic_rpm`: the tank's belts ([`TankSpec::belts`]).
    Belts {
        cyclic: StepInterval,
        change: TickSpan,
    },
}

/// A mount as the game reads it, parsed from its `WeaponSpecFile`.
#[derive(Clone)]
pub struct WeaponSpec {
    pub trigger: Trigger,
    pub muzzle: String,
    pub(crate) bore_length: Sourced<f32>,
    pub barrel: Option<String>,
    pub gun: String,
    pub feed: Feed,
    pub recoil: Option<RecoilSpec>,
    pub fire: Requirement,
    pub load: Requirement,
}

impl TryFrom<WeaponSpecFile> for WeaponSpec {
    type Error = String;
    fn try_from(file: WeaponSpecFile) -> Result<Self, Self::Error> {
        let feed = file.feed()?;
        Ok(Self {
            trigger: file.trigger,
            muzzle: file.muzzle,
            bore_length: file.bore_length,
            barrel: file.barrel,
            gun: file.gun,
            feed,
            recoil: file.recoil,
            fire: file.fire,
            load: file.load,
        })
    }
}

impl WeaponSpec {
    /// Who loads it: the first crew station its loading gate names, `None` for one that loads itself.
    pub(crate) fn loader(&self) -> Option<CrewStation> {
        first_station(&self.load)
    }
}

/// Keep the logical mount name on a refusal raised while joining its authored mode and gun.
fn deserialize_weapons<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<HashMap<String, WeaponSpec>, D::Error> {
    KeyedMap::<WeaponSpecFile>::deserialize(deserializer)?
        .0
        .into_iter()
        .map(|(name, file)| {
            WeaponSpec::try_from(file)
                .map(|weapon| (name.clone(), weapon))
                .map_err(|err| serde::de::Error::custom(format!("weapon `{name}`: {err}")))
        })
        .collect()
}

/// The authored mount at the deserialization edge; its durations leave this type as tick spans.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct WeaponSpecFile {
    /// Fire input this weapon answers to. The single `Primary` also marks the rig's main bore.
    /// Pure input *routing* (which command field the weapon reads) — the fire mechanism, and with
    /// it the edge-vs-level input semantics, comes from [`Self::fire_mode`].
    pub trigger: Trigger,
    /// Bore node — shot origin + direction.
    pub muzzle: String,
    /// The game's damage model: distance behind the muzzle to the bore's start (m), in the
    /// recoiling weapon's frame. Required construction data, finite and positive at load.
    pub(crate) bore_length: Sourced<f32>,
    /// Recoiling barrel node, if the weapon reciprocates; omitted → no recoil (e.g. a coax).
    #[serde(default)]
    pub barrel: Option<String>,
    /// The mount's gun: a key of the gun registry (`assets/guns/`), whose ammunition table gives
    /// every round it fires its muzzle speed, and whose mechanism [`Self::fire_mode`] shares.
    pub gun: String,
    /// Required (no code default, ADR-0011).
    fire_mode: FireMode,
    /// Recoil spring, present iff `barrel` is. Authored alongside it.
    #[serde(default)]
    pub recoil: Option<RecoilSpec>,
    /// Fire gate (design §7b): what must be crewed/intact to fire — operator + ordnance (e.g. the
    /// main gun's `[Gunner, Breech, GunBarrel]`, a coax's `Backup(Gunner|Loader)`). Required: an
    /// authored `[]` is a weapon nothing gates, an omitted one is an authoring omission.
    pub fire: Requirement,
    /// Load gate: what must hold for a load to go on (e.g. `[Loader, Breech]`). Required,
    /// as [`Self::fire`] is: an authored `[]` always loads.
    pub load: Requirement,
}

/// Every [`Part`] a requirement names, flattened through its graded groups.
fn requirement_parts(requirement: &Requirement) -> Vec<Part> {
    requirement
        .iter()
        .flat_map(|group| match group {
            Group::Single(part) => vec![*part],
            Group::Graded(GradedGroup::Pool(members) | GradedGroup::Backup(members)) => members
                .iter()
                .flat_map(|(_, parts)| parts.iter().copied())
                .collect(),
        })
        .collect()
}

/// The first crew station a requirement names.
fn first_station(requirement: &Requirement) -> Option<CrewStation> {
    (requirement_parts(requirement).into_iter()).find_map(Part::station)
}

/// Every graded member of a requirement, through its `Pool` and `Backup` groups.
fn requirement_members(requirement: &Requirement) -> impl Iterator<Item = &Member> {
    requirement.iter().flat_map(|group| match group {
        Group::Single(_) => [].as_slice(),
        Group::Graded(GradedGroup::Pool(members) | GradedGroup::Backup(members)) => {
            members.as_slice()
        }
    })
}

/// The most rounds one weapon can list: each is picked with a number key of its own.
pub(crate) const MAX_WEAPON_ROUNDS: usize = crate::command::ROUND_KEYS;

/// A job's authored seconds as ticks: at least one, since a job of no time is no job.
fn work_span(field: &str, seconds: f64) -> Result<TickSpan, String> {
    match TickSpan::from_secs(seconds) {
        Ok(span) if span.raw() > 0 => Ok(span),
        Ok(_) => Err(format!("{field}: must be > 0 s (got {seconds})")),
        Err(err) => Err(format!("{field}: {err} (got {seconds})")),
    }
}

/// Why `weapon` cannot be loaded with `stowage` from `racks` as the law has it, if it cannot.
fn check_shells(
    stowage: &[StowageEntry],
    racks: &Racks,
    weapon: &WeaponSpec,
) -> Result<(), String> {
    if stowage.is_empty() {
        return Err(
            "stowage is empty — a mount stows at least one round, the one it spawns loaded with"
                .into(),
        );
    }
    if stowage.len() > MAX_WEAPON_ROUNDS {
        return Err(format!(
            "{} rounds stowed, at most {MAX_WEAPON_ROUNDS}",
            stowage.len()
        ));
    }
    if let Some((index, key)) = (stowage.iter().map(|stowed| &stowed.round))
        .enumerate()
        .find(|(index, key)| {
            stowage[..*index]
                .iter()
                .any(|earlier| &earlier.round == *key)
        })
    {
        return Err(format!(
            "round {key:?} is stowed twice (again at index {index}) — each stowed round has one \
             number key, so a duplicate is one round under two"
        ));
    }
    if let Some(stowed) = stowage.iter().find(|stowed| stowed.count.0 == 0) {
        return Err(format!(
            "round {:?} is stowed with a count of 0 — a stowed round is one the tank carries",
            stowed.round
        ));
    }
    if let Some(refill) = racks.refill() {
        let (to_fire, to_load) = (
            requirement_parts(&weapon.fire),
            requirement_parts(&weapon.load),
        );
        for part in requirement_parts(&refill.by) {
            if to_fire.contains(&part) {
                return Err(format!(
                    "Single.refill.by names {part:?}, which the gun needs to fire — a refill that \
                     takes the crew off the gun is not built; name a crew member the mount's fire \
                     does not"
                ));
            }
            if !to_load.contains(&part) {
                return Err(format!(
                    "Single.refill.by names {part:?}, which the mount's load does not — a refill is \
                     the loader's work between two loads; name whoever loads"
                ));
            }
        }
    }
    let places = weapon.shell_places();
    let limited = |stowed: &&StowageEntry| stowed.most.is_some();
    if let [first, second, ..] = stowage.iter().filter(limited).collect::<Vec<_>>()[..] {
        return Err(format!(
            "rounds {:?} and {:?} both state `most` — whether the same places refuse both is not \
             said, and a second limit is not built",
            first.round, second.round
        ));
    }
    for stowed in stowage {
        let (round, Sourced(count)) = (&stowed.round, stowed.count);
        match stowed.most {
            Some(Sourced(most)) if u32::from(most) >= places => {
                return Err(format!(
                    "round {round:?}: `most` is {most} of {places} places — leave it out when every \
                     place takes the round"
                ));
            }
            Some(Sourced(most)) if count > most => {
                return Err(format!(
                    "round {round:?}: a count of {count} and `most` {most} — lower the count or \
                     correct `most`"
                ));
            }
            Some(_) | None => {}
        }
    }
    weapon
        .check_load(&weapon.usual_load())
        .map_err(|fault| format!("stowage: {fault} — lower the counts or author the places"))
}

impl WeaponSpec {
    /// The mount's own shells in the order of their keys; none on one fed from belts.
    pub(crate) fn stowage(&self) -> &[StowageEntry] {
        match &self.feed {
            Feed::Shells { stowage, .. } => stowage,
            Feed::Belts { .. } => &[],
        }
    }

    /// The mount's breech block; `None` where the model has none apart from its breech.
    pub fn block(&self) -> Option<&BlockSpec> {
        match &self.feed {
            Feed::Shells { block, .. } => block.as_ref(),
            Feed::Belts { .. } => None,
        }
    }

    /// How many of each stowed round the tank carries when nobody has chosen, in stowage order.
    pub(crate) fn usual_load(&self) -> Vec<u16> {
        (self.stowage().iter())
            .map(|stowed| stowed.count.0)
            .collect()
    }

    /// The places the mount's shells lie in; none on one fed from belts.
    pub(crate) fn shell_places(&self) -> u32 {
        match &self.feed {
            Feed::Shells { racks, .. } => (racks.groups().iter())
                .map(|group| u32::from(group.places))
                .sum(),
            Feed::Belts { .. } => 0,
        }
    }

    /// Whether the mount's places take `load`, so many of each stowed round in stowage order.
    pub(crate) fn check_load(&self, load: &[u16]) -> Result<(), LoadFault> {
        let stowage = self.stowage();
        if load.len() != stowage.len() {
            return Err(LoadFault::OtherKinds);
        }
        for (stowed, &shells) in stowage.iter().zip(load) {
            if let Some(Sourced(most)) = stowed.most
                && shells > most
            {
                return Err(LoadFault::TooMany { shells, most });
            }
        }
        let shells = load.iter().map(|&count| u32::from(count)).sum();
        let places = self.shell_places();
        if shells > places {
            return Err(LoadFault::Full { shells, places });
        }
        Ok(())
    }

    /// Why the mount cannot be loaded, fire or recoil, if it cannot. Its rounds are
    /// [`TankSpec::check_armament`]'s to resolve, its delays were parsed by [`WeaponSpecFile::feed`].
    fn checked(&self) -> Result<(), String> {
        if !self.bore_length.0.is_finite() || self.bore_length.0 <= 0.0 {
            return Err(format!(
                "bore_length must be finite and positive (got {}) — author the distance from the muzzle back to the bore start in metres",
                self.bore_length.0,
            ));
        }
        if self.recoil.is_some() != self.barrel.is_some() {
            return Err(
                "recoil is authored exactly when barrel is: the spring drives the recoiling \
                 barrel, and a barrel with no spring never moves"
                    .into(),
            );
        }
        match &self.feed {
            Feed::Shells { stowage, racks, .. } => check_shells(stowage, racks, self),
            Feed::Belts { .. } => Ok(()),
        }
    }
}

impl WeaponSpecFile {
    /// The mount's fire mode joined with its gun's mechanism; an error naming what disagrees: a gun
    /// no registry carries, or a fire mode of another family than the gun's mechanism.
    fn feed(&self) -> Result<Feed, String> {
        let gun = GunRegistry::shipped()
            .gun(&self.gun)
            .map_err(|err| err.to_string())?;
        match (&self.fire_mode, gun.mechanism()) {
            (
                FireMode::Single {
                    stowage,
                    shell,
                    places: written,
                    refill,
                    block,
                },
                Mechanism::Single,
            ) => {
                if let Some(BlockSpec { opens, .. }) = block
                    && !(opens.0.is_finite() && opens.0 != Vec3::ZERO)
                {
                    return Err(format!(
                        "Single.block.opens is {}: author how far the block travels to open, in \
                         metres, or leave `block` out",
                        opens.0
                    ));
                }
                let mut places = Vec::new();
                let groups = written.iter().enumerate().map(|(index, group)| {
                    let field = format!("Single.places[{index}]");
                    let first = places.len();
                    for place in group.racks.0.iter().flat_map(RackFile::places) {
                        places.push(place.map_err(|fault| format!("{field}: {fault}"))?);
                    }
                    let count = places.len() - first;
                    Ok(PlaceGroup {
                        places: (count.try_into()).map_err(|_| {
                            format!("{field}: {count} places, at most {}", u16::MAX)
                        })?,
                        load: work_span(&format!("{field}.load_secs"), group.load_secs.0)?,
                    })
                });
                let refill = refill.as_ref().map(|refill| {
                    Ok::<_, String>(Refill {
                        span: work_span("Single.refill.secs", refill.secs.0)?,
                        by: refill.by.clone(),
                    })
                });
                let groups = groups.collect::<Result<_, String>>()?;
                Ok(Feed::Shells {
                    stowage: stowage.clone(),
                    shell: shell.clone(),
                    racks: Racks::new(groups, refill.transpose()?)?,
                    places,
                    block: block.clone(),
                })
            }
            (FireMode::Automatic { change_secs }, Mechanism::Automatic { cyclic }) => {
                Ok(Feed::Belts {
                    cyclic,
                    change: work_span("Automatic.change_secs", change_secs.0)?,
                })
            }
            (mode, mechanism) => Err(format!(
                "fire_mode is {:?} and gun {:?} is {:?} — a mount's fire mode is of its gun's \
                 mechanism family",
                mode.mechanism(),
                self.gun,
                mechanism.family()
            )),
        }
    }
}

/// A weapon's procedural barrel recoil: a 1-DOF damped spring along the bore, between two stops.
#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(try_from = "RecoilFile")]
pub struct RecoilSpec {
    /// Backward impulse on firing (m/s along −bore). Higher = harder, longer kick.
    pub kick: f32,
    /// Spring stiffness pulling the barrel back to battery. Lower = longer stroke + slower return.
    stiffness: f32,
    /// Damping; slightly underdamped lets the barrel lumber home with a small settle.
    damping: f32,
    /// The recoil stop: the farthest the barrel travels back from battery (m), the buffer's
    /// mechanical limit. No run of kicks carries the barrel past it ([`Self::stepped`]).
    pub max_length: f32,
    /// Seconds from a shot until the barrel is home again.
    #[cfg_attr(
        not(feature = "audio"),
        expect(dead_code, reason = "only the sound of the gun waits for it")
    )]
    pub(crate) home_s: f32,
}

/// The recoil as a sheet states it. A barrel that is not to move has no `barrel` in the sheet, so a
/// kick of 0 is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoilFile {
    kick: Positive,
    stiffness: Positive,
    damping: Amount,
    max_length: Sourced<Positive>,
}

impl TryFrom<RecoilFile> for RecoilSpec {
    type Error = String;

    fn try_from(file: RecoilFile) -> Result<Self, Self::Error> {
        let spring = Self {
            kick: file.kick.0,
            stiffness: file.stiffness.0,
            damping: file.damping.0,
            max_length: file.max_length.0.0,
            home_s: 0.0,
        };
        let home_s = spring.back_after_s().ok_or_else(|| {
            format!(
                "a spring of stiffness {} and damping {} has not brought the barrel home \
                 {HOME_WITHIN_S} s after a shot — more stiffness, or less damping",
                spring.stiffness, spring.damping
            )
        })?;
        Ok(Self { home_s, ..spring })
    }
}

/// Resolution: a barrel this near battery is home to the eye. A spring that only creeps back would
/// never be all the way there.
const HOME_M: f32 = 1e-3;
/// Resolution: longer than any gun takes to run out, and a bound on the search for it.
const HOME_WITHIN_S: f32 = 10.0;

impl RecoilSpec {
    /// The barrel `dt` seconds on: how far back from battery it stands (m), and how fast it goes
    /// back (m/s).
    pub(crate) fn stepped(&self, offset: f32, velocity: f32, dt: f32) -> (f32, f32) {
        // Damped spring back to battery: offset'' = -k·offset - c·offset'.
        // Resolution: semi-implicit Euler once per tick. The stepping takes energy as a damper
        // would, more as √k·dt grows, so a kick's peak travel falls short of the continuous
        // spring's and follows the tick (backlog sim-step-36).
        let velocity = velocity + (-self.stiffness * offset - self.damping * velocity) * dt;
        let offset = offset + velocity * dt;
        // The two stops: battery ahead (the barrel can't return past its rest position) and the
        // recoil stop behind (the buffer's limit). Each holds the barrel and zeroes its velocity,
        // so no run of kicks carries it past either mechanical stop.
        if offset < 0.0 {
            (0.0, 0.0)
        } else if offset > self.max_length {
            (self.max_length, 0.0)
        } else {
            (offset, velocity)
        }
    }

    #[cfg(test)]
    pub(crate) fn of(kick: f32, stiffness: f32, damping: f32, max_length: f32) -> Self {
        let file = RecoilFile {
            kick: crate::checked::of(kick),
            stiffness: crate::checked::of(stiffness),
            damping: crate::checked::of(damping),
            max_length: Sourced(crate::checked::of(max_length)),
        };
        file.try_into().unwrap()
    }

    fn back_after_s(&self) -> Option<f32> {
        let dt = SIM_STEP.dt();
        let (mut offset, mut velocity) = (0.0, self.kick);
        (1..=(HOME_WITHIN_S / dt) as u32).find_map(|tick| {
            (offset, velocity) = self.stepped(offset, velocity, dt);
            (offset < HOME_M).then_some(tick as f32 * dt)
        })
    }
}

/// The Gunner's station: the two servos they lay the main gun with and the sight they aim through.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct GunnerSpec {
    /// The Yaw servo's node, independently of the detachable assembly.
    pub yaw: String,
    /// The Pitch servo's node, under `yaw`; the sight hangs on it.
    pub pitch: String,
    pub sight: SightSpec,
    /// Gates the view, in the slew and fire gates' grammar; `[]` is a view always open.
    pub requires: Requirement,
}

impl GunnerSpec {
    /// Whose eye is at the sight: the first crew station its gate names.
    pub(crate) fn station(&self) -> Option<CrewStation> {
        first_station(&self.requires)
    }
}

/// One sight as a tank carries it.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct SightSpec {
    pub lens: LensPlace,
    /// The instrument's file, `assets/sights/<instrument>.ron`.
    pub instrument: String,
}

/// Where a sight's front lens stands beside its gun, in metres, the gun lying level.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct LensPlace {
    /// From the bore's axis to the gunner's left; negative is right of the bore.
    pub(crate) left_m: Sourced<f32>,
    /// Above the bore's axis; negative is below it.
    pub(crate) up_m: Sourced<f32>,
    /// From the Pitch servo's pivot toward the muzzle; negative is behind the pivot.
    pub(crate) ahead_m: Sourced<f32>,
}

/// A place on the turret, beside its node ([`TurretSpec`]), in metres.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TurretPlace {
    /// From the turret's axis to its left, seen along its gun; negative is right of it.
    pub(crate) left_m: Sourced<f32>,
    /// Above the node.
    pub(crate) up_m: Sourced<f32>,
    /// From the turret's axis toward the gun; negative is behind it.
    pub(crate) ahead_m: Sourced<f32>,
}

impl TurretPlace {
    /// The same in the frame of the turret's node.
    pub(crate) fn beside_node(&self) -> Vec3 {
        Vec3::new(-self.left_m.0, self.up_m.0, -self.ahead_m.0)
    }
}

/// The Commander's view: unaided, on the orbit camera.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct CommanderSpec {
    /// Vertical field of view (degrees).
    pub(crate) field_deg: Sourced<f32>,
    /// Where their eyes are, head out of the hatch: the outside camera's nearest place, which stands
    /// clear of all steel about it by its own size.
    pub(crate) eyes: TurretPlace,
    /// Gates the view, as [`GunnerSpec::requires`].
    pub requires: Requirement,
}

/// The track's declared construction: shoes, links, wheel moments, contact radii, pin planes,
/// articulation and the sprocket's datum, plus ride and powertrain models. The sim artifact supplies
/// pin pitch, shoe dimensions and declared axle positions (see [`crate::track::rig_geom`]).
/// Solver resolution belongs to the implementation; physical facts belong to this sheet.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TrackSpec {
    /// Hull-local X placement of the shoes' common pin line on each side (m).
    pub pin_plane_x: SideValues,
    /// The shoes the belt repeats, in belt order: material link `m` wears shoe `m mod n` of the `n`
    /// listed. A name may repeat, for a shoe that comes round more than once a repeat.
    pub shoes: Vec<ShoeSpec>,
    /// The `assets/materials/materials.ron` row the links are of. Its friction is the track's side
    /// of every contact pair ([`Self::friction`]): the belt on the ground or a piece, and the bump
    /// stops and side plates. The bake refuses a row that states none (`L2.SPEC`).
    pub substance: String,
    /// Links per side. With the MEASURED pitch this is the immutable material loop
    /// (`pitch × link_count`, exact — tooth lock); the pitch itself is read off the glb markers.
    pub link_count: usize,
    /// Pin dry-friction torque (N·m) — the rope-vs-track differentiator, scaled to link mass.
    pub hinge_torque: f32,
    /// Hard articulation stops between consecutive links (rad) — see [`LinkAngleSpec`].
    pub link_angle: LinkAngleSpec,
    /// Drive sprocket construction. DERIVED pitch radius: pitch / (2 sin(pi / teeth)),
    /// from the common pin pitch; its centre is the declared axle node's position.
    pub sprocket: SprocketSpec,
    /// Idler: declared axle nodes, contact radii and complete rotating assembly moments.
    pub idler: IdlerSpec,
    /// The drivetrain spinning this track (phase B — the locomotion sim IS the track model).
    pub powertrain: PowertrainSpec,
    /// The ride model — the contact-envelope law derives its spring rate and damping from
    /// these three numbers, and its contact engage-ramp from `engage`.
    pub suspension: SuspensionSpec,
}

/// One shoe of [`TrackSpec::shoes`], by its nodes in the model file. The pins are named, since
/// nothing else tells a shoe's start from its end.
#[derive(Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ShoeSpec {
    /// The shoe's mesh node.
    pub node: String,
    /// The marker on the pin it shares with the NEXT link, a direct child of `node`.
    pub pin_start: String,
    /// The marker on the pin it shares with the previous link, a direct child of `node`.
    pub pin_end: String,
    /// The complete link assembly's mass (kg), its pin and connectors included. The hull mass
    /// already carries it.
    pub(crate) mass: Sourced<Positive>,
}

#[cfg(test)]
impl ShoeSpec {
    /// FIXTURE DATA: the shoe on node `node`, its pins named after it.
    pub(crate) fn fixture(node: &str) -> Self {
        Self {
            node: node.to_owned(),
            pin_start: format!("{node}_Start"),
            pin_end: format!("{node}_End"),
            mass: Sourced(crate::checked::of(1.0)),
        }
    }
}

impl TrackSpec {
    /// A link's mass (kg): the mean of the shoes the belt repeats.
    pub(crate) fn link_mass(&self) -> f32 {
        self.shoes.iter().map(|shoe| shoe.mass.0.0).sum::<f32>() / self.shoes.len() as f32
    }

    /// One belt's mass (kg): its links'.
    pub(crate) fn belt_mass(&self) -> f64 {
        self.link_count as f64 * f64::from(self.link_mass())
    }

    /// The list closes on itself around the belt and around the sprocket. DERIVED: link `m` starts
    /// `m` pitches along the loop plus the travel, and a place on the sprocket turns one tooth a
    /// pitch, so on circuit `c` place `k` meets the links `m = k + link_count * c` modulo the teeth.
    /// It meets one shoe of the list for ever exactly when the list's length divides both counts.
    fn check_shoe_repeat(&self) -> Result<(), String> {
        let repeat = self.shoes.len();
        if repeat == 0 {
            return Err("track.shoes must list at least one shoe; name the model's shoe node and its two pin markers".into());
        }
        if !self.link_count.is_multiple_of(repeat) {
            return Err(format!(
                "track.shoes repeats every {repeat} links, and track.link_count {} is no multiple of that, so the pattern breaks where the belt closes; correct the count or the list",
                self.link_count
            ));
        }
        if !(self.sprocket.teeth as usize).is_multiple_of(repeat) {
            return Err(format!(
                "track.shoes repeats every {repeat} links, and track.sprocket.teeth {} is no multiple of that, so a tooth meets another shoe on each turn; correct the count or the list",
                self.sprocket.teeth
            ));
        }
        Ok(())
    }

    /// The friction every surface of this track brings to a contact: its substance's row under the
    /// one pair rule. A failure is a bug: the bake refuses a sheet whose track substance the
    /// registry gives no friction for (`bake::collider_substances`).
    pub(crate) fn friction(&self) -> avian3d::prelude::Friction {
        crate::substances::SubstanceRegistry::shipped_static()
            .contact_friction(&self.substance)
            .unwrap_or_else(|err| panic!("the track's substance: {err}, yet the bake certified it"))
    }

    /// DERIVED per-side extra inertia at belt speed (kg): translating links plus each wheel's
    /// axial moment divided by the square of the radius the belt turns it at. The hull mass
    /// already carries these parts, so only their motion relative to the hull belongs here. The
    /// belt wraps the sprocket and the idler, which therefore turn with the pin line: the
    /// sprocket at its chord-exact pitch radius, the idler at its pin-line radius ([`WrapRadii`]).
    /// A road wheel rolls on the straight belly run's inner face, which moves at belt speed, so
    /// it uses its tread radius.
    ///
    /// The joint drive currently has one inertia for both sides. Unequal construction is refused
    /// before play until the drive can integrate distinct side inertias; it is never averaged
    /// into an unlabelled approximation. See the design record `reflected-track-inertia.md`.
    pub(crate) fn reflected_inertia(
        &self,
        roadwheels: &[RoadwheelSpec],
        wrap: WrapRadii,
    ) -> Result<f32, BevyError> {
        let sides = self.inertia_terms(roadwheels, wrap)?;
        // Resolution: allow accumulated f32 construction-rounding, including equivalent radius
        // and moment rescalings; this tolerance changes no physical term in the force law.
        let tolerance = 16.0 * f64::from(f32::EPSILON) * sides[0].max(sides[1]);
        if (sides[0] - sides[1]).abs() > tolerance {
            return Err(format!("track derived reflected inertia differs by side (left {}, right {} kg); correct the wheel moments/contact radii, or extend the joint drive to distinct side inertias", sides[0], sides[1]).into());
        }
        // DERIVED: average only the admitted sides' floating-point roundoff.
        let inertia = ((sides[0] + sides[1]) / 2.0) as f32;
        if !inertia.is_finite() || inertia <= 0.0 || !(2.0 * inertia).is_finite() {
            return Err("track derived reflected inertia and its pair must be finite and positive; reduce link mass/count or wheel moments, or correct contact radii".into());
        }
        Ok(inertia)
    }

    /// Admit each fact independently of the joint drive's symmetry and divisor constraints.
    /// Those constraints need the actual wrap radii, available at running-gear admission.
    fn inertia_terms(
        &self,
        roadwheels: &[RoadwheelSpec],
        wrap: WrapRadii,
    ) -> Result<[f64; 2], BevyError> {
        fn reflected(moment: f32, radius: f32, field: &str) -> Result<f64, BevyError> {
            if !moment.is_finite() || moment <= 0.0 {
                return Err(format!("{field} must be finite and positive; author the complete assembly's axial moment in kg m^2").into());
            }
            if !radius.is_finite() || radius <= 0.0 {
                return Err(format!("{field}: contact radius must be finite and positive; correct the declared tread or sprocket pin pitch").into());
            }
            Ok(f64::from(moment) / f64::from(radius).powi(2))
        }
        // DERIVED translating belt inertia per side.
        let links = self.belt_mass();
        if !(2.0 * links as f32).is_finite() {
            return Err("track derived reflected inertia of the links must be finite; correct link_count and the shoes' mass".into());
        }
        let mut sides = [links; 2];
        for side in crate::track::side::Side::ALL {
            sides[side.index()] += reflected(
                self.sprocket.spin_inertia_kgm2.0.get(side),
                wrap.sprocket,
                &format!("track.sprocket.spin_inertia_kgm2.{side:?}"),
            )? + reflected(
                self.idler.spin_inertia_kgm2.0.get(side),
                wrap.idler.get(side),
                &format!("track.idler.spin_inertia_kgm2.{side:?}"),
            )?;
        }
        for wheel in roadwheels {
            let side = match wheel.side {
                crate::tank::TrackSide::Left => 0,
                crate::tank::TrackSide::Right => 1,
            };
            sides[side] += reflected(
                wheel.spin_inertia_kgm2.0,
                wheel.tread.radius,
                &format!("roadwheels.{}.spin_inertia_kgm2", wheel.node),
            )?;
        }
        Ok(sides)
    }

    /// Structural admission and the spawn crank seed need no physical geometry. Unit placeholders
    /// exercise the transmission's non-geometric rules (the idler's declared contact radius
    /// stands for its pin-line radius, whose pin offset only the glb measures); no force step
    /// consumes these tables. Running-gear admission checks the side equality and divisor using
    /// the real wrap radii.
    pub(crate) fn nominal_transmission_params(
        &self,
        roadwheels: &[RoadwheelSpec],
        mass_kg: f32,
    ) -> Result<TransmissionParams, BevyError> {
        let nominal = WrapRadii {
            sprocket: 1.0,
            idler: self.idler.radius,
        };
        self.inertia_terms(roadwheels, nominal)?;
        TransmissionParams::admit(
            &self.powertrain.transmission,
            DriveMount {
                sprocket_radius_m: 1.0,
                half_tread_m: 1.0,
                belt_inertia: 1.0,
                mass_kg,
            },
        )
    }

    /// Build the joint drive from construction, the measured wrap radii and the measured
    /// half-tread, returning admitted parameters and reflected belt inertia (kg).
    /// Only admitted running gear consumes these physical tables; structural
    /// validation and the crank seed use [`Self::nominal_transmission_params`].
    pub(crate) fn transmission_params(
        &self,
        roadwheels: &[RoadwheelSpec],
        wrap: WrapRadii,
        half_tread: f32,
        mass_kg: f32,
    ) -> Result<(TransmissionParams, ReflectedBeltInertia), BevyError> {
        let belt_inertia = self.reflected_inertia(roadwheels, wrap)?;
        let params = TransmissionParams::admit(
            &self.powertrain.transmission,
            DriveMount {
                sprocket_radius_m: wrap.sprocket,
                half_tread_m: half_tread,
                belt_inertia,
                mass_kg,
            },
        )?;
        Ok((params, ReflectedBeltInertia(belt_inertia)))
    }
}

/// Admitted per-side belt translation and reflected wheel inertia (kg).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReflectedBeltInertia(pub(crate) f32);

/// The measured radii at which the belt turns the wheels it wraps (m). The sprocket turns at its
/// chord-exact pitch radius. The idler turns with the pin line wrapped around it, so at its
/// pin-line radius: its contact radius plus the shoe's measured `pin_to_inner`
/// (`track::derive::pin_line_radius`). Running-gear admission reads both off the rig's rest
/// circles (`track::rig_geom::RigGeom::wrap_radii`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapRadii {
    pub(crate) sprocket: f32,
    pub(crate) idler: SideValues,
}

/// Per-track powertrain: the declared drivetrain that drives the constructed running gear.
/// Powered speed and force derive from its gear ladder, engine and clutch; contact grip bounds traction.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct PowertrainSpec {
    /// The DECLARED transmission (transmission-design.md): engine torque curve, gear ladders,
    /// steering table, brakes.
    pub transmission: TransmissionSpec,
}

/// The declared drivetrain block. Authoring rule (tiger-transmission-data.md): per-gear
/// SPEEDS are the anchors; total reductions derive at build time against the spec's own
/// sprocket radius, so the ladder survives the open 19-vs-20-tooth sprocket discrepancy.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TransmissionSpec {
    pub engine: EngineSpec,
    pub gearbox: GearboxSpec,
    pub(crate) sings: Sourced<Sings>,
    pub(crate) steering: SteeringSpec,
    pub(crate) brakes: BrakesSpec,
}

/// The side brakes: one a belt, worked by the pedal, the park lever and any steering that brakes.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct BrakesSpec {
    pub(crate) rating: BrakeRating,
    /// Static/sliding ratio of a brake holding at rest.
    pub(crate) static_factor: Sourced<f32>,
}

/// What sizes a side brake's sliding capacity.
#[derive(Deserialize, Clone)]
pub(crate) enum BrakeRating {
    /// Both brakes sliding balance the tank's weight on this grade (degrees), independently of
    /// ground grip. AMCP 706-355 sections 3-2.1 and 8-28: size service brakes to the rated grade.
    RatedSlope(Sourced<f32>),
    /// One brake's force on its belt (N): for brakes that steer, as the T-34-85's do (#468).
    Capacity(Sourced<f32>),
}

impl BrakesSpec {
    /// One brake's sliding force on its belt (N).
    pub(crate) fn capacity_n(&self, mass_kg: f32) -> Result<f32, BevyError> {
        let (force, fix) = match &self.rating {
            BrakeRating::RatedSlope(Sourced(degrees)) => {
                if !(*degrees > 0.0 && *degrees < 90.0) {
                    return Err(refused(
                        "brakes.rating",
                        "author RatedSlope strictly between 0 and 90 degrees",
                    ));
                }
                (
                    // Two belts share weight equally; this is the force balance, not a capacity
                    // multiplier.
                    mass_kg * crate::track::derive::G * degrees.to_radians().sin() / 2.0,
                    "author a mass (kg) whose weight on the RatedSlope is finite and positive",
                )
            }
            BrakeRating::Capacity(Sourced(force)) => (
                *force,
                "author Capacity as one side brake's finite positive belt force (N)",
            ),
        };
        if force.is_finite() && force > 0.0 {
            Ok(force)
        } else {
            Err(refused("brakes.rating", fix))
        }
    }
}

/// The engine's declared envelope: a piecewise-linear torque curve under a fuel governor.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct EngineSpec {
    pub(crate) idle_rpm: Sourced<f32>,
    /// Fuel-governor rpm: the fleet operating condition.
    pub(crate) governed_rpm: Sourced<f32>,
    /// Do-not-exceed crank speed, at or beyond completed fuel cut. The torque curve brackets
    /// governed speed but may end before or after this limit; its tail remains end-clamped.
    pub(crate) crank_limit_rpm: Sourced<f32>,
    /// Each fires once in two turns of the crank.
    pub(crate) cylinders: Sourced<u32>,
    pub(crate) fuel: Sourced<Fuel>,
    pub(crate) exhaust: ExhaustSpec,
    /// The parts of the model its cooling air leaves or enters by, one for each fan or pair that is
    /// heard by itself: where the fans are heard.
    pub(crate) fans: Vec<String>,
    /// The rpm the per-gear speeds are quoted at.
    pub(crate) rated_rpm: Sourced<f32>,
    /// `(rpm, N·m)` authoring points, ascending rpm; one label says where each comes from.
    pub(crate) torque_curve: Sourced<Vec<(f32, f32)>>,
    /// Zero-throttle motoring torque mid-band, a share of peak torque
    /// (`track::transmission::engine_drag`).
    pub(crate) drag_fraction: Sourced<f32>,
    /// Crank, flywheel and main-clutch rotational inertia (kg·m²).
    pub(crate) inertia_kgm2: Sourced<f32>,
    /// The largest torque the engaged main clutch passes before it slips (N·m).
    pub(crate) clutch_capacity_nm: Sourced<f32>,
}

impl EngineSpec {
    /// The parts of the model it is heard from, by the field that names them.
    fn heard_from(&self) -> [(&'static str, &[String]); 2] {
        [
            ("engine.exhaust.nodes", &self.exhaust.nodes),
            ("engine.fans", &self.fans),
        ]
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fuel {
    Petrol,
    Diesel,
}

/// What is heard of an engine's exhausts ([`crate::sfx`]). Its cylinders fire into two banks of
/// pipes in turn, as a V's do.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ExhaustSpec {
    /// The three lowest notes a bang leaves ringing in them.
    pub(crate) notes_hz: Sourced<[f32; 3]>,
    /// A silencer stands between the engine and the air.
    pub(crate) silenced: Sourced<bool>,
    /// The parts of the model its gas leaves by, one for both banks or one for each: where they are
    /// heard.
    pub(crate) nodes: Vec<String>,
}

/// The wheel of the drive that is heard to sing ([`crate::sfx`]), by the teeth that mesh in one turn
/// of what it goes round with.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sings {
    /// Ahead of the gears: it whines as the engine turns, whatever gear is in.
    WithCrank(NonZeroU32),
    /// Behind them: it howls as the tank goes, and holds its note through a change of gear.
    WithSprocket(NonZeroU32),
}

/// The gear ladders as authored per-gear top belt speeds (km/h) at `rated_rpm`.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct GearboxSpec {
    pub(crate) forward_speeds_kmh: Sourced<Vec<f32>>,
    pub(crate) reverse_speeds_kmh: Sourced<Vec<f32>>,
    /// The highest gear a start from rest may engage.
    pub(crate) launch_gears: Sourced<u8>,
    /// The most gears one selector event moves, up or down.
    pub(crate) max_step: Sourced<u8>,
    /// How long a shift uncouples the drive (s); required, as a preselector and a crash box differ.
    pub(crate) shift_secs: Sourced<f32>,
}

/// The ride model: three numbers, everything else derives. Spring rate `k = m·(2πf)²`,
/// static deflection `g/(2πf)²` (the droop/"green" envelope depth, chain-clamped by the link
/// window), damper `2ζ√(k·m)` — see `track::contact::envelope::calibrate`.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct SuspensionSpec {
    /// Ride (bounce) natural frequency, Hz. Real tracked vehicles sit around 1–1.5 Hz.
    pub ride_frequency: f32,
    /// Suspension damping ratio ζ (dimensionless; 0.3–0.5 typical).
    pub damping_ratio: f32,
    /// Bump-stop travel above rest (m) — full compression, the red hard-stop pose.
    pub bump_stop: f32,
    /// Contact engage-ramp depth (m): the penetration over which a contact ramps from zero to
    /// full support — the anti-pop smoothing of the contact law (a contact-boundary policy, not
    /// a spring rate).
    pub engage: f32,
}

impl SuspensionSpec {
    /// The runtime parameter block (`track::derive::SuspensionParams`) — the ONE conversion
    /// seam, like the degree→radian rule: nothing downstream re-reads the spec.
    pub(crate) fn params(&self) -> crate::track::derive::SuspensionParams {
        crate::track::derive::SuspensionParams {
            ride_frequency: self.ride_frequency,
            damping_ratio: self.damping_ratio,
            bump_stop: self.bump_stop,
        }
    }
}

/// See [`TrackSpec::sprocket`]. Tooth construction, axial moments and declared axle nodes;
/// the chord-exact pitch radius derives from pin markers and the tooth count.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct SprocketSpec {
    /// Complete rotating assembly's axial moment per side (kg m^2). DERIVED belt contribution:
    /// I / pitch_radius^2, with the chord-exact pitch radius from the declared teeth and pin pitch.
    pub(crate) spin_inertia_kgm2: Sourced<SideValues>,
    pub teeth: u32,
    /// The place on the sprocket that the gear law lays on the middle of the FIRST shoe of
    /// [`TrackSpec::shoes`]: its hull side-plane angle at the model's rest pose (rad). A place whole
    /// repeats of the list away, in teeth, serves as well.
    pub first_shoe_rad: SideValues,
    /// The model nodes of the two sprocket meshes, one per side: the view nodes the belt's tooth
    /// lock turns.
    pub nodes: SideNodes,
}

/// See [`TrackSpec::idler`].
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct IdlerSpec {
    /// Complete rotating assembly's axial moment per side (kg m^2). DERIVED belt contribution:
    /// I / r_pin^2, at the pin-line radius the wrapped belt turns it at ([`WrapRadii`]).
    pub(crate) spin_inertia_kgm2: Sourced<SideValues>,
    pub nodes: SideNodes,
    /// Physical rolling radius of each idler (m).
    pub radius: SideValues,
}

/// The game's damage model (game state only): detachable assembly mass and inertia-box data.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TurretSpec {
    /// Structural assembly root, independently of optics.
    pub node: String,
    /// Mass (kg) of the turret with everything it carries.
    #[serde(deserialize_with = "assembly_mass")]
    pub(crate) mass: Sourced<f32>,
    /// Full box dimensions (x, y, z metres) approximating its angular-inertia distribution.
    #[serde(deserialize_with = "assembly_extents")]
    pub(crate) inertia_extents: Sourced<(f32, f32, f32)>,
    /// The middle of the gear that turns it, motor and handwheel: where its drive is heard.
    pub(crate) traverse_gear: TurretPlace,
}

impl TurretSpec {
    /// The assembly's angular inertia, the turret sibling of
    /// [`TankSpec::hull_angular_inertia`]: a uniform box of `inertia_extents` carrying `mass`,
    /// m(b² + c²)/12 about each axis: the detached assembly's body. `TankSpec::validate` refuses
    /// a sheet whose moments are not finite and positive.
    pub(crate) fn angular_inertia(&self) -> avian3d::prelude::AngularInertia {
        let (mass, (x, y, z)) = (self.mass.0, self.inertia_extents.0);
        let moment = |b: f32, c: f32| mass * (b * b + c * c) / 12.0;
        avian3d::prelude::AngularInertia::new(Vec3::new(moment(y, z), moment(x, z), moment(x, y)))
    }
}

fn assembly_mass<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Sourced<f32>, D::Error> {
    Sourced::deserialize(d).map_err(|error| {
        serde::de::Error::custom(format!(
            "turret.mass: {error}; author (kg, provenance(\"source or reason\"))"
        ))
    })
}

fn assembly_extents<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Sourced<(f32, f32, f32)>, D::Error> {
    Sourced::deserialize(d).map_err(|error| serde::de::Error::custom(format!(
        "turret.inertia_extents: {error}; author ((x, y, z), provenance(\"source or reason\")) in metres"
    )))
}

// A required declaration may contain None; omitting the field must not invent that construction.
pub(crate) fn declared<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

/// One model node name per track side.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct SideNodes {
    pub left: String,
    pub right: String,
}

impl SideNodes {
    /// The side index the track view uses, `0` left and `1` right; `None` for any other name.
    pub fn side_of(&self, name: &str) -> Option<usize> {
        if name == self.left {
            Some(0)
        } else if name == self.right {
            Some(1)
        } else {
            None
        }
    }
}

/// How far one pin joint may fold, per DIRECTION — a fact about the shoe, not a feel knob.
///
/// The limit is asymmetric because the shoe is: fold toward the wheels and the guide horns meet,
/// fold away and the ground-side structure does. Both are authored as POSITIVE MAGNITUDES named
/// for their direction rather than as a signed range, so no reader has to know (or guess) which
/// way a joint angle counts; a reader applies the sign its own belt orientation defines.
///
/// **Units.** DEGREES, which is why every field carries `_deg`: a hinge limit is measured in
/// Blender, in degrees, so degrees is what the RON authors. Any consumer converts at its own
/// boundary — there is none today (the stops were the deleted chain solver's; the measurement is
/// kept because it is a fact about the vehicle, not a solver knob), so nothing downstream holds
/// either form.
///
/// Hand-measured per vehicle: the shoe MESH is only an upper bound. [`crate::track::derive`]'s
/// module doc says why, and holds the rejected automatic sweep.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct LinkAngleSpec {
    /// Folding TOWARD the wheels (DEGREES, positive): the wrap direction — every running-gear
    /// circle the belt bends around spends one fold of `2·asin(pitch / 2r)` here.
    pub inward_deg: f32,
    /// Folding AWAY from the wheels (DEGREES, positive): a sagging return run, a shoe cresting a
    /// rock.
    pub outward_deg: f32,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct TankSpec {
    /// The name a player reads for this vehicle: the kill feed's, the pen cam's.
    pub display_name: String,
    /// Full-vehicle mass (kg) with the assembly at its rest pose; the hull body is derived from it.
    /// Authored balance data; the collision proxy contributes none (ADR-0011).
    pub mass: f32,
    /// Full-vehicle inertia box dimensions (x, y, z metres) with the assembly at its rest pose;
    /// the hull body's inertia is derived from this distribution.
    pub inertia_extents: (f32, f32, f32),
    /// The game's damage model: the detachable assembly's own mass and inertia box. `mass` and
    /// `inertia_extents` describe the full vehicle with this assembly at rest; subtracting it
    /// derives the hull body.
    pub turret: TurretSpec,
    /// The Gunner's station; `None` only on an unarmed tooling sheet, since the `Primary` weapon
    /// and its Gunner need each other.
    #[serde(deserialize_with = "declared")]
    pub gunner: Option<GunnerSpec>,
    pub commander: CommanderSpec,
    /// What the shut hull takes off a shot's peak on its way to the ears inside, dB. Sound only
    /// (`sfx::ear`): the game's crew are not deafened.
    pub hull_keeps_out_db: Sourced<f32>,
    /// Continuous-track running gear, material loop, powertrain, and contact law — the
    /// locomotion spec (phase B: the track model IS the driving sim) and the track view's
    /// per-vehicle data.
    pub track: TrackSpec,
    /// Servos (actuator mounts) keyed by model node name — the **source of truth** for which nodes
    /// rotate and how. Each carries its aim `role` (which also derives the rotation axis: Yaw→Y,
    /// Pitch→X) and slew tuning; tank construction resolves each name and binds the servo.
    /// Replaces the old fixed `turret`/`gun` fields, so a variant can declare any number of mounts.
    pub servos: HashMap<String, ServoSpec>,
    /// **Declared armour** keyed by model node name — the only nodes that are ballistic volumes,
    /// each as main armour, external armour or a component with its facets (design §12). A node
    /// not keyed here may wear a decor substance alone ([`crate::substances::HardSubstance::decor`]);
    /// a node keyed here wears registry substances only, and bind refuses a key naming no ballistic
    /// volume, since an entry the march never meets is an authoring error.
    #[serde(deserialize_with = "unique_nodes")]
    pub volumes: HashMap<String, VolumeSpec>,
    /// The air the crew and the engine sit in, by the nodes whose closed shapes bound it: the inner faces
    /// of the plates or a little into their steel, and across an opening the plane of its lid shut. Never
    /// drawn, and no round meets it: it says whether a place is inside the tank. Shapes may overlap, and
    /// every crew box's middle lies in one of the crew's.
    #[serde(deserialize_with = "unique_nodes")]
    pub compartments: HashMap<String, Compartment>,
    /// Collision-proxy nodes (convex hull, Vehicle layer), by node name, each with its substance.
    /// Explicit, replacing the `*_Collider` suffix scan. A proxy is a physics stand-in: its node is
    /// never also a key of `volumes`, since declared armour is charged by the march and a hull
    /// would charge it twice.
    pub colliders: Vec<ColliderSpec>,
    /// Shadow proxies, by node name. Beyond the tank's caster switch range each one casts the
    /// shadow of the rigid node it is parented under, in place of that node's drawn geometry
    /// (`tank::shadow_proxy`). Never drawn and never armour: a collider listed here keeps its
    /// collision role, and a node listed here alone is shadow-only and collides with nothing.
    /// Required; `[]` is a tank whose drawn geometry casts its own shadow at every range.
    pub shadow_proxies: Vec<String>,
    /// Drawn parts of the hull that bend, by node name: the gun goes through where one stands, as a
    /// barrel pushes a whip aerial aside, and comes to rest on every other (`tank::DeckStop`).
    /// Required; `[]` is a hull with nothing on it that bends.
    pub flexible: Vec<String>,
    /// Roadwheel stations in wire-slot order. Explicit, replacing the `Wheel_{L,R}_{n}` pattern.
    pub roadwheels: Vec<RoadwheelSpec>,
    /// Weapons keyed by logical name — the **source of truth** for the tank's armament. Each names
    /// its bore (+ optional recoiling barrel) node and carries its ballistics/reload/recoil; the
    /// binder attaches a `Weapon` the shooting systems read. Replaces the hardcoded `shooting.rs`
    /// consts. Required; `{}` is an unarmed vehicle.
    #[serde(deserialize_with = "deserialize_weapons")]
    pub weapons: HashMap<String, WeaponSpec>,
    /// What the belt-fed weapons fire; authored exactly when there is one.
    #[serde(default)]
    pub belts: Option<BeltSpec>,
    /// Per-tank capability requirements (design §7b). Each capability maps to a list of requirement
    /// groups (AND'd): a bare `Part` is mandatory; `Pool(..)`/`Backup(..)` express graded redundancy.
    /// Read by the drive selector, `track::sim::drive_target`.
    /// Required; Drive must require Engine and Transmission on every productive path.
    pub capabilities: HashMap<Capability, Requirement>,
    /// The game's damage model: who may operate Drive controls, regardless of throughput.
    pub drive_controls: ControlStaffing,
}

/// Whose air a compartment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Compartment {
    Crew,
    Engine,
}

/// What the sim does with a node the spec names — the role half of a typed node reference.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NodeRole {
    /// An actuator mount.
    Servo,
    /// A declared armour node: main armour, external armour or a component.
    Volume,
    /// A collision proxy — a convex-hull source, never armour.
    Collider,
    /// The bound of a compartment's air.
    Compartment,
    /// A shadow proxy — a caster standing in for its parent's drawn geometry at range, never
    /// armour.
    ShadowProxy,
    /// A drawn part that bends out of the gun's way.
    Flexible,
    /// A roadwheel station, which carries its own wheel mesh.
    Roadwheel,
    /// The arm a roadwheel swings on, about the node's origin.
    SwingArm,
    /// A shoe the belt repeats, or one of its pin markers.
    Shoe,
    /// A weapon's bore, its recoiling barrel or its breech block.
    Weapon,
    /// A structural assembly root, independent of aiming and optics.
    Assembly,
    /// An exhaust, or a fan's outlet: what the engine is heard from, at the node's origin.
    Heard,
    /// What the places for shells stand on.
    Rack,
}

/// One typed node reference: what the sim does with the node, the node's name, and the RON path
/// the reference was AUTHORED at — the line a report sends a human to.
///
/// The field is carried per reference and not derived from the role, because a role does not
/// determine one: a weapon names its bore in `muzzle` and its recoiling barrel in `barrel`, and
/// both are the same role. Declaration order is sort order — role, then node, then the path inside
/// it — so a report groups by what a node is for and reads the same between runs.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct NodeReference<'a> {
    pub role: NodeRole,
    pub node: &'a str,
    pub field: String,
}

impl NodeRole {
    /// Whether a node in this role is posed rigidly, position and rotation only: by
    /// `crate::tank::rig_world_pose`, as the belt lays its shoes, or as the bake reads its
    /// `root_position`. Such a node and every ancestor of it must be authored at unit scale, or the
    /// sim and the view disagree about the part.
    pub(crate) fn rigid_pose(self) -> bool {
        match self {
            Self::Servo
            | Self::Roadwheel
            | Self::SwingArm
            | Self::Shoe
            | Self::Weapon
            | Self::Assembly
            | Self::Compartment
            | Self::Heard
            | Self::Rack => true,
            Self::Volume | Self::Collider | Self::ShadowProxy | Self::Flexible => false,
        }
    }
}

impl TankSpec {
    /// The full-vehicle body's angular inertia: a uniform box of `inertia_extents` carrying `mass`.
    pub(crate) fn hull_angular_inertia(&self) -> avian3d::prelude::AngularInertia {
        let (x, y, z) = self.inertia_extents;
        avian3d::prelude::AngularInertia::from_shape(&Cuboid::new(x, y, z), self.mass)
    }

    /// Every contact consumer receives authored finite dimensions and a finite sprocket datum.
    fn check_running_gear_contacts(&self) -> Result<(), BevyError> {
        for (index, wheel) in self.roadwheels.iter().enumerate() {
            let tread = &wheel.tread;
            if !tread.radius.is_finite() || tread.radius <= 0.0 {
                return Err(format!("roadwheels[{index}].tread.radius must be finite and positive; author the contact radius in metres").into());
            }
            if tread.spans.is_empty()
                || tread
                    .spans
                    .iter()
                    .any(|&(lo, hi)| !lo.is_finite() || !hi.is_finite() || lo >= hi)
            {
                return Err(format!("roadwheels[{index}].tread.spans must contain finite increasing lateral intervals; author each tread's axle-relative bounds in metres").into());
            }
        }
        let planes = self.track.pin_plane_x;
        if !planes.left.is_finite()
            || !planes.right.is_finite()
            || planes.left >= planes.right
            || !(planes.right - planes.left).is_finite()
        {
            return Err("track.pin_plane_x must be finite with left < right; author the two hull-local pin planes in metres".into());
        }
        for side in crate::track::side::Side::ALL {
            let radius = self.track.idler.radius.get(side);
            if !radius.is_finite() || radius <= 0.0 {
                return Err(format!("track.idler.radius.{side:?} must be finite and positive; author the contact radius in metres").into());
            }
            if !self.track.sprocket.first_shoe_rad.get(side).is_finite() {
                return Err(format!("track.sprocket.first_shoe_rad.{side:?} must be finite; author the first shoe's place on the resting sprocket in hull-side-plane radians").into());
            }
        }
        Ok(())
    }

    /// The structural assembly and the Gunner's servos are separate declarations, and a `Primary`
    /// weapon and its Gunner need each other.
    fn check_rig(&self) -> Result<(), String> {
        if self.turret.node.trim().is_empty() {
            return Err("turret.node must name the structural assembly root; author \"node name\" independently of the Gunner yaw servo".into());
        }
        let by_shell =
            (self.weapons.values()).any(|weapon| matches!(weapon.feed, Feed::Shells { .. }));
        if by_shell && self.of_function(FunctionRole::Breech).next().is_none() {
            return Err(
                "volumes has no part whose function is Breech beside a `Single` weapon; author the \
                 breech it is loaded at, where that is heard too"
                    .into(),
            );
        }
        let armed = self
            .weapons
            .values()
            .any(|weapon| weapon.trigger == Trigger::Primary);
        let Some(gunner) = &self.gunner else {
            return if armed {
                Err("gunner is None beside a `Primary` weapon; author the station that lays it, or \
                     mark the weapon `Secondary` on an unarmed tooling sheet"
                    .into())
            } else {
                Ok(())
            };
        };
        if !armed {
            return Err(
                "gunner needs a `Primary` weapon, the rig's main bore; mark one weapon `Primary`, \
                 or author None for an unarmed tooling sheet"
                    .into(),
            );
        }
        if gunner.station().is_none() {
            return Err(
                "gunner.requires names no crew station; name the one whose eye is at the sight, \
                 where the sight hears from too"
                    .into(),
            );
        }
        // A launch detaches the assembly and the aim servos beneath it; the hull cannot leave.
        if self.turret.node == "Hull" {
            return Err(
                "turret.node names the hull, which a launch cannot detach; author the turret's \
                 own assembly root"
                    .into(),
            );
        }
        for (field, node, role, name) in [
            ("yaw", &gunner.yaw, crate::tank::ServoRole::Yaw, "Yaw"),
            (
                "pitch",
                &gunner.pitch,
                crate::tank::ServoRole::Pitch,
                "Pitch",
            ),
        ] {
            if self.servos.get(node).map(ServoSpec::role) != Some(role) {
                return Err(format!(
                    "gunner.{field} `{node}` must name a declared {name} servo; select the \
                     Gunner's row in servos"
                ));
            }
        }
        Ok(())
    }

    /// The keys of the rounds a mount fires, in the order of [`crate::tank::Weapon::rounds`].
    pub(crate) fn round_keys<'a>(&'a self, weapon: &'a WeaponSpec) -> Vec<&'a str> {
        match &weapon.feed {
            Feed::Shells { stowage, .. } => stowage.iter().map(|stowed| &*stowed.round).collect(),
            Feed::Belts { .. } => vec![&*self.belts_of_its_guns().round],
        }
    }

    /// What a mount runs on the tick clock.
    pub(crate) fn fire_cycle(&self, weapon: &WeaponSpec) -> FireCycle {
        match &weapon.feed {
            Feed::Shells { racks, .. } => FireCycle::Single(racks.clone()),
            &Feed::Belts { cyclic, change } => {
                let belts = self.belts_of_its_guns();
                FireCycle::Automatic {
                    cyclic,
                    change,
                    unit: belts.unit(),
                    tracer_every: belts.tracer_every.0,
                }
            }
        }
    }

    /// The gun the player picks a shell for: the only one that may be loaded shell by shell.
    pub(crate) fn main_gun(&self) -> &WeaponSpec {
        (self.weapons.values())
            .find(|weapon| weapon.trigger == Trigger::Primary)
            .expect("a sheet with a gunner has one Primary weapon, and no other sheet is played")
    }

    /// What a shell is to a round, and the places for them by number, the main gun's; `None` on a
    /// tank whose main gun is fed from belts.
    pub(crate) fn racks(&self) -> Option<(&ShellBody, &[ShellPlace])> {
        (self.weapons.values()).find_map(|weapon| match &weapon.feed {
            Feed::Shells { shell, places, .. } => Some((shell, &places[..])),
            Feed::Belts { .. } => None,
        })
    }

    /// The rounds of the spare belts the tank sets out with; none without a belt-fed gun.
    pub(crate) fn spare_rounds(&self) -> u32 {
        (self.belts.as_ref()).map_or(0, |belts| belts.unit() * u32::from(belts.spare.0))
    }

    pub(crate) fn belts_of_its_guns(&self) -> &BeltSpec {
        (self.belts.as_ref()).expect("TankSpec::validate refuses a belt-fed gun without belts")
    }

    /// Why the sheet's weapons cannot be mounted, if they cannot: a weapon its own rules refuse
    /// ([`WeaponSpec::checked`]) or whose gun does not fire its rounds, belts without a gun or a gun
    /// without belts, more than one `Primary`, or a `Secondary` loaded shell by shell.
    /// Every consumer that resolves the main bore (`tank::spawn`'s rig, `command`)
    /// takes the first `Primary` it finds, and the number keys and the loading display speak of one
    /// gun with shells, so a second of either would be dropped unseen. A playable sheet with no
    /// `Primary` is refused by `check_rig`.
    fn check_armament(&self) -> Result<(), String> {
        let belt_fed = (self.weapons.iter())
            .find(|(_, weapon)| matches!(weapon.feed, Feed::Belts { .. }))
            .map(|(name, _)| name);
        match (belt_fed, &self.belts) {
            (Some(name), None) => {
                return Err(format!(
                    "weapon `{name}` is `Automatic` and the sheet has no `belts` — author what its \
                     machine guns fire"
                ));
            }
            (None, Some(_)) => {
                return Err("belts: no weapon is `Automatic` — remove it".into());
            }
            (Some(_), Some(_)) | (None, None) => {}
        }
        for (name, weapon) in &self.weapons {
            weapon
                .checked()
                .map_err(|err| format!("weapon `{name}`: {err}"))?;
            let field = match weapon.feed {
                Feed::Shells { .. } => "stowage",
                Feed::Belts { .. } => "the tank's belts.round",
            };
            for key in self.round_keys(weapon) {
                GunRegistry::shipped()
                    .round(&weapon.gun, key)
                    .map_err(|err| format!("weapon `{name}`, {field}: {err}"))?;
            }
            if let (Trigger::Secondary, Feed::Shells { .. }) = (weapon.trigger, &weapon.feed) {
                return Err(format!(
                    "weapon `{name}` is `Secondary` and loaded shell by shell — a second gun with \
                     shells is not built; mark it `Primary`, or feed it from a belt"
                ));
            }
        }
        let mut primaries: Vec<&str> = self
            .weapons
            .iter()
            .filter(|(_, weapon)| weapon.trigger == Trigger::Primary)
            .map(|(name, _)| name.as_str())
            .collect();
        primaries.sort_unstable();
        if primaries.len() > 1 {
            return Err(format!(
                "weapons {primaries:?} are all `Primary`; one weapon supplies the main bore, so \
                 mark the others `Secondary`"
            ));
        }
        Ok(())
    }

    /// The volume that what a round does on `node` is done to, by name: the node's own, or the
    /// component it is more of ([`VolumeSpec::PartOf`]). `None` for a node that is no volume.
    pub(crate) fn volume_on<'a>(&'a self, node: &str) -> Option<(&'a str, &'a VolumeSpec)> {
        let (name, volume) = self.volumes.get_key_value(node)?;
        let (name, volume) = match volume {
            VolumeSpec::PartOf(whole) => (self.volumes.get_key_value(whole))
                .expect("TankSpec::validate refuses a part of no component"),
            VolumeSpec::MainArmour | VolumeSpec::External | VolumeSpec::Component(_) => {
                (name, volume)
            }
        };
        Some((name, volume))
    }

    /// The volume that seats `station`: at most one does ([`Self::validate`]).
    pub(crate) fn seat(&self, station: CrewStation) -> Option<&str> {
        self.components(|component| component.crew == Some(station))
            .next()
    }

    /// The volumes whose function is `role`, in no order.
    pub(crate) fn of_function(&self, role: FunctionRole) -> impl Iterator<Item = &str> {
        self.components(move |component| {
            (component.function).is_some_and(|function| function.role == role)
        })
    }

    fn components(&self, which: impl Fn(&ComponentSpec) -> bool) -> impl Iterator<Item = &str> {
        (self.volumes.iter())
            .filter(move |(_, volume)| volume.component().is_some_and(&which))
            .map(|(node, _)| &**node)
    }

    /// Why the sheet's volumes cannot serve its crew swaps and gates, if they cannot: a part of no
    /// component, two volumes seating one crew station, a requirement naming a part no volume
    /// provides, or a member coefficient outside (0, 1].
    fn check_seats_and_gates(&self) -> Result<(), String> {
        for (node, volume) in &self.volumes {
            if let VolumeSpec::PartOf(whole) = volume
                && (self.volumes.get(whole).and_then(VolumeSpec::component)).is_none()
            {
                return Err(format!(
                    "volumes[{node:?}] is part_of {whole:?}, which is no component of the sheet — \
                     name the volume whose HP pool it shares"
                ));
            }
        }
        // A crew swap addresses a seat BY STATION on the wire (`command::CrewSwap::Start`), and both
        // the authority (`damage::apply_crew_swap_commands`) and the replica mirror
        // (`net::protocol::mirror_swap_from_net_crew`) resolve it to the FIRST seat wearing it: two
        // seats under one station are not separately addressable, and the two sides can resolve one
        // command to different seats. Duplicate FUNCTIONS carry no such vocabulary and stay legal —
        // `damage::part_facts` max-combines every provider of a role.
        let mut seats: std::collections::HashMap<CrewStation, &str> =
            std::collections::HashMap::new();
        for (node, volume) in &self.volumes {
            if let Some(seat) = volume.component().and_then(|component| component.crew)
                && let Some(first) = seats.insert(seat, node)
            {
                return Err(format!(
                    "volumes `{first}` and `{node}` both seat crew station {seat:?} — a swap \
                 addresses a seat by its station, so each station has one volume"
                ));
            }
        }
        // The game's damage model requires at least two crew in action to start a Battle.
        // Construction below that floor is an authoring fault, never a scored spawn knockout.
        if seats.len() < 2 {
            return Err(format!(
                "volumes.*.crew declares {} crew stations; a tank needs at least two — add \
                 volumes with distinct crew stations until at least two are declared",
                seats.len()
            ));
        }
        // Every gate closes over what the tank is built of: a Part a requirement names that no
        // declared volume provides (a crew facet or a function facet) is a quality nothing on this
        // tank can ever have, so the gate reads as permanently unmet.
        let provided: std::collections::HashSet<Part> = self
            .volumes
            .values()
            .filter_map(VolumeSpec::component)
            .flat_map(|volume| {
                volume
                    .crew
                    .map(Part::from)
                    .into_iter()
                    .chain(volume.function.map(|function| Part::from(function.role)))
            })
            .collect();
        if let ControlStaffing::Any(paths) = &self.drive_controls {
            if paths.is_empty() || paths.iter().any(Vec::is_empty) {
                return Err(
                    "drive_controls: author nonempty complete staffing paths, or use NotRequired"
                        .into(),
                );
            }
            for station in paths.iter().flatten() {
                if !seats.contains_key(station) {
                    return Err(format!(
                        "drive_controls names absent station {station:?}; declare its volume or remove the path"
                    ));
                }
            }
        }
        let mut requirements: Vec<(String, &Requirement)> = Vec::new();
        for (capability, requirement) in &self.capabilities {
            requirements.push((format!("capabilities[{capability:?}]"), requirement));
        }
        for (name, weapon) in &self.weapons {
            requirements.push((format!("weapons[\"{name}\"].fire"), &weapon.fire));
            requirements.push((format!("weapons[\"{name}\"].load"), &weapon.load));
            if let Feed::Shells { racks, .. } = &weapon.feed
                && let Some(refill) = racks.refill()
            {
                requirements.push((
                    format!("weapons[\"{name}\"].fire_mode.refill.by"),
                    &refill.by,
                ));
            }
        }
        for (node, servo) in &self.servos {
            requirements.push((format!("servos[\"{node}\"].requires"), &servo.requires));
        }
        if let Some(gunner) = &self.gunner {
            requirements.push(("gunner.requires".into(), &gunner.requires));
        }
        requirements.push(("commander.requires".into(), &self.commander.requires));
        for (field, requirement) in &requirements {
            for (index, group) in requirement.iter().enumerate() {
                if let Group::Graded(GradedGroup::Pool(members) | GradedGroup::Backup(members)) =
                    group
                    && members.is_empty()
                {
                    return Err(format!(
                        "{field}[{index}].members is empty — author at least one member, or remove the group for an ungated requirement"
                    ));
                }
            }
            if let Some(part) = requirement_parts(requirement)
                .into_iter()
                .find(|part| !provided.contains(part))
            {
                return Err(format!(
                    "{field} requires {part:?}, which no volume provides — declare the volume \
                 with that crew or function facet, or drop it from the requirement"
                ));
            }
            // A member's coefficient is its share (`Pool`) or ceiling (`Backup`) of full capability,
            // and every consumer reads a gate's effectiveness as a fraction of full.
            let is_share = |coefficient: f32| coefficient > 0.0 && coefficient <= 1.0;
            if let Some((coefficient, _)) =
                requirement_members(requirement).find(|(coefficient, _)| !is_share(*coefficient))
            {
                return Err(format!(
                    "{field} has a member coefficient of {coefficient}, but a member's share or \
                     ceiling is a fraction of full capability, in (0, 1] — author it there"
                ));
            }
        }
        // The game's driving and damage model reads both source conditions independently.
        // A productive path cannot bypass either source and conceal it from the task rate.
        let drive = &self.capabilities[&Capability::Drive];
        for source in [Part::Engine, Part::Transmission] {
            let mandatory = drive.iter().any(|group| match group {
                Group::Single(part) => *part == source,
                Group::Graded(GradedGroup::Pool(members) | GradedGroup::Backup(members)) => {
                    !members.is_empty() && members.iter().all(|(_, parts)| parts.contains(&source))
                }
            });
            if !mandatory {
                return Err(format!(
                    "capabilities[Drive] must require {source:?} on every productive path — add it as a mandatory group or to every member of a required Pool/Backup group"
                ));
            }
        }
        Ok(())
    }

    /// Every model node this sheet names, with the role it names it in — the canonical reference
    /// list, so no consumer (the bake gate, the source lint, a future editor) maintains a second
    /// vocabulary of RON field names. Sorted by role then name: the maps are unordered, and a
    /// report that reorders between runs is one nobody can diff.
    pub fn node_references(&self) -> Vec<NodeReference<'_>> {
        let mut references: Vec<NodeReference<'_>> = Vec::new();
        fn at(role: NodeRole, node: &str, field: String) -> NodeReference<'_> {
            NodeReference { role, node, field }
        }
        // `servos`, `volumes` and `compartments` are keyed BY the node name and `colliders`,
        // `shadow_proxies` and `flexible` are lists of them, so the field alone names the entry; the rest hold the name
        // inside a keyed or indexed one.
        references.extend(
            self.servos
                .keys()
                .map(|node| at(NodeRole::Servo, node, "servos".to_owned())),
        );
        references.extend(
            self.volumes
                .keys()
                .map(|node| at(NodeRole::Volume, node, "volumes".to_owned())),
        );
        references.extend(
            self.colliders
                .iter()
                .map(|collider| at(NodeRole::Collider, &collider.node, "colliders".to_owned())),
        );
        references.extend(
            self.compartments
                .keys()
                .map(|node| at(NodeRole::Compartment, node, "compartments".to_owned())),
        );
        references.extend(
            self.shadow_proxies
                .iter()
                .map(|node| at(NodeRole::ShadowProxy, node, "shadow_proxies".to_owned())),
        );
        references.extend(
            self.flexible
                .iter()
                .map(|node| at(NodeRole::Flexible, node, "flexible".to_owned())),
        );
        for (index, wheel) in self.roadwheels.iter().enumerate() {
            let node_field = RoadwheelSpec::node_field(index);
            references.push(at(NodeRole::Roadwheel, &wheel.node, node_field));
            let arm_field = RoadwheelSpec::arm_field(index);
            references.push(at(NodeRole::SwingArm, &wheel.arm, arm_field));
        }
        let shoes = &self.track.shoes;
        for (index, shoe) in shoes.iter().enumerate() {
            // A shoe that comes round again names no new node: one missing object is one finding.
            if shoes[..index].contains(shoe) {
                continue;
            }
            for (part, node) in [
                ("node", &shoe.node),
                ("pin_start", &shoe.pin_start),
                ("pin_end", &shoe.pin_end),
            ] {
                references.push(at(
                    NodeRole::Shoe,
                    node,
                    format!("track.shoes[{index}].{part}"),
                ));
            }
        }
        for (name, weapon) in &self.weapons {
            references.push(at(
                NodeRole::Weapon,
                &weapon.muzzle,
                format!("weapons[\"{name}\"].muzzle"),
            ));
            if let Some(barrel) = weapon.barrel.as_deref() {
                references.push(at(
                    NodeRole::Weapon,
                    barrel,
                    format!("weapons[\"{name}\"].barrel"),
                ));
            }
            if let Some(block) = weapon.block() {
                references.push(at(
                    NodeRole::Weapon,
                    &block.node,
                    format!("weapons[\"{name}\"].fire_mode.block.node"),
                ));
            }
            if let Feed::Shells { places, .. } = &weapon.feed {
                let nodes: BTreeSet<_> = places.iter().map(|place| &*place.on).collect();
                for node in nodes {
                    references.push(at(
                        NodeRole::Rack,
                        node,
                        format!("weapons[\"{name}\"].fire_mode.places"),
                    ));
                }
            }
        }
        if let Some(gunner) = &self.gunner {
            references.push(at(NodeRole::Servo, &gunner.yaw, "gunner.yaw".into()));
            references.push(at(NodeRole::Servo, &gunner.pitch, "gunner.pitch".into()));
        }
        references.push(at(
            NodeRole::Assembly,
            &self.turret.node,
            "turret.node".into(),
        ));
        let engine = &self.track.powertrain.transmission.engine;
        for (field, nodes) in engine.heard_from() {
            let field = format!("track.powertrain.transmission.{field}");
            references.extend((nodes.iter()).map(|node| at(NodeRole::Heard, node, field.clone())));
        }
        references.sort_unstable();
        references.dedup();
        references
    }

    /// Every node that turns on an axle or a pivot of the running gear: the road wheels with their
    /// arms, the sprockets and the idlers.
    pub fn running_gear_nodes(&self) -> impl Iterator<Item = &str> {
        let ends = [&self.track.sprocket.nodes, &self.track.idler.nodes];
        (self.roadwheels.iter())
            .flat_map(|wheel| [&*wheel.node, &*wheel.arm])
            .chain((ends.into_iter()).flat_map(|nodes| [&*nodes.left, &*nodes.right]))
    }

    /// Every node drawn, if at all, with the model's own material rather than one the registry
    /// names: collision and shadow proxies, compartments, the track shoes, which the belt draws, and
    /// their box.
    pub fn own_material_nodes(&self) -> impl Iterator<Item = &str> {
        (self.colliders.iter().map(|collider| &*collider.node))
            .chain(self.shadow_proxies.iter().map(String::as_str))
            .chain(self.compartments.keys().map(String::as_str))
            .chain(self.track.shoes.iter().map(|shoe| &*shoe.node))
            .chain([crate::track::marker_model::LINK_BOX])
    }

    /// The nodes of its recoiling barrels, in no order.
    pub(crate) fn barrels(&self) -> impl Iterator<Item = &String> {
        (self.weapons.values()).filter_map(|weapon| weapon.barrel.as_ref())
    }

    /// The breech blocks of its guns, in no order.
    pub(crate) fn blocks(&self) -> impl Iterator<Item = &BlockSpec> {
        self.weapons.values().filter_map(WeaponSpec::block)
    }

    /// Every node the sheet moves relative to its parent, but the sprockets and idlers, which the belt
    /// turns: servo frames, recoiling barrels, breech blocks, roadwheel stations and their arms. A rigid
    /// stand-in parented above one of them cannot follow it.
    pub fn articulated_nodes(&self) -> impl Iterator<Item = &str> {
        self.servos
            .keys()
            .map(String::as_str)
            .chain(self.barrels().map(String::as_str))
            .chain(self.blocks().map(|block| &*block.node))
            .chain((self.roadwheels.iter()).flat_map(|wheel| [&*wheel.node, &*wheel.arm]))
    }

    /// Fail-fast semantic validation past what serde's shape check catches (ADR-0011: a competitive
    /// sim never runs on silently-bricked stats). serde proves the *fields* exist and typecheck; this
    /// proves the *values* yield a weapon that can actually fire and cycle. Each rejection names the
    /// offending weapon. Called as a tank's folder is read (`bake::read_asset`).
    ///
    /// The rejections and their failure modes:
    /// - A weapon that cannot be loaded, fired or recoil ([`Self::check_armament`]); its delays, its
    ///   belts' unit and its gun's mechanism are refused before, while parsing.
    /// - Hull or turret body data (mass, inertia extents) that is not finite and positive.
    ///
    /// The gun's own numbers are the gun registry's to refuse (`crate::guns`), its cyclic rate among
    /// them.
    ///
    /// Deliberately NOT rejected (documented so a future editor does not "tighten" them into bugs):
    /// - `tracer_every: 0` on the belts — a tracerless "stealth belt".
    ///
    /// An admitted sheet yields the nominal transmission it parsed
    /// ([`TrackSpec::nominal_transmission_params`]), which spawn builds from.
    pub fn validate(&self) -> Result<TransmissionParams, BevyError> {
        crate::kind::words::legible(&self.display_name)
            .map_err(|fault| format!("display_name: {fault}"))?;
        // DERIVED: the wire addresses weapon slots with a u8, including slot zero.
        if self.weapons.len() > u8::MAX as usize + 1 {
            return Err(
                "weapons: at most 256 slots fit the wire; remove excess weapon entries".into(),
            );
        }
        // Components: an HP pool of zero is a component that is dead on arrival, and one past
        // `MAX_POOL_POINTS` is one no pool holds in pool units.
        for (node, volume) in &self.volumes {
            let Some(volume) = volume.component() else {
                continue;
            };
            if volume.hp == 0 {
                return Err(format!("component `{node}`: hp must be > 0 (got 0)").into());
            }
            if volume.hp > crate::ballistics::MAX_POOL_POINTS {
                return Err(format!(
                    "component `{node}`: hp must be at most {} (got {})",
                    crate::ballistics::MAX_POOL_POINTS,
                    volume.hp
                )
                .into());
            }
        }
        for (node, servo) in &self.servos {
            if let Some(fault) = servo.admission_fault() {
                return Err(format!("servo `{node}`: {fault}").into());
            }
        }
        // Both declared node lists are required structure — a tank with no collision proxy falls
        // through the world, one with no roadwheel on a side has no belt to drive — and a duplicate
        // is a node bound twice, which for roadwheels silently shifts every later wire slot.
        if self.colliders.is_empty() {
            return Err("colliders must declare at least one collision-proxy node".into());
        }
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for collider in &self.colliders {
            let name = &collider.node;
            if !seen.insert(name.as_str()) {
                return Err(format!("colliders declares `{name}` twice").into());
            }
        }
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for wheel in &self.roadwheels {
            for node in [&wheel.node, &wheel.arm] {
                if !seen.insert(node) {
                    return Err(format!(
                        "roadwheels names `{node}` twice; give every wheel a node and an arm of its own"
                    )
                    .into());
                }
            }
        }
        for side in [crate::tank::TrackSide::Left, crate::tank::TrackSide::Right] {
            if !self.roadwheels.iter().any(|wheel| wheel.side == side) {
                return Err(format!("roadwheels declares no station on the {side:?} track").into());
            }
        }
        self.check_running_gear_contacts()?;
        // Track: values that parse but can never wrap a running gear. What needs the model's
        // measured wheels and arms is `RigGeom::build`'s to refuse.
        let t = &self.track;
        if !(3..=crate::track::belt_draw::MAX_BELT_LINKS).contains(&t.link_count) {
            return Err(format!("track.link_count must be in 3..={} (got {}); reduce the count or widen the belt table's record address",
                crate::track::belt_draw::MAX_BELT_LINKS, t.link_count).into());
        }
        if t.sprocket.teeth < 3 {
            return Err("track.sprocket.teeth must be >= 3 to form a pin polygon".into());
        }
        t.check_shoe_repeat()?;
        let turret = &self.turret;
        self.check_rig()?;
        // The hull's and the turret's body data: `Mass` and the cuboid `AngularInertia` are built
        // from these at spawn, and a zero or NaN one is a body the solver cannot integrate.
        for (what, value) in [
            ("mass", self.mass),
            ("inertia_extents.0", self.inertia_extents.0),
            ("inertia_extents.1", self.inertia_extents.1),
            ("inertia_extents.2", self.inertia_extents.2),
            ("turret.mass", turret.mass.0),
            ("turret.inertia_extents.0", turret.inertia_extents.0.0),
            ("turret.inertia_extents.1", turret.inertia_extents.0.1),
            ("turret.inertia_extents.2", turret.inertia_extents.0.2),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{what} must be finite and > 0 (got {value})").into());
            }
        }
        if self.mass <= turret.mass.0 {
            return Err("mass must exceed turret.mass to leave a hull after detachment; increase mass or correct turret.mass".into());
        }
        let moments = self.hull_angular_inertia().principal;
        if !moments.is_finite() || moments.cmple(Vec3::ZERO).any() {
            return Err(
                "mass/inertia_extents yield non-finite or non-positive full-vehicle moments; \
                        author mass and box dimensions whose derived cuboid moments are finite \
                        and positive on every axis"
                    .into(),
            );
        }
        let moments = turret.angular_inertia().principal;
        if !moments.is_finite() || moments.cmple(Vec3::ZERO).any() {
            return Err("turret.mass/inertia_extents yield an unrepresentable axis inertia; author dimensions and mass with finite positive cuboid moments".into());
        }
        if !turret.traverse_gear.beside_node().is_finite() {
            return Err("turret.traverse_gear must be finite; author the middle of the gear that turns the turret, in metres beside its node".into());
        }
        // Four view nodes the belt binds by name: a blank or repeated one binds two roles to one
        // node, or none.
        let gear = [
            &t.sprocket.nodes.left,
            &t.sprocket.nodes.right,
            &t.idler.nodes.left,
            &t.idler.nodes.right,
        ];
        for (i, name) in gear.iter().enumerate() {
            if name.is_empty() || gear[..i].contains(name) {
                return Err(format!(
                    "track.sprocket/idler nodes must be four distinct non-empty names (got `{name}`)"
                )
                .into());
            }
        }
        for wheel in &self.roadwheels {
            for node in [&wheel.node, &wheel.arm] {
                if gear.contains(&node) {
                    return Err(format!("roadwheels names `{node}`, which is also a sprocket/idler; author one running-gear role per node").into());
                }
            }
        }
        // Both hinge stops are MAGNITUDES, so both must be positive; 90° is the ceiling because a
        // joint that folds further has already buried the next shoe in this one on any real track.
        // Checked in the AUTHORED unit (degrees) so the error quotes what the author typed.
        for (field, value) in [
            ("link_angle.inward_deg", t.link_angle.inward_deg),
            ("link_angle.outward_deg", t.link_angle.outward_deg),
        ] {
            if !value.is_finite() || value <= 0.0 || value > 180.0 {
                return Err(format!(
                    "track.{field} must be a magnitude in (0, 180] degrees (got {value})"
                )
                .into());
            }
        }
        let sprocket_demand_deg = 360.0 / t.sprocket.teeth as f32;
        if t.link_angle.inward_deg < sprocket_demand_deg {
            return Err(format!("track.link_angle.inward_deg must cover the sprocket's {sprocket_demand_deg} degree tooth pitch; correct the usable articulation or tooth count").into());
        }
        if !t.hinge_torque.is_finite() || t.hinge_torque < 0.0 {
            return Err(format!(
                "track.hinge_torque must be finite and >= 0 (got {})",
                t.hinge_torque
            )
            .into());
        }
        // Suspension divisions require finite positive authored support parameters.
        for (field, value) in [
            ("suspension.ride_frequency", t.suspension.ride_frequency),
            ("suspension.damping_ratio", t.suspension.damping_ratio),
            ("suspension.bump_stop", t.suspension.bump_stop),
            ("suspension.engage", t.suspension.engage),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("track.{field} must be finite and > 0 (got {value})").into());
            }
        }
        // Structural rules need no geometry. Running-gear admission checks the physical
        // tables, side inertia equality and coupling divisor against the actual pitch radius.
        let transmission = t.nominal_transmission_params(&self.roadwheels, self.mass)?;
        let engine = &t.powertrain.transmission.engine;
        if engine.cylinders.0 < 1 {
            return Err("engine.cylinders must be >= 1 (got 0)".into());
        }
        let notes = engine.exhaust.notes_hz.0;
        if !(notes.iter()).all(|hz| hz.is_finite() && *hz > 0.0) {
            return Err(format!("engine.exhaust.notes_hz must be above 0 (got {notes:?})").into());
        }
        for (field, nodes) in engine.heard_from() {
            if !matches!(nodes, [_]) && !matches!(nodes, [one, other] if one != other) {
                return Err(format!(
                    "{field} must name one part of the model, or two: one for each side the engine \
                     is heard from (got {nodes:?})"
                )
                .into());
            }
        }
        // A capability the sheet does not key reads as unavailable to every consumer, so each one is
        // stated before its requirement is inspected.
        if let Some(missing) = Capability::ALL
            .iter()
            .find(|capability| !self.capabilities.contains_key(capability))
        {
            return Err(format!(
                "capabilities states no `{}` — key every capability and author its required sources",
                missing.label()
            )
            .into());
        }
        let hull_db = self.hull_keeps_out_db.0;
        if !(hull_db.is_finite() && hull_db >= 0.0) {
            return Err(format!(
                "hull_keeps_out_db must be finite and at least 0 dB (got {hull_db}) — a hull makes \
                 no shot louder"
            )
            .into());
        }
        self.check_seats_and_gates()?;
        self.check_armament()?;
        self.check_views()?;
        Ok(transmission)
    }

    fn check_views(&self) -> Result<(), String> {
        // The field is a DIVISOR downstream: the LOD ladders derive every switch distance through
        // `2·tan(fov/2)` (`view::ViewFacts::sub_pixel_distance_m`). A NaN there compares false
        // against every distance and draws no ground, and a negative inverts the ladder.
        let field = self.commander.field_deg.0;
        if !(field > 0.0 && field < 180.0) {
            return Err(format!(
                "commander.field_deg must lie in (0, 180) degrees, short of a perspective's half \
                 circle (got {field})"
            ));
        }
        // The sight's zero line runs from its lens to the bore this far ahead
        // (`firecontrol::lay::SightLine::new`), so from a lens as far off it has no direction.
        let lined_up_at = crate::sight::look::get().lined_up_at_m.0;
        if let Some(gunner) = &self.gunner {
            let lens = &gunner.sight.lens;
            for (field, place) in [
                ("left_m", lens.left_m.0),
                ("up_m", lens.up_m.0),
                ("ahead_m", lens.ahead_m.0),
            ] {
                // Never so of a NaN.
                let short = place.abs() < lined_up_at;
                if !short {
                    return Err(format!(
                        "gunner.sight.lens.{field} must be finite and short of the {lined_up_at} m \
                         its sight is lined up at (got {place}); author the lens's place on the gun"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What no gate judges of a shipped sheet: its clutch carries the engine's best torque, without
    /// which no gear pulls at full throttle, and no collision proxy hangs on a servo, which would
    /// steer the hull's own shape.
    #[test]
    fn the_shipped_sheets_hold_the_relations_no_gate_judges() {
        for kind in crate::kind::shipped_kinds() {
            let id = kind.id();
            let drive = kind.drivetrain().trans();
            let peak = drive.torque_at(drive.peak_torque_rpm);
            assert!(
                drive.clutch_capacity >= peak,
                "{id}: a clutch of {} N m slips under {peak} N m",
                drive.clutch_capacity
            );
            let sheet = kind.sheet();
            for collider in &sheet.colliders {
                assert!(
                    !sheet.servos.contains_key(&collider.node),
                    "{id}: collider `{}` is also a servo mount",
                    collider.node
                );
            }
        }
    }

    /// Each declared contact datum is refused at the sheet edge; the running gear and view
    /// rely on finite radii, nonempty tread surfaces and a finite sprocket datum.
    #[test]
    fn running_gear_contact_data_has_a_complete_domain() {
        let mut spec = fixture();
        spec.roadwheels[0].tread.radius = f32::NAN;
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("tread.radius")
        );
        let mut spec = fixture();
        spec.roadwheels[0].tread.spans.clear();
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("tread.spans")
        );
        let mut spec = fixture();
        spec.roadwheels[0].tread.spans[0] = (1.0, -1.0);
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("tread.spans")
        );
        let mut spec = fixture();
        spec.track.pin_plane_x.left = spec.track.pin_plane_x.right;
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("pin_plane_x")
        );
        let mut spec = fixture();
        spec.track.idler.radius.left = 0.0;
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("idler.radius")
        );
        let mut spec = fixture();
        spec.track.sprocket.first_shoe_rad.right = f32::INFINITY;
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("first_shoe_rad")
        );
    }

    /// FIXTURE DATA: the fixture sheet with one shoe per name.
    fn listing(names: &[&str]) -> TankSpec {
        let mut spec = fixture();
        spec.track.shoes = names.iter().map(|name| ShoeSpec::fixture(name)).collect();
        spec
    }

    /// A list whose length does not divide the links breaks where the belt closes; one that does not
    /// divide the teeth puts another shoe on a tooth at each turn. The belt's draw and the gear law
    /// rely on both, so the sheet is refused by field. A name may repeat.
    #[test]
    fn a_shoe_list_closes_on_the_belt_and_on_the_sprocket() {
        let verdict = |names: &[&str], links: usize, teeth: u32| {
            let mut spec = listing(names);
            spec.track.link_count = links;
            spec.track.sprocket.teeth = teeth;
            (spec.validate().map(|_| ())).map_err(|fault| fault.to_string())
        };
        for (names, links, teeth) in [
            (vec!["A"], 79, 17),
            (vec!["A", "B"], 80, 16),
            (vec!["A", "A", "A", "S"], 80, 16),
        ] {
            assert_eq!(verdict(&names, links, teeth), Ok(()), "{names:?}");
        }
        for (names, links, teeth, field) in [
            (vec![], 80, 16, "track.shoes must list"),
            (vec!["A", "B"], 81, 16, "track.link_count 81"),
            (vec!["A", "B"], 80, 17, "track.sprocket.teeth 17"),
        ] {
            let fault = verdict(&names, links, teeth).expect_err("the list does not close");
            assert!(
                fault.contains(field) && fault.contains("track.shoes"),
                "{fault}"
            );
        }
    }

    /// The bake and the Blender lint look for each node the list names, a shoe's pins included, and
    /// report a missing one once however often its shoe comes round.
    #[test]
    fn every_listed_shoe_names_its_nodes_once() {
        let spec = listing(&["A", "A", "S"]);
        let references = spec.node_references();
        let shoes: Vec<(&str, &str)> = (references.iter())
            .filter(|reference| reference.role == NodeRole::Shoe)
            .map(|reference| (reference.field.as_str(), reference.node))
            .collect();
        assert_eq!(
            shoes,
            [
                ("track.shoes[0].node", "A"),
                ("track.shoes[0].pin_end", "A_End"),
                ("track.shoes[0].pin_start", "A_Start"),
                ("track.shoes[2].node", "S"),
                ("track.shoes[2].pin_end", "S_End"),
                ("track.shoes[2].pin_start", "S_Start"),
            ]
        );
    }

    /// The MUTATION BATTERY's subject: a fictional vehicle that authors every block a rejection
    /// case flips, and nothing else. The shipped sheet is deliberately NOT the subject — a
    /// mutation battery riding on it turns every deliberate tuning or content edit (a pulled
    /// sound block, a re-anchored ladder) into a test break, which is friction with no bug behind
    /// it. Its numbers are round and meaningless; the only thing asserted about them is that
    /// `validate()` accepts the sheet unmutated (`the_fixture_sheet_is_valid_unmutated`), which is
    /// what makes each mutation's rejection attributable to the mutation.
    pub(super) const FIXTURE_RON: &str = r#"#![enable(implicit_some)]
TankSpec(
    display_name: "Fixture",
    mass: 30_000.0,
    inertia_extents: (3.0, 2.0, 6.0),
    turret: (node: "Turret_Yaw", mass: (5_000.0, Fixture("fixture assembly mass")), inertia_extents: ((2.0, 1.0, 2.0), Fixture("fixture assembly box")), traverse_gear: (left_m: (0.5, Fixture("gear")), up_m: (0.1, Fixture("gear")), ahead_m: (0.2, Fixture("gear")))),
    gunner: Some((
        yaw: "Turret_Yaw",
        pitch: "Cannon_Sight",
        sight: (
            lens: (left_m: (0.3, Fixture("lens")), up_m: (0.05, Fixture("lens")), ahead_m: (0.1, Fixture("lens"))),
            instrument: "tsh_16",
        ),
        requires: [Gunner, Breech],
    )),
    commander: (field_deg: (60.0, Fixture("view")), eyes: (left_m: (0.3, Fixture("eyes")), up_m: (1.5, Fixture("eyes")), ahead_m: (-0.2, Fixture("eyes"))), requires: []),
    hull_keeps_out_db: (20.0, Fixture("a hull")),
    track: (
        pin_plane_x: (left: -1.3, right: 1.3),
        shoes: [(node: "Shoe", pin_start: "Shoe_Start", pin_end: "Shoe_End", mass: (20.0, Fixture("fixture link assembly")))],
        substance: "TrackSteel",
        link_count: 80,
        hinge_torque: 30.0,
        link_angle: (inward_deg: 40.0, outward_deg: 18.0),
        sprocket: (spin_inertia_kgm2: ((left: 4.0, right: 4.0), Fixture("fixture sprockets")), teeth: 16, first_shoe_rad: (left: 0.0, right: 0.0), nodes: (left: "Sprocket_L", right: "Sprocket_R")),
        idler: (spin_inertia_kgm2: ((left: 4.0, right: 4.0), Fixture("fixture idlers")), radius: (left: 0.4, right: 0.4), nodes: (left: "Idler_L", right: "Idler_R")),
        powertrain: (
            transmission: (
                engine: (
                    idle_rpm: (600.0, Fixture("fixture idle")),
                    governed_rpm: (2000.0, Fixture("fixture governor")),
                    crank_limit_rpm: (2400.0, Fixture("fixture crank limit")),
                    rated_rpm: (2400.0, Fixture("fixture gear-speed anchor")),
                    cylinders: (6, Fixture("fixture cylinders")),
                    fuel: (Petrol, Fixture("fixture fuel")),
                    exhaust: (notes_hz: ((40.0, 80.0, 160.0), Fixture("fixture pipes")), silenced: (false, Fixture("fixture pipes")), nodes: ["Exhaust"]),
                    fans: ["Fan_L", "Fan_R"],
                    torque_curve: ([(700.0, 1000.0), (2000.0, 1200.0), (2400.0, 1100.0)], Fixture("fixture curve")),
                    drag_fraction: (0.25, Fixture("fixture motoring drag")),
                    inertia_kgm2: (4.0, Fixture("fixture crank")),
                    clutch_capacity_nm: (1600.0, Fixture("fixture main clutch")),
                ),
                gearbox: (
                    forward_speeds_kmh: ([5.0, 8.0, 12.0, 18.0], Fixture("fixture gear speeds")),
                    reverse_speeds_kmh: ([5.0, 8.0], Fixture("fixture gear speeds")),
                    launch_gears: (4, Fixture("fixture launch limit")),
                    max_step: (3, Fixture("fixture shift reach")),
                    shift_secs: (0.3, Fixture("fixture shift interruption")),
                ),
                sings: (WithCrank(20), Fixture("fixture gear")),
                steering: Geared(
                    radii: ([(4.0, 12.0), (6.4, 19.2), (9.6, 28.8), (14.4, 43.2)], Fixture("fixture radii")),
                    reverse_radii: ([(4.0, 12.0), (6.4, 19.2)], Fixture("fixture radii")),
                    capacity: (100_000.0, Fixture("fixture steering gear")),
                    radius_rounding_share: (0.01, Fixture("relative radius-table rounding bound: one percent")),
                    neutral_hold: None,
                ),
                brakes: (
                    rating: RatedSlope((30.0, Fixture("rated climbing slope"))),
                    static_factor: (1.5, Fixture("fixture breakaway over sliding torque")),
                ),
            ),
        ),
        suspension: (
            ride_frequency: 1.2,
            damping_ratio: 0.35,
            bump_stop: 0.2,
            engage: 0.02,
        ),
    ),
    servos: {
        "Turret_Yaw": (role: Yaw, drive: Hand(hand_rate: (30.0, Fixture("fixture hand rate"))), travel: Continuous, requires: [Gunner]),
        "Cannon_Sight": (role: Pitch, drive: Hand(hand_rate: (10.0, Fixture("fixture pitch rate"))), travel: Limited(min: -10.0, max: 20.0), requires: [Gunner]),
    },
    volumes: {
        "Gunner": (crew: Gunner),
        "Driver": (crew: Driver),
        "Breech": (hp: 80, function: Breech, supply: Held),
        "Engine": (hp: 80, function: Engine, supply: Whole),
        "Transmission": (hp: 80, function: Transmission, supply: Held),
        "Hull_Plate": (main: true),
        "Wheel_L_0": (external: true),
        "Wheel_R_0": (external: true),
    },
    compartments: {"Crew_Compartment": Crew},
    colliders: [(node: "Hull_Collider", substance: "RHA")],
    shadow_proxies: [],
    flexible: [],
    roadwheels: [
        (node: "Wheel_L_0", arm: "Arm_L_0", side: Left, spin_inertia_kgm2: (8.0, Fixture("fixture station")), tread: (radius: 0.4, spans: [(-0.1, 0.1)])),
        (node: "Wheel_R_0", arm: "Arm_R_0", side: Right, spin_inertia_kgm2: (8.0, Fixture("fixture station")), tread: (radius: 0.4, spans: [(-0.1, 0.1)])),
    ],
    weapons: {
        "Cannon": (
            trigger: Primary,
            muzzle: "Cannon_Muzzle",
            bore_length: (1.0, Fixture("fixture construction")),
            barrel: "Cannon_Recoil",
            gun: "kwk36_l56",
            fire_mode: Single(
                stowage: [
                    (round: "88mm_AP", count: (3, Fixture("fixture"))),
                    (round: "88mm_APCR", count: (2, Fixture("fixture"))),
                ],
                shell: (radius: (0.05, Fixture("fixture")), substance: "Ammunition"),
                places: [
                    (racks: ([(on: "Turret_Yaw", places: [
                        ((0.0, 0.0, 1.0), (0.9, 0.0, 1.0)),
                        ((0.0, 0.2, 1.0), (0.9, 0.2, 1.0)),
                    ])], Fixture("fixture")), load_secs: (3.0, Fixture("fixture"))),
                    (racks: ([(on: "Hull", places: [
                        ((0.0, 0.0, 0.0), (0.0, 0.9, 0.0)),
                        ((0.2, 0.0, 0.0), (0.2, 0.9, 0.0)),
                        ((0.4, 0.0, 0.0), (0.4, 0.9, 0.0)),
                        ((0.6, 0.0, 0.0), (0.6, 0.9, 0.0)),
                    ])], Fixture("fixture")), load_secs: (5.0, Fixture("fixture"))),
                ],
                refill: (secs: (5.0, Fixture("fixture")), by: [Driver]),
            ),
            recoil: (kick: 10.0, stiffness: 90.0, damping: 14.0, max_length: (0.5, Fixture("fixture"))),
            fire: [Gunner, Breech],
            load: [Driver],
        ),
        "MG": (
            trigger: Secondary,
            muzzle: "MG_Muzzle",
            bore_length: (1.0, Fixture("fixture construction")),
            gun: "mg34",
            fire_mode: Automatic(change_secs: (3.0, Fixture("fixture"))),
            fire: [],
            load: [],
        ),
    },
    belts: (
        round: "7.9mm_AP",
        unit: (100, Fixture("fixture")),
        held_in: (Bag, Fixture("fixture")),
        spare: (9, Fixture("fixture")),
        tracer_every: (5, Fixture("fixture")),
    ),
    capabilities: { Drive: [Engine, Transmission] },
    drive_controls: NotRequired,
)
"#;

    /// The game's damage model: construction must admit the two-crew floor before spawn;
    /// scoring and device ownership rely on a valid sheet starting in action.
    #[test]
    fn validate_refuses_fewer_than_two_crew_stations() {
        for count in [1, 0] {
            let mut spec = fixture();
            spec.volumes.retain(|_, volume| {
                volume.component().is_none_or(|part| {
                    part.crew
                        .is_none_or(|seat| count == 1 && seat == CrewStation::Gunner)
                })
            });
            let error = spec
                .validate()
                .expect_err("a tank below the crew floor must refuse before play")
                .to_string();
            assert!(
                error.contains("volumes")
                    && error.contains("crew")
                    && error.contains("at least two"),
                "{error}"
            );
        }
    }

    /// A fresh, unmutated [`FIXTURE_RON`] sheet.
    fn fixture() -> TankSpec {
        ron::de::from_str(FIXTURE_RON).expect("the fixture sheet must parse")
    }

    /// The fixture's declared transmission block, for the mutation closures to flip a field in.
    fn fixture_transmission(spec: &mut TankSpec) -> &mut TransmissionSpec {
        &mut spec.track.powertrain.transmission
    }

    /// A volume entry is exactly one of main armour, external armour, a component or more of one:
    /// the armour tags and `part_of` carry no component facet, a component other than a crew
    /// station authors an hp pool, and a crew station authors none and carries the shared crew pool,
    /// so no tank file can give its crew a pool of its own. A function volume declares what its pool
    /// supplies, and only a function volume does: a module whose supply nobody stated has no
    /// consequence law.
    #[test]
    fn a_volume_entry_is_main_external_a_component_or_part_of_one() {
        // The extension the shipped sheets declare.
        let parse = |text: &str| {
            ron::de::from_str::<VolumeSpec>(&format!("#![enable(implicit_some)]\n{text}"))
        };
        assert!(matches!(
            parse("(external: true)"),
            Ok(VolumeSpec::External)
        ));
        assert!(matches!(parse("(main: true)"), Ok(VolumeSpec::MainArmour)));
        let crew = parse("(crew: Driver)").expect("a crew station parses");
        let crew = crew.component().expect("it is a component");
        assert_eq!(
            crew.hp,
            crate::ballistics::box_classes::BoxClasses::shipped().crew_hp()
        );
        assert_eq!(crew.crew, Some(CrewStation::Driver));
        let part = parse("(part_of: \"Breech\")").expect("more of a component parses");
        assert!(matches!(&part, VolumeSpec::PartOf(whole) if whole == "Breech"));
        assert!(part.component().is_none(), "it has no HP pool of its own");
        let module = parse("(hp: 20, external: false)").expect("a module parses");
        assert_eq!(module.component().expect("it is a component").hp, 20);
        let function = parse("(hp: 20, function: Engine, supply: Whole)").expect("a module parses");
        assert_eq!(
            function.component().expect("it is a component").function,
            Some(ModuleFunction {
                role: FunctionRole::Engine,
                supply: ModuleSupply::Whole,
            })
        );
        for refused in [
            "(main: true, hp: 20)",
            "(main: true, external: true)",
            "(main: false)",
            "(external: true, hp: 20)",
            "(external: true, crew: Driver)",
            "(external: true, function: Engine)",
            "(external: true, supply: Held)",
            "(hp: 20, function: Engine)",
            "(hp: 20, supply: Whole)",
            "()",
            "(external: false)",
            "(hp: 30, crew: Driver)",
            "(part_of: \"Breech\", hp: 20)",
            "(part_of: \"Breech\", main: true)",
            "(part_of: \"Breech\", external: true)",
            "(part_of: \"Breech\", supply: Held)",
        ] {
            assert!(parse(refused).is_err(), "`{refused}` must not parse");
        }
    }

    /// A node keyed twice in `volumes` is refused at parse. Invariant: a plain map keeps the last
    /// of two declarations, so the first would silently vanish; a node has exactly one role.
    #[test]
    fn a_repeated_volume_key_is_refused_at_parse() {
        let doubled = FIXTURE_RON.replacen(
            "\"Hull_Plate\": (main: true),",
            "\"Hull_Plate\": (main: true),\n        \"Hull_Plate\": (external: true),",
            1,
        );
        assert_ne!(doubled, FIXTURE_RON, "the fixture keys Hull_Plate");
        let err = ron::de::from_str::<TankSpec>(&doubled)
            .err()
            .expect("a repeated key must not parse");
        assert!(err.to_string().contains("twice"), "{err}");
    }

    /// Link counts must fit the renderer's record format before any rig/table allocation.
    /// The asset gate owns this bound; a conversion failure during draw must be unreachable.
    #[test]
    fn link_counts_beyond_the_table_address_refuse_at_admission() {
        let mut spec = fixture();
        spec.track.link_count = crate::track::belt_draw::MAX_BELT_LINKS + 1;
        assert!(
            spec.validate()
                .unwrap_err()
                .to_string()
                .contains("track.link_count")
        );
    }

    /// The mutation battery's one baseline: unmutated, the fixture passes. Without this, a
    /// rejection proves nothing — it could be the fixture rather than the mutation.
    #[test]
    fn the_fixture_sheet_is_valid_unmutated() {
        fixture()
            .validate()
            .expect("the mutation fixture must be valid before any mutation");
    }

    /// The belt binds its sprocket and idler view nodes by the sheet's names, so two roles on one
    /// node (or a blank) must be refused, and `side_of` must map each declared name to its side.
    #[test]
    fn running_gear_nodes_are_four_distinct_names() {
        let mut spec = fixture();
        spec.track.idler.nodes.left = spec.track.sprocket.nodes.right.clone();
        assert!(spec.validate().is_err());
        let mut spec = fixture();
        spec.track.idler.nodes.right = String::new();
        assert!(spec.validate().is_err());
        let spec = fixture();
        assert_eq!(spec.track.sprocket.nodes.side_of("Sprocket_L"), Some(0));
        assert_eq!(spec.track.sprocket.nodes.side_of("Sprocket_R"), Some(1));
        assert_eq!(spec.track.sprocket.nodes.side_of("Idler_L"), None);
        assert_eq!(spec.track.idler.nodes.side_of("Idler_R"), Some(1));
    }

    /// The game and sandbox bind one running-gear role to each authored node, and each arm to one
    /// wheel. A node in two would take contradictory poses; the spec gate must refuse it by name.
    #[test]
    fn running_gear_roles_cannot_share_a_node() {
        let shared: [fn(&mut TankSpec) -> String; 4] = [
            |spec| {
                spec.roadwheels[0].node = spec.track.sprocket.nodes.left.clone();
                spec.roadwheels[0].node.clone()
            },
            |spec| {
                spec.roadwheels[0].arm = spec.track.idler.nodes.left.clone();
                spec.roadwheels[0].arm.clone()
            },
            |spec| {
                spec.roadwheels[0].arm = spec.roadwheels[0].node.clone();
                spec.roadwheels[0].arm.clone()
            },
            |spec| {
                spec.roadwheels[0].arm = spec.roadwheels[1].arm.clone();
                spec.roadwheels[0].arm.clone()
            },
        ];
        for share in shared {
            let mut spec = fixture();
            let node = share(&mut spec);
            let fault = spec.validate().expect_err(&node).to_string();
            assert!(fault.contains(&format!("`{node}`")), "{fault}");
        }
    }

    /// A field that is no view is refused at the sheet: the terrain ladder divides by it, and a
    /// NaN there draws no ground with nothing pointing back at this file.
    #[test]
    fn validate_rejects_a_field_that_is_not_a_view() {
        for field in [0.0, -45.0, 180.0, f32::INFINITY, f32::NAN] {
            let mut spec = fixture();
            spec.commander.field_deg.0 = field;
            let error = spec.validate().unwrap_err().to_string();
            assert!(error.contains("commander.field_deg"), "{field}: {error}");
        }
    }

    /// The sight's zero line starts at the lens, so a lens nowhere, or past where the sight is lined
    /// up, is refused by file and field rather than by the panic where the line is drawn.
    #[test]
    fn validate_rejects_a_lens_off_its_gun() {
        type Field = fn(&mut LensPlace) -> &mut Sourced<f32>;
        let fields: [(&str, Field); 3] = [
            ("left_m", |lens| &mut lens.left_m),
            ("up_m", |lens| &mut lens.up_m),
            ("ahead_m", |lens| &mut lens.ahead_m),
        ];
        let lined_up_at = crate::sight::look::get().lined_up_at_m.0;
        for (name, field) in fields {
            for place in [f32::NAN, f32::INFINITY, f32::MAX, lined_up_at] {
                let mut spec = fixture();
                let gunner = spec.gunner.as_mut().expect("the fixture is armed");
                field(&mut gunner.sight.lens).0 = place;
                let error = spec.validate().unwrap_err().to_string();
                assert!(
                    error.contains(&format!("gunner.sight.lens.{name}")),
                    "{place}: {error}"
                );
            }
        }
    }

    /// Asset authors need the mount and the field on a refusal at the edge where a sheet's seconds
    /// become ticks.
    #[test]
    fn the_weapon_edge_names_invalid_mounts() {
        // DERIVED fixture duration: beyond the default timestep's signed deadline horizon.
        let invalid = FIXTURE_RON.replace("load_secs: (3.0,", "load_secs: (100000000.0,");
        let err = ron::de::from_str::<TankSpec>(&invalid)
            .err()
            .expect("invalid duration is refused while parsing")
            .to_string();
        assert!(err.contains("Cannon") && err.contains("load_secs"), "{err}");
    }

    /// The fixture's mount `base` as authored, but on `fire_mode`.
    fn raw_weapon(base: &str, fire_mode: FireMode) -> WeaponSpecFile {
        let sheet = fixture();
        let weapon = &sheet.weapons[base];
        WeaponSpecFile {
            trigger: weapon.trigger,
            muzzle: weapon.muzzle.clone(),
            bore_length: weapon.bore_length,
            barrel: weapon.barrel.clone(),
            gun: weapon.gun.clone(),
            fire_mode,
            recoil: weapon.recoil,
            fire: weapon.fire.clone(),
            load: weapon.load.clone(),
        }
    }

    fn belt_fed(change_secs: f64) -> FireMode {
        FireMode::Automatic {
            change_secs: Sourced(change_secs),
        }
    }

    /// A single-shot mode with one place, `load_secs` to load from.
    fn single(load_secs: f64) -> FireMode {
        lying((Vec3::ZERO, Vec3::X), load_secs)
    }

    /// A single-shot mode whose one place is `place`, `load_secs` to load from.
    fn lying(place: (Vec3, Vec3), load_secs: f64) -> FireMode {
        blocked(place, load_secs, None)
    }

    /// The same, its breech shut by a block that opens by `opens`.
    fn blocked(place: (Vec3, Vec3), load_secs: f64, opens: Option<Vec3>) -> FireMode {
        let rack = RackFile {
            on: "Hull".into(),
            places: vec![place],
        };
        FireMode::Single {
            stowage: stowage(&["88mm_AP"], 1),
            shell: ShellBody {
                radius: Sourced(crate::checked::of(0.05)),
                substance: "Ammunition".into(),
            },
            places: vec![PlacesFile {
                racks: Sourced(vec![rack]),
                load_secs: Sourced(load_secs),
            }],
            refill: None,
            block: opens.map(|opens| BlockSpec {
                node: "Block".into(),
                opens: Sourced(opens),
            }),
        }
    }

    /// The game's damage model: a breech block has a way to open. One that opens by nothing would
    /// stay shut to every round while its sheet says it moves, and one that opens to nowhere would
    /// take its shape out of the tank.
    #[test]
    fn a_block_that_does_not_open_is_refused() {
        let place = (Vec3::ZERO, Vec3::X);
        for opens in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY] {
            let raw = raw_weapon("Cannon", blocked(place, 1.0, Some(opens)));
            let err = WeaponSpec::try_from(raw).err().expect("it does not open");
            assert!(err.contains("block.opens"), "{err}");
        }
        let raw = raw_weapon("Cannon", blocked(place, 1.0, Some(Vec3::NEG_Y)));
        let weapon = WeaponSpec::try_from(raw).expect("it opens downward");
        assert_eq!(weapon.block().expect("it has one").node, "Block");
    }

    /// The game's damage model: a shell is a body from its base to its nose. Two ends at one place,
    /// or an end that is nowhere, would spawn a body no round can be tested against.
    #[test]
    fn a_place_without_a_length_is_refused() {
        for nose in [Vec3::ONE, Vec3::NAN, Vec3::INFINITY] {
            let err = WeaponSpec::try_from(raw_weapon("Cannon", lying((Vec3::ONE, nose), 1.0)))
                .err()
                .expect("no shell lies there");
            assert!(err.contains("places[0]") && err.contains("Hull"), "{err}");
        }
    }

    /// The fixture sheet with its `base` mount renamed "Phantom" and edited by `edit`, validated;
    /// the error as text.
    fn with_phantom(base: &str, edit: impl FnOnce(&mut WeaponSpec)) -> Result<(), String> {
        let mut spec = fixture();
        let mut weapon = spec.weapons.remove(base).expect("a mount of the fixture");
        edit(&mut weapon);
        spec.weapons.insert("Phantom".to_string(), weapon);
        spec.validate().map(|_| ()).map_err(|err| err.to_string())
    }

    /// The stowage of a mount of the fixture that has shells.
    fn stowed(weapon: &mut WeaponSpec) -> &mut Vec<StowageEntry> {
        match &mut weapon.feed {
            Feed::Shells { stowage, .. } => stowage,
            Feed::Belts { .. } => panic!("fixture: a mount with shells"),
        }
    }

    /// `rounds` as stowage, `count` of each, with a fixture provenance.
    fn stowage(rounds: &[&str], count: u16) -> Vec<StowageEntry> {
        rounds
            .iter()
            .map(|round| StowageEntry {
                round: (*round).to_owned(),
                count: Sourced(count),
                most: None,
            })
            .collect()
    }

    /// A mount's stowage loads only whole: none twice, none of count zero, at most
    /// [`MAX_WEAPON_ROUNDS`]; the error names the mount and what is wrong. Spawn binds every
    /// stowed round and the selector and the fire event address them by `u8` index, so a list that
    /// slips through panics mid-spawn or puts one round under two indices. A round's own validity is
    /// the registry's ([`crate::rounds`]), its speed the gun's ([`crate::guns`]).
    #[test]
    fn a_mount_s_stowage_is_validated_whole() {
        let with_stowage = |rounds: &[&str], count: u16| {
            with_phantom("Cannon", |weapon| *stowed(weapon) = stowage(rounds, count))
        };
        with_stowage(&["88mm_AP", "88mm_APHE_ring"], 1).expect("known, distinct keys load");
        for (rounds, count, named) in [
            (vec!["88mm_AP", "88mm_APCR", "88mm_AP"], 1, "88mm_AP"),
            (vec!["88mm_AP"], 0, "count of 0"),
            (vec!["88mm_AP"; MAX_WEAPON_ROUNDS + 1], 1, "at most"),
        ] {
            let shown = format!("{:?} x{count}", &rounds[..rounds.len().min(3)]);
            let err = with_stowage(&rounds, count).expect_err(&shown);
            assert!(
                err.contains("Phantom") && err.contains(named),
                "{shown}: {err}"
            );
        }
    }

    /// A mount stows at least one round: spawn loads the first ([`crate::tank::loading::ShellSupply::stowed`]), and
    /// the selector and the range table read it, so an empty stowage leaves a weapon with nothing
    /// to load.
    #[test]
    fn a_mount_with_empty_stowage_is_refused() {
        let err = with_phantom("Cannon", |weapon| stowed(weapon).clear()).unwrap_err();
        assert!(err.contains("Phantom") && err.contains("empty"), "{err}");
    }

    /// A mount names a gun the gun registry carries: spawn fires every round through it
    /// (`Weapon::of_sheet`) and the fire system runs its mechanism, so a dangling key would panic
    /// mid-spawn instead of failing the load.
    #[test]
    fn a_mount_naming_no_gun_is_refused() {
        let err = with_phantom("Cannon", |weapon| weapon.gun = "Unobtainium".into()).unwrap_err();
        assert!(
            err.contains("Phantom") && err.contains("Unobtainium") && err.contains("gun"),
            "{err}"
        );
    }

    /// Every stowed round is a key of the round registry: spawn names each on the selector and
    /// fires it. The unknown key sits second, so a check of the default round alone does not pass.
    #[test]
    fn a_stowed_round_no_registry_carries_is_refused() {
        let err = with_phantom("Cannon", |weapon| {
            *stowed(weapon) = stowage(&["88mm_AP", "Unobtainium"], 1);
        })
        .unwrap_err();
        assert!(
            err.contains("Phantom") && err.contains("Unobtainium"),
            "{err}"
        );
    }

    /// A mount stows only rounds its gun's ammunition table lists: the table gives a stowed round
    /// its muzzle speed, so a round the gun does not chamber has none to fire at. The round sits
    /// second, so a check of the default round alone does not pass.
    #[test]
    fn a_stowed_round_its_gun_does_not_chamber_is_refused() {
        let err = with_phantom("Cannon", |weapon| {
            *stowed(weapon) = stowage(&["88mm_AP", "7.9mm_AP"], 1);
        })
        .unwrap_err();
        assert!(
            err.contains("Phantom") && err.contains("7.9mm_AP") && err.contains("kwk36_l56"),
            "{err}"
        );
    }

    /// A mount's fire mode is of its gun's mechanism family: the fire system runs the two joined
    /// ([`WeaponSpecFile::feed`]), and a belt on a single-shot gun has no cyclic rate to run at.
    /// Both crossings are refused.
    #[test]
    fn a_mount_whose_fire_mode_is_not_its_gun_s_family_is_refused() {
        for (base, fire_mode) in [("Cannon", belt_fed(3.0)), ("MG", single(1.0))] {
            let weapon = raw_weapon(base, fire_mode);
            let err = WeaponSpec::try_from(weapon)
                .err()
                .expect("crossed mechanism is refused");
            assert!(
                err.contains("fire_mode") && err.contains("family"),
                "{base}: {err}"
            );
        }
    }

    /// The tank's belts are what its belt-fed guns fire: each gun has them to fire and chambers
    /// their round, and a unit of no rounds, which a gun could never fire, does not parse. Belts no
    /// gun fires are refused with them.
    #[test]
    fn belts_are_authored_for_the_guns_that_fire_them() {
        let cases: [(&str, fn(&mut TankSpec)); 3] = [
            ("the sheet has no `belts`", |spec| spec.belts = None),
            ("no weapon is `Automatic`", |spec| {
                spec.weapons.remove("MG");
            }),
            ("belts.round", |spec| {
                spec.belts.as_mut().expect("the fixture's belts").round = "88mm_AP".into();
            }),
        ];
        for (named, edit) in cases {
            let mut spec = fixture();
            edit(&mut spec);
            let err = spec.validate().expect_err(named).to_string();
            assert!(err.contains(named), "{named}: {err}");
        }
        let empty = FIXTURE_RON.replace("unit: (100,", "unit: (0,");
        let err = ron::de::from_str::<TankSpec>(&empty).err();
        assert!(err.is_some(), "a unit of no rounds");
    }

    /// The sheet refuses each silently-bricked `FireMode` value by name. Guards ADR-0011's fail-fast:
    /// a weapon that parses but can never fire/cycle must be a hard load error, not a dead gun
    /// discovered mid-match.
    #[test]
    fn validate_rejects_bricked_fire_modes() {
        // A load or a belt change that is no fixed-tick span: the sheet refuses each
        // by name where `TickSpan::from_secs` parses it.
        // Fixture: the next representable seconds beyond the signed deadline horizon.
        let outside_horizon = (crate::sim_tick::SIM_STEP.timestep
            * (crate::sim_tick::TickSpan::MAX + 1))
            .as_secs_f64()
            .next_up();
        for secs in [
            0.0,
            -0.5,
            f64::NAN,
            f64::INFINITY,
            f64::MAX,
            outside_horizon,
            2.0 * outside_horizon,
        ] {
            for (base, mode, field) in [
                ("Cannon", single(secs), "load_secs"),
                ("MG", belt_fed(secs), "change_secs"),
            ] {
                let err = WeaponSpec::try_from(raw_weapon(base, mode))
                    .err()
                    .expect("invalid span refused at parsing");
                assert!(err.contains(field), "{secs}: {err}");
            }
        }

        // Force-law scalars: each mutation must be rejected BY NAME — a NaN or zero here
        // reaches a division in `track::contact::forces` and dissolves the belt state in one tick.
        let cases: [(&str, fn(&mut TankSpec)); 1] =
            [("suspension.engage", |s| s.track.suspension.engage = 0.0)];
        for (field, mutate) in cases {
            let mut spec = fixture();
            mutate(&mut spec);
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains(field), "expected `{field}` in: {err}");
        }

        let mut stealth = fixture();
        (stealth.belts.as_mut().expect("the fixture's belts")).tracer_every = Sourced(0);
        assert!(
            stealth.validate().is_ok(),
            "tracer_every: 0 is a legal tracerless belt"
        );
    }

    /// The fixture's cannon with its ready places refilled `by` somebody else.
    fn refilled_by(weapon: &mut WeaponSpec, by: Requirement) {
        let Feed::Shells { racks, .. } = &mut weapon.feed else {
            panic!("fixture: the cannon is loaded by hand");
        };
        let span = racks.refill().expect("fixture: a refill").span;
        let refilled = Racks::new(racks.groups().to_vec(), Some(Refill { span, by }));
        *racks = refilled.expect("the fixture's groups");
    }

    /// What the loading law and its display rely on beyond the places themselves
    /// ([`Racks::new`]): every shell has a place, whoever refills is free while the gun is loaded
    /// and busy while it is not, and one gun has shells. Each refusal names the field to fix.
    #[test]
    fn a_mount_the_loading_law_cannot_serve_is_refused() {
        let cases: [(&str, fn(&mut WeaponSpec)); 6] = [
            ("refill.by names Gunner", |weapon| {
                refilled_by(weapon, vec![Group::Single(Part::Gunner)]);
            }),
            ("refill.by names Engine", |weapon| {
                refilled_by(weapon, vec![Group::Single(Part::Engine)]);
            }),
            ("7 shells for 6 places", |weapon| {
                stowed(weapon)[0].count = Sourced(5);
            }),
            ("a count of 3 and `most` 2", |weapon| {
                stowed(weapon)[0].most = Some(Sourced(2));
            }),
            ("`most` is 6 of 6 places", |weapon| {
                stowed(weapon)[0].most = Some(Sourced(6));
            }),
            ("both state `most`", |weapon| {
                for limited in stowed(weapon) {
                    limited.most = Some(Sourced(5));
                }
            }),
        ];
        for (named, edit) in cases {
            let err = with_phantom("Cannon", edit).expect_err(named);
            assert!(
                err.contains("Phantom") && err.contains(named),
                "{named}: {err}"
            );
        }
        let mut spec = fixture();
        let mut second = spec.weapons["Cannon"].clone();
        second.trigger = Trigger::Secondary;
        spec.weapons.insert("Phantom".into(), second);
        let err = spec.validate().expect_err("one gun has shells").to_string();
        assert!(
            err.contains("Phantom") && err.contains("a second gun with shells"),
            "{err}"
        );
    }

    /// The game's damage model: fire consumes the authored bore start without inferring a
    /// pivot from the tank root. Load admission must refuse an invalid or missing distance.
    #[test]
    fn validate_requires_a_finite_positive_bore_length() {
        for length in [0.0, -0.1, f32::NAN, f32::INFINITY] {
            let mut spec = fixture();
            spec.weapons.get_mut("Cannon").unwrap().bore_length = Sourced(length);
            let error = spec.validate().unwrap_err().to_string();
            assert!(
                error.contains("Cannon") && error.contains("bore_length"),
                "{error}"
            );
        }
        let absent = FIXTURE_RON.replace(
            "            bore_length: (1.0, Fixture(\"fixture construction\")),\n",
            "",
        );
        assert!(
            ron::de::from_str::<TankSpec>(&absent).is_err(),
            "the bore start is required data"
        );
    }

    /// The main bore is resolved by finding THE `Primary` weapon (`tank::spawn`'s rig, `command`);
    /// a sheet with two would bind whichever the map yields first. A mutant that
    /// drops the count lets the second one load and be ignored.
    /// The game's damage model: every authored weapon must have a wire address. The authority
    /// and receivers rely on this gate instead of dropping fire from an unencodable slot.
    #[test]
    fn validate_refuses_more_weapons_than_the_wire_can_address() {
        let mut spec = fixture();
        let weapon = spec.weapons.values().next().unwrap().clone();
        spec.weapons = (0..=u8::MAX as usize + 1)
            .map(|slot| (format!("fixture_weapon_{slot}"), weapon.clone()))
            .collect();
        let error = spec.validate().unwrap_err().to_string();
        assert!(
            error.contains("weapons: at most 256 slots fit the wire"),
            "{error}"
        );
    }

    #[test]
    fn validate_refuses_a_sheet_with_two_primary_weapons() {
        let mut spec = fixture();
        spec.weapons
            .get_mut("MG")
            .expect("the fixture mounts an MG")
            .trigger = Trigger::Primary;
        let err = spec.validate().unwrap_err().to_string();
        assert!(
            err.contains("[\"Cannon\", \"MG\"]") && err.contains("Primary"),
            "{err}"
        );
    }

    /// The crew's work at the breech is heard when the barrel is home, so a spring that creeps back
    /// for ever does not load. Mutants: a tick more or less, a search without an end.
    #[test]
    fn a_barrel_comes_home_or_does_not_load() {
        let recoil = |stiffness: f32| {
            let max_length = r#"(0.5, Fixture("fixture"))"#;
            ron::de::from_str::<RecoilSpec>(&format!(
                "(kick: 10.0, stiffness: {stiffness:?}, damping: 30.0, max_length: {max_length})"
            ))
        };
        let spring = recoil(90.0).unwrap();
        let (mut offset, mut velocity, mut home_s) = (0.0, spring.kick, 0.0);
        while home_s == 0.0 || offset >= HOME_M {
            (offset, velocity) = spring.stepped(offset, velocity, SIM_STEP.dt());
            home_s += SIM_STEP.dt();
        }
        assert!((spring.home_s - home_s).abs() < 0.5 * SIM_STEP.dt());
        let creeps = recoil(0.1).unwrap_err().to_string();
        assert!(creeps.contains("stiffness 0.1"), "{creeps}");
    }

    /// A hull that made a shot louder, or by a NaN, would shut the crew's ears for good.
    #[test]
    fn validate_refuses_a_hull_that_lets_more_sound_in_than_there_is() {
        for decibels in [-1.0, f32::NAN, f32::INFINITY] {
            let mut spec = fixture();
            spec.hull_keeps_out_db = Sourced(decibels);
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains("hull_keeps_out_db"), "{decibels}: {err}");
        }
    }

    /// `validate()` refuses hull body data the solver cannot integrate, naming the field: `Mass`
    /// and the cuboid `AngularInertia` are built from `mass` and `inertia_extents` at spawn.
    #[test]
    fn validate_rejects_hull_body_data_that_is_not_positive() {
        type Mutate = fn(&mut TankSpec, f32);
        let fields: [(&str, Mutate); 4] = [
            ("mass", |spec, value| spec.mass = value),
            ("inertia_extents.0", |spec, value| {
                spec.inertia_extents.0 = value
            }),
            ("inertia_extents.1", |spec, value| {
                spec.inertia_extents.1 = value
            }),
            ("inertia_extents.2", |spec, value| {
                spec.inertia_extents.2 = value
            }),
        ];
        for (field, mutate) in fields {
            for value in [0.0, -1.0, f32::NAN, f32::INFINITY] {
                let mut spec = fixture();
                mutate(&mut spec, value);
                let err = spec.validate().unwrap_err().to_string();
                assert!(err.starts_with(field), "{field} {value}: {err}");
            }
        }
    }

    /// Spawn and the game's damage model require finite positive full-vehicle moments.
    /// Fixture: one squared extent overflows while the moment about that axis stays finite;
    /// tiny positive extents instead underflow every moment. Both must fail at sheet admission.
    #[test]
    fn validate_refuses_unrepresentable_derived_full_vehicle_moments() {
        for extents in [
            (f32::MAX, 1.0, 1.0),
            (1.0, f32::MAX, 1.0),
            (1.0, 1.0, f32::MAX),
            (f32::MIN_POSITIVE, f32::MIN_POSITIVE, f32::MIN_POSITIVE),
        ] {
            let mut spec = fixture();
            spec.inertia_extents = extents;
            let error = spec.validate().unwrap_err().to_string();
            assert!(
                error.contains("mass/inertia_extents")
                    && error.contains("full-vehicle moments")
                    && error.contains("every axis"),
                "{error}"
            );
        }
    }

    /// The game's damage model: the authority needs a positive remaining hull mass at cook-off.
    /// Refuse both equality and an assembly heavier than its vehicle before any spawn.
    #[test]
    fn validate_refuses_a_vehicle_no_heavier_than_its_detachable_assembly() {
        for ratio in [1.0, 0.5] {
            // Fixture mass ratios.
            let mut spec = fixture();
            spec.mass = spec.turret.mass.0 * ratio;
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains("mass must exceed turret.mass"), "{err}");
            assert!(
                err.contains("increase mass or correct turret.mass"),
                "{err}"
            );
        }
    }

    /// A certified sheet must provide the structural handle that every complete spawn needs.
    #[test]
    fn validate_refuses_an_absent_turret_assembly_before_spawn() {
        let mut spec = fixture();
        spec.turret.node = " ".into();
        let err = spec.validate().unwrap_err().to_string();
        assert!(
            err.contains("turret.node") && err.contains("author"),
            "{err}"
        );
    }

    /// A playable rig is one a spawn can complete and a launch can detach: every consumer of the
    /// main bore and of the assembly relies on these refusals, and a mutant dropping one lets a
    /// sheet through to panic at spawn or at a launch. FIXTURE DATA: the fixture sheet.
    #[test]
    fn check_rig_refuses_a_rig_spawn_or_a_launch_cannot_complete() {
        let mut spec = fixture();
        spec.weapons
            .values_mut()
            .for_each(|weapon| weapon.trigger = Trigger::Secondary);
        assert!(spec.check_rig().unwrap_err().contains("Primary"));
        let mut spec = fixture();
        spec.turret.node = "Hull".into();
        assert!(spec.check_rig().unwrap_err().contains("hull"));
        let mut spec = fixture();
        spec.gunner = None;
        assert!(spec.check_rig().unwrap_err().contains("gunner is None"));
    }

    /// The optic and the angle stream need declared servos of the right roles, independently of
    /// the assembly's identity.
    #[test]
    fn validate_requires_the_gunner_aim_handles() {
        let swap: [(&str, fn(&mut GunnerSpec)); 2] = [
            ("gunner.yaw", |gunner| gunner.yaw = gunner.pitch.clone()),
            ("gunner.pitch", |gunner| gunner.pitch = gunner.yaw.clone()),
        ];
        for (field, swap) in swap {
            let mut spec = fixture();
            swap(spec.gunner.as_mut().expect("the fixture is armed"));
            let error = spec.validate().unwrap_err().to_string();
            assert!(error.contains(field), "{error}");
        }
    }

    /// The sight hears from the head of whoever lays the guns, so a sheet that seats nobody there has
    /// no place to hear from.
    #[test]
    fn validate_requires_somebody_at_the_sight() {
        let mut spec = fixture();
        let gunner = spec.gunner.as_mut().expect("the fixture is armed");
        assert_eq!(gunner.station(), Some(CrewStation::Gunner));
        gunner.requires = ron::de::from_str("[Breech]").expect("a requirement of a module");
        let error = spec.validate().unwrap_err().to_string();
        assert!(error.contains("gunner.requires"), "{error}");
    }

    /// What is done at a gun's breech is heard from there, so a sheet whose gun has none has no place
    /// for it.
    #[test]
    fn validate_requires_the_breech_of_a_gun_fed_by_shells() {
        let mut spec = fixture();
        (spec.volumes.remove("Breech")).expect("the fixture's gun has a breech");
        let error = spec.check_rig().unwrap_err();
        assert!(error.contains("function is Breech"), "{error}");
        (spec.weapons).retain(|_, weapon| matches!(weapon.feed, Feed::Belts { .. }));
        spec.gunner = None;
        spec.check_rig().expect("no other gun has one");
    }

    /// Finite positive body fields can still overflow or underflow the cuboid moments. The
    /// detached body must never receive an unrepresentable axis moment.
    #[test]
    fn validate_refuses_unrepresentable_axis_inertia() {
        // Fixture boxes isolate the vertical and transverse axes in turn; squares overflow or
        // underflow in f32.
        for extents in [
            (f32::MAX, 1.0, 1.0),
            (1.0, f32::MAX, 1.0),
            (f32::MIN_POSITIVE, 1.0, f32::MIN_POSITIVE),
            (1.0, f32::MIN_POSITIVE, f32::MIN_POSITIVE),
        ] {
            let mut spec = fixture();
            spec.turret.mass = Sourced(1.0);
            spec.turret.inertia_extents = Sourced(extents);
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains("axis inertia"), "{extents:?}: {err}");
        }
    }

    /// Assembly facts cross the same provenance boundary as every other sourced fact, including
    /// refusal of test-only labels on shipped files in the test build itself.
    #[test]
    fn turret_body_facts_require_shippable_provenance() {
        for (mass, extents) in [
            ("1.0", "((1.0, 1.0, 1.0), Derived(\"box\"))"),
            ("(1.0, Derived(\"mass\"))", "(1.0, 1.0, 1.0)"),
            (
                "(1.0, Fixture(\"mass\"))",
                "((1.0, 1.0, 1.0), Derived(\"box\"))",
            ),
            (
                "(1.0, Derived(\"mass\"))",
                "((1.0, 1.0, 1.0), Fixture(\"box\"))",
            ),
        ] {
            let text = format!(
                "(node: \"Assembly\", mass: {mass}, inertia_extents: {extents}, traverse_gear: \
                 (left_m: (0.0, Derived(\"gear\")), up_m: (0.0, Derived(\"gear\")), \
                 ahead_m: (0.0, Derived(\"gear\"))))"
            );
            let err =
                crate::provenance::from_shipped_str::<TurretSpec>("construction.tank.ron", &text)
                    .err()
                    .expect("bare and test-only assembly facts are refused");
            assert!(
                err.contains("construction.tank.ron")
                    && err.contains("turret.")
                    && err.contains("author"),
                "{err}"
            );
        }
    }

    /// The servo window contract (`ServoSpec::admission_fault`): the sim clamps to the window
    /// so one that is inverted or excludes the spawn angle 0 is refused
    /// at load, the same refusal `read_asset` reports as `L2.SPEC`.
    #[test]
    fn validate_rejects_a_servo_window_that_excludes_its_spawn_angle() {
        use crate::tank::{ServoRole, ServoSpec};
        for (min, max) in [(5.0, -5.0), (5.0, 20.0), (-20.0, -5.0), (f32::NAN, 1.0)] {
            let mut spec = fixture();
            spec.servos.insert(
                "Bad_Pitch".to_owned(),
                ServoSpec::test_limited(ServoRole::Pitch, 10.0, min, max),
            );
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains("Bad_Pitch"), "window ({min}, {max}): {err}");
        }
        let mut spec = fixture();
        spec.servos.insert(
            "Good_Pitch".to_owned(),
            ServoSpec::test_limited(ServoRole::Pitch, 10.0, -8.0, 15.0),
        );
        assert!(spec.validate().is_ok());
    }

    /// A number the drivetrain or the audio law cannot run on is refused before play, naming the
    /// field an author must change: a blame on another field sends them to a number that is right.
    #[test]
    fn validate_rejects_broken_transmission_blocks() {
        let cases: [(&str, fn(&mut TransmissionSpec)); 25] = [
            // An engine that nothing drags on burns nothing at all to turn: a share of no torque.
            ("drag_fraction", |tr| tr.engine.drag_fraction = Sourced(0.0)),
            ("cylinders", |tr| tr.engine.cylinders = Sourced(0)),
            // A pipe that rings at nothing stays in the sound for good.
            ("engine.exhaust.notes_hz", |tr| {
                tr.engine.exhaust.notes_hz.0[1] = 0.0
            }),
            ("engine.exhaust.nodes", |tr| tr.engine.exhaust.nodes.clear()),
            ("engine.exhaust.nodes", |tr| {
                tr.engine.exhaust.nodes = vec!["Pipe_L".into(); 2]
            }),
            ("engine.fans", |tr| tr.engine.fans.clear()),
            // The engine's sound has two sides, so a third part would be silent.
            ("engine.fans", |tr| {
                tr.engine.fans = ["Fan_L", "Fan_M", "Fan_R"].map(String::from).into()
            }),
            // Coupling requires positive crank inertia and finite clutch capacity.
            ("inertia_kgm2", |tr| tr.engine.inertia_kgm2 = Sourced(0.0)),
            ("clutch_capacity_nm", |tr| {
                tr.engine.clutch_capacity_nm = Sourced(f32::NAN);
            }),
            // The game's driving model requires idle above its authored stall-guard band;
            // the drag regularisation independently reaches rest.
            ("engine.idle_rpm", |tr| {
                tr.engine.idle_rpm = Sourced(f32::from_bits(1))
            }),
            // The governor stands between idle and the rated speed, inside the torque curve.
            ("engine.governed_rpm", |tr| {
                tr.engine.governed_rpm = tr.engine.idle_rpm;
            }),
            ("engine.governed_rpm", |tr| {
                tr.engine.governed_rpm = Sourced(tr.engine.rated_rpm.0.next_up());
            }),
            ("engine.torque_curve", |tr| {
                let governed = tr.engine.governed_rpm.0;
                tr.engine.torque_curve.0.retain(|&(rpm, _)| rpm >= governed);
            }),
            ("engine.torque_curve", |tr| {
                let governed = tr.engine.governed_rpm.0;
                tr.engine.torque_curve.0 =
                    vec![(0.5 * governed, 1000.0), (governed.next_down(), 1000.0)];
            }),
            ("brakes.rating: author RatedSlope", |tr| {
                tr.brakes.rating = BrakeRating::RatedSlope(Sourced(f32::INFINITY));
            }),
            ("brakes.rating: author Capacity", |tr| {
                tr.brakes.rating = BrakeRating::Capacity(Sourced(0.0));
            }),
            ("brakes.rating: author Capacity", |tr| {
                tr.brakes.rating = BrakeRating::Capacity(Sourced(f32::INFINITY));
            }),
            ("brakes.static_factor", |tr| {
                tr.brakes.static_factor = Sourced(f32::NAN);
            }),
            ("brakes.static_factor", |tr| {
                tr.brakes.static_factor = Sourced(0.99);
            }),
            ("gearbox.launch_gears", |tr| {
                tr.gearbox.launch_gears = Sourced(0)
            }),
            ("gearbox.max_step", |tr| tr.gearbox.max_step = Sourced(0)),
            ("gearbox.forward_speeds_kmh", |tr| {
                tr.gearbox.forward_speeds_kmh.0.swap(2, 3);
            }),
            // More ascending gears than the runtime's u8 gear index addresses.
            ("gearbox.reverse_speeds_kmh", |tr| {
                tr.gearbox.reverse_speeds_kmh.0 = (1..=300).map(|i| i as f32).collect();
            }),
            ("gearbox.reverse_speeds_kmh", |tr| {
                tr.gearbox.reverse_speeds_kmh.0.clear()
            }),
            ("drag_fraction", |tr| tr.engine.drag_fraction = Sourced(1.5)),
        ];
        for (needle, mutate) in cases {
            let mut spec = fixture();
            mutate(fixture_transmission(&mut spec));
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains(needle), "expected `{needle}` in: {err}");
        }
        // A block missing one of its tables is refused at parse, by name: every table is
        // required data, so no law runs on an absent one.
        let missing = FIXTURE_RON
            .lines()
            .filter(|line| !line.contains("static_factor:"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(
            missing, FIXTURE_RON,
            "the fixture authors brakes.static_factor"
        );
        let err = ron::de::from_str::<TankSpec>(&missing)
            .err()
            .expect("a block missing a table must not parse")
            .to_string();
        assert!(
            err.contains("static_factor"),
            "missing brakes.static_factor should be named: {err}"
        );
    }

    /// Side brakes rated by a slope hold the tank on it between them, sliding: a player on a grade
    /// relies on it at any mass. A tangent for the sine, a slope read in radians, or one side
    /// carrying the whole weight fails. Fixture: slopes whose sine is known, at masses about the
    /// fixture's own.
    #[test]
    fn brakes_rated_by_a_slope_balance_the_weight_along_it() {
        let own = fixture().mass;
        let brakes = |degrees: f32| BrakesSpec {
            rating: BrakeRating::RatedSlope(Sourced(degrees)),
            static_factor: Sourced(1.0),
        };
        for mass in [0.5 * own, own, 2.0 * own] {
            for (degrees, sine) in [
                (30.0, 0.5),
                (45.0, std::f32::consts::FRAC_1_SQRT_2),
                (60.0, 0.75_f32.sqrt()),
            ] {
                let along = mass * crate::track::derive::G * sine;
                let both = 2.0 * brakes(degrees).capacity_n(mass).expect("a workable rating");
                // Resolution: f32 sine and products.
                assert!(
                    (both - along).abs() <= 8.0 * f32::EPSILON * along,
                    "{mass} kg on {degrees} degrees: {both} N against {along} N"
                );
            }
        }
        // The slope is fine: the mass it is worth nothing usable on is the number to change.
        for mass in [0.0, f32::NAN, f32::MAX] {
            let error = brakes(30.0)
                .capacity_n(mass)
                .expect_err("no finite positive force")
                .to_string();
            assert!(
                error.contains("brakes.rating: author a mass"),
                "{mass}: {error}"
            );
        }
    }

    /// A steering mechanism states its own numbers alone, and whoever authors a sheet reads the
    /// refusal: it names the file, the field and what the mechanism takes. A block that ignored a
    /// field of the other mechanism, or filled a missing one, would drive on numbers nobody meant.
    #[test]
    fn a_steering_block_takes_only_its_own_mechanisms_fields() {
        let sheet = FIXTURE_RON.replace("Fixture(", "Unknown(");
        let (head, rest) = sheet
            .split_once("steering: ")
            .expect("the fixture authors its steering");
        let (geared, tail) = rest
            .split_once("brakes: ")
            .expect("the fixture authors its brakes after its steering");
        let load = |steering: &str| {
            crate::provenance::from_shipped_str::<TankSpec>(
                "fixture.tank.ron",
                &format!("{head}steering: {steering}brakes: {tail}"),
            )
        };
        let levers = r#"ClutchBrake(
            clutch_capacity: (60_000.0, Unknown("fixture")),
        ),
        "#;
        for own in [geared, levers] {
            load(own).unwrap_or_else(|error| panic!("each mechanism takes its own block: {error}"));
        }
        let foreign_to_levers = levers.replacen("clutch_capacity", "radii: (), clutch_capacity", 1);
        let foreign_to_gears = geared.replacen("capacity", "clutch_capacity: (), capacity", 1);
        let without_capacity: String = geared
            .split_inclusive('\n')
            .filter(|line| !line.contains("capacity: "))
            .collect();
        for (steering, [field, mechanism, expected]) in [
            (
                foreign_to_levers,
                ["`radii`", "`ClutchBrake`", "`clutch_capacity`"],
            ),
            (
                foreign_to_gears,
                ["`clutch_capacity`", "`Geared`", "`radii`"],
            ),
            (without_capacity, ["`capacity`", "`Geared`", "missing"]),
        ] {
            let error = load(&steering)
                .err()
                .expect("the block is not the mechanism's");
            for told in ["fixture.tank.ron", field, mechanism, expected] {
                assert!(error.contains(told), "the refusal names {told}: {error}");
            }
        }
    }

    /// The asset door relies on its own declared drivetrain remaining valid. Read that
    /// declaration from its owner, including its small finite crank inertia.
    #[test]
    fn blender_fixture_drivetrain_meets_the_generic_admission() {
        let source = include_str!("../.agents/blender/fixture_tank.py");
        let (_, declaration) = source
            .split_once("SPEC = ")
            .expect("the Blender fixture owns a literal SPEC declaration");
        let declaration = declaration.trim_start_matches('"').trim_start_matches('\\');
        let (declaration, _) = declaration
            .split_once("\"\"\"")
            .expect("the Blender fixture SPEC declaration must close");
        for version in versions::read(declaration).unwrap() {
            version.spec.validate().unwrap();
        }
    }

    /// FIXTURE: wrap radii for [`fixture`]'s running gear: a sprocket pitch radius and the
    /// fixture idler's 0.4 m contact radius plus a 0.1 m pin offset.
    fn lab_wrap(sprocket: f32) -> WrapRadii {
        WrapRadii {
            sprocket,
            idler: SideValues {
                left: 0.5,
                right: 0.5,
            },
        }
    }

    /// The belt integrator and brake predictor rely on every construction term, each at the
    /// radius the belt turns it at. FIXTURE DATA: a link loop, one roadwheel per side, and
    /// distinct sprocket/idler moments and radii. A mutant omitting any wheel family, dividing
    /// a road wheel by a pin-line radius or the wrapped idler by its contact radius, breaks the
    /// exact sum.
    #[test]
    fn reflected_inertia_is_the_sum_of_links_and_each_wheels_contact_term() {
        let mut spec = fixture();
        let inertia = |s: &TankSpec| {
            s.track
                .reflected_inertia(&s.roadwheels, lab_wrap(0.5))
                .unwrap()
        };
        // DERIVED from FIXTURE DATA: 80 * 20 + 4 / 0.5^2 + 4 / 0.5^2 + 8 / 0.4^2.
        let base = inertia(&spec);
        assert!((base - 1682.0).abs() < 1e-3);
        spec.track.shoes[0].mass.0.0 *= 2.0;
        assert!((inertia(&spec) - base - 1600.0).abs() < 1e-3);
        spec.track.sprocket.spin_inertia_kgm2.0 = SideValues {
            left: 8.0,
            right: 8.0,
        };
        assert!((inertia(&spec) - base - 1616.0).abs() < 1e-3);
        spec.track.idler.spin_inertia_kgm2.0 = SideValues {
            left: 8.0,
            right: 8.0,
        };
        assert!((inertia(&spec) - base - 1632.0).abs() < 1e-3);
        for wheel in &mut spec.roadwheels {
            wheel.spin_inertia_kgm2.0 *= 2.0;
        }
        assert!((inertia(&spec) - base - 1682.0).abs() < 1e-3);
    }

    /// Load admission protects both drive divisions and the shared-side inertia premise.
    /// FIXTURE DATA: each invalid moment and an intentionally asymmetric station assembly.
    #[test]
    fn malformed_or_unrepresentable_rotating_construction_is_refused_before_play() {
        for value in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            for family in 0..3 {
                let mut spec = fixture();
                let field = match family {
                    0 => {
                        spec.track.sprocket.spin_inertia_kgm2.0.left = value;
                        "track.sprocket.spin_inertia_kgm2"
                    }
                    1 => {
                        spec.track.idler.spin_inertia_kgm2.0.right = value;
                        "track.idler.spin_inertia_kgm2"
                    }
                    _ => {
                        spec.roadwheels[0].spin_inertia_kgm2.0 = value;
                        "roadwheels.Wheel_L_0.spin_inertia_kgm2"
                    }
                };
                let err = spec.validate().unwrap_err().to_string();
                assert!(err.contains(field), "{field}: {err}");
            }
        }
        let mut spec = fixture();
        spec.roadwheels[0].spin_inertia_kgm2.0 *= 2.0;
        assert!(
            spec.validate().is_ok(),
            "the spec gate has no physical sprocket radius"
        );
        let err = spec
            .track
            .reflected_inertia(&spec.roadwheels, lab_wrap(0.5))
            .unwrap_err()
            .to_string();
        assert!(err.contains("differs by side"), "{err}");
        let mut spec = fixture();
        spec.track.shoes[0].mass.0.0 = f32::MAX;
        let err = spec.validate().unwrap_err().to_string();
        assert!(err.contains("derived reflected inertia"), "{err}");
        for declaration in [
            "spin_inertia_kgm2: ((left: 4.0, right: 4.0), Fixture(\"fixture sprockets\")), ",
            "spin_inertia_kgm2: ((left: 4.0, right: 4.0), Fixture(\"fixture idlers\")), ",
            "spin_inertia_kgm2: (8.0, Fixture(\"fixture station\")), ",
        ] {
            let missing = FIXTURE_RON.replace(declaration, "");
            assert_ne!(missing, FIXTURE_RON);
            let err = ron::from_str::<TankSpec>(&missing)
                .err()
                .expect("required wheel fact")
                .to_string();
            assert!(err.contains("spin_inertia_kgm2"), "{err}");
        }
    }

    /// Spawn's crank seed and structural admission must not reject construction whose side
    /// totals balance at the real pitch radius. FIXTURE DATA: unequal sprocket moments balanced
    /// by a roadwheel term at the declared lab radius, but not at nominal unit geometry.
    #[test]
    fn side_inertia_balance_is_checked_at_the_actual_sprocket_radius() {
        let mut spec = fixture();
        spec.track.sprocket.spin_inertia_kgm2.0.left = 8.0;
        spec.roadwheels[0].spin_inertia_kgm2.0 = 5.44;
        assert!(spec.validate().is_ok());
        assert!(
            spec.track
                .nominal_transmission_params(&spec.roadwheels, spec.mass)
                .is_ok()
        );
        assert!(
            spec.track
                .transmission_params(&spec.roadwheels, lab_wrap(0.5), 1.0, spec.mass)
                .is_ok()
        );
        assert!(
            spec.track
                .transmission_params(&spec.roadwheels, lab_wrap(1.0), 1.0, spec.mass)
                .is_err()
        );
    }

    /// Every field a law reads is the sheet's to state, so omitting one is refused at parse, naming
    /// it, never filled from code (ADR-0011). A mutant restoring a `#[serde(default)]` on any of
    /// these parses the cut sheet and fails here; the gates, the drivetrain and the shadow pass all
    /// read the sheet's own value.
    #[test]
    fn a_sheet_omitting_a_required_field_does_not_parse() {
        for (field, authored, kept) in [
            (
                "shoes",
                "shoes: [(node: \"Shoe\", pin_start: \"Shoe_Start\", pin_end: \"Shoe_End\", mass: (20.0, Fixture(\"fixture link assembly\")))],",
                "",
            ),
            (
                "drag_fraction",
                "drag_fraction: (0.25, Fixture(\"fixture motoring drag\")),",
                "",
            ),
            (
                "shift_secs",
                "shift_secs: (0.3, Fixture(\"fixture shift interruption\")),",
                "",
            ),
            (
                "launch_gears",
                "launch_gears: (4, Fixture(\"fixture launch limit\")),",
                "",
            ),
            (
                "max_step",
                "max_step: (3, Fixture(\"fixture shift reach\")),",
                "",
            ),
            ("neutral_hold", "neutral_hold: None,", ""),
            (
                "compartments",
                "compartments: {\"Crew_Compartment\": Crew},",
                "",
            ),
            ("shadow_proxies", "shadow_proxies: [],", ""),
            ("flexible", "flexible: [],", ""),
            (
                "capabilities",
                "capabilities: { Drive: [Engine, Transmission] },",
                "",
            ),
            ("drive_controls", "drive_controls: NotRequired,", ""),
            ("fire", "fire: [Gunner, Breech],", ""),
            ("load", "load: [Driver],", ""),
            (
                "requires",
                "travel: Continuous, requires: [Gunner]",
                "travel: Continuous",
            ),
            ("requires", "requires: [Gunner, Breech],", ""),
        ] {
            let cut = FIXTURE_RON.replacen(authored, kept, 1);
            assert_ne!(cut, FIXTURE_RON, "the fixture authors `{authored}`");
            let err = ron::de::from_str::<TankSpec>(&cut)
                .err()
                .unwrap_or_else(|| panic!("a sheet without `{field}` must not parse"))
                .to_string();
            assert!(err.contains(field), "the refusal names `{field}`: {err}");
        }
    }

    /// `validate()` refuses a sheet whose construction cannot serve its own gates, naming the field:
    /// a requirement naming a part no declared volume provides (the gate could never open), two
    /// volumes seating one crew station (a swap addresses a seat by station, so the authority and
    /// the replica could pick different seats), and a recoil spring without its barrel. Mutant: a
    /// `validate` that drops any of the three loads its case.
    #[test]
    fn validate_refuses_a_sheet_whose_construction_cannot_serve_its_gates() {
        let mut unprovided = fixture();
        unprovided
            .weapons
            .get_mut("Cannon")
            .expect("the fixture's cannon")
            .load
            .push(Group::Single(Part::Loader));
        let err = unprovided.validate().unwrap_err().to_string();
        assert!(
            err.contains("weapons[\"Cannon\"].load") && err.contains("Loader"),
            "{err}"
        );

        let mut doubled = fixture();
        let gunner = doubled.volumes["Gunner"].clone();
        doubled.volumes.insert("Gunner_Spare".to_owned(), gunner);
        let err = doubled.validate().unwrap_err().to_string();
        assert!(err.contains("Gunner") && err.contains("station"), "{err}");

        for whole in ["Nothing", "Hull_Front"] {
            let mut orphaned = fixture();
            let plate = VolumeSpec::MainArmour;
            orphaned.volumes.insert("Hull_Front".to_owned(), plate);
            let part = VolumeSpec::PartOf(whole.to_owned());
            orphaned.volumes.insert("Orphan".to_owned(), part);
            let err = orphaned.validate().unwrap_err().to_string();
            assert!(err.contains("Orphan") && err.contains(whole), "{err}");
        }

        let mut unsprung = fixture();
        unsprung
            .weapons
            .get_mut("Cannon")
            .expect("the fixture's cannon")
            .barrel = None;
        let err = unsprung.validate().unwrap_err().to_string();
        assert!(err.contains("Cannon") && err.contains("recoil"), "{err}");
    }

    /// The game's damage model: empty cooperative or backup groups are asset faults,
    /// never a panic first discovered by a live requirement consumer.
    #[test]
    fn validate_refuses_empty_graded_member_lists() {
        for group in [GradedGroup::Backup(vec![]), GradedGroup::Pool(vec![])] {
            let mut spec = fixture();
            spec.capabilities
                .insert(Capability::Drive, vec![Group::Graded(group)]);
            let error = spec.validate().unwrap_err().to_string();
            assert!(
                error.contains("capabilities[Drive]") && error.contains("member"),
                "{error}"
            );
        }
    }

    /// A member's coefficient is its share (`Pool`) or ceiling (`Backup`) of full capability, so
    /// `validate()` refuses one outside (0, 1], NaN included, naming the field: a ceiling above 1
    /// would serve a gate past full, and a zero or NaN one is a member that serves nothing. Mutant:
    /// a check that drops either bound, or lets NaN through, loads its case; the 1.0 control
    /// proves the refusal is the coefficient's.
    #[test]
    fn validate_refuses_a_member_coefficient_outside_a_share() {
        let driver = |coefficient: f32| {
            let members = vec![(coefficient, vec![Part::Driver])];
            vec![Group::Graded(GradedGroup::Backup(members))]
        };
        let edits: [(&str, fn(&mut WeaponSpec, Requirement)); 2] = [
            ("load", |weapon, by| weapon.load = by),
            ("fire_mode.refill.by", refilled_by),
        ];
        for (field, edit) in edits {
            let with = |coefficient: f32| {
                let mut spec = fixture();
                let cannon = spec.weapons.get_mut("Cannon");
                edit(cannon.expect("the fixture's cannon"), driver(coefficient));
                spec.validate()
            };
            for coefficient in [0.0, 1.5, f32::NAN] {
                let err = with(coefficient).unwrap_err().to_string();
                let field = format!("weapons[\"Cannon\"].{field}");
                assert!(
                    err.contains(&field) && err.contains("(0, 1]"),
                    "{coefficient}: {err}"
                );
            }
            with(1.0).expect("a full ceiling is a share");
        }
    }

    /// The start screen, the kill feed and the nameplates draw the tank's name as the sheet has it, so one the
    /// game's font lacks a letter of, or an empty one, is refused before a player meets it.
    #[test]
    fn validate_refuses_a_tank_name_that_cannot_be_read() {
        for name in ["", "\u{160}koda"] {
            let mut spec = fixture();
            spec.display_name = name.to_owned();
            let error = spec.validate().unwrap_err().to_string();
            assert!(error.contains("display_name"), "{name:?}: {error}");
        }
    }

    /// A capability the sheet does not key would read as unavailable to every consumer, so
    /// `validate` refuses the sheet that omits one.
    #[test]
    fn validate_refuses_a_sheet_missing_a_capability() {
        let mut spec = fixture();
        spec.capabilities.clear();
        let err = spec.validate().unwrap_err().to_string();
        assert!(
            err.contains("Drive"),
            "the refusal names the capability: {err}"
        );
    }

    /// Weapon mounts are keyed construction; a repeated key must never conceal a declaration.
    #[test]
    fn duplicate_weapon_keys_are_refused() {
        let text = FIXTURE_RON.replace("weapons: {", "weapons: {\n        \"MG\": (trigger: Secondary, muzzle: \"Duplicate\", bore_length: (1.0, Fixture(\"fixture\")), gun: \"mg34\", fire_mode: Automatic(change_secs: (1.0, Fixture(\"fixture\"))), fire: [], load: []),");
        assert!(
            ron::from_str::<TankSpec>(&text).is_err(),
            "repeated mounts must refuse during parsing"
        );
    }

    /// The game's driving and damage model: Drive must name both physical sources it reads;
    /// otherwise a valid task path could conceal an absent or emptied source from the HUD.
    #[test]
    fn drive_requires_each_physical_source() {
        for missing in [Part::Engine, Part::Transmission] {
            let mut spec = fixture();
            spec.capabilities.insert(
                Capability::Drive,
                [Part::Engine, Part::Transmission]
                    .into_iter()
                    .filter(|part| *part != missing)
                    .map(Group::Single)
                    .collect(),
            );
            let error = spec
                .validate()
                .expect_err("an omitted drive source must refuse before play")
                .to_string();
            assert!(
                error.contains("capabilities[Drive]") && error.contains(&format!("{missing:?}")),
                "{error}"
            );
        }
    }

    /// The game's driving and damage model: naming a source only on one alternative must
    /// not conceal a bypass; additional dependencies remain generic and legal.
    #[test]
    fn drive_source_dependencies_cover_alternatives_and_allow_extra_parts() {
        let mut spec = fixture();
        for make in [GradedGroup::Pool, GradedGroup::Backup] {
            spec.capabilities.insert(
                Capability::Drive,
                vec![
                    Group::Single(Part::Transmission),
                    Group::Graded(make(vec![
                        (0.5, vec![Part::Engine]),
                        (0.5, vec![Part::Breech]),
                    ])),
                ],
            );
            assert!(spec.validate().unwrap_err().to_string().contains("Engine"));
            spec.capabilities
                .get_mut(&Capability::Drive)
                .unwrap()
                .push(Group::Single(Part::Engine));
            spec.validate()
                .expect("mandatory sources may accompany any declared dependency");
        }
    }

    /// The game's damage model: control staffing must name complete, declared station paths
    /// before play, so the Drive adapter never discovers an impossible authority rule.
    #[test]
    fn validate_refuses_incomplete_or_absent_control_staffing() {
        // Fixture: empty alternatives and a station absent from the fixture sheet.
        let mut spec = fixture();
        let absent = [
            CrewStation::Commander,
            CrewStation::Gunner,
            CrewStation::Loader,
            CrewStation::Driver,
            CrewStation::BowGunner,
        ]
        .into_iter()
        .find(|station| {
            !spec
                .volumes
                .values()
                .filter_map(VolumeSpec::component)
                .any(|volume| volume.crew == Some(*station))
        })
        .expect("the fixture leaves a station undeclared");
        for paths in [vec![], vec![vec![]], vec![vec![absent]]] {
            spec.drive_controls = ControlStaffing::Any(paths);
            let err = spec.validate().unwrap_err().to_string();
            assert!(err.contains("drive_controls"), "{err}");
        }
    }
}
