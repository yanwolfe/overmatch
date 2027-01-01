//! The ruts that stand in a map's roads when a match begins: prints like a tank's own, laid along the
//! map's ways before anyone drives. They are as deep as their ground lets them ([`super::PrintDepths`]),
//! water stands in them and a tank's track joins them by the laws every print has.
//!
//! The file is the map's `derived/ways.ron`, which `scripts/map/build_map.py` writes from the drawing the
//! roads were laid from. It names the kinds of wheels that ran there and how often each went along a way. A
//! pass presses its kind's tread twice, half a gauge to either side of the way, as often as the rut farthest out
//! of each bend has gone another [`STEP_M`], and strays about it. Mud has fallen back into every rut since, here more and there less, and its floor stands as
//! high as that: so a pool ends in a tongue where the floor climbs out of it, and no two ruts' pools end
//! together. The tread is flat to its width and rises to either side by the slope a rut's wall slumps to: a sheer
//! wall jumps from texel to texel where a way runs askew to them, and each jump catches a low sun. All passes
//! over one spot are pressed before the next spot's, so a cell of the history that has gone cold is not wanted
//! again ([`super::store::StampLog`]).

use std::path::Path;

use bevy::math::{IVec2, Vec2, Vec3};
use serde::Deserialize;

use super::stamp::{self, ClearanceStamp};
use super::store::{
    CLEARANCE_SPAN_M, KPA_PER_UNIT, NEAR_TEXEL_M, Placement, PrintLaw, PrintStores, StampEntry,
};
use crate::assets::require_text;
use crate::checked::{Amount, Positive, Positives, Share};
use crate::map::DRAW_AGAIN;
use crate::provenance::{Sourced, from_shipped_str};

/// From one pressing of the tread to the next, m, along the rut farthest out of each bend. Resolution: twenty near
/// texels, so few texels are pressed twice in a pass.
const STEP_M: f32 = 1.0;
/// The tread's length, m. Resolution: a tenth over the step, so that a rut closes while its pass strays less than
/// 0.45 m a step (DERIVED). A straight tread this long strays 19 mm from a bend of 8 m, under half a near texel, and
/// as much more from a tighter one, whose ruts it widens.
const PLATE_M: f32 = 1.1;
/// How many slopes of a rut's floor a tread is made for, from level to the steepest each way. Resolution: a floor
/// 50 mm high over 6 m is met within 1.2 mm from one pressing to the next (DERIVED). A
/// print's own tilt is too coarse for it.
const SLOPES: i8 = 6;
/// The treads made for one kind of wheels.
const SLOPES_EACH: usize = 2 * SLOPES as usize + 1;
/// The floor of a rut lies on the mud in it, as high as a print can say, and not on the ground.
const LAW: PrintLaw = PrintLaw {
    contact_m: CLEARANCE_SPAN_M,
};

/// The file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    /// The ground pressure that pressed every rut, kPa.
    kpa: Sourced<Positive>,
    wheels: Vec<WrittenWheels>,
    ways: Vec<WrittenWay>,
}

/// One kind of wheels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenWheels {
    /// The width of one rut's floor, m.
    tread_m: Sourced<Positive>,
    /// How far out the wall of a rut slumps, and over what height, m. A deeper rut's wall is sheer above it.
    wall_m: Sourced<Positives>,
    /// The bars a track leaves across its rut's floor: how many to a metre, and how high, m. No bars: 0 of both.
    bars: Sourced<(u8, Amount)>,
    /// How high the mud that has fallen back into a rut stands at the most, m, and the distance over which it goes
    /// from much to little, m.
    fallen_m: Sourced<Amount>,
    fallen_over_m: Sourced<Positive>,
    /// The share of `fallen_m` from which the mud has closed the rut, and nothing is pressed there. The prints' world
    /// layer counts what is touched, however shallow, so a rut all but closed would be told from far off as an open
    /// one.
    closed: Sourced<Share>,
    /// From the middle of one rut of a pass to that of the other, m.
    gauge_m: Sourced<Positive>,
    /// How far a pass strays to a side of its way, m.
    wander_m: Sourced<Amount>,
    /// The distance over which it strays from one side toward another, m.
    wander_over_m: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenWay {
    /// How often each kind of wheels went along it, in the order of `wheels`.
    passes: Sourced<Vec<u8>>,
    /// World XZ, m.
    points: Vec<[f32; 2]>,
}

