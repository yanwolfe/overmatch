//! What a record of the game's damage model (game state only) shows and from where: which bodies of the struck tank
//! are drawn how, where the round and the debris end among them, and the eye each [`Way`] is told from. All of it is
//! worked out once per record, off the frame ([`Telling::begin`]), and is ready before the corner opens.
//!
//! The picture simplifies the record in three places, none of which touches a dose. Debris is drawn as few rays, each
//! to the first part that lost HP to it, though the law lets a field go on through the crew and the shells; one
//! passes through such a part only where nothing else would reach what lies behind. Exits close together throw one
//! cone ([`folded`]). A burst on a plate ends its pieces within millimetres, which are drawn as short lines along the
//! plate.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};

use super::bodies::{self, Body, Part};
use super::plan::{BoxPlan, Plan, Way};
use super::rays::{Hit, Rays, bounds};
use super::{form, framing, potency};
use crate::ballistics::spall_cone::{self, ConeShape};
use crate::ballistics::{DiscFrame, WalkLaws, disc_radius, layout};
use crate::damage_cam::{PenetrationReport, SpallExit, Stance, debris_speed};
use crate::kind::Kind;
use crate::tank_viewer::{CutPlane, Painting, cut_face};

/// Resolution: the directions a cone of debris is traced along: about 4 degrees from one to the next over a cap of 60,
/// so that a part seen under that angle is met.
const DIRECTIONS: usize = 576;

/// Resolution: of the directions that took no HP from anything, one in so many is drawn: two dozen a cone show how wide it is.
const IDLE: usize = 24;

/// Resolution: at most so many places debris is thrown from are drawn, a burst's among them: more would be a tangle.
const PLACES: usize = 8;

/// Resolution: no picture shows more marks: the first of a path show how the round went.
pub(super) const MARKS: usize = 14;

/// Resolution: how many pieces at most end at one part, and at one that is put out of action: enough to see that several did.
const ENDS: (usize, usize) = (3, 7);

/// Resolution, metres. A piece shorter than `SPECK` is not seen, one shorter than `SHORT` ended on the face it was
/// thrown from, and a ray starts `OFF` off a face, so that it does not meet that again.
const SPECK: f32 = 0.02;
const SHORT: f32 = 0.06;
const OFF: f32 = 1e-3;

/// Resolution: a path nearer plumb than 10 degrees (its sine) spans no upright plane to cut along; the normal of the
/// face it met does.
const PLUMB: f32 = 0.985;

/// A piece of debris as it is drawn.
#[derive(Clone)]
pub(super) struct Piece {
    /// The record time (s) it was thrown, and how fast it flies (m/s; infinite where the record gives no time).
    pub(super) t: f32,
    pub(super) speed: f32,
    pub(super) from: Vec3,
    /// A unit.
    pub(super) along: Vec3,
    /// How far it is drawn, and how far the longest of its throw is (m).
    pub(super) length: f32,
    pub(super) longest: f32,
    pub(super) ends: Ends,
    pub(super) is_of_burst: bool,
    /// The part that lost HP to it, by its place in the plan, and the normal of the face met there.
    pub(super) met: Option<(usize, Vec3)>,
}

impl Piece {
    pub(super) fn end(&self) -> Vec3 {
        self.from + self.along * self.length
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ends {
    /// In the air.
    Spent,
    /// On a wall.
    Stopped,
    /// At a part that lost HP to it, which went out of action or did not.
    At { is_out: bool },
    /// On the plate it was thrown onto: the way along it, and how much of it went that way (m).
    Along(Vec3, f32),
}

/// A mark the round left.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub(super) at: Vec3,
    /// Out of the face it is on.
    pub(super) normal: Vec3,
    /// The record time (s) it was made.
    pub(super) t: f32,
    pub(super) kind: MarkKind,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum MarkKind {
    Hole,
    /// A light: a crew station is an HP pool and is never holed.
    Light,
    /// A scar, drawn out the way the round went along the face.
    Scar(Vec3),
}

/// The round and the debris as they are drawn over any view of the tank.
#[derive(Clone, Default)]
pub(super) struct Traces {
    pub(super) pieces: Vec<Piece>,
    pub(super) marks: Vec<Mark>,
}

/// How a body of the tank is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Look {
    /// Not there.
    Gone,
    /// As the tank is painted; `is_bare` is rubber and track.
    Paint { is_bare: bool },
    /// A still shape behind a cut; the crew are never cut.
    Quiet(Part),
    /// The same where [`Told::painted`] has it.
    Painted(Part),
    /// Glass round what the picture is about.
    Hull { is_bare: bool, is_struck: bool },
    /// A part the shot took nothing from.
    Still(Part),
    /// `boxes[usize]` of the plan, which lost HP: glass until it does, and solid then; glass all along where
    /// it would hide what went out of action.
    Struck {
        part: Part,
        index: usize,
        is_clear: bool,
    },
}

/// The faces a cut leaves.
pub(super) struct Opened {
    pub(super) plane: CutPlane,
    /// A unit, the way the round went in the plate, and where it stopped; at a bounce its way to the face, and where it
    /// touched it.
    pub(super) along: Vec3,
    pub(super) stop: Vec3,
    /// The steel it still had before it (m).
    pub(super) left: f32,
    /// Of what is cut, as triangles.
    pub(super) faces: Vec<(Cut, Vec<[Vec3; 3]>)>,
}

/// What a cut face is of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Cut {
    Plain,
    Bare,
    /// Met on the way.
    Passed,
    /// The plate that held the round, or that it came off.
    Struck,
}

/// A record told.
pub(super) struct Told {
    /// Of each body by its number: where it stands, and how it is drawn.
    pub(super) bodies: Vec<(Affine3A, Look)>,
    pub(super) traces: Traces,
    pub(super) cut: Option<Opened>,
    /// From where the corner looks.
    pub(super) eyes: framing::Eyes,
    /// What lies behind the cut as it is painted, in place of the damage model.
    pub(super) painted: Option<Mesh>,
}

/// A [`Told`] that is being worked out, until whoever draws it is gone.
pub(super) struct Telling {
    work: Mutex<Option<Task<Told>>>,
    told: OnceLock<Told>,
}

