//! The global substance registry — the numeric half of the material library
//! (`assets/materials/materials.ron`).
//!
//! The Blender side is `assets/materials/materials.blend`: one material datablock per entry,
//! LINKED into each tank's `.blend` and assigned to its ballistic meshes. The datablock NAME is
//! the join key; this module owns the parsed scalars. Design doc §12 ("no numbers in the model")
//! and §13.7 (substance is authored per plate, paint is a runtime livery). The target structure
//! (material facts, declared effective behaviour, mechanisms reading them) is
//! `.agents/scratch/damage-cam-2026-10-08/research/recommendation-solid-shot.md` Part 1.
//!
//! The tank sheet says which nodes are volumes; this registry says what a primitive is made of.
//! [`crate::bake`] asks it about every glTF primitive's material name
//! ([`SubstanceRegistry::matter_of`]): it names a substance, or `None` for ordinary art. A node that
//! wears a substance and is no volume is decor where its row says
//! so ([`HardSubstance::decor`]), and refused elsewhere.
//!
//! # Three kinds of substance
//!
//! A [`Substance`] is [`Substance::Hard`], [`Substance::Witness`] or [`Substance::Unworn`], and the
//! kind decides which law reads it (ADR-0040). Hard matter is a layer of the §13 walk: it resists
//! the shell, is charged the shell's spend and shadows the spall field. A witness has no resistance
//! — not a zero one, none — so nothing can hand it to the walk; it takes dose from what the hard
//! world sent through it (`ballistics::wound`). Crew are the witnesses. An unworn substance is no
//! volume's: it states only facts a round reads, [`SubstanceRegistry::hard`] refuses it and
//! [`Substance::matter`] has no answer for it, so the walk fails closed on a volume that names it.
//!
//! # Burst facts
//!
//! A burst core is any substance whose row states [`BurstFacts`] (`burst: Some(..)`), the facts a
//! round's burst block reads ([`crate::rounds`]). They are an optional field of a row, beside what
//! its kind states: an unworn row states them alone (and states nothing else, so it must state
//! them), and a hard row may state them too ([`Substance::burst`]).
//!
//! # What a hard entry states
//!
//! - [`MaterialFacts`]: density, flow strength, Young's modulus and Poisson's ratio, for a substance
//!   that is a structural metal with a sourced row. `None` where no fact is known — never a guess.
//! - [`BulkFacts`]: density and optional seam and blast facts, for a sourced non-metal (brick,
//!   timber). A row states either these or [`MaterialFacts`], never both, so its density is stated
//!   once ([`HardSubstance::density`]).
//! - [`Resistance`]: how a round's force law is resisted. Exactly one entry is the
//!   [`Resistance::Reference`] — the reference steel, whose facts ARE the force law's reference
//!   constants and whose millimetre is the reference-mm. Every other entry DECLARES its effective
//!   behaviour ([`Resistance::Effective`]): it resists as a fixed fraction of the reference force at
//!   every speed. Declared, never inferred from a fill fraction or from facts the law does not yet
//!   read.
//! - The debris half-angle: the rim of the spall cone a body exit through it throws, authored in
//!   degrees and carried as the field law's ratio ([`HardSubstance::debris_ratio`]).
//!
//! FAIL-LOUD, NO DEFAULTS (ADR-0011, and §13.1's defect class): an unknown substance name is a hard
//! error naming the name, never a fallback; a malformed entry is refused at parse, naming the entry.
//!
//! # Friction
//!
//! A row's `friction` is one side's coefficient, a material truth: every collider that can touch
//! another carries its substance's (or its ground type's, [`crate::ground_types`]) through
//! [`contact_friction`], and a pair's coefficient is the one rule, the geometric mean `√(μa·μb)`
//! (Box2D's mixing). No body carries a rule of its own, so Avian's combine-rule priority never
//! picks a winner: both sides always state [`PAIR_RULE`].

mod feedback;
pub use feedback::SurfaceFeedback;

use serde::Deserialize;
use serde::de::{self, MapAccess, Visitor};
use std::collections::BTreeMap;

use crate::provenance::Sourced;

/// The one rule every contact pair combines its two coefficients by (module doc, "Friction").
pub(crate) const PAIR_RULE: avian3d::prelude::CoefficientCombine =
    avian3d::prelude::CoefficientCombine::GeometricMean;

/// The friction a collider whose surface has the dynamic coefficient `coefficient` carries: that
/// value for static and dynamic friction alike, under [`PAIR_RULE`].
pub(crate) fn contact_friction(coefficient: f32) -> avian3d::prelude::Friction {
    avian3d::prelude::Friction::new(coefficient).with_combine_rule(PAIR_RULE)
}

/// The coefficient a contact between surfaces of coefficients `a` and `b` slides at: their
/// [`contact_friction`]s combined as avian's narrow phase combines a pair's, the dynamic
/// coefficient its solver applies, so a law that reads a pair reads the physics' own number.
pub(crate) fn pair_friction(a: f32, b: f32) -> f32 {
    contact_friction(a)
        .combine(contact_friction(b))
        .dynamic_coefficient
}

/// The shipped registry, embedded so the walk never depends on asset-server timing (the same reason
/// [`crate::bake`] embeds the Tiger spec).
pub(crate) const MATERIALS_RON: &str = include_str!("../assets/materials/materials.ron");

/// Reference-mm per metre of the reference substance: the unit's definition (a millimetre of the
/// reference steel is one reference-mm), not a measured number.
pub const REFERENCE_FACTOR: f32 = 1000.0;

/// The facts a structural metal is stated by. SI units throughout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialFacts {
    /// kg/m³.
    pub density: f64,
    /// Representative flow stress at large strain (Pa) — the cavity-expansion law's `Y`.
    pub flow_strength: f64,
    /// Pa.
    pub youngs_modulus: f64,
    /// Dimensionless, in `(0, ½)`.
    pub poisson_ratio: f64,
}

impl MaterialFacts {
    /// Cavity-expansion strength term `a = A_CE · Y` (Pa), in the compressible
    /// elastic–perfectly-plastic form `A_CE = (2/3) · (1 + ln(E / (3 (1 − ν) Y)))`. At `ν = ½` it is
    /// the incompressible form `(2/3) · (1 + ln(2E / (3Y)))`.
    ///
    /// A DERIVED prior from material facts, not validated against thick-steel depth data; the
    /// compressible form was read in restatement, not in its primary (Hill 1950; Forrestal & Luk
    /// 1988). The logarithm is `libm`'s, so the term is the same bits on every shipped target.
    pub fn cavity_strength(&self) -> f64 {
        let ratio = self.youngs_modulus / (3.0 * (1.0 - self.poisson_ratio) * self.flow_strength);
        let a_ce = 2.0 / 3.0 * (1.0 + libm::log(ratio));
        a_ce * self.flow_strength
    }

    /// Every fact finite and in its physical domain, and the strength term they give finite and
    /// positive. Names the first violation.
    fn validate(&self) -> Result<(), String> {
        for (field, value) in [
            ("density", self.density),
            ("flow_strength", self.flow_strength),
            ("youngs_modulus", self.youngs_modulus),
            ("poisson_ratio", self.poisson_ratio),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{field} must be finite and positive (got {value})"));
            }
        }
        if self.poisson_ratio >= 0.5 {
            return Err(format!(
                "poisson_ratio must be below ½ (got {}) — the cavity law divides by 1 − ν and a \
                 solid with ν ≥ ½ has no finite bulk modulus",
                self.poisson_ratio
            ));
        }
        let strength = self.cavity_strength();
        if !strength.is_finite() || strength <= 0.0 {
            return Err(format!(
                "the facts give a cavity strength of {strength} Pa — E / (3 (1 − ν) Y) is too small \
                 for the elastic–plastic cavity law to state a resistance"
            ));
        }
        Ok(())
    }
}

/// The bulk facts of a non-metal: what a construction's bake reads (a chunk's mass) and what the
/// constructions' fracture laws read (`construction::fracture`). SI units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulkFacts {
    /// kg/m³.
    pub density: f64,
    /// The tensile strength across a seam between pre-cut chunks of this substance, Pa: what the
    /// push rule compares the load at a joint with. Across its grain where the row states one
    /// ([`Self::along_grain`], every value along it above this, checked at parse), so it is the
    /// least tension the row bears. A blast's hoop tension about a cavity and the tension a scab
    /// parts a face by both open matter on the plane that bears least, on a board's face or a
    /// trunk's side along the grain, so the fractured-zone and scab laws read it. Error: a scab
    /// off end grain reads it too, where the matter bears its section's tension. `None` where
    /// none is sourced: the constructions' laws then refuse the substance as a breakable material
    /// (`construction::fracture::Material::of`).
    pub tensile: Option<f64>,
    /// The seam's mode-I fracture energy `G_f`, J/m²: the energy that opens a square metre of
    /// seam, what the structural check charges a section; across its grain where the row states
    /// one. The opening and shear facts are stated together or not at all (checked at parse).
    pub fracture_energy: Option<f64>,
    /// Cohesive shear strength `c` of the seam without precompression, Pa. Required with the
    /// opening properties for a breakable row; absent on bulk-only, unbreakable matter. The
    /// punch-ring law reads it (`construction::fracture::Shear`).
    pub shear_cohesion: Option<f64>,
    /// Cohesive mode-II fracture energy `G_II`, J/m², excluding continuing friction work.
    /// Required with [`Self::shear_cohesion`]; the punch-ring law reads it.
    pub shear_fracture_energy: Option<f64>,
    /// Shear modulus G, Pa, for structural seam compliance; required with a breakable seam.
    pub shear_modulus: Option<f32>,
    /// Sourced inputs for the blast crush and scab laws, required on every breakable row. The
    /// crush law reads them (`construction::fracture::Compaction`).
    pub blast: Option<BlastFacts>,
    /// Its grain, where it has one: across it the matter stiffens by `blast.youngs_modulus` and its
    /// seam holds [`Self::tensile`] and [`Self::fracture_energy`]. `None`: alike every way. An
    /// element's laying checks the grain it implies (`construction::fracture::Material::laid`).
    pub along_grain: Option<AlongGrain>,
    /// The units it is laid of, where it is: a loose chunk of it breaks into them under a press it
    /// cannot carry (`debris::press`). `None`: the game has no law for what such a chunk breaks
    /// into, so no press breaks one whole.
    pub units: Option<UnitFormat>,
}

/// The unit a coursed material is laid of and the joint round it, m: what a chunk of it breaks
/// into, how much joint face that opens and how it then lies. Stated whole, beside a seam and no
/// grain, each number finite and positive (checked at parse).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitFormat {
    /// Along its courses, up through them, and through the wall.
    pub unit: [f64; 3],
    pub joint: f64,
    /// What the units lie as once a press has broken a chunk into them.
    pub rubble: Rubble,
}

/// How a crushed chunk lies (`crate::fill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rubble {
    /// The room it takes over the chunk's: above one where whole matter breaks up, below where loose
    /// matter packs.
    pub bulking: f32,
    /// The steepest side it stands with under a load, rise over run.
    pub slope: f32,
    /// The pressure it bears before it gives way, Pa.
    pub bears: f32,
}

impl UnitFormat {
    /// The joint face in a cubic metre laid of it, m². DERIVED: across each of its lengths one face
    /// a unit and its joint.
    pub fn faces(&self) -> f64 {
        self.unit
            .iter()
            .map(|length| (length + self.joint).recip())
            .sum()
    }
}

/// A grain's facts along it, stated whole (checked at parse): each finite and positive, beside a
/// blast block and a seam that state the values across it, each above its value across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlongGrain {
    /// Young's modulus along its grain, Pa: what a joint whose normal runs along the grain reads
    /// (`construction::fracture::Material::young_toward`).
    pub youngs_modulus: f64,
    /// The tension a section bears pulled straight, Pa: a seam square to the grain.
    pub tensile_strength: f64,
    /// The peak tension a section bears bent, its modulus of rupture, Pa.
    pub bending_strength: f64,
    /// The work that opens a section, J/m².
    pub fracture_energy: f64,
}

/// An isotropic solid's plane-strain contact compliance `(1 − ν²) / E`, 1/Pa, with Poisson's ratio
/// `ν = E / 2G − 1` from its Young's and shear moduli: what an elastic contact law reads of one
/// side (`contact_law`). Its one constructor holds `ν` within the physical range `(−1, ½]`, so the
/// compliance is finite and positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compliance(f64);

