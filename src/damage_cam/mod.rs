//! The damage cam's record: [`PenetrationReport`], one per (shot, struck tank).
//!
//! The report is plain serde data — no entities, handles or meshes — so any source can fill it (a
//! hand-authored RON clip, or [`record`] reading a shot the sim resolved). It does not ride the
//! wire itself: [`wire`] carries it as indices and quanta, and [`delivery`] hands each recipient
//! its own.
//!
//! The record carries no geometry. It holds the shot's inputs (round, origin, shooter, struck
//! vehicle, every servo's angle), the struck tank's state at the shot (what each component's pool
//! held, so a part already lost reads zero), and the authority's outcome against that one tank
//! (path, verdict, how the round's flight ended, dose and fate per component), every volume named.
//! A component's shape is the tank asset's, resolved by name and posed by the record's servo angles
//! ([`shapes`]).
//!
//! Frame: hull-local — origin at the hull root node, the glb's axes (`-Z` forward, `+Y` up, `+X`
//! right). Units: metres for positions, unit vectors for directions, seconds for `t` measured from
//! first contact (the approach is negative), degrees for angles, millimetres for armour, joules
//! for what a field carries, kilograms and metres per second for the
//! projectile, HP points before conversion for a box's dose ([`BoxDose`]), whole HP points
//! for a pool's size, and pool units (`ballistics::POOL_UNITS_PER_HP` per point) for what a pool
//! held and what the shot took: the sim's own figures, never rounded to points. Every view rounds
//! them the one way ([`crate::ballistics::shown_points`]).
//! `synthetic` marks a report whose numbers were authored, not simulated; [`wire`] never sends one.

pub(crate) mod delivery;
pub(crate) mod hits;
pub mod pen_cam;
pub mod record;
pub(crate) mod recorder;
pub mod shapes;
mod validation;
pub(crate) mod wire;
pub use validation::{ReportLoadError, ValidationError};

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The pen cam's verdict on a whole shot against one tank, read from the path the authority
/// resolved: its crossings, its bounces and the shown HP points they took from the tank's
/// components ([`PathStep::Dosed`]). The first variant whose rule holds is the verdict, in
/// declaration order. A pen cam exists only for a hit on a player's tank.
///
/// Armour is a volume that is neither a component (an hp pool) nor external armour
/// ([`crate::spec::VolumeSpec::External`]): perforating a skirt or a road wheel is not perforating
/// the tank, and crossing a component is a dose, not a perforation.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotVerdict {
    /// The round perforated armour, whatever happened after: it stopped in a far plate, left the
    /// tank, or cost no HP.
    Penetration,
    /// No penetration, and a component shows a lost HP point: its dose from the line, the spall
    /// cones and a bounce's shock took its pool past a whole point ([`PathStep::Dosed`]). An
    /// exposed component, or a barrel clipped on the way into armour.
    Damaged,
    /// No penetration, no shown HP point lost, and the round bounced away.
    Ricochet,
    /// Everything else: stopped by armour or external armour, or through external armour alone
    /// and flown on.
    NonPen,
}

/// One event of a shot's path, as the verdict reads it. Crossings and bounces are in path order;
/// [`Self::Dosed`]'s place among them is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStep {
    /// Deflected off a face without entering it.
    Bounce,
    /// The game's damage model ended the round at a contact, including a face that held it.
    Stopped,
    /// Entered the material: `perforated_armour` when the whole round came out of an armour volume,
    /// `rested` when it came to rest inside this crossing.
    Crossing {
        perforated_armour: bool,
        rested: bool,
    },
    /// A component of the struck tank shows a lost HP point to the shot: one of the shot's settles
    /// of its pool ([`crate::ballistics::ShotDose`]) took it past a whole point, as every view
    /// shows a pool ([`BoxDose::shown_lost`]). A dose that leaves every shown point in place is
    /// kept in the pool, shows nothing, and is not this step.
    Dosed,
}

