//! Belt support, per-element shear and ground reaction for one track side.
//!
//! [`read`] takes the pose, the belt's state, the terrain oracle and a snapshot of the solids near
//! it, and finds every patch a station bears on; [`SideReading::settle`] loads those patches
//! against the hull's point velocities and returns support then total tangent forces and a
//! longitudinal belt reaction. The caller applies the forces, advances the drivetrain, then
//! advects material phase.
//! All loads are N, distances m, velocities m/s; strain belongs to advected force cells and columns.
//!
//! Support uses the struck surface normal. Shear lies in its tangent plane and reads the
//! surface's constitutive facts. Membership and shear capacity use elastic load, so transient
//! support damping cannot erase stationary strain. Each material element advances once even
//! when its footprint crosses several surfaces; slip is load-weighted and compliance is shared.
//! A surface's strength comes with the distance a shoe slides past what the surface gives back.
//!
//! `SideInput::travel` is the droop profile: zero at unsprung ends, full at road wheels.
//! An empty profile is a rest-anchored calibration pad. Construction and simulation share
//! this implementation; the law, alternatives and measured bounds live in
//! `.agents/docs/design/track-model/architecture.md`, section 5a.

use avian3d::prelude::Friction;
use bevy::ecs::entity::Entity;
use bevy::math::{Affine3A, Mat3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::rubble::{RubbleBodies, Slab};
#[cfg(test)]
use super::world_contact::surface_under;
use super::world_contact::{PatchQuery, patches, sample};
#[cfg(test)]
use crate::track::oracle::ContactOracle;
#[cfg(test)]
use crate::track::oracle::DepthOracle;
#[cfg(test)]
use crate::track::oracle::TerrainContact;
use crate::track::oracle::TerrainOracle;

#[cfg(feature = "bitprobe")]
use crate::bitprobe::{ContactInputProbe, ElementOutputProbe};
use crate::track::route::{polyline_len, resample_loop};

/// The grip law's shared data, admitted before contact construction. Architecture section 5a owns
/// the law, ADR-0026 the damping's measurements.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct GripLaw {
    rigid_rolling_resistance: crate::provenance::Labelled<f32>,
    rolling_reference_kpa: crate::provenance::Labelled<f32>,
    strength_slide_m: StrengthSlide,
}

/// The slide (m) over which a shoe reaches 1 − 1/e of a surface's strength ([`Strength::at`]), by
/// what the sampled support bears on. Zero gives the whole strength at once. A loose piece reads
/// neither: the run's friction rows have no slide-to-strength term.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StrengthSlide {
    ground: crate::provenance::Labelled<f32>,
    solid: crate::provenance::Labelled<f32>,
}

fn grip_law() -> &'static GripLaw {
    static DATA: std::sync::LazyLock<GripLaw> = std::sync::LazyLock::new(|| {
        const PATH: &str = "assets/driving/grip.ron";
        let data: GripLaw = crate::provenance::from_shipped_str(
            PATH,
            include_str!("../../../assets/driving/grip.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
        for (row, slide) in [
            ("ground", &data.strength_slide_m.ground),
            ("solid", &data.strength_slide_m.solid),
        ] {
            assert!(
                slide.value.is_finite()
                    && slide.value >= 0.0
                    && matches!(
                        slide.label,
                        crate::provenance::Provenance::Measured(_)
                            | crate::provenance::Provenance::Derived(_)
                            | crate::provenance::Provenance::Unknown(_)
                            | crate::provenance::Provenance::StandIn(_)
                    ),
                "{PATH}: strength_slide_m.{row} must be finite, nonnegative and a fact, Unknown or StandIn; state the slide over which a shoe reaches the surface's strength"
            );
        }
        assert!(
            data.rigid_rolling_resistance.value.is_finite()
                && data.rigid_rolling_resistance.value >= 0.0
                && matches!(
                    data.rigid_rolling_resistance.label,
                    crate::provenance::Provenance::Measured(_)
                        | crate::provenance::Provenance::Derived(_)
                        | crate::provenance::Provenance::Unknown(_)
                ),
            "{PATH}: rigid_rolling_resistance must be finite, nonnegative and a fact or Unknown; state the undeforming-support motion resistance"
        );
        assert!(
            data.rolling_reference_kpa.value.is_finite()
                && data.rolling_reference_kpa.value > 0.0
                && matches!(
                    data.rolling_reference_kpa.label,
                    crate::provenance::Provenance::Unit(_)
                ),
            "{PATH}: rolling_reference_kpa must be finite, positive and Unit; declare the common pressure scale"
        );
        data
    });
    &DATA
}

/// What a surface gives a shoe that has slid on it since it was laid.
#[derive(Clone, Copy, Default)]
struct Strength {
    /// The share of the surface's whole strength.
    share: f32,
    /// How fast that share grows with the slide (1/m).
    per_m: f32,
}

impl Strength {
    /// After a slide of `slid` (m) on a surface whose strength comes over `over_m` (m): none when
    /// laid, `1 − exp(−slid/over_m)` after; the whole from the start where `over_m` is zero.
    fn at(slid: f32, over_m: f32) -> Self {
        if over_m == 0.0 {
            return Self {
                share: 1.0,
                per_m: 0.0,
            };
        }
        let share = -(-slid / over_m).exp_m1();
        Self {
            share,
            per_m: (1.0 - share) / over_m,
        }
    }
}

/// The slide the ground's strength is read against (m), for a test that derives a shortfall from
/// it.
#[cfg(test)]
pub(crate) fn strength_slide_m() -> f32 {
    grip_law().strength_slide_m.ground.value
}

/// Shared running-gear resistance on undeforming support; ground totals already include it.
pub(crate) fn rigid_rolling_resistance() -> f32 {
    grip_law().rigid_rolling_resistance.value
}

/// Common pressure scale for the ground rows, independent of vehicle construction.
pub(crate) fn rolling_reference_kpa() -> f32 {
    grip_law().rolling_reference_kpa.value
}

/// Pressure drag proxy: the hard-support share is pressure-independent; the ground's excess
/// scales with nominal construction pressure. Architecture section 5a owns its limitations.
pub(crate) fn ground_rolling_resistance(reference: f32, nominal_pressure_kpa: f32) -> f32 {
    let hard = rigid_rolling_resistance();
    hard + (reference - hard) * nominal_pressure_kpa / rolling_reference_kpa()
}

/// Hull contact-point speed (m/s, relative to support) below which rolling fades to zero.
/// Resolution: regularize the sign change of Coulomb drag in the explicit hull step.
/// DERIVED for uniform support: c*dt/M = rolling*g*dt/band, monotone below one and stable
/// below two. No rolling damper acts directly on belt inertia. At 32 Hz on mud at nominal
/// pressure 107 kPa, rolling is about .1715 and the ratio about .21 (DERIVED); this is no
/// certificate for arbitrary pressure or coupled modes. The fade admits a flat crawl at
/// band*min(engine pull, grip)/rolling_load. With locked belts on uniform support and brakes
/// able to hold them, slopes between atan(mu) and atan(mu + rolling) creep at
/// band*(tan(slope) - mu)/rolling instead of accelerating (DERIVED force balance).
pub const ROLLING_FADE_SPEED: f32 = 0.25;

/// One patch's signed rolling resistance (N), opposing hull travel relative to its support.
/// Coefficient times normal load fades over [`ROLLING_FADE_SPEED`] to zero at rest.
pub fn rolling_resistance(rolling_load: f32, speed: f32) -> f32 {
    rolling_load * (speed / ROLLING_FADE_SPEED).clamp(-1.0, 1.0)
}

/// Track friction and nominal load; the oracle supplies each contact's surface law.
/// Absent from [`ForceParams::grip`], the law runs support only.
#[derive(Clone, Copy, Debug)]
pub struct GripParams {
    /// The track's side of solid-recipient pairs ([`crate::spec::TrackSpec::friction`]).
    pub track: Friction,
    /// Weight over nominal two-track footprint, kPa, derived once from spawn construction.
    pub nominal_pressure_kpa: f32,
    /// Nominal weight on one side (N), half the vehicle's: the scale of the element membership
    /// bounds and the vehicle share of the transmission's shift-landing inertia.
    pub side_weight: f32,
    /// How much faster the footprint moves under a tangent force than the centre of mass alone
    /// does: κ = 1 + m·h²/I, h the centre of mass's rest height over the footprint, I the softer
    /// of the hull's pitch and roll moments. Dimensionless, at least 1; DERIVED at spawn.
    pub hull_coupling: f32,
}

impl GripParams {
    /// Solid-recipient track friction, nominal pressure, half-weight and the hull's coupling at
    /// a footprint `com_height_m` below the centre of mass, from spawn data.
    pub(crate) fn of(
        spec: &crate::spec::TankSpec,
        nominal_pressure_kpa: f32,
        com_height_m: f32,
    ) -> Self {
        assert!(
            nominal_pressure_kpa.is_finite() && nominal_pressure_kpa > 0.0,
            "admitted spawn construction supplies positive finite nominal ground pressure"
        );
        grip_law();
        let inertia = spec.hull_angular_inertia().principal;
        // Hull-local x is lateral and z longitudinal: pitch turns about x, roll about z.
        let hull_coupling =
            1.0 + spec.mass * com_height_m * com_height_m / inertia.x.min(inertia.z);
        assert!(
            hull_coupling.is_finite(),
            "admitted spawn construction yields a finite hull coupling (centre of mass {com_height_m} m over the footprint)"
        );
        Self {
            track: spec.track.friction(),
            nominal_pressure_kpa,
            side_weight: spec.mass * crate::track::derive::G / 2.0,
            hull_coupling,
        }
    }

    /// [`Self::step_shear_on`] support that does not yield: the field, static or kinematic bodies.
    pub(crate) fn step_shear_per_grip_m(&self, dt: f32) -> f32 {
        self.step_shear_on(dt, 0.0)
    }

    /// The shortest elastic length (m) per unit grip coefficient that one explicit tick of `dt`
    /// resolves for a patch on support of tangent mobility `recipient_mobility` (m/s per N·s,
    /// [`super::rubble::RubbleBodies::mobility_at`]); its elastic length is at least μ times this.
    ///
    /// Resolution. The tick reads slip at its start, sets force from this tick's strain, and
    /// Avian integrates after. A patch's force moves the footprint at κ/m per N·s (m the hull's
    /// mass, twice the side weight over g) and the recipient's surface at its mobility w the other
    /// way, so the slip it reads answers to the coupling κc = κ + m·w. With x = √(μ·g/K)·dt,
    /// a = κc·x² and b = 2ζ·κc·x (stiffness and damping both act through the coupling), the grip
    /// mode steps by λ² − (2 − a − b)·λ + (1 − b) = 0. It is stable while a + 2b < 4 and has no
    /// root with negative real part, so no sustained alternation at half the tick rate, while
    /// b ≤ 1 and a + b ≤ 2; this takes the largest x the second pair allows. A kick can still
    /// overshoot once: at b = 1 the first tick leaves −a of it, then the root 1 − a decays it.
    /// Patches on different supports compose, weighted by their share of the hull's weight, the
    /// footprint's load read as that weight; the margin to the stable bound absorbs the yaw term
    /// a footprint loaded at one end adds to κ (architecture section 5a).
    ///
    /// The floor follows the tick as dt²; the grip, the load and the ground's own elastic length
    /// do not. The floor per unit grip is logged at load. What it does at the owner's step is
    /// MEASURED in `.agents/scratch/belt-32hz-measure-2026-12-01.md`.
    pub(crate) fn step_shear_on(&self, dt: f32, recipient_mobility: f32) -> f32 {
        let hull_mass = 2.0 * self.side_weight / crate::track::derive::G;
        let kappa = self.hull_coupling + hull_mass * recipient_mobility;
        let zeta = GRIP_ELEMENT_DAMPING_RATIO;
        let x = (1.0 / (2.0 * zeta * kappa)).min(-zeta + (zeta * zeta + 2.0 / kappa).sqrt());
        crate::track::derive::G * (dt / x).powi(2)
    }

    /// The coefficient the belt slides at on a surface carrying `surface`: the one pair rule
    /// (`substances::PAIR_RULE`), combined as avian's narrow phase combines a pair.
    pub fn pair(&self, surface: Friction) -> f32 {
        self.track.combine(surface).dynamic_coefficient
    }
}

/// Resolution: LuGre bristle damping at half critical damping, sized from each patch's
/// initial stiffness and supported mass. ADR-0026 records the coupled stability experiment;
/// this ratio is solver damping, never a material loss factor.
pub(crate) const GRIP_ELEMENT_DAMPING_RATIO: f32 = 0.5;

/// Resolution: element membership bounds, as fractions of the side's nominal weight: a pad ENTERS the
/// grip population above the high bound and STAYS down to the low bound (hysteresis).
/// Membership reads the ELASTIC load only, never the damped load's sign — the damped load
/// carries the support damper's separation transients, and keying reset to it erases a
/// parked tank's strain on one noisy tick.
/// The bounds are tiny against a real bearing column (~0.1% / 0.025% of side weight vs the
/// several percent a grounded column carries) — they exclude numeric dust, not load.
///
/// LOW-LOAD POLICY: strain INTEGRATES only while the element is a
/// member — accumulation shares exactly the membership hysteresis, one regime, one set of
/// bounds. A barely-touching pad never clears the enter bound, so it accumulates nothing
/// and later real load finds no stored-up strain to fire as a sudden force; a member that
/// fades into the leave..enter band holds (not grows) its strain. Force always scales by
/// the CURRENT elastic load, so engagement fades continuously in every branch.
const GRIP_ELEMENT_ENTER_FRACTION: f32 = 1e-3;
const GRIP_ELEMENT_LEAVE_FRACTION: f32 = 2.5e-4;

/// Resolution: contact-loss dwell (seconds, quantized at the simulation edge): a pad whose elastic load falls below the leave
/// bound keeps its stored shear this long before departure is definitive and it forgets —
/// its shear was relieved by ground it no longer touches. 125 ms rides out washboard
/// corner-contact flicker and separation ticks; it is far shorter than a force cell's
/// return to the contact patch under drive (one belt loop), and a parked belt never
/// advects, so stale world-space strain is never re-presented to different ground. Chosen
/// over a geometric departure test: one u8 per element, deterministic, and departure
/// geometry is already implied by the load evidence the dwell counts down on.
pub(crate) const GRIP_ELEMENT_LOSS_DWELL_TICKS: u8 = {
    let ticks = crate::sim_tick::ticks(std::time::Duration::from_millis(125));
    assert!(
        ticks <= u8::MAX as u32,
        "grip contact-loss duration must fit its per-element counter; widen the counter for this SIM_STEP"
    );
    ticks as u8
};

/// The canonical belt-phase decomposition: travel → (integer wrap count, residual station
/// offset in `[0, pitch)`). ONE function feeds BOTH the resample offset and material
/// identity — computing them separately (f32 residual here, f64 floor there) let rounding
/// disagree for one tick at exact pitch multiples, mis-keying element state by a whole link.
/// The residual comes from the exact f64 remainder; the wrap
/// count is derived FROM that residual (never from an independently rounded division), and
/// the carry branch absorbs the one remaining seam: the f32 cast of a residual just under
/// `pitch` can round up to exactly `pitch`, which `resample`'s internal `rem_euclid` would
/// silently treat as offset 0 — the wrap count must advance with it.
///
/// CONTRACT: pitch is finite and positive, phase is finite, and the whole-pitch quotient fits
/// the signed force-cell address. These are checked in every build before integer conversion.
pub fn phase_decompose(phase: f64, pitch: f32) -> (i64, f32) {
    assert!(
        pitch.is_finite() && pitch > 0.0 && phase.is_finite(),
        "phase decomposition requires finite travel and finite positive pitch"
    );
    let p = f64::from(pitch);
    let r = phase.rem_euclid(p);
    let whole = ((phase - r) / p).round();
    assert!(
        whole >= i64::MIN as f64 && whole < -(i64::MIN as f64),
        "the force-cell wrap count must fit its signed address before conversion"
    );
    let mut wraps = whole as i64;
    let mut offset = r as f32;
    if offset >= pitch {
        wraps = wraps
            .checked_add(1)
            .expect("the rounded station offset must keep a representable force-cell address");
        offset = 0.0;
    }
    (wraps, offset)
}

/// The advected force cell at a station after whole force-pitch travel. Wide subtraction keeps
/// the admitted wrap range addressable; the remainder is a bijection over the force-cell loop.
pub(crate) fn material_link(station: usize, wraps: i64, count: usize) -> usize {
    assert!(
        count > 0,
        "a force-cell address belongs to a nonempty admitted loop"
    );
    (station as i128 - i128::from(wraps)).rem_euclid(count as i128) as usize
}

/// Resolution: a terrain probe's base reach behind its rest face (m), shared by the sim's support
/// probes, their envelope calibration and their rubble candidate bound, and the view's conform and
/// wheel-lift probes. A face pressed deeper than this plus its travel starts its ray buried and
/// reads no contact, so the reach sits well past any press the support law carries; a longer ray
/// costs its length, never another ray.
pub const PROBE_REACH: f32 = 0.5;

/// The force model's parameters: vehicle data (spec-authored) + the per-metre support law.
/// Nothing here is solver-quality policy — quality lives in the station/column geometry the
/// caller selects (force resolution sets station density).
#[derive(Clone)]
pub struct ForceParams {
    /// Pin line → outer contact face (m), along the belt's outward normal. The measured
    /// `pin_to_outer` — never `thickness / 2`: the pin does not run mid-plate.
    pub face_offset: f32,
    /// Outer face at rest → the contact envelope (m): the suspension's free travel. The
    /// support spring's zero-force datum sits this far PAST the outer face — the drooped
    /// ("green") envelope, maximum suspension reach — so ground intruding into the
    /// envelope→rest band is what carries the hull, and the authored rest pose is the
    /// flat-ground equilibrium when the stiffness is calibrated to it. The LAW reads the
    /// per-position [`SideInput::travel`] profile (whose road-wheel peak is this value);
    /// this scalar is the calibrated vehicle datum it derives from, kept here as telemetry
    /// (the bitprobe startup digest echoes it).
    pub free_travel: f32,
    /// Support spring (N/m per metre of contacting belt) and damping (N·s/m per metre).
    pub support_stiffness_per_m: f32,
    pub support_damping_per_m: f32,
    /// Soft-engagement ramp depth (m): full support only past this penetration.
    pub engage_depth: f32,
    /// BASE terrain probe reach (m): how far behind the REST face every probe ray starts.
    /// The law extends each probe's reach by its own local free travel, so callers pass the
    /// plain base (no `+ free_travel`) — the ray origin must sit at `face − base` for every
    /// station or zero-travel return-run origins start too deep (buried-origin saturation).
    /// Every rig passes [`PROBE_REACH`].
    pub probe_reach: f32,

    /// The traction law's inputs. Ground grip or a solid-recipient material pair sets the
    /// element's isotropic capacity; turning resistance
    /// emerges from footprint geometry, not from an authored lateral share. `None` runs support
    /// only, with no traction or belt hold: the envelope calibration measures penetration area
    /// without traction in the loop.
    pub grip: Option<GripParams>,
}

/// Shear state per advected force station × lateral column (flat index
/// `station * lateral_points + column`): the displacement the surface under a shoe gives back, and
/// how far the shoe has slid there, which sets how much of the surface's strength it has reached.
/// Force reads the displacement over the element's elastic length, capped at the strength reached;
/// what passes that length is slide. Architecture section 5a owns the constitutive decision.
/// Material identity advects with belt phase. Elastic-load hysteresis and contact-loss dwell
/// preserve a parked pad's state through support flicker; definitive departure forgets it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GripElements {
    /// Recoverable displacement, world-space m.
    pub strain: Vec<Vec3>,
    /// Distance slid since the shoe was laid (m), at least zero and never falling while it is
    /// down. Displacement the surface gives back is no slide.
    pub slid: Vec<f32>,
    /// Ticks of contact-loss grace left per element before its shear state is forgotten. The
    /// slabs are parallel so that this byte adds no padding to each element.
    pub dwell: Vec<u8>,
}

