//! How the straw looks: one look for every map (`assets/terrain/tufts.ron`), what the played map's picture of
//! it stands for (`derived/straw.ron`), and the lanes that both shaders read them by.

use std::path::Path;

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use serde::Deserialize;

use super::table::Sort;
use crate::assets::require_text;
use crate::checked::{Amount, Finite, Fraction, Part, Positive, Share, Span, Tint};
use crate::map::{DRAW_AGAIN, derived_asset};
use crate::provenance::{Sourced, from_shipped_str};

/// Resolution: metres over which a bent strip straightens. A strip two pixels wide and forty high shows no
/// bend.
pub(super) const BENT_M: [f32; 2] = [12.0, 16.0];
/// Resolution: metres over which a tuft is drawn with ever fewer strips, down to [`FEW_STRIPS`]. Its strips
/// overlap by then.
pub(super) const FULL_M: [f32; 2] = [24.0, 36.0];
/// Resolution: the least strips that still make a tuft from any side.
pub(super) const FEW_STRIPS: u32 = 3;
/// Resolution: a strip is never narrower than this share of the picture's height, 2 pixels of the 810 lines
/// that LOW draws for a screen of 1,080: a narrower one breaks up and crawls.
const LEAST_WIDTH: f32 = 0.0025;
/// Resolution: metres that a full height stands for in a tuft's record, 8 mm a step.
pub(super) const TALLEST_M: u8 = 2;

const FILE: &str = "assets/terrain/tufts.ron";
const TEXT: &str = include_str!("../../assets/terrain/tufts.ron");

/// The look of straw, one for every map. What a number means stands beside it in the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Look {
    tall: Thinning,
    short: Thinning,
    shrinks: Sourced<Positive>,
    pub(super) bunches: Bunches,
    pub(super) lay: Lay,
    strips: Strips,
    mat: Mat,
    tones: Tones,
    hides_m: Sourced<Positive>,
    /// The last is under 1, so that none stands where soles have been everywhere.
    pressed: Sourced<(Share, Part)>,
}

/// THE LAW OF THINNING: which share of a place's tufts stands at a distance.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Thinning {
    whole_m: Sourced<Positive>,
    ends_m: Sourced<Span>,
    least: Sourced<Positive>,
}

impl Thinning {
    /// The share that stands at `off_m`. `straw.wesl`'s `standing` is this law.
    pub(super) fn standing(&self, off_m: f32) -> f32 {
        let (whole_m, Span { low, high, .. }) = (self.whole_m.0.0, self.ends_m.0);
        let ending = ((off_m - low) / (high - low)).clamp(0.0, 1.0);
        whole_m / off_m.max(whole_m) * (1.0 - ending)
    }

    /// How many of a pile's `count` tufts stand at `off_m`: those whose ranks the share has not fallen to.
    /// The ranks lie evenly from half a tuft up ([`super::table`]).
    pub(super) fn count(&self, count: u32, off_m: f32) -> u32 {
        (self.standing(off_m) * count as f32 - 0.5).ceil() as u32
    }

    fn lane(&self) -> Vec4 {
        let Span { low, high, .. } = self.ends_m.0;
        Vec4::new(self.whole_m.0.0, low, 1.0 / (high - low), self.least.0.0)
    }
}

/// Tall straw stands in bunches.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bunches {
    pub(super) reach_m: Sourced<Amount>,
    /// A tuft's height over its place's: at the rim, what the middle adds and what chance adds.
    height: Sourced<[Amount; 3]>,
}

impl Bunches {
    /// The height, over its place's, of a tuft that stands at `out` of its bunch's reach, 0 the middle, and
    /// that chance gives `lot`, 0 the least. Both lie evenly from 0 to 1, so at a half of each it is the mean.
    pub(super) fn gain(&self, out: f32, lot: f32) -> f32 {
        let [rim, middle, chance] = self.height.0.map(|gain| gain.0);
        rim + middle * (1.0 - out) + chance * lot
    }
}

/// The way whole places of straw lie.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lay {
    toward_deg: Sourced<Finite>,
    sways_deg: Sourced<Amount>,
    over_m: Sourced<Positive>,
}

