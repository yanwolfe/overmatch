//! Does what a loose brick lies on still hold it, here and now? In the game's environment destruction (game state
//! only, view only) this is THE ONE QUESTION, asked in one place ([`Crumbs::ask`]), and never from memory of what the
//! brick came to rest on: whatever it touches is read as it stands.
//!
//! It is asked of every brick that touches something that went, moved, sank or rose, whatever that was. Whoever does
//! that to a brick, or to what may hold one, says so in [`Doubts`]: [`Crumbs::put`] and [`Crumbs::carry`] do for
//! every brick, and [`Site::strays`] for every chunk. One that is not held moves by itself from then on
//! ([`super::flight`]) and finds its rest again, so a question too many costs a moment and shows nothing, and one too
//! few leaves a brick in the air. One that the fine rubble covers has not gone: that bears in its place
//! ([`Crumbs::cover`]).
//!
//! [`Site::strays`]: super::motion::Site::strays

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::beds::{Bed, Crumbs};
use super::flight::{Flight, Scene};
use super::motion::BEARING_COS;
use super::stack::{Boxes, Footing, Other};
use super::{Crumb, Place};

/// Resolution: what touches a brick is no farther from it than this, and stands no deeper in it, m: a little more than
/// one at rest may stand in another ([`super::flight::RESTS_M`]), so that none is let go as it lies down. And one whose
/// middle lies so little beside what it lies on does not tip.
const NEARS_M: f32 = 0.01;
/// Resolution: what moves is asked about again each time it has gone so far, m: half of what a touch spans, so that
/// nothing leaves a brick unasked, and a heap that trembles by less is not asked about for ever.
const STRAYS_M: f32 = NEARS_M / 2.0;

/// Whether something that reaches so far from its `middle`, in its own frame, has strayed between two poses.
pub(super) fn strays((from, to): (Isometry3d, Isometry3d), middle: Vec3, reach: f32) -> bool {
    // The chord a unit from the axis goes through.
    let turned = 2.0 * (to.rotation * from.rotation.inverse()).xyz().length();
    (from * middle).distance(to * middle) + turned * reach > STRAYS_M
}

/// What may no longer be held, until [`Crumbs::ask`] has asked.
#[derive(Default)]
pub(super) struct Doubts {
    /// Bricks, by their index.
    bricks: Vec<usize>,
    /// Places a brick left or came to: whatever touches one is in doubt.
    about: Vec<Other>,
}

impl Doubts {
    pub(super) fn is_empty(&self) -> bool {
        self.bricks.is_empty() && self.about.is_empty()
    }

    /// Crumb `i` itself.
    pub(super) fn brick(&mut self, i: usize) {
        self.bricks.push(i);
    }

    /// Whatever touches `crumb` where it is, if it may hold others.
    pub(super) fn about(&mut self, crumb: &Crumb) {
        self.place(Other::stood(crumb));
    }

    /// Whatever touches this place, if there is one.
    pub(super) fn place(&mut self, place: Option<Other>) {
        self.about.extend(place);
    }
}

/// Whether `crumb` may touch a chunk whose nearest face is `off` its middle, m, or did before that strayed.
pub(super) fn touches(off: f32, crumb: &Crumb) -> bool {
    off < crumb.half.length() + NEARS_M + STRAYS_M
}

impl Other {
    /// Whether `crumb` touches it, or did before it strayed.
    fn touches(&self, crumb: &Crumb) -> bool {
        self.grown(NEARS_M + STRAYS_M).depth(crumb) > 0.0
    }
}

impl Crumbs {
    /// Asks of every brick in doubt whether it is held, and lets go of it if not, which puts what lay on it in doubt.
    /// `held` are the bricks of bodies.
    ///
    /// A frame has no bound on it: a heap whose foot goes is let go from there up at once, for a brick left at rest over
    /// one that moves would push that aside.
    pub(super) fn ask(&mut self, scene: &Scene, held: &Boxes) {
        while !self.doubts.is_empty() {
            let Doubts { mut bricks, about } = std::mem::take(&mut self.doubts);
            for place in about {
                let about = place.about();
                let lying = self.lying(scene.carriers(about, self.reach), about);
                bricks.extend(
                    lying
                        .map(|(i, _)| i)
                        .filter(|&i| place.touches(&self.all[i])),
                );
            }
            bricks.sort_unstable();
            bricks.dedup();
            for i in bricks {
                let crumb = &self.all[i];
                if Other::at_rest(crumb).is_none() || scene.holds(self, held, i) {
                    continue;
                }
                // As it went with what it lay on.
                let velocity = match crumb.place {
                    Place::On(rest) => {
                        scene.sites[rest.site].velocity(rest.chunk, crumb.at, scene.step)
                    }
                    _ => Vec3::ZERO,
                };
                let falls = Crumb {
                    place: Place::falling(velocity),
                    ..crumb.clone()
                };
                self.put(i, falls);
            }
        }
    }
}

