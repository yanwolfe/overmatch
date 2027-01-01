//! Hand-checkable gates for Carry, in the game's environment destruction model (game state only).
//! Boxes, faces and strengths are labelled fixture data; each limit is DERIVED beside its test.

use bevy::tasks::block_on;

use super::*;
use crate::construction::fracture::bondsolve::{Geometry, Patch, polygon};
use crate::construction::fracture::{Bond, Chunk, Grained, Joint, Material, Seam};
use crate::construction::schema::SurfaceFrame;

/// Fixture density, kg/m³, and the friction of every face.
const DENSITY: f32 = 1845.0;
const FRICTION: f32 = 0.65;

fn material(friction: f32) -> Material {
    Material {
        friction,
        ..Material::shipped("Brick", SurfaceFrame::Upright)
    }
}

/// A fixture seam: pulled and bent alike at `tensile` Pa, sliding at `cohesion` Pa.
fn seam(tensile: f64, cohesion: f64) -> Seam {
    let mut seam = material(FRICTION).seam;
    (seam.tensile, seam.bending) = (tensile as f32, tensile as f32);
    seam.shear.cohesion = cohesion as f32;
    seam
}

/// Boxes and the faces between them, each block weighing `heavier` times its density.
struct Toy {
    heavier: f64,
    friction: f32,
    /// Centre, size, and whether the soil holds it whole.
    boxes: Vec<(Vec3, Vec3, bool)>,
    /// `a`, `b` or the ground, the rectangle's centre and half sides, and its seam or none.
    faces: Vec<(usize, Option<usize>, [Vec3; 3], Option<Seam>)>,
}

impl Toy {
    fn new(boxes: &[(Vec3, Vec3, bool)]) -> Self {
        Self {
            heavier: 1.0,
            friction: FRICTION,
            boxes: boxes.to_vec(),
            faces: Vec::new(),
        }
    }

    fn face(mut self, a: usize, b: Option<usize>, at: [Vec3; 3], seam: Option<Seam>) -> Self {
        self.faces.push((a, b, at, seam));
        self
    }

    fn structure(&self) -> (Structure, Vec<Block>) {
        let material = material(self.friction);
        let chunks: Vec<Chunk> = (self.boxes.iter())
            .map(|&(centroid, size, _)| Chunk {
                volume: size.element_product(),
                centroid,
                mass: DENSITY * size.element_product() * self.heavier as f32,
                material,
            })
            .collect();
        let blocks = (self.boxes.iter())
            .map(|&(centre, size, _)| Block::cuboid(centre - size / 2.0, centre + size / 2.0))
            .collect();
        let (joints, patches): (Vec<Joint>, Vec<Patch>) = (self.faces.iter())
            .map(|&(a, b, [at, u, v], seam)| {
                let normal = u.cross(v).normalize();
                let (area, patch) = rectangle([at, u, v]);
                let joint = Joint {
                    a,
                    b: b.map_or(Side::Ground, Side::Chunk),
                    area: area as f32,
                    centroid: at,
                    normal,
                    bond: seam.map_or(Bond::Resting, Bond::Bonded),
                };
                (joint, patch)
            })
            .unzip();
        let own: Vec<usize> = (0..chunks.len()).collect();
        let held: Vec<bool> = self.boxes.iter().map(|&(_, _, held)| held).collect();
        let faces = Geometry::Faces(patches.into());
        let structure = Structure::new(chunks, own.clone(), own, joints, faces);
        (structure.burying(&held), blocks)
    }

    fn ask(&self) -> Answer {
        self.seek(&[], &COURSES)
    }

    /// Asked with these joints cracked, by `courses`.
    fn seek(&self, cracked: &[usize], courses: &Courses) -> Answer {
        let (structure, blocks) = self.structure();
        let mut state = State::new(&structure);
        cracked.iter().for_each(|&j| state.cracked[j] = true);
        let plan = Plan::new(&structure);
        block_on(seek(&structure, &blocks, &plan, &state, None, courses))
    }

    /// The blocks and joints it lets go of.
    fn gone(&self) -> (Vec<usize>, Vec<usize>) {
        gone(self.ask())
    }

    fn holds(&self) -> bool {
        self.gone().0.is_empty()
    }
}