impl Telling {
    /// Work out how the hit under `plan`, the plan of `report`, on a tank of `kind` is told, and behind its cut the inside
    /// of the tank as a `painting` has it.
    pub(super) fn begin(
        kind: Kind,
        report: PenetrationReport,
        plan: Arc<Plan>,
        painting: Option<Painting>,
    ) -> Arc<Self> {
        let work = AsyncComputeTaskPool::get().spawn(async move {
            let begun = Instant::now();
            let told = Told::of(&kind, &report, &plan);
            let told = match &painting {
                Some(painting) => told.painted(&kind, &report.stance, painting),
                None => told,
            };
            let ms = begun.elapsed().as_secs_f64() * 1e3;
            debug!("pen cam: told {:?} in {ms:.1} ms", plan.way);
            told
        });
        Arc::new(Self {
            work: Mutex::new(Some(work)),
            told: OnceLock::new(),
        })
    }

    /// `None` while it is worked out.
    pub(super) fn told(&self) -> Option<&Told> {
        if self.told.get().is_none() {
            let mut work = self
                .work
                .lock()
                .expect("whoever panicked with it ended the game");
            if let Some(done) = work.take_if(|work| work.is_finished()) {
                // A panic in it is one here. Nobody else fills it: the lock is held.
                _ = self.told.set(block_on(done));
            }
        }
        self.told.get()
    }
}

impl Told {
    pub(super) fn of(kind: &Kind, report: &PenetrationReport, plan: &Plan) -> Self {
        let bodies = bodies::of(kind, &report.stance);
        let met = Met::of(&bodies, plan);
        let traces = Traces {
            pieces: pieces(kind, report, plan, &met),
            marks: marks(plan, &met),
        };
        let eyes = |cut: Option<&Opened>| framing::Eyes::of(plan, &met, &traces, cut);
        let opened = |cut| {
            let eyes = eyes(Some(&cut));
            (Some(cut), eyes)
        };
        let (cut, eyes) = match plan.way {
            Way::Cut { plate } => opened(Opened::held(&bodies, plan, plate)),
            Way::Angle {
                turn,
                normal,
                is_cut: true,
                ..
            } => opened(Opened::beside(&bodies, plan, turn, normal)),
            Way::Outside { is_cut: true } => opened(Opened::along(&bodies, plan, None)),
            // Cut, it is seen from where it was as glass.
            Way::Glass { is_cut: true } => {
                let eyes = eyes(None);
                let cut = Opened::along(&bodies, plan, Some(eyes.close.toward));
                (Some(cut), eyes)
            }
            Way::Bounce { .. } | Way::Angle { .. } | Way::Outside { .. } | Way::Glass { .. } => {
                (None, eyes(None))
            }
        };
        let look = |body: &Body| Look::of(body, plan, &met, cut.as_ref(), &eyes);
        Self {
            bodies: bodies
                .iter()
                .map(|body| (body.stands, look(body)))
                .collect(),
            traces,
            cut,
            eyes,
            painted: None,
        }
    }

    /// With the inside of the tank behind its cut as `painting` has it.
    fn painted(mut self, kind: &Kind, stance: &Stance, painting: &Painting) -> Self {
        let bodies = bodies::of(kind, stance);
        let (painted, is_in) = form::painted(kind, stance, painting, &bodies, &self.bodies);
        self.painted = Some(painted);
        for (body, (_, look)) in bodies.iter().zip(&mut self.bodies) {
            let is_hung = matches!(body.part, Part::External | Part::Dressing);
            match *look {
                Look::Quiet(part) if is_in[body.number] => *look = Look::Painted(part),
                _ if is_hung && painting.replaces(body.node) => *look = Look::Gone,
                _ => {}
            }
        }
        self
    }
}

/// What the shot met, over the tank's bodies.
pub(super) struct Met<'a> {
    pub(super) bodies: &'a [Body<'a>],
    /// Of each of the plan's boxes, its bodies.
    pub(super) boxes: Vec<Vec<&'a Body<'a>>>,
    /// Of each part the round itself went into: the part's place in the plan, and where it went in and came out.
    passes: Vec<Pass>,
}

pub(super) struct Pass {
    pub(super) index: usize,
    pub(super) into: At,
    /// `None` where it stayed.
    out: Option<At>,
}

/// Where the line meets a face.
#[derive(Clone, Copy)]
pub(super) struct At {
    pub(super) at: Vec3,
    pub(super) normal: Vec3,
    arc: f32,
}

impl<'a> Met<'a> {
    fn of(bodies: &'a [Body<'a>], plan: &Plan) -> Self {
        let of_box = |b: &BoxPlan| -> Vec<&Body> {
            let own = |body: &&Body| body.component == Some(&*b.name);
            bodies.iter().filter(own).collect()
        };
        let boxes: Vec<_> = plan.boxes.iter().map(of_box).collect();
        let mut passes: Vec<Pass> = (plan.boxes.iter().zip(&boxes).enumerate())
            .filter_map(|(index, (b, bodies))| Pass::of(index, b, bodies, plan))
            .collect();
        passes.sort_by(|a, b| a.into.arc.total_cmp(&b.into.arc));
        Self {
            bodies,
            boxes,
            passes,
        }
    }

    /// The bodies of the parts of `plan` that `which` has.
    pub(super) fn of_boxes<'b>(
        &'b self,
        plan: &'b Plan,
        which: impl Fn(&BoxPlan) -> bool + 'b,
    ) -> impl Iterator<Item = &'a Body<'a>> + 'b {
        (plan.boxes.iter().zip(&self.boxes))
            .filter(move |(b, _)| which(b))
            .flat_map(|(_, bodies)| bodies.iter().copied())
    }

    pub(super) fn pass_of(&self, index: usize) -> Option<&Pass> {
        self.passes.iter().find(|pass| pass.index == index)
    }
}

impl Pass {
    /// Where the line went into part `b` of `bodies`; `None` where it took no HP from it.
    fn of(index: usize, b: &BoxPlan, bodies: &[&Body], plan: &Plan) -> Option<Self> {
        let entered = b.entered.filter(|_| b.struck())?;
        let (line, rays) = (&plan.line, Rays::new(bodies.iter().copied()));
        let (mut into, mut out) = (None, None);
        for leg in 1..line.points.len() {
            let (from, span) = (
                line.points[leg - 1],
                line.points[leg] - line.points[leg - 1],
            );
            let (along, length) = (span.normalize(), span.length());
            // From just before the leg to just past it, so that a face at a node is met.
            for hit in rays.all(from - along * 1e-4, along, length + 2e-4) {
                let run = hit.at - 1e-4;
                let here = At {
                    at: from + along * run,
                    normal: hit.normal,
                    arc: line.arc[leg - 1] + run,
                };
                if hit.enters {
                    into.get_or_insert(here);
                    out = None;
                } else if into.is_some() {
                    out = Some(here);
                }
            }
        }
        // The round is wide, and its middle may pass beside what its edge met.
        let arc = line.arc_of(entered);
        let beside = At {
            at: entered,
            normal: -line.way((arc - OFF).max(0.0)),
            arc,
        };
        Some(Self {
            index,
            into: into.unwrap_or(beside),
            out,
        })
    }
}

