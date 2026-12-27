use super::*;
use crate::construction::tests::assert_bond_kinds;
use crate::construction::{
    Spec, admitted, asset_path, bake, bake_to, compute_pool, dressing_path, write_dressing,
};
use overmatch::construction::schema::substance_density;

/// FIXTURE DATA: a trunk with a bend, a fork of two arms, a bent limb on the trunk's side, and a
/// twig too thin to be solid on one arm; each drawn as one triangle, the twig from near alone. The
/// colours carry `Taste`: the game's own reader parses them, and it takes no `Fixture`.
pub(in crate::construction) const TREE: &str = r#"(
    id: "fixture",
    grown_by: {"grow.py": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"},
    foundation_y_m: 0.0,
    foundation_attachment: "broadleaf_root_plate",
    material: "GreenSoftBroadleaf",
    union: "soft_broadleaf_union",
    solid_from_m: (0.15, Fixture("fixture")),
    cut: (size_m: (0.2, Fixture("fixture")), stretch: (6.0, Fixture("fixture"))),
    bark: "fixture/bark",
    bark_foot_srgb: ((0.4, 0.35, 0.3), Taste("a test's bark")),
    bark_top_srgb: ((0.5, 0.45, 0.4), Taste("a test's bark")),
    twigs: "fixture/twigs",
    twig_srgb: ((0.3, 0.25, 0.2), Taste("a test's twigs")),
    limbs: [
        (name: "trunk", on: Ground, rings: [
            ((0.0, 0.0, 0.0), 0.3), ((0.1, 2.2, 0.0), 0.25), ((0.1, 3.2, 0.2), 0.22),
        ]),
        (name: "left", on: End("trunk"), rings: [
            ((0.0, 3.2, 0.2), 0.15), ((-0.7, 4.8, 0.2), 0.12), ((-1.0, 6.2, 0.3), 0.06),
        ]),
        (name: "right", on: End("trunk"), rings: [
            ((0.2, 3.2, 0.2), 0.16), ((0.9, 4.6, 0.4), 0.11),
        ]),
        (name: "side", on: Side("trunk"), rings: [
            ((0.05, 1.1, 0.0), 0.1), ((1.0, 1.8, 0.3), 0.08), ((1.6, 2.5, 0.4), 0.05),
        ]),
        (name: "twig", on: Side("left"), rings: [
            ((-0.5, 4.34, 0.2), 0.03), ((-1.2, 4.6, 0.5), 0.01),
        ]),
    ],
    near: [
        (limb: "trunk", corners: [
            ((-0.3, 0.0, 0.3), (0.0, 0.0, 1.0), (-0.3, 0.0)),
            ((0.3, 0.0, 0.3), (0.0, 0.0, 1.0), (0.3, 0.0)),
            ((0.1, 3.2, 0.4), (0.0, 0.0, 1.0), (0.1, -3.2)),
        ], triangles: [(0, 1, 2)]),
        (limb: "left", corners: [
            ((-0.15, 3.2, 0.35), (0.0, 0.0, 1.0), (-0.15, -3.2)),
            ((0.15, 3.2, 0.35), (0.0, 0.0, 1.0), (0.15, -3.2)),
            ((-1.0, 6.2, 0.36), (0.0, 0.0, 1.0), (-1.0, -6.2)),
        ], triangles: [(0, 1, 2)]),
        (limb: "right", corners: [
            ((0.04, 3.2, 0.36), (0.0, 0.0, 1.0), (0.04, -3.2)),
            ((0.36, 3.2, 0.36), (0.0, 0.0, 1.0), (0.36, -3.2)),
            ((0.9, 4.6, 0.51), (0.0, 0.0, 1.0), (0.9, -4.6)),
        ], triangles: [(0, 1, 2)]),
        (limb: "side", corners: [
            ((0.0, 1.2, 0.1), (0.0, 0.0, 1.0), (0.0, -1.2)),
            ((0.1, 1.0, 0.1), (0.0, 0.0, 1.0), (0.1, -1.0)),
            ((1.6, 2.5, 0.45), (0.0, 0.0, 1.0), (1.6, -2.5)),
        ], triangles: [(0, 1, 2)]),
        (limb: "twig", corners: [
            ((-0.51, 4.31, 0.22), (0.0, 0.0, 1.0), (-0.51, -4.31)),
            ((-0.49, 4.37, 0.22), (0.0, 0.0, 1.0), (-0.49, -4.37)),
            ((-1.2, 4.6, 0.5), (0.0, 0.0, 1.0), (-1.2, -4.6)),
        ], triangles: [(0, 1, 2)]),
    ],
    far: [
        (limb: "trunk", corners: [
            ((-0.3, 0.0, 0.3), (0.0, 0.0, 1.0), (-0.3, 0.0)),
            ((0.3, 0.0, 0.3), (0.0, 0.0, 1.0), (0.3, 0.0)),
            ((0.1, 3.2, 0.4), (0.0, 0.0, 1.0), (0.1, -3.2)),
        ], triangles: [(0, 1, 2)]),
        (limb: "left", corners: [
            ((-0.15, 3.2, 0.35), (0.0, 0.0, 1.0), (-0.15, -3.2)),
            ((0.15, 3.2, 0.35), (0.0, 0.0, 1.0), (0.15, -3.2)),
            ((-1.0, 6.2, 0.36), (0.0, 0.0, 1.0), (-1.0, -6.2)),
        ], triangles: [(0, 1, 2)]),
        (limb: "right", corners: [
            ((0.04, 3.2, 0.36), (0.0, 0.0, 1.0), (0.04, -3.2)),
            ((0.36, 3.2, 0.36), (0.0, 0.0, 1.0), (0.36, -3.2)),
            ((0.9, 4.6, 0.51), (0.0, 0.0, 1.0), (0.9, -4.6)),
        ], triangles: [(0, 1, 2)]),
        (limb: "side", corners: [
            ((0.0, 1.2, 0.1), (0.0, 0.0, 1.0), (0.0, -1.2)),
            ((0.1, 1.0, 0.1), (0.0, 0.0, 1.0), (0.1, -1.0)),
            ((1.6, 2.5, 0.45), (0.0, 0.0, 1.0), (1.6, -2.5)),
        ], triangles: [(0, 1, 2)]),
    ],
    kites: [
        (
            limb: "twig", foot: (-1.0, 4.53, 0.41),
            corners: ((-1.0, 4.5, 0.4), (-1.3, 4.4, 0.4), (-1.5, 4.8, 0.4), (-1.1, 4.9, 0.4)),
            uv: ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)),
        ),
        (
            limb: "side", foot: (1.3, 2.15, 0.35),
            corners: ((1.3, 2.1, 0.4), (1.7, 2.2, 0.4), (1.8, 2.6, 0.4), (1.4, 2.5, 0.4)),
            uv: ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)),
        ),
    ],
)"#;

