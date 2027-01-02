//! From where the corner looks at a record of the game's damage model (game state only): one eye that has the whole
//! tank in the frame, and one near enough to tell the hit, chosen so that one sees it. What makes an eye good is a
//! taste, in `assets/ui/tank_viewer.ron` under `hit`.

use std::collections::BTreeSet;

use bevy::prelude::*;

use super::bodies::Body;
use super::plan::{BoxPlan, Plan, Way};
use super::rays::{Rays, bounds, is_near};
use super::telling::{Met, Opened, Traces};
use crate::tank_viewer::{HitEyes, hit_look};

/// Resolution: of a part, about so many corners stand for all of it where it is asked how much of it one sees.
const SAMPLES: usize = 24;

/// Resolution: steps in which an eye closes in on its frame, each leaving a fifth of what is off.
const STEPS: usize = 30;

/// Resolution, metres: farther than any tank is long, and how far off a face a ray to the eye starts.
const AWAY: f32 = 9.0;
const OFF: f32 = 0.02;

/// Where a picture is seen from: `far` metres from `at`, along the unit `toward`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub(super) toward: Vec3,
    pub(super) at: Vec3,
    pub(super) far: f32,
    /// Up and down, radians.
    pub(super) field: f32,
}

impl Eye {
    /// The eye along `toward` at which `points` fill the frame but for `edge`, a share of its height, on every side.
    fn fit(points: &[Vec3], toward: Vec3, edge: f32, field: f32) -> Self {
        let (right, up) = basis(toward);
        let half = Vec2::new(hit_look().frame.aspect.0.0, 1.0) - 2.0 * edge;
        let slope = (field / 2.0).tan();
        let mut at = points.iter().sum::<Vec3>() / points.len() as f32;
        let mut far: f32 = 20.0;
        for _ in 0..STEPS {
            let seen = points.iter().map(|&point| {
                let off = point - at;
                let scale = (far - off.dot(toward)) * slope;
                (Vec2::new(off.dot(right), off.dot(up)) / scale).extend(0.0)
            });
            let (low, high) = bounds(seen);
            let filled = ((high - low).truncate() / (2.0 * half)).max_element();
            let off = low.midpoint(high) * far * slope;
            at += right * off.x + up * off.y;
            far = (far * (1.0 + 0.8 * (filled - 1.0))).max(0.05);
        }
        Self {
            toward,
            at,
            far,
            field,
        }
    }

    /// The eye `share` of the way from this one to `to`: one push, what it goes to standing still in the frame.
    pub(super) fn pushed(&self, to: &Self, share: f32) -> Self {
        if share >= 1.0 {
            return *to;
        }
        let far = self.far * (to.far / self.far).powf(share);
        let run = self.far - to.far;
        let left = if run.abs() > 1e-6 {
            (far - to.far) / run
        } else {
            1.0 - share
        };
        Self {
            at: to.at.lerp(self.at, left),
            far,
            ..*to
        }
    }

    /// `self`, and where that is nearer than `least` of the way the whole tank needs, so far back: with no map
    /// beside it the picture itself must say where on the tank it is.
    fn no_nearer(self, whole: &Self, least: f32) -> Self {
        if self.far >= whole.far * least {
            return self;
        }
        whole.pushed(&self, least.ln() / (self.far / whole.far).ln())
    }

    /// Turned by `turn` radians round what it looks at.
    pub(super) fn turned(&self, turn: f32) -> Self {
        Self {
            toward: Quat::from_rotation_y(turn) * self.toward,
            ..*self
        }
    }

    /// `self`, so far back that a picture of `size`, if it is narrower than the corner, shows as much from side to side.
    pub(super) fn in_picture(self, size: Vec2) -> Self {
        let narrower = hit_look().frame.aspect.0.0 * size.y / size.x;
        Self {
            far: self.far * narrower.max(1.0),
            ..self
        }
    }

    /// How many metres at what it looks at are as long as a picture is high.
    pub(super) fn high(&self) -> f32 {
        2.0 * self.far * (0.5 * self.field).tan()
    }

