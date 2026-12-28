//! A picture painted from straight lines, for the label at the mouse. A [`Line`] is its two ends in
//! pixels, from the picture's top left corner.

use bevy::math::uvec2;
use bevy::prelude::*;

use crate::painting::{self, Ink, cover};

pub(super) type Line = [Vec2; 2];

/// Resolution: how many times down a row of pixels a shape's edges are met; across it they are exact.
const PER_ROW: usize = 4;

pub(super) struct Canvas {
    size: UVec2,
    inks: Vec<Ink>,
}

/// The corners of an outline, joined and closed.
pub(super) fn closed(corners: &[Vec2]) -> Vec<Line> {
    let next = corners.iter().cycle().skip(1);
    (corners.iter().zip(next))
        .map(|(&from, &to)| [from, to])
        .collect()
}

/// The edges of a bar from one place to another, cut off square at both.
pub(super) fn bar([from, to]: Line, wide: f32) -> Vec<Line> {
    let aside = (to - from).normalize_or_zero().perp() * wide / 2.0;
    closed(&[from + aside, to + aside, to - aside, from - aside])
}

impl Canvas {
    pub(super) fn new(size: UVec2, ground: Ink) -> Self {
        Self {
            size,
            inks: vec![ground; (size.x * size.y) as usize],
        }
    }

    pub(super) fn image(self) -> Image {
        painting::image(self.size, self.inks.into_iter())
    }

    /// Fill what `edges` close round, given in any order, all of them round it the same way.
    pub(super) fn fill(&mut self, edges: &[Line], srgb: Vec3, share: f32) {
        let (low, span) = self.reach(edges, 0.0);
        // How many more times the edges have gone round each pixel than round the one before it.
        let cells = span.x as usize + 2;
        let mut turns = vec![0.0; cells * span.y as usize];
        let per_row = PER_ROW as f32;
        let (left, top) = (low.x as f32, low.y as f32);
        let scan = |y: f32| {
            let line = ((y - top) * per_row - 0.5).ceil();
            line.clamp(0.0, span.y as f32 * per_row) as usize
        };
        for &[from, to] in edges {
            let (over, under, way) = if from.y < to.y {
                (from, to, 1.0)
            } else {
                (to, from, -1.0)
            };
            for line in scan(over.y)..scan(under.y) {
                let y = top + (line as f32 + 0.5) / per_row;
                let x = over.lerp(under, (y - over.y) / (under.y - over.y)).x - left;
                let x = x.clamp(0.0, span.x as f32);
                let cell = line / PER_ROW * cells + x as usize;
                turns[cell] += way * (1.0 - x.fract()) / per_row;
                turns[cell + 1] += way * x.fract() / per_row;
            }
        }
        for (y, row) in turns.chunks(cells).enumerate() {
            let mut round = 0.0_f32;
            for (x, turn) in row[..span.x as usize].iter().enumerate() {
                round += turn;
                let inside = round.abs().min(1.0);
                self.lay(low + uvec2(x as u32, y as u32), srgb, inside * share);
            }
        }
    }

    /// Draw `lines`, `wide` pixels wide with round ends, as one shape.
    pub(super) fn draw(&mut self, lines: &[Line], wide: f32, srgb: Vec3) {
        let (low, span) = self.reach(lines, wide);
        let mut covered = vec![0.0_f32; (span.x * span.y) as usize];
        for line @ &[from, to] in lines {
            let (first, own) = self.reach(std::slice::from_ref(line), wide);
            let run = to - from;
            // What the line reaches of a row, each way from where it crosses the row's middle.
            let aside = (wide / 2.0 + 0.5) * run.length() / run.y.abs();
            for y in first.y..first.y + own.y {
                let middle = from.x + (y as f32 + 0.5 - from.y) * run.x / run.y;
                // A level line crosses no row: its numbers are infinite or none, which `max` and `min`
                // pass over, and all it reaches of the row is looked at.
                let (start, end) = (first.x as f32, (first.x + own.x) as f32);
                let start = (middle - aside).floor().max(start) as u32;
                let end = (middle + aside).ceil().min(end) as u32;
                for x in start..end {
                    let at = vec2(x as f32, y as f32) + 0.5 - from;
                    let along = at.dot(run) / run.length_squared().max(f32::MIN_POSITIVE);
                    let off = at.distance(run * along.clamp(0.0, 1.0));
                    let cell = &mut covered[((y - low.y) * span.x + x - low.x) as usize];
                    *cell = cell.max(cover(off - wide / 2.0));
                }
            }
        }
        for (nth, &share) in covered.iter().enumerate() {
            let nth = nth as u32;
            self.lay(low + uvec2(nth % span.x, nth / span.x), srgb, share);
        }
    }