impl ShotVerdict {
    /// The verdict a path earns, or `None` when it opens no pen cam: no event at all (a ground
    /// hit).
    pub fn of_path(steps: &[PathStep]) -> Option<Self> {
        if steps.is_empty() {
            return None;
        }
        let perforated = steps.iter().any(|step| {
            matches!(
                step,
                PathStep::Crossing {
                    perforated_armour: true,
                    ..
                }
            )
        });
        let rested = steps.contains(&PathStep::Stopped)
            || steps
                .iter()
                .any(|step| matches!(step, PathStep::Crossing { rested: true, .. }));
        Some(if perforated {
            Self::Penetration
        } else if steps.contains(&PathStep::Dosed) {
            Self::Damaged
        } else if !rested && steps.contains(&PathStep::Bounce) {
            Self::Ricochet
        } else {
            Self::NonPen
        })
    }
}

/// How a tank's moving parts stood when a shot struck it, by the names of their nodes in the tank
/// file: at the end of the tick of first contact. A part that moves within that tick, as a barrel
/// or a breech block does in one, may have been met on its way there.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stance {
    /// Every servo: the sim's own angle (degrees), the turn about the servo's axis from its authored
    /// rest rotation, composed as [`crate::tank::servo_pose`] composes it. A simulated report names
    /// every declared servo: the codec and the record file edge ([`PenetrationReport::load`]) refuse
    /// one that does not. A synthetic local clip may omit angles to show authored rest poses.
    pub servo_deg: BTreeMap<String, f32>,
    /// Every recoiling barrel: how far back from battery it stood (m). Named as the servos are.
    pub recoil_m: BTreeMap<String, f32>,
    /// The breech blocks that stood open; every other stood shut.
    pub open_blocks: BTreeSet<String>,
}

/// A finished shot against one tank, in causal order.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PenetrationReport {
    pub synthetic: bool,
    /// The struck vehicle, as data calls it ([`crate::kind::KindId`]); `None` on a hand-authored clip.
    #[serde(default)]
    pub vehicle: Option<String>,
    pub stance: Stance,
    /// The round fired: a key in the round registry (`assets/rounds/`). A synthetic clip may name a
    /// round the registry does not hold.
    pub round: String,
    /// Who fired; `None` on a hand-authored clip.
    #[serde(default)]
    pub shooter: Option<Shooter>,
    /// Where the round started: the path's first point.
    pub origin: [f32; 3],
    /// Where the shooter's gun fired it from: the muzzle at fire time, the fire event's origin
    /// (`recorder`). `None` where no shooter's rig fired it.
    #[serde(default)]
    pub muzzle: Option<[f32; 3]>,
    pub projectile: Projectile,
    pub impact: Impact,
    /// Armour crossings in path order: one per armour volume the line put a chord into.
    pub plates: Vec<Plate>,
    /// Bounces in path order.
    #[serde(default)]
    pub ricochets: Vec<Ricochet>,
    /// Timed shell path, approach included; a ricochet's deflection leg continues it.
    pub path: Vec<PathPoint>,
    /// What the round's lines threw into the air, exit by exit in path order.
    pub spall: Vec<SpallExit>,
    /// The round's burst, where a burst round's fuze ran out on the struck tank; `None` otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst: Option<Burst>,
    /// How the round's flight ended.
    pub end: RoundEnd,
    /// What the shot dosed each component with, in [`Self::components`] order; a component it never
    /// reached is absent.
    #[serde(default)]
    pub doses: Vec<BoxDose>,
    pub consequences: Vec<Consequence>,
    /// The struck tank's components as they stood at the shot: every crew and module volume, and of its
    /// stowed shells those the shot dosed.
    pub components: Vec<ComponentState>,
}

/// Who fired the shot.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Shooter {
    /// The player's name.
    pub name: String,
    /// The shooter's tank, as data calls it ([`crate::kind::KindId`]).
    pub vehicle: String,
}

