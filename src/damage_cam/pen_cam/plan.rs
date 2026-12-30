//! What the corner draws for one record, read off it and the tank asset's component shapes: the
//! line as an arc-length polyline, the crossings, the bounces, the stop or the point the round left
//! the tank, the fields it threw (its exits' debris folded into a few cones, [`folded`], and a
//! burst's) with their reach, and each component's dose and the moment the picture reaches it. Positions are in the record's frame (hull-local,
//! metres).
//!
//! Whether the round stopped, where it left the tank and where the line entered a component are the
//! record's own facts; nothing here re-derives them from geometry. A component's shape, and the
//! whole tank's bounds, serve only framing, never timing. Three things are derived rather than
//! read, and are labelled where they are made: the line's remaining capability, `(v/v₀)²` from the
//! path's times (the record carries no capability), each field front's speed ([`Cone::speed`]; the
//! record holds no fragment speed), and how far a field is drawn ([`drawn_reach`]). A component is
//! reached at the earlier of the line's recorded entry and the debris's recorded arrival; a
//! synthetic clip that names neither reaches it at contact. Every time here is the record's own (s); the corner plays it at
//! a fixed slowdown (`super::timeline::REPLAY_SLOWDOWN`).

use bevy::prelude::*;

use std::collections::BTreeSet;
use std::sync::Arc;

use super::picture::{self, Lay, PICTURE_FIELDS, PictureJobs, Pictures, RecordAtlas, ViewPictures};
use super::potency::Potency;
use super::timeline::CornerKind;
use crate::ballistics::spall_cone::{self, ConeShape, FieldDescriptor};
use crate::damage_cam::shapes::{HardBodies, TankShapes};
use crate::damage_cam::{
    BurstField, ConsequenceState, MERGED_M, PenetrationReport, PlateClass, Role, RoundEnd,
    ShotVerdict, SpallExit, debris_speed,
};

/// Resolution: two arc lengths this close (m) name the same line point: a node's arc against
/// [`Polyline::arc_of`] for that node. DERIVED: arc lengths are f32 sums of legs under 100 m,
/// so their rounding is under 1e-5 m; nodes are at least 1e-6 m apart ([`polyline`] merges closer
/// ones) and a leg shorter than this is never one a tracer flies.
pub const LEG_EPS_M: f32 = 1.0e-4;

/// Resolution: the directions a drawn cone's reach is sampled along, its strata: enough that its
/// longest reach and its picture's pitch are read all over its support. Its law is drawn through a
/// window one stratum wide (`fields::law_lane`), its doses are the record's.
pub(super) const CONE_STRATA: usize = 32;

/// The record, prepared for drawing.
pub struct Plan {
    /// The frame a view draws the plan in.
    pub kind: CornerKind,
    /// The record's verdict, whichever frame a view draws the plan in: the pictures take their
    /// sightings from it ([`super::stage::field_sightings`]), so every view of the record lays
    /// them out alike. `None` with no record ([`Self::bare`]).
    pub verdict: Option<ShotVerdict>,
    /// Calibre (m): the shell's diameter and the scale of the trail, the rings and the framing.
    pub calibre: f32,
    /// The game's damage-model view: the body's authored model, resolved by the record's round
    /// key. An authored absence or an unregistered synthetic round draws no body.
    pub(crate) body: Option<&'static crate::rounds::BodyModel>,
    pub line: Polyline,
    /// The drawn span of the line, arc length (m).
    pub start_arc: f32,
    pub contact_arc: f32,
    pub end_arc: f32,
    /// Where the record has the round leave the tank ([`RoundEnd::Left`]), and its arc length;
    /// `None` when it rested or burst.
    pub left_at: Option<(Vec3, f32)>,
    pub crossings: Vec<Crossing>,
    /// Outward normal and incidence (rad) at first contact.
    pub impact_point: Vec3,
    pub impact_normal: Vec3,
    pub incidence: f32,
    pub bounces: Vec<Bounce>,
    /// Where the round came to rest, inside armour or a component, if the record has it rest.
    pub stop: Option<Vec3>,
    /// The fields drawn, [`PICTURE_FIELDS`] at most: the cones its exits' debris folds into
    /// ([`folded`]), then its burst's.
    pub cones: Vec<Cone>,
    /// The round's burst, where the record has one.
    pub burst: Option<BurstPlan>,
    pub boxes: Vec<BoxPlan>,
    /// The whole struck tank's bounds (low, high corners), posed as the record has it
    /// ([`TankShapes::bounds`]); `None` without the tank asset's shapes.
    pub tank_bounds: Option<(Vec3, Vec3)>,
    /// The struck tank's hard bodies, posed as the record has it ([`TankShapes::hard`]): what the
    /// fields' depth pictures are rendered from ([`super::picture`]); `None` without the tank
    /// asset's shapes.
    pub bodies: Option<Arc<HardBodies>>,
    /// The struck tank's potency ([`Potency::of_tank`]): the thresholds its fields' bands part at.
    /// `None` without the tank asset's shapes or for a tank with no crew station, and then no
    /// field is drawn ([`super::stage::field_box`]).
    pub(crate) potency: Option<Potency>,
    /// The record's depth pictures as its views draw them ([`Self::show`]), the one every plan of
    /// the record holds ([`Self::adopt_pictures`]).
    pictures: Arc<RecordAtlas>,
}

/// The path as points with cumulative arc length, the record's time at each point and the
/// remaining-capability fraction of the segment that ends at each point.
pub struct Polyline {
    pub points: Vec<Vec3>,
    pub arc: Vec<f32>,
    /// The record's time (s) at each point ([`crate::damage_cam::PathPoint::t`]), never decreasing
    /// along the path, as the record's self-consistency check holds every record to.
    pub times: Vec<f32>,
    /// `(v/v₀)²` of the segment ending at point `i` (DERIVED from the path's times), `1` at `0`.
    pub energy: Vec<f32>,
}

impl Polyline {
    pub fn length(&self) -> f32 {
        self.arc.last().copied().unwrap_or(0.0)
    }

    /// The point at arc length `s`: the line's first point before it, and past its end run on along
    /// its last leg, every recorded point left where it is.
    pub fn at(&self, s: f32) -> Vec3 {
        let Some(first) = self.points.first() else {
            return Vec3::ZERO;
        };
        if s <= 0.0 {
            return *first;
        }
        for i in 1..self.points.len() {
            if s <= self.arc[i] {
                let span = self.arc[i] - self.arc[i - 1];
                let f = if span > 0.0 {
                    (s - self.arc[i - 1]) / span
                } else {
                    1.0
                };
                return self.points[i - 1].lerp(self.points[i], f);
            }
        }
        let last = self.points.len() - 1;
        if last == 0 {
            return *first;
        }
        self.points[last] + self.leg_direction(last) * (s - self.length())
    }