    /// How many pixels of a picture of `size` a metre at `point` is; `None` for one behind the eye.
    pub(super) fn px_at(&self, point: Vec3, size: Vec2) -> Option<f32> {
        let before = self.far - (point - self.at).dot(self.toward);
        (before > 0.0).then(|| size.y / (2.0 * before * (0.5 * self.field).tan()))
    }

    /// Where `point` is seen in that picture, from its upper left corner.
    pub(super) fn sees(&self, point: Vec3, size: Vec2) -> Option<Vec2> {
        let (right, up) = basis(self.toward);
        let off = point - self.at;
        let across = Vec2::new(off.dot(right), -off.dot(up));
        Some(0.5 * size + across * self.px_at(point, size)?)
    }

    /// The line of sight through `at` in that picture, in the record's frame.
    pub(super) fn through(&self, at: Vec2, size: Vec2) -> Ray3d {
        let (right, up) = basis(self.toward);
        let off = (at - 0.5 * size) * self.high() / size.y;
        let eye = self.pose().translation;
        let seen = self.at + right * off.x - up * off.y;
        let along = Dir3::new(seen - eye).expect("the eye stands off what it looks at");
        Ray3d::new(eye, along)
    }

    /// Turned by a hand, `turn` radians round what it looks at, to its left, and over it, within `steepest` of level.
    pub(super) fn by_hand(&self, turn: Vec2, steepest: f32) -> Self {
        let (round, over) = (self.toward.x.atan2(self.toward.z), self.toward.y.asin());
        let over = (over + turn.y).clamp(-steepest, steepest);
        Self {
            toward: Quat::from_euler(EulerRot::YXZ, round - turn.x, -over, 0.0) * Vec3::Z,
            ..*self
        }
    }

    /// What it looks at once a hand has drawn that along by `drawn`, in shares of the picture's height.
    pub(super) fn drawn_along(&self, drawn: Vec2) -> Vec3 {
        let (right, up) = basis(self.toward);
        self.at + (up * drawn.y - right * drawn.x) * self.high()
    }

    pub(super) fn pose(&self) -> Transform {
        Transform::from_translation(self.at + self.toward * self.far).looking_at(self.at, Vec3::Y)
    }
}

/// The eye's right and up, along `toward`.
fn basis(toward: Vec3) -> (Vec3, Vec3) {
    let right = Vec3::Y.cross(toward).try_normalize().unwrap_or(Vec3::X);
    (right, toward.cross(right))
}

/// What `of` is, at most one.
fn up_to(of: f32, enough: f32) -> f32 {
    (of / enough).clamp(0.0, 1.0)
}

/// `flat` raised by `degrees`.
fn raised(flat: Vec3, degrees: f32) -> Vec3 {
    let (up, along) = degrees.to_radians().sin_cos();
    flat * along + Vec3::Y * up
}

/// Of a body or several, the corners farthest along 13 ways and back: near enough their hull for a frame.
fn outline<'a>(bodies: impl Iterator<Item = &'a Body<'a>>) -> Vec<Vec3> {
    let ways = (0..27).map(|n| IVec3::new(n / 9 - 1, n / 3 % 3 - 1, n % 3 - 1).as_vec3());
    let mut farthest: Vec<(Vec3, f32, Option<Vec3>)> = (ways.filter(|way| *way != Vec3::ZERO))
        .map(|way| (way, f32::NEG_INFINITY, None))
        .collect();
    for corner in bodies.flat_map(|body| body.corners()) {
        for (way, far, at) in &mut farthest {
            let here = corner.dot(*way);
            if here > *far {
                (*far, *at) = (here, Some(corner));
            }
        }
    }
    farthest.into_iter().filter_map(|(.., at)| at).collect()
}

/// About [`SAMPLES`] corners of `bodies`.
fn samples(bodies: &[&Body]) -> Vec<Vec3> {
    let corners: Vec<Vec3> = bodies.iter().flat_map(|body| body.corners()).collect();
    let step = (corners.len() / SAMPLES).max(1);
    corners.into_iter().step_by(step).collect()
}