/// The played map's ways, admitted.
pub(super) struct Ways {
    kpa: f32,
    wheels: Vec<Wheels>,
    ways: Vec<Way>,
}

struct Wheels {
    tread_m: f32,
    /// Out, and up.
    wall_m: Vec2,
    /// To a metre, and how high, m.
    bars: (u8, f32),
    fallen_m: f32,
    fallen_over_m: f32,
    closed: f32,
    gauge_m: f32,
    wander_m: f32,
    wander_over_m: f32,
}

/// How a rut's floor lies under one pressing of the tread.
struct Floor {
    /// How high the fallen mud stands under the tread's middle, m.
    middle_m: f32,
    /// The [`Wheels::tread`] that climbs ahead as the floor does.
    slope: i8,
}

struct Way {
    /// One count for each of [`Ways::wheels`].
    passes: Vec<u8>,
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
    /// Metres that the rut farthest out of each bend has gone from there.
    outer: f32,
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
        let kpa = written.kpa.0.0;
        if !(KPA_PER_UNIT..=255.0 * KPA_PER_UNIT).contains(&kpa) {
            return refuse(
                "kpa",
                "author a pressure from 1 to 255 kPa, what a print can hold",
            );
        }
        // A print names its tread in 8 bits.
        if written.wheels.len() * SLOPES_EACH > usize::from(u8::MAX) {
            return refuse("wheels", "author 19 kinds or fewer");
        }
        let mut wheels = Vec::with_capacity(written.wheels.len());
        for (index, kind) in written.wheels.into_iter().enumerate() {
            let (tread_m, gauge_m) = (kind.tread_m.0.0, kind.gauge_m.0.0);
            let wall_m = kind.wall_m.0.0;
            // The near store keeps a texel at least half covered, so a narrower tread leaves gaps.
            if tread_m < 2.0 * NEAR_TEXEL_M {
                return refuse(
                    &format!("wheels[{index}].tread_m"),
                    "author a width of 0.1 m or more",
                );
            }
            if wall_m.y > CLEARANCE_SPAN_M {
                return refuse(
                    &format!("wheels[{index}].wall_m"),
                    "author a height of 0.255 m or less, what a print can hold",
                );
            }
            let bars = (kind.bars.0.0, kind.bars.0.1.0);
            // Three texels to a bar, or the near store does not tell one from the next.
            if f32::from(bars.0) * 3.0 * NEAR_TEXEL_M > 1.0
                || bars.1 > CLEARANCE_SPAN_M
                || (bars.0 == 0) != (bars.1 == 0.0)
            {
                return refuse(
                    &format!("wheels[{index}].bars"),
                    "author up to 7 bars to a metre and a height of 0.255 m or less, or (0, 0.0) for none",
                );
            }
            let (fallen_m, fallen_over_m) = (kind.fallen_m.0.0, kind.fallen_over_m.0.0);
            if fallen_m > CLEARANCE_SPAN_M {
                return refuse(
                    &format!("wheels[{index}].fallen_m"),
                    "author a height of 0.255 m or less, what a print can hold",
                );
            }
            if fallen_over_m < 2.0 * STEP_M {
                return refuse(
                    &format!("wheels[{index}].fallen_over_m"),
                    "author 2 m or more, or a floor goes from low to high within one tread",
                );
            }
            if gauge_m <= tread_m + 2.0 * wall_m.x {
                return refuse(
                    &format!("wheels[{index}].gauge_m"),
                    "author a distance above tread_m and two walls, so that two ruts lie apart",
                );
            }
            let kind = Wheels {
                tread_m,
                wall_m,
                bars,
                fallen_m,
                fallen_over_m,
                closed: kind.closed.0.0,
                gauge_m,
                wander_m: kind.wander_m.0.0,
                wander_over_m: kind.wander_over_m.0.0,
            };
            if STEP_M.hypot(kind.strays_a_step()) >= PLATE_M {
                return refuse(
                    &format!("wheels[{index}].wander_over_m"),
                    "author more than 6.6 times wander_m, or a rut breaks where its pass strays",
                );
            }
            wheels.push(kind);
        }
        let mut ways = Vec::with_capacity(written.ways.len());
        for (index, way) in written.ways.into_iter().enumerate() {
            let passes = way.passes.0;
            if passes.len() != wheels.len() {
                return refuse(
                    &format!("ways[{index}].passes"),
                    "author one count for every kind in `wheels`, 0 for one that never went there",
                );
            }
            // Each draws three lines of its own ([`stray`]), whose number has 8 bits.
            if passes.iter().map(|&count| u32::from(count)).sum::<u32>() > 85 {
                return refuse(
                    &format!("ways[{index}].passes"),
                    "author 85 passes or fewer of all kinds together",
                );
            }
            if passes.iter().all(|&count| count == 0) {
                return refuse(
                    &format!("ways[{index}].passes"),
                    "author a pass of one kind or more, or drop the way",
                );
            }
            let farthest_m = went(&passes, &wheels)
                .map(Wheels::farthest_m)
                .fold(0.0, f32::max);
            let line = line(&way.points, 0.5 * world_size_m, farthest_m)
                .map_err(|fault| format!("{file}: ways[{index}].points{fault}"))?;
            ways.push(Way { passes, line });
        }
        Ok(Self { kpa, wheels, ways })
    }

    /// FIXTURE: one pass along each of `lines` that never strays, its ruts 0.35 m wide with their walls, 2.4 m
    /// apart and clear of fallen mud.
    #[cfg(test)]
    pub(super) fn fixture(lines: &[&[[f32; 2]]]) -> Self {
        let wheels = Wheels {
            tread_m: 0.15,
            wall_m: Vec2::new(0.1, 0.05),
            bars: (0, 0.0),
            fallen_m: 0.0,
            fallen_over_m: 6.0,
            closed: 0.8,
            gauge_m: 2.4,
            wander_m: 0.0,
            wander_over_m: 1.0,
        };
        let ways = (lines.iter())
            .map(|points| Way {
                passes: vec![1],
                line: line(points, f32::MAX, wheels.farthest_m()).expect("a fixture's line"),
            })
            .collect();
        Self {
            kpa: 200.0,
            wheels: vec![wheels],
            ways,
        }
    }

    /// Press every way's ruts into `stores`.
    pub(super) fn lay(&self, stores: &mut PrintStores) {
        let treads: Vec<ClearanceStamp> = (self.wheels.iter())
            .flat_map(|wheels| (-SLOPES..=SLOPES).map(|slope| wheels.tread(slope)))
            .collect();
        let crossing = |_: IVec2, _: [u8; 2]| -> f32 {
            unreachable!("at one pressure the mark nearer its sole is the deeper, so no two cross")
        };
        for (index, way) in self.ways.iter().enumerate() {
            for point in way.steps() {
                // Every pass strays its own way, and so does the mud in each of its two ruts.
                let mut drawn = 0;
                for (kind, wheels) in self.wheels.iter().enumerate() {
                    for _ in 0..way.passes[kind] {
                        let strayed = |along: f32| {
                            wheels.wander_m * stray(index, drawn, along / wheels.wander_over_m)
                        };
                        // The plate lies along the wheels' own path, which runs askew to the way.
                        let aside = strayed(point.along + 0.5 * STEP_M)
                            - strayed((point.along - 0.5 * STEP_M).max(0.0));
                        let heading = point.ahead * STEP_M + point.beside(aside) - point.at;
                        let middle_m = strayed(point.along);
                        for (rut, side) in [(1, -0.5), (2, 0.5)] {
                            let Some(Floor {
                                middle_m: high_m,
                                slope,
                            }) = wheels.floor(index, drawn + rut, point.along)
                            else {
                                continue; // The mud has closed the rut here.
                            };
                            let shoe = kind * SLOPES_EACH + usize::from((slope + SLOPES) as u8);
                            let entry = StampEntry::new(
                                Placement {
                                    datum: point.beside(middle_m + side * wheels.gauge_m),
                                    yaw: heading.x.atan2(heading.y),
                                    // The tread's own heights are over its lowest point, not its middle.
                                    lift: high_m + treads[shoe].datum_y(),
                                    tilt: Vec2::ZERO,
                                    shoe: u8::try_from(shoe).expect("`parse` bounds the kinds"),
                                    mirrored: false,
                                },
                                1.0,
                                self.kpa,
                            );
                            stores.stamp(&entry, &treads, &LAW, &crossing);
                        }
                        drawn += 3;
                    }
                }
            }
        }
    }
}

