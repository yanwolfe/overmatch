use std::collections::BTreeSet;

use glam::{DVec2, DVec3};
use overmatch::construction::attachments::ATTACHMENTS_PATH;
use overmatch::construction::schema::substance_density;

use super::super::{bake, fracture};
use super::*;

/// FIXTURE DATA: a hut with one of each thing the recipe lays: a door in brick, a gate and a window
/// over it in boards, posts in a row in a wall, a pillar by itself, a ridge beam in a gable's seat, a
/// roof with a full hip at one end and a half one at the other over plates, its rafters, boards and
/// slab, and a chimney through all three.
pub(in super::super) const HUT: &str = r#"Building(
    id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
    piece_m: (0.8, Fixture("fixture")),
    timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),
    parts: [
        (name: "stack", material: "Brick", cut: Cells(keep_share: (0.8, Fixture("fixture")))),
        (name: "plate", material: "Wood", cut: Lengths),
        (name: "ridge", material: "Wood", cut: Lengths),
        (name: "post", material: "Wood", cut: Lengths),
        (name: "rafter", material: "Wood", cut: Lengths),
        (name: "board", material: "Wood", cut: Boards(width_m: (0.4, Fixture("fixture"))), gives_way_to: ["stack"]),
        (name: "slab", material: "Brick", cut: Cells(piece_m: (1.6, Fixture("fixture")), keep_share: (0.8, Fixture("fixture"))), gives_way_to: ["stack"]),
        (name: "plank", material: "Wood", cut: Boards(width_m: (0.4, Fixture("fixture")))),
        (name: "wall", material: "Brick", cut: Cells(keep_share: (0.8, Fixture("fixture")), lean: ((0.25, 0.5), Fixture("fixture"))), gives_way_to: ["ridge", "post"]),
    ],
    laid: [
        Wall(name: "stack", part: "stack", from: (0.2, 0.35), to: (0.7, 0.35), thick_m: 0.4, foot_m: 0.0, top: At(5.0)),
        Wall(name: "east", part: "wall", from: (1.875, -3.0), to: (1.875, 3.0), thick_m: 0.25, foot_m: 0.0, top: At(2.0),
            openings: [(along_m: (2.0, 3.0), up_m: (0.0, 1.6))]),
        Wall(name: "west", part: "wall", from: (-1.875, -3.0), to: (-1.875, 3.0), thick_m: 0.25, foot_m: 0.0, top: At(2.0)),
        Wall(name: "north", part: "wall", from: (-1.75, 2.875), to: (1.75, 2.875), thick_m: 0.25, foot_m: 0.0, top: Under("roof")),
        Wall(name: "south", part: "plank", from: (-1.75, -2.875), to: (1.75, -2.875), thick_m: 0.05, foot_m: 0.0, top: At(2.0),
            openings: [(along_m: (1.0, 2.5), up_m: (0.0, 1.6)), (along_m: (1.4, 2.0), up_m: (1.7, 1.9))]),
        Beam(name: "post", part: "post", from: (-1.875, 0.0, -1.0), to: (-1.875, 2.0, -1.0), section_m: (0.25, 0.1),
            row: (count: 2, over_m: (0.0, 0.0, 2.0))),
        Wall(name: "east/plate", part: "plate", from: (1.875, -3.0), to: (1.875, 3.0), thick_m: 0.25, foot_m: 2.0, top: Under("roof")),
        Wall(name: "west/plate", part: "plate", from: (-1.875, -3.0), to: (-1.875, 3.0), thick_m: 0.25, foot_m: 2.0, top: Under("roof")),
        Wall(name: "south/plate", part: "plate", from: (-1.75, -2.875), to: (1.75, -2.875), thick_m: 0.25, foot_m: 2.0, top: Under("roof")),
        Wall(name: "ridge", part: "ridge", from: (0.0, -1.0), to: (0.0, 3.0), thick_m: 0.15, foot_m: 2.9, top: Under("roof")),
        Beam(name: "pillar", part: "stack", from: (-1.0, 0.0, -1.5), to: (-1.0, 1.0, -1.5), section_m: (0.5, 0.25)),
        Roof(name: "roof", from: (0.0, -3.0), to: (0.0, 3.0), across_m: 4.0, eaves_m: 2.1, pitch: (3, 4),
            ends: (Hip(0.0), Hip(1.0)), past_m: (0.2, 0.2), layers: [
                (part: "rafter", thick_m: 0.15, rafters: (width_m: 0.1, every_m: 0.8)),
                (part: "board", thick_m: 0.05),
                (part: "slab", thick_m: 0.3),
            ]),
    ],
    joins: [
        (parts: ("wall", "wall"), by: "mortared"),
        (parts: ("wall", "plate"), by: "mortared"),
        (parts: ("wall", "post"), by: "resting"),
        (parts: ("wall", "plank"), by: "resting"),
        (parts: ("plank", "plank"), by: "resting"),
        (parts: ("plank", "plate"), by: "resting"),
        (parts: ("wall", "ridge"), by: "mortared"),
        (parts: ("wall", "rafter"), by: "resting"),
        (parts: ("post", "plate"), by: "post_foot_nailed"),
        (parts: ("plate", "plate"), by: "beam_end_nailed"),
        (parts: ("rafter", "plate"), by: "rafter_foot_nailed"),
        (parts: ("rafter", "ridge"), by: "rafter_head_nailed"),
        (parts: ("rafter", "rafter"), by: "rafter_pair_nailed"),
        (parts: ("board", "rafter"), by: "plank_nailed"),
        (parts: ("board", "board"), by: "plank_edge_nailed"),
        (parts: ("board", "stack"), by: "resting"),
        (parts: ("slab", "board"), by: "resting"),
        (parts: ("slab", "slab"), by: "mortared"),
        (parts: ("slab", "stack"), by: "resting"),
    ],
)"#;

