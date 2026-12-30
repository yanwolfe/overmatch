//! The cut in the label at the mouse: the armour sliced upright along the line of sight. The look comes
//! in from the left, up is up, and where it goes into the steel stays in one place of the picture, at one
//! scale for every plate, so two plates can be compared by eye.

use bevy::prelude::*;

use super::canvas::{Canvas, Line, bar};
use super::label::Reading;
use super::look::CutLook;
use super::plates::{Plate, Plates};
use crate::ballistics::Shape;
use crate::painting::Ink;

/// The cut through those of `plates` that are `there`, where `reading` was taken, for a screen of `scale` pixels to
/// a UI pixel.
pub(super) fn picture(
    plates: &Plates,
    reading: &Reading,
    there: impl Fn(&Plate) -> bool,
    look: &CutLook,
    scale: f32,
) -> Image {
    let cut = Cut::along(reading);
    let (at, metre) = (look.at_px.0.0 * scale, look.px_per_metre.0.0 * scale);
    let place = |off: Vec2| at + vec2(off.x, -off.y) * metre;
    let size = (look.size_px.0.0 * scale).round().as_uvec2();
    let ground = look.ground.0.channels();
    let mut canvas = Canvas::new(size, Ink::CLEAR.under(ground, 1.0));
    let edges =
        |shape: &Shape| -> Vec<Line> { (cut.edges(shape).map(|edge| edge.map(place))).collect() };
    for air in &plates.air {
        canvas.fill(&edges(air.shape()), look.air.0.channels(), 1.0);
    }
    let others = (plates.steel.iter().enumerate())
        .filter(|&(nth, plate)| nth != reading.plate && there(plate))
        .map(|(nth, _)| nth);
    // The one pointed at goes over what it touches.
    for nth in others.chain([reading.plate]) {
        let edges = edges(plates.steel[nth].shape());
        let steel = if nth == reading.plate {
            look.pointed.0
        } else {
            look.others.0
        };
        canvas.fill(&edges, steel.channels(), 1.0);
        canvas.draw(&edges, look.edge_px.0.0 * scale, ground);
    }
    let along = |metres: f32| place(cut.flat(*reading.sight.direction) * metres);
    let sight = look.sight.0.channels();
    let past = size.as_vec2().length() / metre;
    let whole = bar([along(-past), along(past)], look.sight_px.0.0 * scale);
    canvas.fill(&whole, sight, look.sight_share.0.0);
    let (wide, rim) = (look.in_steel_px.0.0, look.rim_px.0.0);
    let mut in_steel = |(enters, leaves): (f32, f32), colour: Vec3| {
        let steel = [along(enters), along(leaves)];
        canvas.fill(&bar(steel, (wide + 2.0 * rim) * scale), ground, 1.0);
        canvas.fill(&bar(steel, wide * scale), colour, 1.0);
    };
    for &piece in reading.way.iter().flat_map(|way| &way.steel) {
        in_steel(piece, look.sight_further.0.channels());
    }
    in_steel((0.0, reading.seen), sight);
    canvas.image()
}

/// The upright plane through a line.
struct Cut {
    /// A place in it.
    at: Vec3,
    /// Level in it, the way the line goes.
    across: Vec3,
    /// Off it.
    aside: Vec3,
}

impl Cut {
    /// The stand turns a tank and never tips it, so up is the tank's own.
    fn along(reading: &Reading) -> Self {
        let sight = reading.sight;
        let level = sight.direction.with_y(0.0).try_normalize();
        let across = level.unwrap_or(reading.ahead);
        Self {
            at: sight.origin,
            across,
            aside: across.cross(Vec3::Y),
        }
    }

    /// How far across and up `off` goes.
    fn flat(&self, off: Vec3) -> Vec2 {
        vec2(off.dot(self.across), off.y)
    }

    /// What the plane cuts of a shape's surface, a line for each triangle it passes, all the same way
    /// round what is in it.
    fn edges(&self, shape: &Shape) -> impl Iterator<Item = Line> {
        shape.triangles().filter_map(|corners| {
            let off = corners.map(|corner| (corner - self.at).dot(self.aside));
            // Two triangles find the same place on the edge they share, since both go by it from its end
            // on this side.
            let met = |near: usize, far: usize| {
                let share = off[near] / (off[near] - off[far]);
                self.flat(corners[near].lerp(corners[far], share) - self.at)
            };
            let (mut goes, mut comes) = (None, None);
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                match (off[from] >= 0.0, off[to] >= 0.0) {
                    (true, false) => goes = Some(met(from, to)),
                    (false, true) => comes = Some(met(to, from)),
                    (true, true) | (false, false) => {}
                }
            }
            Some([goes?, comes?])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::look;
    use super::super::plates::slab;
    use super::*;

    /// The plate in the picture is as thick as the label's number says, at the scale the file states, and
    /// the plate behind it stands as far off as it does: the player compares two plates by eye. Fixture: a
    /// 0.1 m plate, another 0.1 m behind it, a level look at the face and one at 45 degrees from the side,
    /// on a screen of one pixel to a UI pixel and of two. Mutants: the plane laid across the line, the
    /// screen's scale left out, the plates' colours swapped.
    #[test]
    fn the_cut_shows_each_plate_as_thick_as_a_round_finds_it() {
        let look = &look::get().cut;
        let plates = Plates {
            steel: vec![
                slab(vec3(4.0, 4.0, 0.1), Vec3::ZERO),
                slab(vec3(4.0, 4.0, 0.1), vec3(0.0, 0.0, -0.2)),
            ],
            air: Vec::new(),
        };
        let on_the_face = vec3(0.1, 0.1, 0.05);
        for (from, seen) in [
            (vec3(0.1, 0.1, 3.0), 0.1),
            (vec3(3.05, 0.1, 3.0), 0.1 * 2.0_f32.sqrt()),
        ] {
            let reading = Reading {
                plate: 0,
                sight: Ray3d::new(on_the_face, Dir3::new(on_the_face - from).unwrap()),
                ahead: Vec3::NEG_Z,
                plain: 0.1,
                seen,
                way: None,
            };
            for scale in [1.0, 2.0] {
                let image = picture(&plates, &reading, |_| true, look, scale);
                let (width, bytes) = (image.width() as usize, image.data.unwrap());
                // A row well over the line of sight.
                let row = (4.0 * scale) as usize * width;
                let pixels = &bytes.as_chunks::<4>().0[row..row + width];
                let steel = |colour: crate::tank_surface::Srgb| {
                    let colour = (colour.channels() * 255.0)
                        .to_array()
                        .map(|part| part.round() as u8);
                    let of: Vec<usize> = (0..width).filter(|&x| pixels[x][..3] == colour).collect();
                    (of[0], of.len())
                };
                let ((first, wide), (behind, _)) = (steel(look.pointed.0), steel(look.others.0));
                let metre = look.px_per_metre.0.0 * scale;
                let near = |pixels: usize, metres: f32| {
                    let off = pixels as f32 - metres * metre;
                    // The dark edges take a pixel or two.
                    assert!(
                        off.abs() < 3.0 * scale,
                        "{pixels} pixels for {metres} m at {scale}"
                    );
                };
                near(wide, seen);
                near(behind - first, 2.0 * seen);
            }
        }
    }
}