/// How the round's flight ended, as the authority marched it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum RoundEnd {
    /// It came to rest inside or on `volume` (armour or a component), at the path's last point.
    Rest { volume: String },
    /// It left the struck tank at `at`, on its path: the end of that tank's own volumes (possibly
    /// inside a crossing shared with another tank), or its last bounce. The path runs on past it.
    Left { at: [f32; 3] },
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Projectile {
    pub name: String,
    pub caliber_mm: f32,
    pub mass_kg: f32,
    /// Speed at contact.
    pub speed_mps: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Impact {
    /// Where the round touched the face: beside [`PenetrationReport::path`], which its axis flew, by
    /// up to its radius where it clipped an edge.
    pub point: [f32; 3],
    /// Outward surface normal at `point`.
    pub normal: [f32; 3],
    /// Direction of travel at contact.
    pub incoming: [f32; 3],
    /// Angle between `-incoming` and `normal`.
    pub incidence_deg: f32,
    pub verdict: ShotVerdict,
}

/// Which armour a plate is: `Main` is armour ([`ShotVerdict`]), the only class whose perforation
/// is a penetration.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlateClass {
    #[default]
    Main,
    External,
}

/// The game's damage model: an armour contact's charged chord and reference-mm cost.
/// Entry and exit hold the real geometry; the chord readout includes capacity and slope work shares.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Plate {
    pub name: String,
    pub t: f32,
    pub entry: [f32; 3],
    /// `None` when the round rests inside or on this plate, at the path's end. A held face has zero chord.
    pub exit: Option<[f32; 3]>,
    pub chord_mm: f32,
    pub steel_equiv_mm: f32,
    pub cost_mm: f32,
    #[serde(default)]
    pub class: PlateClass,
    /// Reference-mm per metre of chord: the substance's factor. Zero on a hand-authored clip.
    #[serde(default)]
    pub factor: f32,
}

/// One bounce off a face.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Ricochet {
    pub t: f32,
    pub point: [f32; 3],
    /// Outward surface normal at `point`.
    pub normal: [f32; 3],
    pub incoming: [f32; 3],
    pub outgoing: [f32; 3],
    /// The volume owning the struck face.
    pub volume: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    pub t: f32,
    pub point: [f32; 3],
}

/// The game's damage model: the debris one line of the round threw into the air where it left a body
/// (design doc §5), a cone of the ball law. A step into a body in contact throws nothing: its dose
/// alone is recorded.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct SpallExit {
    pub t: f32,
    pub origin: [f32; 3],
    /// Unit cone axis.
    pub axis: [f32; 3],
    /// `λ`, the ball law's one shape number
    /// ([`crate::ballistics::spall_cone::FieldDescriptor::ratio`]).
    pub ratio: f32,
    /// J. Zero on a hand-authored clip.
    #[serde(default)]
    pub energy: f32,
}

impl SpallExit {
    /// The field law and ratio that spread its debris and set its rim.
    pub(crate) fn field(&self) -> crate::ballistics::spall_cone::FieldDescriptor {
        crate::ballistics::spall_cone::FieldDescriptor::ball(self.ratio)
    }
}

/// How fast (m/s) the debris thrown at `t` flies: the round's own speed on the leg of `path` leaving
/// the node nearest that time, a stand-in, since the march knows no fragment speed, never under
/// [`SLOWEST_FRONT_MPS`]. Infinite where the path ends and on a leg with no time span: what is thrown there is
/// wherever it goes at once. A leg no longer than [`MERGED_M`] is none.
pub(crate) fn debris_speed(path: &[PathPoint], t: f32) -> f32 {
    let nearest = (0..path.len())
        .min_by(|&a, &b| (path[a].t - t).abs().total_cmp(&(path[b].t - t).abs()))
        .expect("a record's path has nodes");
    path[nearest..]
        .windows(2)
        .map(|leg| {
            let length =
                bevy::math::Vec3::from(leg[0].point).distance(bevy::math::Vec3::from(leg[1].point));
            (length, leg[1].t - leg[0].t)
        })
        .find(|&(length, _)| length > MERGED_M)
        .map_or(f32::INFINITY, |(length, dt)| {
            if dt > 0.0 {
                (length / dt).max(SLOWEST_FRONT_MPS)
            } else {
                f32::INFINITY
            }
        })
}

