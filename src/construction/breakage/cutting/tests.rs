//! What openings take out of the shipped brick wall, about the game's environment destruction (game
//! state only).

use super::super::{
    Breakage, Detonation, Event, Frame, Judge, RawDeposit, Stop, owner_geometry, reduce_geometry,
    run_laws,
};
use super::*;
use crate::construction::fracture::{
    Blast, Block, FIT_ONLY_PRODUCTS, blast_directions, trace_blast,
};

/// Fixture: a place on the wall's face, a metre and more from its ends, its top and the ground, and
/// how thick it stands along `Z`, m.
const PLACE: Vec3 = Vec3::new(0.5, 1.6, -0.125);
const THICK: f32 = 0.25;

/// The one wall, baked in cells of a metre and of a brick's length.
fn walls() -> [Breakage; 2] {
    ["wall_brick", "wall_brick_fine"].map(|wall| {
        let library = crate::construction::tests::shipped_library();
        Breakage::new(library.get(wall).expect("it ships").clone(), 0)
    })
}

/// Fixture: a round that crosses `wall` square on at some 750 m/s, in a channel of 5 cm.
fn round(wall: &Breakage) -> Taken {
    let layout = &wall.kind.layout;
    let inside = PLACE + Vec3::Z * BEHIND_M;
    let chunk = (layout.blocks.iter())
        .position(|block| block.outside(inside) == 0.0)
        .expect("the place is on the wall");
    let energy = layout.materials[chunk].crush * PI * 0.05 * 0.05 * THICK;
    let way = Way {
        chunk,
        from: PLACE,
        to: PLACE + Vec3::Z * THICK,
        chord: THICK,
        energy,
        push: energy / 750.0,
    };
    Taken {
        ways: vec![way],
        ..default()
    }
}

/// Fixture: a shell's blast, J.
const SHELL: f32 = 1.5e6;

/// Fixture: a bare charge of `energy` J `off` m before the place, as the shipped walk casts it on `wall`.
fn burst(wall: &Breakage, off: f32, energy: f32) -> Taken {
    let at = PLACE - Vec3::Z * off;
    let blast = Blast::of(energy, 0.04, FIT_ONLY_PRODUCTS);
    let deposit = RawDeposit {
        burst: Some(Detonation {
            at,
            blast,
            casing: Vec::new(),
        }),
        ..default()
    };
    let frame = Frame::new(&Transform::IDENTITY, wall.kind.bounds());
    let walked = owner_geometry(Entity::PLACEHOLDER, frame, wall, true, &deposit, None);
    let rays = blast_directions().len();
    let mut stops = reduce_geometry(vec![walked], rays).1.into_iter();
    let hits = trace_blast(blast, blast_directions(), |_| {
        stops.next().expect("a stop a ray")?.surface
    });
    let blast: Vec<_> = (hits.into_iter())
        .map(|(stop, hit)| match stop {
            Stop::Chunk(_, c) => (c, hit),
            Stop::Body(_) => unreachable!("only the wall stands here"),
        })
        .collect();
    Taken {
        bursts: vec![Burst {
            at,
            field: 0..0,
            blast: 0..blast.len(),
        }],
        blast,
        ..default()
    }
}

/// THE CELLS A WALL IS CUT INTO ARE NO PART OF WHAT A SHELL OPENS IN IT: a round, a burst at the face
/// and one inside the wall take the same matter out of a few large cells as out of many small ones.
/// How a building is baked may change for its cost alone, and relies on it. Mutants: an opening kept
/// to the struck cell; a depth, a weight or a back read of one cell.
#[test]
fn an_opening_takes_the_same_of_any_cells() {
    let shells: [(&str, fn(&Breakage) -> Taken); 3] = [
        ("a round", round),
        ("a burst at the face", |wall| burst(wall, 0.2, SHELL)),
        ("a burst inside", |wall| burst(wall, -0.1, SHELL)),
    ];
    for (shell, taken) in shells {
        let [large, small] = walls().map(|mut wall| {
            let taken = taken(&wall);
            let pool = |live: &Live| live.state.pool.iter().sum::<f32>();
            let before = pool(&wall.live);
            cut(&wall.kind, &mut wall.live, None, &taken, &mut [], &mut []);
            before - pool(&wall.live)
        });
        // DERIVED: what the sampled volumes and the crumbs of [`CRUMB_SHARE`] leave open.
        assert!(
            large > 0.0 && (small / large - 1.0).abs() < 0.05,
            "{shell} takes {large} m³ of large cells and {small} m³ of small ones"
        );
    }
}