    fn lay(&mut self, at: UVec2, srgb: Vec3, share: f32) {
        let ink = &mut self.inks[(at.y * self.size.x + at.x) as usize];
        *ink = ink.under(srgb, share);
    }

    /// The first pixel that `lines`, each `wide`, may touch, and how many from it on, to the right and down.
    fn reach(&self, lines: &[Line], wide: f32) -> (UVec2, UVec2) {
        let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for &end in lines.iter().flatten() {
            (low, high) = (low.min(end), high.max(end));
        }
        let size = self.size.as_vec2();
        let within = |place: Vec2| place.clamp(Vec2::ZERO, size).as_uvec2();
        let aside = if wide > 0.0 { wide / 2.0 + 0.5 } else { 0.0 };
        let (low, high) = (within((low - aside).floor()), within((high + aside).ceil()));
        (low, high.saturating_sub(low))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Vec3 = Vec3::ONE;

    /// How much of a picture of `size` is covered, pixels, by `paint` in white on black.
    fn covered(size: UVec2, paint: impl FnOnce(&mut Canvas)) -> f32 {
        let mut canvas = Canvas::new(size, Ink::CLEAR.under(Vec3::ZERO, 1.0));
        paint(&mut canvas);
        let image = canvas.image();
        let bytes = image.data.expect("a painted picture has its pixels");
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| f32::from(pixel[0]) / 255.0)
            .sum()
    }

    /// The cut's edges come triangle by triangle, in no order, and a plate reaches past the picture on any
    /// side: the shape is filled whole, once, and nothing beside it is. The player reads a plate's
    /// thickness off it. Mutants: a fill that needs its edges in order, one that drops an edge left of or
    /// over the picture, one that counts an overlap twice.
    #[test]
    fn a_shape_is_filled_whole_whatever_the_order_of_its_edges() {
        let size = uvec2(40, 30);
        let area = |corners: &[Vec2]| {
            let mut edges = closed(corners);
            edges.reverse();
            edges.swap(0, 2);
            covered(size, |canvas| canvas.fill(&edges, WHITE, 1.0))
        };
        let near = |filled: f32, expected: f32| {
            assert!(
                (filled - expected).abs() < 0.02 * expected,
                "{filled}, not {expected}"
            );
        };
        let square = |low: Vec2, high: Vec2| [low, vec2(high.x, low.y), high, vec2(low.x, high.y)];
        near(
            area(&square(vec2(10.25, 5.5), vec2(20.75, 15.0))),
            10.5 * 9.5,
        );
        // A quarter turned, half as large as the square round it.
        near(
            area(&[
                vec2(20.0, 5.0),
                vec2(30.0, 15.0),
                vec2(20.0, 25.0),
                vec2(10.0, 15.0),
            ]),
            200.0,
        );
        // Past the left and the upper edge, and past all of them.
        near(area(&square(vec2(-50.0, -50.0), vec2(10.0, 10.0))), 100.0);
        near(area(&square(vec2(-50.0, -50.0), vec2(90.0, 90.0))), 1200.0);
        let outside = area(&square(vec2(50.0, 5.0), vec2(60.0, 10.0)));
        assert_eq!(outside, 0.0);
        // Two shells of one plate that overlap.
        let twice = covered(size, |canvas| {
            let both = [
                square(vec2(5.0, 5.0), vec2(15.0, 15.0)),
                square(vec2(10.0, 5.0), vec2(20.0, 15.0)),
            ];
            let edges: Vec<Line> = both.iter().flat_map(|corners| closed(corners)).collect();
            canvas.fill(&edges, WHITE, 1.0);
        });
        near(twice, 150.0);
    }

    /// An outline of many short lines is as strong as one long line, in any direction: a rounded plate's
    /// edge reads like a flat one's. Mutants: lines laid one over the other, a row's reach cut short.
    #[test]
    fn a_line_in_pieces_is_drawn_like_the_whole() {
        let size = uvec2(40, 30);
        for to in [
            vec2(35.0, 5.0),
            vec2(5.0, 25.0),
            vec2(35.0, 25.0),
            vec2(30.0, 7.5),
        ] {
            let from = vec2(5.0, 5.0);
            let pieces: Vec<Line> = (0..100_u8)
                .map(|nth| [nth, nth + 1].map(|end| from.lerp(to, f32::from(end) / 100.0)))
                .collect();
            let whole = covered(size, |canvas| canvas.draw(&[[from, to]], 2.0, WHITE));
            let pieces = covered(size, |canvas| canvas.draw(&pieces, 2.0, WHITE));
            let long = from.distance(to) * 2.0;
            assert!(
                (whole - long).abs() < 0.15 * long,
                "{to}: {whole}, not {long}"
            );
            assert!(
                (pieces - whole).abs() < 0.03 * whole,
                "{to}: {pieces}, not {whole}"
            );
        }
    }
}