/// A BUILDING BEARS WHERE ITS JOINS SAY: the bake refuses a touching pair no join names and a join
/// no pair makes, so the hut bakes under exactly its joins only while the beam lies in the gable's
/// seat, the boards lie on the rafters alone and nothing but the roof's covering meets the chimney;
/// and every rafter lies on a plate or a gable and against the ridge beam, its pair or a hip's, the
/// ones between two hips too, however short. Each board is a component, and one the chimney severs is
/// two: the roof's response holds boards by their nails. Mutants: a rafter short of its plate or its
/// hip, a short one left out, a layer off the one under it, a slope's boards one component, a severed
/// board left one.
#[test]
fn a_building_bears_where_its_joins_say() {
    let hut = Building::from_ron(HUT).expect("the hut is laid out");
    bake(&hut, substance_density).expect("each join holds, and nothing else touches");
    let solids: Vec<_> = (hut.pieces.iter())
        .map(|piece| piece.solid.clone())
        .collect();
    let joints = contact::joints(&solids);
    for (k, rafter) in hut.pieces.iter().enumerate() {
        if rafter.part != "rafter" {
            continue;
        }
        let on = |parts: [&str; 2]| {
            (joints.iter())
                .filter(|joint| joint.a == k || joint.b == k)
                .map(|joint| hut.pieces[joint.a + joint.b - k].part.as_str())
                .any(|part| parts.contains(&part))
        };
        assert!(on(["plate", "wall"]), "{}: its foot", rafter.name);
        assert!(on(["ridge", "rafter"]), "{}: its head", rafter.name);
    }
    let on = |slope: &str, part: &str| {
        let name = format!("roof/{slope}/{part}_");
        (hut.pieces.iter())
            .map(|piece| piece.component.as_str())
            .filter(|component| component.starts_with(&name))
            .collect::<BTreeSet<_>>()
            .len()
    };
    assert_eq!(on("to", "rafter"), 4, "half a hip's at either side of two");
    // The chimney is the one thing that tells the hut's long slopes apart.
    assert_eq!(on("left", "board"), on("right", "board") + 1);
}