/// The mean of `of` over `all`; 1 of none.
fn mean<T>(all: &[T], of: impl Fn(&T) -> f32) -> f32 {
    if all.is_empty() {
        return 1.0;
    }
    all.iter().map(of).sum::<f32>() / all.len() as f32
}

/// The eyes a record is told from, and what follows from where they stand.
pub(super) struct Eyes {
    pub(super) whole: Eye,
    pub(super) close: Eye,
    /// Parts that lost some HP and would hide what went out of action, by their places in the plan.
    pub(super) clear: BTreeSet<usize>,
    /// How far a burst inside a part lies behind the side of it that one sees (m).
    pub(super) lift: f32,
}

impl Eyes {
    pub(super) fn of(plan: &Plan, met: &Met, traces: &Traces, cut: Option<&Opened>) -> Self {
        let look = &hit_look().eyes;
        let hull = met.bodies.iter().filter(|body| body.part.is_hull());
        let tank = outline(hull);
        let (whole, close) = match (plan.way, cut) {
            (Way::Cut { plate }, Some(opened)) => onto_cut(look, plan, plate, opened, &tank),
            (Way::Angle { normal, .. }, Some(opened)) => {
                onto_angle(look, plan, normal, opened, &tank)
            }
            (Way::Cut { .. }, None) => unreachable!("a tank told by a cut is cut"),
            (Way::Angle { turn, .. }, None) | (Way::Bounce { turn }, _) => {
                beside_bounce(look, plan, turn, &tank)
            }
            (Way::Outside { .. }, Some(opened)) => {
                beside_cut(look, opened, plan.entry, look.cut.width_m.0.high, &tank)
            }
            (Way::Outside { .. }, None) | (Way::Glass { .. }, _) => {
                among_parts(look, plan, met, traces, &tank)
            }
        };
        let mut eyes = Self {
            whole,
            close,
            clear: BTreeSet::new(),
            lift: 0.0,
        };
        if matches!(plan.way, Way::Glass { .. }) {
            eyes.clear = hiding(plan, met, close.toward);
            eyes.lift = lift(plan, met, close.toward);
        }
        eyes
    }

    /// Whether `bodies` stand before the cut, or before the steel it shows.
    pub(super) fn is_before(&self, bodies: &[&Body], cut: &Opened) -> bool {
        let (low, high) = bounds(bodies.iter().flat_map(|body| body.corners()));
        let (stop, exit) = (cut.stop, cut.exit());
        let in_front = |from| is_near((low, high), from, self.close.toward, AWAY);
        cut.plane.takes(low.midpoint(high)) || [stop, exit].into_iter().any(in_front)
    }
}

/// Onto the cut through `crossings[plate]`, which held the round, as near as lets the tank still be known round it.
fn onto_cut(look: &HitEyes, plan: &Plan, plate: usize, cut: &Opened, tank: &[Vec3]) -> (Eye, Eye) {
    let by = &look.cut;
    let (first, exit) = (plan.crossings[0].entry, cut.exit());
    let steel = plan.crossings[plate].entry.distance(cut.stop) + cut.left;
    let least = by.width_m.0;
    let wide = (steel * by.steel_wide.0.0)
        .clamp(least.low, least.high)
        .max(first.distance(exit) * by.path_wide.0.0);
    beside_cut(look, cut, first.midpoint(exit), wide, tank)
}

/// Across the path of the round, which comes from the left, a little from outside and from above, or the plate would hide
/// who sits behind it: onto so `wide` a part of the cut round `middle` (m).
fn beside_cut(look: &HitEyes, cut: &Opened, middle: Vec3, wide: f32, tank: &[Vec3]) -> (Eye, Eye) {
    let (by, field) = (&look.cut, look.cut.field_deg.0.0.to_radians());
    let out = cut.plane.out;
    let right = Vec3::Y.cross(out);
    let (aside, square) = by.aside_deg.0.0.to_radians().sin_cos();
    let toward = (out * square - right * aside + Vec3::Y * by.up.0.0).normalize();
    let ends = [-0.5, 0.5].map(|end| middle + right * wide * end);
    let whole = Eye::fit(tank, toward, look.edge.0.0, field);
    let close = Eye::fit(&ends, toward, 0.0, field);
    (whole, if close.far < whole.far { close } else { whole })
}