/// The kinds of `wheels` that went along a way with these `passes`.
fn went<'a>(passes: &'a [u8], wheels: &'a [Wheels]) -> impl Iterator<Item = &'a Wheels> {
    (wheels.iter().zip(passes)).filter_map(|(kind, &count)| (count > 0).then_some(kind))
}

impl Wheels {
    /// How far from its way a rut of a pass may lie, m.
    fn farthest_m(&self) -> f32 {
        0.5 * self.gauge_m + self.wander_m
    }

    /// The farthest a pass strays to a side over one [`STEP_M`], m, by the steepest of [`stray`].
    fn strays_a_step(&self) -> f32 {
        3.0 * self.wander_m * STEP_M / self.wander_over_m
    }

    /// The steepest a rut's floor climbs over one [`STEP_M`], m: [`stray`] goes from -1 to 1 along a smoothstep.
    fn steepest(&self) -> f32 {
        1.5 * self.fallen_m * STEP_M / self.fallen_over_m
    }

    /// How the floor of the rut numbered `line` of the way numbered `way` lies `along` m from its start; none where
    /// the mud has closed it.
    fn floor(&self, way: usize, line: u32, along: f32) -> Option<Floor> {
        let high_m = |along: f32| {
            let share = stray(way, line, along.max(0.0) / self.fallen_over_m);
            self.fallen_m * (0.5 + 0.5 * share)
        };
        let middle_m = high_m(along);
        (middle_m <= self.closed * self.fallen_m).then(|| {
            let climbs = high_m(along + 0.5 * STEP_M) - high_m(along - 0.5 * STEP_M);
            // A rut with no mud in it is level.
            let share = climbs / self.steepest().max(f32::MIN_POSITIVE);
            Floor {
                middle_m,
                slope: (share * f32::from(SLOPES)).round() as i8,
            }
        })
    }