/// WHAT GIVES WAY IS CUT AWAY AND NOTHING ELSE IS: a wall holds its box's matter less the posts', a
/// gable and the ridge beam in its seat make one whole gable, and the wall under the beam runs on
/// whole beneath it, since the support law reads an element as one rigid part. Boards are sawn square
/// at a gate and at the window over it, each the gate crosses into two components, which only their
/// own joins hold. Mutants: a part
/// cut around another's room it never names, a room cut twice, a seat cut down its sides, a gate left
/// walled shut.
#[test]
fn a_part_loses_the_room_it_gives_and_no_more() {
    let hut = Building::from_ron(HUT).unwrap();
    // Posts as high as their wall leave it in panels, each a component.
    let of = |wall: &str| -> Vec<&Piece> {
        (hut.pieces.iter())
            .filter(|piece| piece.name.starts_with(wall) && !piece.name.contains('/'))
            .collect()
    };
    let volume = |pieces: &[&Piece]| pieces.iter().map(|piece| piece.solid.volume()).sum::<f64>();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(volume(&of("west")), 0.25 * 2.0 * (6.0 - 2.0 * 0.1)));
    // Under a 3 : 4 roof from 2.1 m at 2 m out: 2.2875 m at the wall's ends, 3.6 m at the ridge, less
    // what the half hip, 3.1 m high over the wall's outer face, takes off that peak.
    let gable = 3.5 * (2.2875 + 3.6) / 2.0;
    let peak = (0.5_f64.powi(3) - 0.3125_f64.powi(3)) / (3.0 * 0.75 * 0.75);
    let seated: f64 = (of("ridge").iter())
        .filter_map(|beam| beam.solid.between(DVec3::Z, 2.75, 3.0))
        .map(|beam| beam.volume())
        .sum();
    assert!(near(volume(&of("north")) + seated, 0.25 * gable - peak));
    let run = |piece: &Piece, axis: DVec3| {
        let (lo, hi) = piece.solid.extent(axis);
        hi - lo
    };
    assert!((of("north").iter()).any(|piece| near(run(piece, DVec3::X), 3.5)));
    let planks = of("south");
    assert!(near(
        volume(&planks),
        0.05 * (3.5 * 2.0 - 1.5 * 1.6 - 0.6 * 0.2)
    ));
    assert!((planks.iter()).all(|plank| {
        let square = run(plank, DVec3::X) * run(plank, DVec3::Y) * 0.05;
        near(plank.solid.volume(), square)
    }));
    let components: BTreeSet<_> = planks.iter().map(|plank| &plank.component).collect();
    assert_eq!(
        components.len(),
        9,
        "four boards the gate crosses, one over"
    );
}

