//! How matter comes loose from a broken piece, in the game's environment destruction (game state only,
//! view only). The page it was judged on and what lost to it:
//! `.agents/scratch/crushed-rubble-into-the-game-2027-01-01.md`.
//!
//! - **What squeezes drives out what is free at its sides, and what lies under it stays.** A press of half
//!   width `b` that closes at `v` over a gap `h` drives matter past its edge at `v b / h` in the mean (what
//!   goes in must come out), and under it by the share of the way to that edge.
//! - **Each bit has a share of its own.** Grains that are squeezed bear forces that few have much of and
//!   most have little, falling off as an exponential (Mueth and others, 1998); and the same force
//!   throws a light one faster.
//! - **It is pushed on one side, somewhere**, and so it spins as its inertia has it.

use bevy::prelude::*;

use super::flight::{SPIN_RAD_S, unspin};
use super::forms::Cut;
use super::matter::{self, Matter};
use crate::track::derive::G;
use crate::vfx::ViewRng;

/// Resolution: matter is never squeezed through less than this, m: about two courses, where the bricks
/// themselves jam.
const GAP_M: f32 = 0.1;

/// Something that came down on it along a line: a run of track, or another piece on its edge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bar {
    pub(super) middle: Vec3,
    /// A unit vector of the plan.
    pub(super) along: Vec2,
    /// Its half width, and its half length, m.
    pub(super) half: Vec2,
}

/// What drives the matter of a broken piece out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Push {
    /// `None`: what it fell on, out from its middle.
    bar: Option<Bar>,
    /// The middle of the piece, how high its foot lies and its top over that, and how wide it is from its
    /// middle, m.
    middle: Vec2,
    foot: f32,
    height: f32,
    across: f32,
    /// How fast a whole unit leaves it at its edge in the mean, m/s, and how large that is.
    mean_m_s: f32,
    unit_m3: f32,
    /// How high up from its foot it breaks where it lies, m.
    snaps_m: f32,
}

/// A piece as it breaks: its middle, its foot and its top, its matter, and one unit of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Breaks {
    pub(super) middle: Vec3,
    pub(super) foot: f32,
    pub(super) top: f32,
    pub(super) m3: f32,
    pub(super) unit_m3: f32,
}

impl Breaks {
    /// How high it stands, and how wide it is from its middle, m.
    fn sides(&self) -> (f32, f32) {
        let height = (self.top - self.foot).max(GAP_M);
        (height, (self.m3 / height / std::f32::consts::PI).sqrt())
    }
}

impl Push {
    /// By `bar`, which falls `drop` m through what `breaks` and leaves `gap` m of it.
    pub(super) fn under(breaks: Breaks, bar: Bar, drop: f32, gap: f32) -> Self {
        // The mean speed of a fall from rest.
        let closes = (G * drop.max(0.0) / 2.0).sqrt();
        Self::by(breaks, bar, closes, gap)
    }

    /// By `bar`, which closes at `closes` m/s on a gap of `gap` m.
    pub(super) fn by(breaks: Breaks, mut bar: Bar, closes: f32, gap: f32) -> Self {
        // No wider than the matter under it.
        bar.half.x = bar.half.x.min(breaks.sides().1);
        Self {
            bar: Some(bar),
            mean_m_s: closes * bar.half.x / gap.max(GAP_M),
            snaps_m: 0.0,
            ..Self::landing(breaks, 0.0)
        }
    }

    /// By what it lands on at `landed` m/s: it stops over its own height, half as fast in the mean.
    pub(super) fn landing(breaks: Breaks, landed: f32) -> Self {
        let (height, across) = breaks.sides();
        Self {
            bar: None,
            middle: breaks.middle.xz(),
            foot: breaks.foot,
            height,
            across,
            mean_m_s: landed / 2.0 * across / height,
            unit_m3: breaks.unit_m3,
            // What falls slower than this is set down.
            snaps_m: if landed > 1.0 {
                matter::look().snaps_m
            } else {
                0.0
            },
        }
    }

    /// Whether what lies at `at` is broken where it lies: under the bar, or at the foot of what fell.
    pub(super) fn breaks(&self, at: Vec3) -> bool {
        match self.bar {
            Some(_) => self.spares(at).is_none(),
            None => at.y - self.foot < self.snaps_m,
        }
    }

    /// How far `at` is from what presses, m; `None` under the bar.
    pub(super) fn spares(&self, at: Vec3) -> Option<f32> {
        let Some(bar) = self.bar else {
            return Some(at.y - self.foot);
        };
        let off = at.xz() - bar.middle.xz();
        let past = Vec2::new(off.perp_dot(bar.along).abs(), off.dot(bar.along).abs()) - bar.half;
        let past = past.max_element();
        (past > 0.0).then_some(past)
    }

    /// The velocity it gives what is `m3` large at `at`, m/s.
    pub(super) fn drives(&self, at: Vec3, m3: f32, rng: &mut ViewRng) -> Vec3 {
        let high = ((at.y - self.foot) / self.height).clamp(0.0, 1.0);
        let (off, full) = self
            .bar
            .map_or((at.xz() - self.middle, self.across), |bar| {
                let off = at.xz() - bar.middle.xz();
                (off.reject_from_normalized(bar.along), bar.half.x)
            });
        // Under the press a bit goes as far as it lies out, and in a landing the top is stopped last.
        let free =
            (off.length() / full).min(1.0) * if self.bar.is_some() { 1.0 } else { 1.0 - high };
        let any = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let out = off.normalize_or(any);
        let look = matter::look();
        let way = Vec3::new(out.x, look.lifts * high * high, out.y) + look.strays * ball(rng);
        way.normalize_or_zero() * self.mean_m_s * share(free, m3 / self.unit_m3, rng)
    }
}