fn grown() -> Tree {
    Tree::from_ron(TREE).expect("the fixture states a tree")
}

fn limb<'a>(tree: &'a mut Tree, name: &str) -> &'a mut Limb {
    (tree.limbs.iter_mut())
        .find(|limb| limb.name == name)
        .expect("the fixture has the limb")
}

/// A TREE'S LIMBS REST ON EACH OTHER AND HOLD BY WHAT THE SPEC NAMES: every solid limb is one
/// component of a length between each two sections, joined to its bearer, and one arm of a fork to
/// the other, by the union; the bake finds each of those joints and no other, and the game admits
/// the construction and its dressing. The destruction model breaks a tree along these bonds alone.
/// Mutants: a side limb cut on another plane than the face it leaves through rests on nothing; the
/// arms' own join left out.
#[test]
fn every_limb_rests_on_its_bearer_and_holds_by_the_union() {
    compute_pool();
    let (construction, dressing) = grown().resolve().unwrap();
    let names: Vec<&str> = (construction.pieces.iter())
        .map(|piece| piece.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "trunk.0", "trunk.1", "left.0", "left.1", "right.0", "side.0", "side.1"
        ]
    );
    let joins: Vec<(&str, &str, &str)> = (construction.joins.iter())
        .map(|join| (&*join.parts.0, &*join.parts.1, &*join.by))
        .collect();
    let union = "soft_broadleaf_union";
    assert_eq!(
        joins,
        [
            ("trunk", "left", union),
            ("trunk", "right", union),
            ("left", "right", union),
            ("trunk", "side", union),
        ]
    );
    let asset = bake(&construction, substance_density).expect("each join holds a joint");
    assert_bond_kinds(&construction, &asset);
    let path = "tools/constructions/fixture.tree.ron";
    admitted(&asset, Some(&write_dressing(&dressing, path)), path)
        .expect("the game's gate admits a tree and its dressing");
}

