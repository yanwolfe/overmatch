//! What the page says of a hit: the armour the round had before it and what it had against that, the angle of a bounce,
//! and what became of each part. The record has what each plate cost the round and how far it came; the rest is the
//! game's own laws, asked again. A figure that they do not give is left out. The game's damage model, game state only.

use bevy::prelude::*;

use crate::ballistics::plate_capacity::PlateCapacity;
use crate::ballistics::{WalkLaws, capability};
use crate::damage_cam::pen_cam::bodies::{self, Body, Part};
use crate::damage_cam::pen_cam::plan::{BoxPlan, Crossing, Plan, Way};
use crate::damage_cam::pen_cam::rays::{Rays, bounds};
use crate::damage_cam::pen_cam::telling::{Piece, steel_left};
use crate::damage_cam::{PenetrationReport, Plate, PlateClass, ShotVerdict};
use crate::kind::Kind;
use crate::kind::words::filled;
use crate::rounds::RoundRegistry;
use crate::tank_viewer::page_look;

pub(super) struct Figures {
    pub(super) verdict: ShotVerdict,
    pub(super) is_burst: bool,
    /// What was hit, where the round met it, and the unit way it came.
    pub(super) struck: String,
    pub(super) at: Vec3,
    pub(super) along: Vec3,
    /// What the verdict is about: where a plate held the round or let it in; where it came off one, along the scar, clear
    /// of the angle.
    pub(super) about: Vec3,
    /// The armour the round met until it was in the tank or held, in its order; or the plate it came off.
    pub(super) plates: Vec<Met>,
    /// How much of that armour the round had in it (m), along its way: as far as it came, or would just have come
    /// through. `None` where no plate held it or let it in.
    pub(super) went: Option<f32>,
    /// Of a bounce.
    pub(super) angle: Option<Angle>,
    pub(super) round: RoundSays,
    /// In the order of the plan's.
    pub(super) parts: Vec<PartSays>,
    pub(super) names: Vec<Name>,
    /// Of the hit that knocked the tank out.
    pub(super) crew: Option<Crew>,
}

/// A plate as the round met it; what was fitted together is one.
pub(super) struct Met {
    pub(super) nodes: Vec<String>,
    pub(super) says: String,
    /// How thick it is square to its face, and how much of it lay on the round's way (m).
    pub(super) thick: f32,
    pub(super) line: f32,
    /// How far the round came in it, if it held it (m).
    pub(super) held: Option<f32>,
    pub(super) angle: Angle,
}

/// The round, at the tank.
pub(super) struct RoundSays {
    pub(super) says: String,
    /// How fast it was as it met the tank, and as it left the armour it came through (m/s).
    pub(super) speed: f32,
    pub(super) left: Option<f32>,
    pub(super) burst_on_impact: bool,
    pub(super) calibre: f32,
    /// Its base, where it stands in a plate that held it.
    pub(super) base: Option<Vec3>,
}

/// A part, in HP points.
pub(super) struct PartSays {
    pub(super) says: String,
    /// What its pool holds when it is whole, what it held at the shot, and what it lost.
    pub(super) pool: u32,
    pub(super) hp: u32,
    pub(super) lost: u32,
    pub(super) was_out: bool,
    pub(super) by: Vec<&'static str>,
}

/// The angle between the way a round came and the perpendicular of the face it met, at the point where it did.
#[derive(Clone)]
pub(super) struct Angle {
    pub(super) at: Vec3,
    /// Units, out of the face: its perpendicular, and back along the round's way.
    pub(super) normal: Vec3,
    pub(super) back: Vec3,
}

impl Angle {
    pub(super) fn radians(&self) -> f32 {
        self.normal.angle_between(self.back)
    }
}

/// What a hit put out of action, and a point over it.
pub(super) struct Name {
    pub(super) says: String,
    /// It, or the first of several shells, by its place in [`Figures::parts`].
    pub(super) part: usize,
    pub(super) at: Vec3,
}

/// Of so many crew, those in action.
pub(super) struct Crew {
    pub(super) up: usize,
    pub(super) of: usize,
}