impl Lay {
    /// The way it lies at world XZ `at`, in turns from +X toward +Z, 0..1.
    pub(super) fn turns(&self, at: Vec2) -> f32 {
        let along = at * (std::f32::consts::TAU / self.over_m.0.0);
        // The inner wave bends the outer one's fronts, so no stripe of one lay runs straight.
        let sway = (along.x + 2.0 * along.y.sin()).sin();
        ((self.toward_deg.0.0 + sway * self.sways_deg.0.0) / 360.0).rem_euclid(1.0)
    }
}

/// The strips a tuft is drawn with, each a few blades wide.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Strips {
    width_m: Sourced<Positive>,
    foot_m: Sourced<Positive>,
    /// Of [`FEW_STRIPS`].
    few_foot_m: Sourced<Positive>,
    foot_depth: Sourced<Amount>,
    uneven: Sourced<Span>,
    fan_deg: Sourced<Amount>,
    against: Sourced<Share>,
    lean: Sourced<Span>,
    upright_m: Sourced<Positive>,
    lies: Sourced<Amount>,
    strays: Sourced<Amount>,
    droop: Sourced<Share>,
    narrows: Sourced<Share>,
    round: Sourced<Share>,
}

/// Strips are rotted, dry or bleached, and all between: gains over the mean albedo of the ground they grow on.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tones {
    grey: Sourced<Tint>,
    dry: Sourced<Tint>,
    bleached: Sourced<Tint>,
    from: Sourced<Share>,
    ground: Sourced<Amount>,
    chance: Sourced<Amount>,
    foot: Sourced<Share>,
    dark_to: Sourced<Fraction>,
}

/// The dead grass between the tufts, matted, which the ground alone draws (`terrain_blend.wesl`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mat {
    wide_m: Sourced<Positive>,
    again_m: Sourced<Positive>,
    over_m: Sourced<Positive>,
    clump: Sourced<Amount>,
    tone: Sourced<Amount>,
    open: Sourced<Amount>,
    crevice: Sourced<Amount>,
    clears: Sourced<Span>,
    dark: Sourced<Share>,
    pale: Sourced<Positive>,
}

impl Look {
    pub(super) fn shipped() -> Self {
        Self::parse(FILE, TEXT).unwrap_or_else(|error| panic!("{error}"))
    }

    fn parse(file: &str, text: &str) -> Result<Self, String> {
        let look: Self = from_shipped_str(file, text)?;
        let Strips { uneven, lean, .. } = &look.strips;
        if uneven.0.low <= 0.0 {
            return Err(format!(
                "{file}: strips.uneven: gives a strip no height or less: write a first number above 0"
            ));
        }
        if lean.0.low < 0.0 {
            return Err(format!(
                "{file}: strips.lean: leans a strip out of its tuft's bounds: write a first number of 0 or more"
            ));
        }
        Ok(look)
    }

    pub(super) fn thinning(&self, sort: Sort) -> &Thinning {
        match sort {
            Sort::Tall => &self.tall,
            Sort::Short => &self.short,
        }
    }

    /// How far off, m, the last tuft of any sort stands.
    pub(super) fn farthest_m(&self) -> f32 {
        self.tall.ends_m.0.high.max(self.short.ends_m.0.high)
    }

