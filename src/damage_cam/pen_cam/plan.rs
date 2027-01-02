//! What the corner, the x-ray, the kill cam's lesson and the page after the battle take of one record of the game's
//! damage model (game state only), and nothing else: the line as an arc-length polyline, the plate it is about, the
//! burst, each component's HP before and after and the moment the picture reaches it, and the way it is told ([`Way`]). Positions are in the record's frame (hull-local, metres), times the record's own (s, 0 at the
//! contact); the corner plays them slowed (`super::timeline::Pace`).
//!
//! Whether the round stopped, where it left the tank and where the line entered a component are the
//! record's own facts; nothing here re-derives them from geometry. What needs the tank's shapes is
//! [`super::telling`]'s.

use bevy::prelude::*;

use super::bodies::Body;
use crate::ballistics::RoundBody;
use crate::damage_cam::{
    BurstField, ConsequenceState, MERGED_M, PenetrationReport, PlateClass, RoundEnd, ShotVerdict,
};
use crate::rounds::{RoundError, RoundFacts, RoundRegistry};

/// Resolution: two arc lengths this close (m) name the same line point: a node's arc against
/// [`Polyline::arc_of`] for that node. DERIVED: arc lengths are f32 sums of legs under 100 m,
/// so their rounding is under 1e-5 m; nodes are at least 1e-6 m apart ([`Polyline::of`] merges closer
/// ones) and a leg shorter than this is never one a tracer flies.
const LEG_EPS_M: f32 = 1.0e-4;

/// How a record is told.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// The tank opened along the path through the plate that held the round, `crossings[plate]`.
    Cut { plate: usize },
    /// The tank from outside, and the round off it at the line's arc length `turn`.
    Bounce { turn: f32 },
    /// A bounce by the angle the round came at to the face of this `normal`, out of it: the tank from outside, or where it
    /// `is_cut`, opened in the plane of that angle. The record's line is that of the round's middle and turns `lift` over
    /// the face (m); this plan's line lies so much lower, where the round's side went, so that it turns where the two
    /// touched: [`Plan::entry`].
    Angle {
        turn: f32,
        normal: Vec3,
        lift: f32,
        is_cut: bool,
    },
    /// The tank from outside: the shot took nothing that lies in it. Where it `is_cut`, opened along the path too.
    Outside { is_cut: bool },
    /// The tank as glass round what the shot took HP from; where it `is_cut`, opened along the path in place of that.
    Glass { is_cut: bool },
}

impl Way {
    /// Whether the tank is opened.
    pub(super) fn is_cut(self) -> bool {
        match self {
            Self::Cut { .. } => true,
            Self::Bounce { .. } => false,
            Self::Angle { is_cut, .. } | Self::Outside { is_cut } | Self::Glass { is_cut } => {
                is_cut
            }
        }
    }
}

/// The record, prepared for drawing.
pub struct Plan {
    pub way: Way,
    pub verdict: ShotVerdict,
    /// Calibre (m).
    pub calibre: f32,
    /// The round's authored model, resolved by the record's round key. An authored absence or an unregistered
    /// synthetic round draws none.
    pub(crate) body: Option<&'static crate::rounds::BodyModel>,
    pub line: Polyline,
    /// The arc length of the contact, and how far along the picture follows the round (m).
    pub contact_arc: f32,
    pub end_arc: f32,
    /// The arc length at which the round left the tank; `None` when it rested or burst.
    pub left_arc: Option<f32>,
    pub crossings: Vec<Crossing>,
    /// The node of the body the shot is about: the plate that held it, else the first main armour it went into,
    /// else whatever it met first. `None` where it met components alone.
    pub struck: Option<String>,
    /// Where it went into that body; the impact point where it went into none.
    pub entry: Vec3,
    pub impact_point: Vec3,
    /// Out of the face met first.
    pub impact_normal: Vec3,
    pub burst: Option<BurstPlan>,
    pub boxes: Vec<BoxPlan>,
}

/// The path as points with cumulative arc length and the record's time at each: one leg at least.
pub struct Polyline {
    pub points: Vec<Vec3>,
    pub arc: Vec<f32>,
    /// Never decreasing along the path, as the record's self-consistency check holds every record to.
    pub times: Vec<f32>,
}