/// Resolution: path nodes this close (m) are one: they differ by the rounding of one point reached
/// two ways, and a leg between them has no speed.
pub(crate) const MERGED_M: f32 = 1.0e-6;

/// Resolution: the slowest (m/s) debris is timed at. A round hardly moving as it leaves a wall would
/// give its debris a speed that crosses a compartment in minutes of a replay, or past the clock of a
/// message (i32 µs); at this one a box 2 m off fills 0.2 s after the throw.
const SLOWEST_FRONT_MPS: f32 = 10.0;

/// When a front thrown at `t` with speed `speed` has run `along` metres: at once for one with no
/// finite positive speed.
pub(crate) fn arrival(t: f32, along: f32, speed: f32) -> f32 {
    if speed.is_finite() && speed > 0.0 {
        t + along / speed
    } else {
        t
    }
}

/// A burst round's burst (design doc §5a, "The burst"): where and when its fuze ran out, how fast
/// the round carried into it, how fast it drives its mass sideways, the nose piece that flew on,
/// and the field it threw.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Burst {
    /// When it burst: when the path reached the burst point, or for a round at rest the delay's
    /// remainder after it stopped there.
    pub t: f32,
    /// The burst point, a point of the path.
    pub point: [f32; 3],
    /// The carried speed (m/s); zero for a round that burst at rest.
    pub speed_mps: f32,
    /// The greatest sideways speed `v_s` (m/s) the burst gives its driven mass: the round's,
    /// DERIVED at load from its burst block (`ballistics::burst::Burst::sideways_speed`).
    pub sideways_mps: f32,
    /// The nose piece's mass (kg), which flies on along the line from the burst point unless the
    /// round was at rest.
    pub nose_kg: f32,
    /// The field thrown from [`Self::point`] at [`Self::t`]; `None` where its emission was below
    /// the HP quantum and it was not thrown.
    #[serde(default, deserialize_with = "deserialize_burst_field")]
    pub field: Option<BurstField>,
}

/// The field a burst threw, about the round's flight direction, and the directions it was marched
/// by: the ring at ratio carried speed over greatest sideways speed.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BurstField {
    /// Unit axis.
    pub axis: [f32; 3],
    pub field: crate::ballistics::spall_cone::FieldDescriptor,
    /// The strength `S` (J): direction `k` was thrown with `S·f_k`, and the field emits `S/2` in
    /// all. Zero on a hand-authored clip.
    #[serde(default)]
    pub strength: f32,
    pub fragments: Vec<Fragment>,
}

/// In the game's damage model the field's cause restricts its law: every burst is a ring, while
/// plate exits keep the ball. Both local records and the wire enforce this before presentation.
pub(crate) fn check_burst_field(
    field: crate::ballistics::spall_cone::FieldDescriptor,
) -> Result<(), &'static str> {
    if matches!(
        field.law,
        crate::ballistics::spall_cone::FieldLaw::Ring { .. }
    ) {
        Ok(())
    } else {
        Err("a burst field must use the ring law")
    }
}

fn deserialize_burst_field<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<BurstField>, D::Error> {
    let field = Option::<BurstField>::deserialize(deserializer)?;
    if let Some(burst) = &field {
        check_burst_field(burst.field).map_err(serde::de::Error::custom)?;
    }
    Ok(field)
}

/// One direction of a burst's field.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct Fragment {
    /// Where the direction's reach ended: where it entered the first hard volume, which stops it,
    /// or at the struck tank's horizon when it entered none.
    pub end: [f32; 3],
    /// The strength it was thrown with (J). Zero on a hand-authored clip.
    #[serde(default)]
    pub strength: f32,
}

