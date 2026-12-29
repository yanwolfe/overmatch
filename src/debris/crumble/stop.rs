//! The plastic stop of a landing's contact points all at once, in the game's environment destruction
//! model (game state only): how much each gives for every closing speed to end.
//!
//! The impulses `J ≥ 0` (N·s) are those that take the most energy, `E = v·J − ½ J·W J`, `W` what
//! the bodies yield at the points together: at that most each point either stops (`W J = v`) or
//! gives nothing and parts (DERIVED, a frictionless rigid stop of a body its contacts only push).
//!
//! That most names one motion of the bodies, the least that leaves no point closing, and its energy
//! is `E` (DERIVED, the problem's dual). Where points can share it in many ways it names no sharing;
//! the stop's is the nearest to what the solver handed out. So a stop is two solves of one form in
//! the bodies' freedoms ([`Lot::meet`]): that motion, then the pushes that give it.

use std::collections::{BTreeMap, BTreeSet};

use bevy::math::{DMat3, DVec3};
use smallvec::SmallVec;

use super::root;
use crate::construction::fracture::bondsolve::Wrench;

/// What a body yields to an impulse, about its centre of mass; zero for one no contact moves.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mobility {
    /// 1/kg along each axis.
    pub(super) linear: DVec3,
    /// 1/(kg m²).
    pub(super) angular: DMat3,
}

/// One point: per side, its body's index and the wrench a unit impulse puts on it about that
/// body's centre; and the speed (m/s) the two sides close at, zero or less for one at rest or
/// parting.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub(super) sides: [(usize, Wrench); 2],
    pub(super) closing: f64,
}

/// Per row its impulse, N·s; the energy those take together, J, never below zero; and the scalar
/// operations it cost, a DERIVED count.
#[derive(Clone, Debug, Default)]
pub(super) struct Stop {
    pub(super) impulses: Vec<f64>,
    pub(super) energy: f64,
    pub(super) work: u64,
}

/// Resolution: a point closing at less than this share of the landing's fastest has stopped. The
/// speeds are the solver's `f32`s, about 1e-6 m/s at a landing's few m/s, against a fastest of at
/// least a rest speed near 0.1 m/s: ten times that noise.
const STOPPED: f64 = 1e-4;

/// Resolution: what every point gives way by, as a share of the freest one's yield, so that two
/// immovable bodies closing on one another end too. It leaves a point closing by more than
/// [`STOPPED`], the harder it is pressed and the freer that one is, which a light piece, or one struck
/// far off its long axis, can be for its whole lot: by up to 7e-3 of the fastest in 2,072 recorded
/// landings, one of which takes 39 J of the law's 50 (MEASURED on a port). Beside a body of a few kilograms
/// or less in a tight gap it is more, up to 0.17, worth under 0.3 J (MEASURED on a port).
const GIVES: f64 = 1e-9;

/// Resolution: how far above [`GIVES`] the first solve starts and comes down, each time from the
/// motion it has, so that few rows turn at a time: lots of 160 points and more take 42 steps in the
/// mean for 85 without (MEASURED on a port, hosted drives). The answer is the last give's alone.
const EASED: [f64; 3] = [1e6, 1e3, 1.0];

/// Resolution: a solve has its answer once its pushes give the motion they should to within this
/// share of what counts as stopped, at every point: they are then exactly those of points closing by
/// that much more or less (DERIVED). Rounding alone leaves under a millionth of it (MEASURED on a
/// port, recorded landings and dead-level panels to 9,540 points).
const SETTLED: f64 = 0.5;

/// Resolution: steps no solve needs: the longest took 86 in 2,072 recorded landings (MEASURED on a
/// port) and 75 in a million random ones (MEASURED). Past this many it is broken, as rounding alone
/// can leave it from some 95,000 like points on (MEASURED on a port).
const STEPS: usize = 1000;

/// A body's freedoms.
const SIX: usize = 6;
/// One body's motion or push, scaled so that half a motion's square is its energy, J ([`felt`]).
type Six = [f64; SIX];
/// By rows.
type Block = [Six; SIX];

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Takes `by` times `of` from `x`.
fn less(x: &mut [f64], of: &[f64], by: f64) {
    x.iter_mut().zip(of).for_each(|(x, of)| *x -= by * of);
}

fn moves(body: &Mobility) -> bool {
    body.linear != DVec3::ZERO || body.angular != DMat3::ZERO
}

/// The lower `L` of `m = L Lᵀ` in place of `m`'s lower half. `m` is `least` along its diagonal and
/// squares, so no pivot is under `least` (DERIVED), though rounding over tens of thousands of like
/// rows would take one there. At a `least` of zero a direction `m` has nothing in is zero in `L`.
fn factor<const N: usize>(m: &mut [[f64; N]; N], least: f64) {
    for j in 0..N {
        let (above, below) = m.split_at_mut(j + 1);
        let own = &mut above[j];
        let root = (own[j] - dot(&own[..j], &own[..j])).max(least).sqrt();
        own[j] = root;
        for row in below {
            let left = row[j] - dot(&row[..j], &own[..j]);
            row[j] = if root > 0.0 { left / root } else { 0.0 };
        }
    }
}