    /// What presses the ruts: a floor, barred if a track pressed it, and a wall to either side. All of it climbs
    /// ahead by `slope` of [`SLOPES`] times the [`Self::steepest`], 0 at its middle.
    fn tread(&self, slope: i8) -> ClearanceStamp {
        let climbs = f32::from(slope) / f32::from(SLOPES) * self.steepest() / STEP_M;
        let floor = 0.5 * self.tread_m;
        let Vec2 { x: out, y: up } = self.wall_m;
        let (bars, high) = self.bars;
        // Half a bar long each, from a trough to the next crest or back. A whole number of bars to [`STEP_M`]
        // lets one pressing's run on in the next.
        let lengths = (PLATE_M * 2.0 * f32::from(bars)).ceil().max(1.0) as u32;
        let slice = |cut: u32| {
            let raised = if cut.is_multiple_of(2) { 0.0 } else { high };
            let from_middle = cut as f32 - 0.5 * lengths as f32;
            let z = if bars == 0 {
                PLATE_M * from_middle
            } else {
                from_middle / (2.0 * f32::from(bars))
            };
            [
                (-floor - out, up),
                (-floor, raised),
                (floor, raised),
                (floor + out, up),
            ]
            .map(|(x, y)| Vec3::new(x, y + climbs * z, z))
        };
        let triangles: Vec<[Vec3; 3]> = (0..lengths)
            .flat_map(|cut| {
                let (near, far) = (slice(cut), slice(cut + 1));
                (0..3).flat_map(move |side| {
                    let (a, b) = (near[side], near[side + 1]);
                    let (c, d) = (far[side + 1], far[side]);
                    [[a, b, c], [a, c, d]]
                })
            })
            .collect();
        let tread = stamp::bake(&triangles).expect("an admitted tread is wider than a print cell");
        ClearanceStamp::pooled(&tread, NEAR_TEXEL_M)
    }
}