/// AN OPENING IS NO ROOM OF ITS WALL'S: what gives way to a wall loses the wall's matter alone. A
/// floor runs on through the doorway, a door's leaf hangs in it whole and a pole through a window is
/// one member; a strip of floor left out is a hole a player sees, and no joint holds across it. Nor is
/// a floor cut at a window over it, which would cost the server pieces. Mutants: a part cut around the
/// wall's outline, or around all of the wall instead of what the two share.
#[test]
fn what_gives_way_to_a_wall_runs_on_through_its_openings() {
    // FIXTURE DATA: a wall 4 m long and 0.25 m thick with a doorway 1 m wide and a window, across the
    // middle of a floor 4 m square and 0.1 m thick.
    let built = Building::from_ron(
        r#"Building(
            id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
            piece_m: (0.8, Fixture("fixture")),
            timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),
            parts: [
                (name: "wall", material: "Brick", cut: Cells(keep_share: (1.0, Fixture("fixture")), lean: ((0.25, 0.5), Fixture("fixture")))),
                (name: "timber", material: "Wood", cut: Lengths, gives_way_to: ["wall"]),
            ],
            laid: [
                Wall(name: "wall", part: "wall", from: (0.0, 0.0), to: (4.0, 0.0), thick_m: 0.25, foot_m: 0.0, top: At(3.0),
                    openings: [(along_m: (1.0, 2.0), up_m: (0.0, 2.0)), (along_m: (2.6, 3.4), up_m: (0.9, 2.0))]),
                Wall(name: "floor", part: "timber", from: (0.0, 0.0), to: (4.0, 0.0), thick_m: 4.0, foot_m: 0.0, top: At(0.1)),
                Wall(name: "leaf", part: "timber", from: (1.0, 0.0), to: (2.0, 0.0), thick_m: 0.05, foot_m: 0.1, top: At(2.0)),
                Beam(name: "pole", part: "timber", from: (3.0, 1.5, -2.0), to: (3.0, 1.5, 2.0), section_m: (0.1, 0.1)),
            ],
            joins: [],
        )"#,
    )
    .unwrap();
    for (name, pieces, volume) in [
        // Either side of the wall's two halves, and the stretch between them.
        ("floor", 5, 0.1 * (4.0 * 4.0 - 0.25 * (4.0 - 1.0))),
        ("leaf", 1, 0.05 * 1.0 * 1.9),
        ("pole", 1, 0.1 * 0.1 * 4.0),
    ] {
        let of: Vec<_> = (built.pieces.iter())
            .filter(|piece| piece.component == name)
            .collect();
        let held: f64 = of.iter().map(|piece| piece.solid.volume()).sum();
        assert!((held - volume).abs() < 1e-9, "{name}: {held} of {volume}");
        assert_eq!(of.len(), pieces, "{name}");
    }
}

/// BOARDS LIE SIDE BY SIDE ACROSS THE WIDER OF THEIR SECTION'S SIDES, whichever the author states
/// first: a deck's and an upright sheet's, as a wall's. Mutant: boards laid across one of the two
/// sides always, which makes one board 8 m wide of a deck.
#[test]
fn boards_lie_across_the_wider_side_of_their_section() {
    for (ends, section, count) in [
        (
            "from: (0.0, 1.0, 0.0), to: (0.0, 1.0, 3.0)",
            (8.0, 0.025),
            20,
        ),
        (
            "from: (0.0, 1.0, 0.0), to: (0.0, 1.0, 3.0)",
            (0.025, 2.0),
            5,
        ),
        (
            "from: (0.0, 1.0, 0.0), to: (0.0, 4.0, 0.0)",
            (2.0, 0.025),
            5,
        ),
        (
            "from: (0.0, 1.0, 0.0), to: (0.0, 4.0, 0.0)",
            (0.025, 2.0),
            5,
        ),
    ] {
        let built = Building::from_ron(&format!(
            r#"Building(
                id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
                piece_m: (0.8, Fixture("fixture")),
                timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),
                parts: [(name: "board", material: "Wood", cut: Boards(width_m: (0.4, Fixture("fixture"))))],
                laid: [Beam(name: "deck", part: "board", {ends}, section_m: {section:?})],
                joins: [],
            )"#
        ))
        .unwrap();
        assert_eq!(built.pieces.len(), count, "{ends}, {section:?}");
        for piece in &built.pieces {
            assert!((piece.solid.width() - 0.025).abs() < 1e-9);
            assert!((piece.solid.volume() - 3.0 * 0.4 * 0.025).abs() < 1e-9);
        }
    }
}

/// A PART IN CELLS IS CUT AT ITS OWN SIZE WHERE IT STATES ONE, AND AT THE BUILDING'S WHERE NOT: a
/// thatch's cells are priced apart from the walls'. Mutant: a part's own size ignored.
#[test]
fn a_part_is_cut_at_its_own_size_or_the_buildings() {
    let hut = Building::from_ron(HUT).unwrap();
    for (part, size) in [("slab", 1.6), ("wall", 0.8)] {
        let mut pieces = (hut.pieces.iter())
            .filter(|piece| piece.part == part)
            .peekable();
        assert!(pieces.peek().is_some());
        assert!(pieces.all(
            |piece| matches!(&piece.pattern, Pattern::Planar(planar) if planar.pitch_m.0 == size)
        ));
    }
}