impl Compliance {
    /// The compliance of moduli `young` and `shear` (Pa), or why they describe no isotropic solid.
    pub fn of(young: f64, shear: f64) -> Result<Self, String> {
        let poisson = young / (2.0 * shear) - 1.0;
        let compliance = (1.0 - poisson * poisson) / young;
        if !(poisson > -1.0 && poisson <= 0.5 && compliance.is_finite() && compliance > 0.0) {
            return Err(format!(
                "E = {young} Pa and G = {shear} Pa give Poisson's ratio {poisson}, outside an \
                 isotropic solid's (−1, ½]: G lies between E/3 and E/2 for every ordinary solid"
            ));
        }
        Ok(Self(compliance))
    }

    /// 1/Pa.
    pub fn get(self) -> f64 {
        self.0
    }
}

/// Material inputs of the game's environment blast laws. SI units. The crush law (Law 1,
/// `construction::fracture::Compaction`) reads the compression, its ratio and the fully dense
/// density; the scab law (Law 2, `construction::fracture::Spall`) reads the modulus and the tensile
/// ratio, which raises the row's least tension ([`BulkFacts::tensile`]); the fractured-zone law reads
/// the dynamic compression and the tensile ratio. Sources and the scope of each analogue
/// live in `assets/materials/materials.ron` and `.agents/scratch/blast-b3-material-sources.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlastFacts {
    /// Quasi-static compressive strength, Pa.
    pub compressive_strength: f64,
    /// The game's damage model applies this dynamic/static compressive-strength ratio at every
    /// loading rate, a constant stand-in for loading-rate-dependent strength. Its provenance
    /// states the reference strain rate.
    pub compressive_dif: f64,
    /// Fully dense grain or cell-wall density, kg/m³, greater than the bulk density. This is an
    /// input to a compaction law, not a measured strain at the onset of densification.
    pub solid_density: f64,
    /// Young's modulus in the direction represented by the material row, Pa.
    pub youngs_modulus: f64,
    /// Dynamic/static tensile-strength ratio over the row's least tension ([`BulkFacts::tensile`]),
    /// at least one: a reference-rate datum whose rate its provenance states, as
    /// [`Self::compressive_dif`] is.
    pub tensile_dif: f64,
}

impl BlastFacts {
    /// The fractured zone's volume per volume crushed, dimensionless, of a row whose least static
    /// tension is `least` (Pa, [`BulkFacts::tensile`]). Lamé: a spherical cavity held at `σ_c,d`
    /// sets the hoop tension `σ_c,d (r_c / r)³ / 2` about it, which falls to `σ_t,d` where
    /// `(r / r_c)³ = σ_c,d / 2σ_t,d`. A zone holds at least the volume it surrounds, so at least
    /// one.
    pub fn fractured_zone(&self, least: f64) -> f64 {
        let strength = self.compressive_strength * self.compressive_dif;
        (strength / (2.0 * least * self.tensile_dif)).max(1.0)
    }
}

/// What a round's burst block reads of the substance its burst core is made of. SI units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurstFacts {
    /// kg/m³.
    pub density: f64,
    /// The speed constant `K` (m/s): the sideways speed scale of the burst's `v_s`.
    pub speed_constant: f64,
    /// The chemical energy one kilogram of it releases, J/kg: what a burst's blast field carries
    /// once the casing has taken its share (`construction::fracture`). Required: a core whose speed
    /// constant drives a casing releases chemical energy, so a burst core states it.
    pub chemical_energy: f64,
}

/// How a substance resists a round's force law.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Resistance {
    /// The reference steel: its facts are the force law's reference constants, and one metre of it
    /// is [`REFERENCE_FACTOR`] reference-mm by definition.
    Reference,
    /// A declared effective behaviour: reference-mm per metre of chord, i.e. the substance resists
    /// as `factor / REFERENCE_FACTOR` of the reference steel's force at every speed. The value is
    /// authored, not derived.
    Effective(f32),
}

/// A substance's identity: its position in the registry's name order. Stable for one registry;
/// never a wire or save identity (the registry's own text is).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SubstanceId(u64);

impl SubstanceId {
    /// A fixture substance for tests that build volumes without a registry: one id per factor, so
    /// fixture plates of one factor are one substance. Disjoint from every registry id.
    #[cfg(test)]
    pub(crate) fn fixture(factor: f32) -> Self {
        Self(1 << 32 | factor.to_bits() as u64)
    }

    /// The §13.6 gate's probe substance: the stronger copy its monotonicity check adds beside a
    /// real volume. Disjoint from every registry and fixture id.
    pub(crate) fn probe() -> Self {
        Self(2 << 32)
    }
}

/// One substance's entry: matter the walk resists with, a witness the walk never sees, or a
/// substance no volume wears.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "nearly every row is Hard, held once in the registry; boxing it would end Copy for \
              the few smaller rows' padding"
)]
pub enum Substance {
    /// A layer of the walk.
    Hard(HardSubstance),
    /// Takes dose from what passes through it. No resistance, no facts, no livery.
    Witness,
    /// Worn by no volume: it states only facts a round reads, nothing the walk reads. Its burst
    /// facts are always stated (checked at parse): a row that states nothing is no substance.
    Unworn { burst: Option<BurstFacts> },
}

/// A hard substance's entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HardSubstance {
    /// The surface's impact and exposed-mark response, authored with provenance.
    pub feedback: SurfaceFeedback,
    pub resistance: Resistance,
    /// `λ = 1/sin α` of the authored debris half-angle `α`: the field law's ratio for the spall
    /// cone a body exit through this substance throws (design doc §5), at least 1 and in the law's
    /// domain (checked at parse).
    pub debris_ratio: f32,
    /// The substance's material facts, or `None` where none are sourced.
    pub facts: Option<MaterialFacts>,
    /// A non-metal's bulk facts, or `None` where none are sourced. Never stated beside
    /// [`Self::facts`] (checked at parse).
    pub bulk: Option<BulkFacts>,
    /// The friction coefficient this substance brings to a contact, dimensionless, or `None` where
    /// none is stated: one side's value, which [`PAIR_RULE`] combines with the other side's. Read
    /// by every collider of this substance that can touch another ([`Self::contact_friction`]).
    pub friction: Option<f32>,
    /// The facts a round's burst block reads where the substance is a burst core too, or `None`.
    /// The walk never reads them.
    pub burst: Option<BurstFacts>,
    /// Whether a part the sheet declares no volume may wear it: what fenders, stowage and tools are
    /// made of. Rounds pass through such a part, so a substance that only means armour, a gun or a
    /// module is not decor.
    pub decor: bool,
}

impl HardSubstance {
    /// Reference-mm per metre of chord: [`REFERENCE_FACTOR`] for the reference, the declared value
    /// otherwise.
    pub fn factor(&self) -> f32 {
        match self.resistance {
            Resistance::Reference => REFERENCE_FACTOR,
            Resistance::Effective(factor) => factor,
        }
    }

    /// The friction a collider of this substance (named `name`) carries ([`contact_friction`]), or
    /// an error naming `name` where the row states none: a collider that can touch another never
    /// falls back to Avian's default.
    pub fn contact_friction(&self, name: &str) -> Result<avian3d::prelude::Friction, String> {
        self.friction.map(contact_friction).ok_or_else(|| {
            format!("substance {name:?} states no friction, and a collider of it touches others")
        })
    }

    /// kg/m³, from whichever facts the row states, or `None` where it states neither.
    pub fn density(&self) -> Option<f64> {
        self.facts
            .map(|facts| facts.density)
            .or(self.bulk.map(|bulk| bulk.density))
    }
}

impl Substance {
    /// The hard entry, or `None` for a witness or an unworn substance.
    pub fn hard(&self) -> Option<&HardSubstance> {
        match self {
            Self::Hard(hard) => Some(hard),
            Self::Witness | Self::Unworn { .. } => None,
        }
    }

    /// The kind as a ballistic primitive carries it, or `None` for an unworn substance, which no
    /// primitive wears.
    pub fn matter(&self) -> Option<Matter> {
        match self {
            Self::Hard(hard) => Some(Matter::Hard {
                factor: hard.factor(),
                debris_ratio: hard.debris_ratio,
            }),
            Self::Witness => Some(Matter::Witness),
            Self::Unworn { .. } => None,
        }
    }

    /// [`HardSubstance::decor`]; a witness and an unworn substance are never decor.
    pub fn decor(&self) -> bool {
        self.hard().is_some_and(|hard| hard.decor)
    }

    /// The burst facts its row states, of a hard or an unworn substance; `None` where it states
    /// none, and for a witness, which states nothing.
    pub fn burst(&self) -> Option<BurstFacts> {
        match self {
            Self::Hard(hard) => hard.burst,
            Self::Unworn { burst } => *burst,
            Self::Witness => None,
        }
    }
}

/// A substance's kind as a ballistic primitive carries it, resolved once at the bake: what the
/// walk reads of hard matter, nothing for a witness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Matter {
    Hard {
        /// The §13.2 field value: reference-mm per metre of chord.
        factor: f32,
        /// [`HardSubstance::debris_ratio`].
        debris_ratio: f32,
    },
    Witness,
}

/// One entry as authored: `Hard(..)` or `Unworn(..)` with every number carrying its provenance
/// ([`crate::provenance`]), or a bare `Witness`. `visual` is the key of the material's look in the
/// view's visual library (`assets/materials/visuals.ron`), not a number, and carries none; the
/// reference's resistance is the unit's definition and carries none either.
/// A hard row's `burst` is optional, absent read as `None`; an unworn row authors it, as it states
/// nothing else. A hard row without `decor` is not decor, so the bake refuses the part a row forgot
/// to allow. A `Look` is no substance: a material that draws as `visual` and is made of the hard row
/// `matter`, or, with `None`, of nothing a round reads ([`SubstanceRegistry::matter_of`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum SubstanceFile {
    Hard {
        resistance: ResistanceFile,
        visual: String,
        feedback: Box<feedback::File>,
        /// Degrees, converted once at parse ([`debris_ratio`]).
        debris_half_angle_deg: Sourced<f64>,
        facts: Option<FactsFile>,
        #[serde(default)]
        bulk: Option<Box<BulkFile>>,
        #[serde(default)]
        friction: Option<Sourced<f32>>,
        #[serde(default)]
        burst: Option<BurstFile>,
        #[serde(default)]
        decor: bool,
    },
    Witness,
    Look {
        /// Authored even where it is `None`: a row that forgot it would pass armour off as art.
        #[serde(deserialize_with = "Option::deserialize")]
        matter: Option<String>,
        visual: String,
    },
    Unworn {
        burst: Option<BurstFile>,
    },
}

/// A burst core's facts as authored: density (kg/m³), the speed constant `K` (m/s) and the
/// chemical energy (J/kg).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BurstFile {
    density: Sourced<f64>,
    speed_constant_mps: Sourced<f64>,
    chemical_energy_j_per_kg: Sourced<f64>,
}

impl BurstFile {
    fn facts(self) -> BurstFacts {
        BurstFacts {
            density: self.density.0,
            speed_constant: self.speed_constant_mps.0,
            chemical_energy: self.chemical_energy_j_per_kg.0,
        }
    }
}

/// A non-metal's authored bulk facts: density (kg/m³) and an optional seam's opening and shear
/// strengths (Pa) and fracture energies (J/m²).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BulkFile {
    density: Sourced<f64>,
    #[serde(default)]
    tensile: Option<Sourced<f64>>,
    #[serde(default)]
    fracture_energy: Option<Sourced<f64>>,
    shear_cohesion: Option<Sourced<f64>>,
    shear_fracture_energy: Option<Sourced<f64>>,
    shear_modulus: Option<Sourced<f64>>,
    blast: Option<BlastFile>,
    along_grain_youngs_modulus: Option<Sourced<f64>>,
    along_grain_tensile_strength: Option<Sourced<f64>>,
    along_grain_bending_strength: Option<Sourced<f64>>,
    along_grain_fracture_energy: Option<Sourced<f64>>,
    units: Option<UnitsFile>,
}

/// A material's authored unit and joint, m ([`UnitFormat`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitsFile {
    length: Sourced<f64>,
    height: Sourced<f64>,
    width: Sourced<f64>,
    joint: Sourced<f64>,
    rubble: RubbleFile,
}

/// [`Rubble`] as authored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RubbleFile {
    bulking: Sourced<f64>,
    slope: Sourced<f64>,
    bears_pa: Sourced<f64>,
}