fn gone(answer: Answer) -> (Vec<usize>, Vec<usize>) {
    match answer {
        Answer::Holds(_) => (Vec::new(), Vec::new()),
        Answer::LetGo { gone, rests, .. } => {
            assert!(rests, "a fixture's last round ends");
            (gone.blocks, gone.joints)
        }
        Answer::Open { .. } => panic!("a fixture's solve ends"),
    }
}

/// Area and patch of the rectangle about `at` of half sides `u` and `v`.
fn rectangle([at, u, v]: [Vec3; 3]) -> (f64, Patch) {
    patch(&[at - u - v, at + u - v, at + u + v, at - u + v])
}

fn patch(corners: &[Vec3]) -> (f64, Patch) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[1]);
    let normal = normal.as_dvec3().normalize();
    let (area, centre) = polygon(corners, normal);
    let patch = Patch::moments(corners, normal, area, centre);
    (area, patch.expect("a fixture's face has an area"))
}

/// A wall `LONG` by `HIGH` m of 24 blocks bonded end to end, over nothing, its left end on a smooth
/// ledge `LEDGE` m deep, enough that the wall's turn on it is more than [`NONE`] at 1 % past a limit.
const LONG: f64 = 12.0;
const HIGH: f64 = 3.2;
const LEDGE: f64 = 0.2;
const WIDE: f32 = 0.5;

fn wall(seam: Seam) -> Toy {
    let (thick, count) = (0.38, (LONG as f32 / WIDE) as usize);
    let size = Vec3::new(WIDE, HIGH as f32, thick);
    let mut boxes: Vec<(Vec3, Vec3, bool)> = (0..count)
        .map(|i| {
            (
                Vec3::new((i as f32 + 0.5) * WIDE, size.y / 2.0, 0.0),
                size,
                false,
            )
        })
        .collect();
    let ledge = LEDGE as f32;
    boxes.push((
        Vec3::new(ledge / 2.0, -0.5, 0.0),
        Vec3::new(ledge, 1.0, thick),
        true,
    ));
    let seat = |x: f32| [Vec3::X * x, Vec3::X * ledge / 2.0, Vec3::Z * thick / 2.0];
    let mut toy = Toy::new(&boxes).face(0, Some(count), seat(ledge / 2.0), None);
    toy.friction = 0.0;
    for i in 1..count {
        toy = toy.face(i, Some(i - 1), end(i as f32 * WIDE, size), Some(seam));
    }
    toy
}

/// The face across a box of `size` at `x`, its height from the ground.
fn end(x: f32, size: Vec3) -> [Vec3; 3] {
    [
        Vec3::new(x, size.y / 2.0, 0.0),
        Vec3::Y * size.y / 2.0,
        Vec3::Z * size.z / 2.0,
    ]
}

/// That wall with its right end on a like ledge.
fn hung(seam: Seam) -> Toy {
    let mut toy = wall(seam);
    let ledge = toy.boxes[toy.boxes.len() - 1];
    let across = Vec3::X * (LONG - LEDGE) as f32;
    toy.boxes.push((ledge.0 + across, ledge.1, true));
    let (_, _, [at, u, v], _) = toy.faces[0];
    let last = toy.boxes.len() - 3;
    let under = Some(toy.boxes.len() - 1);
    toy.face(last, under, [at + across, u, v], None)
}

