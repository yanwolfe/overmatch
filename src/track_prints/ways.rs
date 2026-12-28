//! The ruts that stand in a map's roads when a match begins: prints like a tank's own, laid along the
//! map's ways before anyone drives. They are as deep as their ground lets them ([`super::PrintDepths`]),
//! water stands in them and a tank's track joins them by the laws every print has.
//!
//! The file is the map's `derived/ways.ron`, which `scripts/map/build_map.py` writes from the drawing the
//! roads were laid from. A pass presses a tread twice, half a gauge to either side of the way, every
//! [`STEP_M`] of it, and strays about it. The tread is flat to its width and rises to either side by the
//! slope a rut's wall slumps to: a sheer wall jumps from texel to texel where a way runs askew to them, and
//! each jump catches a low sun. All passes over one spot are pressed before the next spot's, so a
//! cell of the history that has gone cold is not wanted again ([`super::store::StampLog`]).

use std::num::NonZeroU8;
use std::path::Path;

use bevy::math::{IVec2, Vec2, Vec3, vec2};
use serde::Deserialize;

use super::stamp::{self, ClearanceStamp};
use super::store::{
    CLEARANCE_SPAN_M, KPA_PER_UNIT, NEAR_TEXEL_M, Placement, PrintLaw, PrintStores, StampEntry,
};
use crate::assets::require_text;
use crate::checked::{Amount, Positive, Positives};
use crate::map::DRAW_AGAIN;
use crate::provenance::{Sourced, from_shipped_str};

/// From one pressing of the tread to the next along the way, m. Resolution: twenty near texels, so few
/// texels are pressed twice in a pass, and a pass that strays 0.4 m over 30 m moves aside by less than one
/// between two pressings.
const STEP_M: f32 = 1.0;
/// The tread's length, m. Resolution: a tenth over the step, so that the outer rut of a bend closes while
/// the bend's radius is ten times that rut's distance from the way, or more. A straight tread this long
/// strays 19 mm from a bend of 8 m, under half a near texel.
const PLATE_M: f32 = 1.1;

/// The file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    /// The width of one rut's floor, m.
    tread_m: Sourced<Positive>,
    /// How far out the wall of a rut slumps, and over what height, m. A deeper rut's wall is sheer above it.
    wall_m: Sourced<Positives>,
    /// From the middle of one rut of a pass to that of the other, m.
    gauge_m: Sourced<Positive>,
    /// How far a pass strays to a side of its way, m.
    wander_m: Sourced<Amount>,
    /// The distance over which it strays from one side toward another, m.
    wander_over_m: Sourced<Positive>,
    /// The ground pressure that pressed every rut, kPa.
    kpa: Sourced<Positive>,
    ways: Vec<WrittenWay>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenWay {
    passes: Sourced<NonZeroU8>,
    /// World XZ, m.
    points: Vec<[f32; 2]>,
}

/// The played map's ways, admitted.
pub(super) struct Ways {
    tread_m: f32,
    /// Out, and up.
    wall_m: Vec2,
    gauge_m: f32,
    wander_m: f32,
    wander_over_m: f32,
    kpa: f32,
    ways: Vec<Way>,
}

struct Way {
    passes: u8,
    /// Two points or more, no two in a row the same.
    line: Vec<Point>,
}

/// One point of a way's line.
#[derive(Clone, Copy)]
struct Point {
    at: Vec2,
    /// The unit way ahead: midway between the pieces that meet here.
    ahead: Vec2,
    /// Metres along the line from its start.
    along: f32,
}

impl Point {
    /// The place `right_m` to the right of the way here.
    fn beside(&self, right_m: f32) -> Vec2 {
        self.at + right_m * Vec2::new(-self.ahead.y, self.ahead.x)
    }
}

