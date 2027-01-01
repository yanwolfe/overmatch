//! The half-size pieces a crushed chunk of bricks may leave, in the game's environment destruction
//! (view only): up to four convex parts of it, cut apart and trimmed by planes, which the bake writes
//! into the construction's `<id>.dressing.ron`. `overmatch::construction` draws and moves them, and
//! refuses a file whose parts do not lie in their chunk.
//!
//! How a part looks is data ([`FILE`]); nothing here says how strong anything is.

use std::fmt::Write as _;
use std::sync::LazyLock;

use glam::DVec3;
use overmatch::construction::schema;
use serde::Deserialize;

use super::canon3;
use super::fracture::{self, Stream, positive};
use super::geom::Polyhedron;
use super::spec::{Choice, Construction, Shipped};

/// The shipped table, under the repository root.
const FILE: &str = "tools/halves.ron";

/// How a chunk is cut; [`FILE`] says what each is for.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cutting {
    whole_m3: Choice<f64>,
    least_m3: Choice<f64>,
    longest_m: Choice<(f64, f64)>,
    wander: Choice<f64>,
    lean: Choice<f64>,
    off_middle: Choice<f64>,
    knocked: Choice<(f64, f64)>,
}

static CUTTING: LazyLock<Cutting> = LazyLock::new(|| {
    let _shipped = Shipped::enter();
    parse(include_str!("../../halves.ron")).unwrap_or_else(|err| panic!("{FILE}: {err}"))
});

fn parse(text: &str) -> Result<Cutting, String> {
    let cutting: Cutting = ron::from_str(text).map_err(|err| err.to_string())?;
    for (field, value) in [
        ("whole_m3", &cutting.whole_m3),
        ("least_m3", &cutting.least_m3),
        ("wander", &cutting.wander),
        ("lean", &cutting.lean),
        ("off_middle", &cutting.off_middle),
    ] {
        value.check(field)?;
        positive(field, value.0)?;
    }
    for (field, range) in [
        ("longest_m", &cutting.longest_m),
        ("knocked", &cutting.knocked),
    ] {
        range.check(field)?;
        let (lo, hi) = range.0;
        positive(field, lo)?;
        positive(field, hi)?;
        if lo > hi {
            return Err(format!("{field}: state its lesser end first"));
        }
    }
    Ok(cutting)
}

/// How many times a chunk is cut in two, at most: into four.
const CUTS: usize = 2;

/// The ways in a wall's plane a part is measured: a turn of 15 degrees apart, by sums and roots alone
/// ([`super::geom`]).
const WAYS: usize = 12;

/// The plane a chunk's wall stands in, and the way through it.
struct Wall {
    ways: [DVec3; WAYS],
    depth: DVec3,
}

impl Wall {
    /// Of a wall along level unit `run`.
    fn along(run: DVec3) -> Self {
        let (six, two) = (6.0_f64.sqrt(), 2.0_f64.sqrt());
        let (cos, sin) = ((six + two) / 4.0, (six - two) / 4.0);
        let mut way = (1.0, 0.0);
        let ways = std::array::from_fn(|_| {
            let (x, y) = way;
            way = (x * cos - y * sin, x * sin + y * cos);
            run * x + DVec3::Y * y
        });
        Self {
            ways,
            depth: run.cross(DVec3::Y),
        }
    }
}

fn length(solid: &Polyhedron, way: DVec3) -> f64 {
    let (lo, hi) = solid.extent(way);
    hi - lo
}

impl Cutting {
    /// The parts `chunk` may leave, of a wall along level unit `run`.
    fn parts(&self, chunk: &Polyhedron, run: DVec3, draw: &mut Stream) -> Vec<Polyhedron> {
        let wall = Wall::along(run);
        let mut parts = vec![chunk.clone()];
        for _ in 0..CUTS {
            parts = (parts.into_iter())
                .flat_map(|part| {
                    if part.volume() > self.whole_m3.0 {
                        self.halved(&part, &wall, draw)
                    } else {
                        vec![part]
                    }
                })
                .collect();
        }
        (parts.iter())
            .filter_map(|part| self.trimmed(part, &wall, draw))
            .filter(|part| part.volume() >= self.least_m3.0)
            .collect()
    }