/// A WALL IS THE BOX ITS NUMBERS STATE, CUT THROUGH ITS THICKNESS WHEREVER IT POINTS: its length
/// along the plan line, its thickness across it, and every chunk reaching both faces. The laws read a
/// wall's cells as through-thickness (a breach opens the whole leaf), and an author relies on a wall
/// askew in plan standing where it is drawn. Mutants: a cut along the wall or the world's axes, a
/// thickness laid along the line.
#[test]
fn a_wall_is_cut_through_its_thickness_wherever_it_points() {
    // FIXTURE DATA: 5 m on a 3-4-5 line, 0.25 m thick, 2 m high.
    let built = Building::from_ron(
        r#"Building(
            id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
            piece_m: (0.3, Fixture("fixture")),
            parts: [(name: "leaf", material: "Brick", cut: Cells(keep_share: (1.0, Fixture("fixture"))))],
            laid: [Wall(name: "leaf", part: "leaf", from: (1.0, 2.0), to: (4.0, 6.0), thick_m: 0.25, foot_m: 0.0, top: At(2.0))],
            joins: [],
        )"#,
    )
    .unwrap();
    let piece = &built.pieces[0];
    let (along, across) = (DVec3::new(0.6, 0.0, 0.8), DVec3::new(0.8, 0.0, -0.6));
    assert!((piece.run - DVec2::new(along.x, along.z)).length() < 1e-9);
    let span = |solid: &Polyhedron, axis: DVec3| {
        let (lo, hi) = solid.extent(axis);
        (lo, hi - lo)
    };
    let near = |(a, b): (f64, f64), (c, d): (f64, f64)| (a - c).abs().max((b - d).abs()) < 1e-9;
    assert!(near(span(&piece.solid, along), (2.2, 5.0)));
    let through = span(&piece.solid, across);
    assert!(near(through, (-0.525, 0.25)));
    let cut = fracture::chunks(piece, "fixture").unwrap();
    assert!(cut.len() > 1, "the fixture is cut");
    assert!((cut.iter()).all(|chunk| near(span(chunk, across), through)));
}