/// A LIMB HOLDS THE MATTER OF ITS ROUND SECTIONS, ITS BENDS INCLUDED: a limb of one radius is
/// `πr²` over the length of its axis, however it bends, because each bend's plane runs through the
/// axis. The tree's weight and its bearing strength both read this. Mutants: an octagon drawn inside
/// the circle (10 % light); a length that stops short of a bend's plane.
#[test]
fn a_bent_limb_weighs_what_its_round_one_does() {
    let mut tree = grown();
    tree.limbs.truncate(1);
    tree.near.truncate(1);
    tree.far.truncate(1);
    tree.kites.clear();
    let (radius, bend, tip) = (0.3, DVec3::new(0.0, 2.0, 0.0), DVec3::new(0.5, 3.5, 0.4));
    tree.limbs[0].rings = [DVec3::ZERO, bend, tip].map(|at| Ring(at, radius)).into();
    let (construction, _) = tree.resolve().unwrap();
    let volume: f64 = (construction.pieces.iter())
        .map(|piece| piece.solid.volume())
        .sum();
    let round = PI * radius * radius * (bend.length() + bend.distance(tip));
    assert!((volume - round).abs() < 1e-9, "{volume} m³ of {round}");
}

/// TWIGS HANG FROM MATTER: a kite's base lies inside the limb it grows from, or, where that limb is
/// too thin to be solid, inside the one that bears it, so it falls with the wood that carries it.
/// Mutant: a kite left at its foot on the axis of a thin limb, in no chunk.
#[test]
fn a_kite_hangs_from_the_solid_limb_that_carries_it() {
    let (construction, dressing) = grown().resolve().unwrap();
    let Crown::Twigs { kites, .. } = &dressing.crown;
    assert_eq!(kites.len(), 2);
    for (kite, bearer) in kites.iter().zip(["left", "side"]) {
        let base = DVec3::from(kite.base.map(f64::from));
        let held = (construction.pieces.iter())
            .filter(|piece| piece.part == bearer)
            .any(|piece| (piece.solid.faces.iter()).all(|f| f.normal.dot(base) < f.offset));
        assert!(held, "{base} lies outside {bearer}");
    }
}

/// DRAWN WOOD BREAKS WHERE ITS SOLID DOES: a solid limb's holds one site for each chunk of each of its
/// lengths, foot first and in the chunks' order, each inside its own chunk; a thin limb's hangs from a
/// point inside its bearer. The game deals the bark out by these alone, so a stump keeps its own and a
/// fallen limb takes its twigs. Mutants: the sites drawn before those of creased cells are dropped; a
/// thin limb hung from its own axis.
#[test]
fn drawn_wood_is_held_by_the_chunks_it_breaks_with() {
    let (construction, dressing) = grown().resolve().unwrap();
    let Crown::Twigs { near, .. } = &dressing.crown;
    let holds = |solid: &Polyhedron, at: [f32; 3]| {
        let at = DVec3::from(at.map(f64::from));
        (solid.faces.iter()).all(|face| face.normal.dot(at) < face.offset)
    };
    let lengths_of = |name: &str| -> Vec<&Piece> {
        (construction.pieces.iter())
            .filter(|piece| piece.component == name)
            .collect()
    };
    let (mut chunks, mut hung) = (0, Vec::new());
    for patch in near {
        let name = patch.wood.limb.as_str();
        match &patch.held {
            HeldBy::Cut(lengths) => {
                let pieces = lengths_of(name);
                assert_eq!(lengths.len(), pieces.len(), "{name}'s lengths");
                for (sites, piece) in lengths.iter().zip(pieces) {
                    let cut = fracture::chunks(piece, &construction.id).unwrap();
                    assert_eq!(sites.len(), cut.len(), "{}", piece.name);
                    let own = |(&at, chunk): (&[f32; 3], &Polyhedron)| holds(chunk, at);
                    assert!(sites.iter().zip(&cut).all(own), "{}", piece.name);
                    chunks += cut.len();
                }
            }
            &HeldBy::Hung(at) => {
                assert!(
                    lengths_of("left")
                        .iter()
                        .any(|piece| holds(&piece.solid, at))
                );
                hung.push(name);
            }
        }
    }
    assert_eq!(hung, ["twig"]);
    assert!(
        chunks > construction.pieces.len(),
        "the fixture's cut parts a length"
    );
}