/// WEIGHTS THAT FORCES INSIDE THE BOUNDS BALANCE ARE HELD, AND NO OTHERS. Every collapse rests on it:
/// a bound of the wrong sign or share of the area moves both limits. A wall hung between smooth
/// ledges comes down where plain bending breaks its middle, `w L²/8 = ft h²/6` a metre of thickness;
/// one bonded at its far end to what cannot move, where that end and the weakest joint of its span
/// are both at `ft h²/6` (DERIVED, statics; the ledge bears at its edge).
#[test]
fn a_wall_over_nothing_comes_down_as_it_bends() {
    let tensile = 0.69e6;
    let weight = f64::from(DENSITY) * gravity();
    let bending = tensile * HIGH / (6.0 * weight);
    let middle = bending / (LONG * LONG / 8.0 - LONG * LEDGE / 2.0);
    let ledges = hung(seam(tensile, 0.165e6));

    let span = LONG - LEDGE;
    let joints = (LONG / f64::from(WIDE)) as usize;
    let shared = (1..joints)
        .map(|j| j as f64 * f64::from(WIDE) - LEDGE)
        .map(|x| (x, LONG * LONG * x / span - (x + LEDGE) * (x + LEDGE)))
        .map(|(x, turns)| bending * (1.0 + x / span) / (0.5 * turns))
        .fold(f64::INFINITY, f64::min);
    let strong = seam(tensile, 1e9);
    let mut propped = wall(strong);
    let size = propped.boxes[0].1;
    let (held, last) = (propped.boxes.len(), propped.boxes.len() - 2);
    let beside = propped.boxes[last].0 + Vec3::X * WIDE;
    propped.boxes.push((beside, size, true));
    let propped = propped.face(held, Some(last), end(LONG as f32, size), Some(strong));

    for (mut toy, limit) in [(ledges, middle), (propped, shared)] {
        toy.heavier = 0.99 * limit;
        assert!(toy.holds(), "under {limit} times its weight");
        toy.heavier = 1.01 * limit;
        assert!(!toy.holds(), "over {limit} times its weight");
    }
}

/// STRENGTHS AND WEIGHTS SCALED TOGETHER CHANGE NOTHING, the way to the answer included: a fence and a
/// hall answer alike, whether they hold or fall. A mutant that ends a solve at a force, in newtons,
/// reads the light wall's as balanced before it is; one whose joints answer in newtons alike whatever
/// the blocks weigh never balances a light one that moves.
#[test]
fn a_wall_and_its_mortar_scale_together() {
    let bending = 0.69e6 * HIGH / (6.0 * f64::from(DENSITY) * gravity());
    let limit = bending / (LONG * LONG / 8.0 - LONG * LEDGE / 2.0);
    let at_once = Courses {
        interior: 0,
        finish: NOT_GONE,
        afresh: NOT_GONE,
        ..COURSES
    };
    for scale in [1.0 / 1024.0, 1.0 / 64.0, 64.0] {
        let mut toy = hung(seam(scale * 0.69e6, scale * 0.165e6));
        for (share, held) in [(0.99, true), (1.01, false), (2.0, false)] {
            toy.heavier = scale * share * limit;
            let (blocks, _) = gone(toy.seek(&[], &at_once));
            assert_eq!(blocks.is_empty(), held, "{scale}: at {share} of its limit");
        }
    }
}

/// Two like beams end to end, their far ends on smooth ledges and their near ones on a shelf between
/// them, which slides down a held post past `share` of half their weight and its own in cohesion.
/// From 0.55 to 0.97 it carries itself and one beam, never both (DERIVED: a beam bears on the near
/// edge of its ledge and the far one of the shelf; under the octagon).
fn shelf(share: f64) -> Toy {
    let (beam, support) = (Vec3::new(2.0, 2.0, 1.0), Vec3::new(0.5, 1.0, 1.0));
    let ledge = Vec3::new(0.2, 1.0, 1.0);
    let volume = beam.element_product() + support.element_product();
    let weight = f64::from(DENSITY * volume) * gravity();
    let post = [Vec3::new(0.0, -0.5, -0.5), Vec3::X * 0.25, Vec3::Y * 0.5];
    let slides = Some(seam(1e9, share * weight / 0.5));
    let level = |x: f32, half: f32| [Vec3::X * x, Vec3::X * half, Vec3::Z * 0.5];
    let mut toy = Toy::new(&[
        (Vec3::new(-1.0, 1.0, 0.0), beam, false),
        (Vec3::new(1.0, 1.0, 0.0), beam, false),
        (Vec3::new(0.0, -0.5, 0.0), support, false),
        (Vec3::new(0.0, -0.5, -1.0), support, true),
        (Vec3::new(-1.9, -0.5, 0.0), ledge, true),
        (Vec3::new(1.9, -0.5, 0.0), ledge, true),
    ])
    .face(0, Some(4), level(-1.9, 0.1), None)
    .face(1, Some(5), level(1.9, 0.1), None)
    .face(0, Some(2), level(-0.125, 0.125), None)
    .face(1, Some(2), level(0.125, 0.125), None)
    .face(
        1,
        Some(0),
        [Vec3::Y * 0.1, Vec3::Y * 0.1, Vec3::Z * 0.5],
        None,
    )
    .face(2, Some(3), post, slides);
    toy.friction = 0.0;
    toy
}