/// Resolution of the force field, independent of the drawn chain: stations around the loop and
/// sample points across each shoe.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ContactResolution {
    pub stations: usize,
    pub lateral_points: usize,
}

/// Resolution: 48 stations × 3 lateral points. A feature shorter than perimeter/48 is unresolved;
/// MEASURED on the track scorecard, turning at 48 stations is within 0.2 % of 97, and drifts 1 %
/// at 24 and 2 % at 16. The three points are Simpson's nodes (both shoe edges and the centre):
/// they integrate lateral pressure exactly through a cubic profile. Solid detection uses the
/// shoe's full bounds.
pub(crate) const CONTACT_RESOLUTION: ContactResolution = ContactResolution {
    stations: 48,
    lateral_points: 3,
};
const _: () = assert!(
    CONTACT_RESOLUTION.stations >= 3,
    "the force stations must enclose the loop"
);

/// A shoe's lateral sample points as (offset, weight), and the bounds solid detection covers.
#[derive(Clone, Copy)]
pub struct LateralColumns {
    bounds: (f32, f32),
    samples: [(f32, f32); CONTACT_RESOLUTION.lateral_points],
}

impl From<[(f32, f32); 3]> for LateralColumns {
    fn from(shoe: [(f32, f32); 3]) -> Self {
        Self {
            bounds: (shoe[0].0.min(shoe[2].0), shoe[0].0.max(shoe[2].0)),
            samples: shoe,
        }
    }
}

impl LateralColumns {
    pub fn samples(&self) -> &[(f32, f32)] {
        &self.samples
    }

    pub fn bounds(&self) -> (f32, f32) {
        self.bounds
    }
}

impl GripElements {
    /// The slabs pre-sized for force stations × lateral points, every shoe just laid: unstrained,
    /// nothing slid. The ONLY legal construction for a caller entering the element regime.
    /// [`SideReading::settle`] refuses wrong-length slabs in every build; resizing would erase the
    /// state the contact law carries from tick to tick.
    pub fn for_stations(count: usize, lateral_points: usize) -> Self {
        let n = count * lateral_points;
        Self {
            strain: vec![Vec3::ZERO; n],
            slid: vec![0.0; n],
            dwell: vec![0; n],
        }
    }
}

/// One side's dynamic state; the caller owns it (`TrackDrive`).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct SideState {
    /// Belt surface speed (m/s).
    pub speed: f32,
    /// Belt travel (m) — advects the force stations; also the view's scroll phase. `f64`: it
    /// grows unbounded and an f32 loses sub-pitch precision within a long match's driving
    /// distance.
    pub phase: f64,
    /// The side's summed element grip force (N): `x` longitudinal, `y` lateral. Derived
    /// telemetry over the element field (the authoritative state is the caller-owned
    /// [`GripElements`]); ignored on input, overwritten every tick.
    pub grip: Vec2,
}

/// A piecewise-linear free-travel profile over the side-plane longitudinal axis (z): `knots`
/// sorted ascending by z, value clamped to the end knots outside the span. Callers put
/// 0-travel knots at the UNSPRUNG sprocket/idler centres and full-droop knots at the road
/// wheels, so the envelope reaches only where the suspension physically can — the approach
/// runs taper linearly, the wrap arcs beyond the end knots stay unsprung. Top-run stations
/// probe skyward and never see ground, so their lookup value is harmless.
#[derive(Clone, Copy)]
pub struct TravelField<'a> {
    pub knots: &'a [(f32, f32)],
}

impl TravelField<'_> {
    /// The profile value at longitudinal position `z` (piecewise linear, end-clamped).
    pub fn at(&self, z: f32) -> f32 {
        let Some(&(z0, t0)) = self.knots.first() else {
            return 0.0;
        };
        if z <= z0 {
            return t0;
        }
        let mut prev = (z0, t0);
        for &(zk, tk) in &self.knots[1..] {
            if z <= zk {
                let w = zk - prev.0;
                if w <= 0.0 {
                    return tk;
                }
                return prev.1 + (tk - prev.1) * ((z - prev.0) / w);
            }
            prev = (zk, tk);
        }
        prev.1
    }
}

/// One side's per-tick input.
pub struct SideInput<'a> {
    /// The CLOSED pin-line loop polyline (last point == first), side plane (z, y). Rest
    /// geometry — road-wheel articulation is view-only and carries no force.
    pub loop_pts: &'a [Vec2],
    /// Force-station count, independent of the drawn chain.
    pub count: usize,
    /// Signed track-centreline x (hull-local).
    pub plane_x: f32,
    /// Physical shoe bounds and normalized quadrature weights, in inboard-to-outboard order.
    pub columns: LateralColumns,
    /// Per-position free travel (the contact envelope's local reach), REQUIRED: production
    /// callers pass the rig's measured knot profile (`envelope::wheel_travel_knots`); test
    /// fixtures pass uniform knots (empty knots = a rest-anchored zero-droop pad).
    pub travel: TravelField<'a>,
}

impl SideInput<'_> {
    /// The arc between consecutive force stations: a link is a chord between two, so a patch's
    /// contacting length is never longer.
    pub(crate) fn station_pitch(&self) -> f32 {
        polyline_len(self.loop_pts) / self.count as f32
    }

    /// Every link between two force stations at belt `phase` (m), in station order, with the
    /// contact envelope over it, and the whole stations the belt has passed. Both come from one
    /// [`phase_decompose`], so a link and the force cell it carries never disagree. Where the
    /// envelope stands is decided here alone: the law probes from it, the run face is cut from it
    /// and the sandbox draws it.
    pub(crate) fn links(&self, phase: f64) -> (i64, impl Iterator<Item = StationLink>) {
        assert!(
            self.count >= 3,
            "admitted running gear has enough force stations to enclose a belt"
        );
        let pitch = self.station_pitch();
        let (wraps, offset) = phase_decompose(phase, pitch);
        let stations = resample_loop(self.loop_pts, pitch, offset, self.count);
        let links = (0..self.count).filter_map(move |station| {
            let pins = [stations[station], stations[(station + 1) % self.count]];
            let [a, b] = pins;
            let len = (b - a).length();
            // Resolution: coincident resampled pins have no footprint or contact frame.
            if len < 1e-4 {
                return None;
            }
            let along = (b - a) / len;
            // Ground-facing links only: the suspension band exists under the belly, never over the
            // return run.
            let travel = if LinkRise::outward(along).y < 0.0 {
                [a.x, (a.x + b.x) / 2.0, b.x].map(|z| self.travel.at(z))
            } else {
                [0.0; 3]
            };
            Some(StationLink {
                station,
                pins,
                along,
                len,
                travel,
            })
        });
        (wraps, links)
    }
}

/// A link between two force stations, in the side plane `(z, y)`.
#[derive(Clone, Copy)]
pub(crate) struct StationLink {
    /// The station of its first pin.
    pub(crate) station: usize,
    pub(crate) pins: [Vec2; 2],
    /// Unit, from its first pin to its second.
    pub(crate) along: Vec2,
    pub(crate) len: f32,
    /// How far past its outer face the contact envelope stands at its first pin, its middle and
    /// its second pin (m): it varies along the approach runs.
    pub(crate) travel: [f32; 3],
}

impl StationLink {
    /// Its outward unit normal.
    pub(crate) fn out(&self) -> Vec2 {
        LinkRise::outward(self.along)
    }

    /// Whether it has a spring band. A hull-fixed face has none; its outer-face collider carries
    /// contact.
    pub(crate) fn sprung(&self) -> bool {
        self.travel.iter().any(|&travel| travel != 0.0)
    }

    /// The contact envelope over its first pin, its middle and its second pin, for an outer face
    /// `face_offset` from the pin line.
    pub(crate) fn envelope(&self, face_offset: f32) -> [Vec2; 3] {
        let [a, b] = self.pins;
        let at = [a, (a + b) / 2.0, b];
        std::array::from_fn(|k| at[k] + self.out() * (face_offset + self.travel[k]))
    }
}

/// One force application, in emission order. The caller applies these verbatim — order is
/// part of bit-reproducibility (float accumulation).
pub struct ForceApp {
    pub force: Vec3,
    pub point: Vec3,
    /// The collider the contact presses on, `None` for the terrain field. What the collider's
    /// body takes back is its whole opposite (`track::contact::rubble::reactions`).
    pub collider: Option<Entity>,
}

/// One contact's telemetry (viz / traces). `load` is the ACTUAL damped load applied this
/// tick — `load_elastic` is the spring-only component (static-sink analysis, and the one
/// the element law's friction budget and membership key on).
pub struct BeltContact {
    pub point: Vec3,
    pub load: f32,
    pub load_elastic: f32,
    /// Longitudinal slip (belt speed − ground-point speed, m/s).
    pub slip: f32,
    /// Lateral scrub speed at the contact (m/s).
    pub slip_lat: f32,
    /// Scalar friction components along the contact's longitudinal / lateral axes (N).
    pub f_long: f32,
    pub f_lat: f32,
    pub normal: Vec3,
    pub traction: Vec3,
    /// Ground motion resistance on the hull, separate from grip and belt reaction (N).
    pub rolling_force: Vec3,
    /// The belt surface's world velocity at the contact (m/s): the hull's velocity there less
    /// the pre-tick belt speed along the drive direction (the hull's velocity alone where the
    /// contact has no tangent plane).
    pub belt_velocity: Vec3,
    /// The collider under the contact, `None` for the terrain field.
    pub collider: Option<Entity>,
    /// Capacity/load coefficient: direct terrain grip or the solid-recipient material pair
    /// ([`GripParams::pair`]). Zero on a support-only rig, which grips nothing.
    pub mu: f32,
}

impl BeltContact {
    /// Total tangent force delivered to the hull and passed to the support's reaction law.
    pub fn tangential_force(&self) -> Vec3 {
        self.traction + self.rolling_force
    }

    /// Fixture: a contact pressing `load` (N) along `normal` at `point` on `collider` (`None` for
    /// the terrain field), the belt at rest, with no traction and no grip.
    #[cfg(test)]
    pub(crate) fn pressing(point: Vec3, normal: Vec3, collider: Option<Entity>, load: f32) -> Self {
        Self {
            point,
            load,
            load_elastic: load,
            slip: 0.0,
            slip_lat: 0.0,
            f_long: 0.0,
            f_lat: 0.0,
            normal,
            traction: Vec3::ZERO,
            rolling_force: Vec3::ZERO,
            belt_velocity: Vec3::ZERO,
            collider,
            mu: 0.0,
        }
    }
}

/// One side's belt reaction, linearized over the tick (the game's driving model): it rises
/// `belt` per m/s of belt speed and falls by `linear·Δv + angular·Δω` when the hull's velocity
/// field changes by `Δv` at the hull's origin and `Δω` in angular velocity. Both come from the
/// same per-patch gradient, so a belt that keeps pace with its hull meets an unchanged reaction.
#[derive(Clone, Copy, Default, Debug)]
pub struct ReactionSlope {
    /// N s/m.
    pub belt: f32,
    /// N s/m: the gradient against the hull's velocity, each patch's in its contact plane.
    pub linear: Vec3,
    /// N s: its moment about the hull's origin.
    pub angular: Vec3,
}

impl ReactionSlope {
    /// The reaction's fall (N) when the hull's velocity field changes by `(Δv, Δω)`.
    pub fn under(&self, (linear, angular): (Vec3, Vec3)) -> f32 {
        self.linear.dot(linear) + self.angular.dot(angular)
    }
}

/// One link's rest outer face, hull-local `(z, y)` in metres, and how far the matter its support
/// samples under each shoe edge stands inside that face, inboard then outboard (m along the link's
/// outward normal, at least zero): an intrusion, the band the belt there has risen out of, not the
/// shoe's displacement. An edge's matter is its column's: the field at its edge probes and the
/// solids over its strip, deepest along the link, which is rigid.
///
/// `sprung`: the link has a spring band, where the support law carries it; a hull-fixed face has
/// none. `lift` is how far the belt there stands inside its droop face (m), which
/// [`SideReading::set_aside`] sets: the deepest patch the link keeps, read from the droop envelope
/// as the support law is, so the spring's compression; zero before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinkRise {
    pub(crate) face: [Vec2; 2],
    pub(crate) rise: [f32; 2],
    pub(crate) sprung: bool,
    pub(crate) lift: f32,
}

impl LinkRise {
    /// The outward unit normal, in the side plane `(z, y)`, of a link running along unit `along`.
    pub(crate) fn outward(along: Vec2) -> Vec2 {
        Vec2::new(along.y, -along.x)
    }

    /// The link's outward unit normal, hull-local.
    pub(crate) fn out(&self) -> Vec3 {
        let [a, b] = self.face;
        let out = Self::outward((b - a).normalize());
        Vec3::new(0.0, out.y, out.x)
    }

    /// The place in `links` of the link whose rest face is nearest hull-frame side-plane point
    /// `p`, `None` for no links: the station a point on the run belongs to.
    pub(crate) fn nearest(links: &[Self], p: Vec2) -> Option<usize> {
        let distance = |link: &Self| {
            let [a, b] = link.face;
            let run = b - a;
            (a + run * ((p - a).dot(run) / run.length_squared()).clamp(0.0, 1.0))
                .distance_squared(p)
        };
        (links.iter().enumerate())
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map(|(at, _)| at)
    }
}

/// What one side's tick produced.
#[derive(Default)]
pub struct SideReport {
    pub state: SideState,
    pub apps: Vec<ForceApp>,
    pub contacts: Vec<BeltContact>,
    /// Longitudinal grip reaction summed into belt dynamics (N): sum of f_long.
    pub belt_reaction: f32,
    /// How `belt_reaction` moves within the tick, for the belt's implicit solve.
    pub reaction_slope: ReactionSlope,
    /// The gripping patches' grip budget, Σ μ·N_elastic (N): the most traction they can carry
    /// along the belt, which they reach by sliding along it.
    pub grip_budget: f32,
    /// Some gripping patch carried less than the strength it has reached: it holds, with grip to
    /// spare. A side whose every gripping patch slides holds nothing more where it stands.
    pub grip_reserve: bool,
    /// The rolling resistance its contacts apply to a hull travelling forward past the fade
    /// (N, world): each contact's [`BeltContact::rolling_force`] unfaded, `-long_dir r N`.
    pub rolling_budget: Vec3,
    /// Material-station depth probes; surface quadrature casts are not recorded.
    #[cfg(feature = "bitprobe")]
    pub(crate) bitprobe_contacts: Vec<ContactInputProbe>,
    /// Per-station/column post-update load, slip, force and shear state. Measurement builds only.
    #[cfg(feature = "bitprobe")]
    pub(crate) bitprobe_elements: Vec<ElementOutputProbe>,
}

/// Integrate `max(0, pen(x))` over one linear piece of a pressure profile: `pen` runs
/// `p0 → p1` across `[x0, x1]`. Returns `(∫pen dx, ∫x·pen dx, contacting length)`, clipping
/// the sub-range where the profile is negative (that part of the plate is clear of the
/// ground). Closed form, so the plate's resultant force and centroid are smooth functions of
/// pose — no sampling noise.
pub fn clipped_linear_piece(x0: f32, x1: f32, p0: f32, p1: f32) -> (f32, f32, f32) {
    let w = x1 - x0;
    if w <= 0.0 || (p0 <= 0.0 && p1 <= 0.0) {
        return (0.0, 0.0, 0.0);
    }
    if p0 >= 0.0 && p1 >= 0.0 {
        // Trapezoid: A = w·(p0+p1)/2; M = ∫x·pen dx with pen linear in x.
        let area = w * (p0 + p1) / 2.0;
        let moment = w * (p0 * (2.0 * x0 + x1) + p1 * (x0 + 2.0 * x1)) / 6.0;
        return (area, moment, w);
    }
    // One end negative: clip at the zero crossing and integrate the positive triangle.
    let xc = x0 + w * (p0 / (p0 - p1));
    if p0 > 0.0 {
        clipped_linear_piece(x0, xc, p0, 0.0)
    } else {
        clipped_linear_piece(xc, x1, 0.0, p1)
    }
}

/// Read one side at the presented `affine` and the belt phase of `state`: every patch an advected
/// station bears on (probing `oracle` and the solids in `pieces`), and each link's rise. Nothing
/// here reads the hull's motion; [`SideReading::settle`] loads what it found.
pub fn read<O: TerrainOracle>(
    input: &SideInput,
    state: SideState,
    affine: Affine3A,
    params: &ForceParams,
    oracle: &O,
    pieces: &RubbleBodies,
) -> SideReading {
    let mut reading = SideReading {
        state,
        params: params.clone(),
        affine,
        element_len: input.count * input.columns.samples().len(),
        #[cfg(feature = "bitprobe")]
        lateral_points: input.columns.samples().len(),
        bearings: Vec::new(),
        rise: Vec::new(),
        #[cfg(feature = "bitprobe")]
        bitprobe_contacts: Vec::new(),
        #[cfg(feature = "bitprobe")]
        bitprobe_elements: Vec::new(),
    };
    collect_bearings(input, params, oracle, pieces, &mut reading);
    reading
}

/// One side as [`read`] found it at one pose and belt phase: the patches its stations bear on and
/// each link's rise. Settled once.
pub struct SideReading {
    /// The belt's state the read was taken at; `settle` keys slip on its speed.
    state: SideState,
    params: ForceParams,
    affine: Affine3A,
    /// The grip slabs' length: stations × lateral points.
    element_len: usize,
    #[cfg(feature = "bitprobe")]
    lateral_points: usize,
    /// In station, column and patch order.
    bearings: Vec<Bearing>,
    /// Every link with a footprint, in station order: a hull-fixed face rises zero.
    rise: Vec<LinkRise>,
    #[cfg(feature = "bitprobe")]
    bitprobe_contacts: Vec<ContactInputProbe>,
    #[cfg(feature = "bitprobe")]
    bitprobe_elements: Vec<ElementOutputProbe>,
}

/// One patch a station column bears on, as [`read`] found it.
struct Bearing {
    /// Its link's place in [`SideReading::rise`], and its deepest depth from the droop envelope (m).
    link: usize,
    depth: f32,
    point: Vec3,
    normal: Vec3,
    /// The surface's own world velocity at `point` (m/s).
    surface_velocity: Vec3,
    /// The surface carrying this patch, `None` for the terrain field.
    collider: Option<Entity>,
    /// The column's share of the per-metre coefficients, and the engagement ramp on the patch's
    /// deepest depth.
    weight: f32,
    engage: f32,
    /// The profile's penetration area (m²) and contacting length (m).
    area: f32,
    length: f32,
    /// The link's unit direction in the side plane `(z, y)`.
    tan2: Vec2,
    /// Flat material-element index (`station * lateral_points + column`).
    element: usize,
    mu: f32,
    elastic_length_m: f32,
    mobility: f32,
    rolling: f32,
    #[cfg(feature = "bitprobe")]
    probe_index: usize,
}

impl Bearing {
    /// Its support load (N) against the hull's velocity `hull` at its point (m/s, world).
    fn load(&self, params: &ForceParams, hull: Vec3) -> f32 {
        let closing = -self.normal.dot(hull - self.surface_velocity);
        support_load(
            params,
            (self.weight, self.engage),
            (self.area, self.length),
            closing,
        )
    }
}

/// A patch on a loose body ([`SideReading::set_aside`]): the body, its place in plan (the hull
/// frame's `(x, z)`, m), the support law's load on it (N), and where that load presses the hull: at
/// `point` (world, m) along the unit `normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LoosePatch {
    pub(crate) body: Entity,
    pub(crate) place: Vec2,
    pub(crate) load: f32,
    pub(crate) point: Vec3,
    pub(crate) normal: Vec3,
}