/// Onto the plane of a bounce's angle, a little from outside, or a plate that stands upright would be a line seen from
/// straight above; and far enough off to show where on the tank it is. The point the round touched stands out from the
/// middle, with the tank on its other side.
fn onto_angle(
    look: &HitEyes,
    plan: &Plan,
    normal: Vec3,
    cut: &Opened,
    tank: &[Vec3],
) -> (Eye, Eye) {
    let (by, field) = (&look.angle, look.field_deg.0.0.to_radians());
    let (aside, square) = by.aside_deg.0.0.to_radians().sin_cos();
    let toward = cut.plane.out * square + normal * aside;
    let whole = Eye::fit(tank, toward, look.edge.0.0, field);
    let mut close = Eye {
        far: whole.far * by.nearest.0.0,
        ..whole
    };
    close.at = plan.entry - normal * by.inward.0.0 * close.high();
    (whole, close)
}

/// Where one sees the angle and the face it was met at, the round coming from the left.
fn beside_bounce(look: &HitEyes, plan: &Plan, turn: f32, tank: &[Vec3]) -> (Eye, Eye) {
    let (by, field) = (&look.bounce, look.field_deg.0.0.to_radians());
    let at = plan.line.at(turn);
    let (into, away) = (
        plan.line.way((turn - OFF).max(0.0)),
        plan.line.way(turn + OFF),
    );
    let face = plan.impact_normal;
    let across = (into.cross(away).try_normalize())
        .or_else(|| into.cross(face).try_normalize())
        .unwrap_or_else(|| face.any_orthonormal_vector());
    let score = |toward: Vec3, rise: f32| {
        toward.dot(across).abs()
            + by.face.0.0 * up_to(toward.dot(face), by.face_enough.0.0)
            + by.from_left.0.0 * basis(toward).0.dot(away)
            - by.off_rise.0.0 * (rise - by.rise_deg.0.0).abs()
    };
    let round = (0..360).step_by(15).map(|turn| (turn as f32).to_radians());
    let eyes = round.flat_map(|turn| {
        let flat = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
        by.rises_deg
            .0
            .iter()
            .map(move |rise| (raised(flat, rise.0), rise.0))
    });
    let (toward, _) = best(eyes, |&(toward, rise)| score(toward, rise));
    let arm = by.leg_m.0.0.max(plan.calibre * by.leg_calibres.0.0);
    let shown = [
        at - into * arm,
        at + away * arm,
        at + face * arm * by.over.0.0,
        at - face * arm * by.under.0.0,
    ];
    let whole = Eye::fit(tank, toward, look.edge.0.0, field);
    let close = Eye::fit(&shown, toward, look.edge.0.0, field);
    (whole, close.no_nearer(&whole, by.nearest.0.0))
}

/// The first of `eyes` that `score` has highest.
fn best<T>(eyes: impl Iterator<Item = T>, score: impl Fn(&T) -> f32) -> T {
    eyes.map(|eye| (score(&eye), eye))
        .reduce(|best, next| if next.0 > best.0 + 1e-6 { next } else { best })
        .expect("the look names an eye at least")
        .1
}

