//! What an opening throws out of a wall, in the game's environment destruction (game state only), view
//! only: the units that stood in it, each on its way out past the back, made from the record's entry
//! alone ([`Hole`]) and shed by [`super::beds::Crumbs::shed`].
//!
//! - A round crushed the matter of its channel to dust, and throws out what stood about it; a burst
//!   throws out all it took. What the entry rounds to no speed at all is not thrown.
//! - ASSUMED, of the mean speed the entry tells: a unit leaves the faster the nearer the middle it
//!   stood, as the push that reached it, and barely at the rim, where the last one came out of its beds;
//!   and the more aside the nearer the rim, as the opening widens.
//! - ACCEPTED: each player's machine throws its own. They push nothing, add no ground and agree on no
//!   place, and a player who joins late finds none. Matter laid of no units shows none of what left.

use bevy::math::Mat3;
use bevy::prelude::*;

use super::matter::Matter;
use super::{Crumb, Place, Rubble, Step};
use crate::construction::ConstructionKind;
use crate::construction::breakage::Breakage;
use crate::construction::hole::{Hole, Solid};
use crate::vfx::{RubbleDust, ViewRng};

/// Resolution: the rings an opening's mean pace is read in.
const RINGS: usize = 32;

/// What left a chunk.
#[derive(Clone, Copy, Debug)]
pub(super) enum Left {
    /// What this hole took of it.
    By(Hole),
    /// All its holes had left of it, at this velocity, m/s in the construction's frame.
    Whole(Vec3),
}

/// A unit on its way, in the construction's frame: its middle once it is out of the wall, and m/s.
struct Unit {
    at: Vec3,
    velocity: Vec3,
}

/// The lattice a chunk is laid in: along its run, up and through it, a unit and its joint a cell.
/// Where in the wall a cell falls is not its bond's: nobody sees a unit before it is out.
struct Laid {
    axes: Mat3,
    /// The sides of a cell, m.
    cell: Vec3,
}

impl Laid {
    fn of(kind: &ConstructionKind, c: usize, matter: &Matter) -> Self {
        let run = kind.asset.elements[usize::from(kind.layout.element_of[c])].run();
        Self {
            axes: Mat3::from_cols(run, Vec3::Y, run.cross(Vec3::Y)),
            cell: 2.0 * matter.unit(false) + matter.units.joint as f32,
        }
    }

    /// The middles of the cells of chunk `c` that none of `before` took, a cell's corner on `origin`.
    fn cells(
        &self,
        kind: &ConstructionKind,
        c: usize,
        origin: Vec3,
        before: &[Solid],
    ) -> Vec<Vec3> {
        let block = &kind.layout.blocks[c];
        let (low, high) = (block.points.iter())
            .map(|&p| self.axes.transpose() * (p - origin) / self.cell)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
                (low.min(p), high.max(p))
            });
        let (low, high) = (low.floor().as_ivec3(), high.ceil().as_ivec3());
        (low.x..high.x)
            .flat_map(|x| {
                (low.y..high.y).flat_map(move |y| (low.z..high.z).map(move |z| [x, y, z]))
            })
            .map(|cell| {
                let middle = Vec3::from(cell.map(|k| k as f32 + 0.5)) * self.cell;
                origin + self.axes * middle
            })
            .filter(|&at| block.outside(at) == 0.0 && !before.iter().any(|hole| hole.holds(at)))
            .collect()
    }
}