/// WHAT MOVES WAITS FOR A FASTER THING IT TOUCHES: the beams turn faster than the shelf sinks, so
/// they go, with the joints that parted as they went, and the shelf stands. A mutant that lets go of
/// all that moves at once takes the shelf too; one that waits on what is as fast as itself never lets
/// the beams go.
#[test]
fn what_a_falling_block_drags_is_asked_again_without_it() {
    assert_eq!(shelf(0.8).gone(), (vec![0, 1], vec![0, 1, 2, 3, 4]));
}

/// THE ANSWER DOES NOT DEPEND ON THE ORDER OF JOINTS OR BLOCKS, ON A JOINT'S SIDES, NOR ON WHERE THE
/// SOLVE STARTS: a server's owners are cut and asked in any order. A mutant that breaks the beams' tie
/// by index lets one go, and the shelf then holds the other; one that reads the forces, which are not
/// unique, answers by where they started.
#[test]
fn the_answer_is_the_states_alone() {
    let toy = shelf(0.8);
    let (blocks, joints) = (toy.boxes.len() - 1, toy.faces.len() - 1);
    let mut turned = Toy {
        boxes: toy.boxes.iter().rev().copied().collect(),
        faces: toy.faces.iter().rev().copied().collect(),
        ..shelf(0.8)
    };
    for (a, b, _, _) in &mut turned.faces {
        *a = blocks - *a;
        *b = b.map(|b| blocks - b);
        if let Some(b) = b {
            std::mem::swap(a, b);
        }
    }
    let renamed = |of: usize, names: Vec<usize>| -> Vec<usize> {
        names.into_iter().rev().map(|name| of - name).collect()
    };
    let (gone_blocks, gone_joints) = turned.gone();
    let told = (renamed(blocks, gone_blocks), renamed(joints, gone_joints));
    assert_eq!(told, toy.gone());

    // From the forces that hold them all on a stronger post, some past what this one bears; and from
    // those the shelf ended with.
    assert!(shelf(1.3).holds());
    let (structure, whole) = toy.structure();
    let (plan, state) = (Plan::new(&structure), State::new(&structure));
    for last in [shelf(1.3).ask(), toy.ask()] {
        let (Answer::Holds(forces) | Answer::LetGo { forces, .. }) = last else {
            panic!("a fixture's solve ends");
        };
        let on = block_on(ask(&structure, &whole, &plan, &state, Some(&forces)));
        assert_eq!(gone(on), toy.gone());
    }
}

/// A unit block over the middle of a 0.9 m square face at the origin, tilted by `tilt`, its way down
/// `turn` round from x.
fn slope(tilt: f32, turn: f32, seam: Option<Seam>) -> Toy {
    let down = Vec3::new(turn.cos(), 0.0, turn.sin());
    let u = down * tilt.cos() - Vec3::Y * tilt.sin();
    let v = Vec3::new(-turn.sin(), 0.0, turn.cos());
    let at = [Vec3::ZERO, u * 0.45, v * 0.45];
    Toy::new(&[(Vec3::Y / 2.0, Vec3::ONE, false)]).face(0, None, at, seam)
}

/// Ways round a slope, some of them near an edge of the pyramid or octagon inside a circle and some
/// between two, where it reaches [`INSIDE`] of the circle.
const TURNS: [f32; 4] = [0.0, 0.2, 0.4, 0.6];
/// cos(π/8), rounded down.
const INSIDE: f64 = 0.92;

