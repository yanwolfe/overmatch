use bevy::math::Vec3;

use super::*;
use crate::construction::schema::SurfaceFrame;

/// Fixture: half the slab's length along x, height along y and width along z, m.
const HALF: DVec3 = DVec3::new(0.4, 0.125, 0.3);

fn slab() -> Block {
    Block::cuboid(-HALF.as_vec3(), HALF.as_vec3())
}

/// Fixture: the slab with its top drawn in and to one side, so no face but its bed and its top
/// lies across an axis.
fn leaning() -> Block {
    let h = HALF.as_vec3();
    let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
    let bed = corners.map(|(x, z)| Vec3::new(x * h.x, -h.y, z * h.z));
    let top = corners.map(|(x, z)| Vec3::new(x * 0.8 * h.x + 0.05, h.y, z * 0.9 * h.z));
    Block::hull([bed, top].concat()).expect("a leaning slab is a solid")
}

fn brick() -> Material {
    Material::shipped("Brick", SurfaceFrame::Upright)
}

/// [`brick`] laid in a mortar that holds a slab across its own rests, and slides sooner than it opens.
fn strong_brick() -> Material {
    Material {
        seam: crate::construction::tests::STRONG_MORTAR,
        ..brick()
    }
}

fn sections(block: &Block) -> Sections {
    Sections::of(block, DQuat::IDENTITY).expect("a slab's sections are no slivers")
}

/// A line contact across the slab's width at `x` on its bed (`up` false) or its top, pushing it
/// with `force` N between its two ends.
fn line(x: f64, up: bool, force: f64) -> Contact {
    let side = if up { 1.0 } else { -1.0 };
    let points = [-1.0, 1.0].map(|z| Point {
        at: DVec3::new(x, side * HALF.y, z * HALF.z),
        out: DVec3::Y * side,
        force: DVec3::Y * (-side * force / 2.0),
    });
    Contact::of(&points).expect("a pushing line")
}