/// `L⁻¹ x`.
fn forward(l: &Block, mut x: Six) -> Six {
    for i in 0..SIX {
        x[i] = (x[i] - dot(&l[i][..i], &x[..i])) / l[i][i];
    }
    x
}

/// `L⁻ᵀ x`.
fn back(l: &Block, mut x: Six) -> Six {
    for i in (0..SIX).rev() {
        let (before, own) = x.split_at_mut(i);
        own[0] /= l[i][i];
        less(before, &l[i], own[0]);
    }
    x
}

/// `L` of the body's yield `L Lᵀ`: a motion `L x` has the energy `½ |x|²`. The linear part, and the
/// angular one transposed.
fn scale(body: &Mobility) -> (DVec3, DMat3) {
    let mut turn = body.angular.transpose().to_cols_array_2d();
    factor(&mut turn, 0.0);
    let kept = |i: usize| {
        DVec3::from_array(std::array::from_fn(
            |j| if j <= i { turn[i][j] } else { 0.0 },
        ))
    };
    (
        DVec3::from_array(body.linear.to_array().map(f64::sqrt)),
        DMat3::from_cols(kept(0), kept(1), kept(2)),
    )
}

/// The motion a unit of `wrench` gives a body of this [`scale`].
fn felt((linear, turn): (DVec3, DMat3), wrench: Wrench) -> Six {
    let (push, turn) = (wrench.linear * linear, turn * wrench.angular);
    [push.x, push.y, push.z, turn.x, turn.y, turn.z]
}

/// A row of a [`Lot`]: what its unit push is to each body it moves, the one taken out first in
/// front, and the join of two.
#[derive(Clone)]
struct Push {
    on: SmallVec<[(usize, Six); 2]>,
    join: Option<usize>,
}

impl Push {
    /// How fast its point parts by `motion`.
    fn along(&self, motion: &[Six]) -> f64 {
        self.on.iter().map(|(body, q)| dot(q, &motion[*body])).sum()
    }
}

/// What [`Lot::meet`] solves: the motion `y` that makes least
/// `½ stiff |y|² + toward·y + Σ max(0, from − q·y)² / (2 give)` over the rows, `q` a row's unit push.
/// A row presses by `J = max(0, from − q·y) / give`, and `stiff y = Σ J q − toward`, at each point to
/// `within`, m/s.
struct Meeting<'a> {
    give: f64,
    from: &'a [f64],
    stiff: f64,
    toward: &'a [Six],
    within: f64,
}

/// Rows that share moving bodies, and those bodies in the order they are taken out of the solve: the
/// one joined to the fewest others left goes first, and leaves those joined to each other.
struct Lot {
    pushes: Vec<Push>,
    /// Per body, those after it that it is joined to as it goes, ascending, and each join's index.
    later: Vec<Vec<(usize, usize)>>,
    joins: usize,
    /// The most any row's bodies yield to its push, 1/kg.
    freest: f64,
}

/// The join to the body `to` among a body's `later`.
fn join(later: &[(usize, usize)], to: usize) -> usize {
    let at = later.binary_search_by_key(&to, |&(body, _)| body);
    later[at.expect("two bodies of a row, or that one before them joined, are joined")].1
}

impl Lot {
    /// The rows `own` of `rows` between `bodies`.
    fn of(bodies: &[Mobility], rows: &[Row], own: &[usize]) -> Self {
        let on =
            |r: usize| (rows[r].sides.into_iter()).filter(move |&(body, _)| moves(&bodies[body]));
        let mut left: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for &r in own {
            for (body, _) in on(r) {
                let others = on(r).map(|(other, _)| other).filter(|&other| other != body);
                left.entry(body).or_default().extend(others);
            }
        }
        let mut places = BTreeMap::new();
        let mut met = Vec::new();
        while let Some((&body, _)) = left.iter().min_by_key(|(_, others)| others.len()) {
            let others = left.remove(&body).expect("it was found there");
            for other in &others {
                let joined = left.get_mut(other).expect("a join holds both its bodies");
                joined.extend(others.iter().filter(|&another| another != other));
                joined.remove(&body);
            }
            places.insert(body, met.len());
            met.push(others);
        }
        let mut joins = 0;
        let later: Vec<Vec<(usize, usize)>> = (met.iter())
            .map(|others| {
                let mut later: Vec<usize> = others.iter().map(|other| places[other]).collect();
                later.sort_unstable();
                let from = joins;
                joins += later.len();
                later.into_iter().zip(from..).collect()
            })
            .collect();
        let scales: BTreeMap<usize, _> = (places.keys())
            .map(|&body| (body, scale(&bodies[body])))
            .collect();
        let pushes: Vec<Push> = (own.iter())
            .map(|&r| {
                let mut on: SmallVec<[(usize, Six); 2]> = on(r)
                    .map(|(body, wrench)| (places[&body], felt(scales[&body], wrench)))
                    .collect();
                on.sort_unstable_by_key(|&(body, _)| body);
                let join = match on[..] {
                    [(first, _), (second, _)] => Some(join(&later[first], second)),
                    _ => None,
                };
                Push { on, join }
            })
            .collect();
        let yields = |push: &Push| push.on.iter().map(|(_, q)| dot(q, q)).sum::<f64>();
        Self {
            freest: pushes.iter().map(yields).fold(0.0, f64::max),
            pushes,
            later,
            joins,
        }
    }

