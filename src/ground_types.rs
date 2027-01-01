//! The GROUND-TYPE TABLE: each kind of ground the map is made of, from squishy mud to hard concrete,
//! as data (`assets/terrain/ground_types.ron`). Each terrain pack names the type it is
//! (`terrain_surface::Pack::ground`, in the map's `surface.ron`).
//!
//! Required, labelled `grip`, `elastic_length_m` and reference-pressure `rolling_resistance` become a
//! [`crate::ground_field::ContactGround`]. `GroundTypes::parse` refuses malformed or incomplete
//! rows and values outside their domains before publication. `terrain_solver_friction` is
//! separate: Avian solid-body contacts have no track footprint and read that explicit stand-in.
//! The laws, proxy derivations and limitations live in
//! `.agents/docs/design/track-model/architecture.md`, section 5a.
//!
//! # A print's depth
//!
//! One number per tank per ground type: the type's softness times the tank's ground pressure
//! (mass over track footprint, both read from tank data — `track::rig_geom::ground_pressure_kpa`),
//! capped by the type ([`PrintResponse::depth_m`]). The shoe's sole, its lowest face, sinks that
//! deep, and the baked link shape prints inside it, each point its clearance over the sole less
//! deep (`track_prints::store`), so the sole prints first and the rest of the shoe only where the
//! ground lets it in that far. Zero softness is hard ground: nothing sinks. No per-contact load, no
//! weight distribution, and no bearing share: the sole is read as bearing the whole footprint,
//! though it bears only part of it (on the shipped shoe about 40 %, MEASURED from its mesh).
//!
//! A softness is the ground's sinkage at one pressure over that pressure, so it stands in for the
//! exponent of each ground's own curve. The file says where each came from. The prints' tastes are tuned by
//! eye in play (`track_prints::tuning`), which writes the table back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::provenance::Labelled;
use crate::track_prints::WetGround;

/// The table's path under the asset root.
pub(crate) const GROUND_TYPES_PATH: &str = "terrain/ground_types.ron";

/// How one ground type takes a track print. Each field's domain is [`GroundTypes::parse`]'s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrintResponse {
    /// Print depth per unit of ground pressure, mm per kPa: how deep the sole sinks; finite, not
    /// negative, zero on hard ground.
    pub(crate) softness_mm_per_kpa: Labelled<f32>,
    /// The deepest print this ground draws, mm, whatever the pressure: a track-prints taste, from 0
    /// to the near store's clearance span ([`crate::track_prints::CLEARANCE_SPAN_M`]).
    pub(crate) depth_cap_mm: Labelled<f32>,
    /// The share of the ground's albedo a print takes away where a sole lay, 0..=1.
    pub(crate) darkening: Labelled<f32>,
    /// Roughness multiplier where a sole lay, finite and positive: below 1 reads wet.
    pub(crate) roughness_gain: Labelled<f32>,
}

impl PrintResponse {
    /// The shipping depth law for one ground at full weight, at finite, nonnegative `kpa`.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn depth_m(&self, kpa: f32) -> f32 {
        let params = crate::terrain_blend::TerrainBlendParams {
            print_softness: Vec4::splat(self.softness_mm_per_kpa.value / 1000.0),
            print_cap: Vec4::splat(self.depth_cap_mm.value / 1000.0),
            ..Default::default()
        };
        crate::terrain_blend::sinkage_m(&params, Vec4::X, kpa)
    }

    /// The albedo multiplier where a sole lay: 0..=1, as `darkening` is.
    pub(crate) fn albedo_gain(&self) -> f32 {
        1.0 - self.darkening.value
    }
}

/// How readily one ground type gives up dust to a muzzle blast, and what its bare soil looks like (view
/// only, `vfx::blast`). The domain is [`GroundTypes::parse`]'s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DustResponse {
    /// The share of the dust under a gun's muzzle this ground lifts when dry, 0..=1: loose fines give it
    /// all, paving little. The match's water takes its part of that share
    /// ([`crate::terrain_blend::dust_sources`]).
    pub(crate) erodibility: Labelled<f32>,
    /// The mean albedo of its bare soil in a dry match, sRGB, each channel 0..=1. The ground is drawn in it
    /// where no straw covers it ([`crate::terrain_surface::Pack::albedo`]), and all that is lifted has it.
    pub(crate) colour_srgb: Labelled<[f32; 3]>,
    /// What is left of that albedo where the soil is soaked, 0..=1: below the surface, and on a tank fresh from it.
    pub(crate) damp_albedo: Labelled<f32>,
}