impl Opened {
    /// Along the path of the round that the plate `crossings[plate]` held.
    fn held(bodies: &[Body], plan: &Plan, plate: usize) -> Self {
        let (line, held) = (&plan.line, &plan.crossings[plate]);
        let stop = line.at(line.length());
        let along = (stop - held.entry).try_normalize();
        let along = along.unwrap_or_else(|| line.way(held.entry_arc));
        let out = upright_along(along, plan);
        let plane = CutPlane {
            out,
            at: out.dot(held.entry),
        };
        let plate = Rays::new(bodies.iter().filter(|body| held.is_of(body)));
        let face = plate.entered(held.entry - along * SHORT, along, 2.0 * SHORT);
        let normal = face.map_or(-along, |face| face.normal);
        let depth = stop.distance(held.entry);
        let steel = Steel::of(&plate, (held.entry, normal), along, depth, held.width, 0.0);
        Self {
            plane,
            along,
            stop,
            left: steel.left,
            faces: cut_faces(bodies, plan, Some(&held.node), plane),
        }
    }

    /// Along the path where the round went into the tank, or burst on it: its near side as seen from `toward`, or with the
    /// round coming from the left.
    fn along(bodies: &[Body], plan: &Plan, toward: Option<Vec3>) -> Self {
        let line = &plan.line;
        let along = line.way((line.arc_of(plan.entry) - OFF).max(0.0));
        let out = upright_along(along, plan);
        let is_behind = toward.is_some_and(|toward| toward.dot(out) < 0.0);
        let out = if is_behind { -out } else { out };
        let plane = CutPlane {
            out,
            at: out.dot(plan.entry),
        };
        Self {
            plane,
            along,
            stop: line.at(plan.end_arc),
            left: 0.0,
            faces: cut_faces(bodies, plan, plan.struck.as_deref(), plane),
        }
    }

    /// Along the path of a round that turned at `turn` off a face of this `normal`, and square to that face.
    fn beside(bodies: &[Body], plan: &Plan, turn: f32, normal: Vec3) -> Self {
        /// Resolution: a plane that leans less than this (a sine) is seen from a side, where the round comes from the
        /// left; any other from above.
        const LEANS: f32 = 0.05;
        let along = plan.line.way((turn - OFF).max(0.0));
        let across = along.cross(normal).try_normalize();
        let out = across.expect("a round bounces only where it comes aslant");
        let is_shown = if out.y.abs() > LEANS {
            out.y > 0.0
        } else {
            Vec3::Y.cross(out).dot(along) > 0.0
        };
        let out = if is_shown { out } else { -out };
        let plane = CutPlane {
            out,
            at: out.dot(plan.entry),
        };
        Self {
            plane,
            along,
            stop: plan.entry,
            left: 0.0,
            faces: cut_faces(bodies, plan, plan.struck.as_deref(), plane),
        }
    }

    /// Where the steel ends that the round had before it.
    pub(super) fn exit(&self) -> Vec3 {
        self.stop + self.along * self.left
    }
}

/// Out of an upright plane along the way `along` of the round of `plan`, which seen from there comes from the left.
fn upright_along(along: Vec3, plan: &Plan) -> Vec3 {
    let level = |way: Vec3| (way * Vec3::new(1.0, 0.0, 1.0)).try_normalize();
    let right = (level(along).filter(|_| along.y.abs() <= PLUMB))
        .or(level(plan.impact_normal))
        .unwrap_or(Vec3::X);
    right.cross(Vec3::Y)
}

/// The faces `plane` cuts into the tank, of which `struck` is the plate the shot is about.
fn cut_faces(
    bodies: &[Body],
    plan: &Plan,
    struck: Option<&str>,
    plane: CutPlane,
) -> Vec<(Cut, Vec<[Vec3; 3]>)> {
    let mut whole = BTreeMap::<Cut, (Vec<Vec3>, Vec<u32>)>::new();
    for body in bodies {
        if let Some(cut) = Cut::of(body, plan, struck) {
            let (corners, triangles) = whole.entry(cut).or_default();
            let first = corners.len() as u32;
            corners.extend(body.corners());
            triangles.extend(body.mesh.indices.iter().map(|corner| first + corner));
        }
    }
    let faces = (whole.into_iter())
        .map(|(cut, (corners, triangles))| (cut, cut_face(corners, triangles, plane)))
        .filter(|(_, face)| !face.is_empty());
    faces.collect()
}

impl Cut {
    /// What the face cut into `body` is of; `None` for what is cut away without one: what only hangs on the tank.
    fn of(body: &Body, plan: &Plan, struck: Option<&str>) -> Option<Self> {
        let is_met = plan.crossings.iter().any(|met| met.node == body.node);
        match body.part {
            _ if Some(body.node) == struck => Some(Self::Struck),
            _ if is_met && body.part.is_hull() => Some(Self::Passed),
            Part::Armour | Part::Gear => Some(if body.is_bare {
                Self::Bare
            } else {
                Self::Plain
            }),
            Part::External | Part::Dressing | Part::Module | Part::Crew | Part::Shell => None,
        }
    }
}

/// The steel of a plate that lay before a round on its way.
pub(super) struct Steel {
    /// All of it, and what was left some way into it (m), each the mean over the lines of the round's disc.
    pub(super) line: f32,
    pub(super) left: f32,
    /// The share of those lines that met it.
    pub(super) covered: f32,
}

