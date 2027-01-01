//! The half-size pieces a crushed chunk laid of units may leave, in the game's environment destruction
//! (game state only), view only: the parts of it that the bake cut and wrote into its construction's
//! dressing (`tools/src/construction/halves.rs`), checked as the map loads, and how one is drawn. How
//! many of them come out, and how they move, is small rubble's ([`super::crumbs`]).

use bevy::math::DVec3;
use serde::Deserialize;

use super::*;

/// The parts of asset chunk `chunk`, each its corners, construction metres.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HalvesFile {
    chunk: u32,
    parts: Vec<Vec<[f32; 3]>>,
}

/// Per law chunk, the parts of it that may come out of a crush whole.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Halves(Vec<Vec<Block>>);

impl Halves {
    /// For a construction whose chunks leave none.
    pub(super) fn none(layout: &Layout) -> Self {
        Self(vec![Vec::new(); layout.blocks.len()])
    }

    #[allow(dead_code, reason = "the small rubble that draws them lands next")]
    pub(super) fn of_chunk(&self, c: usize) -> &[Block] {
        &self.0[c]
    }

    /// `file`'s, for the construction laid out as `layout`. Refuses one that was not cut from these
    /// chunks: it names exactly those laid of units, in order, and each one's parts are solid, lie in
    /// it and hold no more than it does.
    pub(super) fn resolve(file: &[HalvesFile], layout: &Layout) -> Result<Self, String> {
        let mut halves = Self::none(layout);
        let laid = (0..layout.blocks.len()).filter(|&c| layout.laid_of_units(c));
        let named = file.iter().map(|row| row.chunk);
        if !(named.clone()).eq(laid.clone().map(|c| layout.chunks[c])) {
            return Err(format!(
                "halves name {} chunks, and {} are laid of units: {REBAKE}",
                named.count(),
                laid.count()
            ));
        }
        for (row, c) in file.iter().zip(laid) {
            let refuse = |what: &str| format!("halves of chunk {}: {what}: {REBAKE}", row.chunk);
            let whole = &layout.blocks[c];
            let mut volume = 0.0;
            for corners in &row.parts {
                let corners: Vec<Vec3> = corners.iter().map(|&p| Vec3::from_array(p)).collect();
                let within = |p: &Vec3| {
                    (whole.planes.iter()).all(|(n, o)| n.dot(*p) - o < CRACK_FACE_TOLERANCE_M)
                };
                if !corners.iter().all(within) {
                    return Err(refuse("a corner lies outside the chunk"));
                }
                let part = Block::hull(corners).ok_or_else(|| refuse("a part is not solid"))?;
                volume += volume_m3(&part);
                halves.0[c].push(part);
            }
            if volume > volume_m3(whole) {
                return Err(refuse("the parts hold more than the chunk"));
            }
        }
        Ok(halves)
    }
}

fn volume_m3(block: &Block) -> f64 {
    block.matter(DVec3::ZERO).volume
}

const REBAKE: &str = "bake again (`bake-constructions`)";

/// The mesh of `part`, cut from law chunk `c`, about `origin` (asset frame) and framed where it stood:
/// its element's hull where the cuts left that, its exposed matter elsewhere, every face plain. In the
/// vertex layout of every construction's mesh.
#[allow(dead_code, reason = "the small rubble that draws them lands next")]
pub(super) fn half_mesh(kind: &ConstructionKind, c: usize, part: &Block, origin: Vec3) -> Mesh {
    let e = usize::from(kind.layout.element_of[c]);
    let look = ElementLook::of(kind, e);
    let hull = &kind.layout.element_blocks[e].planes;
    let mut faces = Faces::default();
    // Zero, the tag of a face that reads no hole.
    let tag = 0.0;
    for (n, corners) in part.faces() {
        if hull.iter().any(|&plane| on_plane(plane, n, &corners)) {
            let tint = skin_tint(kind, e, n, &corners);
            faces.face(n, &corners, &look, origin, (tag, tint));
        } else {
            faces.cut(n, &corners, &look, origin, tag);
        }
    }
    faces.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::tests::{shipped_house, shipped_kinds};

    /// A CHUNK'S HALVES ARE PARTS OF IT, OR THE CONSTRUCTION IS REFUSED BEFORE PLAY. The dressing is a
    /// file of its own: read beside a construction baked anew, its parts would appear out of the wrong
    /// chunks, or a wall would leave more brick than it held. Mutants: the chunk's planes not read; the
    /// volumes not summed; a chunk without a row let through.
    #[test]
    fn halves_cut_from_other_chunks_are_refused() {
        let layout = &shipped_house().layout;
        let row = |chunk: u32, parts: Vec<Vec<[f32; 3]>>| HalvesFile { chunk, parts };
        let whole = |c: usize| (layout.blocks[c].points.iter().map(|p| p.to_array())).collect();
        let laid: Vec<usize> = (0..layout.blocks.len())
            .filter(|&c| layout.laid_of_units(c))
            .collect();
        let (first, second) = (laid[0], laid[1]);
        // Every chunk's rows, the first one's parts those given.
        let resolve = |parts: Vec<Vec<[f32; 3]>>| {
            let mut file: Vec<HalvesFile> = (laid.iter())
                .map(|&c| row(layout.chunks[c], Vec::new()))
                .collect();
            file[0].parts = parts;
            Halves::resolve(&file, layout).map(|halves| halves.of_chunk(first).len())
        };
        let flat = vec![layout.blocks[first].points[0].to_array(); 4];
        for (parts, error) in [
            (vec![whole(second)], "outside the chunk"),
            (vec![whole(first), whole(first)], "more than the chunk"),
            (vec![flat], "not solid"),
        ] {
            let refused = resolve(parts).expect_err(error);
            assert!(refused.contains(error), "{refused}");
        }
        assert_eq!(resolve(Vec::new()), Ok(0));
        assert!(Halves::resolve(&[], layout).is_err(), "no rows");
    }

    /// EVERY CHUNK A TRACK CAN BREAK HAS SOMETHING OF MIDDLE SIZE TO LEAVE, on every shipped
    /// construction whose chunks are large enough for one: between the whole pieces and the loose
    /// bricks there would else be nothing. Believable: a part is a tenth to all of a large chunk.
    #[test]
    fn a_large_chunk_leaves_parts_of_middle_size() {
        for kind in shipped_kinds() {
            let halves = &kind.dressing.halves;
            for (c, block) in kind.layout.blocks.iter().enumerate() {
                let volume = volume_m3(block);
                // Fixture: a cubic half metre of brick and up.
                if volume < 0.125 || !kind.layout.laid_of_units(c) {
                    continue;
                }
                let parts = halves.of_chunk(c);
                assert!(!parts.is_empty(), "{}: chunk {c}", kind.asset.id);
                for part in parts {
                    let size = (part.max - part.min).max_element();
                    assert!((0.2..0.9).contains(&size), "{}: {size} m", kind.asset.id);
                }
            }
        }
    }
}