/// A TREE THE BAKE CANNOT LAY IS REFUSED BY THE NAMES OF ITS LIMBS, never trimmed or dropped: a
/// grower reads the limb and what is wrong with it, and no tree ships missing one. Each case is the
/// fixture with one fault.
#[test]
fn limbs_that_cannot_be_laid_are_refused_by_name() {
    let cases: [(fn(&mut Tree), &[&str]); 16] = [
        // Two arms of one fork cross.
        (
            |tree| limb(tree, "right").rings[1].0.x = -0.9,
            &["(right) crosses", "(left)"],
        ),
        // Two limbs of different bearers cross.
        (
            |tree| limb(tree, "side").rings[2].0 = DVec3::new(0.6, 4.8, 0.3),
            &["(side.1) overlaps", "(right.0)"],
        ),
        // Its foot stands beside its bearer.
        (
            |tree| limb(tree, "side").rings[0].0.x = 0.6,
            &["(side)", "stands off trunk"],
        ),
        // It grows back into its bearer, by a turn of less than a right angle.
        (
            |tree| {
                let side = limb(tree, "side");
                side.rings[1].0 = DVec3::new(0.5, 2.0, 0.0);
                side.rings[2].0 = DVec3::new(0.1, 2.9, 0.1);
            },
            &["(side)", "rings[1] does not leave trunk"],
        ),
        // Its bearer bends where it leaves.
        (
            |tree| limb(tree, "trunk").rings[1] = Ring(DVec3::new(0.1, 1.4, 0.0), 0.26),
            &["(side)", "union with trunk"],
        ),
        // Its bearer comes after it.
        (
            |tree| limb(tree, "side").on = On::Side("twig".into()),
            &["(side)", "no limb before it", "twig"],
        ),
        // It is solid on a thin one.
        (
            |tree| {
                limb(tree, "left").rings[0].1 = 0.05;
                limb(tree, "twig").rings[0].1 = 0.09;
            },
            &["(twig)", "bearer left", "solid_from_m"],
        ),
        // It stands on the ground and is thin.
        (
            |tree| limb(tree, "trunk").rings[0].1 = 0.05,
            &["(trunk)", "ground", "solid_from_m"],
        ),
        // It hangs over the ground.
        (
            |tree| limb(tree, "trunk").rings[0].0.y = 0.5,
            &["(trunk)", "does not stand"],
        ),
        // It turns back on itself.
        (
            |tree| limb(tree, "left").rings[2].0 = DVec3::new(0.0, 3.4, 0.2),
            &["(left)", "rings[1]", "right angle"],
        ),
        // It leaves its bearer's end along that end.
        (
            |tree| limb(tree, "right").rings[1].0 = DVec3::new(1.2, 3.2, 0.2),
            &["(right)", "does not stand"],
        ),
        // Its twigs name no limb.
        (
            |tree| tree.kites[0].limb = "bough".into(),
            &["kites[0]", "bough"],
        ),
        // It stops a round and is not drawn.
        (
            |tree| tree.near.retain(|patch| patch.limb != "side"),
            &["(side)", "0 patches of the near wood"],
        ),
        // It is drawn in two parts, neither of which closes on the other.
        (
            |tree| tree.near.push(tree.near[3].clone()),
            &["(side)", "2 patches of the near wood"],
        ),
        // Drawn wood names no limb.
        (
            |tree| tree.near[4].limb = "bough".into(),
            &["near[4]", "bough"],
        ),
        (
            |tree| tree.far[0].limb = "bough".into(),
            &["far[0]", "bough"],
        ),
    ];
    for (k, (fault, words)) in cases.into_iter().enumerate() {
        let mut tree = grown();
        fault(&mut tree);
        let err = tree.resolve().map(|_| ()).unwrap_err();
        assert!(
            words.iter().all(|word| err.contains(word)),
            "case {k}, {words:?}: {err}"
        );
    }
}