    /// The motion `impulses` give together.
    fn moved(&self, impulses: &[f64]) -> Vec<Six> {
        let mut motion = vec![[0.0; SIX]; self.later.len()];
        for (push, impulse) in self.pushes.iter().zip(impulses) {
            for (body, q) in &push.on {
                less(&mut motion[*body], q, -impulse);
            }
        }
        motion
    }

    /// `stiff + Σ q qᵀ / give` over the rows that press, with each body taken out of those it is
    /// joined to: its own `L`, and per join what is left of it, by the later body's freedoms.
    fn take_out(&self, law: &Meeting, short: &[f64]) -> [Vec<Block>; 2] {
        let still =
            std::array::from_fn(|i| std::array::from_fn(|j| if i == j { law.stiff } else { 0.0 }));
        let mut own: Vec<Block> = vec![still; self.later.len()];
        let mut joins: Vec<Block> = vec![[[0.0; SIX]; SIX]; self.joins];
        let gather = |block: &mut Block, a: &Six, b: &Six| {
            (block.iter_mut().zip(a)).for_each(|(row, a)| less(row, b, -a / law.give));
        };
        for (push, _) in (self.pushes.iter().zip(short)).filter(|&(_, &short)| short > 0.0) {
            for (body, q) in &push.on {
                gather(&mut own[*body], q, q);
            }
            if let Some(join) = push.join {
                gather(&mut joins[join], &push.on[1].1, &push.on[0].1);
            }
        }
        for (body, later) in self.later.iter().enumerate() {
            factor(&mut own[body], law.stiff);
            for &(_, join) in later {
                joins[join] = joins[join].map(|row| forward(&own[body], row));
            }
            for (k, &(a, on_a)) in later.iter().enumerate() {
                let on_a = joins[on_a];
                for &(b, on_b) in &later[k..] {
                    let on_b = joins[on_b];
                    let left = if a == b {
                        &mut own[a]
                    } else {
                        &mut joins[join(&self.later[a], b)]
                    };
                    for (left, b) in left.iter_mut().zip(&on_b) {
                        (left.iter_mut().zip(&on_a)).for_each(|(left, a)| *left -= dot(b, a));
                    }
                }
            }
        }
        [own, joins]
    }

    /// The motion that `x` is the push of, by what [`Self::take_out`] left.
    fn put_back(&self, [own, joins]: &[Vec<Block>; 2], mut x: Vec<Six>) -> Vec<Six> {
        for (body, later) in self.later.iter().enumerate() {
            let pushed = forward(&own[body], x[body]);
            x[body] = pushed;
            for &(other, join) in later {
                (x[other].iter_mut().zip(&joins[join]))
                    .for_each(|(x, row)| *x -= dot(row, &pushed));
            }
        }
        for (body, later) in self.later.iter().enumerate().rev() {
            let mut own_x = x[body];
            for &(other, join) in later {
                (joins[join].iter().zip(x[other])).for_each(|(row, by)| less(&mut own_x, row, by));
            }
            x[body] = back(&own[body], own_x);
        }
        x
    }

    /// The operations of one step of [`Self::meet`]: its rows read and gathered, its bodies taken
    /// out and put back.
    fn step_ops(&self) -> u64 {
        let sides: usize = self.pushes.iter().map(|push| push.on.len()).sum();
        let left: usize = (self.later.iter())
            .map(|later| later.len() * (later.len() + 1) / 2)
            .sum();
        let bodies = 220 * self.later.len() + 400 * self.joins + 430 * left;
        (20 * self.pushes.len() + 150 * sides + bodies) as u64
    }