/// A WHOLE BOND SLIDES AT ITS COHESION, WHATEVER PRESSES IT: a block between two that cannot move goes
/// once it weighs what its two faces' cohesion bears, and is held under the octagon inside that
/// circle. A mutant with friction on the press holds it at any weight, since the question may press
/// as hard as it likes between what cannot move. A bonded slope slides past it whichever way it falls:
/// a mutant with the octagon about the circle holds too much some ways. A beam held by its side turns
/// there once its weight is past that cohesion at the face's radius of gyration.
#[test]
fn a_whole_bond_slides_at_its_cohesion() {
    let weight = f64::from(DENSITY) * gravity();
    let (side, block) = (Vec3::ONE, (Vec3::ZERO, Vec3::ONE, false));
    for (share, held) in [(1.01 / INSIDE, true), (0.99, false)] {
        let bond = Some(seam(1e6, share * weight / 2.0));
        let across = |x: f32| [Vec3::X * x, Vec3::Y / 2.0, Vec3::Z / 2.0];
        let toy = Toy::new(&[block, (Vec3::NEG_X, side, true), (Vec3::X, side, true)])
            .face(0, Some(1), across(-0.5), bond)
            .face(0, Some(2), across(0.5), bond);
        assert_eq!(toy.holds(), held, "{share} of its weight in cohesion");
    }

    let slides = weight * std::f64::consts::FRAC_1_SQRT_2 / (0.9 * 0.9);
    for (share, held) in [(1.01 / INSIDE, true), (0.99, false)] {
        for turn in TURNS {
            let bond = Some(seam(1e9, share * slides));
            let toy = slope(std::f32::consts::FRAC_PI_4, turn, bond);
            assert_eq!(
                toy.holds(),
                held,
                "{share} of its slide in cohesion, turned {turn}"
            );
        }
    }

    // 4 m³ on a 1 m square face, whose radius of gyration is √(1/6) m, their centre 1.5 m along it.
    let turns = 4.0 * weight * 1.5 * 6.0_f64.sqrt();
    for (share, held) in [(1.01, true), (0.99, false)] {
        let toy = Toy::new(&[
            (Vec3::Z * 1.5, Vec3::new(1.0, 1.0, 4.0), false),
            (Vec3::NEG_X, side, true),
        ]);
        let at = [Vec3::NEG_X / 2.0, Vec3::Y / 2.0, Vec3::Z / 2.0];
        let toy = toy.face(0, Some(1), at, Some(seam(1e9, share * turns)));
        assert_eq!(toy.holds(), held, "{share} of its turn in cohesion");
    }
}

/// A DRY FACE NEVER PULLS, BEARS INSIDE ITS CORNERS ALONE, AND SLIDES PAST ITS FRICTION: rubble on a
/// spent bond and every rest rely on it. A mutant whose friction pyramid stands about its cone, not
/// inside it, holds the steeper slope; one that pulls, or takes a spent bond for a whole one, holds a
/// hung block.
#[test]
fn a_dry_face_presses_and_rubs_and_never_pulls() {
    let block = (Vec3::Y / 2.0, Vec3::ONE, false);
    let holds =
        |at: Vec3, u: Vec3, v: Vec3| Toy::new(&[block]).face(0, None, [at, u, v], None).holds();
    let level = |x: f32, half: f32| holds(Vec3::X * x, Vec3::X * half, Vec3::Z * 0.45);
    assert!(level(0.0, 0.45), "it rests");
    assert!(level(0.24, 0.25), "its centre is over the face's edge");
    assert!(!level(0.26, 0.25), "its centre is past the face's edge");
    assert!(
        !holds(Vec3::Y, Vec3::X * 0.45, Vec3::Z * 0.45),
        "hung from above"
    );
    // So bears a bond that is spent, cracked or parted.
    let hung = Toy::new(&[block]).face(
        0,
        None,
        [Vec3::Y, Vec3::X * 0.45, Vec3::Z * 0.45],
        Some(seam(1e6, 1e6)),
    );
    let (structure, whole) = hung.structure();
    let plan = Plan::new(&structure);
    for (cracked, separated) in [(false, false), (true, false), (false, true)] {
        let mut state = State::new(&structure);
        (state.cracked[0], state.separated[0]) = (cracked, separated);
        let (blocks, _) = gone(block_on(ask(&structure, &whole, &plan, &state, None)));
        assert_eq!(
            blocks.is_empty(),
            !cracked && !separated,
            "{cracked}, {separated}"
        );
    }
    for (share, held) in [(INSIDE as f32, true), (1.01, false)] {
        for turn in TURNS {
            let toy = slope((share * FRICTION).atan(), turn, None);
            assert_eq!(
                toy.holds(),
                held,
                "a slope of {share} of its friction, turned {turn}"
            );
            let spent = slope((share * FRICTION).atan(), turn, Some(seam(1e6, 1e6)));
            let (blocks, _) = gone(spent.seek(&[0], &COURSES));
            assert_eq!(blocks.is_empty(), held, "spent: {share}, turned {turn}");
        }
    }
}