    /// The lanes of this look on a map that `says` what its picture stands for, on ground of mean albedo
    /// `soil`, in a view that draws no tufts yet.
    pub(super) fn lanes(&self, says: &Says, soil: Vec3) -> StrawLanes {
        let (strips, mat, tones) = (&self.strips, &self.mat, &self.tones);
        let (uneven, lean) = (strips.uneven.0, strips.lean.0);
        let (first, last) = self.pressed.0;
        let [[straightens, straight], [fewer, few]] = [BENT_M, FULL_M];
        let short_m = says.short_m.0;
        let mut lanes = StrawLanes {
            tall: self.tall.lane(),
            short: self.short.lane(),
            chance: Vec4::new(tones.chance.0.0, self.shrinks.0.0, first.0, last.0),
            lean: Vec4::new(lean.low, lean.high, strips.lies.0.0, strips.strays.0.0),
            bend: Vec4::new(
                strips.upright_m.0.0,
                strips.round.0.0,
                strips.droop.0.0,
                strips.fan_deg.0.0.to_radians(),
            ),
            foot: Vec4::new(
                strips.foot_m.0.0,
                strips.few_foot_m.0.0,
                uneven.low,
                uneven.high,
            ),
            shape: Vec4::new(
                strips.against.0.0,
                strips.foot_depth.0.0,
                strips.narrows.0.0,
                tones.dark_to.0.0,
            ),
            strip: Vec4::new(strips.width_m.0.0, LEAST_WIDTH, self.hides_m.0.0, 0.0),
            detail: Vec4::new(straightens, straight, fewer, few),
            full: Vec4::new(
                says.tall_per_m2.0.0,
                says.tall_m.0.0 * self.bunches.gain(0.5, 0.5),
                says.short_per_m2.0.0,
                0.5 * (short_m.low + short_m.high),
            ),
            mat: Vec4::new(
                mat.wide_m.0.0.recip(),
                mat.again_m.0.0.recip(),
                mat.over_m.0.0.recip(),
                0.0,
            ),
            mat_counts: Vec4::new(mat.clump.0.0, mat.tone.0.0, mat.open.0.0, mat.crevice.0.0),
            mat_light: Vec4::new(
                mat.dark.0.0,
                mat.pale.0.0,
                mat.clears.0.low,
                mat.clears.0.high,
            ),
            ..default()
        };
        self.colour(&mut lanes, soil);
        lanes
    }

    /// Write the straw's colours on ground of mean albedo `soil` into `lanes`.
    pub(super) fn colour(&self, lanes: &mut StrawLanes, soil: Vec3) {
        let tones = &self.tones;
        lanes.grey = (tones.grey.0.0 * soil).extend(tones.foot.0.0);
        lanes.dry = (tones.dry.0.0 * soil).extend(tones.from.0.0);
        lanes.bleached = (tones.bleached.0.0 * soil).extend(tones.ground.0.0);
    }

    /// How far from its place (m) any part of a tuft `height_m` tall may reach.
    pub(super) fn reach_m(&self, height_m: f32) -> f32 {
        let strips = &self.strips;
        let leans = strips.lean.0.high + strips.lies.0.0 + strips.strays.0.0;
        let foot_m = strips.foot_m.0.0.max(strips.few_foot_m.0.0);
        height_m * strips.uneven.0.high * (1.0 + leans) + foot_m
    }
}

/// What the played map's picture of its straw ([`crate::terrain_blend::straw`]) stands for where a channel is
/// full. `scripts/map/build_map.py` writes both.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Says {
    pub(super) tall_per_m2: Sourced<Positive>,
    pub(super) tall_m: Sourced<Positive>,
    pub(super) short_per_m2: Sourced<Positive>,
    /// The least of the short tufts and the tallest.
    pub(super) short_m: Sourced<Span>,
}

impl Says {
    /// The played map's under the asset root `root`, whose tufts take the look `look`.
    pub(super) fn load(root: &Path, look: &Look) -> Self {
        let path = root.join(derived_asset("straw.ron"));
        let file = path.display().to_string();
        Self::parse(&file, &require_text(&path, DRAW_AGAIN), look)
            .unwrap_or_else(|error| panic!("{error}; {DRAW_AGAIN}"))
    }

    /// Four tufts for each: how the pricing (`scripts/perf/run-grass-pricing.sh`) tells what one costs.
    pub(super) fn fourfold(&mut self) {
        for per_m2 in [&mut self.tall_per_m2, &mut self.short_per_m2] {
            per_m2.0.0 *= 4.0;
        }
    }