    /// `law`'s pushes and motion, from a `motion` near it, and the operations they took.
    ///
    /// Newton's method with the least along each step found exactly, which comes to the answer in
    /// finitely many steps (DERIVED): what it lowers curves upward everywhere and is quadratic
    /// between the motions at which a row turns, from pressing to not or back. A step goes to the
    /// least of the quadratic it stands on, or as far that way as lowers the whole most, so it closes
    /// on the one least there is; near that, every quadratic has its least there too, and the next
    /// step is there.
    ///
    /// `f64` keeps that end. A row's shortfall is stepped along with the motion: rounding then shifts
    /// its `from` by a last place, once, and its push errs by its own last place alone. Read off the
    /// motion at every step it would err by a last place of a whole closing speed over `give`, alike
    /// in like rows, which over some 3,000 of them comes to more than `within`. A row rounding turns
    /// back and forth presses by about nothing either way, and the end reads the pushes, not which
    /// rows press.
    fn meet(&self, law: &Meeting, mut motion: Vec<Six>) -> (Vec<f64>, Vec<Six>, u64) {
        // Per row what the motion leaves of `from`; it presses where that is above nothing.
        let mut short: Vec<f64> = (self.pushes.iter().zip(law.from))
            .map(|(push, from)| from - push.along(&motion))
            .collect();
        for step in 0..STEPS {
            let pushes: Vec<f64> = short.iter().map(|s| s.max(0.0) / law.give).collect();
            let mut owed = self.moved(&pushes);
            less(owed.as_flattened_mut(), law.toward.as_flattened(), 1.0);
            less(owed.as_flattened_mut(), motion.as_flattened(), law.stiff);
            if (self.pushes.iter()).all(|push| push.along(&owed).abs() <= law.within) {
                return (pushes, motion, step as u64 * self.step_ops());
            }
            let way = self.put_back(&self.take_out(law, &short), owed.clone());
            // Along the way the slope of what it lowers starts at `-rise` and grows by `rise` a step.
            let mut rise = dot(way.as_flattened(), owed.as_flattened());
            let mut slope = -rise;
            let by: Vec<f64> = self.pushes.iter().map(|push| push.along(&way)).collect();
            let mut turns: Vec<(f64, f64, f64)> = (short.iter().copied().zip(by.iter().copied()))
                .filter(|&(short, by)| by != 0.0 && (short > 0.0) == (by > 0.0))
                .map(|(short, by)| (short / by, short, by))
                .collect();
            turns.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for (at, short, by) in turns {
                if slope + rise * at >= 0.0 {
                    break;
                }
                let sign = if short > 0.0 { 1.0 } else { -1.0 };
                slope += sign * short * by / law.give;
                rise -= sign * by * by / law.give;
            }
            let far = -slope / rise;
            less(motion.as_flattened_mut(), way.as_flattened(), -far);
            less(&mut short, &by, far);
        }
        panic!(
            "a stop's solve comes to its answer: {} points between {} bodies have not in {STEPS} \
             steps",
            self.pushes.len(),
            self.later.len()
        );
    }

    /// The stop of its rows, `closing` as [`Row::closing`], from the impulses `from`; a point closing
    /// at no more than `stopped` has. Along `from`, `s v·f − ½ s² f·W f` peaks at `s = v·f / f·W f`
    /// (DERIVED), and `from` is cut to that where it is past it, so it takes no less than none. Where
    /// it takes more than the stop found it is the stop: what it leaves closing is then worth less than
    /// what [`STOPPED`] and [`GIVES`] leave.
    fn stop(mut self, closing: &[f64], from: &[f64], stopped: f64) -> Stop {
        let square = |motion: &[Six]| dot(motion.as_flattened(), motion.as_flattened());
        let taking = square(&self.moved(from));
        let share = if taking > 0.0 {
            (dot(closing, from) / taking).clamp(0.0, 1.0)
        } else {
            1.0 // No body yields to it.
        };
        let kept = Stop {
            impulses: from.iter().map(|impulse| share * impulse).collect(),
            energy: share * dot(closing, from) - 0.5 * share * share * taking,
            work: 40 * closing.len() as u64,
        };
        if closing.iter().all(|&closing| closing <= stopped) || self.freest == 0.0 {
            return kept; // Nothing closes, or no body yields.
        }
        let over: Vec<f64> = closing.iter().map(|closing| closing - stopped).collect();
        let still = vec![[0.0; SIX]; self.later.len()];
        let within = SETTLED * stopped;
        let (mut motion, mut work) = (still.clone(), kept.work);
        for eased in EASED {
            let law = Meeting {
                give: eased * GIVES * self.freest,
                from: &over,
                stiff: 1.0,
                toward: &still,
                within,
            };
            let (_, nearer, ops) = self.meet(&law, motion);
            motion = nearer;
            work += ops;
        }
        // The other rows part, and give nothing.
        let rests: Vec<usize> = (0..closing.len())
            .filter(|&r| closing[r] - self.pushes[r].along(&motion) >= -stopped)
            .collect();
        let resting = |of: &[f64]| rests.iter().map(|&r| of[r]).collect::<Vec<f64>>();
        let handed = resting(&kept.impulses);
        self.pushes = rests.iter().map(|&r| self.pushes[r].clone()).collect();
        let law = Meeting {
            give: 1.0,
            from: &handed,
            stiff: GIVES * self.freest,
            toward: &motion,
            within,
        };
        let (shared, _, ops) = self.meet(&law, still);
        work += ops;
        let energy = dot(&resting(closing), &shared) - 0.5 * square(&self.moved(&shared));
        if kept.energy > energy {
            return Stop { work, ..kept };
        }
        let mut impulses = vec![0.0; closing.len()];
        (rests.iter().zip(shared)).for_each(|(&r, impulse)| impulses[r] = impulse);
        Stop {
            impulses,
            energy,
            work,
        }
    }
}