impl DustResponse {
    pub(crate) fn soil(&self) -> BareSoil {
        BareSoil {
            albedo: Color::srgb_from_array(self.colour_srgb.value)
                .to_linear()
                .to_vec3(),
            damp_albedo: self.damp_albedo.value,
        }
    }
}

/// The bare soil of a ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BareSoil {
    /// Its mean albedo when dry, linear.
    pub(crate) albedo: Vec3,
    /// [`DustResponse::damp_albedo`].
    pub(crate) damp_albedo: f32,
}

impl BareSoil {
    /// The mean albedo of what lies below the surface, linear: it is damp on any day.
    pub(crate) fn below(&self) -> Vec3 {
        self.albedo * self.damp_albedo
    }
}

/// A soil as it lies at one place in a match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LyingSoil {
    pub(crate) bare: BareSoil,
    /// 0 dry to 1 soaked.
    pub(crate) wet: f32,
}

impl LyingSoil {
    /// The share of its powder that still flies: its water binds the rest.
    pub(crate) fn loose(&self) -> f32 {
        1.0 - self.wet
    }

    /// What its water leaves of its dry albedo.
    pub(crate) fn albedo_gain(&self) -> f32 {
        1.0 - self.wet * (1.0 - self.bare.damp_albedo)
    }
}

/// What a round's strike on this ground throws (view only, `vfx::impact`): its own fact beside
/// [`DustResponse`], since a muzzle blast's gas and a round's strike do not lift a ground alike.
/// Its powder is as damp as the ground lies, what it throws from below is soaked soil. The domain is
/// [`GroundTypes::parse`]'s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StrikeResponse {
    /// The share of a strike's authored read this ground throws when dry, 0..=1. The match's water takes
    /// its part of the powder, never of the clods or the scar.
    pub(crate) lifted: Labelled<f32>,
    /// Whether a strike on this ground throws contact sparks.
    pub(crate) sparks: Labelled<bool>,
}

/// One painted ground's part in a strike, per [`GroundTypes::strike_sources`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrikeSource {
    pub(crate) soil: LyingSoil,
    pub(crate) sparks: bool,
}

/// One ground type: one block per thing the ground drives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroundType {
    /// Effective track grip: capacity divided by normal load.
    pub(crate) grip: Labelled<f32>,
    /// The recoverable displacement (m) at which a shoe at the ground's full strength gives all its
    /// grip. Zero is a ground that stores none of its own.
    pub(crate) elastic_length_m: Labelled<f32>,
    pub(crate) print: PrintResponse,
    /// Total motion resistance at the `rolling_reference_kpa` of `assets/driving/grip.ron`.
    pub(crate) rolling_resistance: Labelled<f32>,
    pub(crate) dust: DustResponse,
    pub(crate) strike: StrikeResponse,
    /// How much of this ground, wet, stays on what drives over it, 0..=1. View only
    /// ([`crate::terrain_blend::soil`]).
    pub(crate) sticks: Labelled<f32>,
}

impl GroundType {
    /// What this ground brings to a track contact standing wholly on it.
    pub(crate) fn contact(&self) -> crate::ground_field::ContactGround {
        crate::ground_field::ContactGround {
            grip: self.grip.value,
            rolling_resistance: self.rolling_resistance.value,
            elastic_length_m: self.elastic_length_m.value,
        }
    }
}

/// The table, keyed by the name a pack's contract uses.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroundTypes {
    /// Stand-in for Avian solid-body contacts, which have no soil footprint area.
    pub(crate) terrain_solver_friction: Labelled<f32>,
    /// The type crushed masonry is to a track ([`crate::fill`]).
    pub(crate) rubble: Labelled<String>,
    pub(crate) types: BTreeMap<String, GroundType>,
}

/// Why the table could not be read or written: the file's I/O, its RON, a value [`GroundTypes::parse`]
/// refuses, or the table's own serialization. Each keeps its source, so the editor's status line
/// (`track_prints::tuning`) and the load-time panic say which.
#[derive(Debug)]
pub(crate) enum GroundTableError {
    /// Reading or writing `path` failed.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The text is not the table's RON (a malformed file, a missing or unknown field).
    Ron(ron::error::SpannedError),
    /// The text parses and states a value outside its domain, or lacks a pack's ground: the
    /// refusal names the ground and the field.
    Refused(String),
    /// The table could not be written as RON.
    #[cfg(any(feature = "dev_ui", test))]
    Serialize(ron::Error),
}