impl Steel {
    /// Of the `plate` that a round so `wide` met at `entry`, on a face of this `normal`, and was `depth` into along the unit
    /// `along`, as the game's plate walk reckons it: each line from where it met the plate itself. One line alone would run
    /// the length of a hollow mantlet's lip. A gap ends the plate; where it is `fitted` of several, one wider than that
    /// does, and the air between them is no steel.
    pub(super) fn of(
        plate: &Rays,
        (entry, normal): (Vec3, Vec3),
        along: Vec3,
        depth: f32,
        wide: f32,
        fitted: f32,
    ) -> Self {
        /// Resolution: no plate is as thick, met however aslant.
        const FAR: f32 = 3.0;
        let laws = WalkLaws::default();
        let frame = DiscFrame::anchored(along).expect("the round went somewhere");
        let lines = layout(&frame, disc_radius(wide));
        // What a line meets later than this is another wall.
        let latest = depth.max(wide);
        let (mut all, mut left, mut met) = (0.0, 0.0, 0);
        for beside in &lines {
            // Each line meets the plane of the face in its own place.
            let lead = -beside.dot(normal) / along.dot(normal);
            let (mut start, mut last, mut inside) = (0.0, None, 0);
            let (mut air, mut omitted) = (0.0, 0.0);
            for hit in plate.all(entry + beside - along * FAR, along, 2.0 * FAR) {
                let at = hit.at - FAR - lead;
                if !hit.enters {
                    (last, inside) = (Some((at, hit.normal)), (inside - 1).max(0));
                    continue;
                }
                let goes_on = inside > 0
                    || last.is_some_and(|(end, exit)| {
                        let gap = f64::from(at - end);
                        laws.welds(along, (exit, hit.normal), gap, &mut omitted)
                    });
                if !goes_on {
                    match last {
                        Some((end, _)) if end > 0.0 && at - end > fitted => break,
                        Some((end, _)) if end > 0.0 => air += at - end,
                        _ => start = at,
                    }
                }
                inside += 1;
            }
            // Any other line went by beside it.
            if let Some((end, _)) = last
                && end > 0.0
                && start < latest
            {
                let steel = end - start - air;
                all += steel;
                left += (steel - depth).max(0.0);
                met += 1;
            }
        }
        let share = (lines.len() as f32).recip();
        Self {
            line: all * share,
            left: left * share,
            covered: met as f32 * share,
        }
    }
}

impl Look {
    fn of(body: &Body, plan: &Plan, met: &Met, cut: Option<&Opened>, eyes: &framing::Eyes) -> Self {
        let index = (body.component)
            .and_then(|component| plan.boxes.iter().position(|b| b.name == component));
        let (part, is_bare) = (body.part, body.is_bare);
        if part == Part::Shell && index.is_none() {
            return Self::Gone; // No shell lay there.
        }
        let is_struck = plan.struck.as_deref() == Some(body.node);
        let struck = index.filter(|&index| plan.boxes[index].struck());
        if let (Way::Glass { is_cut: true }, Some(index)) = (plan.way, struck) {
            // Whole on either side of the cut.
            return Self::Struck {
                part,
                index,
                is_clear: false,
            };
        }
        match plan.way {
            Way::Glass { is_cut: false } if part.is_hull() => Self::Hull { is_bare, is_struck },
            Way::Glass { is_cut: false } if part == Part::Dressing => Self::Gone,
            Way::Glass { is_cut: false } => match struck {
                Some(index) => Self::Struck {
                    part,
                    index,
                    is_clear: eyes.clear.contains(&index),
                },
                None => Self::Still(part),
            },
            _ if body.is_outside => Self::Paint { is_bare },
            way if !way.is_cut() => Self::Gone,
            _ => {
                let opened = cut.expect("a tank told by a cut is cut");
                let whole = index.map(|index| &met.boxes[index][..]);
                let is_before = |bodies| part == Part::Crew && eyes.is_before(bodies, opened);
                if whole.is_some_and(is_before) {
                    Self::Gone
                } else {
                    Self::Quiet(part)
                }
            }
        }
    }
}

/// The marks the round left, in the order it made them, none on top of one before it.
fn marks(plan: &Plan, met: &Met) -> Vec<Mark> {
    /// Resolution: marks nearer than so many calibres are one.
    const APART: f32 = 1.3;
    let impact = |kind| Mark {
        at: plan.impact_point,
        normal: plan.impact_normal,
        t: 0.0,
        kind,
    };
    // Where the line turns at `turn` off the face of this `normal` that `on` lies on.
    let scar = |turn: f32, normal: Vec3, on: Vec3| {
        let (at, away) = (plan.line.at(turn), plan.line.way(turn));
        let along = (away - normal * away.dot(normal)).try_normalize();
        Mark {
            at: at - normal * (at - on).dot(normal),
            normal,
            ..impact(MarkKind::Scar(along.unwrap_or(away)))
        }
    };
    match plan.way {
        // One sees the channel.
        Way::Cut { .. } | Way::Outside { is_cut: true } | Way::Glass { is_cut: true } => {
            return Vec::new();
        }
        Way::Bounce { turn } => return vec![scar(turn, plan.impact_normal, plan.impact_point)],
        Way::Angle { turn, normal, .. } => return vec![scar(turn, normal, plan.entry)],
        Way::Outside { .. } if plan.burst.is_some() => return Vec::new(),
        Way::Outside { .. } | Way::Glass { .. } => {}
    }
    let holes = plan.crossings.iter().map(|crossing| {
        let (at, way) = (
            crossing.entry,
            plan.line.way((crossing.entry_arc - OFF).max(0.0)),
        );
        let plate = met.bodies.iter().filter(|body| body.node == crossing.node);
        let face = Rays::new(plate).entered(at - way * SHORT, way, 2.0 * SHORT);
        Mark {
            at,
            normal: face.map_or(-way, |face| face.normal),
            t: crossing.t,
            kind: MarkKind::Hole,
        }
    });
    let through = met.passes.iter().flat_map(|pass| {
        let is_crew = met.boxes[pass.index]
            .iter()
            .any(|body| body.part == Part::Crew);
        ([Some(pass.into), pass.out].into_iter().flatten()).map(move |face| Mark {
            at: face.at,
            normal: face.normal,
            t: plan.line.time_at(face.arc),
            kind: if is_crew {
                MarkKind::Light
            } else {
                MarkKind::Hole
            },
        })
    });
    let mut all: Vec<Mark> = holes.chain(through).collect();
    all.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut marks: Vec<Mark> = Vec::new();
    for mark in all {
        let is_apart = |other: &Mark| other.at.distance(mark.at) >= APART * plan.calibre;
        if marks.len() < MARKS && marks.iter().all(is_apart) {
            marks.push(mark);
        }
    }
    if marks.is_empty() && plan.burst.is_none() {
        marks.push(impact(MarkKind::Hole));
    }
    marks
}