impl SideReading {
    /// Each link's rise as read ([`LinkRise`]).
    pub(crate) fn rise(&self) -> &[LinkRise] {
        &self.rise
    }

    /// The collider under each patch, in bearing order; the terrain field's patches have none.
    pub(crate) fn colliders(&self) -> impl Iterator<Item = Entity> + '_ {
        self.bearings.iter().filter_map(|bearing| bearing.collider)
    }

    /// Set aside every patch whose collider `loose` names a body for: [`Self::settle`] loads what
    /// is kept, and the belt's face answers the rest (`super::run_face`). Returns them as the law
    /// loads them against the hull's velocity field `vel_at`, in bearing order. Each link's lift is
    /// the deepest patch it keeps.
    pub(crate) fn set_aside(
        &mut self,
        loose: impl Fn(Entity) -> Option<Entity>,
        vel_at: impl Fn(Vec3) -> Vec3,
    ) -> Vec<LoosePatch> {
        let Self {
            params,
            affine,
            bearings,
            rise,
            ..
        } = self;
        let to_hull = affine.inverse();
        let mut aside = Vec::new();
        bearings.retain(|bearing| {
            let Some(body) = bearing.collider.and_then(&loose) else {
                let lift = &mut rise[bearing.link].lift;
                *lift = lift.max(bearing.depth);
                return true;
            };
            let place = to_hull.transform_point3(bearing.point);
            aside.push(LoosePatch {
                body,
                place: Vec2::new(place.x, place.z),
                load: bearing.load(params, vel_at(bearing.point)),
                point: bearing.point,
                normal: bearing.normal,
            });
            false
        });
        aside
    }

    /// Load the reading against the hull's velocity field `vel_at` over a tick of `dt`: support +
    /// traction forces at the patches, contacts, grip-state update, and the summed longitudinal
    /// ground reaction. Force application does not feed back into `vel_at` within a tick
    /// (velocities integrate later), so settling everything first and applying afterwards is
    /// exact. `elements`: the side's per-element shear state ([`GripElements`]).
    ///
    /// Returns the report with `state.speed`/`state.phase` still the read's. The caller commits
    /// transmission and belt state after both sides report.
    pub fn settle(
        self,
        dt: f32,
        vel_at: impl Fn(Vec3) -> Vec3,
        elements: &mut GripElements,
    ) -> SideReport {
        let SideReading {
            state,
            params,
            affine,
            element_len,
            #[cfg(feature = "bitprobe")]
            lateral_points,
            bearings,
            rise: _,
            #[cfg(feature = "bitprobe")]
            bitprobe_contacts,
            #[cfg(feature = "bitprobe")]
            bitprobe_elements,
        } = self;
        let sizes = [
            elements.strain.len(),
            elements.slid.len(),
            elements.dwell.len(),
        ];
        assert!(
            sizes == [element_len; 3],
            "GripElements slabs must be pre-sized to count*columns = {element_len} at construction \
             (strain, slid, dwell {sizes:?}) — runtime resizing erases the shoes' shear state"
        );
        let elements_mode = params.grip.is_some();
        let mut report = SideReport {
            state,
            #[cfg(feature = "bitprobe")]
            bitprobe_contacts,
            #[cfg(feature = "bitprobe")]
            bitprobe_elements,
            ..Default::default()
        };
        let (cols, held) = load_bearings(
            &bearings,
            &params,
            affine,
            vel_at,
            state.speed,
            elements_mode,
            &mut report,
        );
        let grips = match &params.grip {
            Some(grip) => update_grip_elements(&cols, &held, elements, grip, dt, element_len),
            None => Vec::new(),
        };
        #[cfg(feature = "bitprobe")]
        for output in &mut report.bitprobe_elements {
            let element = output.material as usize * lateral_points + output.column as usize;
            output.strain = elements.strain[element];
            output.slid = elements.slid[element];
            output.dwell = u32::from(elements.dwell[element]);
        }
        let (elem_sum, belt_reaction) = emit_contact_forces(
            &mut report,
            &cols,
            &grips,
            elements_mode,
            affine.translation.into(),
        );

        // The grip slot carries the summed element force (long, lat), telemetry only: the
        // element state is the caller's. Only grip reacts on the belt; rolling acts on the hull.
        report.state.grip = elem_sum;
        report.belt_reaction = belt_reaction;
        report
    }
}

/// One patch as loaded: its [`Bearing`] and what support resolved on it, before any force is
/// emitted. [`SideReading::settle`]'s loading produces it; the element regime and the emission
/// consume it.
struct ColumnContact<'a> {
    bearing: &'a Bearing,
    load: f32,
    load_elastic: f32,
    long_dir: Vec3,
    lat_dir: Vec3,
    has_plane: bool,
    slip_long: f32,
    slip_lat: f32,
    /// [`BeltContact::belt_velocity`].
    belt_velocity: Vec3,
    travel_speed: f32,
}

/// Integrate the two-piece clipped-linear pressure profile `pen` (at `0`, `len/2`, `len`) over
/// one segment. Returns `(∫pen, contacting length, centroid position along the segment)`, or
/// `None` when the profile carries no positive area (the plate is clear of the ground).
pub(super) fn profile_resultant(len: f32, pen: [f32; 3]) -> Option<(f32, f32, f32)> {
    let (a1, m1, l1) = clipped_linear_piece(0.0, len / 2.0, pen[0], pen[1]);
    let (a2, m2, l2) = clipped_linear_piece(len / 2.0, len, pen[1], pen[2]);
    let (area, moment, contact_len) = (a1 + a2, m1 + m2, l1 + l2);
    if area <= 0.0 {
        return None;
    }
    Some((area, contact_len, moment / area))
}

/// The contact's tangent frame and the slip it sees: the belt's drive direction projected into
/// the contact plane, the lateral axis completing it, and the longitudinal/lateral slip speeds
/// between belt surface and ground point. A segment whose drive direction is (nearly) parallel
/// to the contact normal has no usable plane — the flag says so and every component is zero, so
/// the caller emits support only.
fn contact_frame(
    affine: Affine3A,
    tan2: Vec2,
    normal: Vec3,
    vel: Vec3,
    belt_speed: f32,
) -> (Vec3, Vec3, bool, f32, f32) {
    let drive = -affine.transform_vector3(Vec3::new(0.0, tan2.y, tan2.x));
    let long_plane = drive - drive.dot(normal) * normal;
    let has_plane = long_plane.length() > 1e-4;
    if !has_plane {
        return (Vec3::ZERO, Vec3::ZERO, false, 0.0, 0.0);
    }
    let long_dir = long_plane.normalize();
    let lat_dir = normal.cross(long_dir).normalize_or_zero();
    (
        long_dir,
        lat_dir,
        true,
        belt_speed - vel.dot(long_dir),
        vel.dot(lat_dir),
    )
}

/// Exact identity of a terrain probe: signed zeros and every direction/reach bit are part of
/// the oracle input. Only an identical query may reuse a neighbouring link's endpoint result.
type ProbeKey = ([u32; 3], [u32; 3], u32);

fn probe_key(station: Vec3, out: Vec3, reach: f32) -> ProbeKey {
    (
        station.to_array().map(f32::to_bits),
        out.to_array().map(f32::to_bits),
        reach.to_bits(),
    )
}

/// Adjacent straight links share a pin probe. The oracle is pure, so exactly equal endpoint,
/// direction and reach inputs keep the preceding result, including all of its float bits.
fn probe_depths<O: TerrainOracle>(
    previous: &mut Option<(ProbeKey, f32)>,
    oracle: &O,
    points: [Vec3; 3],
    out: Vec3,
    reach: [f32; 3],
) -> [f32; 3] {
    let key = probe_key(points[0], out, reach[0]);
    let first = match *previous {
        Some((last_key, depth)) if last_key == key => depth,
        _ => oracle.profile_depth_along(points[0], out, reach[0]),
    };
    let depths = [
        first,
        oracle.profile_depth_along(points[1], out, reach[1]),
        oracle.profile_depth_along(points[2], out, reach[2]),
    ];
    *previous = Some((probe_key(points[2], out, reach[2]), depths[2]));
    depths
}

/// Fold one support patch into its element's probe record: the load-weighted point, the loads
/// and the normal. Measurement builds only.
#[cfg(feature = "bitprobe")]
fn probe_patch(
    output: &mut ElementOutputProbe,
    (p, normal): (Vec3, Vec3),
    (load, load_elastic): (f32, f32),
) {
    if output.load == 0.0 {
        output.point = p;
        output.normal = normal;
    } else {
        let share = load / (output.load + load);
        output.point = output.point.lerp(p, share);
        output.normal = output.normal.lerp(normal, share);
    }
    output.load += load;
    output.load_elastic += load_elastic;
}

/// A patch's support load (N): the spring on its profile `area` (m²) and the damper on normal
/// closing speed (m/s) over its contacting `length`, never pulling, at its column's `weight` of
/// the per-metre coefficients and through the engagement ramp `engage`.
fn support_load(
    params: &ForceParams,
    (weight, engage): (f32, f32),
    (area, length): (f32, f32),
    closing: f32,
) -> f32 {
    weight
        * (params.support_stiffness_per_m * area + params.support_damping_per_m * length * closing)
            .max(0.0)
        * engage
}

/// The patches each station column bears on, into `reading` in station, column and patch order,
/// with each link's rise. Station order is fixed; footprint partitions may find several patches
/// per column.
fn collect_bearings<O: TerrainOracle>(
    input: &SideInput,
    params: &ForceParams,
    oracle: &O,
    pieces: &RubbleBodies,
    reading: &mut SideReading,
) {
    let affine = reading.affine;
    let (wraps, belt) = input.links(reading.state.phase);

    // Material identity under advection: station `i` samples arc `offset + i·pitch`, so the
    // advected force cell there is `i − wraps` (mod count) — when the sampling offset wraps, the
    // identity shift absorbs the jump (the witness-link mapping).
    let material = |i: usize| material_link(i, wraps, input.count);

    // The pin axis in world space: column offsets are hull-x measurements (shoe faces
    // relative to the pin plane), so they shift along the hull's lateral axis — never along
    // a per-segment cross product, whose sign would depend on the loop's winding.
    let lat_axis = affine.transform_vector3(Vec3::X);
    let lateral = input.columns.bounds();
    let samples = input.columns.samples();
    let mut previous_end: [Option<(ProbeKey, f32)>; 3] = [None; 3];

    let mut slabs = Vec::with_capacity(input.count);
    let mut links = Vec::with_capacity(input.count);
    for on_belt in belt {
        let StationLink {
            station,
            pins: [a, b],
            along: tan2,
            len,
            travel,
        } = on_belt;
        let out2 = on_belt.out();
        let link = reading.rise.len();
        reading.rise.push(LinkRise {
            face: [a, b].map(|pin| pin + out2 * params.face_offset),
            rise: [0.0; 2],
            sprung: on_belt.sprung(),
            lift: 0.0,
        });
        if !on_belt.sprung() {
            continue;
        }

        let wa = affine.transform_point3(Vec3::new(input.plane_x, a.y, a.x));
        let wb = affine.transform_point3(Vec3::new(input.plane_x, b.y, b.x));
        let out = affine
            .transform_vector3(Vec3::new(0.0, out2.y, out2.x))
            .normalize_or_zero();
        let axis = (wb - wa) / len;
        let slab = Slab {
            origin: wa,
            axis,
            lat: lat_axis,
            out,
            len,
            lateral,
            face: params.face_offset,
            reach: params.probe_reach,
            travel: travel.into_iter().fold(0.0_f32, f32::max),
        };
        slabs.push(slab);
        links.push((station, travel, tan2, wb, link));
    }
    let overlaps = pieces.in_slabs(&slabs);
    let mut partition = super::world_contact::convex::PartitionScratch::default();
    for ((slab, (i, travel, tan2, wb, link)), overlaps) in slabs.iter().zip(links).zip(overlaps) {
        let (wa, axis, out) = (slab.origin, slab.axis, slab.out);
        // A global facet-gradient bound can reject terrain without sampling it. Solids still
        // query the whole outline, and analytic ceilings retain their contact.
        let misses_field = !oracle.profile_may_hit(out);
        if misses_field && overlaps.is_empty() {
            continue;
        }
        // The support datum: probes cast from the contact envelope, so penetration measures the
        // ground's intrusion into the suspension band, not into the rest face.
        let [face_a, face_m, face_b] = travel.map(|travel| out * (params.face_offset + travel));
        let mut share = 0.0;

        // The shoe uses the selected lateral quadrature (see
        // [`SideInput::columns`]): each column runs the full profile machinery on its own
        // three stations with its weight of the per-metre coefficients and applies its
        // resultant at its own point — roll torque from a curb under one track edge,
        // cross-slope contact, and half-off-a-ledge support all emerge from the
        // application points.
        for (ci, &(offset, weight)) in samples.iter().enumerate() {
            let shift = lat_axis * offset;
            let ca = wa + shift;
            let cb = wb + shift;

            let column = super::world_contact::ColumnOracle::new(
                oracle,
                (!misses_field).then_some((ca + cb) / 2.0 + face_m),
                pieces.stages.as_ref(),
            );
            // Adjacent columns can sample different facet planes even at a shared pin.
            if oracle.height_grid().is_some() {
                previous_end[ci] = None;
            }
            let oracle = &column;

            // The three collocation stations, on the outer face; depth along the link's own
            // outward normal (cast semantics).
            // Per-probe reach = base + LOCAL travel, so the ray ORIGIN sits at `face − base`
            // for every station regardless of its travel — the shipped law's origin geometry.
            // A uniform `base + max_travel` reach buries zero-travel return-run origins;
            // buried-origin saturation then applies phantom downward support.
            let pen = probe_depths(
                &mut previous_end[ci],
                oracle,
                [ca + face_a, (ca + cb) / 2.0 + face_m, cb + face_b],
                out,
                travel.map(|travel| params.probe_reach + travel),
            );
            #[cfg(feature = "bitprobe")]
            let probe_index = {
                let (query_a, query_m, query_b) =
                    (ca + face_a, (ca + cb) / 2.0 + face_m, cb + face_b);
                let material = material(i);
                reading.bitprobe_contacts.push(ContactInputProbe {
                    station: i as u32,
                    material: material as u32,
                    column: ci as u32,
                    query_a,
                    query_m,
                    query_b,
                    out,
                    reach: params.probe_reach,
                    depths: pen,
                });
                reading.bitprobe_elements.push(ElementOutputProbe {
                    station: i as u32,
                    material: material as u32,
                    column: ci as u32,
                    ..Default::default()
                });
                reading.bitprobe_elements.len() - 1
            };
            let ascending = samples[0].0 < samples[samples.len() - 1].0;
            let strip = column_strip(lateral, (share, weight), ascending);
            share += weight;
            if let Some(edge) = [0, samples.len() - 1].iter().position(|&e| e == ci) {
                // `pen` reads from the droop envelope, `travel` outside the rest face.
                let field = (0..3).map(|k| pen[k] - travel[k]);
                let solids = (overlaps.iter().flat_map(|hit| &hit.faces))
                    .filter_map(|face| face.deepest(strip, slab.len));
                reading.rise[link].rise[edge] = field.chain(solids).fold(0.0, f32::max);
            }
            for patch in patches(
                PatchQuery {
                    slab,
                    overlaps: &overlaps,
                    strip,
                    field_offset: offset,
                    weight,
                    pen,
                    travel,
                },
                params,
                oracle,
                pieces,
                &mut partition,
            ) {
                let weight = patch.weight;
                let pen_max = patch.max_depth();
                if pen_max <= 0.0 {
                    continue;
                }

                let Some((area, contact_len, x_c)) = patch.resultant() else {
                    continue; // A depth so small its profile's area underflows to zero.
                };
                let Some(surface) = sample(&patch, axis, out, x_c, params, oracle, pieces) else {
                    // The loaded profile bridges a gap or a buried probe; neither is a surface.
                    continue;
                };
                reading.bearings.push(Bearing {
                    link,
                    depth: pen_max,
                    point: surface.point,
                    normal: surface.normal,
                    surface_velocity: surface.velocity,
                    collider: surface.collider,
                    weight,
                    engage: (pen_max / params.engage_depth).clamp(0.0, 1.0),
                    area,
                    length: contact_len,
                    tan2,
                    element: material(i) * samples.len() + ci,
                    mu: surface.mu,
                    elastic_length_m: surface.elastic_length_m,
                    mobility: surface.mobility,
                    rolling: surface.rolling,
                    #[cfg(feature = "bitprobe")]
                    probe_index,
                });
            }
        }
    }
}

/// Grip needs the total support budget and load-weighted slip before force emission.
/// Support precedes traction per contact for bit reproducibility.
///
/// Returns the loaded contacts plus the membership evidence they cannot carry: columns whose
/// damped support load clipped to zero while elastic penetration remains — the pad is still ON
/// the ground (a separating/noisy tick), and element strain must survive it.
fn load_bearings<'a>(
    bearings: &'a [Bearing],
    params: &ForceParams,
    affine: Affine3A,
    vel_at: impl Fn(Vec3) -> Vec3,
    belt_speed: f32,
    elements_mode: bool,
    report: &mut SideReport,
) -> (Vec<ColumnContact<'a>>, Vec<(usize, f32)>) {
    let mut cols: Vec<ColumnContact> = Vec::with_capacity(bearings.len());
    let mut held: Vec<(usize, f32)> = Vec::new();
    for b in bearings {
        let (p, normal) = (b.point, b.normal);
        let hull_vel = vel_at(p);
        let vel = hull_vel - b.surface_velocity;
        let load_elastic = b.weight * params.support_stiffness_per_m * b.area * b.engage;
        let load = b.load(params, hull_vel);
        #[cfg(feature = "bitprobe")]
        probe_patch(
            &mut report.bitprobe_elements[b.probe_index],
            (p, normal),
            (load, load_elastic),
        );
        if load <= 0.0 {
            if elements_mode && load_elastic > 0.0 {
                held.push((b.element, load_elastic));
            }
            continue;
        }

        let (long_dir, lat_dir, has_plane, slip_long, slip_lat) =
            contact_frame(affine, b.tan2, normal, vel, belt_speed);
        let belt_velocity = hull_vel - long_dir * belt_speed;
        cols.push(ColumnContact {
            bearing: b,
            load,
            load_elastic,
            long_dir,
            lat_dir,
            has_plane,
            slip_long,
            slip_lat,
            belt_velocity,
            travel_speed: vel.dot(long_dir),
        });
    }
    #[cfg(not(feature = "bitprobe"))]
    let _ = report;
    (cols, held)
}

/// One column's strip `(lo, hi)` of the lateral span `lateral`, from the shares before it and its
/// own `weight`, laid out in the columns' order (`ascending` in `x` or not).
fn column_strip(lateral: (f32, f32), (share, weight): (f32, f32), ascending: bool) -> (f32, f32) {
    let span = lateral.1 - lateral.0;
    if ascending {
        (
            lateral.0 + span * share,
            lateral.0 + span * (share + weight),
        )
    } else {
        (
            lateral.1 - span * (share + weight),
            lateral.1 - span * share,
        )
    }
}

/// The strain after a tick of `slip` (m/s), elastic up to `elastic_m` (m) and plastic past it:
/// slide beyond that length turns the strain but no longer lengthens it. `lengthening` is how the
/// length itself moves with the slip (s). Each patch projects this vector into its own plane when
/// reading force.
///
/// Returns the strain and its derivative against `slip` (s).
fn advance_element_strain(
    j0: Vec3,
    slip: Vec3,
    dt: f32,
    (elastic_m, lengthening): (f32, Vec3),
) -> (Vec3, Mat3) {
    let trial = j0 + slip * dt;
    let len = trial.length();
    if len <= elastic_m {
        return (trial, Mat3::from_diagonal(Vec3::splat(dt)));
    }
    let dir = trial / len;
    // `a ⊗ b`, the matrix taking `v` to `a (b · v)`.
    let outer = |a: Vec3, b: Vec3| Mat3::from_cols(a * b.x, a * b.y, a * b.z);
    let turning = (Mat3::IDENTITY - outer(dir, dir)) * (elastic_m * dt / len);
    (dir * elastic_m, turning + outer(dir, lengthening))
}