impl std::fmt::Display for GroundTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Ron(err) => write!(f, "{err}"),
            Self::Refused(why) => f.write_str(why),
            #[cfg(any(feature = "dev_ui", test))]
            Self::Serialize(err) => write!(f, "cannot write the table as RON: {err}"),
        }
    }
}

impl GroundTypes {
    /// The table at `path`, or why it could not be read.
    pub(crate) fn load(path: &Path) -> Result<Self, GroundTableError> {
        let text = std::fs::read_to_string(path).map_err(|source| GroundTableError::Io {
            path: path.to_owned(),
            source,
        })?;
        crate::provenance::with_shipped_policy(|| Self::parse(&text))
    }

    /// The table `text` holds, or why it is refused: a malformed file, a missing field or one the
    /// table does not know, a value outside its domain (grip and elastic length must be finite and
    /// nonnegative; a darkening outside 0..=1 is an albedo gain no material holds; a negative depth or
    /// softness prints upward).
    pub(crate) fn parse(text: &str) -> Result<Self, GroundTableError> {
        let table: Self = ron::de::from_str(text).map_err(GroundTableError::Ron)?;
        if !table.terrain_solver_friction.value.is_finite()
            || table.terrain_solver_friction.value < 0.0
            || !matches!(
                table.terrain_solver_friction.label,
                crate::provenance::Provenance::StandIn(_)
                    | crate::provenance::Provenance::Fixture(_)
            )
        {
            return Err(GroundTableError::Refused(format!(
                "{GROUND_TYPES_PATH}: terrain_solver_friction must be finite, nonnegative and StandIn; state the missing solid-body/soil contact law"
            )));
        }
        let fact = |value: &Labelled<f32>| {
            matches!(
                value.label,
                crate::provenance::Provenance::Measured(_)
                    | crate::provenance::Provenance::Derived(_)
                    | crate::provenance::Provenance::Unknown(_)
                    | crate::provenance::Provenance::Fixture(_)
            )
        };
        for (name, ground) in &table.types {
            for (field, number, settle) in [
                (
                    "grip",
                    &ground.grip,
                    "measure track pull at a stated pressure",
                ),
                (
                    "elastic_length_m",
                    &ground.elastic_length_m,
                    "measure the unloading curve of a shear test on this ground",
                ),
                (
                    "rolling_resistance",
                    &ground.rolling_resistance,
                    "measure coast-down at a stated pressure",
                ),
                (
                    "print.softness_mm_per_kpa",
                    &ground.print.softness_mm_per_kpa,
                    "measure the depth of a track's print at a stated pressure",
                ),
            ] {
                if !fact(number) {
                    return Err(GroundTableError::Refused(format!(
                        "{GROUND_TYPES_PATH}: ground {name:?}: {field} must state a fact or Unknown; {settle}"
                    )));
                }
            }
            let print = &ground.print;
            for (field, value, in_domain, domain) in [
                (
                    "grip",
                    ground.grip.value,
                    ground.grip.value.is_finite() && ground.grip.value >= 0.0,
                    "a finite coefficient of 0 or more",
                ),
                (
                    "elastic_length_m",
                    ground.elastic_length_m.value,
                    ground.elastic_length_m.value.is_finite()
                        && ground.elastic_length_m.value >= 0.0,
                    "a finite length of 0 m or more",
                ),
                (
                    "rolling_resistance",
                    ground.rolling_resistance.value,
                    ground.rolling_resistance.value.is_finite()
                        && ground.rolling_resistance.value
                            >= crate::track::contact::forces::rigid_rolling_resistance(),
                    "a finite coefficient at least grip.ron rigid_rolling_resistance; correct the reference-pressure coast-down fact",
                ),
                (
                    "dust.erodibility",
                    ground.dust.erodibility.value,
                    (0.0..=1.0).contains(&ground.dust.erodibility.value),
                    "a share in 0..=1",
                ),
                (
                    "strike.lifted",
                    ground.strike.lifted.value,
                    (0.0..=1.0).contains(&ground.strike.lifted.value),
                    "a share in 0..=1",
                ),
                (
                    "sticks",
                    ground.sticks.value,
                    (0.0..=1.0).contains(&ground.sticks.value),
                    "a share in 0..=1",
                ),
                (
                    "dust.damp_albedo",
                    ground.dust.damp_albedo.value,
                    (0.0..=1.0).contains(&ground.dust.damp_albedo.value),
                    "a share in 0..=1",
                ),
                (
                    "print.softness_mm_per_kpa",
                    print.softness_mm_per_kpa.value,
                    print.softness_mm_per_kpa.value.is_finite()
                        && print.softness_mm_per_kpa.value >= 0.0,
                    "finite and 0 or more",
                ),
                (
                    "print.depth_cap_mm",
                    print.depth_cap_mm.value,
                    print.depth_cap_mm.value >= 0.0
                        && print.depth_cap_mm.value / 1000.0
                            <= crate::track_prints::CLEARANCE_SPAN_M,
                    "0 to 255 mm, the clearance over a sole the near store's reach byte spans",
                ),
                (
                    "print.darkening",
                    print.darkening.value,
                    (0.0..=1.0).contains(&print.darkening.value),
                    "a share in 0..=1",
                ),
                (
                    "print.roughness_gain",
                    print.roughness_gain.value,
                    print.roughness_gain.value.is_finite() && print.roughness_gain.value > 0.0,
                    "a finite multiplier above 0",
                ),
            ]
            .into_iter()
            .chain(ground.dust.colour_srgb.value.map(|channel| {
                (
                    "dust.colour_srgb",
                    channel,
                    (0.0..=1.0).contains(&channel),
                    "a share in 0..=1",
                )
            })) {
                if !in_domain {
                    return Err(GroundTableError::Refused(format!(
                        "{GROUND_TYPES_PATH}: ground type {name:?}: `{field}` is {value}; state it \
                         as {domain}"
                    )));
                }
            }
        }
        if !table.types.contains_key(&table.rubble.value)
            || !matches!(
                table.rubble.label,
                crate::provenance::Provenance::StandIn(_)
                    | crate::provenance::Provenance::Fixture(_)
            )
        {
            return Err(GroundTableError::Refused(format!(
                "{GROUND_TYPES_PATH}: rubble must name a type of this table, labelled StandIn (got \
                 {:?}; it has {:?})",
                table.rubble.value,
                table.types.keys().collect::<Vec<_>>()
            )));
        }
        Ok(table)
    }

