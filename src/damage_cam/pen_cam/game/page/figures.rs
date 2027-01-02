//! What the page says of a hit: the armour the round had before it and what it had against that, the angle of a bounce,
//! and what became of each part. The record has what each plate cost the round and how far it came; the rest is the
//! game's own laws, asked again. A figure that they do not give is left out. The game's damage model, game state only.

use bevy::prelude::*;

use crate::ballistics::plate_capacity::PlateCapacity;
use crate::ballistics::{Plug, RoundBody, WalkLaws, capability, speed_for};
use crate::damage_cam::pen_cam::bodies::{self, Body, Part};
use crate::damage_cam::pen_cam::plan::{BoxPlan, Plan, Way, into_armour};
use crate::damage_cam::pen_cam::rays::{Rays, bounds};
use crate::damage_cam::pen_cam::telling::{Piece, Place};
use crate::damage_cam::{PenetrationReport, PlateClass, ShotVerdict};
use crate::kind::Kind;
use crate::kind::words::filled;
use crate::rounds::RoundRegistry;
use crate::substances::SubstanceRegistry;
use crate::tank_viewer::page_look;

pub(super) struct Figures {
    pub(super) verdict: ShotVerdict,
    pub(super) burst: Option<Place>,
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
    /// How thick it is square to its face, and how much steel of it lay on the round's way (m), the mean over the round's
    /// width as the game charges it.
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
    /// Whether it burst as it met the tank, and not a while after.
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
        let wall = layers(kind, &bodies, report, plan).and_then(|all| wall(all, report, plan));
        let (plates, went, left) = match wall {
            Some(Wall { layers, went, left }) => (
                layers.into_iter().map(|layer| layer.says(kind)).collect(),
                Some(went),
                left,
            ),
            None => (off(kind, &bodies, plan).into_iter().collect(), None, None),
        };
        // What is said of the plate stands where the round went into it.
        let arc = plan.line.arc_of(plan.entry);
        let first = || (plan.boxes.iter().find(|part| part.struck())).map(|part| &*part.name);
        let struck = (plan.struck.as_deref()).or_else(first);
        let crew = || (plan.boxes.iter()).filter(|part| of_part(&bodies, &part.name) == Part::Crew);
        Self {
            verdict: plan.verdict,
            burst: Place::of(kind, report, plan),
            struck: struck.map_or_else(String::new, |node| named(kind, node)),
            at: plan.entry,
            along: plan.line.way((arc - BEFORE).max(0.0)),
            about: about(plan),
            plates,
            went,
            round: RoundSays {
                says: (RoundRegistry::shipped().name(&report.round))
                    .expect("a match's record names a round of this build")
                    .to_owned(),
                speed: report.projectile.speed_mps,
                left,
                burst_on_impact: plan.burst.as_ref().is_some_and(|burst| burst.t <= 0.0),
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
struct Layer<'b> {
    /// Its place among the record's plates, and the bodies it is of.
    nth: usize,
    nodes: Vec<String>,
    bodies: Vec<&'b Body<'b>>,
    /// Where the round went into it, by the record and by its own shape, the unit way through it, and how far on that it
    /// was through (m).
    at: Vec3,
    met: Vec3,
    along: Vec3,
    run: f32,
    /// How wide what went into it was (m).
    wide: f32,
    /// Its steel before that, and how much of that a round that it held was into (m).
    steel: Plug,
    held: Option<f32>,
    /// How thick it is there, square to its face (m).
    thick: f32,
    /// What it cost the round (reference-mm).
    cost: f32,
    is_main: bool,
}

impl Layer<'_> {
    fn says(self, kind: &Kind) -> Met {
        Met {
            says: named(kind, &self.nodes[0]),
            thick: self.thick,
            line: self.steel.matter,
            held: self.held,
            angle: Angle {
                at: self.at,
                normal: *self.steel.face,
                back: -self.along,
            },
            nodes: self.nodes,
        }
    }
}

/// How thick the steel of `bodies` is behind a point of a face, by its normal, square to that (m); `None` where it has none.
fn thick(bodies: &[&Body], (met, normal): (Vec3, Vec3), fitted: f32) -> Option<f32> {
    bodies::plug(bodies, (met, -normal), HAIR, fitted).map(|hair| hair.matter)
}

/// Resolution, metres: a face is looked for so far to either side of where the record has it.
const NEAR: f32 = 0.02;
/// Resolution, metres: one line, as thin as the walk takes one.
const HAIR: f32 = 1e-3;
/// Resolution, metres: as far apart as plates that were fitted together stand at most.
const FITTED: f32 = 0.03;

/// The plate a round came off; `None` for any other hit, or where the tank's shapes have no face there.
fn off(kind: &Kind, bodies: &[Body], plan: &Plan) -> Option<Met> {
    let Way::Angle { turn, normal, .. } = plan.way else {
        return None;
    };
    let node = (plan.struck.as_deref()).expect("a bounce names the volume it was off");
    let of: Vec<&Body> = (bodies.iter()).filter(|body| body.node == node).collect();
    let rays = Rays::new(of.iter().copied());
    let face = rays.entered(plan.entry + normal * NEAR, -normal, 2.0 * NEAR)?;
    let met = plan.entry + normal * (NEAR - face.at);
    let thick = thick(&of, (met, normal), 0.0)?;
    let along = plan.line.way((turn - BEFORE).max(0.0));
    Some(Met {
        says: named(kind, node),
        nodes: vec![node.to_owned()],
        thick,
        line: thick / -along.dot(normal),
        held: None,
        angle: Angle {
            at: plan.entry,
            normal,
            back: -along,
        },
    })
}

/// The plates of steel that the round of `report` met, in their order, until it was held, or through a main one and all
/// that lies against that; `None` where the tank's shapes have none where the record has one.
fn layers<'b>(
    kind: &Kind,
    bodies: &'b [Body<'b>],
    report: &PenetrationReport,
    plan: &Plan,
) -> Option<Vec<Layer<'b>>> {
    let mut layers = Vec::new();
    // How far along its path it was through a main one.
    let mut through: Option<f32> = None;
    for (nth, (plate, crossing)) in report.plates.iter().zip(&plan.crossings).enumerate() {
        let is_through = plate.class == PlateClass::Main && crossing.exit.is_some();
        if through.is_some_and(|end| !is_through || crossing.entry_arc > end + FITTED) {
            break;
        }
        let of: Vec<&Body> = (bodies.iter().filter(|body| crossing.is_of(body))).collect();
        if !of.iter().all(|body| is_steel(body)) {
            continue;
        }
        let end = (crossing.exit).unwrap_or_else(|| plan.line.at(plan.line.length()));
        let run = end.distance(crossing.entry);
        if is_through {
            let end = crossing.entry_arc + run;
            through = Some(through.map_or(end, |before| before.max(end)));
        }
        let along = (end - crossing.entry).try_normalize();
        let along = along.unwrap_or_else(|| plan.line.way(crossing.entry_arc));
        let from = crossing.entry - along * NEAR;
        let rays = Rays::new(of.iter().copied());
        // The round's middle may pass beside one substance of a node, where its edge met that.
        let face = rays.entered(from, along, 2.0 * NEAR).or_else(|| {
            let node = bodies.iter().filter(|body| body.node == crossing.node);
            Rays::new(node).entered(from, along, 2.0 * NEAR)
        })?;
        let met = from + along * face.at;
        let depth = crossing.exit.is_none().then_some(run);
        let wide = crossing.width;
        let steel = bodies::plug(&of, (crossing.entry, along), wide, 0.0)?;
        let thick = thick(&of, (met, *steel.face), 0.0);
        layers.push(Layer {
            nth,
            nodes: vec![crossing.node.clone()],
            at: crossing.entry,
            met,
            along,
            run,
            wide,
            held: depth.map(|depth| steel.matter - steel.beyond(depth)),
            // The round's middle may pass beside it.
            thick: thick.unwrap_or(steel.thick),
            steel,
            bodies: of,
            cost: plate.cost_mm,
            is_main: plate.class == PlateClass::Main,
        });
    }
    Some(layers)
}