/// AN OPENING IS CUT OUT OF ONE WALL, NEVER WALLED IN BY PILLARS AND STRIPS SIDE BY SIDE: a seam
/// runs from each of its corners with wall over or under it, out over the pier, by its own draw
/// between the part's least and most lean, both less in proportion where the pier's own width
/// allows less; none runs on up the opening's side. A pier, to the next opening, a post or the
/// wall's end, is one solid from foot to top, which the support law reads as one rigid part, and
/// keeps its share of its width at both. Mutants: piers cut square at the opening's sides, one draw
/// for all corners, cracks that meet over a narrow pier or leave it an edge, a pier measured past
/// the post in it, a crack from a corner outside the wall.
#[test]
fn a_seam_beside_an_opening_leans_as_far_as_its_pier_allows() {
    // FIXTURE DATA: a wall 10 m by 3 m by 0.25 m; a window between two posts, a door, a window 0.4 m
    // past it, and a gap that runs out over the wall's top.
    const LONG: f64 = 10.0;
    const HIGH: f64 = 3.0;
    const LEANS: (f64, f64) = (0.2, 0.5);
    let openings: [((f64, f64), (f64, f64)); 4] = [
        ((1.5, 2.5), (0.9, 2.0)),
        ((5.0, 6.0), (0.0, 2.0)),
        ((6.4, 7.4), (0.9, 2.0)),
        ((8.5, 9.5), (1.0, 3.5)),
    ];
    let posts = [(0.95, 1.05), (2.85, 2.95)];
    let stated: Vec<String> = (openings.iter())
        .map(|(along, up)| format!("(along_m: {along:?}, up_m: {up:?})"))
        .collect();
    let built = Building::from_ron(&format!(
        r#"Building(
            id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
            piece_m: (0.8, Fixture("fixture")),
            timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),
            parts: [
                (name: "post", material: "Wood", cut: Lengths),
                (name: "wall", material: "Brick", cut: Cells(keep_share: (1.0, Fixture("fixture")), lean: ({LEANS:?}, Fixture("fixture"))), gives_way_to: ["post"]),
            ],
            laid: [
                Wall(name: "wall", part: "wall", from: (0.0, 0.0), to: ({LONG:?}, 0.0), thick_m: 0.25, foot_m: 0.0, top: At({HIGH:?}), openings: [{}]),
                Beam(name: "post", part: "post", from: (1.0, 0.0, 0.0), to: (1.0, {HIGH:?}, 0.0), section_m: (0.1, 0.25), row: (count: 2, over_m: (1.9, 0.0, 0.0))),
            ],
            joins: [],
        )"#,
        stated.join(", ")
    ))
    .unwrap();
    let solids: Vec<Polyhedron> = (built.pieces.iter())
        .filter(|piece| piece.part == "wall")
        .map(|piece| piece.solid.clone())
        .collect();
    let volume: f64 = solids.iter().map(Polyhedron::volume).sum();
    let open: f64 = (openings.iter())
        .map(|((start, end), (sill, head))| (end - start) * (head.min(HIGH) - sill))
        .chain(posts.map(|(start, end)| (end - start) * HIGH))
        .sum();
    assert!((volume - 0.25 * (LONG * HIGH - open)).abs() < 1e-9);

    let long = |points: &mut dyn Iterator<Item = f64>| {
        let (lo, hi) = points.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        hi - lo
    };
    let mut piers = 0;
    for solid in &solids {
        let at = |y: f64| {
            let level = (solid.corners.iter()).filter(move |p| (p.y - y).abs() < 1e-9);
            long(&mut level.map(|p| p.x))
        };
        let (foot, top) = solid.extent(DVec3::Y);
        if top - foot > HIGH - 1e-9 {
            piers += 1;
            let kept = PIER_KEPT * long(&mut solid.corners.iter().map(|p| p.x)) - 1e-9;
            assert!(at(0.0) >= kept && at(HIGH) >= kept, "{}", solid.centroid());
        }
    }
    assert_eq!(piers, 7, "at either side of each opening and post");

    let seams = contact::joints(&solids);
    let ends = || (openings.map(|(along, _)| along).into_iter()).chain(posts);
    let mut shares = Vec::new();
    for ((start, end), (sill, head)) in openings {
        for (side, out) in [(start, -1.0), (end, 1.0)] {
            let pier = ends()
                .flat_map(|(start, end)| [start, end])
                .chain([0.0, LONG])
                .map(|x| (x - side) * out)
                .filter(|pier| *pier > 0.0)
                .fold(f64::INFINITY, f64::min);
            for (level, up, rise) in [(head, 1.0, HIGH - head), (sill, -1.0, sill)] {
                if rise <= 0.0 {
                    continue;
                }
                let seam = (seams.iter())
                    .find(|seam| {
                        let from = seam.centroid - DVec3::new(side, level, 0.0);
                        from.x * out > 0.0
                            && from.y * up > 0.0
                            && from.dot(seam.normal).abs() < 1e-9
                    })
                    .unwrap_or_else(|| panic!("a seam out from ({side}, {level})"));
                let run = rise * (seam.normal.y / seam.normal.x).abs();
                shares.push(run / (LEANS.1 * rise).min(pier * (1.0 - PIER_KEPT) / 2.0));
            }
        }
    }
    assert_eq!(shares.len(), seams.len(), "a seam that starts at no corner");
    shares.sort_by(f64::total_cmp);
    assert!(
        shares[0] >= LEANS.0 / LEANS.1 - 1e-9 && shares[shares.len() - 1] <= 1.0 + 1e-9,
        "{shares:?}"
    );
    assert!(
        shares.windows(2).all(|pair| pair[0] < pair[1] - 1e-9),
        "{shares:?}"
    );
}