/// More across the path than along it, from where one sees what the round met first on the side it was struck from,
/// and everything that went out of action. Of a shot that took nothing, onto the face it met.
fn among_parts(
    look: &HitEyes,
    plan: &Plan,
    met: &Met,
    traces: &Traces,
    tank: &[Vec3],
) -> (Eye, Eye) {
    let field = look.field_deg.0.0.to_radians();
    let is_outside = plan.is_outside();
    let all = &look.parts;
    let by = if is_outside { &all.outside } else { &all.glass };
    let into = plan.line.way((plan.contact_arc - OFF).max(0.0));
    let face = plan.impact_normal;
    let hits = Rays::new(met.of_boxes(plan, BoxPlan::struck));
    // What went out of action is what is to be seen; where nothing did, what lost HP.
    let is_any_out = plan.boxes.iter().any(BoxPlan::put_out);
    let is_shown = |b: &BoxPlan| if is_any_out { b.put_out() } else { b.struck() };
    let shown: Vec<(usize, Vec<Vec3>)> = (plan.boxes.iter().enumerate())
        .filter(|(_, b)| is_shown(b))
        .map(|(index, _)| (index, samples(&met.boxes[index])))
        .collect();
    /// Resolution, metres: a hit on the outside is seen where nothing of the tank stands before it nor so far beside
    /// it, asked so far off its face.
    const BESIDE: (f32, f32) = (0.3, 0.05);
    let walls = is_outside.then(|| Rays::new(met.bodies.iter().filter(|body| body.is_outside)));
    let (side, up) = face.any_orthonormal_pair();
    let spots: Vec<Vec3> = [Vec3::ZERO, side, -side, up, -up]
        .map(|beside| plan.impact_point + face * BESIDE.1 + beside * BESIDE.0)
        .into();
    let seen = |toward: Vec3| match &walls {
        Some(walls) => mean(&spots, |&spot| {
            f32::from(u8::from(walls.first(spot, toward, AWAY).is_none()))
        }),
        None => mean(&shown, |(index, corners)| {
            let own = &*plan.boxes[*index].name;
            mean(corners, |&corner| {
                let before = hits.first(corner + toward * OFF, toward, AWAY);
                f32::from(u8::from(
                    before.is_none_or(|hit| hit.body.component == Some(own)),
                ))
            })
        }),
    };
    let struck = struck_faces(plan, met, traces);
    let sides = |toward: Vec3, faces: &[Vec<(Vec3, Vec3)>]| {
        mean(faces, |faces| {
            mean(faces, |&(at, normal)| {
                let turned = normal.dot(toward);
                let is_free = || hits.first(at + toward * OFF, toward, AWAY).is_none();
                if turned > all.side_from.0.0 && is_free() {
                    up_to(turned, all.side_enough.0.0)
                } else {
                    0.0
                }
            })
        })
    };
    let (first, rest) = struck.split_at(struck.len().min(1));
    let score = |&(toward, rise): &(Vec3, f32)| {
        let across = (1.0 - toward.dot(into).powi(2)).max(0.0).sqrt();
        let from_left = basis(toward).0.dot(into) > 0.0;
        let hits = if is_outside {
            0.0
        } else {
            all.first.0.0 * sides(toward, first) + all.others.0.0 * sides(toward, rest)
        };
        all.across.0.0 * across
            + by.face.0.0 * up_to(face.dot(toward), by.face_enough.0.0)
            + by.seen.0.0 * seen(toward)
            + hits
            + if from_left { all.from_left.0.0 } else { 0.0 }
            - all.off_rise.0.0 * (rise - all.rise_deg.0.0).abs()
    };
    /// Resolution: a sine; a round that falls more steeply comes from no side.
    const PLUNGES: f32 = 0.94;
    // All round then, else so far to either side of where the round came from.
    let back = (-into * Vec3::new(1.0, 0.0, 1.0)).try_normalize();
    let back = back.filter(|_| into.y.abs() <= PLUNGES);
    let asides: Vec<f32> = match back {
        Some(_) => (all.asides_deg.0.iter())
            .flat_map(|aside| [aside.0, -aside.0])
            .collect(),
        None => (0..8).map(|eighth| 45.0 * eighth as f32).collect(),
    };
    let flat = back.unwrap_or(Vec3::NEG_Z);
    let eyes = asides.iter().flat_map(|aside| {
        let flat = Quat::from_rotation_y(aside.to_radians()) * flat;
        by.rises_deg
            .0
            .iter()
            .map(move |rise| (raised(flat, rise.0), rise.0))
    });
    let (toward, _) = best(eyes, score);

    let whole = Eye::fit(tank, toward, look.edge.0.0, field);
    let entry = plan.entry;
    if is_outside {
        let close = Eye {
            at: entry.lerp(whole.at, 1.0 - all.onto_hit.0.0),
            far: whole.far * by.nearest.0.0,
            ..whole
        };
        return (whole, close);
    }
    let (right, up) = basis(toward);
    let round_entry =
        [Vec3::ZERO, right, -right, up, -up].map(|beside| entry + beside * all.round_hit_m.0.0);
    let of_shown = shown
        .iter()
        .flat_map(|(index, _)| outline(met.boxes[*index].iter().copied()));
    let run = (0..=8).map(|step| {
        plan.line
            .at(plan.contact_arc.lerp(plan.end_arc, step as f32 / 8.0))
    });
    let points: Vec<Vec3> = (round_entry.into_iter())
        .chain([entry - into * all.before_hit_m.0.0])
        .chain(of_shown)
        .chain(run)
        .chain(plan.burst.iter().map(|burst| burst.point))
        .collect();
    let close = Eye::fit(&points, toward, look.edge.0.0, field).no_nearer(&whole, by.nearest.0.0);
    // A push too short to be one is none.
    (
        whole,
        if close.far < whole.far * all.least_push.0.0 {
            close
        } else {
            whole
        },
    )
}