/// One throw of debris: a folded cone, or a burst's pieces.
struct Throw {
    t: f32,
    speed: f32,
    from: Vec3,
    axis: Vec3,
    /// Each direction, a unit, how far it goes, and what stopped it.
    rays: Vec<(Vec3, f32, Option<Stop>)>,
    is_of_burst: bool,
}

impl Throw {
    fn longest(&self) -> f32 {
        self.rays.iter().map(|ray| ray.1).fold(0.0, f32::max)
    }
}

/// A hard body a piece ends at.
#[derive(Clone, Copy)]
struct Stop {
    /// Its part's place in the plan, for one with an HP pool.
    index: Option<usize>,
    normal: Vec3,
}

/// A part that lost HP to fields, met by a direction of one.
#[derive(Clone, Copy)]
struct OnPart {
    index: usize,
    length: f32,
    normal: Vec3,
}

/// A direction of a throw, and the parts that lost HP to fields which lie along it, each at its distance.
struct Traced {
    throw: usize,
    /// Its place in the throw.
    place: usize,
    along: Vec3,
    length: f32,
    is_stopped: bool,
    on: Vec<OnPart>,
}

/// The debris as it is drawn: of every cone some, and of a burst the record's own pieces.
fn pieces(kind: &Kind, report: &PenetrationReport, plan: &Plan, met: &Met) -> Vec<Piece> {
    let index_of = |body: &Body| {
        (body.component).and_then(|name| plan.boxes.iter().position(|b| b.name == name))
    };
    let is_soft = |part| matches!(part, Part::Crew | Part::Shell);
    let is_hard = |body: &&Body| !is_soft(body.part) && body.part != Part::Dressing;
    let hard = Rays::new(met.bodies.iter().filter(is_hard));
    let aboard = |body: &&Body| is_soft(body.part) && index_of(body).is_some();
    let soft = Rays::new(met.bodies.iter().filter(aboard));
    let is_dosed = |index: &usize| {
        let b = &plan.boxes[*index];
        b.struck() && b.is_in_field
    };
    let throws = throws(kind, report, plan, &hard, index_of);
    let mut traced = Vec::new();
    for (number, throw) in throws.iter().enumerate() {
        for (place, &(along, length, stop)) in throw.rays.iter().enumerate() {
            let mut on: Vec<OnPart> = Vec::new();
            if length > SHORT {
                for hit in soft.all(throw.from, along, length) {
                    let index = index_of(hit.body).filter(is_dosed);
                    if let Some(index) = index.filter(|_| hit.enters)
                        && on.iter().all(|other| other.index != index)
                    {
                        let (length, normal) = (hit.at, hit.normal);
                        on.push(OnPart {
                            index,
                            length,
                            normal,
                        });
                    }
                }
            }
            on.extend(stop.and_then(|Stop { index, normal }| {
                let index = index.filter(is_dosed)?;
                Some(OnPart {
                    index,
                    length,
                    normal,
                })
            }));
            traced.push(Traced {
                throw: number,
                place,
                along,
                length,
                is_stopped: stop.is_some(),
                on,
            });
        }
    }
    let piece = |ray: &Traced, on: Option<OnPart>| {
        let throw = &throws[ray.throw];
        let level = ray.along - plan.impact_normal * ray.along.dot(plan.impact_normal);
        let ends = match on {
            Some(on) => Ends::At {
                is_out: plan.boxes[on.index].lost,
            },
            None if throw.is_of_burst && ray.length < SHORT => {
                Ends::Along(level.normalize_or(Vec3::X), level.length())
            }
            None if ray.is_stopped => Ends::Stopped,
            None => Ends::Spent,
        };
        Piece {
            t: throw.t,
            speed: throw.speed,
            from: throw.from,
            along: ray.along,
            length: on.map_or(ray.length, |on| on.length),
            longest: throw.longest(),
            ends,
            is_of_burst: throw.is_of_burst,
            met: on.map(|on| (on.index, on.normal)),
        }
    };
    let mut ends: BTreeMap<usize, Vec<Piece>> = (0..plan.boxes.len())
        .filter(is_dosed)
        .map(|index| (index, Vec::new()))
        .collect();
    let mut all = Vec::new();
    for ray in &traced {
        if let Some(&first) = ray.on.first() {
            let at_it = (ends.get_mut(&first.index)).expect("a ray notes parts that were dosed");
            at_it.push(piece(ray, Some(first)));
        } else if throws[ray.throw].is_of_burst || ray.place.is_multiple_of(IDLE) {
            all.push(piece(ray, None));
        }
    }
    for (&index, at_it) in &mut ends {
        // What lies behind others is reached through them.
        if at_it.is_empty() {
            let through = traced.iter().filter_map(|ray| {
                let at = ray.on.iter().find(|other| other.index == index)?;
                Some(piece(ray, Some(*at)))
            });
            at_it.extend(through.take(ENDS.0));
        }
        if at_it.is_empty() {
            at_it.extend(toward(index, plan, met, &throws, &hard));
        }
    }
    for at_it in ends.into_values() {
        let is_of_burst = at_it.first().is_some_and(|piece| piece.is_of_burst);
        let is_out = (at_it.first()).is_some_and(|piece| piece.ends == Ends::At { is_out: true });
        let most = match (is_of_burst, is_out) {
            (true, _) => at_it.len(),
            (false, true) => ENDS.1,
            (false, false) => ENDS.0,
        };
        all.extend(few(at_it, most));
    }
    all
}

/// The piece that took the HP from the part `index`, which no direction traced meets: from the throw whose debris would
/// be there nearest the moment the record has, with nothing hard between.
fn toward(index: usize, plan: &Plan, met: &Met, throws: &[Throw], hard: &Rays) -> Option<Piece> {
    let (b, bodies) = (&plan.boxes[index], &met.boxes[index]);
    let rays = Rays::new(bodies.iter().copied());
    let (low, high) = bounds(bodies.iter().flat_map(|body| body.corners()));
    let reached = b.reached_at.expect("a field that dosed a part reached it");
    let found = throws.iter().filter_map(|throw| {
        let span = low.midpoint(high) - throw.from;
        let along = span.try_normalize()?;
        let hit = rays.entered(throw.from, along, span.length())?;
        let before = hard.entered(throw.from + along * OFF, along, hit.at - 2.0 * OFF);
        let is_free = before.is_none_or(|before| before.body.component == hit.body.component);
        let late = (throw.t + hit.at / throw.speed - reached).abs();
        (is_free && along.dot(throw.axis) > 0.05).then_some((late, throw, along, hit))
    });
    let (_, throw, along, hit) = found.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(Piece {
        t: throw.t,
        speed: throw.speed,
        from: throw.from,
        along,
        length: hit.at,
        longest: throw.longest().max(hit.at),
        ends: Ends::At { is_out: b.lost },
        is_of_burst: throw.is_of_burst,
        met: Some((index, hit.normal)),
    })
}

