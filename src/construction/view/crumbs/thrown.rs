//! What an opening throws out of a wall, in the game's environment destruction (game state only), view
//! only: the units that stood in it, each on its way out past the back, made from the record's entry
//! alone ([`Hole`]) and shed by [`super::beds::Crumbs::shed`].
//!
//! - A round crushed the matter of its channel to dust, and throws out what stood about it; a burst
//!   throws out all it took. What the entry rounds to no speed at all is not thrown.
//! - As many units fly as their matter makes, to half a unit a chunk: those that stood in the opening
//!   the most.
//! - ASSUMED, of the mean speed the entry tells: a unit leaves the faster the nearer the middle it
//!   stood, as the push that reached it, and barely at the rim, where the last one came out of its beds;
//!   and the more aside the nearer the rim, where it goes as the opening widens.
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

/// Resolution: the points a lying unit's cell is read at along, up and through it, some 4 cm apart.
const POINTS: [usize; 3] = [6, 2, 3];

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
    /// It left as one half.
    half: bool,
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

    /// The units that the matter of chunk `c` in `goes` makes, but for what `before` took: the middle of
    /// each one's share of it, and whether it is a half. A cell's corner lies on `origin`.
    fn units(
        &self,
        kind: &ConstructionKind,
        c: usize,
        origin: Vec3,
        before: &[Solid],
        goes: impl Fn(Vec3) -> bool,
    ) -> Vec<(Vec3, bool)> {
        let block = &kind.layout.blocks[c];
        let (low, high) = (block.points.iter())
            .map(|&p| self.axes.transpose() * (p - origin) / self.cell)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
                (low.min(p), high.max(p))
            });
        let (low, high) = (low.floor().as_ivec3(), high.ceil().as_ivec3());
        let [along, up, through] = POINTS;
        let grid = |[x, y, z]: [std::ops::Range<i32>; 3]| {
            x.flat_map(move |x| {
                let z = z.clone();
                (y.clone()).flat_map(move |y| z.clone().map(move |z| IVec3::new(x, y, z).as_vec3()))
            })
        };
        let points: Vec<Vec3> = grid([along, up, through].map(|n| 0..n as i32))
            .map(|k| (k + 0.5) / Vec3::from(POINTS.map(|n| n as f32)))
            .collect();
        let mut cells: Vec<(usize, Vec3)> = grid([low.x..high.x, low.y..high.y, low.z..high.z])
            .filter_map(|cell| {
                let (held, sum) = (points.iter())
                    .map(|&point| origin + self.axes * ((cell + point) * self.cell))
                    .filter(|&at| block.outside(at) == 0.0 && goes(at))
                    .filter(|&at| !before.iter().any(|hole| hole.holds(at)))
                    .fold((0, Vec3::ZERO), |(held, sum), at| (held + 1, sum + at));
                (held > 0).then(|| (held, sum / held as f32))
            })
            .collect();
        cells.sort_by_key(|&(held, _)| std::cmp::Reverse(held));
        let held: usize = cells.iter().map(|&(held, _)| held).sum();
        let halves = (2 * held + points.len() / 2) / points.len();
        (cells.into_iter().take(halves.div_ceil(2)).enumerate())
            .map(|(k, (_, at))| (at, 2 * k + 1 == halves))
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
        let mut count = 0.0;
        for unit in &units {
            let share = if unit.half { 0.5 } else { 1.0 };
            let at = frame * unit.at;
            middle += at * share;
            count += share;
            let with = if drawn.gone(c) {
                drawn.left(c, at, step).0
            } else {
                drawn.velocity(c, at, step)
            };
            let velocity = with + frame.rotation * unit.velocity;
            // One that broke goes as its two halves.
            let broken = !unit.half && rng.next_f32() < matter.shed.broken_share;
            let ends: &[f32] = if broken { &[-0.5, 0.5] } else { &[0.0] };
            for &end in ends {
                self.crumbs.shed(Crumb {
                    of: (root, c),
                    matter,
                    stands_for_kg: each_kg * share / ends.len() as f32,
                    half: matter.unit(broken || unit.half),
                    colour: matter.skin(rng.next_f32()),
                    at: at + turn * Vec3::X * end * long,
                    turn,
                    place: Place::falling(velocity),
                });
            }
        }
        Some(RubbleDust {
            at: middle / count,
            volume_m3: each_m3 * count * matter.mortar_share() * matter.shed.dust_share,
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
            let aside = |at: Vec3| (at - from).reject_from_normalized(axis);
            // What lay in a round's own way it crushed.
            let goes = |at| solid.holds(at) && (hole.burst || aside(at).length() >= front);
            (laid.units(kind, c, from, before, goes).into_iter())
                .map(|(at, half)| {
                    let aside = aside(at);
                    let way = axis + aside / back * solid.slope.min(1.0) as f32;
                    Unit {
                        at: at + way * out,
                        velocity: way.normalize() * pace * nearer(aside.length(), back),
                        half,
                    }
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
            (laid
                .units(kind, c, block.points[0], before, |_| true)
                .into_iter())
            .map(|(at, half)| Unit {
                at: at + way * (high - low + clear),
                velocity,
                half,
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

    /// An opening through the shipped brick wall, `x` along it: its radii, m, and mean speed, m/s.
    fn cut(x: f32, (front, back): (f32, f32), speed: f32, burst: bool) -> Cut {
        let face = Vec3::new(0.5 + x, 1.5, -0.125);
        Cut {
            from: face,
            to: face + Vec3::Z * 0.25,
            front,
            back,
            speed,
            burst,
        }
    }

    /// What `cut` takes of the shipped brick wall that none of `before` took and no round crushed, in
    /// units; the chunks it takes it of; and what it throws.
    fn flies(cut: &Cut, before: &[Cut]) -> (f32, usize, Vec<Unit>) {
        let kind = crate::construction::tests::shipped_library()
            .get("wall_brick")
            .expect("the shipped brick wall");
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let (mut took, mut of, mut thrown) = (0.0, 0, Vec::new());
        for c in 0..kind.layout.blocks.len() {
            let centroid = kind.baked_centroid(c);
            let hole = |cut: &Cut| cut.hole(centroid).expect("it opens");
            let before: Vec<Solid> = (before.iter())
                .map(|cut| hole(cut).solid(centroid))
                .collect();
            let (block, this) = (&kind.layout.blocks[c], hole(cut));
            let mut lost = this.solid(centroid).takes(block, &before);
            if let Some((_, crushed)) = this.crushed(centroid, block) {
                lost -= crushed;
            }
            let laid = Laid::of(kind, c, matter);
            took += lost / laid.cell.element_product();
            of += usize::from(lost > 0.0);
            thrown.extend(units(kind, c, &laid, Left::By(this), &before));
        }
        (took, of, thrown)
    }

    fn share(unit: &Unit) -> f32 {
        if unit.half { 0.5 } else { 1.0 }
    }

    /// WHAT FLIES IS WHAT THE WALL LOST: the units two overlapping openings throw out of a wall of many
    /// chunks are the matter they take of it, each once, but for what a round crushed; they leave at the
    /// mean speed the entry tells, clear of the wall. Mutants: a unit thrown by each chunk its opening
    /// crosses, or again by the next one; a round's dust thrown as bricks; the middle's speed for all.
    /// Fixture: a burst's breach and a round's hole beside it.
    #[test]
    fn the_bricks_thrown_are_the_matter_the_holes_took() {
        let cuts = [
            cut(0.0, (0.26, 0.7), 12.0, true),
            cut(0.8, (0.05, 0.5), 13.0, false),
        ];
        for (k, cut) in cuts.iter().enumerate() {
            let (took, _, thrown) = flies(cut, &cuts[..k]);
            let count: f32 = thrown.iter().map(share).sum();
            // DERIVED: two layers of bricks are a joint thicker than the wall, and a cone is read in cells.
            assert!(
                (count / took - 1.0).abs() < 0.15,
                "hole {k}: {count} of {took} bricks"
            );
            let out = |unit: &Unit| unit.velocity.z > 0.0 && unit.at.z > 0.125;
            assert!(thrown.iter().all(out), "hole {k}");
            let speeds = (thrown.iter()).map(|unit| share(unit) * unit.velocity.length());
            let mean = speeds.sum::<f32>() / count;
            assert!(
                (mean / cut.speed - 1.0).abs() < 0.15,
                "hole {k}: {mean} m/s of {}",
                cut.speed
            );
        }
    }

    /// A SMALL HOLE THROWS WHAT IT TOOK, wherever it falls in the wall: a player who sees one open sees its
    /// bricks. Mutant: only the units whose middles lie in it, of which most such holes hold none.
    /// Fixture: what a round of a tank's gun opens in one brick, at ten places along the wall.
    #[test]
    fn a_small_hole_throws_the_bricks_it_took() {
        for k in 0..10 {
            let (took, of, thrown) = flies(&cut(0.07 * k as f32, (0.05, 0.16), 13.0, false), &[]);
            let count: f32 = thrown.iter().map(share).sum();
            // DERIVED: each chunk's share rounds to half a brick, and a cone this small is read in few points.
            let rounds = 0.25 * of as f32 + 0.25 * took;
            assert!(
                (count - took).abs() <= rounds,
                "place {k}: {count} of {took} bricks, {of} chunks"
            );
        }
    }
}
