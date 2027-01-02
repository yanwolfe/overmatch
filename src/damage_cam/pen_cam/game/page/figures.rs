//! What the page says of a hit: the armour the round had before it and what it had against that, the angle of a bounce,
//! and what it put out of action. The record has what each plate cost the round and how far it came; the rest is the
//! game's own laws, asked again. A figure that they do not give is left out. The game's damage model, game state only.

use bevy::prelude::*;

use crate::ballistics::plate_capacity::PlateCapacity;
use crate::ballistics::{WalkLaws, capability};
use crate::damage_cam::pen_cam::bodies::{self, Body, Part};
use crate::damage_cam::pen_cam::plan::{Crossing, Plan, Way};
use crate::damage_cam::pen_cam::rays::{Rays, bounds};
use crate::damage_cam::pen_cam::telling::steel_left;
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
    pub(super) wall: Option<Wall>,
    pub(super) angle: Option<Angle>,
    pub(super) names: Vec<Name>,
    /// Of the hit that knocked the tank out.
    pub(super) crew: Option<Crew>,
}

/// The armour the round met until it was in the tank or held, along its way (m).
#[derive(Debug)]
pub(super) struct Wall {
    /// Of each plate, in their order.
    pub(super) plates: Vec<f32>,
    /// How much of it the round had in it: as far as it came, or would just have come through.
    pub(super) went: f32,
}

/// The angle between the way a round came and the perpendicular of the face it came off, at the point it touched.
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
        is_knockout: bool,
    ) -> Self {
        let bodies = bodies::of(kind, &report.stance);
        let layers = layers(&bodies, report, plan);
        let wall = layers.and_then(|all| wall(&all, report));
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
            about: match plan.way {
                Way::Cut { .. } => plan.line.at(plan.line.length()),
                Way::Angle { turn, normal, .. } => {
                    let away = plan.line.way(turn);
                    let scar = (away - normal * away.dot(normal)).normalize_or_zero();
                    plan.entry + scar * page_look().verdict.along_scar_m.0.0
                }
                Way::Bounce { .. } | Way::Outside | Way::Glass => plan.entry,
            },
            wall,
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

/// A plate as the round met it.
struct Layer {
    /// Where it went into it, the unit way through it, and how much of it lay on that (m).
    at: Vec3,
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

/// Every plate of `report` in the order met; `None` where the tank's shapes have no face where the record has one.
fn layers(bodies: &[Body], report: &PenetrationReport, plan: &Plan) -> Option<Vec<Layer>> {
    /// Resolution, metres: a face is looked for so far to either side of where the record has it.
    const NEAR: f32 = 0.02;
    /// Resolution, metres: one line, as thin as the walk takes one.
    const HAIR: f32 = 1e-3;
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
            at: crossing.entry,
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

/// The armour of `layers` that decided it, and what the round had against it: until the first main plate it went
/// through, with what lies against that; or all of it, the last of which held the round. `None` for a hit that no plate
/// decided.
fn wall(layers: &[Layer], report: &PenetrationReport) -> Option<Wall> {
    let round = (RoundRegistry::shipped().get(&report.round))
        .expect("a match's record names a round of this build")
        .penetrator();
    let had = capability(round, report.projectile.speed_mps);
    let left_before = |nth: usize| had - layers[..nth].iter().map(|layer| layer.cost).sum::<f32>();
    let lines = |layers: &[Layer]| layers.iter().map(|layer| layer.line).collect::<Vec<_>>();
    match report.impact.verdict {
        ShotVerdict::NonPen => {
            let (last, before) = layers.split_last()?;
            let came = last.held?;
            Some(Wall {
                went: before.iter().map(|layer| layer.line).sum::<f32>() + came,
                plates: lines(layers),
            })
        }
        ShotVerdict::Penetration => {
            let first = layers
                .iter()
                .position(|layer| layer.is_main && layer.held.is_none())?;
            let (before, rest) = layers.split_at(first);
            let one = one_wall(rest);
            let mut plates = lines(before);
            let went = plates.iter().sum::<f32>()
                + one.line * share(&one, left_before(first), round.caliber)?;
            plates.push(one.line);
            Some(Wall { plates, went })
        }
        ShotVerdict::Ricochet | ShotVerdict::Damaged => None,
    }
}

/// The first of `layers`, and every main plate after it that the round went through without leaving the wall between.
fn one_wall(layers: &[Layer]) -> Layer {
    /// Resolution, metres: as far apart as plates that were fitted together stand at most.
    const FITTED: f32 = 0.03;
    let (first, rest) = layers
        .split_first()
        .expect("a penetration is through a plate");
    let (mut line, mut cost) = (first.line, first.cost);
    for layer in rest {
        let from = (layer.at - first.at).dot(first.along);
        if !layer.is_main || layer.held.is_some() || from > line + FITTED {
            break;
        }
        line = line.max(from + layer.line);
        cost += layer.cost;
    }
    Layer {
        line,
        cost,
        thick: first.thick * line / first.line,
        ..*first
    }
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

/// What the player reads for the volume or the track `node`.
fn named(kind: &Kind, node: &str) -> String {
    let sheet = kind.sheet();
    let is_track = (kind.body().belts().strips()).any(|strip| strip.name == node);
    let node = if is_track {
        &sheet.track.shoes[0].node
    } else {
        node
    };
    let words = kind.words();
    let spot = (words.volume(kind.id().year, node))
        .expect("the words of a kind name every volume of its sheet");
    filled(&words.part(&spot.part).name, sheet).expect("`fit` refuses a figure the sheet lacks")
}

/// The parts the hit put out of action, and the shells among them as one.
fn names(kind: &Kind, bodies: &[Body], plan: &Plan) -> Vec<Name> {
    let (mut names, mut shells) = (Vec::new(), Vec::new());
    for part in plan.boxes.iter().filter(|part| part.put_out()) {
        let of = bodies
            .iter()
            .filter(|body| body.component == Some(&*part.name));
        let (low, high) = bounds(of.flat_map(Body::corners));
        let over = (0.5 * (low + high)).with_y(high.y);
        if of_part(bodies, &part.name) == Part::Shell {
            shells.push(over);
        } else {
            names.push(Name {
                says: named(kind, &part.name),
                at: over,
            });
        }
    }
    if let Some(high) = shells.iter().map(|at| at.y).reduce(f32::max) {
        let middle = shells.iter().sum::<Vec3>() / shells.len() as f32;
        names.push(Name {
            says: match shells.len() {
                1 => "Shell".to_owned(),
                many => format!("{many} shells"),
            },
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
            let Some(wall) = Figures::of(kind, &report, &plan, false).wall else {
                continue; // No plate decided it.
            };
            let armour: f32 = wall.plates.iter().sum();
            let says = format!("{stem}: {} m of {armour} m", wall.went);
            if verdict == ShotVerdict::Penetration {
                assert!(wall.went >= armour, "{says}");
                through += 1;
                continue;
            }
            assert!(wall.went < armour, "{says}");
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
                at: Vec3::ZERO,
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