/// A CRACK NEVER HOLDS WHAT A WHOLE JOINT LETS GO: whatever goes goes too with any of its joints
/// spent. Every collapse rests on it, since a building that loses joints would else stand firmer.
/// Fixtures: a block between two that cannot move, over its faces' cohesion, which friction on a
/// press between them would hold at any weight; one that leans past what its bond bears at its rim
/// (its press a third of the face's side off the centre pulls there as hard as it presses, DERIVED),
/// which the edge of a dry face would carry; and the walls and beams above. Mutants: the bond's
/// ceiling dropped from a spent joint; its slide's alone kept.
#[test]
fn a_crack_never_holds_what_a_whole_joint_lets_go() {
    let weight = f64::from(DENSITY) * gravity();
    let slides = Some(seam(1e6, 0.99 * weight / 2.0));
    let across = |x: f32| [Vec3::X * x, Vec3::Y / 2.0, Vec3::Z / 2.0];
    let squeezed = Toy::new(&[
        (Vec3::ZERO, Vec3::ONE, false),
        (Vec3::NEG_X, Vec3::ONE, true),
        (Vec3::X, Vec3::ONE, true),
    ])
    .face(0, Some(1), across(-0.5), slides)
    .face(0, Some(2), across(0.5), slides);
    let side = 0.9_f32;
    let foot = [
        Vec3::X * side / 3.0,
        Vec3::X * side / 2.0,
        Vec3::Z * side / 2.0,
    ];
    let pulls = 0.99 * weight / f64::from(side * side);
    let leaning = Toy::new(&[(Vec3::Y / 2.0, Vec3::ONE, false)]);
    let leaning = leaning.face(0, None, foot, Some(seam(pulls, 1e6)));
    for (toy, name) in [
        (squeezed, "squeezed"),
        (leaning, "leaning"),
        (shelf(0.8), "shelf"),
        (hung(seam(0.2e6, 0.165e6)), "wall"),
    ] {
        let (goes, _) = toy.gone();
        assert!(!goes.is_empty(), "{name}: fixture");
        let all: Vec<usize> = (0..toy.faces.len()).collect();
        for cracked in all.iter().map(std::slice::from_ref).chain([&all[..]]) {
            let (blocks, _) = gone(toy.seek(cracked, &COURSES));
            let kept: Vec<_> = goes.iter().filter(|c| !blocks.contains(c)).collect();
            assert!(
                kept.is_empty(),
                "{name}, {cracked:?} cracked: holds {kept:?}"
            );
        }
    }
}

/// A way that is given up at once.
const NOT_GONE: Course = Course {
    stiffer: 1.0,
    rounds: 1,
    steps: 0,
};

/// HOWEVER AN ASKING ENDS IT GIVES THE ONE ANSWER, OR SAYS THAT IT HAS NONE. Real states end by the
/// first way nearly always, so nothing else would show the others wrong. By the interior point and
/// Newton's method after it, or by that method from nothing, the beams go and the shelf stands
/// ([`shelf`]). By the interior point alone the beams go by their fast motions, and that the shelf
/// holds stays unsaid: what went is kept, and the rest is to be asked again. With no way left nothing
/// goes. Nor is a block held because the one motion past the solver's error is locked to the ground: a
/// 10 m arm whose 2 cm joint bears 0.96 of its moment turns at 0.006 g a metre (DERIVED), 0.06 g at its
/// end and less than counts at its joint. Mutants: an open round that throws the ones before it away;
/// one that reads as held.
#[test]
fn however_an_asking_ends_it_gives_the_one_answer() {
    let toy = shelf(0.8);
    let none = || Courses {
        again: NOT_GONE,
        interior: 0,
        finish: NOT_GONE,
        afresh: NOT_GONE,
    };
    let interior = COURSES.interior;
    for (way, courses) in [
        (
            "the interior point's forces",
            Courses {
                interior,
                finish: COURSES.finish,
                ..none()
            },
        ),
        (
            "from nothing",
            Courses {
                afresh: COURSES.afresh,
                ..none()
            },
        ),
    ] {
        assert_eq!(gone(toy.seek(&[], &courses)), toy.gone(), "{way}");
    }
    let alone = Courses { interior, ..none() };
    let Answer::LetGo { gone, rests, .. } = toy.seek(&[], &alone) else {
        panic!("the beams fall faster than the interior point may be wrong by");
    };
    assert_eq!((gone.blocks, rests), (vec![0, 1], false));
    let Answer::Open { blocks, .. } = toy.seek(&[], &none()) else {
        panic!("no way was gone");
    };
    assert_eq!(blocks, toy.boxes.len());

    let (long, wide, face) = (10.0, 0.2, 0.01);
    let moment = f64::from(DENSITY * long * wide * wide * long / 2.0) * gravity();
    let bends = 0.96 * moment * 6.0 / f64::from(2.0 * face).powi(3);
    let arm = Toy::new(&[(Vec3::X * long / 2.0, Vec3::new(long, wide, wide), false)]);
    let at = [Vec3::ZERO, Vec3::Y * face, Vec3::Z * face];
    let arm = arm.face(0, None, at, Some(seam(bends, 1e12)));
    assert!(arm.holds(), "its joint passes no motion that counts");
    assert!(matches!(arm.seek(&[], &alone), Answer::Open { .. }));
}