    /// The direction of travel at arc length `s`.
    pub fn direction_at(&self, s: f32) -> Vec3 {
        for i in 1..self.points.len() {
            if s <= self.arc[i] || i + 1 == self.points.len() {
                let d = self.points[i] - self.points[i - 1];
                if let Some(d) = d.try_normalize() {
                    return d;
                }
            }
        }
        Vec3::NEG_Z
    }

    /// The record time (s) at arc length `s`: linear in arc along each leg, the line's first time
    /// before it, and past its end run on at the last leg's speed.
    pub fn time_at(&self, s: f32) -> f32 {
        let (Some(&first), Some(&last)) = (self.times.first(), self.times.last()) else {
            return 0.0;
        };
        if s <= 0.0 {
            return first;
        }
        for i in 1..self.points.len() {
            if s <= self.arc[i] {
                let span = self.arc[i] - self.arc[i - 1];
                let f = if span > 0.0 {
                    (s - self.arc[i - 1]) / span
                } else {
                    1.0
                };
                return self.times[i - 1] + f * (self.times[i] - self.times[i - 1]);
            }
        }
        self.last_speed()
            .map_or(last, |v| last + (s - self.length()) / v)
    }

    /// The arc length the round's nose stands at at record time `t` (s): linear in arc along each
    /// leg, a leg with no time span crossed at once, the line's start before it, and past its end
    /// run on at the last leg's speed.
    pub fn arc_at_time(&self, t: f32) -> f32 {
        let Some(&last) = self.times.last() else {
            return 0.0;
        };
        for i in 1..self.points.len() {
            if t < self.times[i] {
                let dt = self.times[i] - self.times[i - 1];
                let f = if dt > 0.0 {
                    ((t - self.times[i - 1]) / dt).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return self.arc[i - 1] + f * (self.arc[i] - self.arc[i - 1]);
            }
        }
        self.last_speed()
            .map_or(self.length(), |v| self.length() + (t - last) * v)
    }

    /// The record's speed (m/s) on leg `i` (from point `i − 1` to point `i`): its length over its
    /// time span, infinite for a leg with none; `None` for no leg.
    pub fn leg_speed(&self, i: usize) -> Option<f32> {
        if i == 0 || i >= self.points.len() {
            return None;
        }
        let dt = self.times[i] - self.times[i - 1];
        let length = self.arc[i] - self.arc[i - 1];
        Some(if dt > 0.0 { length / dt } else { f32::INFINITY })
    }

    /// The last leg's speed (m/s), where it is finite and positive.
    fn last_speed(&self) -> Option<f32> {
        self.leg_speed(self.points.len().saturating_sub(1))
            .filter(|v| v.is_finite() && *v > 0.0)
    }

    /// The index of the leg the line runs on just past arc length `s`: the first point whose arc
    /// lies beyond `s`, so a node's arc names the leg leaving it. The last leg past the line's end.
    pub fn leg_after(&self, s: f32) -> usize {
        (1..self.points.len())
            .find(|&i| self.arc[i] > s + LEG_EPS_M)
            .unwrap_or(self.points.len().saturating_sub(1))
    }

    /// The unit direction of leg `i` (from point `i − 1` to point `i`).
    pub fn leg_direction(&self, i: usize) -> Vec3 {
        match (self.points.get(i.wrapping_sub(1)), self.points.get(i)) {
            (Some(a), Some(b)) => (*b - *a).try_normalize().unwrap_or(Vec3::NEG_Z),
            _ => Vec3::NEG_Z,
        }
    }

    /// The arc length of the point on the line nearest `p`.
    pub fn arc_of(&self, p: Vec3) -> f32 {
        let mut best = (f32::INFINITY, 0.0);
        for i in 1..self.points.len() {
            let (a, b) = (self.points[i - 1], self.points[i]);
            let span = b - a;
            let len2 = span.length_squared();
            let f = if len2 > 0.0 {
                ((p - a).dot(span) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = p.distance(a + span * f);
            if d < best.0 {
                best = (d, self.arc[i - 1] + f * (self.arc[i] - self.arc[i - 1]));
            }
        }
        best.1
    }
}

/// One armour crossing.
pub struct Crossing {
    pub entry: Vec3,
    pub exit: Option<Vec3>,
    pub external: bool,
    pub entry_arc: f32,
}

pub struct Bounce {
    pub point: Vec3,
    pub normal: Vec3,
    pub incoming: Vec3,
    pub outgoing: Vec3,
    pub arc: f32,
}

/// Where and when a field is thrown, and how fast its front runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thrown {
    /// The line's arc length at its origin.
    pub arc: f32,
    /// The record time (s) it was thrown.
    pub t: f32,
    /// Its front's speed (m/s of record): [`Cone::speed`].
    pub speed: f32,
}

/// One field as it is drawn: a cone of the exits' debris ([`folded`]), or a burst's field.
#[derive(Clone)]
pub struct Cone {
    pub origin: Vec3,
    pub axis: Vec3,
    /// The field's law and ratio: its support, and its strength along every
    /// direction as the shader evaluates it (`fields::law`).
    pub field: FieldDescriptor,
    /// `N`, the strata its directions sample it in, those that never left its origin included.
    pub strata: usize,
    /// The strength `S` in HP points: the record's strength (J) times its mechanism's unit
    /// (`spall_cone::FieldUnit`), converted once here as the sim converts each of its doses, so
    /// direction `k` is worth `S f_k` HP points; zero on a hand-authored clip.
    pub strength: f32,
    /// Where the line throws it, arc length.
    pub arc: f32,
    /// The record time (s) it was thrown.
    pub t: f32,
    /// Its front's speed (m/s of record), the same in every direction: a spall cone's
    /// [`debris_speed`], a burst's field's the burst's sideways speed
    /// ([`crate::damage_cam::Burst`]). DERIVED stand-ins: the record holds no fragment speed.
    /// A front with no finite positive speed (a leg with no time span) is whole once thrown.
    pub speed: f32,
    pub rays: Vec<Ray>,
}

impl Cone {
    /// The cone of these parts: `field` thrown in `strata` strata at strength `strength`, `thrown`
    /// as given.
    pub fn new(
        origin: Vec3,
        axis: Vec3,
        field: FieldDescriptor,
        strata: usize,
        strength: f32,
        thrown: Thrown,
        rays: Vec<Ray>,
    ) -> Self {
        Self {
            origin,
            axis,
            field,
            strata,
            strength,
            arc: thrown.arc,
            t: thrown.t,
            speed: thrown.speed,
            rays,
        }
    }

    /// Half-angle (rad): the support's rim, π for a field over the whole sphere
    /// ([`FieldDescriptor::half_angle`]).
    pub fn half_angle(&self) -> f32 {
        self.field.half_angle()
    }

    /// The support's inner edge (rad off the axis): a ring's band starts there; 0 on a cap and the
    /// sphere ([`FieldDescriptor::inner_angle`]).
    pub fn inner(&self) -> f32 {
        self.field.inner_angle()
    }

    /// Record seconds its front takes to run `distance` (m) from its origin; none for a front with
    /// no finite positive speed.
    pub fn run_time(&self, distance: f32) -> f32 {
        if self.speed.is_finite() && self.speed > 0.0 {
            distance / self.speed
        } else {
            0.0
        }
    }

    /// How far (m) its front has run `dt` record seconds after it was thrown: negative before, and
    /// for a front with no finite positive speed its longest reach from then on.
    pub fn front(&self, dt: f32) -> f32 {
        if self.speed.is_finite() && self.speed > 0.0 {
            self.speed * dt
        } else if dt >= 0.0 {
            self.max_reach()
        } else {
            dt
        }
    }

    /// Its longest direction's reach (m); 0 with no directions.
    pub fn max_reach(&self) -> f32 {
        self.rays.iter().map(|ray| ray.reach).fold(0.0, f32::max)
    }
}

/// The round's burst ([`crate::damage_cam::Burst`]): when the shell breaks up, the share of it
/// that flies on, and the field its pieces ride.
pub struct BurstPlan {
    /// The record time (s) it burst ([`crate::damage_cam::Burst::t`]).
    pub t: f32,
    /// The nose piece's share of the round's mass where one flies on: its mass over the round's
    /// ([`crate::damage_cam::Projectile::mass_kg`]), from a burst in flight. `None` for a round
    /// that burst at rest, where nothing flies on.
    pub nose: Option<f32>,
    /// Its field's index in [`Plan::cones`], where it threw one.
    pub cone: Option<usize>,
}

/// One direction of a cone that left its origin: unit direction and the reach (m) it is drawn to
/// ([`drawn_reach`]).
#[derive(Clone)]
pub struct Ray {
    pub direction: Vec3,
    pub reach: f32,
}

/// One component of the struck tank, by its name in the tank asset.
pub struct BoxPlan {
    pub name: String,
    pub role: Role,
    /// The centre of its real shape's bounds, for framing; `None` when the tank asset has no
    /// component of that name.
    pub center: Option<Vec3>,
    /// Its HP pool (HP points): the points that disable it whole.
    pub count: u32,
    /// The HP points it showed at the shot ([`crate::damage_cam::ComponentState::shown`]): every
    /// view of a pool shows whole points, rounded up.
    pub hp: u32,
    /// The line's and the fields' dose to it (HP points before conversion,
    /// [`crate::damage_cam::BoxDose`]).
    pub line: f32,
    pub field: f32,
    /// The shown HP points the shot took from it
    /// ([`crate::damage_cam::BoxDose::shown_lost`]): none while its pool keeps the dose
    /// short of a whole point.
    pub lost_hp: u32,
    /// When the picture reaches it: the earlier, in record time, of the line entering it where the
    /// record has it enter and the first debris to dose it arriving
    /// ([`crate::damage_cam::BoxDose::field_at`]), the line first on a tie; a synthetic clip that
    /// names neither reaches it at the contact.
    pub reached_at: Option<Reach>,
    /// Lost before the shot (no hit points left at it), or lost or cooked off by it.
    pub lost: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// The line, at this arc length.
    Line(f32),
    /// A field, at this record time (s).
    Field(f32),
}

impl BoxPlan {
    pub fn dose(&self) -> f32 {
        self.line + self.field
    }

    /// The shot took a shown HP point from it: what the shooter's views show it by.
    pub fn struck(&self) -> bool {
        self.lost_hp > 0
    }

    /// The share of its whole pool gone before the shot: 1 with no hit points left at it.
    pub fn pool_lost_before(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        (1.0 - self.hp as f32 / self.count as f32).clamp(0.0, 1.0)
    }

    /// The share of its whole pool gone once the shot has dosed it, 1 when lost, prior damage
    /// included.
    pub fn pool_lost(&self) -> f32 {
        if self.lost {
            return 1.0;
        }
        if self.count == 0 {
            return 0.0;
        }
        let left = self.hp.saturating_sub(self.lost_hp);
        (1.0 - left as f32 / self.count as f32).clamp(0.0, 1.0)
    }
}

impl Plan {
    /// The plan of `report`, its components' shapes resolved in `shapes`.
    pub fn new(report: &PenetrationReport, shapes: &TankShapes) -> Self {
        Self::with_field_units(
            report,
            shapes,
            (
                spall_cone::cone_unit(),
                spall_cone::BurstFields::shipped().unit(),
            ),
        )
    }

    fn with_field_units(
        report: &PenetrationReport,
        shapes: &TankShapes,
        units: (spall_cone::FieldUnit, spall_cone::FieldUnit),
    ) -> Self {
        let verdict = report.impact.verdict;
        let body = match crate::rounds::RoundRegistry::shipped().body_model(&report.round) {
            Ok(body) => body,
            Err(crate::rounds::RoundError::Unknown { .. }) if report.synthetic => None,
            Err(error) => panic!("the game's damage-model record names its spawned round: {error}"),
        };
        let line = polyline(report);
        let contact = Vec3::from(report.impact.point);
        let contact_arc = line.arc_of(contact);
        let calibre = report.projectile.caliber_mm * 1.0e-3;
        let reach = |metres: f32| metres.min(crate::vfx::diagram().reach_calibres * calibre);
        let left_at = match &report.end {
            RoundEnd::Rest { .. } => None,
            RoundEnd::Left { at } => {
                let at = Vec3::from(*at);
                Some((at, line.arc_of(at)))
            }
        };
        let end_arc = match left_at {
            None => line.length(),
            Some((_, arc)) => (arc + reach(crate::vfx::diagram().run_out_m)).min(line.length()),
        };
        let crossings = report
            .plates
            .iter()
            .map(|plate| Crossing {
                entry: Vec3::from(plate.entry),
                exit: plate.exit.map(Vec3::from),
                external: plate.class == PlateClass::External,
                entry_arc: line.arc_of(Vec3::from(plate.entry)),
            })
            .collect();
        let bounces = report
            .ricochets
            .iter()
            .map(|bounce| Bounce {
                point: Vec3::from(bounce.point),
                normal: Vec3::from(bounce.normal).normalize_or(Vec3::Y),
                incoming: Vec3::from(bounce.incoming).normalize_or(Vec3::NEG_Z),
                outgoing: Vec3::from(bounce.outgoing).normalize_or(Vec3::NEG_Z),
                arc: line.arc_at_time(bounce.t),
            })
            .collect();
        let potency = Potency::of_tank(shapes);
        let drawing = shapes.hard().map(|bodies| &**bodies).zip(potency);
        let burst_field = (report.burst.iter())
            .filter_map(|burst| Some((burst, burst.field.as_ref()?)))
            .map(|(burst, field)| {
                let thrown = Thrown {
                    arc: line.arc_of(Vec3::from(burst.point)),
                    t: burst.t,
                    speed: burst.sideways_mps,
                };
                drawn_burst(field, Vec3::from(burst.point), thrown, units.1, drawing)
            });
        let burst_fields = report.burst.iter().filter(|burst| burst.field.is_some());
        let spall = folded(
            &report.spall,
            calibre,
            PICTURE_FIELDS - burst_fields.count(),
            |a, b| drawing.is_some_and(|(bodies, _)| a_wall_parts(bodies, a, b)),
        );
        let burst_index = spall.len();
        // A cone's front runs at the speed of the leg leaving its own event's node in time: on a
        // reflected path another leg can lie closer in space without belonging to its exit.
        let cones: Vec<Cone> = (spall.iter())
            .map(|exit| {
                let thrown = Thrown {
                    arc: line.arc_of(Vec3::from(exit.origin)),
                    t: exit.t,
                    speed: debris_speed(&report.path, exit.t),
                };
                drawn_spall(exit, thrown, units.0, drawing)
            })
            .chain(burst_field)
            .collect();
        let mass = report.projectile.mass_kg;
        // A nose piece flies on only from a burst in flight: one at rest has no flight to fly on.
        let burst = report.burst.as_ref().map(|b| BurstPlan {
            t: b.t,
            nose: (b.speed_mps > 0.0).then(|| {
                if mass > 0.0 {
                    (b.nose_kg / mass).min(1.0)
                } else {
                    1.0
                }
            }),
            cone: b.field.as_ref().map(|_| burst_index),
        });
        let boxes = report
            .components
            .iter()
            .map(|component| {
                let dose = report.doses.iter().find(|d| d.volume == component.name);
                let (line_dose, field_dose) = dose.map_or((0.0, 0.0), |d| (d.line, d.field));
                let shape = shapes.get(&component.name);
                let center = shape.map(|shape| shape.center());
                let by_line = (line_dose > 0.0)
                    .then(|| dose.and_then(|d| d.entered))
                    .flatten()
                    .map(|entered| {
                        let arc = line.arc_of(Vec3::from(entered));
                        (line.time_at(arc), Reach::Line(arc))
                    });
                let by_field = (field_dose > 0.0)
                    .then(|| dose.and_then(|d| d.field_at))
                    .flatten()
                    .map(|t| (t, Reach::Field(t)));
                let reached_at = (line_dose + field_dose > 0.0).then(|| {
                    by_line
                        .into_iter()
                        .chain(by_field)
                        .reduce(|first, next| if next.0 < first.0 { next } else { first })
                        .map_or(Reach::Line(contact_arc), |(_, reach)| reach)
                });
                let lost_before = component.count > 0 && component.held == 0;
                BoxPlan {
                    name: component.name.clone(),
                    role: component.role,
                    center,
                    count: component.count,
                    hp: component.shown(),
                    line: line_dose,
                    field: field_dose,
                    lost_hp: dose.map_or(0, |dose| dose.shown_lost(component)),
                    reached_at,
                    lost: lost_before
                        || report.consequences.iter().any(|c| {
                            c.volume == component.name
                                && matches!(
                                    c.state,
                                    ConsequenceState::Lost | ConsequenceState::Cookoff
                                )
                        }),
                }
            })
            .collect();
        let normal = Vec3::from(report.impact.normal).normalize_or(Vec3::NEG_Z);
        Self {
            kind: CornerKind::of(verdict),
            verdict: Some(verdict),
            calibre,
            body,
            start_arc: (contact_arc - reach(crate::vfx::diagram().lead_m)).max(0.0),
            contact_arc,
            end_arc,
            left_at,
            crossings,
            impact_point: contact,
            impact_normal: normal,
            incidence: report.impact.incidence_deg.to_radians(),
            bounces,
            stop: report.rested().then(|| line.at(line.length())),
            cones,
            burst,
            boxes,
            tank_bounds: shapes.bounds(),
            bodies: shapes.hard().cloned(),
            potency,
            pictures: Arc::default(),
            line,
        }
    }

    /// The x-ray with no record: `boxes` over the tank `shapes` poses, and no round — no
    /// line, crossing, bounce or cone.
    pub fn bare(shapes: &TankShapes, boxes: Vec<BoxPlan>) -> Self {
        Self {
            kind: CornerKind::Glass,
            verdict: None,
            calibre: 0.0,
            body: None,
            line: Polyline {
                points: Vec::new(),
                arc: Vec::new(),
                times: Vec::new(),
                energy: Vec::new(),
            },
            start_arc: 0.0,
            contact_arc: 0.0,
            end_arc: 0.0,
            left_at: None,
            crossings: Vec::new(),
            impact_point: Vec3::ZERO,
            impact_normal: Vec3::NEG_Z,
            incidence: 0.0,
            bounces: Vec::new(),
            stop: None,
            cones: Vec::new(),
            burst: None,
            boxes,
            tank_bounds: shapes.bounds(),
            bodies: shapes.hard().cloned(),
            potency: Potency::of_tank(shapes),
            pictures: Arc::default(),
        }
    }

    /// How the fields' depth pictures are laid out at the details asked ([`Pictures::of`]): in
    /// [`Self::cones`]' order, from [`Self::bodies`], at the corner's sightings of the record
    /// ([`super::stage::field_sightings`]).
    pub fn lay(&self) -> Lay {
        let cones = self.cones.clone();
        let bodies = self.bodies.clone();
        let sightings = if cones.is_empty() {
            Vec::new()
        } else {
            super::stage::field_sightings(self)
        };
        Box::new(move |details| Pictures::of(&cones, bodies.as_ref(), &sightings, details))
    }

    /// Show the record's pictures in `view`, which asks `detail` of them
    /// ([`RecordAtlas::show`]): every plan of the record lays them out and renders them as one
    /// ([`Self::adopt_pictures`]).
    pub fn show(
        &self,
        view: &mut ViewPictures,
        detail: UVec2,
        images: &mut Assets<Image>,
        jobs: &mut PictureJobs,
    ) {
        self.pictures
            .show(view, detail, || self.lay(), images, jobs);
    }

    /// This plan's pictures, for another plan of the record to adopt.
    pub fn picture_cell(&self) -> &Arc<RecordAtlas> {
        &self.pictures
    }

    /// Take `cell`, another plan's of the same record, as this plan's pictures: the plans of a
    /// record then lay its pictures out and render them as one, at the finest pitch any of their
    /// views asks.
    pub fn adopt_pictures(&mut self, cell: Arc<RecordAtlas>) {
        self.pictures = cell;
    }

    /// Whether the record has the round leave the tank.
    pub fn left(&self) -> bool {
        self.left_at.is_some()
    }

    /// Framing lengths are capped at the presentation data's reach in calibres.
    pub fn reach(&self, metres: f32) -> f32 {
        metres.min(crate::vfx::diagram().reach_calibres * self.calibre)
    }

    /// The line's brightness at arc length `s`: remaining capability over initial, floored.
    pub fn brightness_at(&self, s: f32) -> f32 {
        let line = &self.line;
        for i in 1..line.points.len() {
            if s <= line.arc[i] {
                return line.energy[i].max(crate::vfx::diagram().line_floor);
            }
        }
        line.energy
            .last()
            .copied()
            .unwrap_or(1.0)
            .max(crate::vfx::diagram().line_floor)
    }

    /// The points the corner's camera frames: the drawn line's span and every crossing, the
    /// bounce and each dosed box.
    pub fn framed_points(&self) -> Vec<Vec3> {
        let mut points = vec![
            self.line.at(self.start_arc.max(self.contact_arc - 0.6)),
            self.line.at(self.end_arc),
            self.impact_point,
        ];
        for crossing in &self.crossings {
            points.push(crossing.entry);
            points.extend(crossing.exit);
        }
        points.extend(self.bounces.iter().map(|b| b.point));
        points.extend(
            self.boxes
                .iter()
                .filter(|b| b.dose() > 0.0)
                .filter_map(|b| b.center),
        );
        points
    }

    /// The direction the round travels inside the stopping (or last) crossing.
    pub fn chord_direction(&self) -> Vec3 {
        let at = self
            .crossings
            .last()
            .map_or(self.contact_arc, |c| c.entry_arc);
        self.line.direction_at(at + 1e-3)
    }
}

fn polyline(report: &PenetrationReport) -> Polyline {
    let mut points: Vec<Vec3> = Vec::with_capacity(report.path.len());
    let mut times: Vec<f32> = Vec::with_capacity(report.path.len());
    for node in &report.path {
        let p = Vec3::from(node.point);
        if points
            .last()
            .is_some_and(|last| last.distance(p) < MERGED_M)
        {
            continue;
        }
        points.push(p);
        times.push(node.t);
    }
    let mut arc = vec![0.0];
    let mut speeds = vec![0.0];
    for i in 1..points.len() {
        let length = points[i].distance(points[i - 1]);
        arc.push(arc[i - 1] + length);
        let dt = times[i] - times[i - 1];
        speeds.push(if dt > 0.0 { length / dt } else { 0.0 });
    }
    let initial = speeds.get(1).copied().filter(|v| *v > 0.0).unwrap_or(1.0);
    let mut energy: Vec<f32> = speeds
        .iter()
        .map(|v| ((v / initial).powi(2)).clamp(0.0, 1.0))
        .collect();
    if let Some(first) = energy.first_mut() {
        *first = 1.0;
    }
    Polyline {
        points,
        arc,
        times,
        energy,
    }
}

/// Exits drawn as one ([`folded`]).
struct Group {
    /// The place of its first among all the exits.
    first: usize,
    members: Vec<SpallExit>,
    middle: Vec3,
    /// Its member nearest its middle, with the energy of all.
    drawn: SpallExit,
}

impl Group {
    fn of(first: usize, members: Vec<SpallExit>) -> Self {
        let at = |exit: &SpallExit| Vec3::from(exit.origin);
        let middle = members.iter().map(at).sum::<Vec3>() / members.len() as f32;
        let from = |exit: &SpallExit| at(exit).distance(middle);
        let nearest = (members.iter())
            .min_by(|a, b| from(a).total_cmp(&from(b)))
            .expect("a group is one exit at least");
        let drawn = SpallExit {
            energy: members.iter().map(|exit| exit.energy).sum(),
            ..*nearest
        };
        Self {
            first,
            members,
            middle,
            drawn,
        }
    }
}

/// The cones the debris of `exits` is drawn as, `most` at most: a line's own cone is a thirteenth of
/// what a plate throws, so the picture draws neighbours as one. The two groups of exits whose middles
/// lie nearest join: first those within `calibre` (m) of each other that no wall parts (`parted`, of
/// the exits they are drawn from: a cone drawn short of a wall shows nothing behind it), then any,
/// until `most` are left. Each is drawn from its member nearest its middle, so where a line of the
/// round left something, with the energy of all. For the eye alone: every dose is the record's, thrown
/// exit by exit. In the order of their first exits.
fn folded(
    exits: &[SpallExit],
    calibre: f32,
    most: usize,
    parted: impl Fn(&SpallExit, &SpallExit) -> bool,
) -> Vec<SpallExit> {
    let mut groups: Vec<Group> = (exits.iter().enumerate())
        .map(|(first, exit)| Group::of(first, vec![*exit]))
        .collect();
    // The groups found parted, by their first exits, until one of the two grows.
    let mut walled: BTreeSet<(usize, usize)> = BTreeSet::new();
    let nearest = |groups: &[Group], within: f32, walled: &BTreeSet<(usize, usize)>| {
        (0..groups.len())
            .flat_map(|b| (0..b).map(move |a| (a, b)))
            .map(|(a, b)| (groups[a].middle.distance(groups[b].middle), a, b))
            .filter(|&(apart, a, b)| {
                apart <= within && !walled.contains(&(groups[a].first, groups[b].first))
            })
            .min_by(|one, other| one.0.total_cmp(&other.0))
    };
    loop {
        let (a, b) = match nearest(&groups, calibre, &walled) {
            Some((_, a, b)) if parted(&groups[a].drawn, &groups[b].drawn) => {
                walled.insert((groups[a].first, groups[b].first));
                continue;
            }
            Some((_, a, b)) => (a, b),
            None if groups.len() > most => {
                let any = nearest(&groups, f32::INFINITY, &BTreeSet::new());
                let (_, a, b) = any.expect("more groups than may be drawn are two at least");
                (a, b)
            }
            None => break,
        };
        let joined = groups.remove(b);
        let grown = &mut groups[a];
        let grew = [grown.first, joined.first];
        walled.retain(|(one, other)| !grew.contains(one) && !grew.contains(other));
        let mut members = std::mem::take(&mut grown.members);
        members.extend(joined.members);
        *grown = Group::of(grown.first, members);
    }
    groups.into_iter().map(|group| group.drawn).collect()
}

/// Whether a wall of the struck tank parts exits `a` and `b`: a hard body the debris of one enters on
/// its way to the other, where that lies ahead of it.
fn a_wall_parts(bodies: &HardBodies, a: &SpallExit, b: &SpallExit) -> bool {
    [(a, b), (b, a)].into_iter().any(|(from, to)| {
        let [start, axis, end] = [from.origin, from.axis, to.origin].map(Vec3::from);
        (end - start).dot(axis) > 0.0 && picture::a_wall_before(bodies, start, axis, end)
    })
}

/// The struck tank's hard bodies and its potency: what a field's direction is drawn by
/// ([`drawn_reach`]); `None` without either, when no field is drawn.
type Drawing<'a> = Option<(&'a HardBodies, Potency)>;

/// How far (m) the pen cam draws a direction of a field of law `field`, thrown with `strength` HP
/// points: to where its intensity falls below the floor band, `sqrt(e / T_floor)` with `e` its
/// emission ([`Potency::emission`]).
fn drawn_reach(field: FieldDescriptor, strength: f32, potency: Potency) -> f32 {
    let emission = potency.emission(strength, field.inner_angle(), field.half_angle());
    (emission / potency.floor).sqrt()
}

/// The cone `exit`'s debris is drawn as, thrown as `thrown`, its joules worth `unit` HP points each:
/// each direction out to [`drawn_reach`] or the hard body of the struck tank it meets first
/// ([`picture::body_ahead`]); no direction, and nothing drawn, without `drawing`.
fn drawn_spall(
    exit: &SpallExit,
    thrown: Thrown,
    unit: spall_cone::FieldUnit,
    drawing: Drawing,
) -> Cone {
    let (origin, field) = (Vec3::from(exit.origin), exit.field());
    let axis = Dir3::new(Vec3::from(exit.axis)).expect("a record's admission checks every axis");
    let strength =
        (f64::from(spall_cone::field_strength(exit.energy)) * unit.hp_per_joule()) as f32;
    let shape = ConeShape::new(CONE_STRATA).expect("a cone's strata lie in a shape's domain");
    let spread = (shape.spread(field)).expect("a record's admission checks every law it names");
    let rays = (drawing.iter())
        .flat_map(|&(bodies, potency)| {
            (spread.directions(axis)).map(move |(direction, profile)| {
                let direction = Vec3::from(direction);
                let floor = drawn_reach(field, strength * profile, potency);
                let met = picture::body_ahead(bodies, origin, direction, floor);
                Ray {
                    direction,
                    reach: met.unwrap_or(floor),
                }
            })
        })
        .filter(|ray| ray.reach > 0.0)
        .collect();
    Cone::new(
        origin,
        Vec3::from(axis),
        field,
        CONE_STRATA,
        strength,
        thrown,
        rays,
    )
}

/// The plan's field of a burst at `origin`, thrown as `thrown`, its joules worth `unit` HP points
/// each. A direction ends where the record has it end where a hard body of the struck tank stops it,
/// and otherwise runs on past the record's end to [`drawn_reach`], never short of the record. Drawn
/// on past the record's end (a tank's box, design doc §5, "Containment"), it doses nothing: the
/// record's doses stand. Without `drawing` nothing is drawn and the record's reach stands.
fn drawn_burst(
    burst: &BurstField,
    origin: Vec3,
    thrown: Thrown,
    unit: spall_cone::FieldUnit,
    drawing: Drawing,
) -> Cone {
    let hp = |joules: f32| (f64::from(joules) * unit.hp_per_joule()) as f32;
    let reach = |direction: Vec3, recorded: f32, strength: f32| {
        let floor = drawing.map(|(bodies, potency)| {
            let floor = drawn_reach(burst.field, strength, potency);
            let free =
                floor > recorded && picture::body_ahead(bodies, origin, direction, floor).is_none();
            if free { floor } else { recorded }
        });
        floor.unwrap_or(recorded)
    };
    let rays = (burst.fragments.iter())
        .filter_map(|fragment| {
            let span = Vec3::from(fragment.end) - origin;
            let direction = span.try_normalize()?;
            Some(Ray {
                direction,
                reach: reach(direction, span.length(), hp(fragment.strength)),
            })
        })
        .collect();
    Cone::new(
        origin,
        Vec3::from(burst.axis).normalize_or(Vec3::NEG_Z),
        burst.field,
        burst.fragments.len(),
        hp(burst.strength),
        thrown,
        rays,
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::damage_cam::PenetrationReport;

    pub(crate) fn shapes(report: &PenetrationReport) -> TankShapes {
        let vehicle = report
            .vehicle
            .as_deref()
            .expect("a recorded scenario names its vehicle");
        let kind = crate::kind::shipped().named(vehicle).unwrap();
        TankShapes::met(kind, report)
    }

    fn record(name: &str) -> PenetrationReport {
        let path = crate::assets::asset_root()
            .join("dev/pen_cam")
            .join(format!("{name}.ron"));
        PenetrationReport::load(&path).unwrap()
    }

    /// Every recorded scenario in `assets/dev/pen_cam/`, by name, name-sorted.
    pub(in super::super) fn records() -> Vec<(String, PenetrationReport)> {
        let dir = crate::assets::asset_root().join("dev/pen_cam");
        let mut out: Vec<(String, PenetrationReport)> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let stem = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "ron" && stem != "scenarios")
                    .then(|| (stem.clone(), record(&stem)))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Every recorded scenario, planned on the one vehicle the records name, by [`records`]'
    /// order: the fixture the stage and kill cam tests share. A malformed or unresolved record,
    /// or a second vehicle, is a broken fixture.
    pub(in super::super) struct Library {
        pub records: Vec<Record>,
        /// The struck tank's kind, shared by every record.
        pub tank: &'static crate::kind::Kind,
    }

    pub(in super::super) struct Record {
        pub stem: String,
        pub report: PenetrationReport,
        pub plan: Arc<Plan>,
    }

    impl Library {
        pub(in super::super) fn load() -> Self {
            Self::of(records())
        }

        /// The library of `reports`, planned on the one vehicle they name.
        pub(in super::super) fn of(reports: Vec<(String, PenetrationReport)>) -> Self {
            let vehicle = reports
                .iter()
                .find_map(|(_, report)| report.vehicle.clone())
                .expect("a recorded scenario names its vehicle");
            let records = reports
                .into_iter()
                .map(|(stem, report)| {
                    assert!(
                        report.vehicle.as_deref() == Some(vehicle.as_str()),
                        "{stem}: the records stage one vehicle, {vehicle}"
                    );
                    let unresolved = report.unresolved();
                    assert!(
                        report.synthetic || unresolved.is_empty(),
                        "{stem}: {unresolved:?}"
                    );
                    let plan = Arc::new(Plan::new(&report, &shapes(&report)));
                    Record { stem, report, plan }
                })
                .collect();
            let tank = crate::kind::shipped().named(&vehicle).unwrap();
            Self { records, tank }
        }

        /// Every record as the stage draws it, by the library's index.
        pub(in super::super) fn exhibits(&self) -> super::super::Exhibits {
            super::super::Exhibits(
                self.records
                    .iter()
                    .map(|record| super::super::Exhibit {
                        plan: record.plan.clone(),
                        stance: record.report.stance.clone(),
                        cut: None,
                    })
                    .collect(),
            )
        }
    }

    /// The game's damage model: planned fields convert recorded joules through the correct
    /// mechanism's unit. Potency bands rely on this selection, even when shipped units are equal.
    /// The drawn fields carry all the energy the record threw, each mechanism's at its own unit:
    /// folding the exits loses none. Fixture units deliberately distinguish the two mechanisms
    /// without constraining asset data.
    #[test]
    fn the_planned_fields_hold_what_was_thrown_at_each_mechanisms_unit() {
        let units = (
            spall_cone::FieldUnit::fixture(0.5),
            spall_cone::FieldUnit::fixture(2.0),
        );
        let hp = |joules: f32, unit| {
            let units = crate::ballistics::field_units(joules, unit);
            f64::from(crate::ballistics::hp_before_rounding(units))
        };
        let (mut exits, mut bursts) = (0, 0);
        for (name, report) in records() {
            let plan = Plan::with_field_units(&report, &shapes(&report), units);
            let field = report.burst.as_ref().and_then(|burst| burst.field.as_ref());
            let (spall, burst) = plan
                .cones
                .split_at(plan.cones.len() - usize::from(field.is_some()));
            let emitted = |cones: &[Cone]| -> f64 {
                let share = f64::from(spall_cone::EMITTED_SHARE);
                (cones.iter().map(|cone| f64::from(cone.strength) * share)).sum()
            };
            let thrown = (report.spall.iter().map(|exit| hp(exit.energy, units.0))).sum::<f64>();
            let burst_hp = field.map_or(0.0, |field| {
                hp(field.strength * spall_cone::EMITTED_SHARE, units.1)
            });
            for (got, want) in [(emitted(spall), thrown), (emitted(burst), burst_hp)] {
                assert!(
                    (got - want).abs() <= 1e-5 * want + 1e-6,
                    "{name}: planned {got} HP against the sim's {want} HP"
                );
            }
            exits += report.spall.len();
            bursts += usize::from(field.is_some());
        }
        assert!(exits > 0 && bursts > 0, "{exits} exits, {bursts} bursts");
    }

    /// Debris left within a calibre is drawn as one cone however few there are, then the nearest
    /// groups join until as many are left as may be drawn; a cone stands where a line of the round
    /// left something, with the energy of all it holds and the time and face of the exit it stands
    /// on. A wall between two groups keeps them apart while both may be drawn. Fixture exits along a
    /// line, at the places given (m), each carrying its place's number of joules. A fold that ranks
    /// and drops loses energy; one that joins by order, or at the middle of a group, puts a cone
    /// elsewhere; one across a wall draws nothing behind it.
    #[test]
    fn neighbouring_exits_are_drawn_as_one_cone() {
        let exits = |places: &[f32]| -> Vec<SpallExit> {
            (places.iter().zip(1u8..))
                .map(|(&x, number)| SpallExit {
                    t: f32::from(number),
                    origin: [x, 0.0, 0.0],
                    axis: [0.0, 0.0, -1.0],
                    ratio: 1.0 + f32::from(number),
                    energy: f32::from(number),
                })
                .collect()
        };
        let folded = |places: &[f32], most: usize| -> Vec<(f32, f32, f32)> {
            // A wall at 1.03 m.
            let parted =
                |a: &SpallExit, b: &SpallExit| (a.origin[0] < 1.03) != (b.origin[0] < 1.03);
            let cones = super::folded(&exits(places), 0.1, most, parted);
            for cone in &cones {
                assert_eq!(
                    cone.ratio,
                    1.0 + cone.t,
                    "the face of the exit it stands on"
                );
            }
            (cones.iter())
                .map(|cone| (cone.origin[0], cone.t, cone.energy))
                .collect()
        };
        assert_eq!(folded(&[], 8), []);
        // Three within a calibre of one another's middle, and one apart.
        assert_eq!(
            folded(&[0.0, 1.0, 0.09, 0.05], 8),
            [(0.05, 4.0, 1.0 + 3.0 + 4.0), (1.0, 2.0, 2.0)]
        );
        // All apart: the nearest two groups join, and again, until two are left.
        assert_eq!(
            folded(&[0.0, 5.0, 1.0, 5.5], 2),
            [(0.0, 1.0, 1.0 + 3.0), (5.0, 2.0, 2.0 + 4.0)]
        );
        // Four within a calibre, the wall between them: one cone a side, and one of all where no more
        // may be drawn.
        let across = [1.0, 1.01, 1.025, 1.05];
        assert_eq!(folded(&across, 8), [(1.01, 2.0, 6.0), (1.05, 4.0, 4.0)]);
        assert_eq!(folded(&across, 1), [(1.025, 3.0, 10.0)]);
    }

    /// Exits off one face are drawn as one cone, flat, met aslant or bulging, and exits off two walls
    /// are not: else a wall's debris is drawn short of the next. A check that counts any face on the
    /// straight way finds the rod between its own exits; one that looks along the debris's axis alone
    /// passes the far plate short and the edge plate beside. Fixture: exits each 0.5 mm inside or
    /// outside the face they left, as a message's whole millimetres may put them; two plates 20 mm
    /// thick and 60 mm apart, a third behind them above `y` = 20 mm alone, and a rod of 32 sides and
    /// 50 mm radius.
    #[test]
    fn a_wall_parts_two_walls_exits_and_never_one_faces() {
        use super::super::picture::tests::cuboid;
        let mut parts = (Vec::new(), Vec::new());
        for (x, foot) in [(0.0, -0.5), (0.08, -0.5), (0.16, 0.02)] {
            cuboid(
                Vec3::new(x, foot, -0.5),
                Vec3::new(x + 0.02, 0.5, 0.5),
                &mut parts,
            );
        }
        let (rod, sides) = (Vec3::X * 0.5, 32_u32);
        let base = parts.0.len() as u32;
        for z in [-0.5, 0.5] {
            for side in 0..sides {
                let turn = std::f32::consts::TAU * side as f32 / sides as f32;
                parts
                    .0
                    .push(rod + Vec3::new(0.05 * turn.cos(), 0.05 * turn.sin(), z));
            }
        }
        for side in 0..sides {
            let [a, b] = [side, (side + 1) % sides].map(|side| base + side);
            let [c, d] = [a, b].map(|low| low + sides);
            parts.1.extend([[a, b, d], [a, d, c]]);
            if side > 1 {
                let hub = base;
                parts.1.push([hub, a, a - 1]);
                parts.1.push([hub + sides, a - 1 + sides, a + sides]);
            }
        }
        let bodies = HardBodies::new(parts.0, parts.1);
        let (inside, outside) = (-5.0e-4, 5.0e-4);
        let exit = |at: Vec3, normal: Vec3, off: f32| {
            let axis = (normal + Vec3::X).normalize();
            SpallExit {
                t: 0.0,
                origin: (at + off * normal).to_array(),
                axis: axis.to_array(),
                ratio: 2.0,
                energy: 1.0,
            }
        };
        let off_plate = |x: f32, y: f32, aslant: f32| {
            let off = if y > 0.0 { outside } else { inside };
            let mut exit = exit(Vec3::new(x, y, 0.0), Vec3::X, off);
            exit.axis = Vec3::new(aslant.cos(), aslant.sin(), 0.0).to_array();
            exit
        };
        let off_rod = |turn: f32| {
            let normal = Vec3::new(turn.cos(), turn.sin(), 0.0);
            exit(rod + 0.05 * normal, normal, outside)
        };
        for (a, b, parted, what) in [
            (
                off_plate(0.02, -0.02, 0.5),
                off_plate(0.02, 0.02, 0.5),
                false,
                "one flat face, met aslant",
            ),
            (off_rod(1.2), off_rod(0.3), false, "one bulging face"),
            (
                off_plate(0.02, 0.0, 0.0),
                off_plate(0.10, 0.01, 0.0),
                true,
                "two plates",
            ),
            (
                off_plate(0.02, 0.0, 0.4),
                off_plate(0.10, -0.04, 0.4),
                true,
                "two plates met aslant, the farther exit to the side",
            ),
            (
                off_plate(0.10, 0.0, 0.0),
                off_plate(0.18, 0.05, 0.0),
                true,
                "a plate under the round's edge alone",
            ),
            (
                off_plate(0.10, 0.003, 0.0),
                off_rod(0.2),
                true,
                "a plate and the rod",
            ),
        ] {
            for (a, b) in [(&a, &b), (&b, &a)] {
                assert_eq!(a_wall_parts(&bodies, a, b), parted, "{what}");
            }
        }
    }

    /// For every recorded scenario: the drawn span starts before contact and ends at or after
    /// it, the energy never rises along the path, the plan holds no more fields than the shader
    /// draws, one of debris at least where the record threw any, each from an exit of the record,
    /// and the burst's with a ray for every fragment that left its origin, a box is reached
    /// exactly when it took a dose, and a round rested in a plate stops, where the drawn line ends.
    /// The corner, the x-ray and the kill cam draw every field from the plan, so a field the plan
    /// drops (a burst's, say) is one the corner never draws.
    #[test]
    fn every_record_plans_a_drawable_picture() {
        for (name, report) in records() {
            let plan = Plan::new(&report, &shapes(&report));
            assert!(plan.start_arc <= plan.contact_arc, "{name}");
            assert!(plan.contact_arc <= plan.end_arc + 1e-4, "{name}");
            assert!(plan.end_arc <= plan.line.length() + 1e-4, "{name}");
            for pair in plan.line.energy.windows(2).skip(1) {
                assert!(pair[1] <= pair[0] + 1e-3, "{name}: energy rises");
            }
            let burst = (report.burst.as_ref())
                .and_then(|burst| Some((Vec3::from(burst.point), burst.field.as_ref()?)));
            let spall = &plan.cones[..plan.cones.len() - usize::from(burst.is_some())];
            assert_eq!(spall.is_empty(), report.spall.is_empty(), "{name}");
            assert!(plan.cones.len() <= PICTURE_FIELDS, "{name}");
            for cone in spall {
                let thrown = |exit: &SpallExit| Vec3::from(exit.origin) == cone.origin;
                assert!(report.spall.iter().any(thrown), "{name}: a line's exit");
                assert_eq!(cone.rays.len(), CONE_STRATA, "{name}");
            }
            if let (Some((point, field)), Some(cone)) = (burst, plan.cones.last()) {
                assert_eq!(cone.origin, point, "{name}");
                let left = |fragment: &&crate::damage_cam::Fragment| {
                    (Vec3::from(fragment.end) - point).try_normalize().is_some()
                };
                let left = field.fragments.iter().filter(left).count();
                assert_eq!(cone.rays.len(), left, "{name}");
            }
            let mut rays = plan.cones.iter().flat_map(|cone| &cone.rays);
            assert!(rays.all(|ray| ray.reach > 0.0), "{name}");
            for b in &plan.boxes {
                assert_eq!(b.dose() > 0.0, b.reached_at.is_some(), "{name}: {}", b.name);
            }
            if report.plates.last().is_some_and(|p| p.exit.is_none()) {
                assert!(plan.stop.is_some(), "{name}: rested in a plate");
            }
            for b in &plan.boxes {
                assert!(b.center.is_some(), "{name}: {} has a shape", b.name);
            }
            if let Some(stop) = plan.stop {
                assert_eq!(Some(&stop), plan.line.points.last(), "{name}");
                assert_eq!(plan.end_arc, plan.line.length(), "{name}");
            }
        }
    }

    /// When the picture reaches a component never reads the asset's geometry: every record restated
    /// with its places stripped (a synthetic clip naming no entry and no arrival) plans the same
    /// reach with the asset's shapes as with none.
    #[test]
    fn a_components_reach_never_reads_the_assets_geometry() {
        let mut stripped_any = false;
        for (name, mut report) in records() {
            report.synthetic = true;
            for dose in &mut report.doses {
                stripped_any |= dose.line > 0.0 && dose.entered.is_some();
                dose.entered = None;
                dose.field_at = None;
            }
            let with = Plan::new(&report, &shapes(&report));
            let without = Plan::new(&report, &TankShapes::default());
            for (a, b) in with.boxes.iter().zip(&without.boxes) {
                assert_eq!(a.reached_at, b.reached_at, "{name}: {}", a.name);
            }
        }
        assert!(stripped_any, "a record's line entered a component");
    }

    /// Every recorded outcome is placed by the record itself, and a line dose stripped of its entry
    /// is reported.
    #[test]
    fn every_recorded_outcome_is_placed() {
        let mut stripped = 0;
        for (name, report) in records() {
            assert_eq!(report.unresolved(), Vec::<String>::new(), "{name}");
            let mut broken = report.clone();
            for dose in &mut broken.doses {
                if dose.line > 0.0 {
                    dose.entered = None;
                    stripped += 1;
                }
            }
            if broken != report {
                assert!(!broken.unresolved().is_empty(), "{name}");
            }
        }
        assert!(stripped > 0, "a record's line dosed a component");
    }

    /// A round the record has leave the tank is a round that left, however short the recorded run
    /// past the point it left: the record's own end decides, not the drawn span. Each leaving
    /// record is restated with its path cut 5 cm past the point it left (fixture data).
    #[test]
    fn a_round_that_left_left_however_short_its_run_out() {
        let mut leaving = 0;
        for (name, mut report) in records() {
            let RoundEnd::Left { at } = report.end else {
                continue;
            };
            let at = Vec3::from(at);
            let k = report
                .path
                .iter()
                .position(|p| Vec3::from(p.point).distance(at) < 1.0e-5)
                .expect("where the round left is a point of its path");
            let Some(next) = report.path.get(k + 1).copied() else {
                continue;
            };
            let leg = Vec3::from(next.point) - at;
            report.path.truncate(k + 1);
            report.path.push(crate::damage_cam::PathPoint {
                t: report.path[k].t + (next.t - report.path[k].t) * 0.05 / leg.length(),
                point: (at + leg.normalize() * 0.05).to_array(),
            });
            let plan = Plan::new(&report, &shapes(&report));
            assert!(plan.left(), "{name}");
            assert!(plan.stop.is_none(), "{name}");
            leaving += 1;
        }
        assert!(leaving > 0, "a record leaves the tank");
    }
}