/// One box's dose from the shot, in HP points before the box's one conversion: the line's (a hard
/// box's energy and a bounce's shock at the energy rate, a crew station's chord at the round's
/// crew line rate) and the fields' (the spall cones' and a burst's energy, each at its mechanism's
/// unit, [`crate::ballistics::field_units`]); and the pool units it lost, the sum of the two converted
/// once to pool units and capped at what its pool held.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BoxDose {
    /// A [`ComponentState::name`].
    pub volume: String,
    pub line: f32,
    pub field: f32,
    /// Pool units (`ballistics::POOL_UNITS_PER_HP` per HP point) the shot took from it.
    pub taken: u32,
    /// The game's damage model: the shown HP points the shot took from it, counted settle by
    /// settle, where what its pool held at the shot ([`ComponentState::held`]) less `taken` does
    /// not give them: another round dosed the pool between two of the shot's marks. `None` where
    /// it does, which is every record of a shot no other round overlapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_taken: Option<u32>,
    /// Where the line first reached it: its entry, or the face it bounced off. `None` when only a
    /// field did.
    #[serde(default)]
    pub entered: Option<[f32; 3]>,
    /// When the first debris to dose it reached it ([`arrival`], at [`debris_speed`] or a burst's
    /// [`Burst::sideways_mps`]). `None` when only the line did.
    #[serde(default)]
    pub field_at: Option<f32>,
}