impl Rubble {
    /// Throw what `left` out of chunk `c` of the construction `root`, which stands at `site`: the dust
    /// that goes with it, if anything is thrown.
    pub(super) fn throw(
        &mut self,
        (root, c, site): (Entity, usize, usize),
        breakage: &Breakage,
        matter: &'static Matter,
        left: Left,
        step: Step,
    ) -> Option<RubbleDust> {
        let kind = &*breakage.kind;
        let before = match left {
            Left::By(hole) => breakage.lost_before(c, hole),
            Left::Whole(_) => {
                let centroid = kind.baked_centroid(c);
                (breakage.live.holes[c]
                    .iter()
                    .map(|hole| hole.solid(centroid)))
                .collect()
            }
        };
        let laid = Laid::of(kind, c, matter);
        let units = units(kind, c, &laid, left, &before);
        if units.is_empty() {
            return None;
        }
        let chunk = &breakage.live.structure.chunks[c];
        let each_m3 = laid.cell.element_product();
        let each_kg = chunk.mass / chunk.volume * each_m3;
        let drawn = &self.sites[site];
        let frame = drawn.frame(c);
        let turn = frame.rotation * Quat::from_mat3(&laid.axes);
        let long = matter.unit(false).x;
        let mut rng = ViewRng::seeded(
            (u64::from(breakage.construction) << 32) | ((before.len() as u64) << 24) | c as u64,
        );
        let mut middle = Vec3::ZERO;
        for unit in &units {
            let at = frame * unit.at;
            middle += at / units.len() as f32;
            let with = if drawn.gone(c) {
                drawn.left(c, at, step).0
            } else {
                drawn.velocity(c, at, step)
            };
            let velocity = with + frame.rotation * unit.velocity;
            // One that broke goes as its two halves.
            let broken = rng.next_f32() < matter.shed.broken_share;
            let ends: &[f32] = if broken { &[-0.5, 0.5] } else { &[0.0] };
            for &end in ends {
                self.crumbs.shed(Crumb {
                    of: (root, c),
                    matter,
                    stands_for_kg: each_kg / ends.len() as f32,
                    half: matter.unit(broken),
                    colour: matter.skin(rng.next_f32()),
                    at: at + turn * Vec3::X * end * long,
                    turn,
                    place: Place::falling(velocity),
                });
            }
        }
        Some(RubbleDust {
            at: middle,
            volume_m3: each_m3
                * units.len() as f32
                * matter.mortar_share()
                * matter.shed.dust_share,
            feedback: matter.feedback,
        })
    }
}

/// What `left` threw out of chunk `c` of `kind`, whose earlier holes were `before`.
fn units(
    kind: &ConstructionKind,
    c: usize,
    laid: &Laid,
    left: Left,
    before: &[Solid],
) -> Vec<Unit> {
    // Clear of the back, whatever way a unit is turned.
    let clear = laid.cell.length();
    match left {
        Left::By(hole) if hole.speed > 0 => {
            let solid = hole.solid(kind.baked_centroid(c));
            let (from, axis) = (solid.from.as_vec3(), solid.axis.as_vec3());
            let (front, back, long) = (solid.front as f32, solid.back as f32, hole.long());
            let first = if hole.burst { 0.0 } else { solid.flares as f32 };
            // Past the lot of it that stood deepest, and apart as it stood.
            let out = long - first + clear;
            let pace = f32::from(hole.speed) / mean_pace(&solid, long, hole.burst);
            (laid.cells(kind, c, from, before).into_iter())
                .filter(|&at| solid.holds(at))
                .filter_map(|at| {
                    let aside = (at - from).reject_from_normalized(axis);
                    let off = aside.length();
                    if !hole.burst && off < front {
                        return None; // The round crushed it.
                    }
                    let widens = ((off - front) / (back - front)).max(0.0);
                    let way =
                        axis + aside.normalize_or_zero() * widens * solid.slope.min(1.0) as f32;
                    Some(Unit {
                        at: at + way * out,
                        velocity: way.normalize() * pace * nearer(off, back),
                    })
                })
                .collect()
        }
        Left::Whole(velocity) => {
            let Some(way) = velocity.try_normalize() else {
                return Vec::new(); // It wore away where it stood.
            };
            let block = &kind.layout.blocks[c];
            let (low, high) = (block.points.iter())
                .map(|p| p.dot(way))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), s| {
                    (low.min(s), high.max(s))
                });
            (laid.cells(kind, c, block.points[0], before).into_iter())
                .map(|at| Unit {
                    at: at + way * (high - low + clear),
                    velocity,
                })
                .collect()
        }
        Left::By(_) => Vec::new(),
    }
}