/// WHAT AN OPENING THROWS OUT WHOLE IS TOLD WITH ITS WAY AND ITS SPEED: every cell a burst at the face
/// empties leaves by the back, as fast as the holes beside it tell. The bricks drawn of a cell that
/// is gone rely on it. Mutant: a cell told gone as if it wore away where it stood.
#[test]
fn a_cell_an_opening_empties_tells_how_it_left() {
    let [_, mut wall] = walls();
    let taken = burst(&wall, 0.2, SHELL);
    let cuts = cut(&wall.kind, &mut wall.live, None, &taken, &mut [], &mut []);
    let speed = cuts.holes[0].1.speed;
    let judge = Judge::Answer {
        gone: None,
        changed: false,
    };
    let changes = run_laws(
        &wall.kind.layout.element_of,
        &mut wall.live,
        judge,
        &[],
        cuts,
    );
    let told: Vec<_> = (changes.events.iter())
        .filter_map(|event| match event {
            Event::Dust(_, velocity) => Some(*velocity),
            _ => None,
        })
        .collect();
    assert!(speed > 0 && !told.is_empty());
    assert!(
        told.iter().all(|&left| left == [0, 0, speed as i16]),
        "{speed} m/s by the back, not {told:?}"
    );
}

/// A FACE WHOSE BACK HOLDS LOSES WHAT A BURST CRUSHED OF IT, AND NO MORE: a pit of that volume, seen and
/// passed through, closed by the wall behind; what lies beside it, or is spread too thin for one, wears
/// the chunks instead. A burst on a tree or a thick wall shows by it alone. Mutants: nothing cut where
/// nothing leaves the back; a pit through the wall; a whole wall scoured by a far burst; a pit's matter
/// worn off its chunk a second time; a face's blast settled whole by where its middle lies.
/// Fixture: 2 l crushed by a ring of fragments too light to push a unit out and 1 l by a ring of the
/// blast's rays, too weak to.
#[test]
fn a_face_whose_back_holds_keeps_a_pit_of_what_was_crushed() {
    const CRUSHED: f32 = 2e-3;
    const FRAGMENTS: usize = 64;
    for (ring, rays, pit) in [
        (0.03, 0.05, 1.5 * CRUSHED),
        (0.03, 0.9, CRUSHED),
        (0.9, 0.9, 0.0),
    ] {
        let [mut wall, _] = walls();
        let kind = wall.kind.clone();
        let layout = &kind.layout;
        let mut taken = burst(&wall, 0.2, 1e3);
        let on_ring = |k: usize, ring: f32| {
            let turn = k as f32 / FRAGMENTS as f32 * 2.0 * PI;
            let at = PLACE + Vec3::new(turn.cos(), turn.sin(), 0.0) * ring;
            let inside = at + Vec3::Z * BEHIND_M;
            let chunk = (layout.blocks.iter())
                .position(|block| block.outside(inside) == 0.0)
                .expect("the ring is on the wall");
            (chunk, at)
        };
        taken.blast.extend((0..FRAGMENTS).map(|k| {
            let (chunk, at) = on_ring(k, rays);
            let hit = RayHit {
                at,
                normal: Vec3::NEG_Z,
                impulse: Vec3::Z / FRAGMENTS as f32,
                peak: Vec3::Z,
                crushed: 0.5 * CRUSHED / FRAGMENTS as f32,
            };
            (chunk, hit)
        }));
        taken.bursts[0].blast = 0..taken.blast.len();
        taken.field = (0..FRAGMENTS)
            .map(|k| {
                let (chunk, at) = on_ring(k, ring);
                let energy = CRUSHED * layout.materials[chunk].crush / FRAGMENTS as f32;
                (chunk, at, energy, Vec3::Z / FRAGMENTS as f32)
            })
            .collect();
        taken.bursts[0].field = 0..FRAGMENTS;
        let pool = |live: &Live| live.state.pool.iter().sum::<f32>();
        let before = pool(&wall.live);
        let mut loads = Load::field(&taken.field, |c| layout.materials[c].crush);
        let mut blast = taken.blast.clone();
        let cuts = cut(&kind, &mut wall.live, None, &taken, &mut loads, &mut blast);
        let cut_out = before - pool(&wall.live);
        loads.extend(Load::blast(&blast));
        let worn: f32 = loads.iter().map(|load| load.crushed).sum();
        assert_eq!(!cuts.holes.is_empty(), pit > 0.0, "a ring of {ring} m");
        assert!(cuts.dusted.is_empty() && cuts.holes.iter().all(|(_, hole)| hole.back == 0));
        assert!((cut_out - pit).abs() < 0.05 * CRUSHED, "{cut_out} m³");
        let beside = 1.5 * CRUSHED - pit;
        assert!((worn - beside).abs() < 0.05 * CRUSHED, "{worn} m³");
    }
}