impl Way {
    /// The places a tread is pressed at: one for every [`STEP_M`] that the rut farthest out goes or a little less,
    /// both ends among them.
    fn steps(&self) -> impl Iterator<Item = Point> {
        let length = self.line.last().expect("an admitted way has points").outer;
        let count = (length / STEP_M).ceil();
        let mut pieces = self.line.windows(2).peekable();
        (0..=count as u32).map(move |step| {
            let outer = length * (step as f32 / count);
            // The last piece takes the end, whatever the sum above rounds to.
            while pieces.len() > 1 && pieces.peek().is_some_and(|piece| piece[1].outer < outer) {
                pieces.next();
            }
            let piece = pieces.peek().expect("an admitted way has a piece");
            let share = (outer - piece[0].outer) / (piece[1].outer - piece[0].outer);
            Point {
                at: piece[0].at.lerp(piece[1].at, share),
                ahead: (piece[0].ahead.lerp(piece[1].ahead, share)).normalize(),
                along: piece[0].along + share * (piece[1].along - piece[0].along),
                outer,
            }
        })
    }
}

/// The line through `points`, whose ruts lie up to `farthest_m` to a side of it, or what is wrong with them, worded
/// to follow the field's name.
fn line(points: &[[f32; 2]], half_m: f32, farthest_m: f32) -> Result<Vec<Point>, String> {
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
    let mut line: Vec<Point> = Vec::with_capacity(points.len());
    for (index, &at) in points.iter().enumerate() {
        let before = pieces[index.saturating_sub(1)];
        let after = pieces[index.min(pieces.len() - 1)];
        let Some(ahead) = (before.0 + after.0).try_normalize() else {
            return Err(format!(
                "[{index}]: the way turns back on itself here; end it, or round the bend"
            ));
        };
        let mut point = Point {
            at,
            ahead,
            along: 0.0,
            outer: 0.0,
        };
        if let Some(last) = line.last() {
            let goes = |right_m: f32| last.beside(right_m).distance(point.beside(right_m));
            let outer = goes(-farthest_m).max(goes(farthest_m));
            point.along = last.along + before.1;
            point.outer = last.outer + outer;
        }
        line.push(point);
    }
    Ok(line)
}