/// One element's patches this tick, summed.
#[derive(Clone, Copy, Default)]
struct ElementLoad {
    /// Elastic load (N): of the patches support loads, and with those it clipped out.
    loaded: f32,
    down: f32,
    /// Load-weighted slip in force convention (N·m/s).
    slip: Vec3,
    /// Whole budgets, Σ μN (N), of its patches on the ground and on solids.
    ground: f32,
    solid: f32,
    /// Stiffness, Σ μN/K (N/m).
    stiffness: f32,
}

/// What one element gives its patches this tick.
#[derive(Clone, Copy, Default)]
struct ElementShear {
    /// What its slide has reached of the ground's strength and of a solid's, and how the slide
    /// moves with the element's slip (s).
    ground: Strength,
    solid: Strength,
    slide_slope: Vec3,
    /// The force it carries at its elastic length (N) and its stiffness (N/m).
    yields_at: f32,
    stiffness: f32,
    /// How its strain moves with its slip (s).
    strain_slope: Mat3,
}

impl GripElements {
    /// Advance element `at` over a tick of `dt` under `load`, against the membership bounds
    /// `enter` and `leave` (N, elastic).
    fn advance(
        &mut self,
        at: usize,
        load: &ElementLoad,
        (enter, leave): (f32, f32),
        dt: f32,
    ) -> ElementShear {
        let (strain, slid, dwell) = (
            &mut self.strain[at],
            &mut self.slid[at],
            &mut self.dwell[at],
        );
        // ENTER above the high bound; STAY down to the low bound while already a member. Never
        // the damped load's sign, see [`GRIP_ELEMENT_ENTER_FRACTION`]. The dwell rides out contact
        // flicker; when it expires the shoe has left the ground, which relieved its shear.
        if load.down >= enter || (load.down >= leave && *dwell > 0) {
            *dwell = GRIP_ELEMENT_LOSS_DWELL_TICKS;
        } else {
            *dwell = dwell.saturating_sub(1);
            if *dwell == 0 {
                *strain = Vec3::ZERO;
                *slid = 0.0;
            }
        }
        if load.loaded <= 0.0 {
            // No patch reads it.
            return ElementShear::default();
        }
        // Below the enter bound the state holds; each patch's force still scales with its own
        // current elastic load, its damping included.
        let integrates = load.loaded >= enter;
        let slip = if integrates {
            load.slip / load.loaded
        } else {
            Vec3::ZERO
        };
        let over = &grip_law().strength_slide_m;
        let strengths = |slid: f32| {
            (
                Strength::at(slid, over.ground.value),
                Strength::at(slid, over.solid.value),
            )
        };
        let budget = |(ground, solid): (Strength, Strength)| {
            ground.share * load.ground + solid.share * load.solid
        };
        // An element with no budget holds no strain, and slides against nothing.
        let per_stiffness = if load.stiffness > 0.0 {
            load.stiffness.recip()
        } else {
            0.0
        };
        let (mut slide_slope, mut strain_slope) = (Vec3::ZERO, Mat3::ZERO);
        if integrates && per_stiffness > 0.0 {
            // What passes the length the element holds as the tick begins is slide; a steady slide
            // so counts all it travels, which is what the strength slide is fitted against.
            let trial = *strain + slip * dt;
            let past = trial.length() - budget(strengths(*slid)) * per_stiffness;
            if past > 0.0 {
                *slid += past;
                slide_slope = trial.normalize() * dt;
            }
        }
        let (ground, solid) = strengths(*slid);
        let yields_at = budget((ground, solid));
        if integrates {
            let lengthening = slide_slope
                * ((ground.per_m * load.ground + solid.per_m * load.solid) * per_stiffness);
            (*strain, strain_slope) =
                advance_element_strain(*strain, slip, dt, (yields_at * per_stiffness, lengthening));
        }
        ElementShear {
            ground,
            solid,
            slide_slope,
            yields_at,
            stiffness: load.stiffness,
            strain_slope,
        }
    }
}

/// The per-element isotropic shear regime (architecture section 5a; see [`GripElements`]).
/// Each grounded element advances its shear state once; every surface patch reads the same return
/// law with its own budget. Membership and budgets key on the ELASTIC load, never the damped
/// actual load: the damped load carries the support damper's tick-scale transients, and feeding
/// those into an integrating state amplified a marginal mm-scale Nyquist wobble into a full force
/// limit cycle (measured: ±90 kN damped-load alternation over a ±11 kN elastic wobble, hull
/// perfectly smooth — the support damper converts wobble rate into load asymmetry, grip fed it
/// back). Force is the strain direction itself — isotropic, NO ellipse: lateral-vs-longitudinal
/// asymmetry and turning resistance are left to emerge from footprint geometry and from how far
/// each shoe slides while it is down.
///
/// A patch has the strength its element's slide has reached on what it bears on. Strength and
/// elastic length grow together, so the stiffness is one from the first millimetre.
///
/// Advances `elements` in place and returns each contact's [`ContactGrip`] — pass 2 scales it by
/// that contact's μ × its elastic load. Membership bounds scale with
/// [`GripParams::side_weight`]. A patch's elastic length K is its surface's, floored at its μ times
/// [`GripParams::step_shear_on`] its support. An element's patches share one displacement, so
/// their stiffnesses μN/K add, and it yields where their strengths do: over Σ strength·μN / Σ
/// μN/K. Each patch's K is at least μ times its floor, so the element is never stiffer than its
/// load at the floors, the case they resolve; a frictionless patch adds nothing.
fn update_grip_elements(
    cols: &[ColumnContact],
    held: &[(usize, f32)],
    elements: &mut GripElements,
    grip: &GripParams,
    dt: f32,
    element_len: usize,
) -> Vec<ContactGrip> {
    let bounds = (
        grip.side_weight * GRIP_ELEMENT_ENTER_FRACTION,
        grip.side_weight * GRIP_ELEMENT_LEAVE_FRACTION,
    );
    let mut loads = vec![ElementLoad::default(); element_len];
    for c in cols {
        let element = &mut loads[c.bearing.element];
        element.loaded += c.load_elastic;
        element.down += c.load_elastic;
        element.slip += c.slip() * c.load_elastic;
        let budget = c.bearing.mu * c.load_elastic;
        if budget > 0.0 {
            let elastic_m = c
                .bearing
                .elastic_length_m
                .max(c.bearing.mu * grip.step_shear_on(dt, c.bearing.mobility));
            element.stiffness += budget / elastic_m;
            if c.on_ground() {
                element.ground += budget;
            } else {
                element.solid += budget;
            }
        }
    }
    // Columns the damped support clipped out this tick but whose elastic penetration remains are
    // still on the ground: membership continues and the state holds, with no force (support omitted
    // the contact entirely).
    for &(element, elastic) in held {
        loads[element].down += elastic;
    }
    let shears: Vec<_> = (loads.iter().enumerate())
        .map(|(at, load)| elements.advance(at, load, bounds, dt))
        .collect();
    cols.iter()
        .map(|c| {
            let at = c.bearing.element;
            c.grip(elements.strain[at], &shears[at])
        })
        .collect()
}

/// One contact's grip per unit budget (μ × elastic load): the capped force direction as
/// `(longitudinal, lateral)` components of a vector no longer than the strength reached, and the
/// gradient of its longitudinal component against the patch's sliding velocity in force convention
/// (s/m).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct ContactGrip {
    g: Vec2,
    slope: Vec3,
    /// Strain and damping together asked for at least the strength reached, which caps them: the
    /// patch has none to spare, and slides.
    slides: bool,
}

impl ColumnContact<'_> {
    /// The patch lies on the terrain field; any collider is a solid.
    fn on_ground(&self) -> bool {
        self.bearing.collider.is_none()
    }

    /// The sliding velocity (m/s) in FORCE convention, the direction friction pushes the hull:
    /// `+slip_long` along `long_dir`, `−slip_lat` along `lat_dir`.
    fn slip(&self) -> Vec3 {
        self.long_dir * self.slip_long - self.lat_dir * self.slip_lat
    }

    /// The patch's grip from its element's `strain` and `shear`.
    fn grip(&self, strain: Vec3, shear: &ElementShear) -> ContactGrip {
        let (normal, mu) = (self.bearing.normal, self.bearing.mu);
        if !self.has_plane || mu * self.load_elastic <= 0.0 {
            return ContactGrip::default();
        }
        let Strength {
            share: strength,
            per_m,
        } = if self.on_ground() {
            shear.ground
        } else {
            shear.solid
        };
        if strength <= 0.0 {
            // A shoe just laid has nothing to hold with and nothing to spare.
            return ContactGrip {
                slides: true,
                ..ContactGrip::default()
            };
        }
        // The patch's share of its strength per metre of strain, 1/K where one surface carries the
        // element.
        let stiffness = strength * shear.stiffness / shear.yields_at;
        // The damping partner, normalized per unit budget: σ1 = 2ζ√(σ0·m) with stiffness σ0 = μN
        // times that and mass share m = N/g, at the LuGre-canonical ζ and this contact's
        // equivalent budget/load coefficient μ.
        let damping =
            2.0 * GRIP_ELEMENT_DAMPING_RATIO * (stiffness / (mu * crate::track::derive::G)).sqrt();
        let in_plane = |v: Vec3| v - normal * v.dot(normal);
        let asked = in_plane(strain) * stiffness + self.slip() * damping;
        let size = asked.length();
        // `pull` is ∂(g·long)/∂asked through the cap and `rise` the cap's own growth; the slope
        // carries `pull` back through ∂asked/∂slip = P_n·S·stiffness + damping, P_n the
        // patch-plane projection and S the strain's derivative against the element's mean slip,
        // which every patch's slip moves alike. On an element that bears on ground and a solid at
        // once it leaves out how their shares of its stiffness move as the ground's strength grows.
        let (g, pull, rise) = if size > strength {
            let along = asked / size;
            let share = along.dot(self.long_dir);
            (
                along * strength,
                (self.long_dir - along * share) * (strength / size),
                shear.slide_slope * (per_m * share),
            )
        } else {
            (asked, self.long_dir, Vec3::ZERO)
        };
        ContactGrip {
            g: Vec2::new(g.dot(self.long_dir), g.dot(self.lat_dir)),
            slope: shear.strain_slope.transpose() * in_plane(pull) * stiffness
                + pull * damping
                + rise,
            slides: size >= strength,
        }
    }
}

/// Emit support then total tangent force per contact, and sum the reaction's slope with moments
/// about `origin`. Returns summed grip and longitudinal belt reaction, each in N.
fn emit_contact_forces(
    report: &mut SideReport,
    cols: &[ColumnContact],
    grips: &[ContactGrip],
    elements_mode: bool,
    origin: Vec3,
) -> (Vec2, f32) {
    let mut elem_sum = Vec2::ZERO;
    let mut belt_reaction = 0.0;
    for (idx, c) in cols.iter().enumerate() {
        report.apps.push(ForceApp {
            force: c.bearing.normal * c.load,
            point: c.bearing.point,
            collider: c.bearing.collider,
        });

        let mut f_long = 0.0;
        let mut f_lat = 0.0;
        let mut traction = Vec3::ZERO;
        if c.has_plane && elements_mode {
            // Each contact spends its own isotropic budget on recoverable shear and damping.
            // No velocity-regularized kinetic term is added: its former near-zero slope was
            // MEASURED about 270 kN s/m per side, marginal at the fixed step (ADR-0026).
            let grip_el = c.bearing.mu * c.load_elastic;
            let ContactGrip { g, slope, slides } = grips[idx];
            f_long = grip_el * g.x;
            f_lat = grip_el * g.y;
            report.grip_budget += grip_el;
            report.grip_reserve |= grip_el > 0.0 && !slides;
            elem_sum += Vec2::new(f_long, f_lat);
            traction = c.long_dir * f_long + c.lat_dir * f_lat;
            belt_reaction += f_long;
            // Sliding velocity is `long·belt speed − (hull velocity in the contact plane)`.
            let gradient = slope * grip_el;
            let hull = gradient - c.bearing.normal * gradient.dot(c.bearing.normal);
            report.reaction_slope.belt += gradient.dot(c.long_dir);
            report.reaction_slope.linear += hull;
            report.reaction_slope.angular += (c.bearing.point - origin).cross(hull);
        }
        let rolling = if c.has_plane {
            report.rolling_budget -= c.long_dir * c.bearing.rolling * c.load;
            rolling_resistance(c.bearing.rolling * c.load, c.travel_speed)
        } else {
            0.0 // No longitudinal tangent exists on this contact.
        };
        let rolling_force = -c.long_dir * rolling;
        if c.has_plane && elements_mode {
            report.apps.push(ForceApp {
                force: traction + rolling_force,
                point: c.bearing.point,
                collider: c.bearing.collider,
            });
        }

        report.contacts.push(BeltContact {
            point: c.bearing.point,
            load: c.load,
            load_elastic: c.load_elastic,
            slip: c.slip_long,
            slip_lat: c.slip_lat,
            f_long,
            f_lat,
            normal: c.bearing.normal,
            traction,
            rolling_force,
            belt_velocity: c.belt_velocity,
            collider: c.bearing.collider,
            mu: c.bearing.mu,
        });
        #[cfg(feature = "bitprobe")]
        {
            let output = &mut report.bitprobe_elements[c.bearing.probe_index];
            output.active = true;
            output.slip_long = c.slip_long;
            output.slip_lat = c.slip_lat;
            output.f_long += f_long;
            output.f_lat += f_lat;
        }
    }
    (elem_sum, belt_reaction)
}

#[cfg(test)]
mod tests {
    const DT: f32 = crate::sim_tick::SIM_STEP.dt();

    use super::*;

    impl Bearing {
        /// Fixture: a patch at the origin under `normal`, of friction `mu` and elastic length
        /// `elastic_length_m` (m), on fixed support; the loading facts the element regime does not
        /// read are unit or zero.
        fn fixture(normal: Vec3, mu: f32, elastic_length_m: f32) -> Self {
            Self {
                link: 0,
                depth: 0.0,
                point: Vec3::ZERO,
                normal,
                surface_velocity: Vec3::ZERO,
                collider: None,
                weight: 1.0,
                engage: 1.0,
                area: 0.0,
                length: 0.0,
                tan2: Vec2::X,
                element: 0,
                mu,
                elastic_length_m,
                mobility: 0.0,
                rolling: 0.0,
                #[cfg(feature = "bitprobe")]
                probe_index: 0,
            }
        }
    }

    impl<'a> ColumnContact<'a> {
        /// Fixture: `bearing` loaded with nothing, still, in the plane it lies in.
        fn resting(bearing: &'a Bearing) -> Self {
            Self {
                bearing,
                load: 0.0,
                load_elastic: 0.0,
                long_dir: Vec3::ZERO,
                lat_dir: Vec3::ZERO,
                has_plane: true,
                slip_long: 0.0,
                slip_lat: 0.0,
                belt_velocity: Vec3::ZERO,
                travel_speed: 0.0,
            }
        }
    }

    /// Force traces reconstruct the support resultant from total load and mean normal.
    /// FIXTURE: two perpendicular surface patches carrying 2 and 3 N.
    #[cfg(feature = "bitprobe")]
    #[test]
    fn a_probe_preserves_the_sum_of_its_patch_support_vectors() {
        let mut output = ElementOutputProbe::default();
        probe_patch(&mut output, (Vec3::ZERO, Vec3::Y), (2.0, 2.0));
        probe_patch(&mut output, (Vec3::ZERO, Vec3::X), (3.0, 3.0));
        assert!((output.normal * output.load - (Vec3::Y * 2.0 + Vec3::X * 3.0)).length() < 1e-6);
    }

    /// Force and view material identities must remain a permutation across the entire admitted
    /// wrap range. Signed subtraction at either extreme would panic or wrap in different builds.
    #[test]
    fn material_addresses_cover_the_loop_at_extreme_wrap_counts() {
        for wraps in [i64::MIN, -1, 0, i64::MAX] {
            let mut links: Vec<_> = (0..40)
                .map(|station| material_link(station, wraps, 40))
                .collect();
            links.sort_unstable();
            assert_eq!(links, (0..40).collect::<Vec<_>>());
        }
    }

    /// Material identity must never be computed from a non-finite pitch/travel or a saturated
    /// integer cast. Grip history and the shoe table rely on the same checked decomposition.
    #[test]
    fn phase_decomposition_refuses_invalid_or_unaddressable_inputs() {
        for (phase, pitch) in [
            (0.0, 0.0),
            (0.0, -1.0),
            (0.0, f32::NAN),
            (0.0, f32::INFINITY),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
            (f64::MAX, 1.0),
            (1.0, f32::from_bits(1)),
        ] {
            assert!(std::panic::catch_unwind(|| phase_decompose(phase, pitch)).is_err());
        }
    }

    /// A contact pass cannot silently succeed without an enclosing force loop. Both drive
    /// adapters rely on this construction invariant when committing transmission and belt state.
    #[test]
    #[should_panic(expected = "admitted running gear has enough force stations")]
    fn a_contact_pass_refuses_a_non_enclosing_station_count() {
        let input = SideInput {
            loop_pts: &rect_loop(0.02),
            count: 2,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        read(
            &input,
            SideState::default(),
            Affine3A::IDENTITY,
            &rig_params(),
            &FlatGround { surface_y: 0.0 },
            &RubbleBodies::default(),
        )
        .settle(DT, |_| Vec3::ZERO, &mut GripElements::for_stations(2, 3));
    }

    /// Flat horizontal ground: terrain fills `y < surface_y`. Direction-agnostic on purpose
    /// — only the loop's bottom run ever probes into it in the rig below.
    struct FlatGround {
        surface_y: f32,
    }
    impl DepthOracle for FlatGround {
        fn depth_along(&self, station: Vec3, _out: Vec3, reach: f32) -> f32 {
            (self.surface_y - station.y).min(reach)
        }
    }

    impl ContactOracle for FlatGround {
        fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
            if out.y >= 0.0 {
                return TerrainContact::Miss;
            }
            TerrainContact::Hit {
                depth: self.depth_along(station, out, reach),
                normal: bevy::math::Dir3::Y,
            }
        }
    }

    // Fixture: explicit spring travel; pin elevation preserves the pad's stated envelope depth.
    const PAD_TRAVEL: [(f32, f32); 1] = [(0.0, 0.01)];

    fn spring_pad(bottom_y: f32) -> Vec<Vec2> {
        rect_loop(bottom_y + PAD_TRAVEL[0].1)
    }

    /// A closed rectangular pin-line loop in `(z, y)`, with its bottom traversed toward +z.
    fn rect_loop(bottom_y: f32) -> Vec<Vec2> {
        vec![
            Vec2::new(-1.0, bottom_y),
            Vec2::new(1.0, bottom_y),
            Vec2::new(1.0, bottom_y + 0.5),
            Vec2::new(-1.0, bottom_y + 0.5),
            Vec2::new(-1.0, bottom_y),
        ]
    }

    /// The rig's collocation columns: symmetric about the pin plane (a fixture, not the
    /// measured-shoe form the game feeds — flat ground makes the tests offset-invariant).
    const TEST_COLUMNS: [(f32, f32); 3] = [(-0.1, 0.25), (0.0, 0.5), (0.1, 0.25)];