impl Ways {
    /// The played map's, on its square of side `world_size_m`.
    pub(super) fn load(root: &Path, world_size_m: f32) -> Self {
        let path = root.join(crate::map::derived_asset("ways.ron"));
        let text = require_text(&path, DRAW_AGAIN);
        Self::parse(&path.display().to_string(), &text, world_size_m)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    pub(super) fn parse(file: &str, text: &str, world_size_m: f32) -> Result<Self, String> {
        let written: Written = from_shipped_str(file, text)?;
        let refuse = |field: &str, fix: &str| Err(format!("{file}: {field}: {fix}"));
        let (tread_m, gauge_m, kpa) = (written.tread_m.0.0, written.gauge_m.0.0, written.kpa.0.0);
        let wall_m = written.wall_m.0.0;
        // The near store keeps a texel at least half covered, so a narrower tread leaves gaps.
        if tread_m < 2.0 * NEAR_TEXEL_M {
            return refuse("tread_m", "author a width of 0.1 m or more");
        }
        if wall_m.y > CLEARANCE_SPAN_M {
            return refuse(
                "wall_m",
                "author a height of 0.255 m or less, what a print can hold",
            );
        }
        if gauge_m <= tread_m + 2.0 * wall_m.x {
            return refuse(
                "gauge_m",
                "author a distance above tread_m and two walls, so that two ruts lie apart",
            );
        }
        if !(KPA_PER_UNIT..=255.0 * KPA_PER_UNIT).contains(&kpa) {
            return refuse(
                "kpa",
                "author a pressure from 1 to 255 kPa, what a print can hold",
            );
        }
        let mut ways = Vec::with_capacity(written.ways.len());
        for (index, way) in written.ways.into_iter().enumerate() {
            let line = line(&way.points, 0.5 * world_size_m)
                .map_err(|fault| format!("{file}: ways[{index}].points{fault}"))?;
            ways.push(Way {
                passes: way.passes.0.get(),
                line,
            });
        }
        Ok(Self {
            tread_m,
            wall_m,
            gauge_m,
            wander_m: written.wander_m.0.0,
            wander_over_m: written.wander_over_m.0.0,
            kpa,
            ways,
        })
    }

    /// FIXTURE: one pass along each of `lines` that never strays, its ruts 0.35 m wide with their walls and
    /// 2.4 m apart.
    #[cfg(test)]
    pub(super) fn fixture(lines: &[&[[f32; 2]]]) -> Self {
        Self {
            tread_m: 0.15,
            wall_m: vec2(0.1, 0.05),
            gauge_m: 2.4,
            wander_m: 0.0,
            wander_over_m: 1.0,
            kpa: 200.0,
            ways: (lines.iter())
                .map(|points| Way {
                    passes: 1,
                    line: line(points, f32::MAX).expect("a fixture's line"),
                })
                .collect(),
        }
    }

    /// Press every way's ruts into `stores`.
    pub(super) fn lay(&self, stores: &mut PrintStores, law: &PrintLaw) {
        let tread = [self.tread()];
        let crossing = |_: IVec2, _: [u8; 2]| -> f32 {
            unreachable!("at one pressure the mark nearer its sole is the deeper, so no two cross")
        };
        for (index, way) in self.ways.iter().enumerate() {
            for point in way.steps() {
                for pass in 0..way.passes {
                    let at = point.along / self.wander_over_m;
                    let strayed = self.wander_m * stray(index, pass, at);
                    for side in [-0.5, 0.5] {
                        let rut = Placement {
                            datum: point.beside(strayed + side * self.gauge_m),
                            yaw: point.ahead.x.atan2(point.ahead.y),
                            lift: 0.0,
                            tilt: Vec2::ZERO,
                            shoe: 0,
                            mirrored: false,
                        };
                        let entry = StampEntry::new(rut, 1.0, self.kpa);
                        stores.stamp(&entry, &tread, law, &crossing);
                    }
                }
            }
        }
    }

    /// What presses the ruts: a floor, and a wall to either side.
    fn tread(&self) -> ClearanceStamp {
        let (floor, z) = (0.5 * self.tread_m, 0.5 * PLATE_M);
        let Vec2 { x: out, y: up } = self.wall_m;
        let across = [
            (-floor - out, up),
            (-floor, 0.0),
            (floor, 0.0),
            (floor + out, up),
        ];
        let triangles: Vec<[Vec3; 3]> = (across.windows(2))
            .flat_map(|strip| {
                let at = |(x, y): (f32, f32), z: f32| Vec3::new(x, y, z);
                let (a, b) = (at(strip[0], -z), at(strip[1], -z));
                let (c, d) = (at(strip[1], z), at(strip[0], z));
                [[a, b, c], [a, c, d]]
            })
            .collect();
        let tread = stamp::bake(&triangles).expect("an admitted tread is wider than a print cell");
        ClearanceStamp::pooled(&tread, NEAR_TEXEL_M)
    }
}

impl Way {
    /// The places a tread is pressed at: every [`STEP_M`] of the line or a little closer, both ends
    /// among them.
    fn steps(&self) -> impl Iterator<Item = Point> {
        let length = self.line.last().expect("an admitted way has points").along;
        let count = (length / STEP_M).ceil();
        let mut pieces = self.line.windows(2).peekable();
        (0..=count as u32).map(move |step| {
            let along = length * (step as f32 / count);
            // The last piece takes the end, whatever the sum above rounds to.
            while pieces.len() > 1 && pieces.peek().is_some_and(|piece| piece[1].along < along) {
                pieces.next();
            }
            let piece = pieces.peek().expect("an admitted way has a piece");
            let share = (along - piece[0].along) / (piece[1].along - piece[0].along);
            Point {
                at: piece[0].at.lerp(piece[1].at, share),
                ahead: (piece[0].ahead.lerp(piece[1].ahead, share)).normalize(),
                along,
            }
        })
    }
}

/// The line through `points`, or what is wrong with them, worded to follow the field's name.
fn line(points: &[[f32; 2]], half_m: f32) -> Result<Vec<Point>, String> {
    let points: Vec<Vec2> = points.iter().copied().map(Vec2::from_array).collect();
    if points.len() < 2 {
        return Err(": author two points or more".to_owned());
    }
    for (index, point) in points.iter().enumerate() {
        if !point.is_finite() || point.abs().max_element() > half_m {
            return Err(format!(
                "[{index}] = {point:?}: author finite world XZ metres on the map, at most {half_m} from its middle"
            ));
        }
    }
    let mut pieces = Vec::with_capacity(points.len() - 1);
    for (index, ends) in points.windows(2).enumerate() {
        let piece = ends[1] - ends[0];
        let Some(ahead) = piece.try_normalize() else {
            return Err(format!(
                "[{}]: drop the point, it repeats the one before",
                index + 1
            ));
        };
        pieces.push((ahead, piece.length()));
    }
    let mut along = 0.0;
    let mut line = Vec::with_capacity(points.len());
    for (index, &at) in points.iter().enumerate() {
        let before = pieces[index.saturating_sub(1)];
        let after = pieces[index.min(pieces.len() - 1)];
        let Some(ahead) = (before.0 + after.0).try_normalize() else {
            return Err(format!(
                "[{index}]: the way turns back on itself here; end it, or round the bend"
            ));
        };
        if index > 0 {
            along += before.1;
        }
        line.push(Point { at, ahead, along });
    }
    Ok(line)
}

/// Where pass `pass` of the way numbered `way` runs, `at` lengths of [`Ways::wander_over_m`] along it:
/// the share of its farthest it lies to a side, -1 to 1. Smooth between a place drawn at random for
/// every whole length, the same in every match and on every client.
fn stray(way: usize, pass: u8, at: f32) -> f32 {
    let drawn = |length: f32| {
        let key = ((way as u64) << 40) | (u64::from(pass) << 32) | u64::from(length as u32);
        let mixed = crate::vfx::mix64(key.wrapping_add(0x9E37_79B9_7F4A_7C15));
        ((mixed >> 40) as f32) / (1_u64 << 23) as f32 - 1.0
    };
    let (from, share) = (at.floor(), at.fract());
    let smooth = share * share * (3.0 - 2.0 * share);
    drawn(from) + (drawn(from + 1.0) - drawn(from)) * smooth
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIXTURE: a map 64 m a side, its world layer's texels 0.25 m.
    const SIZE_M: f32 = 64.0;
    const SIDE: u32 = 256;
    const LAW: PrintLaw = PrintLaw { contact_m: 0.03 };

    fn laid(ways: &Ways) -> PrintStores {
        let mut stores = PrintStores::new(SIZE_M, SIDE);
        ways.lay(&mut stores, &LAW);
        stores
    }

    /// The low corners, m from the map's middle, of the texels that hold a mark on a line across the map:
    /// along Z at `x`, or along X at `z`.
    fn marked(stores: &PrintStores, x: Option<f32>, z: Option<f32>) -> Vec<f32> {
        let texel_m = SIZE_M / SIDE as f32;
        let texel = |at: f32| ((at + 0.5 * SIZE_M) / texel_m) as u32;
        (0..SIDE)
            .filter(|&k| {
                let (i, j) = (x.map_or(k, texel), z.map_or(k, texel));
                stores.world.coverage(0, i, j) > 0
            })
            .map(|k| k as f32 * texel_m - 0.5 * SIZE_M)
            .collect()
    }

    /// A PASS LEAVES TWO RUTS, half a gauge to either side of its way, unbroken, and bare ground between:
    /// what makes a road read as one. Two ways at right angles: each rut takes its place from the way ahead.
    /// Fixture gauge 2.4 m and width 0.35 m: marks from 1.025 to 1.375 m off the line. Mutants: one rut on
    /// the line, both on one side, the tread turned across the way.
    #[test]
    fn a_pass_leaves_two_ruts_and_nothing_between_them() {
        let stores = laid(&Ways::fixture(&[
            &[[-20.0, -10.0], [4.0, -10.0]],
            &[[20.0, -20.0], [20.0, 20.0]],
        ]));
        for x in -18..=2 {
            assert_eq!(
                marked(&stores, Some(x as f32), None),
                [-11.5, -11.25, -9.0, -8.75],
                "across the way along X, at x = {x} m"
            );
        }
        for z in -18..=18 {
            let across = marked(&stores, None, Some(z as f32));
            assert_eq!(
                across[across.len() - 4..],
                [18.5, 18.75, 21.0, 21.25],
                "across the way along Z, at z = {z} m"
            );
        }
    }

    /// A RUT'S WALL SLOPES TO THE GROUND ON BOTH SIDES, as the stores read it: a texel at the edge then holds
    /// how far in it lies, and the edge of a way askew to the texels does not jump with them. Mutants: a flat
    /// tread, a wall to one side, a wall lost as the tread is pooled to a texel.
    #[test]
    fn a_ruts_wall_slopes_on_both_sides() {
        let ways = Ways::fixture(&[]);
        let tread = ways.tread();
        let slope = ways.wall_m.y / ways.wall_m.x;
        // DERIVED: the mean over a texel rounds the wall's foot by an eighth of one and its top by a quarter;
        // the bake is a cell coarse.
        let near = slope * (0.25 * NEAR_TEXEL_M + stamp::STAMP_CELL_M);
        for side in [-1.0, 1.0] {
            for step in 0..10_u8 {
                let out = ways.wall_m.x * f32::from(step) / 10.0;
                let height = tread.height(side * (0.5 * ways.tread_m + out), 0.0, false);
                assert!(
                    (height - slope * out).abs() <= near,
                    "{out} m up the wall of side {side}: {height} m over the floor"
                );
            }
        }
        assert!(tread.height(0.0, 0.0, false) < 1.0e-4, "the floor is flat");
    }

    /// THE PLAYED MAP'S RUTS ARE UNBROKEN: its file is admitted, and in every bend of its ways the rut
    /// farthest out moves less from one pressing to the next than the tread is long. Mutant: a tread as
    /// long as the step, which leaves a gap at each pressing.
    #[test]
    fn the_shipped_ways_are_laid_without_a_gap() {
        let size_m = crate::map::tests::shipped_manifest().extent.world_size_m;
        let shipped = Ways::load(&crate::map::tests::shipped_assets(), size_m);
        assert!(!shipped.ways.is_empty());
        let farthest_m = 0.5 * shipped.gauge_m + shipped.wander_m;
        for (index, way) in shipped.ways.iter().enumerate() {
            let steps: Vec<Point> = way.steps().collect();
            for pair in steps.windows(2) {
                for right_m in [-farthest_m, farthest_m] {
                    let moved_m = pair[0].beside(right_m).distance(pair[1].beside(right_m));
                    assert!(
                        moved_m < PLATE_M,
                        "way {index}, {} m along: a gap, {moved_m} m from the pressing before",
                        pair[1].along
                    );
                }
            }
        }
    }

    /// A PASS STRAYS, BUT NEVER FARTHER THAN ITS FILE SAYS, and no two passes stray alike: a road's ruts
    /// widen into a band and stay on the bed the map's drawing was checked for.
    #[test]
    fn a_pass_strays_within_its_bound_and_not_as_another_does() {
        let of = |way: usize, pass: u8| -> Vec<f32> {
            (0..400).map(|k| stray(way, pass, k as f32 * 0.1)).collect()
        };
        let passes = [of(0, 0), of(0, 1), of(1, 0)];
        for pass in &passes {
            assert!(pass.iter().all(|at| at.abs() <= 1.0));
            assert!(
                pass.windows(2).all(|at| (at[1] - at[0]).abs() < 0.4),
                "no jump"
            );
            assert!(pass.iter().any(|&at| at > 0.3) && pass.iter().any(|&at| at < -0.3));
        }
        assert!(passes[0] != passes[1] && passes[0] != passes[2]);
    }

    /// WHAT CANNOT BE LAID IS REFUSED BY FILE AND FIELD, before a match: a line that has no direction, a
    /// point off the map, a pressure no print can hold.
    #[test]
    fn a_way_that_cannot_be_laid_is_refused_by_name() {
        let parse = |kpa: &str, passes: &str, points: &str| {
            let text = format!(
                "(tread_m: (0.35, Taste(\"t\")), wall_m: ((0.12, 0.06), Taste(\"t\")), gauge_m: (2.4, Taste(\"t\")), wander_m: (0.4, Taste(\"t\")),
                  wander_over_m: (30.0, Taste(\"t\")), kpa: ({kpa}, StandIn(\"t\")),
                  ways: [(passes: ({passes}, Taste(\"t\")), points: [{points}])])"
            );
            Ways::parse("ways.ron", &text, SIZE_M).map(|_| ())
        };
        let straight = "(-32.0, 0.0), (32.0, 0.0)";
        parse("255.0", "3", straight).expect("a way from edge to edge");
        for (kpa, passes, points, field) in [
            ("0.5", "3", straight, "kpa"),
            ("256.0", "3", straight, "kpa"),
            ("255.0", "0", straight, "zero"),
            ("255.0", "3", "", "ways[0].points"),
            ("255.0", "3", "(0.0, 0.0)", "ways[0].points"),
            ("255.0", "3", "(0.0, 0.0), (0.0, 0.0)", "ways[0].points[1]"),
            ("255.0", "3", "(0.0, 0.0), (NaN, 0.0)", "ways[0].points[1]"),
            ("255.0", "3", "(0.0, 0.0), (32.5, 0.0)", "ways[0].points[1]"),
            (
                "255.0",
                "3",
                "(0.0, 0.0), (9.0, 0.0), (0.0, 0.0)",
                "ways[0].points[1]",
            ),
        ] {
            let error = parse(kpa, passes, points).expect_err(field);
            assert!(
                error.contains("ways.ron") && error.contains(field),
                "{field}: {error}"
            );
        }
    }
}