/// The stop of `rows` between `bodies`, sharing the blow as nearly as it can to `from`, impulses that
/// press (`≥ 0`). Rows no moving body joins stop apart ([`joined`]): what an immovable body takes from
/// one reaches no other. No stop takes less energy than `from` does, nor less than none (`E ≥ 0`),
/// even where immovable bodies closing on one another leave none.
pub(super) fn stop(bodies: &[Mobility], rows: &[Row], from: &[f64]) -> Stop {
    assert!(
        rows.iter().all(|row| row.closing.is_finite()),
        "the solver's contacts close at speeds that are numbers"
    );
    let mut whole = Stop {
        impulses: vec![0.0; rows.len()],
        ..Stop::default()
    };
    let stopped = STOPPED * rows.iter().map(|row| row.closing).fold(0.0, f64::max);
    for own in joined(bodies, rows) {
        let closing: Vec<f64> = own.iter().map(|&r| rows[r].closing).collect();
        let handed: Vec<f64> = own.iter().map(|&r| from[r]).collect();
        let stop = Lot::of(bodies, rows, &own).stop(&closing, &handed, stopped);
        (own.iter().zip(&stop.impulses)).for_each(|(&r, impulse)| whole.impulses[r] = *impulse);
        whole.energy += stop.energy;
        whole.work += stop.work;
    }
    whole
}