impl Figures {
    pub(super) fn of(
        kind: &Kind,
        report: &PenetrationReport,
        plan: &Plan,
        pieces: &[Piece],
        is_knockout: bool,
    ) -> Self {
        let bodies = bodies::of(kind, &report.stance);
        let wall = layers(&bodies, report, plan).and_then(|all| wall(all, report));
        let (layers, went) = match wall {
            Some((layers, went)) => (layers, Some(went)),
            None => (off(&bodies, plan).into_iter().collect(), None),
        };
        let left = (layers.last())
            .filter(|_| went.is_some())
            .and_then(|last| last.left(plan));
        // What is said of the plate stands where the round went into it.
        let arc = plan.line.arc_of(plan.entry);
        let first = || (plan.boxes.iter().find(|part| part.struck())).map(|part| &*part.name);
        let struck = (plan.struck.as_deref()).or_else(first);
        let crew = || (plan.boxes.iter()).filter(|part| of_part(&bodies, &part.name) == Part::Crew);
        Self {
            verdict: plan.verdict,
            is_burst: plan.burst.is_some(),
            struck: struck.map_or_else(String::new, |node| named(kind, node)),
            at: plan.entry,
            along: plan.line.way((arc - BEFORE).max(0.0)),
            about: about(plan),
            plates: layers.into_iter().map(|layer| layer.says(kind)).collect(),
            went,
            round: RoundSays {
                says: (RoundRegistry::shipped().name(&report.round))
                    .expect("a match's record names a round of this build")
                    .to_owned(),
                speed: report.projectile.speed_mps,
                left,
                burst_on_impact: plan.burst.is_some() && plan.verdict != ShotVerdict::Penetration,
                calibre: plan.calibre,
                base: match (plan.way, &plan.burst, plan.body) {
                    (Way::Cut { .. }, None, Some(body)) => {
                        let end = plan.line.length();
                        Some(plan.line.at(end) - plan.line.way(end) * body.length_m)
                    }
                    _ => None,
                },
            },
            parts: parts(kind, &bodies, report, plan, pieces),
            angle: match plan.way {
                Way::Angle { turn, normal, .. } => Some(Angle {
                    at: plan.entry,
                    normal,
                    back: -plan.line.way((turn - BEFORE).max(0.0)),
                }),
                _ => None,
            },
            names: names(kind, &bodies, plan),
            crew: is_knockout.then(|| Crew {
                up: crew().filter(|part| !part.lost).count(),
                of: crew().count(),
            }),
        }
    }
}

/// Resolution, metres: so far before a point of the line its way there is that which it came.
const BEFORE: f32 = 1e-3;

/// [`Met`], as it is reckoned.
struct Layer {
    nodes: Vec<String>,
    /// Where the round went into it, the face's normal there, the unit way through it, and how much of it lay on that (m).
    at: Vec3,
    normal: Vec3,
    along: Vec3,
    line: f32,
    /// How far the round came in it, if it held it (m).
    held: Option<f32>,
    /// How thick it is there, square to its face (m).
    thick: f32,
    /// What it cost the round (reference-mm).
    cost: f32,
    is_main: bool,
}

impl Layer {
    fn says(self, kind: &Kind) -> Met {
        Met {
            says: named(kind, &self.nodes[0]),
            thick: self.thick,
            line: self.line,
            held: self.held,
            angle: Angle {
                at: self.at,
                normal: self.normal,
                back: -self.along,
            },
            nodes: self.nodes,
        }
    }

    /// How fast the round left it (m/s), by the first leg of its path after it that the record gives a time; `None` where
    /// it stayed, or its path ends with the plate.
    fn left(&self, plan: &Plan) -> Option<f32> {
        /// Resolution, metres: a leg that ends sooner past the plate may lie in it still.
        const PAST: f32 = 0.01;
        if self.held.is_some() {
            return None;
        }
        let line = &plan.line;
        let out = line.arc_of(self.at + self.along * self.line) + PAST;
        let legs = line.arc.windows(2).zip(line.times.windows(2));
        let mut timed = legs.filter(|(arc, time)| arc[1] > out && time[1] > time[0]);
        (timed.next()).map(|(arc, time)| (arc[1] - arc[0]) / (time[1] - time[0]))
    }
}

/// Resolution, metres: a face is looked for so far to either side of where the record has it.
const NEAR: f32 = 0.02;
/// Resolution, metres: one line, as thin as the walk takes one.
const HAIR: f32 = 1e-3;