    /// The shipped table's path.
    pub(crate) fn shipped_path() -> PathBuf {
        crate::assets::asset_root().join(GROUND_TYPES_PATH)
    }

    /// The shipped table. A missing or unreadable table is a broken build, not a ground with no
    /// prints, so it aborts naming the file (ADR-0011).
    pub(crate) fn load_shipped() -> Self {
        Self::load_from(&crate::assets::asset_root())
    }

    /// [`Self::load_shipped`] of the asset root `root`.
    pub(crate) fn load_from(root: &Path) -> Self {
        let path = root.join(GROUND_TYPES_PATH);
        Self::load(&path)
            .unwrap_or_else(|err| panic!("the ground-type table {}: {err}", path.display()))
    }

    /// Avian solid-body contacts have no soil footprint; their explicit solver stand-in
    /// remains separate from the track's constitutive ground rows.
    pub(crate) fn terrain_friction(&self) -> avian3d::prelude::Friction {
        crate::substances::contact_friction(self.terrain_solver_friction.value)
    }

    /// The type named `name`. Every pack's ground is a key (`terrain_surface::read` refuses another), so a
    /// lookup that misses is a caller naming a ground no pack is, and aborts naming both.
    pub(crate) fn get(&self, name: &str) -> &GroundType {
        self.types.get(name).unwrap_or_else(|| {
            panic!(
                "a terrain pack names ground type {name:?}, which the ground-type table lacks \
                 (it has {:?})",
                self.types.keys().collect::<Vec<_>>()
            )
        })
    }

    /// What a strike on `ground` throws, per slot: its share of a fully lifting ground's read (the slot's
    /// painted weight times its [`StrikeResponse::lifted`]) and its soil as it lies. The shares sum to the
    /// blended lift, in 0..=1.
    pub(crate) fn strike_sources(&self, ground: &WetGround) -> [(f32, StrikeSource); 4] {
        let WetGround { weights, wetness } = ground;
        let packs = crate::terrain_surface::surface().packs();
        std::array::from_fn(|slot| {
            let ground = self.get(&packs[slot].ground);
            (
                weights[slot] * ground.strike.lifted.value,
                StrikeSource {
                    soil: LyingSoil {
                        bare: ground.dust.soil(),
                        wet: wetness[slot],
                    },
                    sparks: ground.strike.sparks.value,
                },
            )
        })
    }