impl Polyline {
    fn of(report: &PenetrationReport) -> Self {
        let mut line = Self {
            points: Vec::with_capacity(report.path.len()),
            arc: Vec::with_capacity(report.path.len()),
            times: Vec::with_capacity(report.path.len()),
        };
        for node in &report.path {
            let point = Vec3::from(node.point);
            let run = match line.points.last() {
                Some(last) if last.distance(point) < MERGED_M => continue,
                Some(last) => line.length() + last.distance(point),
                None => 0.0,
            };
            line.points.push(point);
            line.arc.push(run);
            line.times.push(node.t);
        }
        line
    }

    pub fn length(&self) -> f32 {
        *(self.arc.last()).expect("a record's admission refuses a path without length")
    }

    /// The leg, by the point it ends at, that holds arc length `s`, and how far along it that is.
    fn leg_at(&self, s: f32) -> (usize, f32) {
        let leg =
            (self.arc[1..].iter().position(|&end| s <= end)).map_or(self.arc.len() - 1, |i| i + 1);
        let (from, to) = (self.arc[leg - 1], self.arc[leg]);
        (leg, ((s - from) / (to - from)).clamp(0.0, 1.0))
    }

    /// The point at arc length `s`, the line's ends past them.
    pub fn at(&self, s: f32) -> Vec3 {
        let (leg, along) = self.leg_at(s);
        self.points[leg - 1].lerp(self.points[leg], along)
    }

    /// The unit direction of travel just past arc length `s`, so a node's arc names the leg leaving it.
    pub fn way(&self, s: f32) -> Vec3 {
        let (leg, _) = self.leg_at(s + LEG_EPS_M);
        (self.points[leg] - self.points[leg - 1]).normalize()
    }

    /// The record time (s) at arc length `s`, linear along each leg.
    pub fn time_at(&self, s: f32) -> f32 {
        let (leg, along) = self.leg_at(s);
        self.times[leg - 1].lerp(self.times[leg], along)
    }

    /// The arc length the round's nose stands at at record time `t` (s), linear along each leg; the line's ends
    /// before its first and past its last time.
    pub fn arc_at_time(&self, t: f32) -> f32 {
        let Some(leg) = self.times.iter().position(|&time| t < time) else {
            return self.length();
        };
        if leg == 0 {
            return 0.0;
        }
        let (from, to) = (self.times[leg - 1], self.times[leg]);
        self.arc[leg - 1].lerp(self.arc[leg], (t - from) / (to - from))
    }

    /// The arc length of the point on the line nearest `p`.
    pub fn arc_of(&self, p: Vec3) -> f32 {
        let mut best = (f32::INFINITY, 0.0);
        for i in 1..self.points.len() {
            let (a, span) = (self.points[i - 1], self.points[i] - self.points[i - 1]);
            let f = ((p - a).dot(span) / span.length_squared()).clamp(0.0, 1.0);
            let d = p.distance(a + span * f);
            if d < best.0 {
                best = (d, self.arc[i - 1].lerp(self.arc[i], f));
            }
        }
        best.1
    }
}

/// One armour crossing.
pub struct Crossing {
    /// The node of its body, and which of that node's substances it is, where it has several.
    pub node: String,
    pub substance: Option<String>,
    /// How wide what went into it was (m): [`into_armour`].
    pub width: f32,
    pub entry: Vec3,
    /// `None` where the round rests in it.
    pub exit: Option<Vec3>,
    pub entry_arc: f32,
    pub t: f32,
}

impl Crossing {
    /// Whether `body` is of what the round went through.
    pub(super) fn is_of(&self, body: &Body) -> bool {
        let substance = (body.mesh.substance.as_ref()).map(|matter| &*matter.name);
        body.node == self.node
            && (self.substance.is_none() || self.substance.as_deref() == substance)
    }
}

/// What of the `round` of `report` goes into armour at the record time `t`: its penetrator, or the nose piece that flew on
/// from its burst.
pub(super) fn into_armour(round: &RoundFacts, report: &PenetrationReport, t: f32) -> RoundBody {
    match &report.burst {
        Some(burst) if burst.t <= t => {
            (round.burst.as_ref())
                .expect("only a round with a burst block bursts")
                .nose
        }
        _ => round.penetrator(),
    }
}

/// Where a round burst.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// In the tank: past the main plate that let the round in.
    Inside,
    Outside,
}

