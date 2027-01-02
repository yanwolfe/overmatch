//! What openings take out of the shipped brick wall, about the game's environment destruction (game
//! state only).

use super::super::{
    Breakage, Detonation, Event, Frame, Judge, RawDeposit, Stop, owner_geometry, reduce_geometry,
    run_laws,
};
use super::*;
use crate::construction::fracture::{Blast, FIT_ONLY_PRODUCTS, blast_directions, trace_blast};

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
            cut(&wall.kind, &mut wall.live, None, &taken, &mut []);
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
    let cuts = cut(&wall.kind, &mut wall.live, None, &taken, &mut []);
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
/// passed through, closed by the wall behind; spread too thin for one, it cuts nothing and wears the
/// chunks instead. A burst on a tree or a thick wall shows by it alone. Mutants: nothing cut where nothing
/// leaves the back; a pit through the wall; a whole wall scoured by a far burst; a pit's matter worn off
/// its chunk a second time.
/// Fixture: 2 l crushed by a ring of fragments too light to push a unit out, about a blast too weak to.
#[test]
fn a_face_whose_back_holds_keeps_a_pit_of_what_was_crushed() {
    const CRUSHED: f32 = 2e-3;
    const FRAGMENTS: usize = 64;
    for (ring, pits) in [(0.03, true), (0.9, false)] {
        let [mut wall, _] = walls();
        let kind = wall.kind.clone();
        let layout = &kind.layout;
        let mut taken = burst(&wall, 0.2, 1e3);
        taken.field = (0..FRAGMENTS)
            .map(|k| {
                let turn = k as f32 / FRAGMENTS as f32 * 2.0 * PI;
                let at = PLACE + Vec3::new(turn.cos(), turn.sin(), 0.0) * ring;
                let inside = at + Vec3::Z * BEHIND_M;
                let chunk = (layout.blocks.iter())
                    .position(|block| block.outside(inside) == 0.0)
                    .expect("the ring is on the wall");
                let energy = CRUSHED * layout.materials[chunk].crush / FRAGMENTS as f32;
                (chunk, at, energy, Vec3::Z / FRAGMENTS as f32)
            })
            .collect();
        taken.bursts[0].field = 0..FRAGMENTS;
        let pool = |live: &Live| live.state.pool.iter().sum::<f32>();
        let before = pool(&wall.live);
        let mut loads = Load::field(&taken.field, |c| layout.materials[c].crush);
        let cuts = cut(&kind, &mut wall.live, None, &taken, &mut loads);
        let cut_out = before - pool(&wall.live);
        let worn: f32 = loads.iter().map(|load| load.crushed).sum();
        assert_eq!(!cuts.holes.is_empty(), pits, "a ring of {ring} m");
        assert!(cuts.dusted.is_empty() && cuts.holes.iter().all(|(_, hole)| hole.back == 0));
        let expected = if pits { (CRUSHED, 0.0) } else { (0.0, CRUSHED) };
        assert!(
            (cut_out - expected.0).abs() < 0.05 * CRUSHED,
            "{cut_out} m³"
        );
        assert!((worn - expected.1).abs() < 0.05 * CRUSHED, "{worn} m³");
    }
}