impl UnitsFile {
    /// Row `name`'s format, or why it is refused beside its seam's `fracture_energy` and `grain`.
    fn format(
        self,
        name: &str,
        fracture_energy: Option<f64>,
        grain: Option<&AlongGrain>,
    ) -> Result<UnitFormat, String> {
        let lengths = [
            ("length", self.length.0),
            ("height", self.height.0),
            ("width", self.width.0),
            ("joint", self.joint.0),
        ];
        let rubble = [
            ("rubble.bulking", self.rubble.bulking.0),
            ("rubble.slope", self.rubble.slope.0),
            ("rubble.bears_pa", self.rubble.bears_pa.0),
        ];
        for (field, value) in lengths.into_iter().chain(rubble) {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!(
                    "substance {name:?}: bulk.units.{field} must be finite and positive (got \
                     {value}); author the unit's length in metres, or how its rubble lies, with its \
                     source"
                ));
            }
        }
        let [bulking, slope, bears] = rubble.map(|(_, value)| value as f32);
        if fracture_energy.is_none() {
            return Err(format!(
                "substance {name:?}: bulk.units stands beside no seam: author \
                 bulk.fracture_energy, the work that opens a joint between two units, or drop the \
                 units"
            ));
        }
        if grain.is_some() {
            return Err(format!(
                "substance {name:?}: bulk.units stands beside a grain (bulk.along_grain_*): grained \
                 matter is laid of no units; drop one of the two"
            ));
        }
        let [length, height, width, joint] = lengths.map(|(_, value)| value);
        Ok(UnitFormat {
            unit: [length, height, width],
            joint,
            rubble: Rubble {
                bulking,
                slope,
                bears,
            },
        })
    }
}

impl BulkFile {
    fn facts(self, name: &str) -> Result<BulkFacts, String> {
        let breakable = self.tensile.is_some()
            || self.fracture_energy.is_some()
            || self.shear_cohesion.is_some()
            || self.shear_fracture_energy.is_some();
        let tensile = self.tensile.as_ref().map(|value| value.0);
        let blast = match self.blast {
            Some(file) => Some(file.facts(name, self.density.0, tensile)?),
            None if breakable => {
                return Err(format!(
                    "substance {name:?}: bulk.blast is missing from a breakable material: author \
                     compressive_strength (Pa), compressive_dif, solid_density (kg/m³), \
                     youngs_modulus (Pa) and tensile_dif, each with its material-property \
                     source"
                ));
            }
            // Bulk-only matter is unbreakable, so the blast material laws never read it.
            None => None,
        };
        // The two moduli of one solid, judged together: a contact law reads them as one
        // compliance (`construction::fracture::Material::contact`).
        if let (Some(shear), Some(blast)) = (&self.shear_modulus, &blast) {
            Compliance::of(blast.youngs_modulus, f64::from(shear.0 as f32)).map_err(|reason| {
                format!(
                    "substance {name:?}: bulk.shear_modulus against bulk.blast.youngs_modulus: \
                     {reason}; author the two moduli of one solid, each with its \
                     material-property source"
                )
            })?;
        }
        let stated = [
            self.along_grain_youngs_modulus,
            self.along_grain_tensile_strength,
            self.along_grain_bending_strength,
            self.along_grain_fracture_energy,
        ];
        let along_grain = match stated {
            [None, None, None, None] => None,
            [
                Some(Sourced(youngs_modulus)),
                Some(Sourced(tensile_strength)),
                Some(Sourced(bending_strength)),
                Some(Sourced(fracture_energy)),
            ] => Some(AlongGrain::of(
                name,
                AlongGrain {
                    youngs_modulus,
                    tensile_strength,
                    bending_strength,
                    fracture_energy,
                },
                blast.as_ref(),
                tensile.zip(self.fracture_energy.as_ref().map(|value| value.0)),
            )?),
            _ => {
                return Err(format!(
                    "substance {name:?}: a grain states bulk.along_grain_youngs_modulus, \
                     along_grain_tensile_strength, along_grain_bending_strength and \
                     along_grain_fracture_energy together: author the missing ones with their \
                     material-property sources, or drop the grain"
                ));
            }
        };
        let fracture_energy = self.fracture_energy.map(|value| value.0);
        let units = (self.units)
            .map(|file| file.format(name, fracture_energy, along_grain.as_ref()))
            .transpose()?;
        Ok(BulkFacts {
            density: self.density.0,
            tensile,
            fracture_energy,
            shear_cohesion: self.shear_cohesion.map(|value| value.0),
            shear_fracture_energy: self.shear_fracture_energy.map(|value| value.0),
            shear_modulus: self.shear_modulus.map(|value| value.0 as f32),
            blast,
            along_grain,
            units,
        })
    }
}

impl AlongGrain {
    /// Row `name`'s grain `along` it, beside `blast`, which states the modulus across it, and its
    /// seam's tension and opening work `across` it, Pa and J/m². A seam at an angle reads each on
    /// its own shadow (`construction::fracture::Grained`) and the joint law divides by both moduli
    /// (`young_toward`); the grain is the strong, stiff way, so the values across are the least
    /// the row bears ([`BulkFacts::tensile`]).
    fn of(
        name: &str,
        along: Self,
        blast: Option<&BlastFacts>,
        across: Option<(f64, f64)>,
    ) -> Result<Self, String> {
        for (field, value) in [
            ("youngs_modulus", along.youngs_modulus),
            ("tensile_strength", along.tensile_strength),
            ("bending_strength", along.bending_strength),
            ("fracture_energy", along.fracture_energy),
        ] {
            // The seam it reads into holds f32 (`construction::fracture::Seam`).
            let stored = value as f32;
            if !(stored.is_finite() && stored > 0.0) {
                return Err(format!(
                    "substance {name:?}: bulk.along_grain_{field} must be finite and positive \
                     (got {value}); author it along the grain with its material-property source"
                ));
            }
        }
        let Some(blast) = blast else {
            return Err(format!(
                "substance {name:?}: its grain (bulk.along_grain_*) stands beside no bulk.blast, \
                 whose youngs_modulus is the modulus across it: author the blast block, or drop \
                 the grain"
            ));
        };
        let Some((tensile, fracture_energy)) = across else {
            return Err(format!(
                "substance {name:?}: its grain (bulk.along_grain_*) stands beside no seam: author \
                 bulk.tensile and bulk.fracture_energy, the values across the grain, or drop the \
                 grain"
            ));
        };
        for (field, value, across_field, across) in [
            (
                "youngs_modulus",
                along.youngs_modulus,
                "bulk.blast.youngs_modulus",
                blast.youngs_modulus,
            ),
            (
                "tensile_strength",
                along.tensile_strength,
                "bulk.tensile",
                tensile,
            ),
            (
                "bending_strength",
                along.bending_strength,
                "bulk.tensile",
                tensile,
            ),
            (
                "fracture_energy",
                along.fracture_energy,
                "bulk.fracture_energy",
                fracture_energy,
            ),
        ] {
            if value <= across {
                return Err(format!(
                    "substance {name:?}: bulk.along_grain_{field} ({value}) must lie above \
                     {across_field} ({across}), its value across the grain: author the value \
                     along the grain with its source"
                ));
            }
        }
        Ok(along)
    }
}

/// Optional fields preserve the row name and a repair in load diagnostics; a complete parsed
/// block becomes [`BlastFacts`], whose fields cannot be absent. No numeric defaults.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BlastFile {
    compressive_strength: Option<Sourced<f64>>,
    compressive_dif: Option<Sourced<f64>>,
    solid_density: Option<Sourced<f64>>,
    youngs_modulus: Option<Sourced<f64>>,
    tensile_dif: Option<Sourced<f64>>,
}

impl BlastFile {
    /// The block's facts for a row of bulk `density` (kg/m³) and static `tensile` strength, its
    /// least ([`BulkFacts::tensile`], Pa), or why the row is refused.
    fn facts(self, name: &str, density: f64, tensile: Option<f64>) -> Result<BlastFacts, String> {
        let required = |field, value: Option<Sourced<f64>>| {
            let value = value
                .ok_or_else(|| {
                    format!(
                        "substance {name:?}: bulk.blast.{field} is missing: author this blast \
                     material input with its material-property source"
                    )
                })?
                .0;
            if !value.is_finite() || value <= 0.0 {
                return Err(format!(
                    "substance {name:?}: bulk.blast.{field} must be finite and positive \
                     (got {value}); author a usable value with its material-property source"
                ));
            }
            Ok(value)
        };
        let facts = BlastFacts {
            compressive_strength: required("compressive_strength", self.compressive_strength)?,
            compressive_dif: required("compressive_dif", self.compressive_dif)?,
            solid_density: required("solid_density", self.solid_density)?,
            youngs_modulus: required("youngs_modulus", self.youngs_modulus)?,
            tensile_dif: required("tensile_dif", self.tensile_dif)?,
        };
        let tensile = tensile.ok_or_else(|| {
            format!(
                "substance {name:?}: bulk.tensile is missing beside bulk.blast: the scab law \
                 raises the least tension, the seam's, by tensile_dif; author the static tensile \
                 strength with its source"
            )
        })?;
        if facts.tensile_dif < 1.0 {
            return Err(format!(
                "substance {name:?}: bulk.blast.tensile_dif must be at least one; author the \
                 dynamic/static tensile ratio with its material-property source"
            ));
        }
        if facts.compressive_dif < 1.0 {
            return Err(format!(
                "substance {name:?}: bulk.blast.compressive_dif must be at least one; author the \
                 dynamic/static strength ratio with its material-property source"
            ));
        }
        if facts.solid_density <= density {
            return Err(format!(
                "substance {name:?}: bulk.blast.solid_density must exceed bulk.density; author \
                 the fully dense grain or cell-wall density with its material-property source"
            ));
        }
        if !(facts.compressive_strength * facts.compressive_dif).is_finite() {
            return Err(format!(
                "substance {name:?}: bulk.blast.compressive_strength * compressive_dif overflows; \
                 author usable strengths in Pa and a dimensionless ratio with their sources"
            ));
        }
        // The simulation stores the static seam strength and these derived blast inputs in f32.
        // A finite f64 datum must not become zero or infinity after that conversion.
        let strength = facts.compressive_strength * facts.compressive_dif;
        let lock_up = 1.0 - density / facts.solid_density;
        let front_speed = (strength * lock_up / density).sqrt();
        for (field, value) in [
            ("bulk.tensile (static tensile strength)", tensile),
            (
                "bulk.blast.compressive_strength * compressive_dif",
                strength,
            ),
            (
                "bulk.blast.solid_density (compaction front speed)",
                front_speed,
            ),
            (
                "bulk.blast.tensile_dif (dynamic least tension)",
                tensile * facts.tensile_dif,
            ),
            (
                "bulk.blast.youngs_modulus (bar wave speed)",
                (facts.youngs_modulus / density).sqrt(),
            ),
            (
                "the fractured zone, bulk.blast.compressive_strength * compressive_dif over twice \
                 bulk.tensile times bulk.blast.tensile_dif",
                facts.fractured_zone(tensile),
            ),
        ] {
            let stored = value as f32;
            if !stored.is_finite() || stored <= 0.0 {
                return Err(format!(
                    "substance {name:?}: {field} is not positive and finite in the \
                     simulation's f32 units; author usable blast and seam inputs with their sources"
                ));
            }
        }
        Ok(facts)
    }
}