/// A BUILDING THAT CANNOT BE LAID OUT IS REFUSED, NAMING WHAT IS WRONG: each row is one edit of the
/// hut and what its refusal must say; last, what the bake alone can see, a join no two parts make and
/// a wall that stops short of its plate, which the gables would hold up. An author relies on the first
/// bake of a wrong number naming that number.
#[test]
fn a_building_that_cannot_be_laid_out_is_refused() {
    let refusals: &[(&str, &str, &[&str])] = &[
        ("piece_m: (0.8", "piece_m: (0.0", &["piece_m"]),
        ("(pitch_m: (1.6", "(pitch_m: (0.0", &["timber", "pitch_m"]),
        // Timber in a building that does not say how it is cut.
        (
            r#"timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),"#,
            "",
            &["parts[1]", "timber"],
        ),
        (
            r#"(name: "plate""#,
            r#"(name: "stack""#,
            &["parts[1]", "name"],
        ),
        ("keep_share: (0.8", "keep_share: (1.8", &["parts[0]", "cut"]),
        (r#"["stack"]"#, r#"["wall"]"#, &["parts[5]", "stronger"]),
        ("(piece_m: (1.6", "(piece_m: (0.0", &["parts[6]", "piece_m"]),
        ("(0.25, 0.5)", "(0.5, 0.25)", &["parts[8]", "lean"]),
        ("width_m: (0.4", "width_m: (0.0", &["parts[5]", "width_m"]),
        (
            r#", lean: ((0.25, 0.5), Fixture("fixture"))"#,
            "",
            &["east", "wall", "lean"],
        ),
        // An overlap nobody ordered.
        (
            r#", gives_way_to: ["ridge", "post"]"#,
            "",
            &["west", "post_0", "gives_way_to"],
        ),
        // Two walls of one part, which cannot give way to itself.
        (
            "from: (-1.75, 2.875)",
            "from: (-2.0, 2.875)",
            &["north", "west", "a part of its own"],
        ),
        // The wall the posts sever makes a west_1 of its own.
        (
            r#"(name: "north""#,
            r#"(name: "west_1""#,
            &["west_1", "rename"],
        ),
        // What the file states and nothing uses.
        (
            "parts: [",
            r#"parts: [(name: "spare", material: "Wood", cut: Lengths),"#,
            &["parts[0] (spare)", "leave it out"],
        ),
        (
            "openings: [(along_m: (2.0, 3.0), up_m: (0.0, 1.6))]",
            "",
            &["parts[8] (wall)", "lean", "leave it out"],
        ),
        (
            r#"("wall", "ridge")"#,
            r#"("wall", "beam")"#,
            &["joins[6].parts", "beam"],
        ),
        (
            r#"part: "stack""#,
            r#"part: "clay""#,
            &["laid[0] (stack)", "clay"],
        ),
        (
            "(2.0, 3.0)",
            "(2.0, 7.0)",
            &["laid[1] (east)", "openings[0]"],
        ),
        (
            "(0.0, 1.6)",
            "(2.5, 3.0)",
            &["laid[1] (east)", "openings[0]"],
        ),
        // A jamb two openings share, and a window over a door.
        (
            "(along_m: (2.0, 3.0), up_m: (0.0, 1.6))",
            "(along_m: (2.0, 3.0), up_m: (0.0, 1.6)), (along_m: (3.0, 3.5), up_m: (0.9, 1.6))",
            &["laid[1] (east)", "openings[1] and openings[0]"],
        ),
        (
            "(along_m: (2.0, 3.0), up_m: (0.0, 1.6))",
            "(along_m: (2.0, 3.0), up_m: (0.0, 0.8)), (along_m: (2.2, 2.8), up_m: (1.0, 1.6))",
            &["laid[1] (east)", "openings[1] and openings[0]"],
        ),
        (
            "(0.0, 1.6)",
            "(0.0, 1.97)",
            &["east", "openings[0]", "sliver"],
        ),
        (
            "thick_m: 0.4",
            "thick_m: 0.0",
            &["laid[0] (stack)", "width"],
        ),
        (
            r#"Under("roof")"#,
            r#"Under("dome")"#,
            &["laid[3] (north)", "dome"],
        ),
        // A roof that stops short of the gable under it.
        (
            "to: (0.0, 3.0), across_m",
            "to: (0.0, 2.0), across_m",
            &["laid[3] (north)", "roof", "past_m"],
        ),
        (
            r#"(name: "west","#,
            r#"(name: "east","#,
            &["two members", "east"],
        ),
        (
            "section_m: (0.25",
            "section_m: (0.0",
            &["(post)", "section"],
        ),
        ("count: 2", "count: 1", &["(post)", "row.count"]),
        ("pitch: (3, 4)", "pitch: (0, 4)", &["(roof)", "pitch"]),
        ("Hip(0.0)", "Hip(-1.0)", &["(roof)", "Hip"]),
        ("Hip(0.0)", "Hip(9.0)", &["(roof)", "from", "lower"]),
        (
            r#"("wall", "wall")"#,
            r#"("", "wall")"#,
            &["joins[0].parts"],
        ),
        (
            r#"by: "beam_end_nailed""#,
            r#"by: "unregistered""#,
            &["unregistered", ATTACHMENTS_PATH],
        ),
        (
            r#"foundation_attachment: "mortared""#,
            r#"foundation_attachment: "unregistered""#,
            &["foundation_attachment"],
        ),
    ];
    for (was, now, says) in refusals {
        let text = HUT.replacen(was, now, 1);
        assert_ne!(text, HUT, "{was}: the hut states it");
        let err = Building::from_ron(&text).unwrap_err();
        for part in *says {
            assert!(err.contains(part), "{was} -> {now}: {part}: {err}");
        }
    }
    let timber =
        r#"timber: (pitch_m: (1.6, Fixture("fixture")), wander: (1.0, Fixture("fixture"))),"#;
    let masonry = format!(
        r#"Building(
            id: "fixture", foundation_y_m: 0.0, foundation_attachment: "mortared",
            piece_m: (0.8, Fixture("fixture")), {timber}
            parts: [(name: "leaf", material: "Brick", cut: Cells(keep_share: (1.0, Fixture("fixture"))))],
            laid: [Wall(name: "leaf", part: "leaf", from: (0.0, 0.0), to: (4.0, 0.0), thick_m: 0.25, foot_m: 0.0, top: At(2.0))],
            joins: [],
        )"#
    );
    let err = Building::from_ron(&masonry).unwrap_err();
    assert!(
        err.contains("timber") && err.contains("leave it out"),
        "{err}"
    );
    Building::from_ron(&masonry.replacen(timber, "", 1)).expect("masonry needs no timber");
    let short = Building::from_ron(&HUT.replacen("top: At(2.0)", "top: At(1.995)", 1)).unwrap();
    let err = bake(&short, substance_density).map(|_| ()).unwrap_err();
    for part in ["east", "east/plate", "0.0050 m"] {
        assert!(err.contains(part), "{part}: {err}");
    }
    let joins = r#"joins: ["#;
    let idle = format!(r#"{joins}(parts: ("wall", "stack"), by: "mortared"),"#);
    let idle = Building::from_ron(&HUT.replacen(joins, &idle, 1)).unwrap();
    let err = bake(&idle, substance_density).map(|_| ()).unwrap_err();
    assert!(
        err.contains("stack") && err.contains("holds no joint"),
        "{err}"
    );
}
