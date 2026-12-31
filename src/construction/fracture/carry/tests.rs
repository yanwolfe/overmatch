//! Hand-checkable gates for Carry, in the game's environment destruction model (game state only).
//! Boxes, faces and strengths are labelled fixture data; each limit is DERIVED beside its test.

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
        let (structure, blocks) = self.structure();
        let state = State::new(&structure);
        ask(&structure, &blocks, &Plan::new(&structure), &state, None)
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
        Answer::LetGo(gone, _) => (gone.blocks, gone.joints),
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

/// STRENGTHS AND WEIGHTS SCALED TOGETHER CHANGE NOTHING: a hut and a hall answer alike. A mutant that
/// ends a solve at a force, in newtons, reads the light wall's as balanced before it is.
#[test]
fn a_wall_and_its_mortar_scale_together() {
    let bending = 0.69e6 * HIGH / (6.0 * f64::from(DENSITY) * gravity());
    let limit = bending / (LONG * LONG / 8.0 - LONG * LEDGE / 2.0);
    for scale in [1.0 / 64.0, 64.0] {
        let mut toy = hung(seam(scale * 0.69e6, scale * 0.165e6));
        toy.heavier = scale * 0.99 * limit;
        assert!(toy.holds(), "{scale}: under its limit");
        toy.heavier = scale * 1.01 * limit;
        assert!(!toy.holds(), "{scale}: over its limit");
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
        let (Answer::Holds(forces) | Answer::LetGo(_, forces)) = last else {
            panic!("a fixture's solve ends");
        };
        let on = ask(&structure, &whole, &plan, &state, Some(&forces));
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
        let (blocks, _) = gone(ask(&structure, &whole, &plan, &state, None));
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
        }
    }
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

/// THE PLAN KNOWS EVERY JOIN A FACTOR MAKES: bodies joined only through one taken out before them are
/// solved together. A mutant that loses such a join, or gives a join its bodies the wrong way round,
/// does not give back the motion the push was made of. Fixture: a ring of eight blocks and a hub.
#[test]
fn a_factor_solves_what_was_put_in() {
    let boxes = [(Vec3::ZERO, Vec3::ONE, false); 9];
    let spoke = |a: usize, b: usize| (a, Some(b), [Vec3::ZERO, Vec3::X, Vec3::Y], None);
    let mut toy = Toy::new(&boxes);
    toy.faces.extend((0..8).map(|k| spoke(k, (k + 1) % 8)));
    toy.faces.extend((0..8).step_by(3).map(|k| spoke(8, k)));
    let (structure, _) = toy.structure();
    let Plan { order, place, .. } = Plan::new(&structure);

    let spread = |i: usize| (i as f64 * 0.618).fract() - 0.5;
    let some = |i: usize| -> Six { std::array::from_fn(|k| spread(7 * i + k + 1)) };
    let motion: Vec<Six> = (0..9).map(|i| some(100 + i)).collect();
    let mut matrix = order.matrix();
    for own in &mut matrix.own {
        (0..SIX).for_each(|k| own[k][k] = 0.1);
    }
    let mut x: Vec<Six> = motion.iter().map(|m| m.map(|m| 0.1 * m)).collect();
    for (i, &(a, b, ..)) in toy.faces.iter().enumerate() {
        let b = b.expect("a fixture face joins two");
        let push = order.push([(place[a], some(2 * i)), (place[b], some(2 * i + 1))]);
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
