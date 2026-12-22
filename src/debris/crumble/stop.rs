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

/// Per row its impulse, N·s, and the energy they take, J.
#[derive(Clone, Debug)]
pub(super) struct Stop {
    pub(super) impulses: Vec<f64>,
    pub(super) energy: f64,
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

/// `W J` per row: how much slower each point closes for `impulses`.
fn slowed(bodies: &[Mobility], rows: &[Row], impulses: &[f64]) -> Vec<f64> {
    let mut moved = vec![Wrench::default(); bodies.len()];
    for (row, &impulse) in rows.iter().zip(impulses) {
        for (body, wrench) in row.sides {
            moved[body].add(wrench, impulse);
        }
    }
    for (wrench, body) in moved.iter_mut().zip(bodies) {
        wrench.linear *= body.linear;
        wrench.angular = body.angular * wrench.angular;
    }
    (rows.iter())
        .map(|row| {
            (row.sides.iter())
                .map(|(body, wrench)| {
                    wrench.linear.dot(moved[*body].linear)
                        + wrench.angular.dot(moved[*body].angular)
                })
                .sum()
        })
        .collect()
}

/// The impulses nearest `from` that stop every `pressing` row, whatever their sign: conjugate
/// gradients, which never leave `from` along a direction `W` does not read, so points that share
/// one stop in many ways keep the sharing they came with. `stopped` is the speed that counts as
/// none, m/s.
fn balance(
    (bodies, rows): (&[Mobility], &[Row]),
    pressing: &[bool],
    from: &[f64],
    stopped: f64,
) -> Vec<f64> {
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
    let freest = (rows.iter())
        .map(|row| slowed(bodies, std::slice::from_ref(row), &[1.0])[0])
        .fold(0.0, f64::max);
    let mut along = left.clone();
    let mut size = dot(&left, &left);
    // In exact arithmetic one step a freedom ends it; as many again take up the rounding.
    for _ in 0..2 * rows.len().min(6 * bodies.len()) {
        if left.iter().all(|left| left.abs() <= stopped) {
            break;
        }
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
    impulses
}

/// The stop of `rows` between `bodies`, sharing the blow as nearly as it can to `from`, impulses
/// that press (`≥ 0`). Rows no moving body joins stop apart ([`joined`]): what an immovable body
/// takes from one reaches no other. No stop takes less energy than `from` does, even where
/// immovable bodies closing on one another leave none.
pub(super) fn stop(bodies: &[Mobility], rows: &[Row], from: &[f64]) -> Stop {
    let mut whole = Stop {
        impulses: vec![0.0; rows.len()],
        energy: 0.0,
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
        for (&r, impulse) in part.iter().zip(stop.impulses) {
            whole.impulses[r] = impulse;
        }
        whole.energy += stop.energy;
    }
    whole
}

/// `rows` by index, in parts that share no body able to move.
fn joined(bodies: &[Mobility], rows: &[Row]) -> Vec<Vec<usize>> {
    let moves = |b: usize| bodies[b].linear != DVec3::ZERO || bodies[b].angular != DMat3::ZERO;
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
/// Squares Problems*, 1974, ch. 23). Each round takes at least the energy the last did.
fn settle(bodies: &[Mobility], rows: &[Row], from: &[f64], stopped: f64) -> Stop {
    let mut impulses = from.to_vec();
    let mut pressing = vec![true; rows.len()];
    for _ in 0..ROUNDS * rows.len() {
        let balanced = balance((bodies, rows), &pressing, &impulses, stopped);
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
        let slowed = slowed(bodies, rows, &impulses);
        let closing = |i: &usize| rows[*i].closing - slowed[*i];
        let Some(back) = (0..rows.len())
            .filter(|i| !pressing[*i] && closing(i) > stopped)
            .max_by(|a, b| closing(a).total_cmp(&closing(b)))
        else {
            break; // Every row has stopped or parts.
        };
        pressing[back] = true;
    }
    let closing: Vec<f64> = rows.iter().map(|row| row.closing).collect();
    let energy = dot(&closing, &impulses) - 0.5 * dot(&impulses, &slowed(bodies, rows, &impulses));
    Stop { impulses, energy }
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