/// Of each part that lost HP, in the order the shot reached them, where it was met and the normal there.
fn struck_faces(plan: &Plan, met: &Met, traces: &Traces) -> Vec<Vec<(Vec3, Vec3)>> {
    let mut reached: Vec<(f32, usize)> = (plan.boxes.iter().enumerate())
        .filter(|(_, b)| b.struck())
        .map(|(index, b)| (b.reached_at.unwrap_or(0.0), index))
        .collect();
    reached.sort_by(|a, b| a.0.total_cmp(&b.0));
    let faces = reached
        .into_iter()
        .map(|(_, index)| match met.pass_of(index) {
            Some(pass) => vec![(pass.into.at, pass.into.normal)],
            None => (traces.pieces.iter())
                .filter_map(|piece| Some((piece.end(), piece.met?)))
                .filter(|(_, (met, _))| *met == index)
                .map(|(end, (_, normal))| (end, normal))
                .collect(),
        });
    faces.filter(|faces| !faces.is_empty()).collect()
}

/// The parts that lost some HP and cover, seen along `toward`, enough of one that went out of action.
fn hiding(plan: &Plan, met: &Met, toward: Vec3) -> BTreeSet<usize> {
    let reduced = Rays::new(met.of_boxes(plan, |b| b.struck() && !b.lost));
    let place = |name: &str| plan.boxes.iter().position(|b| b.name == name);
    let mut hiding = BTreeSet::new();
    for (_, bodies) in (plan.boxes.iter().zip(&met.boxes)).filter(|(b, _)| b.put_out()) {
        let corners = samples(bodies);
        let mut covered = vec![0; plan.boxes.len()];
        for &corner in &corners {
            let before = reduced.all(corner + toward * OFF, toward, AWAY).into_iter();
            let before: BTreeSet<usize> = before
                .filter_map(|hit| place(hit.body.component?))
                .collect();
            before.into_iter().for_each(|index| covered[index] += 1);
        }
        let enough = hit_look().eyes.parts.hides.0.0 * corners.len() as f32;
        let hides = |&index: &usize| covered[index] as f32 >= enough;
        hiding.extend(
            (0..covered.len())
                .filter(|index| covered[*index] > 0)
                .filter(hides),
        );
    }
    hiding
}

/// How far behind the near side of the part it is in the burst lies, seen along `toward` (m).
fn lift(plan: &Plan, met: &Met, toward: Vec3) -> f32 {
    let Some(burst) = &plan.burst else {
        return 0.0; // None.
    };
    let out_of = |bodies: &Vec<&Body>| {
        let hit = Rays::new(bodies.iter().copied()).first(burst.point, toward, AWAY)?;
        (!hit.enters).then_some(hit.at)
    };
    (plan.boxes.iter().zip(&met.boxes))
        .filter(|(b, _)| b.struck())
        .filter_map(|(_, bodies)| out_of(bodies))
        .fold(0.0, f32::max)
}