/// The round's burst ([`crate::damage_cam::Burst`]).
pub struct BurstPlan {
    /// The record time (s) it burst.
    pub t: f32,
    pub place: Place,
    pub point: Vec3,
    /// How fast (m/s) its pieces fly.
    pub speed: f32,
    pub field: Option<BurstField>,
}

/// One component of the struck tank, by its name in the tank asset.
#[derive(Clone)]
pub struct BoxPlan {
    pub name: String,
    /// The HP points it showed at the shot ([`crate::damage_cam::ComponentState::shown`]): every
    /// view of a pool shows whole points, rounded up.
    pub hp: u32,
    /// The shown HP points the shot took from it
    /// ([`crate::damage_cam::BoxDose::shown_lost`]): none while its pool keeps the dose
    /// short of a whole point.
    pub lost_hp: u32,
    /// Where the record has the line enter it, if it dosed it.
    pub entered: Option<Vec3>,
    /// Whether a field dosed it.
    pub is_in_field: bool,
    /// The record time (s) the picture reaches it: the earlier of the line entering it and the first debris to
    /// dose it arriving ([`crate::damage_cam::BoxDose::field_at`]); a synthetic clip that names neither reaches
    /// it at the contact. `None` for one the shot did not dose.
    pub reached_at: Option<f32>,
    /// Out of action before the shot: no hit points left at it.
    pub was_lost: bool,
    /// Out of action after it: before, or emptied or cooked off by it.
    pub lost: bool,
}

impl BoxPlan {
    /// The shot took a shown HP point from it, or its last.
    pub fn struck(&self) -> bool {
        self.lost_hp > 0 || (self.lost && !self.was_lost)
    }

    /// The shot put it out of action.
    pub fn put_out(&self) -> bool {
        self.lost && self.struck()
    }
}

