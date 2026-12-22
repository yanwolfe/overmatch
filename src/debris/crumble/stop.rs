//! The plastic stop of a landing's contact points all at once, in the game's environment destruction
//! model (game state only): how much each gives for every closing speed to end.
//!
//! The impulses `J ≥ 0` (N·s) are those that take the most energy, `E = v·J − ½ J·W J`, `W` what
//! the bodies yield at the points together: at that most each point either stops (`W J = v`) or
//! gives nothing and parts (DERIVED, a frictionless rigid stop of a body its contacts only push).

use std::collections::BTreeMap;

use bevy::math::{DMat3, DVec3};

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

/// Per row its impulse, N·s, and the energy it takes, J; the energy they take together, never below
/// zero; and the scalar operations it cost, a DERIVED count.
#[derive(Clone, Debug, Default)]
pub(super) struct Stop {
    pub(super) impulses: Vec<f64>,
    pub(super) shares: Vec<f64>,
    pub(super) energy: f64,
    pub(super) work: u64,
}

/// Resolution: a point closing at less than this share of the landing's fastest has stopped. The
/// speeds are the solver's `f32`s, about 1e-6 m/s at a landing's few m/s, against a fastest of at
/// least a rest speed near 0.1 m/s: ten times that noise.
const STOPPED: f64 = 1e-4;

/// Resolution: a direction yielding less than this share of the freest point is one no body yields
/// in (two immovable bodies closing on one another). Between `f64`'s rounding, 1e-16, and the
/// slightest real one, two points 1 cm apart on a 16 m piece, 4e-7 (DERIVED, `d² / L²`).
const YIELDS: f64 = 1e-9;

/// Resolution: rounds of parting and returning, per point, after which the stop keeps the best it
/// has (each round takes more energy than the last): a stop needs about one a point that parts.
const ROUNDS: usize = 3;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn along(a: Wrench, b: Wrench) -> f64 {
    a.linear.dot(b.linear) + a.angular.dot(b.angular)
}

fn moves(body: &Mobility) -> bool {
    body.linear != DVec3::ZERO || body.angular != DMat3::ZERO
}

/// How `body` moves for the wrench `moved` about its centre.
fn yields(body: &Mobility, moved: Wrench) -> Wrench {
    Wrench {
        linear: moved.linear * body.linear,
        angular: body.angular * moved.angular,
    }
}

/// The most any one of `rows` yields to a unit impulse of its own, 1/kg.
fn freest(bodies: &[Mobility], rows: &[Row]) -> f64 {
    (rows.iter())
        .map(|row| {
            (row.sides.iter())
                .map(|&(body, wrench)| along(wrench, yields(&bodies[body], wrench)))
                .sum()
        })
        .fold(0.0, f64::max)
}

/// `W J` per row: how much slower each point closes for `impulses`.
fn slowed(bodies: &[Mobility], rows: &[Row], impulses: &[f64]) -> Vec<f64> {
    let mut moved = vec![Wrench::default(); bodies.len()];
    for (row, &impulse) in rows.iter().zip(impulses) {
        for (body, wrench) in row.sides {
            moved[body].add(wrench, impulse);
        }
    }
    for (wrench, body) in moved.iter_mut().zip(bodies) {
        *wrench = yields(body, *wrench);
    }
    (rows.iter())
        .map(|row| {
            (row.sides.iter())
                .map(|&(body, wrench)| along(wrench, moved[body]))
                .sum()
        })
        .collect()
}