    fn parse(file: &str, text: &str, look: &Look) -> Result<Self, String> {
        let says: Self = from_shipped_str(file, text)?;
        for (field, tallest_m) in [
            ("tall_m", says.tall_m.0.0 * look.bunches.gain(0.0, 1.0)),
            ("short_m", says.short_m.0.high),
        ] {
            if tallest_m > f32::from(TALLEST_M) {
                return Err(format!(
                    "{file}: {field}: makes tufts of {tallest_m} m, and none may be over {TALLEST_M} m: \
                     lessen the height in the drawing"
                ));
            }
        }
        Ok(says)
    }
}

/// What `straw.wesl` draws straw by, for the tufts and for the ground. What each lane means is said there, in a block
/// with the same lanes in the same order.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default)]
pub(crate) struct StrawLanes {
    pub(super) tall: Vec4,
    pub(super) short: Vec4,
    pub(super) grey: Vec4,
    pub(super) dry: Vec4,
    pub(super) bleached: Vec4,
    pub(super) chance: Vec4,
    pub(super) lean: Vec4,
    pub(super) bend: Vec4,
    pub(super) foot: Vec4,
    pub(super) shape: Vec4,
    pub(super) strip: Vec4,
    pub(super) detail: Vec4,
    pub(super) full: Vec4,
    pub(super) mat: Vec4,
    pub(super) mat_counts: Vec4,
    pub(super) mat_light: Vec4,
}

impl StrawLanes {
    /// Tell the ground whether the player's view draws tufts, or leaves them all for it to paint.
    pub(super) fn set_drawn(&mut self, drawn: bool) {
        self.strip.w = f32::from(u8::from(drawn));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::vfx::gpu_layout_tests::{shader, typed_lanes, wgsl_lanes};

    /// FIXTURE: what a map's picture stands for, where its tall straw is `tall_m` high on the mean and its
    /// tallest short tuft `short_m`.
    fn text(tall_m: f32, short_m: f32) -> String {
        format!(
            r#"(
                tall_per_m2: (6.0, Taste("fixture")),
                tall_m: ({tall_m:?}, Taste("fixture")),
                short_per_m2: (3.5, Taste("fixture")),
                short_m: ((0.13, {short_m:?}), Taste("fixture")),
            )"#
        )
    }

    /// FIXTURE: a map whose full channels stand for the numbers the shipped one's do.
    pub(crate) fn says() -> Says {
        from_shipped_str("straw.ron", &text(0.6, 0.22)).expect("a map's numbers")
    }

    /// THE PLAYED MAP'S STRAW IS ADMITTED: what the map's build wrote is what a client reads, under this look.
    /// Whoever builds the map or tunes the look relies on it: else no client starts on it. Mutant: a field of
    /// `Says` that `scripts/map/land/folder.py` does not write.
    #[test]
    fn the_shipped_maps_straw_is_admitted() {
        Says::load(&crate::map::tests::shipped_assets(), &Look::shipped());
    }

    /// A map whose straw is higher than a tuft's record can say is refused by the file and the field: drawn, it
    /// would be cut off at one height. Whoever draws a map relies on it. Mutant: the bunches' gain left out.
    #[test]
    fn straw_too_high_to_draw_is_refused_by_name() {
        let look = Look::shipped();
        let limit_m = f32::from(TALLEST_M);
        let tall_limit_m = limit_m / look.bunches.gain(0.0, 1.0);
        let highest = text(0.99 * tall_limit_m, 0.99 * limit_m);
        assert!(Says::parse("straw.ron", &highest, &look).is_ok());
        for (tall_m, short_m, field) in [
            (1.01 * tall_limit_m, 0.2, "straw.ron: tall_m:"),
            (0.5, 1.01 * limit_m, "straw.ron: short_m:"),
        ] {
            let refused = Says::parse("straw.ron", &text(tall_m, short_m), &look)
                .err()
                .unwrap_or_else(|| panic!("{field} is let through"));
            assert!(refused.starts_with(field), "{refused}");
        }
    }