impl Plan {
    /// The plan of `report` as the corner tells it.
    pub fn new(report: &PenetrationReport) -> Self {
        let verdict = report.impact.verdict;
        let round = match RoundRegistry::shipped().get(&report.round) {
            Ok(round) => Some(round),
            Err(RoundError::Unknown { .. }) if report.synthetic => None,
            Err(error) => panic!("the game's damage-model record names its spawned round: {error}"),
        };
        let line = Polyline::of(report);
        let impact_point = Vec3::from(report.impact.point);
        let contact_arc = line.arc_of(impact_point);
        let calibre = report.projectile.caliber_mm * 1.0e-3;
        let look = crate::vfx::diagram();
        let left_arc = match &report.end {
            RoundEnd::Rest { .. } => None,
            RoundEnd::Left { at } => Some(line.arc_of(Vec3::from(*at))),
        };
        let end_arc = left_arc.map_or(line.length(), |left| {
            let past = look.run_out_m.min(look.reach_calibres * calibre);
            (left + past).min(line.length())
        });
        let crossings: Vec<Crossing> = (report.plates.iter())
            .map(|plate| Crossing {
                node: body_of(&plate.name).to_owned(),
                substance: substance_of(&plate.name).map(str::to_owned),
                width: (round.as_ref())
                    .map_or(calibre, |round| into_armour(round, report, plate.t).caliber),
                entry: Vec3::from(plate.entry),
                exit: plate.exit.map(Vec3::from),
                entry_arc: line.arc_of(Vec3::from(plate.entry)),
                t: plate.t,
            })
            .collect();
        let held = crossings
            .iter()
            .rposition(|crossing| crossing.exit.is_none());
        let bounce = report.ricochets.first();
        let main = report
            .plates
            .iter()
            .position(|plate| plate.class == PlateClass::Main);
        let about = held.filter(|_| verdict == ShotVerdict::NonPen).or(main);
        let about = crossings.get(about.unwrap_or(0));
        let struck = (about.map(|crossing| &*crossing.node))
            .or(bounce.map(|bounce| body_of(&bounce.volume)))
            .map(str::to_owned);
        let entry = about.map_or(impact_point, |crossing| crossing.entry);
        let boxes: Vec<BoxPlan> = report
            .components
            .iter()
            .map(|component| {
                let dose = report
                    .doses
                    .iter()
                    .find(|dose| dose.volume == component.name);
                let by_line = dose.filter(|dose| dose.line > 0.0);
                let by_field = dose.filter(|dose| dose.field > 0.0);
                let entered = by_line.and_then(|dose| dose.entered).map(Vec3::from);
                let line_at = entered.map(|at| line.time_at(line.arc_of(at)));
                let reached = [line_at, by_field.and_then(|dose| dose.field_at)];
                let was_lost = component.count > 0 && component.held == 0;
                BoxPlan {
                    name: component.name.clone(),
                    hp: component.shown(),
                    lost_hp: dose.map_or(0, |dose| dose.shown_lost(component)),
                    entered,
                    is_in_field: by_field.is_some(),
                    reached_at: (by_line.or(by_field)).map(|_| {
                        reached
                            .into_iter()
                            .flatten()
                            .reduce(f32::min)
                            .unwrap_or(0.0)
                    }),
                    was_lost,
                    lost: was_lost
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
        let way = match (verdict, held, bounce) {
            _ if boxes.iter().any(BoxPlan::put_out) => Way::Glass { is_cut: false },
            (ShotVerdict::NonPen, Some(plate), _) if report.burst.is_none() => Way::Cut { plate },
            (ShotVerdict::Ricochet, _, Some(bounce)) => Way::Bounce {
                turn: line.arc_at_time(bounce.t),
            },
            (ShotVerdict::NonPen, ..) if !boxes.iter().any(BoxPlan::struck) => {
                Way::Outside { is_cut: false }
            }
            _ => Way::Glass { is_cut: false },
        };
        Self {
            way,
            verdict,
            calibre,
            body: round.and_then(|round| round.effects.body),
            contact_arc,
            end_arc,
            left_arc,
            crossings,
            struck,
            entry,
            impact_point,
            impact_normal: Vec3::from(report.impact.normal).normalize_or(Vec3::Y),
            burst: report.burst.as_ref().map(|burst| BurstPlan {
                t: burst.t,
                place: place_of(burst.t, report, left_arc.map(|left| line.time_at(left))),
                point: Vec3::from(burst.point),
                speed: burst.sideways_mps,
                field: burst.field.clone(),
            }),
            boxes,
            line,
        }
    }

    /// Whether the picture is about what is on the tank and not in it.
    pub fn is_outside(&self) -> bool {
        !matches!(self.way, Way::Glass { .. })
    }

    /// Whether `report` tells the most of a tank that is opened: a plate held the round, or it came off one.
    pub(super) fn is_of_plate(report: &PenetrationReport) -> bool {
        matches!(Self::new(report).way, Way::Cut { .. } | Way::Bounce { .. })
    }

    /// The plan of `report` as the page after the battle has it, the tank opened or not: a bounce by its angle, and any other
    /// as the corner does, or opened along the path.
    pub(super) fn on_page(report: &PenetrationReport, is_cut: bool) -> Self {
        let plan = Self::new(report);
        let way = match plan.way {
            Way::Bounce { turn } => return plan.by_angle(turn, report, is_cut),
            Way::Cut { .. } if !is_cut => Way::Outside { is_cut },
            Way::Outside { .. } => Way::Outside { is_cut },
            Way::Glass { .. } => Way::Glass { is_cut },
            way @ (Way::Cut { .. } | Way::Angle { .. }) => way,
        };
        Self { way, ..plan }
    }

    /// Of a round that `report` has come off a plate at `turn`: [`Way::Angle`].
    fn by_angle(self, turn: f32, report: &PenetrationReport, is_cut: bool) -> Self {
        let bounce = (report.ricochets.first()).expect("a bounce is told of a record that has one");
        let normal = Vec3::from(bounce.normal).normalize();
        let lift = (self.line.at(turn) - Vec3::from(bounce.point)).dot(normal);
        let mut plan = Self {
            way: Way::Angle {
                turn,
                normal,
                lift,
                is_cut,
            },
            struck: Some(body_of(&bounce.volume).to_owned()),
            ..self
        };
        for point in &mut plan.line.points {
            *point -= normal * lift;
        }
        plan.entry = plan.line.at(turn);
        plan
    }

    /// The plan of `report` over a tank shown as glass, whatever the corner makes of it.
    pub fn through_glass(report: &PenetrationReport) -> Self {
        Self {
            way: Way::Glass { is_cut: false },
            ..Self::new(report)
        }
    }
}

/// Where the round of `report` burst at the record time `t`, if it `left` the tank at that one. No burst lies within a
/// crossing: one that comes due there comes where the round is through (`ballistics::follow_crossing`).
fn place_of(t: f32, report: &PenetrationReport, left: Option<f32>) -> Place {
    /// Resolution, seconds: the wire tells no two times apart that are nearer.
    const MOMENT: f32 = 1e-6;
    let mut through = (report.plates.iter())
        .filter(|plate| plate.class == PlateClass::Main && plate.exit.is_some());
    let is_in = through.any(|plate| plate.t < t);
    if is_in && left.is_none_or(|left| t < left - MOMENT) {
        Place::Inside
    } else {
        Place::Outside
    }
}

/// The node of a volume that a record names, which may be one primitive of it: `node/substance#place`.
fn body_of(volume: &str) -> &str {
    volume.split_once('/').map_or(volume, |(node, _)| node)
}

/// The substance of that primitive.
fn substance_of(volume: &str) -> Option<&str> {
    let (_, primitive) = volume.split_once('/')?;
    primitive.split('#').next()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::kind::Kind;

    /// Every recorded scenario in `assets/dev/pen_cam/`, by name, name-sorted.
    pub(in super::super) fn records() -> Vec<(String, PenetrationReport)> {
        let dir = crate::assets::asset_root().join("dev/pen_cam");
        let mut out: Vec<(String, PenetrationReport)> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let stem = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "ron" && stem != "scenarios")
                    .then(|| (stem, PenetrationReport::load(&path).unwrap()))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Every recorded scenario, planned, in the order of [`records`].
    pub(in super::super) struct Library {
        pub records: Vec<Record>,
    }

    pub(in super::super) struct Record {
        pub stem: String,
        pub report: PenetrationReport,
        pub plan: Plan,
        /// The struck tank's.
        pub kind: &'static Kind,
    }

    impl Library {
        pub(in super::super) fn load() -> Self {
            let record = |(stem, report): (String, PenetrationReport)| {
                let vehicle = (report.vehicle.as_deref()).expect("a scenario names its vehicle");
                Record {
                    plan: Plan::new(&report),
                    kind: crate::kind::shipped().named(vehicle).unwrap(),
                    stem,
                    report,
                }
            };
            Self {
                records: records().into_iter().map(record).collect(),
            }
        }
    }

    /// A record is told by what it did, whatever its verdict is called: through glass where anything went out of
    /// action, by a cut through the plate the round rests in where it came no farther, from outside where it bounced.
    /// The player takes the way for the outcome. Every way is among the recordings. Mutants: a cut of a tank that lost
    /// a crew member; one through a plate the round came out of; a bounce shown somewhere else on the line.
    #[test]
    fn a_record_is_told_by_what_it_did() {
        let (mut cut, mut bounced, mut glass) = (0, 0, 0);
        for Record {
            stem, report, plan, ..
        } in Library::load().records
        {
            let is_any_out = plan.boxes.iter().any(BoxPlan::put_out);
            match plan.way {
                Way::Cut { plate } => {
                    assert!(!is_any_out, "{stem}: what went out of action is not shown");
                    let RoundEnd::Rest { volume } = &report.end else {
                        panic!("{stem}: a cut for a round that is not in the tank");
                    };
                    assert_eq!(body_of(volume), plan.crossings[plate].node, "{stem}");
                    cut += 1;
                }
                Way::Bounce { turn } => {
                    assert!(!is_any_out, "{stem}: what went out of action is not shown");
                    let bounce = &report.ricochets[0];
                    let ways = [plan.line.way(turn - 0.01), plan.line.way(turn)];
                    for (way, of_record) in ways.into_iter().zip([bounce.incoming, bounce.outgoing])
                    {
                        let off = way.angle_between(Vec3::from(of_record));
                        assert!(off < 1e-2, "{stem}: {off} rad off the bounce's way");
                    }
                    bounced += 1;
                }
                Way::Angle { .. } => panic!("{stem}: an angle is the page's alone"),
                Way::Outside { is_cut } => {
                    assert!(!is_cut && !plan.boxes.iter().any(BoxPlan::struck), "{stem}")
                }
                Way::Glass { is_cut } => {
                    assert!(!is_cut, "{stem}: a section is the page's alone");
                    glass += 1;
                }
            }
        }
        assert!(
            cut > 0 && bounced > 0 && glass > 0,
            "{cut}, {bounced}, {glass}"
        );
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
            let plan = Plan::new(&report);
            assert!(plan.left_arc.is_some(), "{name}");
            leaving += 1;
        }
        assert!(leaving > 0, "a record leaves the tank");
    }
}