/// The plate a round came off; `None` for any other hit, or where the tank's shapes have no face there.
fn off(bodies: &[Body], plan: &Plan) -> Option<Layer> {
    let Way::Angle { turn, normal, .. } = plan.way else {
        return None;
    };
    let node = (plan.struck.as_deref()).expect("a bounce names the volume it was off");
    let rays = Rays::new((bodies.iter()).filter(|body| body.node == node));
    let face = rays.entered(plan.entry + normal * NEAR, -normal, 2.0 * NEAR)?;
    let met = plan.entry + normal * (NEAR - face.at);
    let thick = steel_left(&rays, met, -normal, 0.0, HAIR);
    let along = plan.line.way((turn - BEFORE).max(0.0));
    Some(Layer {
        nodes: vec![node.to_owned()],
        at: plan.entry,
        normal,
        along,
        line: thick / -along.dot(normal),
        held: None,
        thick,
        cost: 0.0,
        is_main: false,
    })
}

/// Every plate of `report` in the order met; `None` where the tank's shapes have no face where the record has one.
fn layers(bodies: &[Body], report: &PenetrationReport, plan: &Plan) -> Option<Vec<Layer>> {
    let layer = |(plate, crossing): (&Plate, &Crossing)| {
        let end = (crossing.exit).unwrap_or_else(|| plan.line.at(plan.line.length()));
        let run = end.distance(crossing.entry);
        let along = (end - crossing.entry).try_normalize();
        let along = along.unwrap_or_else(|| plan.line.way(crossing.entry_arc));
        let rays = Rays::new((bodies.iter()).filter(|body| body.node == crossing.node));
        let face = rays.entered(crossing.entry - along * NEAR, along, 2.0 * NEAR)?;
        let met = crossing.entry - along * (NEAR - face.at);
        let held = crossing.exit.is_none().then_some(run);
        Some(Layer {
            nodes: vec![crossing.node.clone()],
            at: crossing.entry,
            normal: face.normal,
            along,
            line: held.map_or(run, |run| {
                run + steel_left(&rays, crossing.entry, along, run, plan.calibre)
            }),
            held,
            thick: steel_left(&rays, met, -face.normal, 0.0, HAIR),
            cost: plate.cost_mm,
            is_main: plate.class == PlateClass::Main,
        })
    };
    (report.plates.iter().zip(&plan.crossings))
        .map(layer)
        .collect()
}

/// The armour of `layers` that decided it, and how much of it the round had in it (m): until the first main plate it went
/// through, with what lies against that; or all of it, the last of which held the round. `None` for a hit that no plate
/// decided.
fn wall(mut layers: Vec<Layer>, report: &PenetrationReport) -> Option<(Vec<Layer>, f32)> {
    let round = (RoundRegistry::shipped().get(&report.round))
        .expect("a match's record names a round of this build")
        .penetrator();
    let lines = |layers: &[Layer]| layers.iter().map(|layer| layer.line).sum::<f32>();
    match report.impact.verdict {
        ShotVerdict::NonPen => {
            let (last, before) = layers.split_last()?;
            let went = lines(before) + last.held?;
            Some((layers, went))
        }
        ShotVerdict::Penetration => {
            let first = layers
                .iter()
                .position(|layer| layer.is_main && layer.held.is_none())?;
            let one = one_wall(layers.split_off(first));
            let spent: f32 = layers.iter().map(|layer| layer.cost).sum();
            let left = capability(round, report.projectile.speed_mps) - spent;
            let went = lines(&layers) + one.line * share(&one, left, round.caliber)?;
            layers.push(one);
            Some((layers, went))
        }
        ShotVerdict::Ricochet | ShotVerdict::Damaged => None,
    }
}

/// The first of `layers`, and every main plate after it that the round went through without leaving the wall between.
fn one_wall(layers: Vec<Layer>) -> Layer {
    /// Resolution, metres: as far apart as plates that were fitted together stand at most.
    const FITTED: f32 = 0.03;
    let mut layers = layers.into_iter();
    let mut one = layers.next().expect("a penetration is through a plate");
    // As thick for its line as the plate met first.
    let square = one.thick / one.line;
    for layer in layers {
        let from = (layer.at - one.at).dot(one.along);
        if !layer.is_main || layer.held.is_some() || from > one.line + FITTED {
            break;
        }
        one.line = one.line.max(from + layer.line);
        one.cost += layer.cost;
        one.nodes.extend(layer.nodes);
    }
    one.thick = square * one.line;
    one
}