/// The impulses nearest `from` that stop every `pressing` row, whatever their sign: conjugate
/// gradients, which never leave `from` along a direction `W` does not read, so points that share
/// one stop in many ways keep the sharing they came with. `stopped` is the speed that counts as
/// none, m/s, and `freest` the rows' own. With the operations it took.
fn balance(
    (bodies, rows): (&[Mobility], &[Row]),
    pressing: &[bool],
    from: &[f64],
    (stopped, freest): (f64, f64),
) -> (Vec<f64>, u64) {
    let held = |mut x: Vec<f64>| {
        for (x, &pressing) in x.iter_mut().zip(pressing) {
            if !pressing {
                *x = 0.0;
            }
        }
        x
    };
    let mut impulses = from.to_vec();
    let mut left = held(
        (rows.iter().zip(slowed(bodies, rows, from)))
            .map(|(row, slowed)| row.closing - slowed)
            .collect(),
    );
    let round = reading_ops(bodies.len(), rows.len()) + 10 * rows.len() as u64;
    let mut work = round;
    let mut along = left.clone();
    let mut size = dot(&left, &left);
    // In exact arithmetic one step a freedom ends it; as many again take up the rounding.
    for _ in 0..2 * rows.len().min(6 * bodies.len()) {
        if left.iter().all(|left| left.abs() <= stopped) {
            break;
        }
        work += round;
        let slowed = held(slowed(bodies, rows, &along));
        let yielding = dot(&along, &slowed);
        if yielding <= YIELDS * freest * dot(&along, &along) {
            break; // No body yields to what is left.
        }
        let step = size / yielding;
        for i in 0..rows.len() {
            impulses[i] += step * along[i];
            left[i] -= step * slowed[i];
        }
        let next = dot(&left, &left);
        for (along, left) in along.iter_mut().zip(&left) {
            *along = left + *along * (next / size);
        }
        size = next;
    }
    (impulses, work)
}

/// The operations of one [`slowed`]: 24 a side of each row out and back, 21 a body.
fn reading_ops(bodies: usize, rows: usize) -> u64 {
    (48 * rows + 21 * bodies) as u64
}

/// [`balance`] where `body` alone moves, `pushes` the wrench of each row's unit impulse on it: the
/// same steps, each direction kept as its part of the first misfit and a motion of the body, so a
/// step costs the body's six freedoms and not the rows.
fn balance_one(
    body: &Mobility,
    (pushes, closing): (&[Wrench], &[f64]),
    pressing: &[bool],
    from: &[f64],
    (stopped, freest): (f64, f64),
) -> (Vec<f64>, u64) {
    let held = || {
        (0..pushes.len())
            .filter(move |&i| pressing[i])
            .map(move |i| (i, pushes[i]))
    };
    let mut moved = Wrench::default();
    for (&push, &impulse) in pushes.iter().zip(from) {
        moved.add(push, impulse);
    }
    let slowing = yields(body, moved);
    let mut misfit = vec![0.0; pushes.len()];
    // Of the pressing rows: their pushes' squares, by block; the misfit's wrench and square.
    let (mut lines, mut mixed, mut turns) = (DMat3::ZERO, DMat3::ZERO, DMat3::ZERO);
    let (mut pull, mut first) = (Wrench::default(), 0.0);
    let outer = |a: DVec3, b: DVec3| DMat3::from_cols(a * b.x, a * b.y, a * b.z);
    for (i, push) in held() {
        misfit[i] = closing[i] - along(push, slowing);
        pull.add(push, misfit[i]);
        first += misfit[i] * misfit[i];
        lines += outer(push.linear, push.linear);
        mixed += outer(push.linear, push.angular);
        turns += outer(push.angular, push.angular);
    }
    let gathered = |motion: Wrench| Wrench {
        linear: lines * motion.linear + mixed * motion.angular,
        angular: mixed.transpose() * motion.linear + turns * motion.angular,
    };
    let plus = |mut a: Wrench, b: Wrench, scale: f64| {
        a.add(b, scale);
        a
    };
    // The rows' misfit is `misfit − push·slowed`, the direction `share misfit + push·turn`, and the
    // impulses so far `from + given misfit + push·given_turn`.
    let (mut slowed, mut share, mut turn) = (Wrench::default(), 1.0, Wrench::default());
    let (mut given, mut given_turn) = (0.0, Wrench::default());
    let mut size = first;
    let count = held().count() as f64;
    let mut work = 97 * pushes.len() as u64;
    for _ in 0..2 * pushes.len().min(6) {
        // The largest misfit is within the root of their square sum.
        if size <= count * stopped * stopped
            && held().all(|(i, push)| (misfit[i] - along(push, slowed)).abs() <= stopped)
        {
            break;
        }
        work += 200;
        let turned = gathered(turn);
        let wrench = plus(turned, pull, share);
        let yielded = yields(body, wrench);
        let yielding = along(wrench, yielded);
        let square = share * share * first + 2.0 * share * along(pull, turn) + along(turn, turned);
        if yielding <= YIELDS * freest * square {
            break; // No motion of the body yields to what is left.
        }
        let step = size / yielding;
        given += step * share;
        given_turn.add(turn, step);
        slowed.add(yielded, step);
        // Rounding may take a stop's last square below zero.
        let next = (first - 2.0 * along(pull, slowed) + along(slowed, gathered(slowed))).max(0.0);
        let keep = next / size;
        share = 1.0 + keep * share;
        turn = plus(Wrench::default(), turn, keep);
        turn.add(slowed, -1.0);
        size = next;
    }
    let mut impulses = from.to_vec();
    for (i, push) in held() {
        impulses[i] += given * misfit[i] + along(push, given_turn);
    }
    (impulses, work)
}

