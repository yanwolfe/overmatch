//! The cut's own parts: a cell, and a section closed as walls.

use super::super::tests::stem;
use super::*;

/// BARK GOES WITH THE CHUNK UNDER IT WHERE THE CUT LEANS: a cell is as much longer along its grain than
/// across it as the bake cut it. Mutant: the stretch left out, or taken the other way, which leaves one
/// chunk's bark on the next. Fixture: sites half a metre apart across the grain and one along it, cut
/// twice as long as wide, so they part on x + y / 2 = 1 / 2.
#[test]
fn a_cell_is_longer_along_its_grain_by_the_stretch() {
    let kind = stem();
    let trunk = Patch::default();
    let sheaths = Sheath::all(&[("trunk", &trunk, HeldBy::Cut)], &kind.asset, &kind.layout)
        .expect("a solid trunk");
    let cuts = [
        vec![[-0.25, 0.5, 0.0], [0.25, 1.5, 0.0]],
        vec![[0.0, 3.0, -0.25], [0.0, 3.0, 0.25]],
    ]
    .map(|sites| ElementCut {
        stretch: 2.0,
        sites,
    });
    let cells =
        Cells::resolve(&sheaths[0], &cuts, &kind.layout).expect("a site in each of its chunks");
    let &[(_, lower), (_, upper)] = &cells.lengths[0][..] else {
        panic!("two chunks");
    };
    for (at, own) in [([-0.4, 1.7, 0.0], true), ([0.1, 0.9, 0.0], false)] {
        let at = Vec3::from_array(at);
        assert_eq!(height(lower, at) > height(upper, at), own, "at {at}");
    }
}

/// A WALL IS CUT WHERE ITS LIMB FORKS: of a section with two prongs, what lies past a plane across them is
/// both, each closed by itself, and what lies before it the rest, with no wood twice or missing. Mutant:
/// a run joined to the end of the prong beside it, which spans the gap between them with wood.
#[test]
fn a_forked_section_is_cut_prong_by_prong() {
    let outline = [
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 2.0],
        [2.0, 2.0],
        [2.0, 1.0],
        [1.0, 1.0],
        [1.0, 2.0],
        [0.0, 2.0],
    ];
    let section = Section {
        normal: Vec3::Z,
        loops: vec![(outline.iter().map(|&[x, y]| (Vec3::new(x, y, 0.0), None))).collect()],
    };
    let across = Vec4::new(0.0, 1.0, 0.0, -1.5);
    for (plane, parts, m2) in [(across, 1, 4.0), (-across, 2, 1.0)] {
        let walls: Vec<Wall> = (within(section.clone(), &[plane]).into_iter())
            .flat_map(|section| section.walls([0, 1]))
            .collect();
        let mut drawn = 0.0;
        for wall in &walls {
            for corners in &wall.triangles {
                let [a, b, c] = corners.map(|v| wall.outline[v].0);
                drawn += (b - a).cross(c - a).dot(wall.normal) / 2.0;
            }
        }
        assert_eq!(walls.len(), parts, "under {plane}");
        assert!((drawn - m2).abs() < 1e-5, "{drawn} m², not {m2}");
    }
}

/// A WALL GOES ROUND A POCKET OF AIR: where a section's plane grazes a groove of the bark, a loop inside
/// another bounds air, and the walls fill what lies between the two. Mutant: a wall for each loop by itself,
/// which spans the pocket with wood.
#[test]
fn a_wall_leaves_a_pocket_bare() {
    let square = |half: f32| [[-half, -half], [half, -half], [half, half], [-half, half]];
    let outline = |corners: [[f32; 2]; 4]| -> Outline {
        (corners.iter().map(|&[x, y]| (Vec3::new(x, y, 0.0), None))).collect()
    };
    let mut pocket = square(0.5);
    pocket.reverse();
    let section = Section {
        normal: Vec3::Z,
        loops: vec![outline(square(1.0)), outline(pocket)],
    };
    let mut drawn = 0.0;
    for wall in section.walls([0, 1]) {
        for corners in &wall.triangles {
            let [a, b, c] = corners.map(|v| wall.outline[v].0);
            drawn += (b - a).cross(c - a).dot(wall.normal) / 2.0;
            let middle = (a + b + c) / 3.0;
            assert!(
                middle.abs().max_element() > 0.5,
                "wood in the pocket at {middle}"
            );
        }
    }
    assert!((drawn - 3.0).abs() < 1e-5, "{drawn} m², not 3");
}