impl BoxDose {
    /// The game's damage model: the shown HP points the shot took from `component`, its record's
    /// state at the shot: [`Self::shown_taken`] where the record carries it, else what its pool
    /// held less `taken` through the display rule ([`ComponentState::shown_lost`]). Every view of
    /// a record's loss reads this one figure.
    pub fn shown_lost(&self, component: &ComponentState) -> u32 {
        self.shown_taken
            .unwrap_or_else(|| component.shown_lost(self.taken))
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Consequence {
    pub t: f32,
    /// A [`ComponentState::name`].
    pub volume: String,
    pub state: ConsequenceState,
    /// The capability this cost the tank, if any.
    pub function: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsequenceState {
    Damaged,
    Lost,
    Cookoff,
}

/// One component of the struck tank (a crew station or module volume) as it stood at the shot, by
/// its node name in the tank asset.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ComponentState {
    pub name: String,
    pub role: Role,
    /// Its HP pool, in whole HP points: the points that disable it.
    pub count: u32,
    /// The pool units (`ballistics::POOL_UNITS_PER_HP` per HP point) its pool held at the shot;
    /// zero for a part already lost.
    pub held: u32,
}

impl ComponentState {
    /// The HP points it showed at the shot ([`crate::ballistics::shown_points`]).
    pub fn shown(&self) -> u32 {
        crate::ballistics::shown_points(self.held)
    }

    /// The shown HP points it loses to `taken` pool units ([`crate::ballistics::shown_lost`]).
    pub fn shown_lost(&self, taken: u32) -> u32 {
        crate::ballistics::shown_lost(self.held, taken)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Crew,
    Module,
    Ammo,
    Engine,
}

impl PenetrationReport {
    pub fn from_ron(text: &str) -> Result<Self, ReportLoadError> {
        let report = ron::from_str(text).map_err(ReportLoadError::Parse)?;
        validation::admit(&report).map_err(ReportLoadError::Invalid)?;
        Ok(report)
    }

    /// A record file, admitted as [`Self::from_ron`] admits its text and, for a simulated record,
    /// against the servos, barrels and breech blocks its vehicle's tank file declares
    /// (`validation::check_stance`).
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let report = Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        validation::check_stance(&report).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(report)
    }

    pub fn component(&self, name: &str) -> Option<&ComponentState> {
        self.components
            .iter()
            .find(|component| component.name == name)
    }

    /// Every outcome the record states without the reference that places it: a line dose with no
    /// [`BoxDose::entered`], a field dose with no [`BoxDose::field_at`], a name no component of the
    /// record holds. Empty for every record the recorder writes; a synthetic clip may lack the
    /// places, and its picture reaches such a component at contact.
    pub fn unresolved(&self) -> Vec<String> {
        let mut out = Vec::new();
        for dose in &self.doses {
            if self.component(&dose.volume).is_none() {
                out.push(format!("a dose names no component: {}", dose.volume));
            }
            if dose.line > 0.0 && dose.entered.is_none() {
                out.push(format!("{}: a line dose with no entry", dose.volume));
            }
            if dose.field > 0.0 && dose.field_at.is_none() {
                out.push(format!("{}: a field dose with no arrival", dose.volume));
            }
        }
        out
    }

    /// Whether the round came to rest in the struck tank.
    pub fn rested(&self) -> bool {
        matches!(self.end, RoundEnd::Rest { .. })
    }

    /// The record's path as the verdict reads it: its plates and bounces in time order, each
    /// plate a crossing of its own, then one [`PathStep::Dosed`] when any box shows a lost HP point
    /// ([`BoxDose::shown_lost`]). A plate without an exit is where the round rested; a burst before
    /// any other event is where the shell ended on the face it met.
    pub fn steps(&self) -> Vec<PathStep> {
        let mut steps: Vec<(f32, PathStep)> = self
            .plates
            .iter()
            .map(|plate| {
                let step = PathStep::Crossing {
                    perforated_armour: plate.class == PlateClass::Main && plate.exit.is_some(),
                    rested: plate.exit.is_none(),
                };
                (plate.t, step)
            })
            .chain(
                self.ricochets
                    .iter()
                    .map(|bounce| (bounce.t, PathStep::Bounce)),
            )
            .collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = steps.first().map(|(t, _)| *t);
        let burst_on_contact =
            (self.burst.as_ref()).is_some_and(|burst| first.is_none_or(|first| burst.t <= first));
        let dosed = self.doses.iter().any(|dose| {
            self.component(&dose.volume)
                .is_some_and(|component| dose.shown_lost(component) > 0)
        });
        steps
            .into_iter()
            .map(|(_, step)| step)
            .chain((self.rested() || burst_on_contact).then_some(PathStep::Stopped))
            .chain(dosed.then_some(PathStep::Dosed))
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const ARMOUR_THROUGH: PathStep = PathStep::Crossing {
        perforated_armour: true,
        rested: false,
    };
    const ARMOUR_RESTED: PathStep = PathStep::Crossing {
        perforated_armour: false,
        rested: true,
    };
    /// Through external armour or a component only: nothing perforated counts, nothing rested.
    const NOTHING_PERFORATED: PathStep = PathStep::Crossing {
        perforated_armour: false,
        rested: false,
    };

    /// The verdict reads the whole path, first rule wins: perforating armour anywhere is a
    /// penetration, whatever follows and whether or not any HP was lost; short of that any HP lost
    /// is damage, wherever it sits among the path's events; short of that a round that bounces
    /// away is a ricochet and any other a non-pen. No event opens no pen cam.
    #[test]
    fn the_shot_verdict_reads_the_whole_path() {
        use PathStep::{Bounce, Dosed};
        let cases: [(&[PathStep], Option<ShotVerdict>); 18] = [
            (&[], None),
            (&[Bounce], Some(ShotVerdict::Ricochet)),
            (&[ARMOUR_RESTED], Some(ShotVerdict::NonPen)),
            (&[ARMOUR_THROUGH], Some(ShotVerdict::Penetration)),
            (
                &[ARMOUR_THROUGH, ARMOUR_RESTED],
                Some(ShotVerdict::Penetration),
            ),
            (
                &[NOTHING_PERFORATED, ARMOUR_RESTED],
                Some(ShotVerdict::NonPen),
            ),
            (&[NOTHING_PERFORATED, Bounce], Some(ShotVerdict::Ricochet)),
            (&[Bounce, ARMOUR_RESTED], Some(ShotVerdict::NonPen)),
            (&[Bounce, ARMOUR_THROUGH], Some(ShotVerdict::Penetration)),
            (&[NOTHING_PERFORATED], Some(ShotVerdict::NonPen)),
            // A dose never outranks a penetration.
            (&[ARMOUR_THROUGH, Dosed], Some(ShotVerdict::Penetration)),
            (
                &[Dosed, Bounce, ARMOUR_THROUGH],
                Some(ShotVerdict::Penetration),
            ),
            // An exposed component dosed with no armour crossed.
            (&[NOTHING_PERFORATED, Dosed], Some(ShotVerdict::Damaged)),
            (&[Dosed], Some(ShotVerdict::Damaged)),
            // A bounce that shocks a component is damage, not a ricochet.
            (&[Bounce, Dosed], Some(ShotVerdict::Damaged)),
            // A barrel clipped, then the round stopped in armour.
            (
                &[NOTHING_PERFORATED, Dosed, ARMOUR_RESTED],
                Some(ShotVerdict::Damaged),
            ),
            (&[ARMOUR_RESTED, Dosed], Some(ShotVerdict::Damaged)),
            // A dose from external armour's spall cone, the round flying on.
            (
                &[NOTHING_PERFORATED, Dosed, Bounce],
                Some(ShotVerdict::Damaged),
            ),
        ];
        for (steps, verdict) in cases {
            assert_eq!(ShotVerdict::of_path(steps), verdict, "{steps:?}");
        }
    }

    /// In the game's damage model a record's path is dosed only where a box shows a lost HP point,
    /// as every view shows its pool: a dose its pool keeps short of a whole point leaves the box's
    /// record but no [`PathStep::Dosed`], and one that takes a pool already short of a point past
    /// it is the step. The verdict follows the display, so a mutant reading the raw pool units
    /// (or rounding them to nearest) fails here. Fixture pool: 30 HP points.
    #[test]
    fn a_record_is_dosed_only_where_a_point_shows_lost() {
        use crate::ballistics::POOL_UNITS_PER_HP;
        let mut report = delivery::tests::report("s1_through_crew");
        report.plates.clear();
        report.ricochets.clear();
        report.end = RoundEnd::Left { at: [0.0; 3] };
        let full = 30 * POOL_UNITS_PER_HP;
        report.components.push(ComponentState {
            name: "fixture box".to_owned(),
            role: Role::Module,
            count: 30,
            held: full,
        });
        let dose = |taken| BoxDose {
            volume: "fixture box".to_owned(),
            line: 0.9,
            field: 0.0,
            taken,
            shown_taken: None,
            entered: None,
            field_at: None,
        };
        report.doses = vec![dose(POOL_UNITS_PER_HP - 1)];
        assert_eq!(report.steps(), Vec::new(), "0.999 points shows none");
        assert_eq!(ShotVerdict::of_path(&report.steps()), None);
        report.components.last_mut().unwrap().held = full - POOL_UNITS_PER_HP / 2;
        report.doses = vec![dose(POOL_UNITS_PER_HP / 2 + 1)];
        assert_eq!(
            report.steps(),
            vec![PathStep::Dosed],
            "a pool short of half a point, taken past its whole point"
        );
        assert_eq!(
            ShotVerdict::of_path(&report.steps()),
            Some(ShotVerdict::Damaged)
        );
    }

    /// A recorded report survives RON serialization field for field: the recorder writes its files
    /// with this serializer, and [`PenetrationReport::load`] reads them back.
    #[test]
    fn report_round_trips_through_ron() {
        let report = delivery::tests::report("s1_through_crew");
        let text = ron::ser::to_string_pretty(&report, ron::ser::PrettyConfig::default()).unwrap();
        assert_eq!(PenetrationReport::from_ron(&text).unwrap(), report);
    }

    /// The game's damage-model records resolve every component reference, order their timed
    /// lists, and retain a resting round in a component or any retaining plate. Overlapping
    /// plates may each retain it; departures can lie between path nodes. Unless a bounce ends it,
    /// the path ends at or past the last perforated plate's exit: the sim marches a perforating
    /// round on until it rests or leaves the tank. A burst starts a path leg.
    pub(crate) fn assert_self_consistent(file: &str, report: &PenetrationReport) {
        let cited = (report.doses.iter())
            .map(|d| d.volume.as_str())
            .chain(report.consequences.iter().map(|c| c.volume.as_str()));
        for name in cited {
            assert!(
                report.component(name).is_some(),
                "{file}: unknown volume {name}"
            );
        }
        match &report.end {
            RoundEnd::Rest { volume } => {
                let in_plate = report
                    .plates
                    .iter()
                    .any(|plate| plate.exit.is_none() && plate.name == *volume);
                assert!(
                    in_plate || report.component(volume).is_some(),
                    "{file}: rested in {volume}, neither a retaining plate nor a component"
                );
            }
            RoundEnd::Left { at } => {
                // A hand-authored ricochet lists the face it glanced off as a plate it never left.
                assert!(
                    report.impact.verdict == ShotVerdict::Ricochet
                        || report.plates.iter().all(|plate| plate.exit.is_some()),
                    "{file}: left the tank, yet a plate holds it"
                );
                assert!(
                    report.path.windows(2).any(|pair| {
                        let a = bevy::prelude::Vec3::from(pair[0].point);
                        let span = bevy::prelude::Vec3::from(pair[1].point) - a;
                        let point = bevy::prelude::Vec3::from(*at);
                        let s = if span.length_squared() > 0.0 {
                            ((point - a).dot(span) / span.length_squared()).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        // DERIVED: independently mm-quantized points can differ by sqrt(3) mm.
                        point.distance(a + span * s)
                            <= 0.002 + 8.0 * f32::EPSILON * point.abs().max(a.abs()).max_element()
                    }),
                    "{file}: departure {at:?} does not lie on its path"
                );
            }
        }
        if let Some(burst) = &report.burst {
            if burst.speed_mps > 0.0 {
                let last = report.path.last().map(|p| p.point);
                assert_ne!(
                    last,
                    Some(burst.point),
                    "{file}: the nose piece runs the path on past a burst in flight"
                );
            }
            let on_path = report
                .path
                .iter()
                .find(|p| distance(p.point, burst.point) < 1.0e-5)
                .unwrap_or_else(|| {
                    panic!(
                        "{file}: the burst point {:?} is not a point of its path",
                        burst.point
                    )
                });
            // Each time is quantized to a microsecond on the wire on its own.
            let waited = burst.t - on_path.t;
            assert!(
                waited > -2.0e-6 && (burst.speed_mps == 0.0 || waited < 2.0e-6),
                "{file}: it burst at {} s at {} m/s, its point on the path is at {} s",
                burst.t,
                burst.speed_mps,
                on_path.t
            );
        }
        assert_eq!(
            report.origin, report.path[0].point,
            "{file}: the path starts at the origin"
        );
        let sorted = |ts: Vec<f32>| ts.windows(2).all(|w| w[0] <= w[1]);
        assert!(sorted(report.path.iter().map(|p| p.t).collect()), "{file}");
        assert!(
            sorted(report.consequences.iter().map(|c| c.t).collect()),
            "{file}"
        );
        assert!(report.path.len() >= 2, "{file}: path needs a segment");
        let last = report.path.last().unwrap();
        for plate in &report.plates {
            assert!(
                last.t >= plate.t,
                "{file}: the path ends before {}",
                plate.name
            );
        }
        assert!(
            report.plates.iter().all(|plate| plate.exit.is_some())
                || report.rested()
                || report.impact.verdict == ShotVerdict::Ricochet,
            "{file}: a retaining plate requires a resting round"
        );
        let bounced_last = report.impact.verdict == ShotVerdict::Ricochet
            || report
                .ricochets
                .last()
                .is_some_and(|bounce| report.plates.last().is_none_or(|plate| bounce.t >= plate.t));
        if !bounced_last
            && let Some((exit, plate)) = report
                .plates
                .last()
                .and_then(|plate| plate.exit.map(|exit| (exit, plate)))
        {
            let along: f32 = (0..3)
                .map(|i| (last.point[i] - exit[i]) * (exit[i] - plate.entry[i]))
                .sum();
            // DERIVED: independently mm-quantized points can differ by sqrt(3) mm.
            assert!(
                along >= -0.002 * distance(exit, plate.entry),
                "{file}: the path ends behind the exit of {}",
                plate.name
            );
        }
    }

    fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            .sqrt()
    }
}