/// The stop of `rows` between `bodies`, sharing the blow as nearly as it can to `from`, impulses
/// that press (`≥ 0`). Rows no moving body joins stop apart ([`joined`]): what an immovable body
/// takes from one reaches no other. No stop takes less energy than `from` does, nor less than none
/// (`E ≥ 0`), even where immovable bodies closing on one another leave none: each part starts from
/// the share of `from` that takes the most.
pub(super) fn stop(bodies: &[Mobility], rows: &[Row], from: &[f64]) -> Stop {
    let mut whole = Stop {
        impulses: vec![0.0; rows.len()],
        shares: vec![0.0; rows.len()],
        ..Stop::default()
    };
    let stopped = STOPPED * rows.iter().map(|row| row.closing).fold(0.0, f64::max);
    for part in joined(bodies, rows) {
        let mut met: Vec<usize> = (part.iter())
            .flat_map(|&r| rows[r].sides.map(|(body, _)| body))
            .collect();
        met.sort_unstable();
        met.dedup();
        let own: Vec<Mobility> = met.iter().map(|&body| bodies[body]).collect();
        let own_rows: Vec<Row> = (part.iter())
            .map(|&r| Row {
                sides: rows[r].sides.map(|(body, wrench)| {
                    let at = met.binary_search(&body).expect("its rows' bodies were met");
                    (at, wrench)
                }),
                ..rows[r]
            })
            .collect();
        let own_from: Vec<f64> = part.iter().map(|&r| from[r]).collect();
        let stop = settle(&own, &own_rows, &own_from, stopped);
        for (i, &r) in part.iter().enumerate() {
            whole.impulses[r] = stop.impulses[i];
            whole.shares[r] = stop.shares[i];
        }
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

/// [`stop`] of rows moving bodies join: each round goes toward the balance of the rows still
/// pressing ([`balance`]) until one would pull, which parts; once they balance, the parted row
/// closing fastest presses again (Lawson and Hanson's active set, *Solving Least
/// Squares Problems*, 1974, ch. 23). Each round takes at least the energy the last did, and the
/// first starts at or above none: along `from`, `s v·f − ½ s² f·W f` peaks at
/// `s = v·f / f·W f` (DERIVED), and `from` is cut to that where it is past it.
fn settle(bodies: &[Mobility], rows: &[Row], from: &[f64], stopped: f64) -> Stop {
    let closing: Vec<f64> = rows.iter().map(|row| row.closing).collect();
    let reading = reading_ops(bodies.len(), rows.len());
    let taking = dot(from, &slowed(bodies, rows, from));
    let start = if taking > 0.0 {
        (dot(&closing, from) / taking).clamp(0.0, 1.0)
    } else {
        1.0 // No body yields to it.
    };
    let mut impulses: Vec<f64> = from.iter().map(|impulse| impulse * start).collect();
    let mut pressing = vec![true; rows.len()];
    let bounds = (stopped, freest(bodies, rows));
    let mut movers = (0..bodies.len()).filter(|&b| moves(&bodies[b]));
    let alone = match (movers.next(), movers.next()) {
        (Some(body), None) => {
            let pushes: Vec<Wrench> = (rows.iter())
                .map(|row| {
                    let [(a, on_a), (_, on_b)] = row.sides;
                    if a == body { on_a } else { on_b }
                })
                .collect();
            Some((body, pushes))
        }
        _ => None,
    };
    let mut work = 2 * reading;
    for _ in 0..ROUNDS * rows.len() {
        let (balanced, ops) = match &alone {
            Some((body, pushes)) => balance_one(
                &bodies[*body],
                (pushes, &closing),
                &pressing,
                &impulses,
                bounds,
            ),
            None => balance((bodies, rows), &pressing, &impulses, bounds),
        };
        work += ops;
        // Per pulling row: how far along the way it gives nothing.
        let ends: Vec<f64> = (impulses.iter().zip(&balanced))
            .map(|(&now, &then)| {
                if then < 0.0 {
                    now / (now - then)
                } else {
                    f64::INFINITY
                }
            })
            .collect();
        let reach = ends.iter().copied().fold(1.0, f64::min);
        for i in 0..rows.len() {
            if ends[i] <= reach {
                impulses[i] = 0.0;
                pressing[i] = false;
            } else {
                impulses[i] += reach * (balanced[i] - impulses[i]);
            }
        }
        if reach < 1.0 {
            continue; // A row parted: the rest balance without it.
        }
        work += reading;
        let slowed = slowed(bodies, rows, &impulses);
        let closing = |i: &usize| closing[*i] - slowed[*i];
        let Some(back) = (0..rows.len())
            .filter(|i| !pressing[*i] && closing(i) > stopped)
            .max_by(|a, b| closing(a).total_cmp(&closing(b)))
        else {
            break; // Every row has stopped or parts.
        };
        pressing[back] = true;
    }
    let slowed = slowed(bodies, rows, &impulses);
    let shares: Vec<f64> = (0..rows.len())
        .map(|i| impulses[i] * (closing[i] - 0.5 * slowed[i]))
        .collect();
    Stop {
        energy: shares.iter().sum(),
        impulses,
        shares,
        work,
    }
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
        assert!((stop.impulses[0] - alone).abs() <= 1e-3 * alone);
    }

    /// POINTS THAT CAN SHARE A STOP IN MANY WAYS KEEP THE SOLVER'S SHARING: three points under a
    /// level rod, handed the momentum unevenly but in balance, give back what they were handed.
    /// The knocks' places rely on it: a mutant that starts from nothing shares evenly.
    #[test]
    fn a_stop_keeps_the_sharing_it_was_handed() {
        let (mass, speed) = (12.0, 3.0);
        let (bodies, rows) = rod(mass, 4.0, &[-2.0, 0.0, 2.0], &[speed; 3]);
        let handed = [6.0, 24.0, 6.0];
        let stop = stop(&bodies, &rows, &handed);
        for (impulse, handed) in stop.impulses.iter().zip(handed) {
            assert!((impulse - handed).abs() <= 1e-3 * handed);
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

    /// A POINT THAT PARTED PRESSES AGAIN ONCE THE OTHERS NO LONGER HOLD IT CLEAR: at the end every
    /// point that gives has stopped, every one that gives nothing parts, and none pulls. A mutant
    /// that never returns a parted row leaves one closing. Fixture: a level rod on four points, two
    /// a side of its middle, handed an uneven sharing.
    #[test]
    fn a_parted_point_presses_again() {
        let (mass, xs) = (12.0, [-1.0, -2.0, 0.5, 1.5]);
        let mut returned = false;
        // Fixture: closing speeds of a turning rod, from still to turning past its fall.
        for turn in [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0] {
            let speeds = xs.map(|x| 3.0 + turn * x);
            let (bodies, rows) = rod(mass, 4.0, &xs, &speeds);
            for heavy in 0..4 {
                let from: [f64; 4] = std::array::from_fn(|i| if i == heavy { 60.0 } else { 1.0 });
                let stop = stop(&bodies, &rows, &from);
                let slowed = slowed(&bodies, &rows, &stop.impulses);
                for i in 0..4 {
                    let left = speeds[i] - slowed[i];
                    assert!(stop.impulses[i] >= 0.0 && left <= 2e-3, "row {i}: {stop:?}");
                    assert!(stop.impulses[i] == 0.0 || left.abs() <= 2e-3);
                }
                // A row the first balance parts and the stop needs.
                let bounds = (1e-3, freest(&bodies, &rows));
                let (first, _) = balance((&bodies, &rows), &[true; 4], &from, bounds);
                returned |= (0..4).any(|i| first[i] < 0.0 && stop.impulses[i] > 0.0);
            }
        }
        assert!(returned, "fixture: some row parts and presses again");
    }

    /// ONE MOVING BODY'S STOP IS SOLVED IN ITS OWN FREEDOMS TO THE SAME BALANCE as row by row:
    /// a landing's cost relies on the short way, its sharing on the long one's. A mutant that
    /// drops the misfit's own part of a direction shares otherwise. Fixture: a rod on five points
    /// handed an uneven sharing, one of them parted.
    #[test]
    fn one_body_balances_alike_either_way() {
        let xs = [-2.0, -1.0, 0.25, 1.0, 1.75];
        let speeds = xs.map(|x| 3.0 + 0.5 * x);
        let (bodies, rows) = rod(12.0, 4.0, &xs, &speeds);
        let pressing = [true, true, false, true, true];
        let from = [9.0, 1.0, 0.0, 2.0, 5.0];
        let bounds = (1e-9, freest(&bodies, &rows));
        let (long, _) = balance((&bodies, &rows), &pressing, &from, bounds);
        let pushes: Vec<Wrench> = rows.iter().map(|row| row.sides[0].1).collect();
        let (short, _) = balance_one(&bodies[0], (&pushes, &speeds), &pressing, &from, bounds);
        for (long, short) in long.iter().zip(&short) {
            assert!(
                (long - short).abs() <= 1e-6 * 36.0,
                "{long} against {short} N s"
            );
        }
    }

    /// A STOP NEVER TAKES LESS THAN NOTHING: a slab the solver pushed far harder than its light
    /// body needed, pinched against the ground, starts from the part of that push that takes the
    /// most. The landing's energy relies on it: a mutant that starts from the whole push keeps an
    /// energy below zero where the pinch leaves no stop. Fixture: a rod on the ground and on a
    /// body of a hundredth of its mass, pressed from both sides.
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
        let pushed = dot(&from, &slowed(&bodies, &rows, &from));
        assert!(
            from[0] * speed - 0.5 * pushed < 0.0,
            "fixture: past its stop"
        );
        for rounds in [&rows[..], &rows[..1]] {
            let stop = stop(&bodies, rounds, &from[..rounds.len()]);
            assert!(stop.energy >= 0.0, "{stop:?}");
        }
        let taken = settle(&bodies, &rows, &from, f64::INFINITY);
        assert!(taken.energy >= 0.0, "stopped at its start: {taken:?}");
    }

    /// TWO IMMOVABLE BODIES CLOSING ON ONE PIECE HAVE NO STOP: the solve keeps the finite impulses
    /// it was handed. A mutant that divides by the yield of a direction no body yields in gives
    /// infinite ones.
    #[test]
    fn a_squeeze_no_body_yields_to_stays_finite() {
        let (bodies, mut rows) = rod(12.0, 4.0, &[0.0, 0.0], &[1.0; 2]);
        rows[1].sides[0].1 = Wrench::at(DVec3::NEG_Y, DVec3::ZERO);
        let stop = stop(&bodies, &rows, &[5.0, 5.0]);
        assert_eq!(stop.impulses, vec![5.0, 5.0]);
    }
}