/// A PIT TAKES WHAT WAS CRUSHED, WHATEVER PITS IT LIES OVER: a wide one over a narrow deep one, an even one on the
/// bare face and one again in the same place; and it is told of all that was crushed where it is, for what lies
/// under its floor wears the wall. What a wall still holds relies on it, struck again and again. Mutants: the floor
/// as far under the mean of where all pushes landed, which took half as much again of the first; what was crushed
/// under it taken a second time in it.
/// Fixture: 2.5 l crushed evenly over a disc 20 cm in radius.
#[test]
fn a_pit_over_another_takes_what_was_crushed() {
    const PUSHES: usize = 4096;
    const WIDE: f32 = 0.2;
    const DEEP: f32 = 0.02;
    let crushed = PI * WIDE * WIDE * DEEP;
    let block = Block::cuboid(Vec3::new(-0.6, -0.6, 0.0), Vec3::new(0.6, 0.6, 0.38));
    let material = walls()[0].live.structure.chunks[0].material;
    for (wide, under) in [(0.1, 0.08), (0.15, 0.01), (WIDE, 0.05), (WIDE, 0.0)] {
        let old = Cut {
            from: Vec3::ZERO,
            to: Vec3::Z * under,
            front: wide,
            back: 0.0,
            speed: 0.0,
            burst: true,
        };
        let old: Vec<_> = (under > 0.0).then(|| old.solid()).into_iter().collect();
        let hits = (0..PUSHES).map(|k| {
            let off = WIDE * ((k as f32 + 0.5) / PUSHES as f32).sqrt();
            let (y, x) = (k as f32 * 2.399_963).sin_cos();
            let floor = if off < wide { under } else { 0.0 };
            Push {
                chunk: 0,
                at: Vec3::new(x * off, y * off, floor),
                arrival: Arrival {
                    off,
                    under: floor,
                    push: 1.0,
                    at: 0.0,
                    lasts: 0.0,
                },
                crushed: crushed / PUSHES as f32,
            }
        });
        let face = Face {
            normal: Vec3::NEG_Z,
            offset: 0.0,
            material,
            bored: 0.0,
            hits: hits.collect(),
        };
        let landed: Vec<Vec3> = face.hits.iter().map(|hit| hit.at).collect();
        let pit = pitted(face, Vec3::ZERO).expect("it is deep enough for one");
        let solid = pit.cut.solid();
        let inside = landed.iter().filter(|&&at| solid.holds(at)).count();
        let inside = crushed * inside as f32 / PUSHES as f32;
        let (_, took) = solid.takes(&block, &old).expect("it takes some");
        for (what, m3) in [("taken", took), ("told", pit.crushed)] {
            assert!(
                (m3 / inside - 1.0).abs() < 0.05,
                "{m3} m³ {what} of {inside} m³ over a pit {wide} m wide and {under} m deep"
            );
        }
    }
}

/// A PIT SHIELDS NOTHING: a shell that bursts before an earlier one's pit opens the thinner wall there as
/// wide as it opens a whole one, also where the pit's floor reads a hair off the wall's own face, as a
/// turned wall's does. Mutant: a pit's floor taken for a face of its own, or for none.
#[test]
fn a_shell_opens_a_pitted_wall_like_a_whole_one() {
    let opened = |pit: Option<Cut>, tilt: f32| {
        let [mut wall, _] = walls();
        for c in (0..wall.live.holes.len()).filter(|_| pit.is_some()) {
            let hole = pit.and_then(|pit| pit.hole(wall.kind.baked_centroid(c)));
            wall.live.holes[c].extend(hole);
        }
        let mut taken = burst(&wall, 0.2, SHELL);
        let floor = PLACE.z + 2.0 * BEHIND_M;
        for (_, hit) in taken.blast.iter_mut().filter(|(_, hit)| hit.at.z > floor) {
            hit.normal = (hit.normal + Vec3::X * tilt).normalize();
        }
        let cuts = cut(&wall.kind, &mut wall.live, None, &taken, &mut [], &mut []);
        (cuts.holes.iter().map(|(_, hole)| hole.back).max()).unwrap_or(0)
    };
    let whole = opened(None, 0.0);
    assert!(whole > 0);
    for wide in [0.1, 0.26] {
        let pit = Cut {
            from: PLACE,
            to: PLACE + Vec3::Z * 0.05,
            front: wide,
            back: 0.0,
            speed: 0.0,
            burst: true,
        };
        for tilt in [0.0, 1e-4] {
            let pitted = opened(Some(pit), tilt);
            assert!(
                f32::from(pitted) > 0.9 * f32::from(whole),
                "{pitted} mm behind a pit {wide} m wide, {whole} mm through the whole wall"
            );
        }
    }
}