/// `rows` by index, in parts that share no body able to move.
fn joined(bodies: &[Mobility], rows: &[Row]) -> Vec<Vec<usize>> {
    let moves = |b: usize| moves(&bodies[b]);
    let mut parent: Vec<usize> = (0..bodies.len()).collect();
    for row in rows {
        let [(a, _), (b, _)] = row.sides;
        if moves(a) && moves(b) {
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (r, row) in rows.iter().enumerate() {
        let [(a, _), (b, _)] = row.sides;
        let mover = if moves(a) { a } else { b };
        parts.entry(root(&mut parent, mover)).or_default().push(r);
    }
    parts.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: a free uniform rod along x, `mass` kg and `length` m, struck upward by the ground
    /// at `xs` (m from its middle), each closing at `speeds` m/s.
    fn rod(mass: f64, length: f64, xs: &[f64], speeds: &[f64]) -> ([Mobility; 2], Vec<Row>) {
        let bend = mass * length * length / 12.0;
        let bodies = [
            Mobility {
                linear: DVec3::splat(mass.recip()),
                angular: DMat3::from_diagonal(DVec3::splat(bend.recip())),
            },
            Mobility {
                linear: DVec3::ZERO,
                angular: DMat3::ZERO,
            },
        ];
        let rows = (xs.iter().zip(speeds))
            .map(|(&x, &closing)| Row {
                sides: [
                    (0, Wrench::at(DVec3::Y, DVec3::X * x)),
                    (1, Wrench::default()),
                ],
                closing,
            })
            .collect();
        (bodies, rows)
    }

    /// Fixture: a spread of places over ±½.
    fn spread(i: usize, by: f64) -> f64 {
        (i as f64 * by).fract() - 0.5
    }

    /// What `stop` leaves each of `rows` closing at, m/s, by the bodies' own motions.
    fn left(bodies: &[Mobility], rows: &[Row], stop: &Stop) -> Vec<f64> {
        let mut pushed = vec![Wrench::default(); bodies.len()];
        for (row, &impulse) in rows.iter().zip(&stop.impulses) {
            for (body, wrench) in row.sides {
                pushed[body].add(wrench, impulse);
            }
        }
        let slowed = |(body, wrench): (usize, Wrench)| {
            wrench.linear.dot(pushed[body].linear * bodies[body].linear)
                + wrench
                    .angular
                    .dot(bodies[body].angular * pushed[body].angular)
        };
        (rows.iter())
            .map(|row| row.closing - row.sides.map(slowed).iter().sum::<f64>())
            .collect()
    }

    /// Under this share of the fastest a fixture's point has stopped: both solves may each miss by
    /// [`SETTLED`], and what [`GIVES`] leaves the fixtures' lightest bodies stays within that.
    const STILL: f64 = STOPPED * (1.0 + 2.0 * SETTLED);

    /// Every point of `stop` that gives has stopped, every one that gives nothing parts, none pulls.
    fn assert_stopped(bodies: &[Mobility], rows: &[Row], stop: &Stop) {
        let fastest = rows.iter().map(|row| row.closing).fold(0.0, f64::max);
        for (i, left) in left(bodies, rows, stop).into_iter().enumerate() {
            let impulse = stop.impulses[i];
            assert!(
                impulse >= 0.0
                    && left <= STILL * fastest
                    && (impulse == 0.0 || left >= -STILL * fastest),
                "row {i} of {fastest} m/s gives {impulse} N s and closes at {left} m/s"
            );
        }
    }

    /// TWO ENDS SHARE ONE STOP: a level rod caught at both ends stops whole, `½ M v²`, each end
    /// giving half its momentum. The landing's press relies on it: a stop of each point alone
    /// gives each end `m_eff v`, a quarter of `M v`, and leaves the other half to the press.
    #[test]
    fn two_ends_give_the_whole_momentum() {
        // Fixture numbers.
        let (mass, speed) = (12.0, 3.0);
        let (bodies, rows) = rod(mass, 4.0, &[-2.0, 2.0], &[speed; 2]);
        let stop = stop(&bodies, &rows, &[1.0, 30.0]);
        let momentum = mass * speed;
        for impulse in &stop.impulses {
            assert!((impulse - momentum / 2.0).abs() <= 1e-3 * momentum);
        }
        let whole = 0.5 * mass * speed * speed;
        assert!((stop.energy - whole).abs() <= 1e-3 * whole);
    }

    /// A RESTING END ANSWERS THE END THAT FALLS: a level rod turning about one end that rests, the
    /// other landing at `v`, stops whole, the falling end giving `M v / 3` and the resting one
    /// `M v / 6` (DERIVED, both ends still after). A mutant that leaves the resting end out has the
    /// falling one give `M v / 4`, and the press takes the rest.
    #[test]
    fn a_resting_end_answers_the_blow() {
        let (mass, speed) = (12.0, 3.0);
        let (bodies, rows) = rod(mass, 4.0, &[-2.0, 2.0], &[0.0, speed]);
        let momentum = mass * speed;
        let stop = stop(&bodies, &rows, &[0.0, momentum / 4.0]);
        for (impulse, part) in stop.impulses.iter().zip([1.0 / 6.0, 1.0 / 3.0]) {
            assert!((impulse - part * momentum).abs() <= 1e-3 * momentum);
        }
    }

    /// A CONTACT PUSHES AND NEVER PULLS: a level rod caught at two points on one side of its
    /// middle pivots on the inner one, and the outer gives nothing: the inner's own stop,
    /// `J = v / (1/M + x²/I)` (DERIVED). A mutant that stops both exactly has the outer pull.
    #[test]
    fn a_point_that_would_pull_parts() {
        let (mass, length, speed) = (12.0, 4.0, 3.0);
        let (bodies, rows) = rod(mass, length, &[0.5, 1.5], &[speed; 2]);
        let stop = stop(&bodies, &rows, &[10.0, 10.0]);
        let alone = speed / (1.0 / mass + 0.25 / (mass * length * length / 12.0));
        assert_eq!(stop.impulses[1], 0.0, "the outer point parts");
        assert!((stop.impulses[0] - alone).abs() <= STILL * alone);
    }

    /// POINTS THAT CAN SHARE A STOP IN MANY WAYS KEEP THE SOLVER'S SHARING: three points under a
    /// level rod, handed half its momentum unevenly, each give 6 N s more: the nearest that stops it.
    /// The knocks' places rely on it: a mutant that starts from nothing shares evenly, 12 each.
    #[test]
    fn a_stop_keeps_the_sharing_it_was_handed() {
        let (mass, speed) = (12.0, 3.0);
        let (bodies, rows) = rod(mass, 4.0, &[-2.0, 0.0, 2.0], &[speed; 3]);
        let stop = stop(&bodies, &rows, &[3.0, 12.0, 3.0]);
        for (impulse, nearest) in stop.impulses.iter().zip([9.0, 18.0, 9.0]) {
            assert!((impulse - nearest).abs() <= 1e-3 * nearest);
        }
    }

    /// WHAT AN IMMOVABLE BODY JOINS STOPS APART, WHAT A MOVING ONE JOINS STOPS TOGETHER. Two rods on
    /// one still body each stop whole. On one body lighter than either they share its one momentum:
    /// together they take under `½ m v²` of it, where a mutant that stops them apart takes near twice
    /// that.
    #[test]
    fn rods_on_a_moving_body_share_its_stop() {
        let (mass, light, speed) = (12.0, 0.12, 3.0);
        let ([one, still], row) = rod(mass, 4.0, &[0.0], &[speed]);
        let under = Mobility {
            linear: DVec3::splat(1.0 / light),
            angular: DMat3::ZERO,
        };
        let sides = |rod: usize| Row {
            sides: [
                (rod, row[0].sides[0].1),
                (2, Wrench::at(DVec3::NEG_Y, DVec3::ZERO)),
            ],
            ..row[0]
        };
        let rows = [sides(0), sides(1)];
        let kinetic = |mass: f64| 0.5 * mass * speed * speed;
        let apart = stop(&[one, one, still], &rows, &[1.0, 1.0]);
        assert!((apart.energy - 2.0 * kinetic(mass)).abs() <= 1e-3 * kinetic(mass));
        let together = stop(&[one, one, under], &rows, &[0.1, 0.1]);
        assert!(together.energy > 0.9 * kinetic(light) && together.energy < kinetic(light));
    }

    /// A SOLVE COMES TO ITS ANSWER WHERE ITS STEPS TURN ROWS BACK AND FORTH: every point that gives has
    /// stopped, every one that gives nothing parts, and none pulls. A mutant that takes each step
    /// whole goes round between two sets of rows on the first, one whose search reads only the rows a
    /// step lets go on the second, and neither ends. Fixtures: a level rod on three points.
    #[test]
    fn a_solve_whose_rows_turn_back_ends() {
        for (xs, closing, from) in [
            ([1.9, -2.0, 1.8], [-2.0, 5.0, 0.0], [0.0; 3]),
            ([1.4, 1.5, 0.5], [1.0, 1.0, 2.0], [0.0, 3.0, 24.0]),
        ] {
            let (bodies, rows) = rod(12.0, 4.0, &xs, &closing);
            assert_stopped(&bodies, &rows, &stop(&bodies, &rows, &from));
        }
    }

    /// A HEAVY PIECE ON GROUND AND LIGHT LOOSE ONES STOP WHOLE, however unlike their masses: all the
    /// energy they move with goes (DERIVED, every point ends still), and nothing is left closing.
    /// What cracks a falling wall relies on it: a mutant that ends before the last of [`EASED`] leaves
    /// the heavy piece closing on what it presses. Fixture: a falling, turning rod on ground, with
    /// light rods level under it on both their ends, some rising.
    #[test]
    fn a_heavy_piece_on_light_ones_stops_whole() {
        type Light = (f64, f64, f64, f64); // kg, m long, m along the heavy one, m/s up
        let cases: [(f64, f64, &[f64], [f64; 2], &[Light]); 2] = [
            (
                3_000.0,
                4.0,
                &[-0.5, 0.5],
                [5.0, 0.5],
                &[(10.0, 0.3, 0.0, 0.0)],
            ),
            (
                20_000.0,
                8.0,
                &[-3.5, -1.0, 3.0],
                [4.0, 0.3],
                &[
                    (0.5, 0.1, -2.0, 1.0),
                    (2.0, 0.2, 3.5, 0.5),
                    (8.0, 0.3, 0.5, 0.0),
                    (300.0, 0.8, 1.5, 0.0),
                ],
            ),
        ];
        for (mass, length, ground, [fall, turn], lights) in cases {
            let closing: Vec<f64> = ground.iter().map(|x| fall - turn * x).collect();
            let (heavy, mut rows) = rod(mass, length, ground, &closing);
            let mut bodies = heavy.to_vec();
            let mut moving = 0.5 * mass * fall * fall + mass * length * length / 24.0 * turn * turn;
            for &(kg, long, at, up) in lights {
                let (light, _) = rod(kg, long, &[], &[]);
                for x in [-long / 2.0, long / 2.0] {
                    let push = Wrench::at(DVec3::NEG_Y, DVec3::X * x);
                    let on = Wrench::at(DVec3::Y, DVec3::X * (at + x));
                    rows.push(Row {
                        sides: [(0, on), (bodies.len(), push)],
                        closing: fall - turn * (at + x) + up,
                    });
                }
                bodies.push(light[0]);
                moving += 0.5 * kg * up * up;
            }
            let stop = stop(&bodies, &rows, &vec![0.0; rows.len()]);
            assert_stopped(&bodies, &rows, &stop);
            assert!((stop.energy - moving).abs() <= 1e-3 * moving, "{stop:?}");
        }
    }

    /// A DEAD-LEVEL PANEL STOPS WHOLE HOWEVER MANY POINTS IT LANDS ON: three thousand, three times that
    /// and ten times that, at one speed, on a slope. A falling wall's landing relies on it: a mutant
    /// that reads each row's shortfall off the motion at every step never ends on the second, one that
    /// lets rounding take a pivot under the stiffness never on the third. Fixture: a brick panel, 5.3 m
    /// by 1.5 m by 0.12 m.
    #[test]
    fn a_dead_level_panel_stops_on_any_number_of_points() {
        let turned = DMat3::from_rotation_x(1.0) * DMat3::from_rotation_z(0.4);
        let (sides, mass) = (DVec3::new(5.3, 0.12, 1.5), 1_717.0);
        let squares = sides * sides;
        let inertia = (DVec3::splat(squares.element_sum()) - squares) * mass / 12.0;
        let panel = Mobility {
            linear: DVec3::splat(1.0 / mass),
            angular: turned * DMat3::from_diagonal(inertia.recip()) * turned.transpose(),
        };
        let ground = Mobility {
            linear: DVec3::ZERO,
            angular: DMat3::ZERO,
        };
        let up = turned * DVec3::Y;
        for count in [3_181, 9_543, 31_810] {
            for speed in [1.5, 3.0, 4.5, 6.0] {
                let rows: Vec<Row> = (0..count)
                    .map(|i| {
                        let at = DVec3::new(spread(i, 0.618), -0.5, spread(i, 0.414)) * sides;
                        Row {
                            sides: [(0, Wrench::at(up, turned * at)), (1, Wrench::default())],
                            closing: speed,
                        }
                    })
                    .collect();
                let bodies = [panel, ground];
                assert_stopped(&bodies, &rows, &stop(&bodies, &rows, &vec![0.0; count]));
            }
        }
    }

    /// A CLOSING SPEED THAT IS NO NUMBER IS A BUG, NEVER A STOP: a mutant that reads it as a point at
    /// rest hands the landing no blow at all, and the piece never cracks.
    #[test]
    #[should_panic(expected = "speeds that are numbers")]
    fn a_closing_speed_that_is_no_number_is_refused() {
        let (bodies, rows) = rod(12.0, 4.0, &[-2.0, 2.0], &[3.0, f64::NAN]);
        stop(&bodies, &rows, &[1.0; 2]);
    }

    /// BODIES THAT MEET THROUGH ONE ANOTHER STOP TOGETHER: three slabs on a heavy body, a light one
    /// and a still one, the light one on a fourth slab too. A landing on moving bodies relies on it: a
    /// mutant that drops what a body taken out of the solve leaves between two others never ends.
    /// Fixture: masses 5,000 to 1 apart, a tensor off its axes, twelve points a pair, at the
    /// speeds a falling, turning lot has.
    #[test]
    fn bodies_that_meet_through_others_stop_together() {
        let turned = DMat3::from_rotation_x(0.4) * DMat3::from_rotation_z(0.7);
        let body = |kg: f64| Mobility {
            linear: DVec3::splat(kg.recip()),
            angular: turned
                * DMat3::from_diagonal(DVec3::new(12.0, 5.0, 8.0) / kg)
                * turned.transpose(),
        };
        let still = Mobility {
            linear: DVec3::ZERO,
            angular: DMat3::ZERO,
        };
        let bodies = [11.0, 14.0, 9.0, 13.0, 55_000.0, 20.0].map(body);
        let bodies = [&bodies[..], &[still]].concat();
        let pairs = (0..3).flat_map(|slab| (4..7).map(move |other| (slab, other)));
        let rows: Vec<Row> = (pairs.chain([(3, 5)]))
            .flat_map(|pair| [pair; 12])
            .enumerate()
            .map(|(i, (slab, other))| {
                let at = DVec3::new(spread(i, 0.618), 0.0, spread(i, 0.414));
                let up = DVec3::new(0.1 * spread(i, 0.732), 1.0, 0.1 * spread(i, 0.236));
                let up = up.normalize();
                let fall = DVec3::NEG_Y * 2.0 + DVec3::new(0.6, 0.0, 0.9).cross(at);
                Row {
                    sides: [
                        (slab, Wrench::at(up, at)),
                        (other, Wrench::at(-up, at - DVec3::X * slab as f64)),
                    ],
                    closing: -up.dot(fall),
                }
            })
            .collect();
        let from: Vec<f64> = (0..rows.len()).map(|i| 1.0 + spread(i, 0.302)).collect();
        assert_stopped(&bodies, &rows, &stop(&bodies, &rows, &from));
    }

    /// A STOP NEVER TAKES LESS THAN NOTHING: a slab the solver pushed far harder than its light
    /// body needed keeps no more of that push than takes the most. The landing's energy relies on it:
    /// a mutant that keeps the whole push has an energy below zero where nothing closes any more.
    /// Fixture: a rod on a body of a hundredth of its mass, on the ground, handed forty times its
    /// momentum, closing and at rest.
    #[test]
    fn a_pinched_light_body_takes_no_less_than_nothing() {
        let (mass, speed) = (12.0, 3.0);
        let ([one, still], row) = rod(mass, 4.0, &[0.0], &[speed]);
        let light = Mobility {
            linear: DVec3::splat(100.0 / mass),
            angular: DMat3::ZERO,
        };
        let on = |body: usize| Row {
            sides: [
                (0, row[0].sides[0].1),
                (body, Wrench::at(DVec3::NEG_Y, DVec3::ZERO)),
            ],
            ..row[0]
        };
        let pinch = Row {
            sides: [
                (2, Wrench::at(DVec3::Y, DVec3::ZERO)),
                (1, Wrench::default()),
            ],
            closing: 0.0,
        };
        let bodies = [one, still, light];
        let rows = [on(2), pinch];
        let from = [40.0 * mass * speed, 0.0];
        let still = rows.map(|row| Row {
            closing: 0.0,
            ..row
        });
        for rows in [&rows[..], &rows[..1], &still[..]] {
            let stop = stop(&bodies, rows, &from[..rows.len()]);
            assert!(stop.energy >= 0.0, "{stop:?}");
        }
    }

    /// TWO IMMOVABLE BODIES CLOSING ON ONE PIECE HAVE NO STOP: the solve keeps the finite impulses
    /// it was handed. A mutant that divides by the yield of a direction no body yields in gives
    /// infinite ones.
    #[test]
    fn a_squeeze_no_body_yields_to_stays_finite() {
        let (bodies, mut rows) = rod(12.0, 4.0, &[0.0, 0.0], &[1.0; 2]);
        rows[1].sides[0].1 = Wrench::at(DVec3::NEG_Y, DVec3::ZERO);
        let stop = stop(&bodies, &rows, &[5.0, 5.0]);
        assert!((stop.impulses.iter()).all(|impulse| (impulse - 5.0).abs() <= 1e-3));
    }
}