/// A LIMB IS A NAMED CHAIN OF ROUND SECTIONS, OR ITS TEXT IS REFUSED: the solids read every radius,
/// direction and name as sound. Each case is the fixture's text with one fault.
#[test]
fn a_limb_that_is_no_chain_of_sections_is_refused_naming_it() {
    for (sound, fault, words) in [
        (", ((-1.2, 4.6, 0.5), 0.01)", "", ["(twig)", "two sections"]),
        ("0.5), 0.01)", "0.5), 0.0)", ["(twig)", "rings[1]"]),
        (
            "((-1.2, 4.6, 0.5)",
            "((-0.5, 4.34, 0.2)",
            ["(twig)", "one centre"],
        ),
        (r#"name: "side""#, r#"name: "left""#, ["(left)", "taken"]),
    ] {
        assert!(TREE.contains(sound), "the fixture states {sound}");
        let err = Tree::from_ron(&TREE.replace(sound, fault)).unwrap_err();
        assert!(words.iter().all(|word| err.contains(word)), "{err}");
    }
}

/// DRAWN WOOD WITH NO TRIANGLE, OR ONE BETWEEN CORNERS THAT ARE NOWHERE, IS REFUSED NAMING ITS LIMB:
/// the gap is measured over it before the game's own gate reads it. Each case is the fixture's text
/// with one fault.
#[test]
fn drawn_wood_that_is_no_triangles_is_refused_naming_its_limb() {
    for (sound, fault, words) in [
        ("(0, 1, 2)", "(0, 1, 3)", "triangles[0]"),
        ("[(0, 1, 2)]", "[]", "triangles: draw"),
        ("(-0.3, 0.0, 0.3)", "(NaN, 0.0, 0.3)", "corners[0]"),
    ] {
        assert!(TREE.contains(sound), "the fixture states {sound}");
        let err = Tree::from_ron(&TREE.replace(sound, fault)).unwrap_err();
        assert!(err.contains(&format!("near[0] (trunk): {words}")), "{err}");
    }
}

/// THE FAR SHAPE STANDS IN FROM WHERE ITS WORST LIMB NO LONGER SHOWS: the gap is that of the limb that
/// strays most, in the near shape or the far one, and a limb one of them leaves out counts its own
/// thickness, all the eye then misses. The game turns the gap into a distance through the player's
/// sight. Mutants: a mean over the whole tree, which a stout trunk drawn well would hide a lost limb
/// in; the near wood alone read, past which a far limb may stand in the open; a twig left out that
/// counts the metre to the next wood, and keeps the near shape past every fight; the greatest
/// distance of all, which a tip buried in its bearer sets. Fixture: right triangles a trunk of 0.6 m,
/// an arm of 0.3 m and a twig of 0.06 m are drawn as, the far trunk 0.05 m before the near one.
#[test]
fn the_gap_is_that_of_the_limb_that_strays_most() {
    let sheet = |x: f64, z: f64, leg: f64| {
        [(0.0, 0.0), (leg, 0.0), (0.0, leg)].map(|(right, up)| DVec3::new(x + right, up, z))
    };
    let patch = |limb: &str, faces: &[[DVec3; 3]]| Patch {
        limb: limb.into(),
        corners: (faces.iter().flatten())
            .map(|&at| Corner(at, DVec3::Z, [at.x, -at.y]))
            .collect(),
        triangles: (0..faces.len())
            .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
            .collect(),
    };
    let (trunk, lone) = (sheet(0.0, 0.0, 1.0), sheet(9.0, 0.0, 1.0));
    for (case, wood, expected) in [
        ("a trunk", vec![patch("trunk", &[trunk])], 0.05),
        (
            "a twig left out",
            vec![patch("trunk", &[trunk]), patch("twig", &[lone])],
            0.06,
        ),
        (
            "an arm left out",
            vec![patch("trunk", &[trunk]), patch("left", &[lone])],
            0.3,
        ),
        (
            "a trunk whose tip, 4 % of it, strays",
            vec![patch("trunk", &[trunk, sheet(9.0, 0.0, 0.2)])],
            0.05,
        ),
        (
            "a trunk of which a fifth strays",
            vec![patch("trunk", &[trunk, sheet(9.0, 0.0, 0.5)])],
            0.6,
        ),
    ] {
        let mut tree = grown();
        tree.near = wood;
        tree.far = vec![patch("trunk", &[sheet(0.0, 0.05, 1.0)])];
        for read in ["near", "far"] {
            let gap = tree.gap().unwrap();
            assert!(
                (gap - expected).abs() < 1e-9,
                "{case}, in the {read} shape: {gap} m"
            );
            std::mem::swap(&mut tree.near, &mut tree.far);
        }
    }
}

/// A TREE ANSWERS TO THE SCRIPT THAT GREW IT: one whose script has changed since, or is gone, or
/// that names none, is refused, so a shape in the game can always be grown again from the
/// repository. Fixture: a script whose bytes are the FIPS 180-2 example `abc`, whose published
/// digest [`TREE`] states.
#[test]
fn a_tree_its_script_no_longer_grows_is_refused() {
    let root = std::env::temp_dir().join(format!("overmatch-tree-grown-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let script = root.join("grow.py");
    let mut tree = grown();
    std::fs::write(&script, "abc").unwrap();
    let same = tree.check_grown(&root);
    std::fs::write(&script, "abd").unwrap();
    let changed = tree.check_grown(&root);
    std::fs::remove_file(&script).unwrap();
    let gone = tree.check_grown(&root);
    std::fs::remove_dir_all(&root).unwrap();
    tree.grown_by.clear();
    assert_eq!(same, Ok(()));
    for (refused, word) in [
        (changed, "has changed"),
        (gone, "cannot be read"),
        (tree.check_grown(&root), "name each script"),
    ] {
        let err = refused.unwrap_err();
        assert!(err.contains("grown_by") && err.contains(word), "{err}");
    }
}

/// DRAWN WOOD THE GAME WOULD REFUSE NEVER LEAVES THE BAKE, which names its limb: the bake asks the
/// game's own reader, so a shaper learns of a fault from the tree they grew and no peer from a map
/// that does not load. Each case is the fixture's side limb with one fault in one shape. Mutant: a
/// dressing written without the reader's word.
#[test]
fn drawn_wood_the_game_refuses_is_refused_at_the_bake() {
    compute_pool();
    let cases: [(&str, fn(&mut Patch), &str); 4] = [
        // No area in space.
        (
            "near",
            |side| side.corners[2].0 = side.corners[1].0,
            "triangles[0]: give it an area",
        ),
        // No area in the bark's picture.
        (
            "far",
            |side| side.corners[2].2 = side.corners[1].2,
            "triangles[0]: spread it over the bark",
        ),
        (
            "near",
            |side| side.corners[0].1 = DVec3::Z * 1.1,
            "a unit normal",
        ),
        // A second triangle past the side from corner 1 to corner 2, the picture folded over it.
        (
            "far",
            |side| {
                let Corner(first, normal, uv) = side.corners[0];
                let past = side.corners[1].0 + side.corners[2].0 - first;
                side.corners.push(Corner(past, normal, uv));
                side.triangles.push([2, 1, 3]);
            },
            "mirrored on one side",
        ),
    ];
    let path = "tools/constructions/fixture.tree.ron";
    for (shape, fault, words) in cases {
        let mut tree = grown();
        let patches = match shape {
            "near" => &mut tree.near,
            _ => &mut tree.far,
        };
        let side = patches.iter_mut().find(|patch| patch.limb == "side");
        fault(side.expect("the fixture draws the limb"));
        let (construction, dressing) = tree.resolve().expect("the solids are sound");
        let asset = bake(&construction, substance_density).expect("the solids are sound");
        let err = admitted(&asset, Some(&write_dressing(&dressing, path)), path).unwrap_err();
        assert!(
            err.contains(&format!("{shape} wood of \"side\"")) && err.contains(words),
            "{words}: {err}"
        );
    }
}

/// A TREE'S TWO FILES LAND TOGETHER OR NOT AT ALL: a dressing the game refuses stops the
/// construction too, and a change of either is written. The game loads both or fails to start.
/// Mutants: the construction written before its dressing is admitted; the comparison read from the
/// construction alone, which leaves a repainted tree's old dressing.
#[test]
fn the_bake_writes_a_tree_and_its_dressing_or_neither() {
    compute_pool();
    let spec = |tree: Tree| {
        let (construction, dressing) = tree.resolve().unwrap();
        Spec {
            path: "tools/constructions/fixture.tree.ron".into(),
            construction,
            dressing: Some(dressing),
        }
    };
    let root = std::env::temp_dir().join(format!("overmatch-tree-bake-{}", std::process::id()));
    assert!(!root.exists(), "the fixture output root must start absent");
    let mut torn = grown();
    torn.kites[0].uv[0][0] = 2.0;
    let refusal = bake_to(&root, &spec(torn)).err();
    let created = root.exists();
    let mut repainted = grown();
    repainted.twig_srgb.0 = [0.1; 3];
    let unchanged = [grown(), grown(), repainted]
        .map(|tree| bake_to(&root, &spec(tree)).map(|written| written.unchanged));
    let files = [
        asset_path(&root, "fixture"),
        dressing_path(&root, "fixture"),
    ]
    .map(|path| path.is_file());
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    let err = refusal
        .expect("the game's gate refuses a kite off the twig picture")
        .to_string();
    assert!(
        err.contains("fixture.tree.ron") && err.contains("dressing") && err.contains("uv"),
        "{err}"
    );
    assert!(!created, "a refused bake created its output root");
    assert_eq!(unchanged.map(Result::unwrap), [false, true, false]);
    assert_eq!(files, [true, true]);
}