#[derive(Deserialize)]
enum ResistanceFile {
    Reference,
    Effective(Sourced<f32>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactsFile {
    density: Sourced<f64>,
    flow_strength: Sourced<f64>,
    youngs_modulus: Sourced<f64>,
    poisson_ratio: Sourced<f64>,
}

/// The field law's ratio `λ = 1/sin α` of the debris half-angle `degrees` authored for substance
/// `name`, converted once here with `libm`'s `sin` (the same bits on every shipped target).
/// Refuses an angle outside `(0°, 90°]` and one the field law cannot resolve
/// ([`crate::ballistics::spall_cone::FieldDescriptor::check`]), naming the substance.
fn debris_ratio(name: &str, degrees: f64) -> Result<f32, String> {
    if !(degrees > 0.0 && degrees <= 90.0) {
        return Err(format!(
            "substance {name:?} has a debris half-angle of {degrees}° — a plate exit's spall \
             cone opens to an angle in (0°, 90°]"
        ));
    }
    let ratio = (1.0 / libm::sin(degrees * std::f64::consts::PI / 180.0)) as f32;
    crate::ballistics::spall_cone::FieldDescriptor::ball(ratio)
        .check()
        .map_err(|why| {
            format!("substance {name:?} has a debris half-angle of {degrees}°: {why}")
        })?;
    Ok(ratio)
}

/// The parsed `materials.ron` — every substance in the game and every look, keyed by material
/// datablock name.
#[derive(Clone, Debug)]
pub struct SubstanceRegistry {
    substances: BTreeMap<String, Substance>,
    /// Each look's matter. Held apart from `substances`, so a look moves no [`SubstanceId`].
    looks: BTreeMap<String, Option<String>>,
    /// The visual key (`assets/materials/visuals.ron`) of each hard substance and look. View data
    /// the walk never reads, held apart from [`HardSubstance`] so the walk's entry stays `Copy`.
    visuals: BTreeMap<String, String>,
    /// The one [`Resistance::Reference`] entry's name.
    reference: String,
}

/// The file's shape before the whole-registry checks ([`SubstanceRegistry::from_ron`]).
#[derive(Deserialize)]
#[serde(rename = "SubstanceRegistry", deny_unknown_fields)]
struct RegistryFile {
    substances: SubstanceMap,
}

/// The substance table, with each entry's validity enforced AT PARSE.
///
/// A plain `HashMap` cannot carry the contract: serde fills one by repeated insertion, so a
/// duplicated key silently overwrites and the file's second `"RHA"` wins with nobody told. Nor does
/// a derived map reject a value that cannot be a resistance. Both are the §13.1 defect class
/// dressed as data — a registry that answers `Ok` for a file it should have refused hands the walk
/// a wrong number instead of an error.
///
/// Validity is checked where the entries arrive, not later at [`crate::ballistics`]'s
/// `VolumeTable`: that one guards the WALK, this one guards the FILE, and a bad file must fail at
/// the bake rather than at the first shot that happens to cross the offending plate.
#[derive(Clone, Debug, Default)]
struct SubstanceMap {
    substances: BTreeMap<String, Substance>,
    looks: BTreeMap<String, Option<String>>,
    visuals: BTreeMap<String, String>,
}

impl SubstanceMap {
    /// File entry `name` as authored, refused by name where it is no usable one: its substance
    /// checked, the debris half-angle converted to its ratio ([`debris_ratio`]), or its look; and
    /// the visual key either names.
    fn file(&mut self, name: String, entry: SubstanceFile) -> Result<(), String> {
        if self.substances.contains_key(&name) || self.looks.contains_key(&name) {
            return Err(format!(
                "material {name:?} is declared twice — the datablock name is the join key between \
                 materials.blend and this file, so a duplicate means two different answers for one \
                 key and the file cannot say which is meant"
            ));
        }
        let (substance, visual) = match entry {
            SubstanceFile::Hard {
                resistance,
                visual,
                feedback,
                debris_half_angle_deg,
                facts,
                bulk,
                friction,
                burst,
                decor,
            } => {
                let hard = HardSubstance {
                    feedback: (*feedback).resolve(&name)?,
                    resistance: match resistance {
                        ResistanceFile::Reference => Resistance::Reference,
                        ResistanceFile::Effective(Sourced(factor)) => Resistance::Effective(factor),
                    },
                    debris_ratio: debris_ratio(&name, debris_half_angle_deg.0)?,
                    facts: facts.map(|facts| MaterialFacts {
                        density: facts.density.0,
                        flow_strength: facts.flow_strength.0,
                        youngs_modulus: facts.youngs_modulus.0,
                        poisson_ratio: facts.poisson_ratio.0,
                    }),
                    bulk: bulk.map(|bulk| (*bulk).facts(&name)).transpose()?,
                    friction: friction.map(|friction| friction.0),
                    burst: burst.map(BurstFile::facts),
                    decor,
                };
                (Some(Substance::Hard(hard)), Some(visual))
            }
            SubstanceFile::Witness => (Some(Substance::Witness), None),
            SubstanceFile::Unworn { burst } => {
                let burst = burst.map(BurstFile::facts);
                (Some(Substance::Unworn { burst }), None)
            }
            SubstanceFile::Look { matter, visual } => {
                self.looks.insert(name.clone(), matter);
                (None, Some(visual))
            }
        };
        if let Some(substance) = substance {
            let substance = checked(&name, substance)?;
            self.substances.insert(name.clone(), substance);
        }
        if let Some(visual) = visual {
            if visual.trim().is_empty() {
                return Err(format!(
                    "material {name:?} names a blank visual — a worn surface draws as the visual \
                     it names"
                ));
            }
            self.visuals.insert(name, visual);
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for SubstanceMap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVisitor;

        impl<'de> Visitor<'de> for MapVisitor {
            type Value = SubstanceMap;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a map of material datablock name to substance or look")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                // BTreeMap, not HashMap: the diagnostic vocabulary and any future iteration are then
                // ordered by construction rather than by hash seed.
                let mut out = SubstanceMap::default();
                while let Some((name, entry)) = access.next_entry::<String, SubstanceFile>()? {
                    out.file(name, entry).map_err(de::Error::custom)?;
                }
                Ok(out)
            }
        }

        deserializer.deserialize_map(MapVisitor)
    }
}

/// One entry's own validity. A witness states nothing to check; burst facts, wherever stated, are
/// each finite and positive; an unworn row states them, or it states nothing at all.
fn checked(name: &str, substance: Substance) -> Result<Substance, String> {
    if let Some(facts) = substance.burst() {
        checked_burst(name, facts)?;
    }
    match substance {
        Substance::Hard(hard) => checked_hard(name, hard).map(Substance::Hard),
        Substance::Witness => Ok(Substance::Witness),
        Substance::Unworn { burst: None } => Err(format!(
            "substance {name:?} is worn by no volume and states no burst facts — a row no volume \
             wears and no round reads is no substance"
        )),
        unworn @ Substance::Unworn { .. } => Ok(unworn),
    }
}

/// A burst core's three facts, each finite and positive.
fn checked_burst(name: &str, facts: BurstFacts) -> Result<(), String> {
    for (field, value) in [
        ("density", facts.density),
        ("speed_constant_mps", facts.speed_constant),
        ("chemical_energy_j_per_kg", facts.chemical_energy),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(format!(
                "substance {name:?}: burst {field} must be finite and positive (got {value})"
            ));
        }
    }
    Ok(())
}

fn checked_hard(name: &str, substance: HardSubstance) -> Result<HardSubstance, String> {
    if let Some(friction) = substance.friction
        && !(friction.is_finite() && friction >= 0.0)
    {
        return Err(format!(
            "substance {name:?}: friction must be finite and not negative (got {friction})"
        ));
    }
    if substance.bulk.is_none() && substance.feedback.thrown.chips().is_some() {
        return Err(format!(
            "substance {name:?}: feedback.thrown.chips above 0 need `bulk` — a chip lands with its \
             weight, and it sounds as the matter it is off: state the density, or chips 0"
        ));
    }
    if let Some(bulk) = &substance.bulk {
        if substance.facts.is_some() {
            return Err(format!(
                "substance {name:?} states both material facts and bulk facts — each states a \
                 density, and a row states its density once"
            ));
        }
        let stated = [
            ("density", Some(bulk.density)),
            ("tensile", bulk.tensile),
            ("fracture_energy", bulk.fracture_energy),
            ("shear_cohesion", bulk.shear_cohesion),
            ("shear_fracture_energy", bulk.shear_fracture_energy),
            ("shear_modulus", bulk.shear_modulus.map(f64::from)),
        ];
        let seam = &stated[1..];
        if seam.iter().any(|(_, value)| value.is_some()) {
            for (field, value) in seam {
                if value.is_none() {
                    return Err(format!(
                        "substance {name:?}: bulk.{field} is missing from a breakable seam: \
                         author tensile, fracture_energy, shear_cohesion (c, Pa) and \
                         shear_fracture_energy (G_II, J/m²) and shear_modulus (G, Pa) together, each with its material \
                         property source; bulk-only matter states none of these"
                    ));
                }
            }
        }
        for (field, value) in stated
            .into_iter()
            .filter_map(|(field, value)| value.map(|value| (field, value)))
        {
            if !(value as f32).is_finite() || (value as f32) <= 0.0 {
                return Err(format!(
                    "substance {name:?}: bulk.{field} must be positive and finite in simulation precision (got {value}); author a representable value with its material-property source"
                ));
            }
        }
    }
    if let Some(facts) = &substance.facts {
        facts.validate().map_err(|reason| {
            format!("substance {name:?} has unusable material facts: {reason}")
        })?;
    }
    let resistance = match substance.resistance {
        Resistance::Reference => {
            if substance.facts.is_none() {
                return Err(format!(
                    "substance {name:?} is the reference but states no material facts — the \
                     reference's facts ARE the force law's reference constants"
                ));
            }
            Resistance::Reference
        }
        Resistance::Effective(factor) => {
            if !factor.is_finite() {
                return Err(format!(
                    "substance {name:?} resistance.Effective is non-finite ({factor}) — author a finite factor above zero; NaN poisons the chord integral"
                ));
            }
            if factor <= 0.0 {
                return Err(format!(
                    "substance {name:?} resistance.Effective is not positive ({factor}) — author a finite factor above zero; hard matter resists, and a `Witness` is what does not"
                ));
            }
            Resistance::Effective(factor)
        }
    };
    Ok(HardSubstance {
        resistance,
        ..substance
    })
}

/// Why a registry could not be used. Every arm names the offending text so the failure is readable
/// without a debugger.
#[derive(Debug, Clone, PartialEq)]
pub enum SubstanceError {
    /// A load refusal with the exact source file, retaining its typed parser cause.
    File {
        path: std::path::PathBuf,
        source: Box<SubstanceError>,
    },
    /// The RON did not parse, or an entry was refused.
    Parse(String),
    /// The entries parsed, but the registry does not name exactly one reference.
    Reference(String),
    /// A lookup asked for a name the registry does not carry. Carries the name AND the registry's
    /// full vocabulary, because the usual cause is a Blender-side rename and the fix is to read off
    /// which spelling the file actually has.
    Unknown { name: String, known: Vec<String> },
    /// A hard-world lookup named a witness, which carries no resistance to read.
    Witness { name: String },
    /// A hard-world lookup named an unworn substance, which carries no resistance to read.
    Unworn { name: String },
}

impl std::fmt::Display for SubstanceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Parse(err) => write!(f, "materials.ron failed to parse: {err}"),
            Self::Reference(err) => write!(f, "materials.ron names no usable reference: {err}"),
            Self::Unknown { name, known } => write!(
                f,
                "unknown substance {name:?} — assets/materials/materials.ron declares [{}]. \
                 Either the .blend link drifted, the entry was never authored, or the name is a \
                 look's, which is no substance: give the one it is made of.",
                known.join(", ")
            ),
            Self::Witness { name } => write!(
                f,
                "substance {name:?} is a witness: it states no resistance and is never a layer of \
                 the walk"
            ),
            Self::Unworn { name } => write!(
                f,
                "substance {name:?} is worn by no volume: it states no resistance and is never a \
                 layer of the walk"
            ),
        }
    }
}