    /// `part` cut across its longest way, near its middle.
    fn halved(&self, part: &Polyhedron, wall: &Wall, draw: &mut Stream) -> Vec<Polyhedron> {
        let longest = (0..WAYS)
            .max_by(|&a, &b| length(part, wall.ways[a]).total_cmp(&length(part, wall.ways[b])))
            .expect("a wall has ways");
        // A quarter turn on, the sign of which is no matter.
        let aside = wall.ways[(longest + WAYS / 2) % WAYS];
        let mut about = |most: f64| (2.0 * draw.unit() - 1.0) * most;
        let way =
            wall.ways[longest] + aside * about(self.wander.0) + wall.depth * about(self.lean.0);
        let way = way.normalize();
        let at = way.dot(part.centroid()) + about(self.off_middle.0) * length(part, way);
        let (a, b) = part.split(way, at);
        a.into_iter().chain(b).collect()
    }

    /// `part` with its tips snapped off and a corner knocked in; `None` where that leaves nothing.
    fn trimmed(&self, part: &Polyhedron, wall: &Wall, draw: &mut Stream) -> Option<Polyhedron> {
        let mut between = |(lo, hi): (f64, f64)| lo + (hi - lo) * draw.unit();
        let mut part = part.clone();
        let level = (wall.ways.iter().step_by(2)).map(|&way| (way, wall.depth * self.lean.0));
        for (way, lean) in level.chain([(wall.depth, DVec3::ZERO)]) {
            let over = length(&part, way) - between(self.longest_m.0);
            let (lean, end) = (lean * between((-1.0, 1.0)), between((-1.0, 1.0)).signum());
            if over > 0.0 {
                let way = (way + lean).normalize() * end;
                part = part.clip(way, part.extent(way).1 - over)?;
            }
        }
        let corner = DVec3::from_array(std::array::from_fn(|_| between((-1.0, 1.0))));
        let corner = corner.normalize_or(wall.depth);
        let middle = corner.dot(part.centroid());
        let reach = part.extent(corner).1 - middle;
        part.clip(corner, middle + reach * between(self.knocked.0))
    }
}

/// The canonical text of `construction`'s dressing, baked from the spec file `spec`: bare, and the
/// halves of each chunk laid of units, in chunk order. `None` for a construction that holds none, whose
/// dressing is its author's.
pub(super) fn dressing(construction: &Construction, spec: &str) -> Result<Option<String>, String> {
    let mut rows = String::new();
    let mut c = 0;
    for piece in &construction.pieces {
        let chunks = fracture::chunks(piece, &construction.id)?;
        let first = c;
        c += chunks.len();
        if !schema::laid_of_units(&piece.material)? {
            continue;
        }
        let run = DVec3::new(piece.run.x, 0.0, piece.run.y);
        for (k, chunk) in chunks.iter().enumerate() {
            let c = (first + k).to_string();
            let mut draw = Stream::new(&[&construction.id, "halves", &c]);
            write!(rows, "        (chunk: {c}, parts: [").expect("a string takes text");
            for part in CUTTING.parts(chunk, run, &mut draw) {
                rows.push('[');
                for corner in &part.corners {
                    let [x, y, z] = canon3(*corner);
                    write!(rows, "({x},{y},{z}),").expect("a string takes text");
                }
                rows.push_str("],");
            }
            rows.push_str("]),\n");
        }
    }
    Ok((!rows.is_empty()).then(|| {
        format!(
            "// Written by the construction bake (`tools/`, `bake-constructions`) from `{spec}` and \
             `{FILE}`.\n\
             // Do not edit: change the spec or the bake and bake again.\n\
             // View dressing: `construction::view::Dressing`.\n\
             (\n    skin: None,\n    crown: Bare,\n    halves: [\n{rows}    ],\n)\n"
        )
    }))
}