impl Scene<'_> {
    /// Whether brick `i`, at rest, is held where it lies: it stands in no other, and its middle lies over what bears it.
    fn holds(&self, crumbs: &Crumbs, held: &Boxes, i: usize) -> bool {
        let crumb = &crumbs.all[i];
        // So much wider, it stands in all it touches.
        let wide = Crumb {
            half: crumb.half + NEARS_M,
            ..crumb.clone()
        };
        let about = (crumb.at, wide.half.length());
        let beds: Vec<Bed> = self.carriers(about, crumbs.reach).collect();
        let lying = (crumbs.lying(beds.iter().copied(), about))
            .filter(|&(k, _)| k != i)
            .map(|(_, other)| other);
        let bodies = held.about(i, about).map(|mut other| {
            other.go(self.step.dt);
            other
        });
        let mut others: Vec<Other> = lying.chain(bodies).collect();
        if others.iter().any(|other| other.depth(crumb) > NEARS_M) {
            return false;
        }
        others.retain(|other| other.on.goes().is_none());
        for other in &mut others {
            // Met as one that goes, one over it is not met: it bears nothing.
            other.on = Footing::Moving(Vec3::ZERO);
        }
        let near: Vec<(usize, usize)> = (beds.into_iter())
            .filter_map(|bed| match bed {
                Bed::Chunk(s, c) => (!self.sites[s].gone(c)).then_some((s, c)),
                _ => None,
            })
            .collect();
        let lies = self.lies(&wide, 0.0);
        let bears: Vec<Vec2> = (self.contacts(&wide, Flight::default(), (&near, lies, &others)))
            .into_iter()
            .filter(|contact| contact.normal.y > BEARING_COS)
            .map(|contact| contact.from.xz())
            .collect();
        over(&bears)
    }
}

/// Whether the origin lies over what `points` span, or no more than [`NEARS_M`] beside it.
fn over(points: &[Vec2]) -> bool {
    let mut ways: Vec<f32> = points.iter().map(|point| point.to_angle()).collect();
    ways.sort_unstable_by(f32::total_cmp);
    let (Some(first), Some(last)) = (ways.first(), ways.last()) else {
        return false;
    };
    let widest = (ways.windows(2).map(|pair| pair[1] - pair[0])).fold(first + TAU - last, f32::max);
    let beside = |from: Vec2, to: Vec2| {
        let along = to - from;
        let square = along.length_squared().max(f32::MIN_POSITIVE);
        (from + along * (-from.dot(along) / square).clamp(0.0, 1.0)).length() < NEARS_M
    };
    widest < PI
        || (points.iter().enumerate())
            .any(|(k, &from)| points[k..].iter().any(|&to| beside(from, to)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A BRICK IS HELD WHERE ITS MIDDLE LIES OVER WHAT BEARS IT, and tips off that where it does not: held by one end
    /// alone it would hang in the air, and were it let go where it stands on a narrow foot it would never lie still.
    /// Mutants: any touch holds; what lies beside it counted as under it; the rim left out.
    #[test]
    fn a_middle_over_what_bears_it_is_held() {
        let [left, right, ahead] = [Vec2::NEG_X, Vec2::X, Vec2::Y].map(|way| 0.1 * way);
        let back = -0.5 * ahead;
        assert!(!over(&[]));
        assert!(!over(&[left]) && !over(&[left, ahead]));
        assert!(!over(&[left + ahead, right + ahead, ahead]));
        assert!(over(&[left + back, right + back, ahead]));
        // On two corners, right across its middle and a little beside that.
        let aside = |by: f32| [left, right].map(|point| point + by * NEARS_M * Vec2::Y);
        assert!(over(&aside(0.0)) && over(&aside(0.9)) && !over(&aside(1.1)));
        assert!(over(&[Vec2::splat(0.5 * NEARS_M)]));
    }

    /// WHAT MOVES IS ASKED ABOUT BEFORE ANYTHING IT TOUCHED IS OUT OF ITS TOUCH, however slowly it goes and whether it
    /// slides or turns. Mutants: how far it turns left out; that read at its middle.
    #[test]
    fn a_thing_strays_before_what_touched_it_is_clear() {
        let middle = Vec3::new(3.0, 1.0, -2.0);
        let from = Isometry3d::new(Vec3::new(40.0, 0.0, 7.0), Quat::from_rotation_x(0.3));
        let reach = 1.5;
        let goes = |by: Vec3, turn: f32| {
            let about = Isometry3d::from_translation(from * middle);
            let turned = about * Isometry3d::from_rotation(Quat::from_rotation_z(turn));
            let to = Isometry3d::from_translation(by) * turned * about.inverse() * from;
            strays((from, to), middle, reach)
        };
        assert!(!goes(Vec3::ZERO, 0.0) && !goes(Vec3::Y * 0.1 * NEARS_M, 0.1 * NEARS_M / reach));
        assert!(goes(Vec3::Y * NEARS_M, 0.0) && goes(Vec3::ZERO, NEARS_M / reach));
        assert!(goes(Vec3::ZERO, -NEARS_M / reach));
    }
}