/// How many times as thick `plate`, met as it was, would have taken all of a round's `capability` (reference-mm): the
/// game's law of what a plate costs, which for one thinner than the round is wide is less than for as much of a thick one.
/// `None` for a plate that cost nothing.
fn share(plate: &Layer, capability: f32, calibre: f32) -> Option<f32> {
    /// Resolution: each halves what is left open, and after so many that is less than one in a million.
    const HALVINGS: usize = 40;
    let laws: PlateCapacity = WalkLaws::default().plate_capacity;
    let ratio = f64::from(plate.thick / calibre);
    if plate.cost <= 0.0 || ratio <= 0.0 {
        return None;
    }
    let takes = |share: f64| share * laws.charge(share * ratio);
    let wanted = f64::from(capability / plate.cost) * takes(1.0);
    // A plate as thick as the round is wide is charged whole, so the last of these takes as much as is wanted.
    let (mut low, mut high) = (1.0_f64, wanted.max(ratio.recip()).max(1.0));
    for _ in 0..HALVINGS {
        let middle = 0.5 * (low + high);
        if takes(middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(low as f32)
}

/// What of the tank the component `name` is.
fn of_part(bodies: &[Body], name: &str) -> Part {
    let body = bodies.iter().find(|body| body.component == Some(name));
    body.expect("a record's components are of its own kind")
        .part
}

/// What became of each part that `plan` has, and of it by what: `pieces` has the debris.
fn parts(
    kind: &Kind,
    bodies: &[Body],
    report: &PenetrationReport,
    plan: &Plan,
    pieces: &[Piece],
) -> Vec<PartSays> {
    let part = |(nth, part): (usize, &BoxPlan)| {
        let state = (report.components.iter()).find(|state| state.name == part.name);
        let on = || {
            (pieces.iter()).filter(move |piece| piece.met.is_some_and(|(index, _)| index == nth))
        };
        let is_burst = on().any(|piece| piece.is_of_burst);
        let is_spall = !is_burst || on().any(|piece| !piece.is_of_burst);
        let by = [
            (part.entered.is_some(), "Round"),
            (part.is_in_field && is_spall, "Spall"),
            (part.is_in_field && is_burst, "Burst"),
        ];
        PartSays {
            says: if of_part(bodies, &part.name) == Part::Shell {
                SHELL.to_owned()
            } else {
                named(kind, &part.name)
            },
            pool: state.expect("the plan's parts are the record's").count,
            hp: part.hp,
            lost: part.lost_hp,
            was_out: part.was_lost,
            by: (by.into_iter())
                .filter_map(|(is, by)| is.then_some(by))
                .collect(),
        }
    };
    plan.boxes.iter().enumerate().map(part).collect()
}

/// [`Figures::about`] in the picture of `plan`.
pub(super) fn about(plan: &Plan) -> Vec3 {
    match plan.way {
        Way::Cut { .. } => plan.line.at(plan.line.length()),
        Way::Angle { turn, normal, .. } => {
            let away = plan.line.way(turn);
            let scar = (away - normal * away.dot(normal)).normalize_or_zero();
            plan.entry + scar * page_look().verdict.along_scar_m.0.0
        }
        Way::Bounce { .. } | Way::Outside { .. } | Way::Glass { .. } => plan.entry,
    }
}

/// What the player reads for one in a rack.
pub(super) const SHELL: &str = "Shell";

/// What the player reads for the volume or the track `node`.
pub(super) fn named(kind: &Kind, node: &str) -> String {
    let sheet = kind.sheet();
    let is_track = (kind.body().belts().strips()).any(|strip| strip.name == node);
    let node = if is_track {
        &sheet.track.shoes[0].node
    } else {
        node
    };
    let spot =
        bodies::spot(kind, node).expect("the words of a kind name every volume of its sheet");
    let name = &kind.words().part(&spot.part).name;
    filled(name, sheet).expect("`fit` refuses a figure the sheet lacks")
}

/// The parts the hit put out of action, and the shells among them as one.
fn names(kind: &Kind, bodies: &[Body], plan: &Plan) -> Vec<Name> {
    /// Resolution: a name stands over the middle of so much of its part's height, from its top: over a head, and not
    /// over knees.
    const TOP: f32 = 0.1;
    let (mut names, mut shells) = (Vec::new(), Vec::new());
    for (nth, part) in (plan.boxes.iter().enumerate()).filter(|(_, part)| part.put_out()) {
        let of = bodies
            .iter()
            .filter(|body| body.component == Some(&*part.name));
        let corners: Vec<Vec3> = of.flat_map(Body::corners).collect();
        let (low, high) = bounds(corners.iter().copied());
        let top = high.y - TOP * (high.y - low.y);
        let of_top: Vec<_> = corners.into_iter().filter(|at| at.y >= top).collect();
        let over = (of_top.iter().sum::<Vec3>() / of_top.len() as f32).with_y(high.y);
        if of_part(bodies, &part.name) == Part::Shell {
            shells.push((nth, over));
        } else {
            names.push(Name {
                says: named(kind, &part.name),
                part: nth,
                at: over,
            });
        }
    }
    if let Some(&(first, _)) = shells.first() {
        let high = shells.iter().map(|(_, at)| at.y).fold(f32::MIN, f32::max);
        let middle = shells.iter().map(|(_, at)| at).sum::<Vec3>() / shells.len() as f32;
        names.push(Name {
            says: match shells.len() {
                1 => SHELL.to_owned(),
                many => format!("{many} shells"),
            },
            part: first,
            at: middle.with_y(high),
        });
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage_cam::pen_cam::plan::tests::{Library, Record};

    /// A held round shows less than the armour that held it and has spent all it had on that, and one that came through
    /// shows as much at least as it came through. The player reads the verdict's reason from the two bars. Mutants: what
    /// went into earlier plates not counted; the speed at the muzzle, or the whole round with its carrier, for what it
    /// had; the steel behind a held round measured along a hollow plate's lip.
    #[test]
    fn what_a_round_had_decides_as_the_record_does() {
        /// Resolution: the record's figures are rounded for the wire.
        const ROUNDED: f32 = 0.02;
        let (mut held, mut through) = (0, 0);
        for Record {
            stem,
            report,
            plan,
            kind,
        } in Library::load().records
        {
            let verdict = report.impact.verdict;
            let figures = Figures::of(kind, &report, &plan, &[], false);
            let Some(went) = figures.went else {
                continue; // No plate decided it.
            };
            let armour: f32 = figures.plates.iter().map(|plate| plate.line).sum();
            let says = format!("{stem}: {went} m of {armour} m");
            if verdict == ShotVerdict::Penetration {
                assert!(went >= armour, "{says}");
                through += 1;
                continue;
            }
            assert!(went < armour, "{says}");
            held += 1;
            if report.burst.is_none() {
                let round = RoundRegistry::shipped().get(&report.round).unwrap();
                let had = capability(round.penetrator(), report.projectile.speed_mps);
                let spent: f32 = report.plates.iter().map(|plate| plate.cost_mm).sum();
                assert!(
                    (had - spent).abs() < ROUNDED * had,
                    "{stem}: {spent} of {had}"
                );
            }
        }
        assert!(held > 0 && through > 0, "{held}, {through}");
    }

    /// The penetration shown of a round that came through is the thickness that would have held it, by the law that
    /// charged it for the plate. The player compares it with their armour. Fixture: plates from a fifth of the round's
    /// width to twice that, and a round with just what one some times as thick costs. Mutant: the capability over the cost,
    /// which takes a thin plate's low price for a thick one's too.
    #[test]
    fn what_would_just_have_held_a_round_costs_all_it_had() {
        let laws = WalkLaws::default().plate_capacity;
        let calibre = 0.1;
        let costs = |thick: f32| 1e3 * thick * laws.charge(f64::from(thick / calibre)) as f32;
        for thick in [0.02, 0.05, 0.1, 0.2] {
            let plate = Layer {
                nodes: Vec::new(),
                at: Vec3::ZERO,
                normal: -Vec3::X,
                along: Vec3::X,
                line: thick,
                held: None,
                thick,
                cost: costs(thick),
                is_main: true,
            };
            for times in [1.0, 1.5, 4.0] {
                let share = share(&plate, costs(times * thick), calibre).unwrap();
                assert!(
                    (share - times).abs() < 1e-3 * times,
                    "{thick} m: {share}, not {times}"
                );
            }
        }
    }
}