    /// The table as the file holds it.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn to_file_text(&self) -> Result<String, GroundTableError> {
        // Under the shipped file's own preamble, so a save keeps the file self-describing and its
        // explanation has one owner.
        let header: String = include_str!("../assets/terrain/ground_types.ron")
            .lines()
            .take_while(|line| line.starts_with("//"))
            .flat_map(|line| [line, "\n"])
            .collect();
        let body = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new())
            .map_err(GroundTableError::Serialize)?;
        Ok(format!("{header}{body}\n"))
    }

    /// Write the table to `path`, replacing it through a sibling temporary file so a failed write
    /// never leaves half a table.
    #[cfg(feature = "dev_ui")]
    pub(crate) fn save(&self, path: &Path) -> Result<(), GroundTableError> {
        let text = self.to_file_text()?;
        let temporary = path.with_extension("ron.tmp");
        std::fs::write(&temporary, text).map_err(|source| GroundTableError::Io {
            path: temporary.clone(),
            source,
        })?;
        std::fs::rename(&temporary, path).map_err(|source| GroundTableError::Io {
            path: path.to_owned(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIXTURE DATA: a row's `print` block, its `dust` block and how much of it sticks.
    const PRINT: &str = r#"print: (softness_mm_per_kpa: (0.5, Fixture("fixture")), depth_cap_mm: (50.0, Fixture("fixture")), darkening: (0.2, Fixture("fixture")), roughness_gain: (1.0, Fixture("fixture")))"#;
    const DUST: &str = r#"dust: (erodibility: (0.5, Fixture("fixture")), colour_srgb: ((0.5, 0.4, 0.3), Fixture("fixture")), damp_albedo: (0.5, Fixture("fixture")))"#;
    const STICKS: &str = r#"sticks: (0.5, Fixture("fixture"))"#;

    /// FIXTURE DATA: how a ground of this softness and cap prints.
    fn print(softness_mm_per_kpa: f32, depth_cap_mm: f32) -> PrintResponse {
        let [softness_mm_per_kpa, depth_cap_mm, darkening, roughness_gain] =
            [softness_mm_per_kpa, depth_cap_mm, 0.0, 1.0].map(|value| Labelled {
                value,
                label: crate::provenance::Provenance::Fixture("fixture".into()),
            });
        PrintResponse {
            softness_mm_per_kpa,
            depth_cap_mm,
            darkening,
            roughness_gain,
        }
    }

    /// A minimal table text: every ground a terrain pack names, each with every field
    /// authored, the base pack's carrying `base` in place of its block.
    /// Fixture placeholders stand for no ground; rolling reads the shared hard datum so a new
    /// measurement cannot invalidate an otherwise valid fixture.
    fn table_text(base: &str) -> String {
        let hard = crate::track::contact::forces::rigid_rolling_resistance();
        let block = format!(
            "grip: (0.5, Fixture(\"fixture\")), elastic_length_m: (0.01, Fixture(\"fixture\")), \
                     {PRINT}, rolling_resistance: ({hard}, Fixture(\"fixture\")), {DUST}, \
                     strike: (lifted: (0.5, Fixture(\"fixture\")), sparks: (false, \
                     Fixture(\"fixture\"))), {STICKS}"
        );
        let [base_ground, layers @ ..] = crate::terrain_surface::surface().grounds();
        let layers: String = layers
            .iter()
            .map(|ground| format!(", {ground:?}: ({block})"))
            .collect();
        format!(
            "(terrain_solver_friction: (0.5, Fixture(\"fixture\")), rubble: ({base_ground:?}, Fixture(\"fixture\")), types: {{{base_ground:?}: ({base}){layers}}})"
        )
    }

    /// A RIGID GROUND PRINTS NO DEPTH: a ground with no softness takes no print at any pressure,
    /// which is what keeps a road a road under the heaviest tank. FIXTURE DATA (a labelled
    /// zero-softness response); the class invariant holds for every shipped row too: a row prints
    /// exactly when its softness and its cap are both above zero.
    #[test]
    fn a_ground_with_no_softness_prints_no_depth() {
        let rigid = print(0.0, 150.0);
        for kpa in [0.0, 50.0, 111.0, 255.0] {
            assert_eq!(rigid.depth_m(kpa), 0.0, "a rigid ground at {kpa} kPa");
        }
        let table = GroundTypes::load(&GroundTypes::shipped_path()).expect("the shipped table");
        for (name, ground) in &table.types {
            let print = &ground.print;
            let prints = print.softness_mm_per_kpa.value > 0.0 && print.depth_cap_mm.value > 0.0;
            assert_eq!(print.depth_m(100.0) > 0.0, prints, "{name}");
        }
    }

    /// HIGHER GROUND PRESSURE PRINTS DEEPER on the same ground, until the ground's cap holds it:
    /// a heavier tank on the same footprint sinks further, and no tank sinks past what the ground
    /// allows. Two pressures, no tank: the law reads the pressure and nothing else about a vehicle.
    #[test]
    fn higher_ground_pressure_prints_deeper_on_the_same_ground() {
        // Fixture: keep the cap law exercised even if every shipped ground is tuned to be rigid.
        let deformable = print(0.5, 50.0);
        let table = GroundTypes::load(&GroundTypes::shipped_path()).expect("the shipped table");
        for (name, print) in std::iter::once(("inline fixture", &deformable)).chain(
            table
                .types
                .iter()
                .map(|(name, ground)| (name.as_str(), &ground.print)),
        ) {
            let (softness, cap_mm) = (print.softness_mm_per_kpa.value, print.depth_cap_mm.value);
            if softness <= 0.0 || cap_mm <= 0.0 {
                // Grounds that cannot print have no increasing interval.
                continue;
            }
            // Both witnesses must be below this ground's cap: a valid live-tuned table may
            // saturate at either of the fixed pressures a fixture happened to choose.
            let cap_kpa = cap_mm / softness;
            let (light, heavy) = (0.25 * cap_kpa, 0.5 * cap_kpa);
            assert!(
                print.depth_m(heavy) > print.depth_m(light),
                "{name}: {heavy} kPa prints deeper than {light} kPa"
            );
            assert!(
                (print.depth_m(2.0 * cap_kpa) - cap_mm / 1000.0).abs() < 1e-6,
                "{name}: the cap holds any pressure"
            );
        }
    }

    /// A GROUND THAT STATES TOO LITTLE IS REFUSED AT LOAD, naming what is missing, so no consumer meets a
    /// grip, a print or a soil that nobody stated. Mutant: a `#[serde(default)]` on a required field.
    #[test]
    fn a_ground_that_states_too_little_is_refused_at_load() {
        let hard = crate::track::contact::forces::rigid_rolling_resistance();
        let rolling = format!("rolling_resistance: ({hard}, Fixture(\"fixture\"))");
        let row = format!(
            r#"grip: (0.5, Fixture("fixture")), elastic_length_m: (0.01, Fixture("fixture")), {PRINT}, {rolling}, {DUST}, strike: (lifted: (0.5, Fixture("fixture")), sparks: (false, Fixture("fixture"))), {STICKS}"#
        );
        let table = GroundTypes::parse(&table_text(&row)).expect("the whole row loads");
        assert_eq!(
            table.terrain_friction().combine_rule,
            crate::substances::PAIR_RULE
        );
        let unlabelled = format!("rolling_resistance: {hard}");
        for (missing, stated, instead) in [
            ("print", format!("{PRINT}, ").as_str(), ""),
            ("grip", r#"grip: (0.5, Fixture("fixture")), "#, ""),
            (
                "elastic_length_m",
                r#"elastic_length_m: (0.01, Fixture("fixture")), "#,
                "",
            ),
            (
                "provenance",
                r#"elastic_length_m: (0.01, Fixture("fixture"))"#,
                "elastic_length_m: 0.01",
            ),
            ("rolling_resistance", format!("{rolling}, ").as_str(), ""),
            ("provenance", rolling.as_str(), unlabelled.as_str()),
            ("dust", format!("{DUST}, ").as_str(), ""),
            (
                "erodibility",
                r#"erodibility: (0.5, Fixture("fixture")), "#,
                "",
            ),
            (
                "colour_srgb",
                r#"colour_srgb: ((0.5, 0.4, 0.3), Fixture("fixture")), "#,
                "",
            ),
            (
                "damp_albedo",
                r#", damp_albedo: (0.5, Fixture("fixture"))"#,
                "",
            ),
            (
                "strike",
                r#"strike: (lifted: (0.5, Fixture("fixture")), sparks: (false, Fixture("fixture"))), "#,
                "",
            ),
            ("lifted", r#"lifted: (0.5, Fixture("fixture")), "#, ""),
            ("sparks", r#", sparks: (false, Fixture("fixture"))"#, ""),
            (
                "provenance",
                r#"sparks: (false, Fixture("fixture"))"#,
                "sparks: false",
            ),
            ("sticks", format!(", {STICKS}").as_str(), ""),
        ] {
            let less = row.replacen(stated, instead, 1);
            assert_ne!(less, row, "{missing}: the row states {stated}");
            let error = GroundTypes::parse(&table_text(&less))
                .expect_err(missing)
                .to_string();
            assert!(error.contains(missing), "{missing}: {error}");
        }
    }

    /// Ground coefficients must be facts; accepting a Taste hides a missing measurement.
    #[test]
    fn ground_coefficients_require_fact_provenance() {
        let table = GroundTypes::load_shipped();
        let text = table.to_file_text().unwrap();
        for field in [
            "grip",
            "elastic_length_m",
            "rolling_resistance",
            "print.softness_mm_per_kpa",
        ] {
            let mut invalid = table.clone();
            let ground = invalid.types.get_mut("gravel").unwrap();
            let number = match field {
                "grip" => &mut ground.grip,
                "elastic_length_m" => &mut ground.elastic_length_m,
                "rolling_resistance" => &mut ground.rolling_resistance,
                _ => &mut ground.print.softness_mm_per_kpa,
            };
            number.label = crate::provenance::Provenance::Taste("fixture invalid job".into());
            let error = GroundTypes::parse(&invalid.to_file_text().unwrap())
                .unwrap_err()
                .to_string();
            assert!(error.contains(field) && error.contains("gravel"));
        }
        GroundTypes::parse(&text).unwrap();
    }

    /// A VALUE OUT OF DOMAIN IS REFUSED AT LOAD, NAMING THE FILE, THE GROUND AND THE FIELD: a
    /// negative grip is a negative capacity and an infinite one an unbounded grip; a negative shear
    /// length stores slip backwards and an infinite one never builds grip; a darkening outside
    /// 0..=1 is an albedo gain no material holds; a negative softness or cap prints upward, a cap
    /// past the near store's 255 mm clearance span prints where a shoe clears the ground
    /// (`track_prints::store`), and a roughness gain of 0 or less is no surface. Every terrain
    /// collider and the prints read the table through [`GroundTypes::parse`]. Mutant: a
    /// parse that skips a field's check, or checks only one of sign and finiteness, loads one of
    /// these. A zero grip and a zero elastic length are in domain and load, and a misspelt field is
    /// refused rather than read as a ground that states none.
    #[test]
    fn a_value_out_of_domain_is_refused_at_load_naming_the_ground() {
        let base = crate::terrain_surface::surface().base.ground.as_str();
        let row = |[
            softness,
            cap,
            darkening,
            roughness,
            friction,
            rolling,
            erodibility,
            lifted,
            shear,
            sticks,
            damp,
            colour,
        ]: [&str; 12]| {
            format!(
                "grip: ({friction}, Fixture(\"fixture\")), elastic_length_m: ({shear}, Fixture(\"fixture\")), \
                 print: (softness_mm_per_kpa: ({softness}, Fixture(\"fixture\")), \
                 depth_cap_mm: ({cap}, Fixture(\"fixture\")), \
                 darkening: ({darkening}, Fixture(\"fixture\")), \
                 roughness_gain: ({roughness}, Fixture(\"fixture\"))), \
                 rolling_resistance: ({rolling}, Fixture(\"fixture\")), \
                 dust: (erodibility: ({erodibility}, Fixture(\"fixture\")), \
                 colour_srgb: ({colour}, Fixture(\"fixture\")), \
                 damp_albedo: ({damp}, Fixture(\"fixture\"))), \
                 strike: (lifted: ({lifted}, Fixture(\"fixture\")), sparks: (false, \
                 Fixture(\"fixture\"))), sticks: ({sticks}, Fixture(\"fixture\"))"
            )
        };
        let hard = crate::track::contact::forces::rigid_rolling_resistance();
        let below_hard = if hard > 0.0 { hard / 2.0 } else { -1.0 }.to_string();
        let hard = hard.to_string();
        let ok = [
            "0.5",
            "50.0",
            "0.2",
            "1.0",
            "0.5",
            hard.as_str(),
            "0.5",
            "0.5",
            "0.01",
            "0.5",
            "0.5",
            "(0.5, 0.4, 0.3)",
        ];
        let fields = [
            "print.softness_mm_per_kpa",
            "print.depth_cap_mm",
            "print.darkening",
            "print.roughness_gain",
            "grip",
            "rolling_resistance",
            "dust.erodibility",
            "strike.lifted",
            "elastic_length_m",
            "sticks",
            "dust.damp_albedo",
            "dust.colour_srgb",
        ];
        let bad: [&[&str]; 12] = [
            &["-0.1", "inf", "NaN"],
            &["-1.0", "256.0", "inf", "NaN"],
            &["-0.1", "1.1", "NaN"],
            &["0.0", "-1.0", "inf", "NaN"],
            &["-0.1", "inf", "-inf", "NaN"],
            &["-0.01", below_hard.as_str(), "inf", "NaN"],
            &["-0.1", "1.1", "NaN"],
            &["-0.1", "1.1", "NaN"],
            &["-0.001", "inf", "NaN"],
            &["-0.1", "1.1", "NaN"],
            &["-0.1", "1.1", "NaN"],
            &["(-0.1, 0.4, 0.3)", "(0.5, 1.1, 0.3)", "(0.5, 0.4, NaN)"],
        ];
        for (index, field) in fields.iter().enumerate() {
            for value in bad[index] {
                let mut values = ok;
                values[index] = value;
                let text = table_text(&row(values));
                let error = GroundTypes::parse(&text).expect_err(value).to_string();
                assert!(
                    error.contains(GROUND_TYPES_PATH)
                        && error.contains(&format!("{base:?}"))
                        && error.contains(&format!("`{field}`")),
                    "{field} {value}: {error}"
                );
            }
        }
        let mut zero = ok;
        zero[4] = "0.0";
        zero[8] = "0.0";
        let zero = GroundTypes::parse(&table_text(&row(zero)))
            .expect("zero grip and zero elastic length are in domain");
        assert_eq!(zero.get(base).contact().grip, 0.0);
        assert_eq!(zero.get(base).contact().elastic_length_m, 0.0);
        let mut deepest = ok;
        deepest[1] = "255.0";
        GroundTypes::parse(&table_text(&row(deepest))).expect("a cap at the clearance span loads");
        let misspelt = table_text(&row(ok)).replacen("grip:", "gripp:", 1);
        assert!(GroundTypes::parse(&misspelt).is_err());
    }

    /// A strike's sources lie in the shader's slot order, each the slot's painted weight times that
    /// ground's own `strike.lifted`, never its muzzle `dust.erodibility`, and carry that ground's
    /// soil, damp share and spark fact. `vfx::impact` rolls one contact's read over them. Mutant: a
    /// share read from the muzzle number, or a slot order off the paint's, fails here. FIXTURE DATA.
    #[test]
    fn strike_sources_weigh_each_pack_by_its_own_lift() {
        let mut table = GroundTypes::load(&GroundTypes::shipped_path()).expect("the shipped table");
        let packs = crate::terrain_surface::surface().packs();
        // By the ground, which two packs may share: its lift, and whether it sparks.
        let mut given = BTreeMap::new();
        for pack in packs {
            let nth = given.len();
            given
                .entry(pack.ground.as_str())
                .or_insert((0.1 * (nth + 1) as f32, nth == 1));
        }
        for (name, (lifted, sparks)) in &given {
            let ground = table.types.get_mut(*name).expect("a pack's ground");
            ground.strike.lifted.value = *lifted;
            ground.strike.sparks.value = *sparks;
            ground.dust.erodibility.value = 1.0 - lifted;
            ground.dust.damp_albedo.value = *lifted;
        }
        let ground = WetGround {
            weights: Vec4::new(0.4, 0.3, 0.2, 0.1),
            wetness: Vec4::new(0.0, 0.2, 0.4, 0.6),
        };
        for (slot, (share, source)) in table.strike_sources(&ground).into_iter().enumerate() {
            let (lifted, sparks) = given[packs[slot].ground.as_str()];
            assert_eq!(share, ground.weights[slot] * lifted, "slot {slot}");
            let soil = table.get(&packs[slot].ground).dust.soil();
            assert_eq!(
                (source.soil.bare, soil.damp_albedo),
                (soil, lifted),
                "slot {slot}"
            );
            assert_eq!(source.soil.wet, ground.wetness[slot], "slot {slot}");
            assert_eq!(source.sparks, sparks, "slot {slot}");
        }
    }

    /// A saved table reads back as the table: the owner's tuned values survive the round trip
    /// through the file, header comment and all, and every labelled value keeps its job and note
    /// (the tuning panel saves the whole table; an unlabelled value does not load back, so a save
    /// that dropped a label fails here).
    #[test]
    fn a_saved_table_reads_back_unchanged() {
        let table = GroundTypes::load(&GroundTypes::shipped_path()).expect("the shipped table");
        let text = table.to_file_text().expect("serialises");
        assert_eq!(GroundTypes::parse(&text).expect("parses"), table);
    }
}