impl SubstanceRegistry {
    /// The game's damage model refuses invalid materials at load, naming the actual file and
    /// preserving the parser's field and repair. Raw in-memory fixtures use [`Self::from_ron`].
    pub(crate) fn from_ron_at(path: &std::path::Path, text: &str) -> Result<Self, SubstanceError> {
        Self::from_ron(text).map_err(|source| SubstanceError::File {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    /// Parse a registry from RON text: every entry valid, and exactly one reference.
    pub fn from_ron(text: &str) -> Result<Self, SubstanceError> {
        let file: RegistryFile =
            ron::de::from_str(text).map_err(|err| SubstanceError::Parse(err.to_string()))?;
        let SubstanceMap {
            substances,
            looks,
            visuals,
        } = file.substances;
        for (look, matter) in &looks {
            if let Some(matter) = matter
                && !substances
                    .get(matter)
                    .is_some_and(|row| row.hard().is_some())
            {
                return Err(SubstanceError::Parse(format!(
                    "look {look:?} is made of {matter:?}, which is no hard substance of this file — \
                     name one, or `None` for a part no round reads"
                )));
            }
        }
        let references: Vec<&String> = substances
            .iter()
            .filter(|(_, substance)| {
                substance
                    .hard()
                    .is_some_and(|hard| hard.resistance == Resistance::Reference)
            })
            .map(|(name, _)| name)
            .collect();
        let reference = match references.as_slice() {
            [one] => (*one).clone(),
            [] => {
                return Err(SubstanceError::Reference(
                    "no substance is `resistance: Reference` — the force law has no reference \
                     constants and the reference-mm no definition"
                        .into(),
                ));
            }
            several => {
                return Err(SubstanceError::Reference(format!(
                    "{several:?} are all `resistance: Reference` — the reference-mm is a \
                     millimetre of ONE substance"
                )));
            }
        };
        Ok(Self {
            substances,
            looks,
            visuals,
            reference,
        })
    }

    /// The shipped registry, parsed once.
    pub fn shipped_static() -> &'static Self {
        static REGISTRY: std::sync::LazyLock<SubstanceRegistry> =
            std::sync::LazyLock::new(SubstanceRegistry::shipped);
        &REGISTRY
    }

    /// The shipped registry. Panics on a malformed file, matching [`crate::bake`]'s treatment of the
    /// embedded tank spec: a broken authored contract is a build defect, not a runtime condition to
    /// degrade through.
    pub fn shipped() -> Self {
        crate::provenance::shipped("assets/materials/materials.ron", || {
            Self::from_ron_at(
                std::path::Path::new("assets/materials/materials.ron"),
                MATERIALS_RON,
            )
        })
        .unwrap_or_else(|err| panic!("substances: embedded materials.ron is unusable: {err}"))
    }

    /// Every substance's name, in name order.
    pub fn keys(&self) -> Vec<&str> {
        self.substances.keys().map(String::as_str).collect()
    }

    /// Every material datablock name the registry declares, substances and looks, in name order. The
    /// source lint holds a tank's materials to them through the canon file.
    pub fn material_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = (self.substances.keys())
            .chain(self.looks.keys())
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        names
    }

    /// The substance a mesh wearing the material `material` is made of, and its name: the one of that
    /// name, or the look's matter. `None` for ordinary art: a look without matter, and a name the file
    /// does not carry. Whoever holds a glb's material name asks here first; [`Self::get`] knows no
    /// look.
    pub fn matter_of<'a>(&'a self, material: &'a str) -> Option<(&'a str, Substance)> {
        let name = match self.looks.get(material) {
            Some(matter) => matter.as_deref()?,
            None => material,
        };
        self.substances.get(name).map(|row| (name, *row))
    }

    /// Look a substance up by material datablock name. Hard error on an unknown name — never a
    /// default (module doc).
    pub fn get(&self, name: &str) -> Result<Substance, SubstanceError> {
        self.substances.get(name).copied().ok_or_else(|| {
            SubstanceError::Unknown {
                name: name.to_string(),
                // Already ordered: the table is a `BTreeMap`, so the diagnostic is stable run to run.
                known: self.substances.keys().cloned().collect(),
            }
        })
    }

    /// The friction a collider of the hard substance `name` carries
    /// ([`HardSubstance::contact_friction`]); the error names what is missing.
    pub fn contact_friction(&self, name: &str) -> Result<avian3d::prelude::Friction, String> {
        self.hard(name)
            .map_err(|err| err.to_string())
            .and_then(|hard| hard.contact_friction(name))
    }

    /// The hard substance named `name` — hard error on an unknown name, a witness or an unworn
    /// substance.
    pub fn hard(&self, name: &str) -> Result<HardSubstance, SubstanceError> {
        let name = name.to_string();
        match self.get(&name)? {
            Substance::Hard(hard) => Ok(hard),
            Substance::Witness => Err(SubstanceError::Witness { name }),
            Substance::Unworn { .. } => Err(SubstanceError::Unworn { name }),
        }
    }

    /// The visual key (`assets/materials/visuals.ron`) of the material named `name`: `Some` for
    /// every hard substance and look, `None` for a witness, an unworn substance and a name the
    /// registry does not carry. View data: the walk never reads it.
    pub fn visual(&self, name: &str) -> Option<&str> {
        self.visuals.get(name).map(String::as_str)
    }

    /// The identity of the substance named `name` in this registry — hard error on an unknown name.
    pub fn id(&self, name: &str) -> Result<SubstanceId, SubstanceError> {
        self.get(name)?;
        let index = self
            .substances
            .keys()
            .position(|key| key == name)
            .expect("present, checked above");
        Ok(SubstanceId(index as u64))
    }