/// A BLOCK NOTHING CARRIES IS LET GO; ONE LOCKED TO WHAT STAYS NEVER IS, whatever its own motion reads,
/// and an unfinished answer is read only past what it may be wrong by. No house may drop a block whose
/// joints all hold: a mutant with a line on a block's own acceleration lets the long arm go, one that
/// reads every answer as finished lets the slow block go.
#[test]
fn a_block_goes_by_what_its_joints_pass() {
    let at = [Vec3::ZERO, Vec3::Y * 0.1, Vec3::Z * 0.1];
    let toy = Toy::new(&[
        (Vec3::X * 5.0, Vec3::new(10.0, 0.2, 0.2), false),
        (Vec3::Y * 3.0, Vec3::ONE, false),
    ])
    .face(0, None, at, Some(seam(1e9, 1e9)));
    assert_eq!(toy.gone(), (vec![1], Vec::new()));

    let (structure, whole) = toy.structure();
    let plan = Plan::new(&structure);
    let bodies: Vec<Body> = (plan.chunk.iter())
        .map(|&c| Body::of(&structure, &whole, c))
        .collect();
    let state = State::new(&structure);
    let question = Question::new(&structure, &plan, &bodies, &state, &[true; 2]);
    // The arm turns about its joint, whose faces part by far less than counts as motion, and the
    // block falls.
    let leaves = |falls: f64, ended: bool| {
        let turn = DVec3::Z * 10.0 * NONE * gravity();
        let mut motion = vec![[0.0; SIX]; 2];
        motion[plan.place[0]] = six(turn.cross(bodies[plan.place[0]].centre), turn);
        motion[plan.place[1]] = six(DVec3::NEG_Y * falls * gravity(), DVec3::ZERO);
        let (gone, _) = question.leaves(&Solved {
            forces: Vec::new(),
            motion,
            ended,
        });
        gone.iter().map(|&k| plan.chunk[k]).collect::<Vec<_>>()
    };
    assert_eq!(leaves(0.5 * NONE, true), [0; 0]);
    assert_eq!(leaves(0.5 * ERROR, true), [1]);
    assert_eq!(leaves(0.5 * ERROR, false), [0; 0]);
    assert_eq!(leaves(2.0 * ERROR, false), [1]);
}