    /// A small parked test vehicle for the element regime: perimeter 5 m, 25 links (pitch
    /// 0.2 m), 5 mm of bottom-face penetration at `bottom_y = 0.02`. The support damping is
    /// sized so a 2 m/s separation velocity clips every damped load to zero while elastic
    /// penetration remains.
    fn rig_params() -> ForceParams {
        ForceParams {
            face_offset: 0.025,
            free_travel: PAD_TRAVEL[0].1,
            support_stiffness_per_m: 2.0e6,
            support_damping_per_m: 1.0e5,
            engage_depth: 0.002,
            probe_reach: PROBE_REACH,

            grip: Some(GripParams {
                track: crate::substances::contact_friction(0.9),
                nominal_pressure_kpa: rolling_reference_kpa(),
                side_weight: 30_000.0 * 9.81 / 2.0,
                // Fixture: a point-mass hull, no pitch or roll coupling.
                hull_coupling: 1.0,
            }),
        }
    }

    fn rig_tick(
        loop_pts: &[Vec2],
        state: &mut SideState,
        elems: &mut GripElements,
        surface_y: f32,
        vel: Vec3,
    ) -> SideReport {
        let input = SideInput {
            loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        let report = read(
            &input,
            *state,
            Affine3A::IDENTITY,
            &rig_params(),
            &FlatGround { surface_y },
            &RubbleBodies::default(),
        )
        .settle(DT, |_| vel, elems);
        *state = report.state;
        report
    }

    /// Every collocation depth keeps the uncached oracle's exact bits, while neighbouring
    /// straight links cast their shared pin once. Driving relies on unchanged support arithmetic;
    /// direction or travel changes must prevent reuse. The closed pad is fixture geometry.
    #[cfg(feature = "bitprobe")]
    #[test]
    fn shared_pin_probes_are_cast_once_without_changing_any_depth_bits() {
        struct CountedGround {
            calls: std::cell::Cell<usize>,
        }
        impl DepthOracle for CountedGround {
            fn depth_along(&self, station: Vec3, out: Vec3, reach: f32) -> f32 {
                self.calls.set(self.calls.get() + 1);
                FlatGround { surface_y: 0.0 }.depth_along(station, out, reach)
            }
        }
        impl ContactOracle for CountedGround {
            fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
                FlatGround { surface_y: 0.0 }.contact_along(station, out, reach)
            }
        }
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        for phase in [0.0, 0.13] {
            let oracle = CountedGround {
                calls: std::cell::Cell::new(0),
            };
            let report = read(
                &input,
                SideState {
                    phase,
                    ..SideState::default()
                },
                Affine3A::IDENTITY,
                &rig_params(),
                &oracle,
                &RubbleBodies::default(),
            )
            .settle(
                DT,
                |_| Vec3::ZERO,
                &mut GripElements::for_stations(input.count, 3),
            );
            // CountedGround counts scalar profile casts; the contact query is separate.
            let raw = report.bitprobe_contacts.len() * 3;
            assert!(
                oracle.calls.get() < raw,
                "straight neighbours must share their pin casts"
            );
            for contact in &report.bitprobe_contacts {
                for (point, depth) in [contact.query_a, contact.query_m, contact.query_b]
                    .into_iter()
                    .zip(contact.depths)
                {
                    let expected = FlatGround { surface_y: 0.0 }.depth_along(
                        point,
                        contact.out,
                        contact.reach,
                    );
                    assert_eq!(depth.to_bits(), expected.to_bits());
                }
            }
            println!(
                "MEASURED fixture terrain casts at phase {phase}: before={raw} after={}",
                oracle.calls.get()
            );
        }
    }

    fn strain_sum(elems: &GripElements) -> f32 {
        elems.strain.iter().map(|j| j.length()).sum()
    }

    /// Fixture: a belt whose shoes have slid until the ground gives them its whole strength.
    fn standing(count: usize, lateral_points: usize) -> GripElements {
        let mut elements = GripElements::for_stations(count, lateral_points);
        elements.slid.fill(f32::INFINITY);
        elements
    }

    /// Terrain fills `y > under_y` — an overhang/bridge deck for the return-run gate test.
    /// Directional: only upward probes see it.
    struct Ceiling {
        under_y: f32,
    }
    impl DepthOracle for Ceiling {
        fn depth_along(&self, station: Vec3, out: Vec3, reach: f32) -> f32 {
            if out.y <= 0.0 {
                return -reach;
            }
            (station.y - self.under_y).min(reach)
        }
    }