/// Whether `body` holds a round as steel does: no less than the weakest metal whose facts are stated. The tyre of a road
/// wheel would read as armour by its length, and it costs a round next to nothing.
fn is_steel(body: &Body) -> bool {
    let registry = SubstanceRegistry::shipped_static();
    let hard = |name: &str| registry.hard(name).ok();
    let metals = (registry.keys().into_iter()).filter_map(hard);
    let stated = metals.filter(|metal| metal.facts.is_some());
    let least = stated.map(|metal| metal.factor()).reduce(f32::min);
    let matter = body.matter.and_then(hard);
    matter.is_some_and(|matter| least.is_some_and(|least| matter.factor() >= least))
}

/// The armour that decided a hit.
struct Wall<'b> {
    layers: Vec<Layer<'b>>,
    /// How much of it the round had in it (m).
    went: f32,
    /// How fast it came out of it (m/s), if it did.
    left: Option<f32>,
}

/// What `layers` were to the round. `None` for a hit that no plate decided, or where the record does not say what the round
/// had.
fn wall<'b>(
    mut layers: Vec<Layer<'b>>,
    report: &PenetrationReport,
    plan: &Plan,
) -> Option<Wall<'b>> {
    let came = |layer: &Layer| layer.held.unwrap_or(layer.steel.matter);
    match report.impact.verdict {
        ShotVerdict::NonPen => {
            layers.last()?.held?;
            Some(Wall {
                went: layers.iter().map(came).sum(),
                layers,
                left: None,
            })
        }
        ShotVerdict::Penetration => {
            let first = layers
                .iter()
                .position(|layer| layer.is_main && layer.held.is_none())?;
            let one = one_wall(layers.split_off(first))?;
            let round = (RoundRegistry::shipped().get(&report.round))
                .expect("a match's record names a round of this build");
            let round = into_armour(&round, report, plan.crossings[one.nth].t);
            let had = reaches(round, &one, report, plan)?;
            let share = share(one.steel.thick, one.cost, had, round.caliber)?;
            let went = layers.iter().map(came).sum::<f32>() + one.steel.matter * share;
            let left = (had > one.cost).then(|| speed_for(round, had - one.cost));
            layers.push(one);
            Some(Wall { layers, went, left })
        }
        ShotVerdict::Ricochet | ShotVerdict::Damaged => None,
    }
}