/// WHAT A BOND BEARS ALONG ITS NORMAL IS WHAT ITS READING ALLOWS: forces at their bounds, one of them
/// eased or turned to a push, are exactly at the strength the rest of the game cracks the bond at. A
/// mutant with a point on the wrong side of the face, or a pull that is not its triangle's, is over
/// or under it. Fixture: a lopsided face, bonded, and as a seam across a grain that bends stronger
/// than it pulls.
#[test]
fn a_bonds_bounds_are_its_reading() {
    let corners = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.1, 0.9),
        Vec3::new(0.0, 0.5, 1.1),
        Vec3::new(0.0, 0.8, 0.6),
        Vec3::new(0.0, 0.7, 0.1),
    ];
    let (area, patch) = patch(&corners);
    let alike = seam(0.4e6, 0.1e6);
    let bends = Seam {
        bending: 0.7e6,
        ..alike
    };
    let grained = Grained {
        across: seam(0.1e6, 0.1e6),
        along: bends,
        axis: Vec3::new(1.0, 0.3, 0.2).normalize(),
    };
    for (bond, eases) in [
        (Bond::Bonded(alike), &[0.5, 40.0][..]),
        (Bond::Grained(grained), &[0.5]),
    ] {
        let joint = Joint {
            a: 0,
            b: Side::Ground,
            area: area as f32,
            centroid: Vec3::ZERO,
            normal: Vec3::X,
            bond,
        };
        let plane = joint.planes(DVec3::X)[0];
        let pulls = patch.bears(area, DVec3::X, &plane).pulls;
        for (eased, by) in (0..pulls.len()).flat_map(|i| eases.iter().map(move |by| (i, by))) {
            let mut carried = Wrench::default();
            for (i, &(at, pull)) in pulls.iter().enumerate() {
                let pull = if i == eased { pull * (1.0 - by) } else { pull };
                carried.add(Wrench::at(plane.normal, at), pull);
            }
            let reading = patch.reading(area, DVec3::X, &plane, carried, 0.0);
            let (demand, capacity) = reading.modes[0];
            assert!(
                (demand / capacity - 1.0).abs() < 1e-6,
                "{bond:?}, force {eased} eased by {by}: {demand} Pa against {capacity}"
            );
        }
    }
}

/// THE ORDER KNOWS EVERY JOIN A FACTOR MAKES: bodies joined only through one taken out before them are
/// solved together, one put before the plan's included. A mutant that loses such a join, or gives a
/// join its bodies the wrong way round, does not give back the motion the push was made of. Fixture: a
/// ring of eight blocks and a hub, a sliver between two of the ring and one on the hub alone.
#[test]
fn a_factor_solves_what_was_put_in() {
    let boxes = [(Vec3::ZERO, Vec3::ONE, false); 9];
    let spoke = |a: usize, b: usize| (a, Some(b), [Vec3::ZERO, Vec3::X, Vec3::Y], None);
    let mut toy = Toy::new(&boxes);
    toy.faces.extend((0..8).map(|k| spoke(k, (k + 1) % 8)));
    toy.faces.extend((0..8).step_by(3).map(|k| spoke(8, k)));
    let (structure, _) = toy.structure();
    let Plan { order, place, .. } = Plan::new(&structure);
    let mut pair = [place[0], place[1]];
    pair.sort_unstable();
    let order = order.preceded(&[SmallVec::from(pair), SmallVec::from_slice(&[place[8]])]);
    let place = |c: usize| 2 + place[c];
    let mut joined: Vec<(usize, usize)> = (toy.faces.iter())
        .map(|&(a, b, ..)| (place(a), place(b.expect("a fixture face joins two"))))
        .collect();
    joined.extend([(0, place(0)), (place(1), 0), (1, place(8))]);

    let spread = |i: usize| (i as f64 * 0.618).fract() - 0.5;
    let some = |i: usize| -> Six { std::array::from_fn(|k| spread(7 * i + k + 1)) };
    let motion: Vec<Six> = (0..11).map(|i| some(100 + i)).collect();
    let mut matrix = order.matrix();
    for own in &mut matrix.own {
        (0..SIX).for_each(|k| own[k][k] = 0.1);
    }
    let mut x: Vec<Six> = motion.iter().map(|m| m.map(|m| 0.1 * m)).collect();
    for (i, &(a, b)) in joined.iter().enumerate() {
        let push = order.push([(a, some(2 * i)), (b, some(2 * i + 1))]);
        matrix.add(&push, 3.0);
        let owed = order.together(std::slice::from_ref(&push), &[3.0 * push.along(&motion)]);
        less(x.as_flattened_mut(), owed.as_flattened(), -1.0);
    }
    assert!(order.factor(&mut matrix, 0.0));
    order.solve(&matrix, &mut x);
    for (x, m) in x.as_flattened().iter().zip(motion.as_flattened()) {
        assert!((x - m).abs() < 1e-9, "{x} against {m}");
    }
}