    /// STRIPS THAT VANISH OR LEAVE THEIR TUFT are refused by the file and the field. Whoever tunes the straw relies
    /// on it: a strip of no height is not drawn, and one that leans back past the bounds a pile is culled by goes
    /// out at the view's edge. Mutant: either refusal left out.
    #[test]
    fn strips_that_vanish_or_leave_their_tuft_are_refused_by_name() {
        for (field, value) in [("uneven", "(0.0, 1.3)"), ("lean", "(-0.1, 1.3)")] {
            let row = format!("        {field}: ({value}, Taste(\"fixture\")),");
            let asked = format!("{field}:");
            let lines = TEXT.lines().map(|line| {
                let asked = line.trim_start().starts_with(&asked);
                if asked { row.as_str() } else { line }
            });
            let text = lines.collect::<Vec<_>>().join("\n");
            let refused = Look::parse("tufts.ron", &text).err();
            let refused = refused.unwrap_or_else(|| panic!("{field} is let through"));
            assert!(
                refused.starts_with(&format!("tufts.ron: strips.{field}:")),
                "{refused}"
            );
        }
    }

    /// The shader reads the lanes the game writes: nothing else holds the two declarations together. Mutant:
    /// two lanes swapped in the shader.
    #[test]
    fn the_shader_reads_the_straws_lanes() {
        let read = wgsl_lanes(&shader("straw.wesl"), "StrawLanes");
        assert_eq!(typed_lanes::<StrawLanes>(), read);
    }

    /// ONE LAW OF THINNING, TWO READERS, AND NO TUFT IN A RUT: the shader thins tufts out by the share this
    /// module counts a pile's by, and lays each of them flat where soles have been everywhere and none where
    /// none has. The player relies on it: tufts that still stand are left out of their batch and go all at
    /// once, or straw stands in a rut. Mutants: the end left out of the shader's law; its look at the soles
    /// turned round.
    #[test]
    fn the_shader_thins_and_presses_by_these_laws() {
        let look = Look::shipped();
        let far_m = 1.05 * look.tall.ends_m.0.high;
        let lanes = look.lanes(&says(), Vec3::ONE);
        let [tall, short, chance] = [lanes.tall, lanes.short, lanes.chance]
            .map(|lane| format!("vec4{:?}", <(f32, f32, f32, f32)>::from(lane)));
        let body = format!(
            "var straw = StrawLanes();
    straw.chance = {chance};
    for (var i = 0u; i < 64u; i++) {{
        let off = f32(i) / 63.0 * {far_m:?};
        let lot = chance(i);
        result[i] = vec4(standing({tall}, off), standing({short}, off),
            f32(pressed(straw, 0.0, lot)), f32(pressed(straw, 1.0, lot)));
    }}"
        );
        let values = crate::terrain_blend::relief_tests::evaluate(
            &shader("straw.wesl"),
            &body,
            &default(),
            1,
            &[0, 0],
            64,
        );
        for (i, [tall, short, bare, rut]) in values.as_chunks::<4>().0.iter().enumerate() {
            let off_m = i as f32 / 63.0 * far_m;
            for (thinning, drawn) in [(look.tall, tall), (look.short, short)] {
                let counted = thinning.standing(off_m);
                assert!(
                    (drawn - counted).abs() < 1e-5,
                    "{off_m} m: {drawn}, not {counted}"
                );
            }
            assert_eq!([*bare, *rut], [0.0, 1.0], "tuft {i}");
        }
    }

    /// NO TUFT COMES BACK AS THE EYE DRAWS AWAY, and none stands where its law ends: the share that stands
    /// only falls with distance, from all to none. The player relies on it: tufts that came back would be a
    /// ring that walks with the tank. Mutants: the fall over distance alone, which never ends; the end added
    /// to it where it should multiply.
    #[test]
    fn ever_fewer_tufts_stand_farther_off() {
        let look = Look::shipped();
        for thinning in [look.tall, look.short] {
            let ends_m = thinning.ends_m.0.high;
            let shares: Vec<f32> = (0..=100u8)
                .map(|step| thinning.standing(ends_m * f32::from(step) / 100.0))
                .collect();
            assert_eq!((shares[0], shares[100]), (1.0, 0.0));
            for pair in shares.windows(2) {
                assert!(pair[1] <= pair[0], "{} after {}", pair[1], pair[0]);
            }
        }
    }
}