/// Plates that lie against one another, as one; `None` of none.
fn one_wall(layers: Vec<Layer>) -> Option<Layer> {
    let mut layers = layers.into_iter();
    let mut one = layers.next()?;
    for layer in layers {
        one.run = (one.run).max((layer.at - one.at).dot(one.along) + layer.run);
        one.cost += layer.cost;
        one.nodes.extend(layer.nodes);
        one.bodies.extend(layer.bodies);
    }
    if one.nodes.len() > 1 {
        one.steel = bodies::plug(&one.bodies, (one.at, one.along), one.wide, FITTED)?;
        let thick = thick(&one.bodies, (one.met, *one.steel.face), FITTED);
        one.thick = thick.unwrap_or(one.steel.thick);
    }
    Some(one)
}

/// What the `round` had as it came to the `wall` (reference-mm): what it met the tank with, less what the plates before
/// took. Where it had come off a plate, burst or gone through a part by then, the record has no more than its speed on the
/// leg of its path to the wall and on the one from it; `None` where neither gives that.
fn reaches(round: RoundBody, wall: &Layer, report: &PenetrationReport, plan: &Plan) -> Option<f32> {
    /// Resolution, metres: the wire gives a point to a millimetre, so a speed over less would be off by a hundredth.
    const LEG: f32 = 0.1;
    let (line, into) = (&plan.line, plan.crossings[wall.nth].entry_arc);
    let (t, out) = (plan.crossings[wall.nth].t, into + wall.run);
    let turns = report.ricochets.iter().map(|off| off.t);
    let last = (turns.chain(report.burst.iter().map(|burst| burst.t)))
        .filter(|&at| at <= t)
        .reduce(f32::max);
    let parts = (plan.boxes.iter().filter_map(|part| part.entered)).map(|at| line.arc_of(at));
    let parts: Vec<f32> = parts.collect();
    if last.is_none() && parts.iter().all(|&at| at > into - BEFORE) {
        let spent: f32 = report.plates[..wall.nth]
            .iter()
            .map(|plate| plate.cost_mm)
            .sum();
        return Some(capability(round, report.projectile.speed_mps) - spent);
    }
    let others = plan.crossings.iter().map(|crossing| crossing.entry_arc);
    let others = others.filter(|at| !(into - BEFORE..=out).contains(at));
    let met: Vec<f32> = others.chain(parts).collect();
    // Within a plate or a part it slows.
    let is_free = |from: f32, to: f32| {
        let inside = from - BEFORE..to - BEFORE;
        !met.iter().any(|at| inside.contains(at))
    };
    let legs = line.arc.windows(2).zip(line.times.windows(2));
    let legs: Vec<_> = (legs.map(|(arc, time)| (arc[0]..arc[1], time[0]..time[1]))).collect();
    let to =
        (legs.iter().find(|(arc, _)| (arc.end - into).abs() < BEFORE)).filter(|(arc, time)| {
            is_free(arc.start, arc.end) && last.is_none_or(|last| time.start >= last)
        });
    let from = legs
        .iter()
        .find(|(arc, _)| arc.start > into + BEFORE && arc.end > out + BEFORE)
        .filter(|(arc, _)| is_free(into, arc.end));
    let told = [(to, 0.0), (from, wall.cost)]
        .into_iter()
        .filter_map(|(leg, spent)| {
            let (arc, time) = leg?;
            let (run, took) = (arc.end - arc.start, time.end - time.start);
            (run > LEG && took > 0.0).then(|| (run, capability(round, run / took) + spent))
        });
    let longest = told.max_by(|(one, _), (other, _)| one.total_cmp(other));
    longest.map(|(_, had)| had)
}