/// The bed's four corner points returning `loads`, each `(x, z, N)` pressing down, shared so that
/// their resultant stands under the loads'.
fn bed(loads: &[(f64, f64, f64)]) -> Vec<Point> {
    [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
        .map(|(cx, cz): (f64, f64)| {
            let share = |x: f64, z: f64| (1.0 + cx * x / HALF.x) * (1.0 + cz * z / HALF.z) / 4.0;
            Point {
                at: DVec3::new(cx * HALF.x, -HALF.y, cz * HALF.z),
                out: DVec3::NEG_Y,
                force: DVec3::Y * loads.iter().map(|&(x, z, n)| n * share(x, z)).sum::<f64>(),
            }
        })
        .to_vec()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4 * b.abs()
}

/// The two parts a plane makes of a block are the block, and the face it cuts is how fast the
/// parts trade volume as it moves: the statics of a section reads both. Mutants: a part's fan wound
/// the other way, or the cut's corners out of order.
#[test]
fn a_plane_parts_a_block_into_all_its_matter_across_the_face_it_cuts() {
    let block = leaning();
    let at = DVec3::new(0.07, 0.02, -0.04);
    let whole = block.matter(at);
    for normal in [DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(0.5, -0.7, 0.4)] {
        let normal = normal.normalize();
        let [past, before] = [normal, -normal].map(|n| block.past(at, n));
        assert!(close(past.volume + before.volume, whole.volume));
        assert!((past.first + before.first).abs_diff_eq(whole.first, 1e-9));
        assert!((past.second + before.second).abs_diff_eq(whole.second, 1e-9));
        // Resolution of the difference: a millimetre either way.
        let step = 1e-3;
        let volume = |s: f64| block.past(at + normal * s, normal).volume;
        let face = block.cross_section(at.as_vec3(), normal.as_vec3());
        let (area, _) = polygon(&face, normal);
        let traded = (volume(-step) - volume(step)) / (2.0 * step);
        assert!(
            (area - traded).abs() < 1e-3 * area,
            "{area} against {traded}"
        );
    }
    assert!(
        block.cross_section(Vec3::Y, Vec3::Y).is_empty(),
        "a plane clear of it"
    );
}

/// A slab bridging two rests is asked for the beam's load at its press, `P L / 4` over the
/// section's modulus (DERIVED, simple bending): what a tank's press on a bridging chunk rests on.
/// Mutant: the plane's own press counted on one side, or the section read elsewhere.
#[test]
fn a_bridging_slab_is_asked_for_the_beams_bending_at_its_press() {
    let (block, brick) = (slab(), brick());
    let (load, span) = (20e3, 0.7);
    let contacts = [
        line(0.0, true, load),
        line(-span / 2.0, false, load / 2.0),
        line(span / 2.0, false, load / 2.0),
    ];
    let asked = sections(&block).overload(&block, &brick, DVec3::ZERO, &contacts);
    let modulus = 2.0 * HALF.z * (2.0 * HALF.y).powi(2) / 6.0;
    let beam = load * span / 4.0 / modulus / f64::from(brick.seam.bending);
    assert!(close(asked, beam), "{asked} against the beam's {beam}");
}

/// What a press may be returned is the beam's load at its strength, less what the slab's own weight
/// asks there, however light or heavy the press (DERIVED, simple bending): `debris::press` bounds a
/// yielding chunk's presses with it. Fixture: rests so near that the slab's weight bends it most
/// across its width, where the press adds nothing, so that section is the worst until the press is
/// near a quarter of the weight. Mutant: one line between the overloads with the press and without
/// it, which mixes the two sections.
#[test]
fn what_a_press_may_be_returned_is_the_same_however_hard_it_presses() {
    let (block, brick) = (slab(), brick());
    let sections = sections(&block);
    let weight = 9.81 * f64::from(brick.density) * sections.volume;
    let span = 0.5;
    let rests = |load: f64| [-0.5, 0.5].map(|side| line(side * span, false, load / 2.0));
    let without = rests(weight);
    let modulus = 2.0 * HALF.z * (2.0 * HALF.y).powi(2) / 6.0;
    let own = weight * (span / 4.0 - 2.0 * HALF.x / 8.0);
    let beam = (f64::from(brick.seam.bending) * modulus - own) / (span / 4.0);
    for load in [0.1 * weight, weight, 10.0 * beam] {
        let [left, right] = rests(weight + load);
        let with = [line(0.0, true, load), left, right];
        let share = (sections.share(&block, &brick, DVec3::ZERO, &with, &without))
            .expect("the slab holds its own weight");
        assert!(
            close(share * load, beam),
            "{} N under {load} N, against the beam's {beam}",
            share * load
        );
    }
}

/// A free slab pushed at its middle bends by its own inertia alone, `F L / 8` there (DERIVED: half
/// its mass, moved by half the push, at a quarter of its length). Mutant: the rigid acceleration
/// left in, which asks nothing.
#[test]
fn a_free_slab_pushed_at_its_middle_bends_by_its_inertia() {
    let (block, brick) = (slab(), brick());
    let push = 20e3;
    let sections = sections(&block);
    let asked = sections.overload(&block, &brick, DVec3::ZERO, &[line(0.0, true, push)]);
    let modulus = 2.0 * HALF.z * (2.0 * HALF.y).powi(2) / 6.0;
    let beam = push * 2.0 * HALF.x / 8.0 / modulus / f64::from(brick.seam.bending);
    assert!(close(asked, beam), "{asked} against the beam's {beam}");
    assert_eq!(
        sections.overload(&block, &brick, DVec3::ZERO, &[]),
        0.0,
        "a chunk nothing meets is asked nothing"
    );
}

/// A press above its own rest's patch asks for no more however hard it presses, wherever on the
/// patch it stands: a slab on a bed under a belt stays. What it is asked is its own weight's. Two
/// light touches at its sides put planes across the press's own line, which its thrust crosses off
/// centre. Mutants: each point a patch of its own; a rim's opening read as a failure under a thrust
/// inside the section; a patch wholly on the side its resultant is.
#[test]
fn a_press_above_its_own_rest_asks_no_more_however_hard_it_presses() {
    let brick = strong_brick();
    for block in [slab(), leaning()] {
        let sections = sections(&block);
        let middle = sections.centre;
        let weight = 9.81 * f64::from(brick.density) * sections.volume;
        let touch = |side: f64| {
            let point = Point {
                at: DVec3::new(side * 0.35, 0.03, 0.0),
                out: DVec3::X * side,
                force: DVec3::X * -side,
            };
            Contact::of(&[point]).expect("a touch pushes")
        };
        for (x, z) in [(0.0, 0.0), (0.3, 0.1), (-0.25, 0.22), (0.1, -0.2)] {
            let asked = |load: f64| {
                let press = Point {
                    at: DVec3::new(x, HALF.y, z),
                    out: DVec3::Y,
                    force: DVec3::NEG_Y * load,
                };
                let rest = bed(&[(x, z, load), (middle.x, middle.z, weight)]);
                let contacts = [
                    Contact::of(&[press]).expect("a press pushes"),
                    Contact::of(&rest).expect("a bed pushes"),
                    touch(1.0),
                    touch(-1.0),
                ];
                sections.overload(&block, &brick, DVec3::ZERO, &contacts)
            };
            let (heavy, heavier) = (asked(1e3 * weight), asked(1e5 * weight));
            assert!(
                heavier < 1.0 && heavier <= 1.01 * heavy,
                "at ({x}, {z}) a hundredfold press asks {heavier} after {heavy}"
            );
        }
    }
}

/// Between a press's patch and a rest's beside it the chunk is sheared by all that crosses from one
/// to the other, though neither resultant stands there. Mutant: planes through resultants alone,
/// where each patch may spread to leave no shear.
#[test]
fn a_chunk_is_sheared_between_two_patches_side_by_side() {
    let (block, brick) = (slab(), strong_brick());
    let push = 50e3;
    let patch = |from: f64, to: f64, up: f64, force: f64| {
        let points: Vec<Point> = [(from, -1.0), (from, 1.0), (to, -1.0), (to, 1.0)]
            .map(|(x, z)| Point {
                at: DVec3::new(x, up * HALF.y, z * HALF.z),
                out: DVec3::Y * up,
                force: DVec3::Y * (-up * force / 4.0),
            })
            .to_vec();
        Contact::of(&points).expect("a pushing patch")
    };
    // Closer than the slab is deep, so that its shear is past its bending.
    let contacts = [
        patch(-0.18, -0.08, -1.0, push),
        patch(0.08, 0.18, -1.0, push),
        patch(-0.05, 0.05, 1.0, 2.0 * push),
    ];
    let asked = sections(&block).overload(&block, &brick, DVec3::ZERO, &contacts);
    let shear = push / (4.0 * HALF.y * HALF.z) / f64::from(brick.seam.shear.cohesion);
    assert!(close(asked, shear), "{asked} against the shear's {shear}");
}