/// The line numbered `line` of the way numbered `way`, `at` lengths along it, -1 to 1: smooth between a number
/// drawn at random for every whole length, the same in every match and on every client.
fn stray(way: usize, line: u32, at: f32) -> f32 {
    let drawn = |length: f32| {
        let key = ((way as u64) << 40) | (u64::from(line) << 32) | u64::from(length as u32);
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

    fn laid(ways: &Ways) -> PrintStores {
        let mut stores = PrintStores::new(SIZE_M, SIDE);
        ways.lay(&mut stores);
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

    /// EVERY KIND OF WHEELS PRESSES ITS OWN TREAD, as wide and as far apart as the file says of it, and a kind that
    /// never went along a way leaves nothing there. Fixture: the narrow wheels of the others on one way, wide ones on
    /// a gauge of 4 m on the other. Mutants: every kind pressed with the first one's treads; one kind's count read
    /// for another's.
    #[test]
    fn every_kind_of_wheels_presses_its_own_tread() {
        let mut ways = Ways::fixture(&[
            &[[-20.0, -10.0], [20.0, -10.0]],
            &[[-20.0, 10.0], [20.0, 10.0]],
        ]);
        ways.wheels.push(Wheels {
            tread_m: 0.7,
            gauge_m: 4.0,
            ..Ways::fixture(&[]).wheels.remove(0)
        });
        ways.ways[0].passes = vec![1, 0];
        ways.ways[1].passes = vec![0, 1];
        let across = marked(&laid(&ways), Some(0.0), None);
        // Marks from 1.025 to 1.375 m off the one line, and from 1.55 to 2.45 m off the other.
        let narrow = [-11.5, -11.25, -9.0, -8.75];
        let wide = [7.5, 7.75, 8.0, 8.25, 11.5, 11.75, 12.0, 12.25];
        assert_eq!(across, [&narrow[..], &wide[..]].concat());
    }

    /// A RUT'S WALL SLOPES TO THE GROUND ON BOTH SIDES, as the stores read it: a texel at the edge then holds
    /// how far in it lies, and the edge of a way askew to the texels does not jump with them. Mutants: a flat
    /// tread, a wall to one side, a wall lost as the tread is pooled to a texel.
    #[test]
    fn a_ruts_wall_slopes_on_both_sides() {
        let wheels = &Ways::fixture(&[]).wheels[0];
        let tread = wheels.tread(0);
        let slope = wheels.wall_m.y / wheels.wall_m.x;
        // DERIVED: the mean over a texel rounds the wall's foot by an eighth of one and its top by a quarter;
        // the bake is a cell coarse.
        let near = slope * (0.25 * NEAR_TEXEL_M + stamp::STAMP_CELL_M);
        for side in [-1.0, 1.0] {
            for step in 0..10_u8 {
                let out = wheels.wall_m.x * f32::from(step) / 10.0;
                let height = tread.height(side * (0.5 * wheels.tread_m + out), 0.0, false);
                assert!(
                    (height - slope * out).abs() <= near,
                    "{out} m up the wall of side {side}: {height} m over the floor"
                );
            }
        }
        assert!(tread.height(0.0, 0.0, false) < 1.0e-4, "the floor is flat");
    }

    /// A TRACK'S BARS RUN ON FROM ONE PRESSING TO THE NEXT, as the stores read them: where two treads a step apart
    /// lie over each other both hold the same bar, and a bar stands clear of the trough beside it. Mutants: a count
    /// of bars that is not whole over the step, bars that start at the tread's end, bars lost as the tread is
    /// pooled to a texel. Fixture: 6 bars to a metre, 20 mm high.
    #[test]
    fn a_tracks_bars_run_on_from_one_pressing_to_the_next() {
        let high = 0.02;
        let wheels = Wheels {
            bars: (6, high),
            ..Ways::fixture(&[]).wheels.remove(0)
        };
        let tread = wheels.tread(0);
        let bar_m = 1.0 / 6.0;
        for shared in 0..10_u8 {
            let z =
                0.5 * STEP_M + (f32::from(shared) / 9.0 - 0.5) * (PLATE_M - STEP_M - NEAR_TEXEL_M);
            let (here, next) = (
                tread.height(0.0, z, false),
                tread.height(0.0, z - STEP_M, false),
            );
            assert!(
                (here - next).abs() < 0.1 * high,
                "{z} m: {here} m and {next} m"
            );
        }
        let (crest, trough) = (
            tread.height(0.0, 0.0, false),
            tread.height(0.0, 0.5 * bar_m, false),
        );
        assert!(crest - trough > 0.5 * high, "{crest} m over {trough} m");
    }

    /// A RUT'S FLOOR RUNS ON AS IT CLIMBS: where one pressing ends the next begins as high, to a fortieth of the
    /// fallen mud, or a pool on it would end in a cut across the rut. The two ruts of a pass rise and fall apart,
    /// and one is closed in places. Mutants: a floor level under each pressing, a slope with its sign turned, one
    /// line for both ruts. Fixture: 50 mm of mud over 6 m.
    #[test]
    fn a_ruts_floor_runs_on_as_it_climbs() {
        let wheels = Wheels {
            fallen_m: 0.05,
            fallen_over_m: 6.0,
            ..Ways::fixture(&[]).wheels.remove(0)
        };
        let ends = |floor: Floor| {
            let tread = wheels.tread(floor.slope);
            // The middle of the rut, above the ground it is pressed from.
            [-0.5, 0.5]
                .map(|z| floor.middle_m + tread.datum_y() + tread.height(0.0, z * STEP_M, false))
        };
        let run = |line: u32| -> Vec<Option<[f32; 2]>> {
            (0..300)
                .map(|step| wheels.floor(0, line, step as f32 * STEP_M).map(ends))
                .collect()
        };
        let (left, right) = (run(1), run(2));
        for pair in left.windows(2) {
            if let [Some([_, ahead]), Some([behind, _])] = pair {
                assert!(
                    (ahead - behind).abs() < 0.05 / 40.0,
                    "{ahead} m, then {behind} m"
                );
            }
        }
        assert!(left.iter().any(Option::is_none), "closed in places");
        let apart =
            (left.iter().zip(&right)).filter(|(one, other)| one.is_some() != other.is_some());
        assert!(apart.count() > 0, "the two ruts close in different places");
    }

    /// THE PLAYED MAP'S RUTS ARE UNBROKEN: its file is admitted, and in every bend of its ways the rut
    /// farthest out, straying as fast as it may, moves less from one pressing to the next than the tread is long.
    /// And they bear more than a print that the ground's look takes for a tank's own, or they would lose their lumps.
    /// Mutants: a tread as long as the step, which leaves a gap at each pressing; the steps counted along the way,
    /// which leave one where a cart turns into a yard.
    #[test]
    fn the_shipped_ways_are_laid_without_a_gap() {
        let size_m = crate::map::tests::shipped_manifest().extent.world_size_m;
        let shipped = Ways::load(&crate::map::tests::shipped_assets(), size_m);
        assert!(!shipped.ways.is_empty());
        assert!(shipped.kpa > crate::terrain_blend::fresh_print_kpa());
        for (index, way) in shipped.ways.iter().enumerate() {
            let steps: Vec<Point> = way.steps().collect();
            for pair in steps.windows(2) {
                for wheels in went(&way.passes, &shipped.wheels) {
                    for right_m in [-wheels.farthest_m(), wheels.farthest_m()] {
                        let bent_m = pair[0].beside(right_m).distance(pair[1].beside(right_m));
                        let moved_m = bent_m.hypot(wheels.strays_a_step());
                        assert!(
                            moved_m < PLATE_M,
                            "way {index}, {} m along: a gap, {moved_m} m from the pressing before",
                            pair[1].along
                        );
                    }
                }
            }
        }
    }

    /// A PASS STRAYS, BUT NEVER FARTHER THAN ITS FILE SAYS, and no two passes stray alike: a road's ruts
    /// widen into a band and stay on the bed the map's drawing was checked for.
    #[test]
    fn a_pass_strays_within_its_bound_and_not_as_another_does() {
        let of = |way: usize, line: u32| -> Vec<f32> {
            (0..400).map(|k| stray(way, line, k as f32 * 0.1)).collect()
        };
        let passes = [of(0, 0), of(0, 3), of(1, 0)];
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
        let parse_of = |kpa: &str,
                        [bars, over_m, gauge_m, strays_over_m]: [&str; 4],
                        passes: &str,
                        points: &str| {
            let wheels = |bars: &str, over_m: &str, gauge_m: &str, strays_over_m: &str| {
                format!(
                    "(tread_m: (0.35, Taste(\"t\")), wall_m: ((0.12, 0.06), Taste(\"t\")), bars: ({bars}, Taste(\"t\")), \
                      fallen_m: (0.05, Taste(\"t\")), fallen_over_m: ({over_m}, Taste(\"t\")), closed: (0.8, Taste(\"t\")), \
                      gauge_m: ({gauge_m}, Taste(\"t\")), wander_m: (0.4, Taste(\"t\")), wander_over_m: ({strays_over_m}, Taste(\"t\")))"
                )
            };
            let text = format!(
                "(kpa: ({kpa}, StandIn(\"t\")), wheels: [{}, {}], \
                  ways: [(passes: ({passes}, Taste(\"t\")), points: [{points}])])",
                wheels("(0, 0.0)", "6.0", "2.4", "30.0"),
                wheels(bars, over_m, gauge_m, strays_over_m),
            );
            Ways::parse("ways.ron", &text, SIZE_M).map(|_| ())
        };
        let parse = |kpa: &str, passes: &str, points: &str| {
            parse_of(kpa, ["(6, 0.02)", "6.0", "2.4", "30.0"], passes, points)
        };
        let straight = "(-32.0, 0.0), (32.0, 0.0)";
        parse("255.0", "[0, 3]", straight).expect("a way from edge to edge");
        for (of, field) in [
            (["(8, 0.02)", "6.0", "2.4", "30.0"], "wheels[1].bars"),
            (["(6, 0.0)", "6.0", "2.4", "30.0"], "wheels[1].bars"),
            (["(0, 0.02)", "6.0", "2.4", "30.0"], "wheels[1].bars"),
            (["(6, 0.26)", "6.0", "2.4", "30.0"], "wheels[1].bars"),
            (
                ["(6, 0.02)", "1.5", "2.4", "30.0"],
                "wheels[1].fallen_over_m",
            ),
            (["(6, 0.02)", "6.0", "0.5", "30.0"], "wheels[1].gauge_m"),
            (
                ["(6, 0.02)", "6.0", "2.4", "2.6"],
                "wheels[1].wander_over_m",
            ),
        ] {
            let error = parse_of("255.0", of, "[1, 1]", straight).expect_err(field);
            assert!(
                error.contains("ways.ron") && error.contains(field),
                "{field}: {error}"
            );
        }
        for (kpa, passes, points, field) in [
            ("0.5", "[0, 3]", straight, "kpa"),
            ("256.0", "[0, 3]", straight, "kpa"),
            ("255.0", "[0, 0]", straight, "ways[0].passes"),
            ("255.0", "[3]", straight, "ways[0].passes"),
            ("255.0", "[80, 6]", straight, "ways[0].passes"),
            ("255.0", "[0, 3]", "", "ways[0].points"),
            ("255.0", "[0, 3]", "(0.0, 0.0)", "ways[0].points"),
            (
                "255.0",
                "[0, 3]",
                "(0.0, 0.0), (0.0, 0.0)",
                "ways[0].points[1]",
            ),
            (
                "255.0",
                "[0, 3]",
                "(0.0, 0.0), (NaN, 0.0)",
                "ways[0].points[1]",
            ),
            (
                "255.0",
                "[0, 3]",
                "(0.0, 0.0), (32.5, 0.0)",
                "ways[0].points[1]",
            ),
            (
                "255.0",
                "[0, 3]",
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