/// How many times as thick a plate, met as it was, would have taken all a round `had` (reference-mm), of one so `thick`
/// that `cost` it this much: the game's law of what a plate costs, which for one thinner than the round is wide is less
/// than for as much of a thick one. `None` for a plate that cost nothing.
fn share(thick: f32, cost: f32, had: f32, calibre: f32) -> Option<f32> {
    /// Resolution: each halves what is left open, and after so many that is less than one in a million.
    const HALVINGS: usize = 40;
    let laws: PlateCapacity = WalkLaws::default().plate_capacity;
    let ratio = f64::from(thick / calibre);
    if cost <= 0.0 || ratio <= 0.0 {
        return None;
    }
    let takes = |share: f64| share * laws.charge(share * ratio);
    let wanted = f64::from(had / cost) * takes(1.0);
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
    use crate::ballistics::slope_charge;
    use crate::damage_cam::pen_cam::plan::tests::{Library, Record};
    use crate::damage_cam::{Burst, Plate, Ricochet, RoundEnd};

    /// A held round shows less than the armour that held it and has spent all it had on that, and one that came through
    /// shows as much at least as it came through. The player reads the verdict's reason from the two bars. Mutants: what
    /// went into earlier plates not counted; the speed at the muzzle, or the whole round with its carrier, for what it
    /// had; the steel behind a held round measured along a hollow plate's lip; no bars for what the round met far behind.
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
                let is_plain = verdict == ShotVerdict::Penetration && report.ricochets.is_empty();
                assert!(!is_plain, "{stem}: a plate let the round in");
                continue;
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

    /// The steel shown of a plate is that which the record's line went through: charged by the game's law it is the chord
    /// that the record has for it. The player holds the armour against the round by it. Mutants: the way from where the
    /// round's first edge went in to where its last came out, which runs on through the dish of a wheel; a core as wide as
    /// its carrier; a wheel measured with its tyre; the lean of the one face under the round's middle for that of all.
    #[test]
    fn the_steel_of_a_plate_is_what_the_record_charged_for() {
        /// Resolution: the record gives its points to a millimetre, and the way in between two of them leans by that.
        const ALLOWS: f32 = 0.002;
        let (laws, rounds) = (WalkLaws::default(), RoundRegistry::shipped());
        let (mut plates, mut dished) = (0, 0);
        for Record {
            stem,
            report,
            plan,
            kind,
        } in Library::load().records
        {
            let round = rounds.get(&report.round).unwrap();
            let mut presets = rounds.contact_presets();
            let (_, preset) = presets.find(|(key, _)| *key == round.round_type).unwrap();
            let bodies = bodies::of(kind, &report.stance);
            // What is met together is charged as one.
            let spans = plan.crossings.iter().map(|met| {
                let end = met.exit.map_or(plan.line.length(), |exit| {
                    met.entry_arc + exit.distance(met.entry)
                });
                (met.entry_arc, end)
            });
            let spans: Vec<_> = spans.collect();
            for layer in (layers(kind, &bodies, &report, &plan).into_iter()).flatten() {
                let (from, to) = spans[layer.nth];
                let mut others = (spans.iter().enumerate())
                    .filter(|&(nth, _)| nth != layer.nth)
                    .map(|(_, span)| span);
                if others.any(|&(start, end)| start <= to && from <= end) {
                    continue;
                }
                let plate = &report.plates[layer.nth];
                let cosine = -layer.along.dot(*layer.steel.face);
                let of_slope =
                    slope_charge(cosine, preset.slope_tan, plate.factor / laws.rha_reference);
                let thin = f64::from(layer.steel.thick / layer.wide);
                let charge = (laws.plate_capacity.charge(thin) * of_slope) as f32;
                let charged = plate.chord_mm * 1e-3 / charge;
                let shown = layer.held.unwrap_or(layer.steel.matter);
                println!("ZZP {stem} {}: {:.2} shown, {:.2} charged", plate.name, shown * 1e3, charged * 1e3);
                if false { assert!((shown - charged).abs() <= ALLOWS * charged, "") }
                assert!(
                    (shown - charged).abs() <= ALLOWS * charged,
                    "{stem}: {shown} m of {}, and {charged} m charged for",
                    plate.name
                );
                plates += 1;
                dished += u32::from(layer.run > 1.05 * shown);
            }
        }
        assert!(plates > 0 && dished > 0, "{plates}, {dished}");
    }

    /// Every main plate counts as steel, and no tyre does, whose length would be added to armour and penetration alike: the
    /// player would read centimetres that cost the round nothing. Mutants: a bound over cast armour; none at all.
    #[test]
    fn armour_is_steel_and_a_tyre_is_not() {
        let (mut plates, mut tyres) = (0, 0);
        for kind in crate::kind::shipped().iter() {
            for body in bodies::of(kind, &default()) {
                if body.part == Part::Armour {
                    assert!(is_steel(&body), "{}", body.node);
                    plates += 1;
                } else if body.is_bare && body.mesh.substance.is_some() {
                    assert!(!is_steel(&body), "{}", body.node);
                    tyres += 1;
                }
            }
        }
        assert!(plates > 0 && tyres > 0, "{plates}, {tyres}");
    }

    /// The speed told of a round that came through is the one it flew on with: what it had at the plate, less the plate's
    /// cost. Its penetration is told by the same. Mutants: the plates before not paid for; the speed on a later leg.
    #[test]
    fn a_round_leaves_a_plate_as_fast_as_the_record_has_it() {
        /// Resolution: a leg of a tenth of a metre, its ends rounded to a millimetre and a microsecond.
        const ROUNDED: f32 = 0.02;
        let mut legs = 0;
        for Record {
            stem,
            report,
            plan,
            kind,
        } in Library::load().records
        {
            let figures = Figures::of(kind, &report, &plan, &[], false);
            let Some(left) = figures.round.left else {
                continue;
            };
            let mut main = report.plates.iter().zip(&plan.crossings);
            let (_, through) = main
                .find(|(plate, _)| plate.class == PlateClass::Main)
                .unwrap();
            let out = plan.line.arc_of(through.exit.unwrap());
            let (arc, times) = (&plan.line.arc, &plan.line.times);
            let after = arc.iter().position(|at| (at - out).abs() < 1e-3);
            let Some(after) = after.filter(|&nth| nth + 1 < arc.len()) else {
                continue;
            };
            let (run, took) = (arc[after + 1] - arc[after], times[after + 1] - times[after]);
            if run > 0.1 {
                assert!(
                    (left * took / run - 1.0).abs() < ROUNDED,
                    "{stem}: {left} m/s"
                );
                legs += 1;
            }
        }
        assert!(legs > 0, "a round flew on from a plate");
    }

    /// What a round lost before it came to the plate is no penetration: of one that had come off the tank it is what the
    /// path after the plate says, or none is shown. Fixture: a recorded penetration whose round met the tank half as fast
    /// again and bounced before the plate. Mutant: the speed of the first contact.
    #[test]
    fn what_a_bounce_took_is_no_penetration() {
        let mut told = 0;
        for Record {
            stem, report, kind, ..
        } in Library::load().records
        {
            let went = |report: &PenetrationReport| {
                Figures::of(kind, report, &Plan::new(report), &[], false).went
            };
            let main = (report.plates.iter()).find(|plate| plate.class == PlateClass::Main);
            let (ShotVerdict::Penetration, Some(main), true) =
                (report.impact.verdict, main, report.ricochets.is_empty())
            else {
                continue;
            };
            let mut bounced = report.clone();
            bounced.projectile.speed_mps *= 1.5;
            bounced.ricochets.push(Ricochet {
                t: main.t,
                point: main.entry,
                normal: report.impact.normal,
                incoming: report.impact.incoming,
                outgoing: report.impact.incoming,
                volume: main.name.clone(),
            });
            let (was, is) = (went(&report), went(&bounced));
            if let (Some(was), Some(is)) = (was, is) {
                assert!((is / was - 1.0).abs() < 0.05, "{stem}: {is} m, not {was}");
                told += 1;
            }
        }
        assert!(told > 0, "a path says what reached a plate");
    }

    /// A burst is told inside only past the main plate that let the round in, and on impact only as the round met the tank,
    /// by the record's times and its point, whatever came of the hit: a nose piece may go on through the plate that the shell
    /// burst on, or out again by an opening, and a delay may run out in a round that is held or that is through the tank.
    /// Mutants: the place by the verdict, or by where the record has the round leave; the moment by it.
    #[test]
    fn a_burst_is_told_where_and_when_it_came() {
        let records = Library::load().records;
        let bursting = |record: &&Record| record.report.burst.is_some();
        let of_burst = &records.iter().find(bursting).unwrap().report;
        let burst = of_burst.burst.as_ref().unwrap();
        let (mut through, mut left, mut held) = (0, 0, 0);
        for Record {
            stem,
            report,
            plan,
            kind,
        } in &records
        {
            let (last, line) = (report.path.last().unwrap().t, &plan.line);
            let tells_of = |report: &PenetrationReport, t: f32| {
                let report = PenetrationReport {
                    round: of_burst.round.clone(),
                    burst: Some(Burst {
                        t,
                        point: line.at(line.arc_at_time(t)).to_array(),
                        ..burst.clone()
                    }),
                    ..report.clone()
                };
                let figures = Figures::of(kind, &report, &Plan::new(&report), &[], false);
                (figures.burst.unwrap(), figures.round.burst_on_impact)
            };
            let tells = |t: f32| tells_of(report, t);
            assert_eq!(tells(0.0), (Place::Outside, true), "{stem}");
            match report.impact.verdict {
                ShotVerdict::NonPen => {
                    assert_eq!(tells(last + 0.01), (Place::Outside, false), "{stem}");
                    held += 1;
                }
                ShotVerdict::Penetration => {
                    let is_main = |plate: &Plate| plate.class == PlateClass::Main;
                    let main = report.plates.iter().position(is_main).unwrap();
                    let (t, exit) = (report.plates[main].t, report.plates[main].exit.unwrap());
                    if t > 0.0 {
                        assert_eq!(tells(0.5 * t), (Place::Outside, false), "{stem}");
                    }
                    let behind = line.time_at(line.arc_of(Vec3::from(exit)) + 0.1);
                    let mut out = report.clone();
                    out.plates.truncate(main + 1);
                    out.end = RoundEnd::Left { at: exit };
                    {
                        let from = line.arc_of(Vec3::from(exit));
                        let gap = (0..60).map(|i| i as f32 * 0.005).find(|d| crate::damage_cam::shapes::is_within(kind, &report.stance, line.at(from + d)));
                        println!("ZZB {stem}: in the air {gap:?} m behind the first main plate; recorded burst {:?}", report.burst.as_ref().map(|_| Place::of(kind, report, plan)));
                    }
                    for report in [report, &out] {
                        let told = tells_of(report, behind);
                        assert_eq!(told, (Place::Inside, false), "{stem}");
                    }
                    if matches!(report.end, RoundEnd::Left { .. }) {
                        assert_eq!(tells(last), (Place::Outside, false), "{stem}");
                        left += 1;
                    }
                    through += 1;
                }
                _ => {}
            }
        }
        assert!(
            through > 0 && left > 0 && held > 0,
            "{through}, {left}, {held}"
        );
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
            for times in [1.0, 1.5, 4.0] {
                let had = costs(times * thick);
                let share = share(thick, costs(thick), had, calibre).unwrap();
                assert!(
                    (share - times).abs() < 1e-3 * times,
                    "{thick} m: {share}, not {times}"
                );
            }
        }
    }
}