    impl ContactOracle for Ceiling {
        fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
            if out.y <= 0.0 {
                return TerrainContact::Miss;
            }
            TerrainContact::Hit {
                depth: self.depth_along(station, out, reach),
                normal: bevy::math::Dir3::NEG_Y,
            }
        }
    }

    /// The travel band exists UNDER the belly only: a return-run station shares a belly
    /// station's z, and an ungated profile mirrored the suspension band onto the top of the
    /// loop — meeting overhead geometry `free_travel` too early. Rig: the top face passes
    /// 25 mm under a ceiling; the raised (ungated) datum would penetrate it 75 mm.
    #[test]
    fn the_envelope_band_never_mirrors_onto_the_return_run() {
        let params = ForceParams {
            free_travel: 0.1,
            ..rig_params()
        };
        let loop_pts = rect_loop(0.0);
        // Uniform 0.1 m of travel across the span (end-clamped): the belly gate in the law is
        // what must keep it off the return run, not the profile shape.
        let knots = [(-1.0, 0.1), (1.0, 0.1)];
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &knots },
        };
        let report = read(
            &input,
            SideState::default(),
            Affine3A::IDENTITY,
            &params,
            &Ceiling { under_y: 0.55 },
            &RubbleBodies::default(),
        )
        .settle(DT, |_| Vec3::ZERO, &mut GripElements::for_stations(25, 3));
        assert!(
            report.contacts.is_empty(),
            "the return run must meet the ceiling at its FACE, not at a phantom suspension \
             band ({} contacts)",
            report.contacts.len(),
        );
        // Even penetration of the return face belongs to rigid contact: it has no spring travel.
        let report = read(
            &input,
            SideState::default(),
            Affine3A::IDENTITY,
            &params,
            &Ceiling { under_y: 0.51 },
            &RubbleBodies::default(),
        )
        .settle(DT, |_| Vec3::ZERO, &mut GripElements::for_stations(25, 3));
        assert!(
            report.contacts.is_empty(),
            "a zero-travel return face is carried by its rigid collider"
        );
    }

    /// Each shoe edge rises by its own column's intrusion past the rest outer face, never below
    /// zero, and a face without suspension travel rises not at all: the contact hook bounds the
    /// band a side slice's belt has vacated with it (`stop_contacts::BeltFace::stands_at`).
    /// Fixture: ground rolled across the shoe, below the rest face at the inboard edge and above
    /// it at the outboard. Fails if an edge reads another column, the envelope's depth for the
    /// rest face's, or a negative intrusion, or if the return run or its ends rise.
    #[test]
    fn each_shoe_edge_rises_by_its_own_columns_intrusion() {
        struct RolledGround;
        impl DepthOracle for RolledGround {
            fn depth_along(&self, station: Vec3, _out: Vec3, reach: f32) -> f32 {
                (0.1 * station.x - station.y).min(reach)
            }
        }
        impl ContactOracle for RolledGround {
            fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
                if out.y >= 0.0 {
                    return TerrainContact::Miss;
                }
                TerrainContact::Hit {
                    depth: self.depth_along(station, out, reach),
                    normal: bevy::math::Dir3::Y,
                }
            }
        }
        let params = rig_params();
        let loop_pts = rect_loop(0.02);
        let rest = 0.02 - params.face_offset;
        let reading = read(
            &SideInput {
                loop_pts: &loop_pts,
                count: 25,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots: &PAD_TRAVEL },
            },
            SideState::default(),
            Affine3A::IDENTITY,
            &params,
            &RolledGround,
            &RubbleBodies::default(),
        );
        let edges = [TEST_COLUMNS[0].0, TEST_COLUMNS[2].0];
        let bottom = edges.map(|x| (0.1 * x - rest).max(0.0));
        assert!(
            bottom[0] == 0.0 && bottom[1] > 0.0,
            "the fixture rises one edge"
        );
        let mut risen = 0;
        for link in reading.rise() {
            let on_bottom = link.face.iter().all(|p| (p.y - rest).abs() < 1e-6);
            let expected = if on_bottom { bottom } else { [0.0; 2] };
            risen += usize::from(on_bottom);
            for (edge, (rise, expected)) in link.rise.iter().zip(expected).enumerate() {
                assert!(
                    (rise - expected).abs() < 1e-6,
                    "link {:?} edge {edge}: rise {rise} against {expected}",
                    link.face
                );
            }
        }
        assert!(risen > 0, "no link lies on the bottom run");
    }

    /// The rigid face owns zero-travel contact. Driving must neither double its load nor
    /// spend terrain queries on a spring that construction does not contain.
    #[test]
    fn zero_travel_faces_do_not_query_or_apply_spring_support() {
        struct NoQuery;
        impl DepthOracle for NoQuery {
            fn depth_along(&self, _: Vec3, _: Vec3, _: f32) -> f32 {
                panic!("zero-travel construction must not query spring support")
            }
        }
        impl ContactOracle for NoQuery {
            fn contact_along(&self, _: Vec3, _: Vec3, _: f32) -> TerrainContact {
                panic!("zero-travel construction must not query spring support")
            }
        }
        let points = rect_loop(-0.1); // Fixture: deep overlap still cannot create a spring.
        let input = SideInput {
            loop_pts: &points,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &[] },
        };
        let report = read(
            &input,
            SideState::default(),
            Affine3A::IDENTITY,
            &rig_params(),
            &NoQuery,
            &RubbleBodies::default(),
        )
        .settle(
            DT,
            |_| Vec3::ZERO,
            &mut GripElements::for_stations(input.count, 3),
        );
        assert!(report.apps.is_empty() && report.contacts.is_empty());
    }

    /// The envelope reframing: with the rest face exactly kissing flat ground, a zero-travel
    /// profile carries nothing — while a travel band turns the same kiss into a fully-drooped
    /// spring at exactly that much intrusion, so the total elastic load is
    /// `k · travel · bottom_run` to closed form. Same stations, same probes, same profile
    /// machinery — only the zero-force surface moved.
    #[test]
    fn the_free_travel_moves_the_support_datum_to_the_droop_envelope() {
        // Pin belly at +face_offset → outer face at y = 0 = the ground surface.
        let params = rig_params();
        let loop_pts = rect_loop(params.face_offset);
        let tick = |knots: &[(f32, f32)]| {
            let input = SideInput {
                loop_pts: &loop_pts,
                count: 25,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots },
            };
            read(
                &input,
                SideState::default(),
                Affine3A::IDENTITY,
                &params,
                &FlatGround { surface_y: 0.0 },
                &RubbleBodies::default(),
            )
            .settle(DT, |_| Vec3::ZERO, &mut GripElements::for_stations(25, 3))
        };

        // Rest datum: a kissing face has zero penetration — no contacts at all.
        assert!(
            tick(&[]).contacts.is_empty(),
            "a kissing face must carry nothing under the rest-anchored law"
        );

        // Envelope datum: the same pose sits `travel` deep into the suspension band. The
        // bottom run is 2 m; every column weight sums to 1 and the engage ramp saturates far
        // below the travel, so Σ elastic = k · travel · 2 m exactly.
        let travel = 0.08;
        let report = tick(&[(-1.0, travel), (1.0, travel)]);
        let total: f32 = report.contacts.iter().map(|c| c.load_elastic).sum();
        let expected = params.support_stiffness_per_m * travel * 2.0;
        assert!(
            (total - expected).abs() / expected < 1e-3,
            "envelope load {total:.1} N vs closed-form {expected:.1} N"
        );
        // And the reported contact points sit on the terrain surface, not on the envelope.
        for c in &report.contacts {
            assert!(
                c.point.y.abs() < 1e-4,
                "contact must land on the ground plane, got y = {}",
                c.point.y
            );
        }
    }

    /// Fixture: shoes just laid in deep contact, creeping along a stationary belt until they have
    /// slid and hold strain.
    fn strained_pad() -> (Vec<Vec2>, SideState, GripElements, SideReport) {
        let loop_pts = rect_loop(0.02);
        let mut state = SideState::default();
        let mut elems = GripElements::for_stations(25, 3);
        let mut report = rig_tick(&loop_pts, &mut state, &mut elems, 0.0, Vec3::ZERO);
        for _ in 0..20 {
            report = rig_tick(
                &loop_pts,
                &mut state,
                &mut elems,
                0.0,
                Vec3::new(0.0, 0.0, 0.05),
            );
        }
        (loop_pts, state, elems, report)
    }

    /// Parking relies on elastic contact retaining strain and the strength reached when separation
    /// clips damped load to zero. Resetting elements absent from damped-load contacts would erase
    /// both.
    #[test]
    fn element_state_survives_damped_load_dropout() {
        let (loop_pts, mut state, mut elems, report) = strained_pad();
        let enter = rig_params().grip.unwrap().side_weight * GRIP_ELEMENT_ENTER_FRACTION;
        assert!(
            report.contacts.iter().any(|c| c.load_elastic >= enter),
            "rig premise: grounded columns must clear the enter bound"
        );
        let before = elems.clone();
        assert!(strain_sum(&elems) > 0.01, "rig premise: strain accumulated");
        // The dropout tick: strong separation velocity, every damped load clips to zero.
        let report = rig_tick(
            &loop_pts,
            &mut state,
            &mut elems,
            0.0,
            Vec3::new(0.0, 2.0, 0.0),
        );
        assert!(
            report.contacts.is_empty(),
            "rig premise: the separation tick must clip all damped loads"
        );
        assert_eq!(elems, before, "one noisy tick erased a parked shoe's state");
        // Elastic membership holds through ANY number of such ticks — reset needs departure.
        for _ in 0..(4 * GRIP_ELEMENT_LOSS_DWELL_TICKS as usize) {
            rig_tick(
                &loop_pts,
                &mut state,
                &mut elems,
                0.0,
                Vec3::new(0.0, 2.0, 0.0),
            );
        }
        assert_eq!(
            elems, before,
            "sustained damped-load noise erased a parked shoe's state"
        );
    }

    /// The counterpart: definitive departure (no elastic contact at all) forgets strain and slide,
    /// exactly one loss dwell after the last contact evidence: a shoe laid again starts with no
    /// strength.
    #[test]
    fn element_state_forgets_on_definitive_departure() {
        let loop_pts = spring_pad(0.02);
        let mut state = SideState::default();
        let mut elems = GripElements::for_stations(25, 3);
        for _ in 0..20 {
            rig_tick(
                &loop_pts,
                &mut state,
                &mut elems,
                0.0,
                Vec3::new(0.0, 0.0, 0.05),
            );
        }
        assert!(strain_sum(&elems) > 0.01, "rig premise: strain accumulated");
        let down = elems.clone();
        // Ground removed: the pad has left contact for good.
        for _ in 0..(GRIP_ELEMENT_LOSS_DWELL_TICKS as usize - 1) {
            rig_tick(&loop_pts, &mut state, &mut elems, -10.0, Vec3::ZERO);
        }
        assert_eq!(
            (&elems.strain, &elems.slid),
            (&down.strain, &down.slid),
            "state forgotten before the loss dwell expired"
        );
        rig_tick(&loop_pts, &mut state, &mut elems, -10.0, Vec3::ZERO);
        assert_eq!(
            elems,
            GripElements::for_stations(25, 3),
            "a departed shoe's state is forgotten"
        );
    }

    /// A parked shoe's state must hold while an existing member fades into [leave, enter), even
    /// with continuing slip. Integration requires `load_elastic >= enter`; membership alone would
    /// keep growing it in that band while departure tests stayed green.
    #[test]
    fn element_member_fading_into_band_holds_its_state() {
        let params = rig_params();
        let side_weight = params.grip.unwrap().side_weight;
        let enter = side_weight * GRIP_ELEMENT_ENTER_FRACTION;
        let leave = side_weight * GRIP_ELEMENT_LEAVE_FRACTION;

        let (_, mut state, mut elems, report) = strained_pad();
        assert!(
            report.contacts.iter().any(|c| c.load_elastic >= enter),
            "rig premise: phase-1 contacts clear the enter bound"
        );
        assert!(strain_sum(&elems) > 0.01, "rig premise: strain accumulated");

        // Phase 2 — shallow contact (loads ≈ 100 N, mid-band [leave, enter)), same 25-station count
        // so element identity + strain slab persist. The pad is fading but still a live member
        // (dwell refreshed each tick); slip continues, so an `if member` integration branch WOULD
        // move the strain. It must hold instead.
        let band = spring_pad(0.024);
        let held = elems.clone();
        for _ in 0..(2 * GRIP_ELEMENT_LOSS_DWELL_TICKS as usize) {
            let report = rig_tick(
                &band,
                &mut state,
                &mut elems,
                0.0,
                Vec3::new(0.0, 0.0, 0.05),
            );
            let loaded: Vec<f32> = report
                .contacts
                .iter()
                .map(|c| c.load_elastic)
                .filter(|&l| l > 0.0)
                .collect();
            assert!(
                !loaded.is_empty() && loaded.iter().all(|&l| (leave..enter).contains(&l)),
                "rig premise: fading contacts must sit in [leave, enter); got {loaded:?}"
            );
        }
        assert!(
            elems.dwell.iter().any(|&d| d > 0),
            "rig premise: the fading pad stays a live member (dwell refreshed)"
        );
        assert_eq!(
            (&elems.strain, &elems.slid),
            (&held.strain, &held.slid),
            "state integrated in the hysteresis band — the branch must gate on load_elastic >= enter, not membership"
        );
    }

    /// An element below the enter bound must not integrate strain or slide: a barely touching pad
    /// would otherwise store a sudden force for the moment real load arrives.
    #[test]
    fn element_below_enter_bound_never_integrates() {
        // 0.05 mm of face penetration: real contact, but orders below the enter bound.
        let loop_pts = spring_pad(0.024_95);
        let mut state = SideState::default();
        let mut elems = GripElements::for_stations(25, 3);
        let leave = rig_params().grip.unwrap().side_weight * GRIP_ELEMENT_LEAVE_FRACTION;
        for _ in 0..50 {
            let report = rig_tick(
                &loop_pts,
                &mut state,
                &mut elems,
                0.0,
                Vec3::new(0.0, 0.0, 0.05),
            );
            assert!(
                !report.contacts.is_empty()
                    && report.contacts.iter().all(|c| c.load_elastic < leave),
                "rig premise: contacts exist and sit below the leave bound"
            );
        }
        assert_eq!(elems, GripElements::for_stations(25, 3));
    }

    /// The decomposition contract: offset strictly in `[0, pitch)` — never `pitch` itself,
    /// which `resample`'s internal `rem_euclid` would alias to 0 while material identity
    /// stayed a link behind — and the pair reconstructs the phase, so the two consumers
    /// cannot disagree.
    fn assert_canonical(phase: f64, pitch: f32) {
        let (wraps, offset) = phase_decompose(phase, pitch);
        assert!(
            (0.0..pitch).contains(&offset),
            "offset {offset} outside [0, {pitch}) at phase {phase}"
        );
        let rebuilt = wraps as f64 * f64::from(pitch) + f64::from(offset);
        let tol = f64::from(pitch) * 1e-6 + phase.abs() * 1e-9;
        assert!(
            (rebuilt - phase).abs() <= tol,
            "wraps {wraps} + offset {offset} rebuilds {rebuilt}, phase {phase}"
        );
    }

    #[test]
    fn phase_decompose_pitch_boundaries() {
        // Next-representable f64 on both sides of positive AND negative pitch multiples —
        // the exact ticks where an f32 remainder and an f64 floor could disagree — out to
        // ≈10 km of accumulated travel, the precision regime the f64 phase exists for. The
        // `next_down` legs are the carry seam: an f64 residual just under one pitch whose f32
        // cast rounds UP to exactly `pitch`. Without the carry, resample would alias the
        // offset to 0 (a full link ahead) while `wraps` lagged — the one-tick material mis-key.
        for pitch in [0.152_87_f32, 0.125] {
            let p = f64::from(pitch);
            let far = (10_000.0 / p).floor() as i64;
            for k in [-far, -40, -3, -1, 0, 1, 2, 7, 40, far] {
                let m = k as f64 * p;
                for phase in [m, m.next_down(), m.next_up()] {
                    assert_canonical(phase, pitch);
                }
            }
        }
    }

    /// A HULL ROLLING ALONG FLAT RIGID GROUND WITH NO ROLLING RESISTANCE NEEDS NO DRIVE FORCE,
    /// however its belt's approach runs are tilted: rolling at its belt's speed, the belt's ground
    /// reaction and the hull's net horizontal force are nil, and the support carries the load
    /// straight up. The top speed at the governor, the coast-down distances (design doc
    /// `track-model/architecture.md` §5a) and `c_rr` read as the whole of a ground's motion
    /// resistance rely on it. A support pushing along the tilted belt's normal (an unbalanced
    /// horizontal push from asymmetric runs), a damper reading the hull's velocity along that
    /// normal (a drag growing with speed), or traction along the tilted belt (a slip the flat run
    /// does not see) fails here.
    ///
    /// FIXTURE DATA: an asymmetric loop, its 2 m bottom run between approach runs rising 26.6°
    /// behind (+z) and 20.6° ahead (-z), 0.1 m of travel tapering to 0 at the run ends, its rest face 5 cm
    /// above directional flat ground; the rig's spring, damper and grip; 2 and 10 m/s over 64 ticks.
    #[test]
    fn a_hull_rolling_on_flat_ground_under_tilted_runs_needs_no_drive_force() {
        let loop_pts = [
            Vec2::new(-1.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.6, 0.3),
            Vec2::new(1.6, 0.5),
            Vec2::new(-1.4, 0.5),
            Vec2::new(-1.4, 0.15),
            Vec2::new(-1.0, 0.0),
        ];
        let knots = [(-1.4, 0.0), (-1.0, 0.1), (1.0, 0.1), (1.6, 0.0)];
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 40,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &knots },
        };
        let params = ForceParams {
            free_travel: 0.1,
            ..rig_params()
        };
        let affine = Affine3A::from_translation(Vec3::new(0.0, 0.075, 0.0));
        for speed in [2.0_f32, 10.0] {
            let mut state = SideState {
                speed,
                ..Default::default()
            };
            let mut elems = standing(input.count, 3);
            let (mut reaction, mut push, mut load, mut tilted) = (0.0, Vec3::ZERO, 0.0, 0);
            for _ in 0..crate::sim_tick::seconds(1) {
                let report = read(
                    &input,
                    state,
                    affine,
                    &params,
                    &crate::track::contact::envelope::FlatRest,
                    &RubbleBodies::default(),
                )
                .settle(DT, |_| Vec3::new(0.0, 0.0, -speed), &mut elems);
                let parked = read(
                    &input,
                    SideState {
                        speed: 0.0,
                        ..state
                    },
                    affine,
                    &params,
                    &crate::track::contact::envelope::FlatRest,
                    &RubbleBodies::default(),
                )
                .settle(DT, |_| Vec3::ZERO, &mut standing(input.count, 3));
                assert_eq!(
                    report.contacts.len(),
                    parked.contacts.len(),
                    "rolling tangentially must not change which springs carry load"
                );
                for (moving, rest) in report.contacts.iter().zip(&parked.contacts) {
                    assert!(
                        (moving.load - rest.load).abs() < 1e-5 * rest.load,
                        "flat-ground damping changed load {} -> {} at {}",
                        rest.load,
                        moving.load,
                        moving.point
                    );
                }
                reaction += report.belt_reaction.abs();
                push += report.apps.iter().map(|app| app.force).sum::<Vec3>();
                load += report.contacts.iter().map(|c| c.load).sum::<f32>();
                tilted += report
                    .contacts
                    .iter()
                    .filter(|c| c.point.z.abs() > 1.0)
                    .count();
                state.phase += f64::from(speed * DT);
            }
            println!(
                "{speed} m/s: belt reaction {reaction:.3} N, horizontal push {:.3} N, load {load:.0} N, \
                 {tilted} approach-run contacts",
                push.z
            );
            assert!(tilted > 0, "the approach runs must carry load");
            assert!(
                reaction < 1e-5 * load && push.z.abs() < 1e-5 * load && push.x.abs() < 1e-5 * load,
                "{speed} m/s: belt reaction {reaction} N, push {push} N against {load} N of load"
            );
            assert!(
                (push.y - load).abs() < 1e-5 * load,
                "the support carries the load upright"
            );
        }
    }

    /// Surface support at the map edge must stay upright; the driver relies on no lateral
    /// shove from flat ground. Fixture: a downward probe 5 mm inside a flat grid edge.
    #[test]
    fn flat_heightfield_edge_does_not_turn_support_sideways() {
        use crate::terrain_grid::{HeightGrid, TerrainExtent};
        let grid = HeightGrid::new(
            vec![0.0; 4].into(),
            2,
            TerrainExtent {
                world_size_m: 4.0,
                height_offset_m: 0.0,
                height_span_m: 1.0,
            },
        );
        let field = crate::track::oracle::BlockField::new(vec![]).with_height(Some(grid));
        let point = Vec3::new(1.995, -0.05, 0.0);
        let TerrainContact::Hit { normal, .. } = field.contact_along(point, Vec3::NEG_Y, 0.5)
        else {
            panic!("the probe inside the edge must hit the flat facet");
        };
        let normal = *normal;
        println!("MEASURED edge normal {normal}");
        assert!(
            (normal - Vec3::Y).length() < 1e-5,
            "flat edge support {normal}"
        );
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 1.995,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        let report = read(
            &input,
            SideState::default(),
            Affine3A::IDENTITY,
            &rig_params(),
            &field,
            &RubbleBodies::default(),
        )
        .settle(
            DT,
            |_| Vec3::ZERO,
            &mut GripElements::for_stations(input.count, 3),
        );
        assert!(
            !report.contacts.is_empty(),
            "inside columns must carry the pad"
        );
        for contact in report.contacts {
            assert!(
                (contact.normal - Vec3::Y).length() < 1e-5,
                "edge column must load the flat facet, got {}",
                contact.normal
            );
        }
    }

    /// No first-hit surface means no support: drivers must not feel a phantom belt-normal
    /// spring over a gap or from saturated buried origins. Fixture: a pad in empty space, then
    /// fully inside a block; scalar depth remains useful to geometry consumers in both cases.
    #[test]
    fn missing_and_buried_probes_carry_no_support() {
        use crate::track::oracle::{BlockField, TerrainBlock};
        use bevy::math::Quat;
        let empty = BlockField::new(vec![]);
        let solid = BlockField::new(vec![TerrainBlock::new(
            Vec3::ZERO,
            Quat::IDENTITY,
            Vec3::splat(10.0),
        )]);
        assert!(matches!(
            empty.contact_along(Vec3::ZERO, Vec3::NEG_Y, 0.5),
            TerrainContact::Miss
        ));
        assert!(matches!(
            solid.contact_along(Vec3::ZERO, Vec3::NEG_Y, 0.5),
            TerrainContact::Buried
        ));
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        for field in [empty, solid] {
            let report = read(
                &input,
                SideState::default(),
                Affine3A::IDENTITY,
                &rig_params(),
                &field,
                &RubbleBodies::default(),
            )
            .settle(
                DT,
                |_| Vec3::Z,
                &mut GripElements::for_stations(input.count, 3),
            );
            assert!(
                report.apps.is_empty(),
                "no struck surface may invent support"
            );
        }
    }

    /// A vertical construction corner crossed laterally must not manufacture damping from a ray
    /// miss beside it. Drivers rely on this bound while a wrap arc scrubs along a corner.
    /// Fixture: a rounded wall facing +z and ending at x=0, a vertical pad 5 mm inside that
    /// lateral silhouette, moving toward -x at 2 m/s. No rubble or per-construction rule is used.
    #[test]
    fn vertical_construction_corner_damps_only_the_contact_point_normal_speed() {
        use crate::track::oracle::{BlockField, TerrainBlock};
        use bevy::math::Quat;
        let rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
            * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let field = BlockField::new(vec![TerrainBlock::new(
            rotation * Vec3::new(0.0, -0.4, -1.0),
            rotation,
            Vec3::new(4.0, 1.2, 2.0),
        )]);
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        let affine = Affine3A::from_rotation_translation(
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Vec3::new(-0.005, 0.0, 0.15),
        );
        let velocity = Vec3::NEG_X * 2.0;
        let params = rig_params();
        let pass = |vel_at: &dyn Fn(Vec3) -> Vec3| {
            read(
                &input,
                SideState::default(),
                affine,
                &params,
                &field,
                &RubbleBodies::default(),
            )
            .settle(DT, vel_at, &mut GripElements::for_stations(input.count, 3))
        };
        let report = pass(&|_| velocity);
        assert!(
            !report.contacts.is_empty(),
            "the inside columns must strike the wall"
        );
        // The same pose bears on the same points; each closes there head-on at the hull's speed,
        // so its damper force is the damper's rate times that speed.
        let head_on = pass(&|p| {
            report
                .contacts
                .iter()
                .find(|contact| contact.point == p)
                .map_or(velocity, |contact| -contact.normal * velocity.length())
        });
        let mut max_closing = 0.0_f32;
        for contact in &report.contacts {
            let twin = head_on
                .contacts
                .iter()
                .find(|twin| twin.point == contact.point)
                .expect("a head-on approach keeps every contact a lateral pass bears on");
            max_closing = max_closing.max(
                velocity.length() * (contact.load - contact.load_elastic)
                    / (twin.load - twin.load_elastic),
            );
        }
        println!("MEASURED vertical corner effective closing {max_closing:.6} m/s for 2 m/s hull");
        assert!(
            max_closing <= velocity.length() + 1e-4,
            "corner damping must not amplify lateral speed: {max_closing}"
        );
    }

    /// A rounded lip carries only its own pressure share. Coarse physical links and a finer
    /// quadrature of the same pad must agree in force; a whole-column centroid normal gives
    /// a different force as that centroid crosses the rounding band. Drivers rely on this
    /// resolution independence at curbs. FIXTURE: the step pad and a stationary force pass.
    #[test]
    fn rounded_lip_force_converges_under_station_refinement() {
        use crate::track::oracle::{BlockField, TerrainBlock};
        use bevy::math::Quat;
        let field = BlockField::new(vec![TerrainBlock::new(
            Vec3::new(0.0, -0.4, -1.0),
            Quat::IDENTITY,
            Vec3::new(4.0, 1.2, 2.0),
        )]);
        let loop_pts = spring_pad(0.02);
        let force = |count, z| {
            let input = SideInput {
                loop_pts: &loop_pts,
                count,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots: &PAD_TRAVEL },
            };
            let report = read(
                &input,
                SideState::default(),
                Affine3A::from_translation(Vec3::new(0.0, 0.15, z)),
                &ForceParams {
                    grip: None,
                    ..rig_params()
                },
                &field,
                &RubbleBodies::default(),
            )
            .settle(
                DT,
                |_| Vec3::ZERO,
                &mut GripElements::for_stations(count, 3),
            );
            report
                .contacts
                .iter()
                .map(|c| c.normal * c.load)
                .sum::<Vec3>()
        };
        for z in [1.02, 1.0, 0.99, 0.98, 0.95, 0.9, 0.8] {
            let coarse = force(25, z);
            let fine = force(400, z);
            println!("MEASURED lip z={z}: coarse {coarse}, fine {fine}");
            // FIXTURE quadrature allowance: 15% against a 16-times finer station mesh.
            assert!(
                (coarse - fine).length() <= 0.15 * fine.length() + 1.0,
                "z={z}: coarse {coarse}, fine {fine}"
            );
        }
    }

    /// A pressure centroid can strike a curved feature between the three profile probes.
    /// Drivers need that feature's normal to carry only its local pressure, even when the
    /// endpoint and midpoint normals all agree. A three-probe-only refinement mutant rotates
    /// the whole metre-long fixture segment and fails this full-force comparison.
    #[test]
    fn an_off_centre_curved_hit_does_not_rotate_the_whole_pressure_column() {
        struct Bump {
            amplitude: f32,
            center: f32,
        }
        impl Bump {
            fn height_and_slope(&self, z: f32) -> (f32, f32) {
                // FIXTURE: 0.2 grade plus a Gaussian feature of 20 mm characteristic width.
                // DERIVED linear-profile centroid: 0.658730 m; its three probes miss the feature.
                let x = z - self.center;
                let bump = self.amplitude * (-(x / 0.02).powi(2)).exp();
                (0.2 * z + bump, 0.2 - 2.0 * x / 0.02_f32.powi(2) * bump)
            }
        }
        impl DepthOracle for Bump {
            fn depth_along(&self, station: Vec3, out: Vec3, reach: f32) -> f32 {
                if out.y >= 0.0 {
                    return -reach;
                }
                ((self.height_and_slope(station.z).0 - station.y) / -out.y).clamp(-reach, reach)
            }
        }
        impl ContactOracle for Bump {
            fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
                if out.y >= 0.0 {
                    return TerrainContact::Miss;
                }
                let depth = self.depth_along(station, out, reach);
                TerrainContact::Hit { depth, normal: bevy::math::Dir3::new(Vec3::new(0.0, 1.0, -self.height_and_slope(station.z).1))
                    .expect("the analytic height graph has a finite gradient and a nonzero up component") }
            }
        }
        let loop_pts = spring_pad(0.02);
        let force = |count, curve: &Bump| {
            let input = SideInput {
                loop_pts: &loop_pts,
                count,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots: &PAD_TRAVEL },
            };
            let report = read(
                &input,
                SideState::default(),
                Affine3A::IDENTITY,
                &ForceParams {
                    grip: None,
                    ..rig_params()
                },
                curve,
                &RubbleBodies::default(),
            )
            .settle(
                DT,
                |_| Vec3::ZERO,
                &mut GripElements::for_stations(count, 3),
            );
            report
                .contacts
                .iter()
                .map(|c| c.normal * c.load)
                .sum::<Vec3>()
        };
        // FIXTURE: an off-centre curved hit, then a lower surface whose centroid has
        // clearance but the same normal as the loaded endpoints. Both retain local support.
        for (curve, tolerance) in [
            (
                Bump {
                    amplitude: 0.025,
                    center: 0.658730 - 0.01,
                },
                0.03,
            ),
            (
                Bump {
                    amplitude: -0.15,
                    center: 0.658730,
                },
                0.15,
            ),
        ] {
            let (coarse, fine) = (force(5, &curve), force(400, &curve));
            println!("MEASURED off-centre surface coarse {coarse}, fine {fine}");
            assert!(
                (coarse - fine).length() < tolerance * fine.length(),
                "coarse {coarse}, fine {fine}"
            );
        }
    }

    /// A driven hull crossing a lip must not receive a rearward damping spike. Fixture: one
    /// 2 m pad translated forward (-z) across a 20 cm step, held at y=0.15 m, at 2 m/s.
    /// This force trace isolates the contact law from the hull integrator and gearbox.
    #[test]
    fn forward_step_lip_force_trace() {
        use crate::track::oracle::{BlockField, TerrainBlock};
        use bevy::math::Quat;
        let field = BlockField::new(vec![TerrainBlock::new(
            Vec3::new(0.0, -0.4, -1.0),
            Quat::IDENTITY,
            Vec3::new(4.0, 1.2, 2.0),
        )]);
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        let mut peak = 0.0_f32;
        for z in [
            1.10, 1.02, 1.00, 0.99, 0.98, 0.97, 0.95, 0.90, 0.80, 0.60, 0.40, 0.20, 0.0, -0.2,
            -0.4, -0.6, -0.8, -1.0,
        ] {
            let report = read(
                &input,
                SideState {
                    speed: 2.0,
                    ..Default::default()
                },
                Affine3A::from_translation(Vec3::new(0.0, 0.15, z)),
                &rig_params(),
                &field,
                &RubbleBodies::default(),
            )
            .settle(
                DT,
                |_| Vec3::NEG_Z * 2.0,
                &mut GripElements::for_stations(input.count, 3),
            );
            let force = report.apps.iter().map(|a| a.force.z).sum::<f32>();
            peak = peak.max(force);
            println!("MEASURED lip force hull_z={z:.3} F_z={force:.3} N");
        }
        println!("MEASURED lip peak rearward {peak:.3} N");
        // Fixture ceiling: 2 m of pad, c=100 kN s/m per metre, speed=2 m/s plus elastic
        // load at 5.5 cm penetration; a unit-normal damper cannot exceed that total load.
        assert!(
            peak <= 2.0 * (1e5 * 2.0 + 2e6 * 0.055),
            "rearward spike {peak}"
        );
    }

    /// Flat horizontal ground that states its ground: [`FlatGround`] whose every point is
    /// `ground`.
    struct GroundedFlat {
        surface_y: f32,
        ground: crate::ground_field::ContactGround,
    }
    impl DepthOracle for GroundedFlat {
        fn depth_along(&self, station: Vec3, _out: Vec3, reach: f32) -> f32 {
            (self.surface_y - station.y).min(reach)
        }
    }

    impl ContactOracle for GroundedFlat {
        fn ground_at(&self, _point: Vec3) -> Option<crate::ground_field::ContactGround> {
            Some(self.ground)
        }
        fn contact_along(&self, station: Vec3, out: Vec3, reach: f32) -> TerrainContact {
            FlatGround {
                surface_y: self.surface_y,
            }
            .contact_along(station, out, reach)
        }
    }

    /// One contact pass of the rig's pad, held 5 mm into `oracle`'s flat ground, its hull moving
    /// along −z at `hull_speed`, the way a positive belt speed drives it (the bottom run
    /// runs +z, so its drive direction is −z, `contact_frame`).
    fn grounded_tick(
        oracle: &GroundedFlat,
        state: &mut SideState,
        elems: &mut GripElements,
        hull_speed: f32,
    ) -> SideReport {
        let loop_pts = spring_pad(0.02);
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 25,
            plane_x: 0.0,
            columns: TEST_COLUMNS.into(),
            travel: TravelField { knots: &PAD_TRAVEL },
        };
        let report = read(
            &input,
            *state,
            Affine3A::IDENTITY,
            &rig_params(),
            oracle,
            &RubbleBodies::default(),
        )
        .settle(DT, |_| Vec3::new(0.0, 0.0, -hull_speed), elems);
        *state = report.state;
        report
    }

    /// THE SAME VEHICLE ON TWO GROUNDS COASTS TO REST OVER THE DISTANCES ITS TWO ROLLING
    /// RESISTANCES DERIVE, and takes none at rest. A declutched side (no sprocket force) rolling
    /// with its hull decelerates as one body at `a = c_rr·N/(M + I)` down to the fade band and
    /// decays inside it, so it coasts `d = (v₀² + V²)/(2a)`. The driving feel of every ground and
    /// the coast-down distances the design doc derives rely on it. A law that ignored the
    /// contact's ground, read one ground everywhere, or applied hull drag with the wrong sign
    /// or load fails here. Grip transmits the declutched belt's inertia to the slowing hull.
    ///
    /// FIXTURE DATA: the rig's 2 m pad 5 mm into flat ground, its 500 kg belt, a hull whose weight
    /// is the pad's support load, from 3 m/s, on two grounds of rolling resistance 0.05 and 0.15
    /// (grip 0.9). The allowance is DERIVED: shoes laid without strength slide until they carry the
    /// belt's inertia, and that slide spends part of the energy; and belt and hull each read a grip
    /// one tick old, two ticks of entry travel at most.
    #[test]
    fn the_same_vehicle_coasts_to_rest_over_the_distances_its_ground_derives() {
        let coast = |c_rr: f32| {
            let oracle = GroundedFlat {
                surface_y: 0.0,
                ground: crate::ground_field::ContactGround {
                    grip: 0.9,
                    rolling_resistance: c_rr,
                    elastic_length_m: 0.010,
                },
            };
            let dt = DT;
            let inertia = 500.0; // Fixture reflected belt inertia, kg.
            let v0 = 3.0;
            let mut state = SideState {
                speed: v0,
                ..Default::default()
            };
            let mut elems = GripElements::for_stations(25, 3);
            let mut hull = v0;
            let mut distance = 0.0;
            let mut mass = 0.0;
            // The pad's support load varies from tick to tick as its stations advect, so the
            // derivation reads the mean over the travel, which the resistance's work is done over.
            let mut load_travel = 0.0;
            for tick in 0..20_000 {
                let report = grounded_tick(&oracle, &mut state, &mut elems, hull);
                let load: f32 = report.contacts.iter().map(|c| c.load).sum();
                if tick == 0 {
                    mass = load / crate::track::derive::G;
                }
                let push: f32 = report
                    .contacts
                    .iter()
                    .map(|c| -c.tangential_force().z)
                    .sum();
                let hull_step = push / mass * dt;
                hull += hull_step;
                // The game's belt step (`contact::BeltLoad::of`): the reaction at the hull's
                // stepped velocity, solved against its own slope in belt speed.
                let slope = report.reaction_slope;
                let reaction =
                    report.belt_reaction - slope.under((Vec3::NEG_Z * hull_step, Vec3::ZERO));
                state.speed -= reaction * dt / (inertia + slope.belt * dt);
                state.phase += f64::from(state.speed * dt);
                distance += hull * dt;
                load_travel += load * hull * dt;
                if hull.abs() < 1e-4 && state.speed.abs() < 1e-4 {
                    state.speed = 0.0;
                    let at_rest = grounded_tick(&oracle, &mut state, &mut elems, 0.0);
                    assert!(
                        at_rest
                            .contacts
                            .iter()
                            .all(|c| c.rolling_force == Vec3::ZERO),
                        "a vehicle at rest takes no rolling resistance"
                    );
                    let a = c_rr * (load_travel / distance) / (mass + inertia);
                    // Travel at each tick's closing speed is half a tick's short of the integral.
                    let derived = (v0 * v0 + ROLLING_FADE_SPEED * ROLLING_FADE_SPEED) / (2.0 * a)
                        - 0.5 * v0 * dt;
                    // The share of its mass's slowing the belt needs from grip, and the share of its
                    // speed it leads the hull by to have it from shoes that slide while they are down.
                    let carried = inertia / (mass + inertia);
                    let lead =
                        2.0 * strength_slide_m() * c_rr * carried / (oracle.ground.grip * 2.0);
                    let allowed = lead * carried * derived + 2.0 * v0 * dt;
                    return (distance, derived, allowed);
                }
            }
            panic!("the vehicle on rolling resistance {c_rr} never came to rest");
        };
        let (firm, firm_derived, firm_allowed) = coast(0.05);
        let (soft, soft_derived, soft_allowed) = coast(0.15);
        println!(
            "coast-down: firm {firm:.3} m (derived {firm_derived:.3}), soft {soft:.3} m \
             (derived {soft_derived:.3})"
        );
        for (measured, derived, allowed) in [
            (firm, firm_derived, firm_allowed),
            (soft, soft_derived, soft_allowed),
        ] {
            assert!(
                (measured - derived).abs() < allowed,
                "coasted {measured:.3} m, derived {derived:.3} m within {allowed:.3} m"
            );
        }
    }

    /// A skid may yield the ground, but cannot store its entire travel as a spring.
    /// Drivers stopping or being pushed rely on recoverable travel being bounded by the
    /// ground's resolved elastic length. FIXTURE: locked 2 m pad on shipped mud, 4 m/s entry;
    /// black earth shoved 1.2 m sideways.
    #[test]
    fn ground_reversal_returns_at_most_one_elastic_length() {
        for sideways in [false, true] {
            let ground = crate::ground_types::GroundTypes::load_shipped()
                .get(if sideways { "black earth" } else { "mud" })
                .contact();
            let oracle = GroundedFlat {
                surface_y: 0.0,
                ground,
            };
            let mut state = SideState::default();
            let mut elements = GripElements::for_stations(25, 3);
            let mut velocity = if sideways { 0.6 } else { 4.0 };
            let mut distance = 0.0_f32;
            let mut peak = 0.0_f32;
            let mut reverse = 0.0_f32;
            let mut mass = 0.0;
            for tick in 0..crate::sim_tick::seconds(20) {
                let report = if sideways {
                    let points = spring_pad(0.02);
                    read(
                        &SideInput {
                            loop_pts: &points,
                            count: 25,
                            plane_x: 0.0,
                            columns: TEST_COLUMNS.into(),
                            travel: TravelField { knots: &PAD_TRAVEL },
                        },
                        state,
                        Affine3A::IDENTITY,
                        &rig_params(),
                        &oracle,
                        &RubbleBodies::default(),
                    )
                    .settle(DT, |_| Vec3::X * velocity, &mut elements)
                } else {
                    grounded_tick(&oracle, &mut state, &mut elements, velocity)
                };
                if tick == 0 {
                    mass = report.contacts.iter().map(|c| c.load_elastic).sum::<f32>()
                        / crate::track::derive::G;
                }
                let force: f32 = report
                    .contacts
                    .iter()
                    .map(|c| {
                        if sideways {
                            c.tangential_force().x
                        } else {
                            -c.tangential_force().z
                        }
                    })
                    .sum();
                if !sideways || tick >= crate::sim_tick::seconds(2) {
                    velocity += force / mass * DT;
                }
                distance += velocity * DT;
                peak = peak.max(distance);
                reverse = reverse.min(velocity);
            }
            // FIXTURE rest observation: below 1 mm/s before comparing recovered travel.
            assert!(
                velocity.abs() < 0.001,
                "the pad must stop before its rebound is read"
            );
            let rollback = peak - distance;
            println!(
                "MEASURED fixed pad sideways={sideways}: peak={peak:.6} m rollback={rollback:.6} m reverse={reverse:.6} m/s"
            );
            let step = rig_params()
                .grip
                .expect("the rig runs grip")
                .step_shear_per_grip_m(DT);
            let k = ground.elastic_length_m.max(ground.grip * step);
            // FIXTURE observation precision: f32 position accumulation permits 0.01% of K.
            assert!(
                rollback <= k * 1.0001,
                "yielded ground returned a skid as a spring: {rollback} m"
            );
        }
    }

    /// One patch of `bearing` at the side's weight, sliding at `slip` (m/s, force convention) in
    /// the ground plane, its belt along z.
    fn sliding<'a>(bearing: &'a Bearing, grip: &GripParams, slip: Vec3) -> ColumnContact<'a> {
        ColumnContact {
            load: grip.side_weight,
            load_elastic: grip.side_weight,
            long_dir: Vec3::Z,
            lat_dir: Vec3::X,
            slip_long: slip.z,
            slip_lat: -slip.x,
            ..ColumnContact::resting(bearing)
        }
    }

    /// A shoe starts with no grip when it is laid, gains it by sliding, whatever the direction, and
    /// never loses it while it is down; its force never passes the strength reached, and at that
    /// strength it has none to spare. What the ground gives back is no slide: turning round first
    /// unwinds the strain, two elastic lengths of it, and a wobble inside one gains nothing. Every
    /// bend, launch, stop and park relies on it. Mutants: strength from the displacement (falls on
    /// the way back), from the time down (rises on a still shoe), from all travel (rises under the
    /// wobble), or granted at once. FIXTURE: one patch at the side's weight on ground of friction
    /// 0.5, still, slid out, still, back, then across, a fifth of the strength slide each time, then
    /// wobbled by half its elastic length.
    #[test]
    fn a_shoe_gains_grip_by_sliding_and_never_loses_it_while_down() {
        let grip = rig_params().grip.expect("the rig runs grip");
        let ground = Bearing::fixture(Vec3::Y, 0.5, 0.010);
        let mut elements = GripElements::for_stations(1, 3);
        let mut slide = |slip: Vec3| {
            let patch = sliding(&ground, &grip, slip);
            let given = update_grip_elements(&[patch], &[], &mut elements, &grip, DT, 3)[0];
            (given, elements.slid[0])
        };
        let strength = |slid: f32| Strength::at(slid, strength_slide_m()).share;
        let elastic = |slid: f32| 0.010 * strength(slid);
        let (ticks, travel) = (8_u8, 0.2 * strength_slide_m());
        let speed = travel / (f32::from(ticks) * DT);
        // Resolution: f32 sums over a leg's ticks.
        let rounding = 1e-6 * strength_slide_m();
        let mut slid = 0.0;
        // Each leg with the elastic lengths it unwinds before it slides, none where it turns across.
        for (leg, unwinds) in [
            (Vec3::ZERO, Some(0.0)),
            (Vec3::Z, Some(0.0)),
            (Vec3::ZERO, Some(0.0)),
            (Vec3::NEG_Z, Some(2.0)),
            (Vec3::X, None),
        ] {
            let started = slid;
            let mut given = ContactGrip::default();
            for _ in 0..ticks {
                let before = slid;
                (given, slid) = slide(leg * speed);
                assert!(slid >= before, "a shoe that is down loses no strength");
                assert!(given.g.length() <= strength(slid) * (1.0 + 4.0 * f32::EPSILON));
            }
            if let Some(lengths) = unwinds {
                let gained = leg.length() * travel - lengths * elastic(started);
                assert!(
                    (slid - started - gained).abs() < rounding,
                    "the leg {leg} added {} m of slide, not {gained}",
                    slid - started
                );
            }
            if leg != Vec3::ZERO {
                assert!(slid > started, "a sliding shoe gains strength");
                assert!(
                    given.slides,
                    "a leg past the elastic length ends in a slide"
                );
                assert!((given.g.length() - strength(slid)).abs() < 1e-5);
            }
        }
        let wobble = Vec3::X * (0.5 * elastic(slid) / DT);
        let before = slid;
        for _ in 0..ticks {
            slide(-wobble);
            (_, slid) = slide(wobble);
        }
        assert!(
            (slid - before).abs() < rounding,
            "a wobble the ground gives back added {} m of slide",
            slid - before
        );
    }

    /// Each patch gives the strength its shoe's slide has reached on what it bears on, by that
    /// row of the grip data, also where one shoe stands half on ground and half on standing
    /// construction or another hull, such as a wall's stub or a kerb. A solid that took the ground's
    /// row, or a ground patch that borrowed the solid's, fails while the rows differ. FIXTURE:
    /// patches of friction 0.5 laid the tick before, moved twice the step's elastic length in one
    /// tick.
    #[test]
    fn each_patch_gives_the_strength_of_what_it_bears_on() {
        let grip = rig_params().grip.expect("the rig runs grip");
        let travel = 2.0 * 0.5 * grip.step_shear_per_grip_m(DT);
        let over = &grip_law().strength_slide_m;
        let ground = Bearing::fixture(Vec3::Y, 0.5, 0.0);
        let solid = Bearing {
            collider: Some(Entity::PLACEHOLDER),
            ..Bearing::fixture(Vec3::Y, 0.5, 0.0)
        };
        for bearings in [vec![&solid], vec![&ground], vec![&ground, &solid]] {
            let patches: Vec<_> = (bearings.iter())
                .map(|bearing| sliding(bearing, &grip, Vec3::X * (travel / DT)))
                .collect();
            let mut elements = GripElements::for_stations(1, 3);
            let given = update_grip_elements(&patches, &[], &mut elements, &grip, DT, 3);
            for (bearing, given) in bearings.iter().zip(given) {
                let row = match bearing.collider {
                    None => &over.ground,
                    Some(_) => &over.solid,
                };
                let (given, expected) = (
                    given.g.length(),
                    Strength::at(elements.slid[0], row.value).share,
                );
                assert!(
                    (given - expected).abs() < 1e-5,
                    "a patch gave {given} of its budget, not {expected}"
                );
            }
        }
    }

    /// The slope handed to the belt's implicit solve is the force's own derivative against slip,
    /// the strength a slide adds included; the belts would otherwise chase a reaction that grows
    /// under them. Dropping either term of the strength's growth, through the strain's length or
    /// through the cap, fails. FIXTURE: one patch on ground of friction 0.5 under slip across both
    /// axes: just laid, half way to strength, held inside its elastic length, pulled back, and
    /// holding on a new plane with strain stored across an edge.
    #[test]
    fn a_patchs_slope_is_its_forces_derivative_while_its_strength_grows() {
        let grip = rig_params().grip.expect("the rig runs grip");
        let ground = Bearing::fixture(Vec3::Y, 0.5, 0.010);
        let elastic = 0.010_f32.max(0.5 * grip.step_shear_per_grip_m(DT));
        let half = std::f32::consts::LN_2 * strength_slide_m();
        for (label, strain, slid, slip) in [
            ("just laid", Vec3::ZERO, 0.0, Vec3::new(0.3, 0.0, 0.4)),
            (
                "sliding",
                Vec3::X * elastic / 2.0,
                half,
                Vec3::new(0.3, 0.0, 0.4),
            ),
            (
                "held",
                Vec3::Z * elastic / 8.0,
                half,
                Vec3::new(0.01, 0.0, 0.02),
            ),
            (
                "pulled back",
                Vec3::Z * elastic / 2.0,
                half,
                Vec3::new(0.3, 0.0, -0.4),
            ),
            (
                "over an edge",
                Vec3::new(0.0, 0.40, 0.35) * elastic,
                half,
                Vec3::new(0.0, 0.0, 0.01),
            ),
        ] {
            let given = |slip: Vec3| {
                let mut elements = GripElements::for_stations(1, 3);
                (elements.strain[0], elements.slid[0]) = (strain, slid);
                let patch = sliding(&ground, &grip, slip);
                update_grip_elements(&[patch], &[], &mut elements, &grip, DT, 3)[0]
            };
            let slope = given(slip).slope;
            let step = 1e-2 * slip.length();
            for axis in [Vec3::X, Vec3::Z] {
                let rise = given(slip + axis * step).g.x - given(slip - axis * step).g.x;
                let measured = rise / (2.0 * step);
                assert!(
                    (slope.dot(axis) - measured).abs() < 0.005 * slope.length(),
                    "{label} along {axis}: slope {} against the force's {measured}",
                    slope.dot(axis)
                );
            }
        }
    }

    /// The ground lets a wide bend through: a track's turning resistance falls as the bend widens,
    /// from about a full skid's on the spot to a small share once a shoe slides much less than the
    /// strength slide while it is down. Drivers rely on it to hold a bend without the steering
    /// eating the engine. A law that gives every sliding shoe its whole grip gives every bend the
    /// skid's resistance and fails. FIXTURE: a 4.27 m pad on gravel, its belt keeping pace with its
    /// middle at 2 m/s round a centre at the pad's side, from half a tread away outward.
    /// DERIVED: at radius R a shoe slides at most L²/4R before it lifts, and no strength passes
    /// slide over strength slide, so no share of the skid's moment passes the ratio of the two. On
    /// the spot the shoes just laid at the pad's end cost the moment that ratio's inverse; the
    /// allowance is as much again, for the strain turning over under the pad's middle.
    #[test]
    fn turning_resistance_falls_as_the_bend_widens() {
        let oracle = GroundedFlat {
            surface_y: 0.0,
            ground: crate::ground_types::GroundTypes::load_shipped()
                .get("gravel")
                .contact(),
        };
        let (length, half) = (4.27_f32, 4.27 / 2.0);
        let (low, high) = (0.02 + PAD_TRAVEL[0].1, 0.52 + PAD_TRAVEL[0].1);
        let points = vec![
            Vec2::new(-half, low),
            Vec2::new(half, low),
            Vec2::new(half, high),
            Vec2::new(-half, high),
            Vec2::new(-half, low),
        ];
        // The turning moment over a whole skid's, which every shoe sliding at μN gives.
        let share = |radius: f32| {
            let speed = 2.0;
            let mut state = SideState {
                speed: -speed,
                ..Default::default()
            };
            let mut elements = GripElements::for_stations(50, 3);
            let (mut moment, mut skid) = (0.0, 0.0);
            for tick in 0..crate::sim_tick::seconds(15) {
                let report = read(
                    &SideInput {
                        loop_pts: &points,
                        count: 50,
                        plane_x: 0.0,
                        columns: TEST_COLUMNS.into(),
                        travel: TravelField { knots: &PAD_TRAVEL },
                    },
                    state,
                    Affine3A::IDENTITY,
                    &rig_params(),
                    &oracle,
                    &RubbleBodies::default(),
                )
                .settle(
                    DT,
                    |p| Vec3::Y.cross(p - Vec3::X * radius) * (speed / radius),
                    &mut elements,
                );
                state.phase += f64::from(state.speed * DT);
                // Every shoe laid at the start has gone round once.
                if tick >= crate::sim_tick::seconds(10) {
                    for c in &report.contacts {
                        moment -= c.point.cross(c.traction).y;
                        skid += c.mu * c.load_elastic * c.point.z.abs();
                    }
                }
            }
            moment / skid
        };
        let strength_slide = strength_slide_m();
        let on_the_spot = 1.4;
        let slide_at = |radius: f32| length * length / (4.0 * radius);
        let mut previous = share(on_the_spot);
        let least = 1.0 - 2.0 * strength_slide / slide_at(on_the_spot);
        assert!(
            (least..=1.0).contains(&previous),
            "a turn on the spot met {previous} of a full skid, not {least} of it"
        );
        for tenths in [20.0, 10.0, 5.0, 2.0, 1.0] {
            let radius = length * length / (4.0 * strength_slide * tenths / 10.0);
            let turning = share(radius);
            println!(
                "MEASURED turning at R {radius:.1} m, shoes sliding {:.3} m: {turning:.3} of a skid",
                slide_at(radius)
            );
            assert!(turning < previous, "a wider bend met more resistance");
            assert!(turning <= slide_at(radius) / strength_slide);
            previous = turning;
        }
        assert!(previous > 0.0, "the ground still resists a wide bend");
    }

    /// Every ground supplies mu*N to shoes sliding steadily, whichever way they slide and at either
    /// fixture load. Drivers must get no area or track-material multiplier on terrain, and a skid,
    /// a wheelspin and a side slip one grip. A strength read from one axis, or from the displacement
    /// rather than the distance, fails. Fixture: a pad laid fresh and slid 8 m, full/half pressure.
    #[test]
    fn every_ground_delivers_its_grip_times_load_at_both_pressures() {
        for (name, ground) in crate::ground_types::GroundTypes::load_shipped().types {
            for scale in [1.0, 0.5] {
                let mut params = rig_params();
                params.support_stiffness_per_m *= scale;
                params.grip.as_mut().unwrap().nominal_pressure_kpa *= scale;
                // Deliberately unrelated track coefficient: it belongs only to solid recipients.
                params.grip.as_mut().unwrap().track = crate::substances::contact_friction(0.01);
                let oracle = GroundedFlat {
                    surface_y: 0.0,
                    ground: ground.contact(),
                };
                let loop_pts = spring_pad(0.02);
                let input = SideInput {
                    loop_pts: &loop_pts,
                    count: 25,
                    plane_x: 0.0,
                    columns: TEST_COLUMNS.into(),
                    travel: TravelField { knots: &PAD_TRAVEL },
                };
                for direction in [Vec3::X, Vec3::Z, Vec3::new(0.6, 0.0, -0.8)] {
                    let mut elements = GripElements::for_stations(input.count, 3);
                    let mut report = SideReport::default();
                    for _ in 0..crate::sim_tick::seconds(4) {
                        report = read(
                            &input,
                            SideState::default(),
                            Affine3A::IDENTITY,
                            &params,
                            &oracle,
                            &RubbleBodies::default(),
                        )
                        .settle(DT, |_| direction * 2.0, &mut elements);
                    }
                    assert!(!report.contacts.is_empty());
                    let load: f32 = report.contacts.iter().map(|c| c.load_elastic).sum();
                    let pull: Vec3 = report.contacts.iter().map(|c| c.traction).sum();
                    assert!(
                        (pull + direction * (ground.grip.value * load)).length() < load * 1e-5,
                        "{name} scale={scale} {direction}"
                    );
                    assert!(report.contacts.iter().all(|c| c.mu == ground.grip.value));
                }
            }
        }
    }

    /// Below atan(mu), a braked fixture on shoes just laid slides until they hold it, then stops and
    /// stays, its belts wobbling at half the tick rate as the support solver leaves them; above it
    /// gravity exceeds every contact's capacity and sliding accelerates. A parked tank relies on
    /// it. Mutants: a strength that fades at rest or under a wobble, a plastic flow below the
    /// strength reached (either creeps); a strength short of mu*N below the limit (never stops).
    /// Fixture mass follows the normal support at full/half pressure; the pad is constrained to a
    /// plane and its belts turn back and forth at 1 mm/s.
    #[test]
    fn every_ground_holds_below_its_slope_limit_and_slides_above_at_both_pressures() {
        let dt = DT; // Fixture fixed step, matching the shipped contact integration.
        for (name, ground) in crate::ground_types::GroundTypes::load_shipped().types {
            for scale in [1.0, 0.5] {
                for sign in [-1.0, 1.0] {
                    let limit = ground.grip.value.atan();
                    if limit == 0.0 && sign < 0.0 {
                        continue; // Zero grip has no positive holding-slope interval.
                    }
                    let margin = if sign < 0.0 {
                        limit / 2.0
                    } else {
                        (std::f32::consts::FRAC_PI_2 - limit) / 2.0
                    };
                    let angle = limit + sign * 1.0_f32.to_radians().min(margin);
                    let mut params = rig_params();
                    params.support_stiffness_per_m *= scale * angle.cos();
                    let oracle = GroundedFlat {
                        surface_y: 0.0,
                        ground: ground.contact(),
                    };
                    let loop_pts = spring_pad(0.02);
                    let input = SideInput {
                        loop_pts: &loop_pts,
                        count: 25,
                        plane_x: 0.0,
                        columns: TEST_COLUMNS.into(),
                        travel: TravelField { knots: &PAD_TRAVEL },
                    };
                    let pieces = RubbleBodies::default();
                    let mut elements = GripElements::for_stations(input.count, 3);
                    let first = read(
                        &input,
                        SideState::default(),
                        Affine3A::IDENTITY,
                        &params,
                        &oracle,
                        &pieces,
                    )
                    .settle(dt, |_| Vec3::ZERO, &mut elements);
                    let normal: f32 = first.contacts.iter().map(|c| c.load_elastic).sum();
                    let mass = normal / (crate::track::derive::G * angle.cos());
                    let width = TEST_COLUMNS[2].0 - TEST_COLUMNS[0].0;
                    let length = 2.0; // Fixture bottom run.
                    let grip = params.grip.as_mut().unwrap();
                    grip.side_weight = mass * crate::track::derive::G;
                    grip.nominal_pressure_kpa =
                        2.0 * grip.side_weight / (2.0 * width * length) / 1000.0;
                    let shear = oracle
                        .ground
                        .elastic_length_m
                        .max(ground.grip.value * grip.step_shear_per_grip_m(dt));
                    let pull = mass * crate::track::derive::G * angle.sin();
                    let capacity = ground.grip.value * normal;
                    assert_eq!(pull > capacity, sign > 0.0);
                    // Fixture: nonzero entry energy mu*m*g*K/32 exercises arrest before parking.
                    let (mut velocity, mut distance, mut late_distance) = (
                        0.25 * (ground.grip.value * crate::track::derive::G * shear).sqrt(),
                        0.0_f32,
                        0.0_f32,
                    );
                    let mut late_speed = 0.0_f32;
                    for tick in 0..crate::sim_tick::seconds(60) {
                        let wobble = if tick % 2 == 0 { 0.001 } else { -0.001 };
                        let report = read(
                            &input,
                            SideState {
                                speed: wobble,
                                ..SideState::default()
                            },
                            Affine3A::IDENTITY,
                            &params,
                            &oracle,
                            &pieces,
                        )
                        .settle(dt, |_| Vec3::X * velocity, &mut elements);
                        let resistance: f32 = report.apps.iter().map(|a| a.force.x).sum();
                        velocity += (pull + resistance) / mass * dt;
                        distance += velocity * dt;
                        if tick >= crate::sim_tick::seconds(30) {
                            late_distance += velocity * dt;
                            late_speed = late_speed.max(velocity.abs());
                        }
                    }
                    // Resolution: f32 force summation leaves at most this relative residual; one
                    // minute of it bounds the velocity, and a thousandth of the elastic length the
                    // travel its strain rounds away in half a minute.
                    let roundoff_speed = capacity / mass * 1e-5 * 60.0;
                    if sign < 0.0 {
                        assert!(
                            late_speed < roundoff_speed,
                            "{name} scale={scale} speed={late_speed}"
                        );
                        assert!(late_distance.abs() < shear * 1e-3, "{name} creeps");
                    } else {
                        let minimum_speed = (pull - capacity) / mass * 60.0;
                        assert!(
                            velocity >= minimum_speed * (1.0 - 1e-4),
                            "{name} must slide"
                        );
                    }
                    println!(
                        "MEASURED fixed-pad slope {name} pressure_scale={scale} above={} angle_deg={:.4} settle_m={distance:.7} late_travel_m={late_distance:.7} speed_m_s={velocity:.7}",
                        sign > 0.0,
                        angle.to_degrees()
                    );
                }
            }
        }
    }

    /// Rolling follows hull travel, not belt spin; grip alone reacts on the belt. A spinning
    /// stationary rig and a coasting hull therefore read different rolling loads. The rolling
    /// budget reads neither: `r N` against forward travel, unfaded, which the Driver prices a gear
    /// against once it moves the hull past the fade. Mutants: a faded budget reads none at rest;
    /// one signed by travel reads backward travel as pushing. Fixture pad.
    #[test]
    fn rolling_reads_hull_motion_independently_of_belt_spin() {
        let ground = crate::ground_field::ContactGround {
            grip: 0.9,
            rolling_resistance: 0.1,
            elastic_length_m: 0.010,
        };
        let oracle = GroundedFlat {
            surface_y: 0.0,
            ground,
        };
        for belt_speed in [-2.0, 0.0, 2.0] {
            for hull_speed in [-ROLLING_FADE_SPEED, 0.0, ROLLING_FADE_SPEED] {
                let mut state = SideState {
                    speed: belt_speed,
                    ..Default::default()
                };
                let report = grounded_tick(
                    &oracle,
                    &mut state,
                    &mut GripElements::for_stations(25, 3),
                    hull_speed,
                );
                let load: f32 = report.contacts.iter().map(|c| c.load).sum();
                let expected = ground.rolling_resistance * load * (hull_speed / ROLLING_FADE_SPEED);
                let rolling: f32 = report.contacts.iter().map(|c| c.rolling_force.z).sum();
                assert!((rolling - expected).abs() < load * 1e-6);
                let budget = ground.rolling_resistance * load;
                assert!((report.rolling_budget.z - budget).abs() < load * 1e-6);
                let reaction: f32 = report.contacts.iter().map(|c| c.f_long).sum();
                assert_eq!(report.belt_reaction, reaction);
                let hull_force: f32 = report.apps.iter().map(|a| -a.force.z).sum();
                assert!((hull_force - (reaction - expected)).abs() < load * 1e-6);
            }
        }
    }

    /// Pressure-dependent drag is read by the contact pass and by the Driver from the same
    /// spawn pressure; changing patch stiffness cannot change that pressure. Fixture pad.
    #[test]
    fn pressure_drag_reaches_both_contacts_and_driver() {
        let hard = rigid_rolling_resistance();
        let reference = rolling_reference_kpa();
        for (name, ground) in crate::ground_types::GroundTypes::load_shipped().types {
            let mut previous = hard;
            for pressure in [reference / 2.0, reference, reference * 2.0] {
                let expected =
                    hard + (ground.rolling_resistance.value - hard) * pressure / reference;
                let mut params = rig_params();
                params.grip.as_mut().unwrap().nominal_pressure_kpa = pressure;
                let oracle = GroundedFlat {
                    surface_y: 0.0,
                    ground: ground.contact(),
                };
                let surface = surface_under(
                    params.grip,
                    None,
                    Vec3::ZERO,
                    &oracle,
                    &RubbleBodies::default(),
                );
                assert_eq!(surface.rolling, expected, "{name}");
                assert!(surface.rolling >= previous);
                let loop_pts = spring_pad(0.02);
                let input = SideInput {
                    loop_pts: &loop_pts,
                    count: 25,
                    plane_x: 0.0,
                    columns: TEST_COLUMNS.into(),
                    travel: TravelField { knots: &PAD_TRAVEL },
                };
                let report = read(
                    &input,
                    SideState {
                        speed: ROLLING_FADE_SPEED,
                        ..Default::default()
                    },
                    Affine3A::IDENTITY,
                    &params,
                    &oracle,
                    &RubbleBodies::default(),
                )
                .settle(
                    DT,
                    |_| Vec3::NEG_Z * ROLLING_FADE_SPEED,
                    &mut GripElements::for_stations(input.count, 3),
                );
                let normal: f32 = report.contacts.iter().map(|c| c.load).sum();
                assert!(normal > 0.0);
                let rolling: f32 = report.contacts.iter().map(|c| c.rolling_force.z).sum();
                assert!((rolling - expected * normal).abs() < normal * 1e-6);
                let grip_reaction: f32 = report.contacts.iter().map(|c| c.f_long).sum();
                assert_eq!(
                    report.belt_reaction, grip_reaction,
                    "rolling must not directly load the belt"
                );
                let emitted: Vec3 = report.apps.iter().map(|a| a.force).sum();
                let reconstructed: Vec3 = report
                    .contacts
                    .iter()
                    .map(|c| c.normal * c.load + c.tangential_force())
                    .sum();
                assert!((emitted - reconstructed).length() < normal * 1e-6);
                previous = surface.rolling;
            }
        }
        for pressure in [0.0, reference / 2.0, reference * 10.0] {
            assert_eq!(ground_rolling_resistance(hard, pressure), hard);
        }
        // Fixture heavy ground: r=hard+.2 at reference, mu=hard+.3. DERIVED threshold from r(p)=mu;
        // at twice the threshold drag exceeds grip, so no engine can leave the rolling fade.
        let (rolling, mu) = (hard + 0.2, hard + 0.3);
        let threshold = reference * (mu - hard) / (rolling - hard);
        assert!(ground_rolling_resistance(rolling, threshold / 2.0) < mu);
        assert!(ground_rolling_resistance(rolling, threshold * 2.0) > mu);
    }

    /// The shear law reads strain against the ground's elastic length, floored at μ times the
    /// step's resolved length, whatever strength the shoe has reached. Drivers rely on it for where
    /// sticking ends on each ground, the tick for the shortest length it resolves on rigid ground
    /// and for a stiffness it was sized for. An elastic length that did not shorten with the
    /// strength would soften a shoe laid lately. Fixture displacements stay inside the elastic
    /// length, so the readout cannot saturate; fixture grounds store 10 mm and none.
    #[test]
    fn recoverable_shear_reads_effective_compliance_in_the_force_pass() {
        let laid_lately = strength_slide_m();
        for (share, elastic_length_m, slid) in [
            (0.125, 0.010, f32::INFINITY),
            (0.25, 0.010, f32::INFINITY),
            (0.25, 0.0, f32::INFINITY),
            (0.25, 0.010, laid_lately),
        ] {
            let oracle = GroundedFlat {
                surface_y: 0.0,
                ground: crate::ground_field::ContactGround {
                    grip: 0.5,
                    rolling_resistance: rigid_rolling_resistance(),
                    elastic_length_m,
                },
            };
            let step = rig_params()
                .grip
                .expect("the rig runs grip")
                .step_shear_per_grip_m(DT);
            let shear = elastic_length_m.max(oracle.ground.grip * step);
            let loop_pts = spring_pad(0.02);
            let input = SideInput {
                loop_pts: &loop_pts,
                count: 25,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots: &PAD_TRAVEL },
            };
            let mut elements = GripElements::for_stations(input.count, 3);
            elements.strain.fill(Vec3::X * (shear * share));
            elements.slid.fill(slid);
            let report = read(
                &input,
                SideState::default(),
                Affine3A::IDENTITY,
                &rig_params(),
                &oracle,
                &RubbleBodies::default(),
            )
            .settle(DT, |_| Vec3::ZERO, &mut elements);
            assert!(!report.contacts.is_empty());
            for c in report.contacts {
                assert!(
                    (c.f_lat.abs() / (c.load_elastic * oracle.ground.grip) - share).abs() < 1e-6
                );
            }
        }
    }

    /// At the step's resolved elastic length the hull's grip mode settles without alternating
    /// sign tick after tick (it may overshoot once). A tank parked on ground that stores no shear
    /// (paving, a structure) relies on it: a shorter floor, or one that leaves out the hull's
    /// coupling, rings at half the tick rate. FIXTURE: the rig pad on rigid ground under a hull
    /// of coupling 2 (its footprint moves at twice a point mass's rate), kicked sideways at a
    /// tenth of the elastic speed scale so the strain stays inside the elastic length.
    #[test]
    fn the_step_shear_length_leaves_no_half_rate_ringing() {
        let dt = DT;
        for mu in [0.3, 0.9] {
            let oracle = GroundedFlat {
                surface_y: 0.0,
                ground: crate::ground_field::ContactGround {
                    grip: mu,
                    rolling_resistance: 0.0,
                    elastic_length_m: 0.0,
                },
            };
            let mut params = rig_params();
            let grip = params.grip.as_mut().expect("the rig runs grip");
            grip.hull_coupling = 2.0;
            let coupling = grip.hull_coupling;
            let shear = mu * grip.step_shear_per_grip_m(dt);
            let points = spring_pad(0.02);
            let input = SideInput {
                loop_pts: &points,
                count: 25,
                plane_x: 0.0,
                columns: TEST_COLUMNS.into(),
                travel: TravelField { knots: &PAD_TRAVEL },
            };
            let mut elements = standing(input.count, 3);
            let kick = 0.1 * (mu * crate::track::derive::G * shear).sqrt();
            let (mut velocity, mut mass, mut history) = (kick, 0.0, Vec::new());
            for tick in 0..crate::sim_tick::seconds(1) {
                let report = read(
                    &input,
                    SideState::default(),
                    Affine3A::IDENTITY,
                    &params,
                    &oracle,
                    &RubbleBodies::default(),
                )
                .settle(dt, |_| Vec3::X * velocity, &mut elements);
                if tick == 0 {
                    mass = report.contacts.iter().map(|c| c.load_elastic).sum::<f32>()
                        / crate::track::derive::G;
                }
                let force: f32 = report.contacts.iter().map(|c| c.tangential_force().x).sum();
                velocity += coupling * force / mass * dt;
                history.push(velocity);
            }
            // FIXTURE observation floor: f32 residue far below the kick is not motion.
            let moving = |v: f32| v.abs() > kick * 1e-4;
            let reversals = history
                .windows(3)
                .filter(|w| w.iter().all(|v| moving(*v)) && w[0] * w[1] < 0.0 && w[1] * w[2] < 0.0)
                .count();
            println!("MEASURED step-floor kick mu={mu}: velocity {history:?}");
            assert_eq!(
                reversals, 0,
                "mu={mu}: the grip mode alternates tick to tick"
            );
            assert!(!moving(velocity), "mu={mu}: the grip mode does not settle");
        }
    }

    /// A curb patch must not erase the loaded flat patch's longitudinal shear. Contact
    /// enumeration is geometry bookkeeping, not a choice of constitutive plane.
    #[test]
    fn shared_strain_is_independent_of_patch_order() {
        fn patch(bearing: &Bearing, load: f32) -> ColumnContact<'_> {
            ColumnContact {
                load,
                load_elastic: load,
                long_dir: Vec3::X,
                lat_dir: bearing.normal.cross(Vec3::X),
                ..ColumnContact::resting(bearing)
            }
        }
        let grip = GripParams {
            side_weight: 1000.0,
            ..rig_params().grip.expect("the rig runs grip")
        };
        let mut results = Vec::new();
        for normals in [
            [(Vec3::Z, 1.0), (Vec3::Y, 1000.0)],
            [(Vec3::Y, 1000.0), (Vec3::Z, 1.0)],
        ] {
            // FIXTURE friction and ground elastic length (m).
            let bearings = normals.map(|(normal, _)| Bearing::fixture(normal, 0.5, 0.025));
            let cols = [0, 1].map(|i| patch(&bearings[i], normals[i].1));
            let mut elements = standing(1, 3);
            elements.strain[0] = Vec3::Z * 0.02; // FIXTURE elastic displacement.
            let g = update_grip_elements(&cols, &[], &mut elements, &grip, DT, 3);
            let flat = normals.iter().position(|(n, _)| *n == Vec3::Y).unwrap();
            results.push(g[flat].g);
        }
        assert_eq!(results[0], results[1]);
        assert!(results[0].length() > 0.0);
    }

    /// Exact capacity is no reserve: a patch whose stored shear sits at its elastic length, with no
    /// slip, carries its whole budget with none to spare, so it slides and its side reports no
    /// [`SideReport::grip_reserve`], which a pass needs to find its tank at rest
    /// (`track::contact`, Settle). Below its elastic length it holds. FIXTURE: one patch at
    /// the side's weight with a unit elastic length along the belt, its stored shear at that length
    /// and at half of it.
    #[test]
    fn a_patch_at_its_whole_budget_has_none_to_spare() {
        let grip = rig_params().grip.expect("the rig runs grip");
        let bearing = Bearing::fixture(Vec3::Y, 0.5, 1.0);
        let patch = || ColumnContact {
            load: grip.side_weight,
            load_elastic: grip.side_weight,
            long_dir: Vec3::Z,
            lat_dir: Vec3::X,
            ..ColumnContact::resting(&bearing)
        };
        let slides = |stored: f32| {
            let mut elements = standing(1, 1);
            elements.strain[0] = Vec3::Z * stored;
            update_grip_elements(&[patch()], &[], &mut elements, &grip, DT, 1)[0].slides
        };
        assert!(
            slides(1.0),
            "a patch at its whole budget slides, with none to spare"
        );
        assert!(!slides(0.5), "a patch below its budget holds");
    }
}

#[cfg(test)]
mod resolution_tests {
    use super::*;
    /// Contact slabs require the full physical width; linear pressure requires its first two
    /// lateral moments. Moving a Simpson node or shrinking the bounds breaks this.
    #[test]
    fn quadrature_preserves_shoe_bounds_and_linear_pressure_moments() {
        // Fixture: biased shoe interval and linear lateral pressure.
        let (lo, hi, a, b) = (-0.3_f32, 0.5_f32, 2.0_f32, 0.5_f32);
        let center = (lo + hi) / 2.0;
        let columns = LateralColumns::from([(lo, 1.0 / 6.0), (center, 2.0 / 3.0), (hi, 1.0 / 6.0)]);
        assert_eq!(columns.bounds(), (lo, hi));
        let force: f32 = columns.samples().iter().map(|(x, w)| w * (a + b * x)).sum();
        let moment: f32 = columns
            .samples()
            .iter()
            .map(|(x, w)| w * x * (a + b * x))
            .sum();
        assert!((force - (a + b * center)).abs() < 1e-6);
        assert!(
            (moment - (a * center + b * (center * center + (hi - lo).powi(2) / 12.0))).abs() < 1e-6
        );
    }
}