/// How fast a unit `off` the middle of an opening of radius `back` leaves, of what one there does.
fn nearer(off: f32, back: f32) -> f32 {
    (1.0 - off / back).max(0.0)
}

/// [`nearer`]'s mean over the matter `solid` throws out of a wall it crosses in `long` m.
fn mean_pace(solid: &Solid, long: f32, burst: bool) -> f32 {
    let (front, back) = (solid.front as f32, solid.back as f32);
    let widens = long - solid.flares as f32;
    let (mut matter, mut pace) = (0.0, 0.0);
    for ring in 0..RINGS {
        let off = back * (ring as f32 + 0.5) / RINGS as f32;
        let deep = match (off < front, burst) {
            (true, true) => long,
            (true, false) => 0.0,
            (false, _) => widens * (back - off) / (back - front),
        };
        matter += off * deep;
        pace += off * deep * nearer(off, back);
    }
    pace / matter
}

#[cfg(test)]
mod tests {
    use super::super::matter;
    use super::*;
    use crate::construction::hole::Cut;

    /// WHAT FLIES IS WHAT THE WALL LOST: the units two overlapping openings throw out of a wall of many
    /// chunks are the matter they take of it, each once, but for what a round crushed; they leave at the
    /// mean speed the entry tells, clear of the wall. Mutants: a unit thrown by each chunk its opening
    /// crosses, or again by the next one; a round's dust thrown as bricks; the middle's speed for all.
    /// Fixture: a burst's breach and a round's hole beside it in the shipped brick wall.
    #[test]
    fn the_bricks_thrown_are_the_matter_the_holes_took() {
        let kind = crate::construction::tests::shipped_library()
            .get("wall_brick")
            .expect("the shipped brick wall");
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let face = Vec3::new(0.5, 1.5, -0.125);
        let cut = |x: f32, (front, back): (f32, f32), speed, burst| Cut {
            from: face + Vec3::X * x,
            to: face + Vec3::new(x, 0.0, 0.25),
            front,
            back,
            speed,
            burst,
        };
        let cuts = [
            cut(0.0, (0.26, 0.7), 12.0, true),
            cut(0.8, (0.05, 0.5), 13.0, false),
        ];
        for (k, cut) in cuts.iter().enumerate() {
            let (mut took, mut thrown) = (0.0, Vec::new());
            for c in 0..kind.layout.blocks.len() {
                let centroid = kind.baked_centroid(c);
                let hole = |cut: &Cut| cut.hole(centroid).expect("it opens");
                let before: Vec<Solid> = (cuts[..k].iter())
                    .map(|cut| hole(cut).solid(centroid))
                    .collect();
                let (block, this) = (&kind.layout.blocks[c], hole(cut));
                took += this.solid(centroid).takes(block, &before);
                if let Some((_, crushed)) = this.crushed(centroid, block) {
                    took -= crushed;
                }
                let laid = Laid::of(kind, c, matter);
                let each = laid.cell.element_product();
                let units = units(kind, c, &laid, Left::By(this), &before);
                thrown.extend(units.into_iter().map(|unit| (unit, each)));
            }
            let flies: f32 = thrown.iter().map(|(_, each)| each).sum();
            // DERIVED: two layers of whole bricks stand for a cone to a tenth here, the worse the smaller it is.
            assert!(
                (flies / took - 1.0).abs() < 0.15,
                "hole {k}: {flies} of {took} m³"
            );
            let out = |unit: &Unit| unit.velocity.z > 0.0 && unit.at.z > 0.125;
            assert!(thrown.iter().all(|(unit, _)| out(unit)), "hole {k}");
            let speeds = thrown.iter().map(|(unit, _)| unit.velocity.length());
            let mean = speeds.sum::<f32>() / thrown.len() as f32;
            assert!(
                (mean / cut.speed - 1.0).abs() < 0.15,
                "hole {k}: {mean} m/s of {}",
                cut.speed
            );
        }
    }
}