/// How many times the mean speed a bit leaves with: `free` of it in the mean for a whole unit, and more
/// for one that is `of_unit` of that.
pub(super) fn share(free: f32, of_unit: f32, rng: &mut ViewRng) -> f32 {
    let drawn = -(1.0 - rng.next_f32()).ln();
    (free * drawn * of_unit.cbrt().recip()).min(matter::look().flung_most)
}

/// A point of the ball of radius 1, each part of it as likely.
pub(super) fn ball(rng: &mut ViewRng) -> Vec3 {
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let up = rng.range(-1.0, 1.0);
    let out = Vec2::from_angle(turn) * (1.0 - up * up).sqrt();
    Vec3::new(out.x, up, out.y) * rng.next_f32().cbrt()
}

/// The turning, rad/s, that a push to `by` leaves in a box of half sides `half`, turned by `turn`: it
/// takes the push somewhere on the side that comes from.
pub(super) fn spun((half, turn): (Vec3, Quat), by: Vec3, rng: &mut ViewRng) -> Vec3 {
    let own = turn.inverse() * by;
    let side = (own.abs() / half).max_position();
    let mut from = half * Vec3::from_array(std::array::from_fn(|_| rng.range(-1.0, 1.0)));
    from[side] = -own[side].signum() * half[side];
    spin_of((half, turn), turn * from, by)
}

/// The turning, rad/s, that a push to `by` at `from` its middle leaves in that box.
pub(super) fn spin_of((half, turn): (Vec3, Quat), from: Vec3, by: Vec3) -> Vec3 {
    let own = turn.inverse() * from.cross(by);
    (turn * (unspin(half) * own)).clamp_length_max(SPIN_RAD_S)
}

/// A bit that comes loose, not yet moving.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bit {
    pub(super) cut: Cut,
    pub(super) half: Vec3,
    pub(super) at: Vec3,
    pub(super) turn: Quat,
}

impl Bit {
    /// A `cut` of a unit of `matter` at `at`, turned any way.
    pub(super) fn of(matter: &Matter, cut: Cut, at: Vec3, rng: &mut ViewRng) -> Self {
        let axis = ball(rng).normalize_or(Vec3::Y);
        Self {
            cut,
            half: matter.bit(cut, rng),
            at,
            turn: Quat::from_axis_angle(axis, rng.range(0.0, std::f32::consts::TAU)),
        }
    }

    /// As [`spun`].
    pub(super) fn spun(&self, by: Vec3, rng: &mut ViewRng) -> Vec3 {
        spun((self.half, self.turn), by, rng)
    }

    /// The box about it, m³.
    pub(super) fn m3(&self) -> f32 {
        8.0 * self.half.element_product()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT_M3: f32 = 0.002;

    /// Fixture: a block half a metre high and some 0.6 m across, and its bricks.
    fn block() -> Breaks {
        Breaks {
            middle: Vec3::Y * 0.25,
            foot: 0.0,
            top: 0.5,
            m3: 0.15,
            unit_m3: UNIT_M3,
        }
    }

    /// WHAT A TRACK PRESSES ON GOES OUT TO ITS SIDES, AWAY FROM ITS MIDDLE, THE FARTHER OUT THE FASTER, AND NO
    /// TWO BITS ALIKE. Thrown alike they read as strewn by a script; thrown every way, as a burst. Mutants:
    /// one share for all; the way out read along the track; no more at the edge than in the middle.
    #[test]
    fn a_press_drives_bits_out_past_its_sides() {
        let bar = Bar {
            middle: Vec3::Y * 0.5,
            along: Vec2::Y,
            half: Vec2::new(0.36, 2.0),
        };
        let push = Push::under(block(), bar, 0.4, 0.1);
        let mut rng = ViewRng::seeded(1);
        let mut out = |x: f32| -> Vec<Vec3> {
            (0..400)
                .map(|_| push.drives(Vec3::new(x, 0.1, 0.2), UNIT_M3, &mut rng))
                .collect()
        };
        let mean = |all: &[Vec3]| all.iter().sum::<Vec3>() / all.len() as f32;
        let (edge, inner, other) = (out(0.36), out(0.09), out(-0.36));
        assert!(mean(&edge).x > 2.0 * mean(&inner).x && mean(&inner).x > 0.0);
        assert!(mean(&other).x < 0.0);
        assert!(mean(&edge).z.abs() < mean(&edge).x / 4.0);
        let (slow, fast) = (edge.iter().map(|v| v.length()))
            .fold((f32::INFINITY, 0.0_f32), |a, v| (a.0.min(v), a.1.max(v)));
        assert!(fast > 5.0 * slow, "from {slow} to {fast} m/s");
        assert!(push.breaks(Vec3::Y * 0.2) && !push.breaks(Vec3::new(0.5, 0.2, 0.0)));
    }

    /// WHAT FALLS SPREADS FROM ITS FOOT, WHERE IT LANDED, AND WHAT IS SET DOWN DOES NOT SPREAD. Mutant: the
    /// speed it landed with left out.
    #[test]
    fn a_landing_spreads_what_is_low() {
        let mut rng = ViewRng::seeded(1);
        let mut speed = |landed: f32, y: f32| -> f32 {
            let push = Push::landing(block(), landed);
            (0..400)
                .map(|_| {
                    push.drives(Vec3::new(0.3, y, 0.0), UNIT_M3, &mut rng)
                        .length()
                })
                .sum()
        };
        assert!(speed(7.0, 0.05) > 3.0 * speed(7.0, 0.45));
        assert_eq!(speed(0.0, 0.05), 0.0);
        assert!(!Push::landing(block(), 0.0).breaks(Vec3::ZERO));
    }
}