    /// The surface responses of hard matter. Witnesses and unworn entries have no drawn surface.
    pub(crate) fn feedbacks(&self) -> impl Iterator<Item = SurfaceFeedback> + '_ {
        self.substances
            .values()
            .filter_map(|substance| substance.hard().map(|hard| hard.feedback))
    }

    /// The reference steel's material facts — the force law's reference constants.
    pub fn reference_facts(&self) -> MaterialFacts {
        self.substances[&self.reference]
            .hard()
            .and_then(|reference| reference.facts)
            .expect("the reference is hard and states its facts, checked at parse")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal valid registry around one extra entry, for the refusal tests.
    fn with(extra: &str) -> String {
        format!(
            r#"(substances: {{
                "Ref": Hard(resistance: Reference, visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: Some((
                        density: (7850.0, Fixture("fixture")),
                        flow_strength: (1.0e9, Fixture("fixture")),
                        youngs_modulus: (205.0e9, Fixture("fixture")),
                        poisson_ratio: (0.29, Fixture("fixture"))))),
                {extra}
            }})"#
        )
    }

    /// The fixture rows' head, up to their bulk facts: hard matter of no law's interest here.
    const FIXTURE: &str = r#""Fixture": Hard(resistance: Effective((20.0, Fixture("fixture"))),
                visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")),"#;

    /// A look differs from its matter only to the eye. The bake, the x-ray and the exporter hold a
    /// glb's material name and ask [`SubstanceRegistry::matter_of`]: a look answers with its matter,
    /// or with nothing where no round reads it, and it is no substance itself, so it moves no
    /// [`SubstanceId`]. A mutant that filed looks among the substances fails here.
    #[test]
    fn a_look_is_its_matter_to_everything_but_the_eye() {
        let bare = SubstanceRegistry::from_ron(&with("")).unwrap();
        // Sorted before `Ref`, where a substance would push its id up by one each.
        let looked = SubstanceRegistry::from_ron(&with(
            r#""Dark": Look(matter: Some("Ref"), visual: "dark"),
               "Hole": Look(matter: None, visual: "hole"),"#,
        ))
        .unwrap();
        assert_eq!(looked.id("Ref"), bare.id("Ref"));
        assert_eq!(looked.keys(), ["Ref"]);
        assert_eq!(looked.material_names(), ["Dark", "Hole", "Ref"]);
        assert!(looked.get("Dark").is_err());
        for (material, matter, visual) in [
            ("Dark", Some("Ref"), Some("dark")),
            ("Hole", None, Some("hole")),
            ("Ref", Some("Ref"), Some("fixture")),
            ("Unheard of", None, None),
        ] {
            let made_of = looked.matter_of(material).map(|(name, _)| name);
            assert_eq!(made_of, matter, "{material}");
            assert_eq!(looked.visual(material), visual, "{material}");
        }
        for (refused, why) in [
            (
                r#""Dark": Look(matter: Some("Lead"), visual: "dark"),"#,
                "Lead",
            ),
            (
                r#""Crew": Witness, "Dark": Look(matter: Some("Crew"), visual: "dark"),"#,
                "Crew",
            ),
            (r#""Dark": Look(matter: None, visual: " "),"#, "blank"),
            (r#""Dark": Look(visual: "dark"),"#, "matter"),
            (r#""Ref": Look(matter: None, visual: "dark"),"#, "twice"),
        ] {
            let err = SubstanceRegistry::from_ron(&with(refused))
                .expect_err(refused)
                .to_string();
            assert!(err.contains(why), "{refused}: {err}");
        }
    }

    /// The game's damage model relies on each kind preserving its walk interface: hard matter
    /// carries finite positive resistance, witnesses carry none, and unworn rows supply only
    /// burst facts. Material authors may change or add rows within those domains.
    #[test]
    fn every_shipped_row_holds_its_kinds_invariants() {
        let registry = SubstanceRegistry::shipped();
        assert!(!registry.keys().is_empty(), "the shipped registry has rows");
        for name in registry.keys() {
            let substance = registry.get(name).unwrap();
            match substance {
                Substance::Hard(hard) => {
                    let factor = hard.factor();
                    assert!(
                        factor.is_finite() && factor > 0.0,
                        "{name} has finite positive resistance (factor {factor})"
                    );
                    assert!(
                        matches!(substance.matter(), Some(Matter::Hard { .. })),
                        "{name}"
                    );
                }
                Substance::Witness => {
                    assert_eq!(substance.matter(), Some(Matter::Witness), "{name}");
                }
                Substance::Unworn { .. } => {
                    assert_eq!(substance.matter(), None, "{name}");
                    assert!(substance.burst().is_some(), "{name} states its burst facts");
                }
            }
        }
    }

    /// EVERY WORN SURFACE NAMES ITS LOOK. The tank surface material draws a primitive as the visual
    /// its substance names, so a hard row is refused without one and a blank one, and the key is
    /// the registry's to answer by name; a witness or an unworn row is worn by no drawn surface and
    /// names none. A mutant dropping the key at parse, or answering a witness with one, fails here.
    #[test]
    fn every_hard_substance_names_a_visual_and_nothing_else_does() {
        let registry = SubstanceRegistry::shipped();
        for name in registry.keys() {
            let visual = registry.visual(name);
            match registry.get(name).unwrap() {
                Substance::Hard(_) => assert!(
                    visual.is_some_and(|key| !key.trim().is_empty()),
                    "{name} is hard and names no visual"
                ),
                Substance::Witness | Substance::Unworn { .. } => {
                    assert_eq!(visual, None, "{name} is worn by no drawn surface")
                }
            }
        }
        assert_eq!(registry.visual("not a substance"), None);

        let parsed = SubstanceRegistry::from_ron(&with(
            r#""Mild": Hard(resistance: Effective((800.0, Fixture("fixture"))), visual: "cast", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
        ))
        .expect("a hard row naming a visual parses");
        assert_eq!(parsed.visual("Mild"), Some("cast"));
        for refused in [
            r#""Mild": Hard(resistance: Effective((800.0, Fixture("fixture"))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
            r#""Mild": Hard(resistance: Effective((800.0, Fixture("fixture"))), visual: " ", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
        ] {
            let err = SubstanceRegistry::from_ron(&with(refused))
                .expect_err("a hard row without a visual must not parse");
            assert!(matches!(err, SubstanceError::Parse(_)), "{err}");
        }
    }

    /// A ROW'S FRICTION IS OPTIONAL AND IN DOMAIN: absent reads as `None` (and `contact_friction`
    /// refuses it, naming the row, for a collider that must not fall back to Avian's default), a
    /// stated value is carried under the one pair rule, and a negative or non-finite one is
    /// refused. Every collider of a substance that touches others reads it.
    #[test]
    fn a_rows_friction_is_optional_and_in_domain() {
        let row = |extra: &str| {
            with(&format!(
                r#""Clay": Hard(resistance: Effective((20.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None{extra}),"#
            ))
        };
        let bare = SubstanceRegistry::from_ron(&row("")).unwrap();
        assert_eq!(bare.hard("Clay").unwrap().friction, None);
        assert!(
            bare.hard("Clay")
                .unwrap()
                .contact_friction("Clay")
                .unwrap_err()
                .contains("Clay")
        );
        let stated =
            SubstanceRegistry::from_ron(&row(r#", friction: Some((0.7, Fixture("fixture")))"#))
                .unwrap();
        assert_eq!(
            stated.hard("Clay").unwrap().contact_friction("Clay"),
            Ok(avian3d::prelude::Friction::new(0.7).with_combine_rule(PAIR_RULE))
        );
        for bad in ["-0.1", "inf"] {
            assert!(
                SubstanceRegistry::from_ron(&row(&format!(
                    r#", friction: Some(({bad}, Fixture("fixture")))"#
                )))
                .is_err(),
                "{bad}"
            );
        }
    }

    /// A ROW STATES ITS DENSITY ONCE: density alone admits bulk-only matter; the construction
    /// bake reads it for every chunk's mass, and a row stating bulk beside material facts (each with a
    /// density) is refused, as is a bulk fact out of its domain. A mutant reading the density off
    /// the wrong block, or letting two densities stand, fails here. Matter that gives chips has to state
    /// it: a mutant that lets them stand without is a chip that lands unheard.
    #[test]
    fn bulk_facts_state_a_non_metal_s_density_once() {
        let bulk = r#"bulk: Some((density: (1800.0, Fixture("fixture"))))"#;
        let row = |extra: &str| {
            with(&format!(
                r#""Clay": Hard(resistance: Effective((20.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), {extra}),"#
            ))
        };
        let registry = SubstanceRegistry::from_ron(&row(&format!("facts: None, {bulk}")))
            .expect("a non-metal with bulk facts parses");
        assert_eq!(registry.hard("Clay").unwrap().density(), Some(1800.0));
        assert_eq!(registry.hard("Ref").unwrap().density(), Some(7850.0));
        let bare = SubstanceRegistry::from_ron(&row("facts: None")).unwrap();
        assert_eq!(bare.hard("Clay").unwrap().density(), None);
        let chipped = |extra: &str| {
            let text = row(extra);
            let (before, after) =
                (text.rsplit_once(r#"chips: (0.0, Fixture("fixture"))"#)).unwrap();
            let chips = r#"chips: (0.5, Fixture("f")), chip_length: Some((2.0, Fixture("f")))"#;
            SubstanceRegistry::from_ron(&format!("{before}{chips}{after}"))
        };
        assert!(chipped(&format!("facts: None, {bulk}")).is_ok());
        let weightless = chipped("facts: None").unwrap_err().to_string();
        assert!(weightless.contains("thrown.chips"), "{weightless}");
        let both = format!(
            r#"facts: Some((density: (7850.0, Fixture("f")), flow_strength: (1.0e9, Fixture("f")), youngs_modulus: (205.0e9, Fixture("f")), poisson_ratio: (0.29, Fixture("f")))), {bulk}"#
        );
        for refused in [
            both,
            format!("facts: None, {}", bulk.replace("1800.0", "0.0")),
        ] {
            let err = SubstanceRegistry::from_ron(&row(&refused)).expect_err(&refused);
            assert!(err.to_string().contains("density"), "{err}");
        }
    }

    /// BREAKABLE MATERIALS NEED BOTH SHEAR FACTS AT LOAD (the game's environment destruction
    /// model). The bake and construction loader must refuse an incomplete seam, naming its file,
    /// row, missing field and repair, so the punch ring never reads a code default.
    /// ASSUMED fixture values isolate the contract from changes in shipped material numbers.
    /// TWO MODULI OF ONE SOLID (the game's environment destruction model): a breakable row's shear
    /// modulus is judged against its Young's modulus at load, since a contact law reads them
    /// together. `G = E/8` gives Poisson's ratio 3 (DERIVED) and a negative compliance, a NaN
    /// contact force downstream; it is refused naming the file, the row, both fields and the
    /// repair, and `G = 3E/8` (ν = ⅓) loads with its compliance. Fixture data.
    #[test]
    fn a_shear_modulus_no_solid_has_beside_its_youngs_is_refused_at_load() {
        let row = |shear: &str| {
            with(&format!(
                r#"{FIXTURE}
                bulk: Some((density: (1800.0, Fixture("fixture")),
                    tensile: Some((1.0e6, Fixture("fixture"))),
                    fracture_energy: Some((10.0, Fixture("fixture"))),
                    shear_modulus: Some(({shear}, Fixture("fixture"))),
                    shear_cohesion: Some((200000.0, Fixture("fixture"))),
                    shear_fracture_energy: Some((30.0, Fixture("fixture"))),
                    blast: Some((compressive_strength: Some((20e6, Fixture("fixture"))),
                        compressive_dif: Some((2.0, Fixture("fixture"))),
                        solid_density: Some((2500.0, Fixture("fixture"))),
                        youngs_modulus: Some((8e9, Fixture("fixture"))),
                        tensile_dif: Some((3.0, Fixture("fixture")))))))),"#,
            ))
        };
        let path = std::path::Path::new("fixture/materials.ron");
        SubstanceRegistry::from_ron_at(path, &row("3e9")).expect("ν = ⅓ loads");
        let poisson = 8.0 / 6.0 - 1.0;
        let expected = (1.0 - poisson * poisson) / 8e9;
        let contact = Compliance::of(8e9, 3e9).expect("ν = ⅓").get();
        assert!((contact - expected).abs() <= 1e-9 * expected);
        let err = SubstanceRegistry::from_ron_at(path, &row("1e9"))
            .unwrap_err()
            .to_string();
        for required in [
            "fixture/materials.ron",
            "Fixture",
            "bulk.shear_modulus",
            "bulk.blast.youngs_modulus",
            "author",
        ] {
            assert!(err.contains(required), "{required}: {err}");
        }
    }

    #[test]
    fn a_breakable_row_missing_either_shear_fact_is_refused_at_load() {
        let cohesion = r#"shear_cohesion: Some((200000.0, Fixture("fixture")))"#;
        let energy = r#"shear_fracture_energy: Some((30.0, Fixture("fixture")))"#;
        let row = |shear: &str| {
            with(&format!(
                r#"{FIXTURE}
                bulk: Some((density: (1800.0, Fixture("fixture")),
                    tensile: Some((1.0e6, Fixture("fixture"))),
                    fracture_energy: Some((10.0, Fixture("fixture"))),
                    shear_modulus: Some((3e9, Fixture("fixture"))), {shear},
                    blast: Some((compressive_strength: Some((20e6, Fixture("fixture"))),
                        compressive_dif: Some((2.0, Fixture("fixture"))),
                        solid_density: Some((2500.0, Fixture("fixture"))),
                        youngs_modulus: Some((8e9, Fixture("fixture"))),
                        tensile_dif: Some((3.0, Fixture("fixture")))))))),"#,
            ))
        };
        let path = std::path::Path::new("fixture/materials.ron");
        SubstanceRegistry::from_ron_at(path, &row(&format!("{cohesion}, {energy}")))
            .expect("a complete sourced seam loads");
        for (fields, missing) in [
            (cohesion, "shear_fracture_energy"),
            (energy, "shear_cohesion"),
        ] {
            let err = SubstanceRegistry::from_ron_at(path, &row(fields))
                .unwrap_err()
                .to_string();
            for required in [
                "fixture/materials.ron",
                "Fixture",
                missing,
                "author",
                "source",
            ] {
                assert!(err.contains(required), "{required}: {err}");
            }
        }
        for (field, valid, other) in [
            ("shear_cohesion", cohesion, energy),
            ("shear_fracture_energy", energy, cohesion),
        ] {
            for value in ["0.0", "-1.0", "NaN", "inf"] {
                let fields = format!(r#"{field}: Some(({value}, Fixture("fixture"))), {other}"#);
                let err = SubstanceRegistry::from_ron_at(path, &row(&fields))
                    .unwrap_err()
                    .to_string();
                assert!(err.contains(field) && err.contains("positive"), "{err}");
            }
            let bare = if field == "shear_cohesion" {
                "200000.0"
            } else {
                "30.0"
            };
            let fields = valid.replace(&format!(r#"({bare}, Fixture("fixture"))"#), bare);
            let err = SubstanceRegistry::from_ron_at(path, &row(&format!("{fields}, {other}")))
                .unwrap_err()
                .to_string();
            assert!(err.contains("provenance"), "{err}");
        }
    }

    /// A GRAIN IS STATED WHOLE, POSITIVE, BESIDE A BLAST BLOCK AND A SEAM, AND STRONGER AND STIFFER
    /// ALONG THAN ACROSS (the game's environment destruction model). A seam reads its values
    /// along and across the grain on its two shadows (`construction::fracture::Grained`), the
    /// joint law divides by both moduli, and the fractured-zone and scab laws read the values
    /// across as the least the row bears ([`BulkFacts::tensile`]); so a grain missing a fact, a
    /// zero, negative or non-finite one, one beside no blast block or no seam, or a value along at
    /// or below its value across is refused at load naming the row, the field and the repair.
    /// Fixture data.
    #[test]
    fn a_grain_loads_only_whole_positive_and_the_strong_way_beside_a_seam() {
        let fields = [
            ("youngs_modulus", "1e10", "bulk.blast.youngs_modulus", "1e9"),
            ("tensile_strength", "3e7", "bulk.tensile", "1e6"),
            ("bending_strength", "4e7", "bulk.tensile", "1e6"),
            ("fracture_energy", "1e3", "bulk.fracture_energy", "10.0"),
        ];
        let grain = |field: usize, value: Option<&str>| -> String {
            fields
                .iter()
                .enumerate()
                .filter_map(|(k, &(name, along, ..))| {
                    let value = if k == field { value } else { Some(along) };
                    value
                        .map(|v| format!(r#"along_grain_{name}: Some(({v}, Fixture("fixture"))),"#))
                })
                .collect()
        };
        let row = |seam: &str, blast: bool, grain: String| {
            let blast = if blast {
                r#"blast: Some((compressive_strength: Some((5e6, Fixture("fixture"))),
                        compressive_dif: Some((2.0, Fixture("fixture"))),
                        solid_density: Some((1500.0, Fixture("fixture"))),
                        youngs_modulus: Some((1e9, Fixture("fixture"))),
                        tensile_dif: Some((3.0, Fixture("fixture"))))),"#
            } else {
                ""
            };
            with(&format!(
                r#"{FIXTURE}
                bulk: Some((density: (500.0, Fixture("fixture")), {seam} {blast} {grain}))),"#
            ))
        };
        let seam = r#"tensile: Some((1.0e6, Fixture("fixture"))),
                    fracture_energy: Some((10.0, Fixture("fixture"))),
                    shear_modulus: Some((4e8, Fixture("fixture"))),
                    shear_cohesion: Some((200000.0, Fixture("fixture"))),
                    shear_fracture_energy: Some((30.0, Fixture("fixture"))),"#;
        let refusal = |text: String, field: &str, cause: &str| {
            let err = SubstanceRegistry::from_ron(&text).unwrap_err().to_string();
            for required in ["Fixture", field, cause, "author"] {
                assert!(err.contains(required), "{required}: {err}");
            }
        };
        SubstanceRegistry::from_ron(&row(seam, true, grain(usize::MAX, None)))
            .expect("a whole grain, stronger and stiffer along than across, loads");
        for (k, &(name, _, across_field, across)) in fields.iter().enumerate() {
            let field = format!("bulk.along_grain_{name}");
            for invalid in ["0.0", "-1.0", "NaN", "inf"] {
                refusal(
                    row(seam, true, grain(k, Some(invalid))),
                    &field,
                    "finite and positive",
                );
            }
            refusal(row(seam, true, grain(k, None)), "along_grain_", "together");
            let at_across = row(seam, true, grain(k, Some(across)));
            refusal(at_across, &field, &format!("above {across_field}"));
        }
        refusal(
            row("", false, grain(usize::MAX, None)),
            "bulk.along_grain",
            "bulk.blast",
        );
        let opening = seam.replacen(
            r#"fracture_energy: Some((10.0, Fixture("fixture"))),"#,
            "",
            1,
        );
        refusal(
            row(&opening, true, grain(usize::MAX, None)),
            "bulk.fracture_energy",
            "no seam",
        );
    }

    /// Units load only whole, positive and beside the seam that joins them and no grain: what a
    /// crushed chunk breaks into, the work that takes and how it then lies are read off them, so a
    /// number left out or non-positive would make the work or the heap infinite or none. Fixture
    /// data.
    #[test]
    fn units_load_only_whole_and_positive_beside_a_seam_and_no_grain() {
        let lengths = ["length", "height", "width", "joint"];
        let rubble = ["bulking", "slope", "bears_pa"];
        let units = |changed: usize, value: Option<&str>| -> String {
            let stated = |names: &[&str], from: usize, whole: &str| -> String {
                (names.iter().enumerate())
                    .filter_map(|(k, name)| {
                        let value = if from + k == changed {
                            value
                        } else {
                            Some(whole)
                        };
                        value.map(|v| format!(r#"{name}: ({v}, Fixture("fixture")),"#))
                    })
                    .collect()
            };
            let (lengths, rubble) = (stated(&lengths, 0, "0.2"), stated(&rubble, 4, "1.5"));
            format!("units: Some(({lengths} rubble: ({rubble}))),")
        };
        let row = |seam: bool, rest: &str| {
            let seam = if seam { UNIT_SEAM } else { "" };
            with(&format!(
                r#"{FIXTURE}
                bulk: Some((density: (1800.0, Fixture("fixture")), {seam} {rest}))),"#
            ))
        };
        let whole = units(usize::MAX, None);
        let registry = SubstanceRegistry::from_ron(&row(true, &whole)).expect("whole units load");
        let bulk = registry.hard("Fixture").unwrap().bulk.unwrap();
        let faces = bulk.units.expect("the units stated").faces();
        assert!((faces - 3.0 / 0.4).abs() < 1e-9, "{faces} m²/m³");
        let refusal = |text: String, required: &[&str]| {
            let err = SubstanceRegistry::from_ron(&text).unwrap_err().to_string();
            for word in required {
                assert!(err.contains(word), "{word}: {err}");
            }
        };
        for (k, name) in lengths.iter().chain(&rubble).enumerate() {
            refusal(row(true, &units(k, None)), &[*name]);
            let block = if k < lengths.len() { "" } else { "rubble." };
            for invalid in ["0.0", "-0.1", "NaN", "inf"] {
                let field = format!("bulk.units.{block}{name}");
                let text = row(true, &units(k, Some(invalid)));
                refusal(text, &["Fixture", &field, "finite and positive", "author"]);
            }
        }
        let packs = row(true, &units(lengths.len(), Some("0.9")));
        SubstanceRegistry::from_ron(&packs).expect("loose matter packs under a track");
        refusal(row(false, &whole), &["Fixture", "bulk.units", "no seam"]);
        let grain = r#"along_grain_youngs_modulus: Some((1e10, Fixture("fixture"))),
            along_grain_tensile_strength: Some((3e7, Fixture("fixture"))),
            along_grain_bending_strength: Some((4e7, Fixture("fixture"))),
            along_grain_fracture_energy: Some((1e3, Fixture("fixture"))),"#;
        let grained = row(true, &format!("{whole} {grain}"));
        refusal(grained, &["Fixture", "bulk.units", "grain", "drop one"]);
    }

    /// A whole seam beside its blast facts, as the unit tests' rows state one. Fixture data.
    const UNIT_SEAM: &str = r#"tensile: Some((1.0e6, Fixture("fixture"))),
        fracture_energy: Some((10.0, Fixture("fixture"))),
        shear_modulus: Some((4e8, Fixture("fixture"))),
        shear_cohesion: Some((200000.0, Fixture("fixture"))),
        shear_fracture_energy: Some((30.0, Fixture("fixture"))),
        blast: Some((compressive_strength: Some((5e6, Fixture("fixture"))),
            compressive_dif: Some((2.0, Fixture("fixture"))),
            solid_density: Some((2500.0, Fixture("fixture"))),
            youngs_modulus: Some((1e9, Fixture("fixture"))),
            tensile_dif: Some((3.0, Fixture("fixture"))))),"#;

    /// BREAKABLE BLAST INPUTS ARE COMPLETE AND SOURCED BEFORE PLAY (the game's environment
    /// destruction model). The crush law and the scab law rely on no missing field becoming a
    /// code default, on finite positive inputs in the simulation's f32 units, and on nonzero
    /// pore volume. Admission requires only consumed inputs; source context stays in provenance.
    /// Each omission and invalid value names its file, row, field and repair. Fixture data.
    #[test]
    fn a_breakable_row_needs_only_complete_sourced_blast_inputs_at_load() {
        let fields = [
            ("compressive_strength", "20e6"),
            ("compressive_dif", "2.0"),
            ("solid_density", "2500.0"),
            ("youngs_modulus", "8e9"),
            ("tensile_dif", "3.0"),
        ];
        let authored: Vec<String> = fields
            .iter()
            .map(|(field, value)| format!(r#"{field}: Some(({value}, Fixture("fixture")))"#))
            .collect();
        let row = |blast: &str| {
            with(&format!(
                r#"
            {FIXTURE}
                bulk: Some((density: (1800.0, Fixture("fixture")),
                    tensile: Some((1e6, Fixture("fixture"))),
                    fracture_energy: Some((10.0, Fixture("fixture"))),
                    shear_modulus: Some((3e9, Fixture("fixture"))),
                    shear_cohesion: Some((200000.0, Fixture("fixture"))),
                    shear_fracture_energy: Some((30.0, Fixture("fixture"))), {blast}))),
        "#
            ))
        };
        let path = std::path::Path::new("fixture/materials.ron");
        let load = |blast: &str| SubstanceRegistry::from_ron_at(path, &row(blast));
        let block = |fields: &[String]| format!("blast: Some(({}))", fields.join(","));
        load(&block(&authored)).expect("complete sourced fixture loads");
        // The game's environment destruction model consumes every seam coefficient in f32.
        // Fixture mutations leave every companion field complete; refusals name the changed seam field.
        for (field, valid) in [
            ("tensile", "1e6"),
            ("fracture_energy", "10.0"),
            ("shear_cohesion", "200000.0"),
            ("shear_fracture_energy", "30.0"),
        ] {
            for invalid in ["-1.0", "1e100", "1e-100"] {
                let text = row(&block(&authored)).replace(
                    &format!("{field}: Some(({valid},"),
                    &format!("{field}: Some(({invalid},"),
                );
                let error = SubstanceRegistry::from_ron_at(path, &text)
                    .unwrap_err()
                    .to_string();
                for required in ["fixture/materials.ron", "Fixture", field, "author"] {
                    assert!(error.contains(required), "{required}: {error}");
                }
            }
            let text = row(&block(&authored)).replace(
                &format!("{field}: Some(({valid}, Fixture(\"fixture\"))),"),
                "",
            );
            let error = SubstanceRegistry::from_ron_at(path, &text)
                .unwrap_err()
                .to_string();
            assert!(error.contains(field), "{error}");
        }

        let refusal = |blast: &str, field: &str| {
            let err = load(blast).unwrap_err().to_string();
            for required in [
                "fixture/materials.ron",
                "Fixture",
                field,
                "author",
                "source",
            ] {
                assert!(err.contains(required), "{required}: {err}");
            }
        };
        refusal("", "bulk.blast");
        for (index, (field, valid)) in fields.iter().enumerate() {
            let mut missing = authored.clone();
            missing.remove(index);
            refusal(&block(&missing), field);
            for invalid in ["0.0", "-1.0", "NaN", "inf"] {
                let mut invalid_fields = authored.clone();
                invalid_fields[index] = authored[index].replace(valid, invalid);
                refusal(&block(&invalid_fields), field);
            }
            let mut bare = authored.clone();
            bare[index] = format!("{field}: Some({valid})");
            let err = load(&block(&bare)).unwrap_err().to_string();
            assert!(err.contains("provenance"), "{err}");
        }
        for (index, value, field) in [
            (1, "0.5", "compressive_dif"),
            (2, "1800.0", "solid_density"),
            (2, "1700.0", "solid_density"),
            (0, "1e308", "compressive_strength"),
            (0, "1e40", "compressive_strength"),
            (0, "1e-100", "compressive_strength"),
            (1, "1e40", "compressive_dif"),
            (4, "0.5", "tensile_dif"),
            (4, "1e40", "tensile_dif"),
        ] {
            let mut invalid = authored.clone();
            invalid[index] = authored[index].replace(fields[index].1, value);
            refusal(&block(&invalid), field);
        }
        // ASSUMED fixture data: a finite dynamic product cannot rescue a static seam strength
        // that rounds to zero. The simulation stores that static strength independently.
        let mut extreme = authored.clone();
        extreme[4] = authored[4].replace("3.0", "1e100");
        let text = row(&block(&extreme)).replace("tensile: Some((1e6,", "tensile: Some((1e-100,");
        let error = SubstanceRegistry::from_ron_at(path, &text)
            .unwrap_err()
            .to_string();
        for required in [
            "fixture/materials.ron",
            "Fixture",
            "tensile",
            "author",
            "source",
        ] {
            assert!(error.contains(required), "{required}: {error}");
        }
    }

    /// EVERY SHIPPED BREAKABLE MATERIAL CARRIES THE SHEAR PAIR (the game's environment
    /// destruction model). Every construction's material seam needs both independently sourced
    /// properties. This ranges over the registry, so a new material must meet the same gate.
    #[test]
    fn every_shipped_breakable_material_carries_both_shear_facts() {
        let registry = SubstanceRegistry::shipped_static();
        for (name, substance) in &registry.substances {
            if let Some(bulk) = substance.hard().and_then(|hard| hard.bulk)
                && bulk.tensile.is_some()
            {
                assert!(
                    bulk.shear_cohesion
                        .is_some_and(|value| value.is_finite() && value > 0.0),
                    "{name}: c"
                );
                assert!(
                    bulk.shear_fracture_energy
                        .is_some_and(|value| value.is_finite() && value > 0.0),
                    "{name}: G_II"
                );
            }
        }
    }

    /// A witness is a bare `Witness`: it states no resistance, so a resistance on one does not parse,
    /// and it can be neither the reference nor counted as one.
    #[test]
    fn a_witness_carries_no_resistance() {
        let registry = SubstanceRegistry::from_ron(&with(r#""Crew": Witness,"#))
            .expect("a bare witness parses");
        assert_eq!(registry.get("Crew").unwrap(), Substance::Witness);
        assert_eq!(
            registry.get("Crew").unwrap().matter(),
            Some(Matter::Witness)
        );
        assert!(registry.get("Crew").unwrap().hard().is_none());
        for refused in [
            r#""Crew": Witness(resistance: Effective((10.0, Fixture("fixture")))),"#,
            r#""Crew": Witness(visual: "fixture"),"#,
        ] {
            let err = SubstanceRegistry::from_ron(&with(refused))
                .expect_err("a witness stating a field must not parse");
            assert!(matches!(err, SubstanceError::Parse(_)), "{err}");
        }
        let only = SubstanceRegistry::from_ron(r#"(substances: { "Crew": Witness })"#)
            .expect_err("a witness is no reference");
        assert!(matches!(only, SubstanceError::Reference(_)), "{only}");
    }

    /// A burst core worn by no volume states its two facts and nothing the walk reads: the walk's
    /// resistance lookup ([`SubstanceRegistry::hard`], which `ballistics::walk::VolumeMaterial::of`
    /// reads for every volume) refuses it by name, and it is no primitive's matter, so a volume
    /// that names it fails closed instead of joining the walk. An unworn row stating no burst facts,
    /// a fact out of its domain or without provenance, and a resistance on an unworn row do not
    /// load. A mutant that hands an unworn substance to the walk as hard matter of any factor, or as
    /// a witness, or that reads an unworn row stating nothing as a substance, fails here.
    #[test]
    fn an_unworn_burst_core_is_refused_by_the_walk_and_states_only_its_facts() {
        let entry = |density: &str| {
            with(&format!(
                r#""Core": Unworn(burst: Some((density: ({density}, Fixture("fixture")), speed_constant_mps: (2680.0, Fixture("fixture")), chemical_energy_j_per_kg: (4.184e6, Fixture("fixture"))))),"#
            ))
        };
        let registry = SubstanceRegistry::from_ron(&entry("1650.0")).expect("a burst core parses");
        let core = registry.get("Core").unwrap();
        assert_eq!(
            core.burst(),
            Some(BurstFacts {
                density: 1650.0,
                speed_constant: 2680.0,
                chemical_energy: 4.184e6,
            })
        );
        assert_eq!(core.matter(), None);
        assert!(core.hard().is_none());
        let refused = registry
            .hard("Core")
            .expect_err("the walk reads no unworn substance");
        assert_eq!(
            refused,
            SubstanceError::Unworn {
                name: "Core".into()
            }
        );
        let walked = crate::ballistics::VolumeMaterial::of(&registry, "Core")
            .expect_err("a volume naming an unworn substance fails closed");
        assert!(walked.to_string().contains("Core"), "{walked}");
        assert_eq!(registry.get("Ref").unwrap().burst(), None);

        for density in ["0.0", "-1.0", "NaN", "inf"] {
            let err = SubstanceRegistry::from_ron(&entry(density)).expect_err(density);
            assert!(
                err.to_string().contains("Core") && err.to_string().contains("density"),
                "{density}: {err}"
            );
        }
        let empty = r#""Core": Unworn(burst: None),"#;
        let err = SubstanceRegistry::from_ron(&with(empty)).expect_err(empty);
        assert!(
            err.to_string().contains("Core") && err.to_string().contains("no burst facts"),
            "{empty}: {err}"
        );
        for refused in [
            r#""Core": Unworn(burst: Some((density: 1650.0, speed_constant_mps: (2680.0, Fixture("fixture")), chemical_energy_j_per_kg: (4.184e6, Fixture("fixture"))))),"#,
            r#""Core": Unworn(burst: Some((density: (1650.0, Fixture("fixture")), speed_constant_mps: (2680.0, Fixture("fixture")), chemical_energy_j_per_kg: (4.184e6, Fixture("fixture")))), resistance: Reference),"#,
            r#""Core": Unworn(burst: Some((density: (1650.0, Fixture("fixture")), speed_constant_mps: (2680.0, Fixture("fixture"))))),"#,
        ] {
            let err = SubstanceRegistry::from_ron(&with(refused)).expect_err(refused);
            assert!(matches!(err, SubstanceError::Parse(_)), "{err}");
        }
    }

    /// Burst facts are an optional field of a hard row too: a hard substance that states them is a
    /// burst core a round's block may name, and stays matter the walk reads at its own factor,
    /// unchanged by them; a hard row without them states none. Its burst facts are checked as an
    /// unworn row's are. A mutant that drops a hard row's burst facts, or lets them move what the
    /// walk reads, fails here.
    #[test]
    fn a_hard_row_may_state_burst_facts_too() {
        let hard = |burst: &str| {
            with(&format!(
                r#""Filler": Hard(resistance: Effective((200.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None{burst}),"#
            ))
        };
        let plain = SubstanceRegistry::from_ron(&hard("")).expect("a hard row without burst facts");
        let both = SubstanceRegistry::from_ron(&hard(
            r#", burst: Some((density: (1650.0, Fixture("fixture")), speed_constant_mps: (2680.0, Fixture("fixture")), chemical_energy_j_per_kg: (4.184e6, Fixture("fixture"))))"#,
        ))
        .expect("a hard row with burst facts");
        assert_eq!(plain.get("Filler").unwrap().burst(), None);
        assert_eq!(
            both.get("Filler").unwrap().burst(),
            Some(BurstFacts {
                density: 1650.0,
                speed_constant: 2680.0,
                chemical_energy: 4.184e6,
            })
        );
        assert_eq!(
            both.get("Filler").unwrap().matter(),
            plain.get("Filler").unwrap().matter()
        );
        assert_eq!(
            both.get("Filler").unwrap().matter(),
            Some(Matter::Hard {
                factor: 200.0,
                debris_ratio: plain.hard("Filler").unwrap().debris_ratio,
            })
        );
        let err = SubstanceRegistry::from_ron(&hard(
            r#", burst: Some((density: (1650.0, Fixture("fixture")), speed_constant_mps: (0.0, Fixture("fixture")), chemical_energy_j_per_kg: (4.184e6, Fixture("fixture"))))"#,
        ))
        .expect_err("a speed constant of zero");
        assert!(
            err.to_string().contains("Filler") && err.to_string().contains("speed_constant_mps"),
            "{err}"
        );
    }

    #[test]
    fn unknown_name_is_an_error_naming_the_name_never_a_default() {
        let registry = SubstanceRegistry::shipped();
        let err = registry
            .get("Unobtainium")
            .expect_err("an unknown substance must not resolve");
        match &err {
            SubstanceError::Unknown { name, known } => {
                assert_eq!(name, "Unobtainium");
                assert!(known.contains(&"RHA".to_string()));
            }
            other => panic!("expected Unknown, got {other:?}"),
        }
        assert!(err.to_string().contains("Unobtainium"));
    }

    #[test]
    fn an_unknown_field_fails_the_parse() {
        let err = SubstanceRegistry::from_ron(&with(
            r#""Steel": Hard(resistance: Effective((900.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None, hardness: 3.0),"#,
        ))
        .expect_err("deny_unknown_fields must reject a stray key");
        assert!(matches!(err, SubstanceError::Parse(_)));
    }

    /// A factor or a fact authored without its provenance does not load.
    #[test]
    fn a_number_without_provenance_fails_the_parse() {
        let bare_factor = with(
            r#""Cast": Hard(resistance: Effective(900.0), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
        );
        let bare_fact = with(
            r#""Mild": Hard(resistance: Effective((800.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")),
                facts: Some((density: 7900.0, flow_strength: (0.4e9, Fixture("fixture")),
                youngs_modulus: (190.0e9, Fixture("fixture")), poisson_ratio: (0.29, Fixture("fixture"))))),"#,
        );
        for text in [bare_factor, bare_fact] {
            let err = SubstanceRegistry::from_ron(&text).expect_err("a bare number must not load");
            assert!(matches!(err, SubstanceError::Parse(_)), "{err}");
            assert!(err.to_string().contains("provenance"), "{err}");
        }
    }

    /// A duplicated datablock name means two different answers for one join key. Serde's default
    /// map fill would silently keep the last one; the file must be refused instead, naming the key.
    #[test]
    fn a_duplicated_substance_name_fails_the_parse() {
        let err = SubstanceRegistry::from_ron(&with(
            r#""Cast": Hard(resistance: Effective((900.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),
               "Cast": Hard(resistance: Effective((10.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
        ))
        .expect_err("a duplicate key must not silently overwrite");
        assert!(err.to_string().contains("Cast"), "{err}");
        assert!(err.to_string().contains("twice"), "{err}");
    }

    /// The game's damage model: hard matter resists, and a round at rest against it lodges by that
    /// alone. A negative factor breaks §13.6 monotonicity (adding the volume would LOWER
    /// protection), and matter of none is a witness.
    #[test]
    fn a_factor_that_is_not_positive_fails_the_parse() {
        for factor in ["-50.0", "0.0", "-0.0"] {
            let text = with(&format!(
                r#""Rubber": Hard(resistance: Effective(({factor}, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#,
            ));
            let path = std::path::Path::new("assets/materials/materials.ron");
            let err = SubstanceRegistry::from_ron_at(path, &text).expect_err(factor);
            for required in [
                "assets/materials/materials.ron",
                "Rubber",
                "resistance.Effective is not positive",
                "author a finite factor above zero",
            ] {
                assert!(err.to_string().contains(required), "{err}");
            }
        }
    }

    /// A non-finite factor poisons the chord integral and the total order the walk sorts on.
    #[test]
    fn a_non_finite_factor_fails_the_parse() {
        for literal in ["NaN", "inf", "-inf"] {
            let err = SubstanceRegistry::from_ron(&with(&format!(
                r#""Flesh": Hard(resistance: Effective(({literal}, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None),"#
            )))
            .unwrap_err();
            assert!(
                err.to_string().contains("Flesh"),
                "factor {literal} must be refused by name, got {err}"
            );
        }
    }

    /// The debris half-angle converts once, at parse, to the field law's ratio `1/sin α` (90° to
    /// exactly 1, the hemisphere), and an angle outside `(0°, 90°]` — or one the law cannot
    /// resolve, or none at all — is refused naming the substance. The spall cone's width rests on it: an
    /// angle past 90° would throw back into the plate the cone leaves, and a ratio below 1 is a
    /// field the ball law does not have. Fixture angles.
    #[test]
    fn a_debris_half_angle_outside_the_quarter_turn_is_refused() {
        let entry = |degrees: &str| {
            with(&format!(
                r#""Odd": Hard(resistance: Effective((500.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: ({degrees}, Fixture("fixture")), facts: None),"#
            ))
        };
        let ratio = |degrees: &str| {
            SubstanceRegistry::from_ron(&entry(degrees))
                .unwrap()
                .hard("Odd")
                .unwrap()
                .debris_ratio
        };
        assert_eq!(ratio("90.0"), 1.0);
        let thirty = ratio("30.0");
        assert!((thirty - 2.0).abs() < 2.0 * f32::EPSILON, "{thirty}");
        assert!(
            ratio("26.2") > ratio("40.0"),
            "a narrower cone has the larger ratio"
        );
        for degrees in ["0.0", "-5.0", "90.5", "180.0", "NaN", "inf", "1.0e-9"] {
            let err = SubstanceRegistry::from_ron(&entry(degrees)).expect_err(degrees);
            assert!(err.to_string().contains("Odd"), "{degrees}: {err}");
            assert!(
                err.to_string().contains("debris half-angle"),
                "{degrees}: {err}"
            );
        }
        let missing = SubstanceRegistry::from_ron(&with(
            r#""Odd": Hard(resistance: Effective((500.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), facts: None),"#,
        ))
        .expect_err("a hard entry states its debris half-angle");
        assert!(
            missing.to_string().contains("debris_half_angle_deg"),
            "{missing}"
        );
    }

    /// Every fact out of its domain is refused by entry and by field.
    #[test]
    fn facts_out_of_domain_fail_the_parse() {
        let base = [
            ("density", "7850.0"),
            ("flow_strength", "1.0e9"),
            ("youngs_modulus", "205.0e9"),
            ("poisson_ratio", "0.29"),
        ];
        for (field, bad) in [
            ("density", "0.0"),
            ("density", "NaN"),
            ("flow_strength", "-1.0e9"),
            ("youngs_modulus", "inf"),
            ("poisson_ratio", "0.5"),
            ("poisson_ratio", "0.0"),
            // E / (3 (1 − ν) Y) far below e⁻¹: the cavity law states no positive strength.
            ("youngs_modulus", "1.0e6"),
        ] {
            let facts = base
                .iter()
                .map(|(name, value)| {
                    let value = if *name == field { bad } else { value };
                    format!(r#"{name}: ({value}, Fixture("fixture"))"#)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let err = SubstanceRegistry::from_ron(&with(&format!(
                r#""Odd": Hard(resistance: Effective((500.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: Some(({facts}))),"#
            )))
            .expect_err("facts out of domain must not parse");
            assert!(
                err.to_string().contains("Odd"),
                "{field} = {bad} must be refused by name, got {err}"
            );
        }
    }

    /// The reference states the force law's constants, so it must carry facts; and there is
    /// exactly one.
    #[test]
    fn the_reference_is_exactly_one_entry_with_facts() {
        let factless = SubstanceRegistry::from_ron(
            r#"(substances: { "Ref": Hard(resistance: Reference, visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None) })"#,
        )
        .expect_err("a reference without facts must not parse");
        assert!(factless.to_string().contains("Ref"), "{factless}");

        let none = SubstanceRegistry::from_ron(
            r#"(substances: { "Cast": Hard(resistance: Effective((900.0, Fixture("fixture"))), visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: None) })"#,
        )
        .expect_err("a registry without a reference must not load");
        assert!(matches!(none, SubstanceError::Reference(_)), "{none}");

        let two = SubstanceRegistry::from_ron(&with(
            r#""Other": Hard(resistance: Reference, visual: "fixture", feedback: (exposed_linear_rgb: ((0.5, 0.51, 0.53), Fixture("fixture")), powder_linear_rgb: ((0.47, 0.47, 0.47), Fixture("fixture")), metallic: (1.0, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")), sparks: (true, Fixture("fixture")), thrown: (dust: (0.0, Fixture("fixture")), chips: (0.0, Fixture("fixture")))), debris_half_angle_deg: (26.2, Fixture("fixture")), facts: Some((
                density: (7800.0, Fixture("fixture")),
                flow_strength: (1.18e9, Fixture("fixture")),
                youngs_modulus: (190.0e9, Fixture("fixture")),
                poisson_ratio: (0.29, Fixture("fixture"))))),"#,
        ))
        .expect_err("two references must not load");
        assert!(matches!(two, SubstanceError::Reference(_)), "{two}");
    }

    /// At `ν = ½` the compressible cavity form reduces to the incompressible one,
    /// `(2/3) · (1 + ln(2E / (3Y))) · Y`, for any material.
    #[test]
    fn cavity_strength_reduces_to_the_incompressible_form() {
        for (flow_strength, youngs_modulus) in [
            (1.0e9f64, 205.0e9f64),
            (0.276e9, 69.0e9),
            (0.4e9, 190.0e9),
            (2.7e9, 600.0e9),
        ] {
            let incompressible = 2.0 / 3.0
                * (1.0 + (2.0 * youngs_modulus / (3.0 * flow_strength)).ln())
                * flow_strength;
            let got = MaterialFacts {
                density: 1.0,
                flow_strength,
                youngs_modulus,
                poisson_ratio: 0.5,
            }
            .cavity_strength();
            assert!(
                (got / incompressible - 1.0).abs() < 1.0e-12,
                "Y {flow_strength}, E {youngs_modulus}: {got} vs {incompressible}"
            );
        }
    }

    /// The game's force law needs the compressible cavity term at a unit elastic ratio:
    /// ln(1) = 0 leaves exactly two thirds of flow strength. Fixture facts make that ratio one
    /// away from the incompressible limit, independently of the shipped reference material.
    #[test]
    fn cavity_strength_at_unit_elastic_ratio_is_two_thirds_flow_strength() {
        let facts = MaterialFacts {
            density: 1.0,
            flow_strength: 3.0e6,
            youngs_modulus: 6.75e6,
            poisson_ratio: 0.25,
        };
        let expected = 2.0e6;
        assert!((facts.cavity_strength() / expected - 1.0).abs() <= f64::EPSILON);
    }
}