/// At most `most` of `all`, evenly along it.
fn few<T>(all: Vec<T>, most: usize) -> impl Iterator<Item = T> {
    let count = all.len();
    let wanted: BTreeSet<usize> = if count <= most {
        (0..count).collect()
    } else {
        (0..most)
            .map(|nth| (2 * nth + 1) * count / (2 * most))
            .collect()
    };
    (all.into_iter().enumerate()).filter_map(move |(at, one)| wanted.contains(&at).then_some(one))
}

/// Every throw of the record, its directions as far as they would show a lost HP point, or to the hard body they meet.
fn throws(
    kind: &Kind,
    report: &PenetrationReport,
    plan: &Plan,
    hard: &Rays,
    index_of: impl Fn(&Body) -> Option<usize>,
) -> Vec<Throw> {
    let stop = |hit: Hit| Stop {
        index: index_of(hit.body),
        normal: hit.normal,
    };
    let burst = (plan.burst.iter()).filter_map(|burst| Some((burst, burst.field.as_ref()?)));
    let burst = burst.map(|(burst, field)| {
        let rays = field.fragments.iter().filter_map(|fragment| {
            let span = Vec3::from(fragment.end) - burst.point;
            let (along, length) = (span.try_normalize()?, span.length());
            // The record ends it on what stopped it, give or take a wire's whole millimetres.
            let hit = (length > SPECK)
                .then(|| hard.entered(burst.point + along * OFF, along, length + 0.5 * SHORT))
                .flatten()
                .filter(|hit| (hit.at - length).abs() < SHORT);
            Some((along, length, hit.map(stop)))
        });
        Throw {
            t: burst.t,
            speed: burst.speed,
            from: burst.point,
            axis: Vec3::from(field.axis),
            rays: rays.collect(),
            is_of_burst: true,
        }
    });
    let bursts: Vec<Throw> = burst.collect();
    let parted = |a: &SpallExit, b: &SpallExit| a_wall_parts(hard, a, b);
    let cones = folded(&report.spall, plan.calibre, PLACES - bursts.len(), parted);
    let face = kind.crew_face(); // With no crew nothing says how far debris counts: none is drawn.
    let cones = (cones.iter().zip(face.into_iter().cycle())).map(|(exit, crew_face)| {
        let axis =
            Dir3::new(Vec3::from(exit.axis)).expect("a record's admission checks every axis");
        let (from, field) = (Vec3::from(exit.origin), exit.field());
        let joules = f64::from(spall_cone::field_strength(exit.energy));
        let strength = (joules * spall_cone::cone_unit().hp_per_joule()) as f32;
        let shape = ConeShape::new(DIRECTIONS).expect("a cone's strata lie in a shape's domain");
        let spread = (shape.spread(field)).expect("a record's admission checks every law it names");
        let rays = spread.directions(axis).map(|(along, share)| {
            let along = Vec3::from(along);
            let far = potency::shown_to(strength * share, field, crew_face);
            let hit = (far > OFF)
                .then(|| hard.entered(from + along * OFF, along, far))
                .flatten();
            (along, hit.map_or(far, |hit| hit.at + OFF), hit.map(stop))
        });
        Throw {
            t: exit.t,
            speed: debris_speed(&report.path, exit.t),
            from,
            axis: Vec3::from(axis),
            rays: rays.filter(|ray| ray.1 > SPECK).collect(),
            is_of_burst: false,
        }
    });
    cones.chain(bursts).collect()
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
fn a_wall_parts(hard: &Rays, a: &SpallExit, b: &SpallExit) -> bool {
    [(a, b), (b, a)].into_iter().any(|(from, to)| {
        let [start, axis, end] = [from.origin, from.axis, to.origin].map(Vec3::from);
        let way = end - start;
        // The body it left is no wall, however it curves: its face looks along the debris thrown off it.
        let met = (way.try_normalize()).and_then(|along| hard.entered(start, along, way.length()));
        way.dot(axis) > 0.0 && met.is_some_and(|hit| hit.normal.dot(axis) < 0.0)
    })
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::HashSet;
    use std::sync::LazyLock;

    use super::super::plan::tests::{Library, Record};
    use super::*;
    use crate::bake::MeshGeometry;

    /// Every recorded scenario, told.
    pub(in super::super) static TOLD: LazyLock<Vec<(Record, Told)>> = LazyLock::new(|| {
        let told = |record: Record| {
            let told = Told::of(record.kind, &record.report, &record.plan);
            (record, told)
        };
        Library::load().records.into_iter().map(told).collect()
    });

    /// Every one that the page after the battle tells otherwise than the corner, the tank closed or opened, told so.
    pub(in super::super) static ON_PAGE: LazyLock<Vec<(Record, Told)>> = LazyLock::new(|| {
        let told = |is_cut: bool| {
            let records = Library::load().records.into_iter();
            records.filter_map(move |record| {
                let plan = Plan::on_page(&record.report, is_cut);
                let told = || Told::of(record.kind, &record.report, &plan);
                let told = (plan.way != record.plan.way).then(told)?;
                Some((Record { plan, ..record }, told))
            })
        };
        told(false).chain(told(true)).collect()
    });

    /// What hides what: where a part went out of action, nothing solid that only lost some HP stands before much of it, seen
    /// from where the corner looks. The player reads red as the outcome, and would miss one behind a
    /// pale part. Mutant: every part that lost HP solid.
    #[test]
    fn nothing_solid_hides_what_went_out_of_action() {
        let mut out = 0;
        for (
            Record {
                stem,
                report,
                plan,
                kind,
            },
            told,
        ) in &*TOLD
        {
            if plan.way != (Way::Glass { is_cut: false }) {
                continue;
            }
            let bodies = bodies::of(kind, &report.stance);
            let solid = bodies.iter().filter(|body| {
                matches!(told.bodies[body.number].1,
                    Look::Struck { index, is_clear: false, .. } if !plan.boxes[index].put_out())
            });
            let solid = Rays::new(solid);
            let toward = told.eyes.close.toward;
            for b in plan.boxes.iter().filter(|b| b.put_out()) {
                let own = bodies
                    .iter()
                    .filter(|body| body.component == Some(&*b.name));
                let corners: Vec<Vec3> = own.flat_map(|body| body.corners()).collect();
                let is_hidden =
                    |at: &&Vec3| solid.first(**at + toward * 0.02, toward, 9.0).is_some();
                let hidden = corners.iter().filter(is_hidden).count();
                // An eighth may be, of a few corners that stand for all.
                let most = corners.len() / 4;
                assert!(
                    hidden <= most,
                    "{stem}: {hidden} of {} of {}",
                    corners.len(),
                    b.name
                );
                out += 1;
            }
        }
        assert!(out > 0, "a recorded shot put something out of action");
    }

    /// The steel before a round is counted over its width, as the game charges it, and ends at the first gap; or between
    /// plates fitted together, without the air. The player reads from it how near the round came to getting in. Mutants: the
    /// middle line alone; the wall behind the gap counted in; a weld measured along the round's way; the edge of a wide
    /// round lost beside a thin plate that it meets aslant; the gap between two plates taken for steel.
    #[test]
    fn the_steel_left_is_that_before_the_whole_round() {
        let slab = |low: [f32; 3], high: [f32; 3]| {
            let (low, high) = (Vec3::from(low), Vec3::from(high));
            let mesh = Mesh::from(Cuboid::from_size(high - low)).translated_by(low.midpoint(high));
            let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            MeshGeometry {
                positions: positions.as_float3().unwrap().to_vec(),
                indices: (mesh.indices().unwrap().iter().map(|at| at as u32)).collect(),
                substance: None,
                colliders: default(),
            }
        };
        let plate = slab([0.0, -1.0, -1.0], [0.1, 1.0, 1.0]);
        let lip = slab([0.1, 0.01, -1.0], [0.3, 1.0, 1.0]);
        let wall = slab([1.0, -1.0, -1.0], [1.2, 1.0, 1.0]);
        let of = |along: Vec3, meshes: &[&MeshGeometry], depth: f32, fitted: f32| {
            let bodies: Vec<Body> = (meshes.iter().enumerate())
                .map(|(number, mesh)| Body {
                    number,
                    node: "plate",
                    component: None,
                    part: Part::Armour,
                    is_outside: true,
                    is_bare: false,
                    mesh,
                    stands: Affine3A::IDENTITY,
                })
                .collect();
            let on = (Vec3::ZERO, -Vec3::X);
            Steel::of(&Rays::new(&bodies), on, along, depth, 0.1, fitted)
        };
        let left = |along: Vec3, meshes: &[&MeshGeometry]| of(along, meshes, 0.04, 0.0).left;
        let flat = left(Vec3::X, &[&plate, &wall]);
        assert!((flat - 0.06).abs() < 1e-4, "{flat} m");
        let some = left(Vec3::X, &[&plate, &lip, &wall]);
        assert!(0.07 < some && some < 0.25, "{some} m");
        // The air is narrower than a weld, and the way across it is longer.
        let second = slab([0.1015, -1.0, -1.0], [0.2015, 1.0, 1.0]);
        let aslant = Quat::from_rotation_z(std::f32::consts::FRAC_PI_3) * Vec3::X;
        let both = left(aslant, &[&plate, &second]);
        assert!((both - (0.2015 / aslant.x - 0.04)).abs() < 1e-3, "{both} m");
        let roof = slab([0.0, -1.0, -1.0], [0.01, 1.0, 1.0]);
        let thin = of(aslant, &[&roof], 0.0, 0.0);
        assert!(
            (thin.line - 0.01 / aslant.x).abs() < 1e-4,
            "{} m",
            thin.line
        );
        let third = slab([0.11, -1.0, -1.0], [0.16, 1.0, 1.0]);
        let fitted = of(Vec3::X, &[&plate, &third, &wall], 0.0, 0.03).line;
        assert!((fitted - 0.15).abs() < 1e-4, "{fitted} m");
    }

    /// Debris thrown where the round's path ends flies to what it meets like any other, there at once as the record times
    /// what it takes. The player would see a light hang where it was thrown. Mutant: a speed of 0 there.
    #[test]
    fn debris_thrown_where_the_path_ends_arrives() {
        let mut thrown = 0;
        for (Record { report, kind, .. }, _) in &*TOLD {
            let mut report = report.clone();
            let end = *report.path.last().unwrap();
            for exit in &mut report.spall {
                exit.t = end.t;
            }
            let told = Told::of(kind, &report, &Plan::new(&report));
            for piece in told.traces.pieces.iter().filter(|piece| !piece.is_of_burst) {
                let there = piece.t + piece.length / piece.speed;
                assert!((there - end.t).abs() < 1e-6, "{there} s, {} s", end.t);
                thrown += 1;
            }
        }
        assert!(thrown > 0, "a record throws debris");
    }

    /// A cut goes through the steel that held the round, where the round went, and nobody stands before it. The player
    /// reads from it how far the round came and what was left. Mutants: a plane beside the path; a
    /// plate without its face; a crew member left before it.
    #[test]
    fn a_cut_shows_the_steel_that_held_the_round() {
        let mut cuts = 0;
        for (
            Record {
                stem,
                report,
                plan,
                kind,
            },
            told,
        ) in &*TOLD
        {
            let Way::Cut { plate } = plan.way else {
                assert!(told.cut.is_none(), "{stem}");
                continue;
            };
            let (cut, held) = (told.cut.as_ref().unwrap(), &plan.crossings[plate]);
            for at in [held.entry, cut.stop] {
                let off = (cut.plane.out.dot(at) - cut.plane.at).abs();
                assert!(
                    off < 2e-3,
                    "{stem}: the round's way is {off} m beside the cut"
                );
            }
            let of = |wanted| {
                cut.faces
                    .iter()
                    .any(|(of, face)| *of == wanted && !face.is_empty())
            };
            assert!(of(Cut::Struck), "{stem}: no steel at the cut");
            assert!(cut.left >= 0.0, "{stem}");
            let bodies = bodies::of(kind, &report.stance);
            let crew = bodies
                .iter()
                .filter(|body| body.part == Part::Crew && told.bodies[body.number].1 != Look::Gone);
            let crew = Rays::new(crew);
            let before = crew.first(cut.stop, told.eyes.close.toward, 9.0);
            assert!(
                before.is_none(),
                "{stem}: a crew member stands before the steel"
            );
            cuts += 1;
        }
        assert!(cuts > 0, "a recorded round was held by a plate");
    }

    /// The inside as it is painted takes the place of the damage model's still shapes and of nothing else: what lost HP stays
    /// as it was, the crew are painted, and all of it stands within the tank. The player would take a part that is missing for
    /// one that is not there. Mutants: a struck part painted over; a shape taken away that nothing is painted for; an inside
    /// that stands beside its tank.
    #[test]
    fn the_painted_inside_takes_the_place_of_still_shapes_alone() {
        /// Metres, so far as straps, levers and seats reach beyond the closed bodies.
        const ROUND: f32 = 0.1; // Fixture.
        let mut kinds = HashSet::new();
        for Record {
            stem, report, kind, ..
        } in Library::load().records
        {
            if !kinds.insert(kind.id()) {
                continue;
            }
            let plan = Plan::on_page(&report, true);
            let plain = Told::of(kind, &report, &plan);
            let painting = Painting::shipped(kind);
            let told = Told::of(kind, &report, &plan).painted(kind, &report.stance, &painting);
            for ((_, before), (_, after)) in plain.bodies.iter().zip(&told.bodies) {
                match (before, after) {
                    (Look::Quiet(was), Look::Painted(is)) => assert_eq!(was, is, "{stem}"),
                    (Look::Quiet(part), _) => assert_ne!(*part, Part::Crew, "{stem}"),
                    _ => assert_eq!(before, after, "{stem}"),
                }
            }
            let bodies = bodies::of(kind, &report.stance);
            let (low, high) = bounds(bodies.iter().flat_map(Body::corners));
            let mesh = told.painted.expect("it was painted");
            let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            let (from, to) = bounds(places.as_float3().unwrap().iter().map(|&at| at.into()));
            assert!(
                from.cmpge(low - ROUND).all() && to.cmple(high + ROUND).all(),
                "{stem}: painted {from} to {to} in a tank {low} to {high}"
            );
        }
        assert!(!kinds.is_empty(), "a tank was hit");
    }

    /// Every part that lost HP to a field has a piece of debris that ends on it, and none ends on one that lost none: the
    /// player reads from it what took the HP. Mutants: pieces that end at parts no field dosed; a part behind
    /// another left without.
    #[test]
    fn debris_ends_at_what_lost_hp_to_it() {
        let mut ended = 0;
        for (Record { stem, plan, .. }, told) in &*TOLD {
            let pieces = &told.traces.pieces;
            for (index, b) in plan.boxes.iter().enumerate() {
                let at_it =
                    (pieces.iter()).filter(|piece| piece.met.is_some_and(|(met, _)| met == index));
                let at_it = at_it.count();
                assert_eq!(
                    at_it > 0,
                    b.struck() && b.is_in_field,
                    "{stem}: {at_it} at {}",
                    b.name
                );
                ended += at_it;
            }
        }
        assert!(ended > 0, "a recorded field took HP");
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

    fn closed(positions: Vec<[f32; 3]>, indices: Vec<u32>) -> MeshGeometry {
        MeshGeometry {
            positions,
            indices,
            substance: None,
            colliders: default(),
        }
    }

    /// A closed box from `low` to `high`, its faces out.
    fn cuboid(low: Vec3, high: Vec3) -> MeshGeometry {
        let corner = |n: usize| {
            let pick = |axis: usize| {
                if (n >> axis) & 1 == 1 {
                    high[axis]
                } else {
                    low[axis]
                }
            };
            [pick(0), pick(1), pick(2)]
        };
        let sides = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles = sides.map(|[a, b, c, d]| [a, b, c, a, c, d]);
        closed((0..8).map(corner).collect(), triangles.concat())
    }

    /// A rod along z of 32 sides and 50 mm radius about `middle`, a metre long.
    fn rod(middle: Vec3) -> MeshGeometry {
        let sides = 32;
        let at = |side: u32, z: f32| {
            let (up, along) = (std::f32::consts::TAU * side as f32 / sides as f32).sin_cos();
            (middle + Vec3::new(0.05 * along, 0.05 * up, z)).to_array()
        };
        let places = [-0.5, 0.5]
            .into_iter()
            .flat_map(|z| (0..sides).map(move |side| at(side, z)));
        let mut triangles = Vec::new();
        for side in 0..sides {
            let (a, b) = (side, (side + 1) % sides);
            triangles.extend([a, b, b + sides, a, b + sides, a + sides]);
            if side > 1 {
                triangles.extend([0, side, side - 1, sides, side - 1 + sides, side + sides]);
            }
        }
        closed(places.collect(), triangles)
    }

    /// Exits off one face are drawn as one cone, flat, met aslant or bulging, and exits off two walls
    /// are not: else a wall's debris is drawn short of the next. A check that counts any face on the
    /// straight way finds the rod between its own exits; one that looks along the debris's axis alone
    /// passes the far plate short and the edge plate beside. Fixture: exits each 0.5 mm inside or
    /// outside the face they left, as a message's whole millimetres may put them; two plates 20 mm
    /// thick and 60 mm apart, a third behind them above `y` = 20 mm alone, and a rod.
    #[test]
    fn a_wall_parts_two_walls_exits_and_never_one_faces() {
        let round = Vec3::X * 0.5;
        let plates = [(0.0, -0.5), (0.08, -0.5), (0.16, 0.02)]
            .map(|(x, foot)| cuboid(vec3(x, foot, -0.5), vec3(x + 0.02, 0.5, 0.5)));
        let meshes: Vec<MeshGeometry> = plates.into_iter().chain([rod(round)]).collect();
        let bodies: Vec<Body> = (meshes.iter().enumerate())
            .map(|(number, mesh)| Body {
                number,
                node: "",
                component: None,
                part: Part::Armour,
                is_outside: true,
                is_bare: false,
                mesh,
                stands: Affine3A::IDENTITY,
            })
            .collect();
        let hard = Rays::new(&bodies);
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
            exit(round + 0.05 * normal, normal, outside)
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
                assert_eq!(a_wall_parts(&hard, a, b), parted, "{what}");
            }
        }
    }
}
